//! 与 `measureText` 黄金表逐对比较 crate 内的文字测量结果。

use std::path::PathBuf;

use framing_core::font::{FontBook, SystemFonts};
use framing_core::text::measure::measure;
use serde_json::Value;

const TOLERANCE: f64 = 0.01;
const SYNTHETIC_BOLD_TOLERANCE: f64 = 0.25;
const BUILTIN_FAMILIES: [&str; 4] = ["春风楷", "千图小兔", "FrederickatheGreat", "Neoneon"];

fn task_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.work/rust-migration/tasks/T6")
}

fn font_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font")
}

fn number(value: &Value, key: &str) -> Option<f64> {
    value.get(key).and_then(Value::as_f64)
}

fn first_family(font: &str) -> String {
    let mut rest = font;
    for prefix in ["bold ", "italic "] {
        if let Some(stripped) = rest.strip_prefix(prefix) {
            rest = stripped;
        }
    }
    let rest = rest.split_once("px ").map_or(rest, |(_, after)| after);
    rest.split(',')
        .next()
        .unwrap_or(rest)
        .trim()
        .trim_matches(['"', '\''])
        .to_string()
}

fn is_synthetic_bold(font: &str) -> bool {
    font.starts_with("bold ") && BUILTIN_FAMILIES.contains(&first_family(font).as_str())
}

#[test]
fn measure_matches_golden() {
    let inputs_path = task_dir().join("measure-inputs.json");
    let golden_path = task_dir().join("measure-golden.json");
    if !inputs_path.exists() || !golden_path.exists() {
        println!("跳过：无黄金表");
        return;
    }
    let inputs: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(&inputs_path).expect("读输入表"))
            .expect("输入表是 JSON 数组");
    let golden_text = std::fs::read_to_string(&golden_path).expect("读黄金表");
    let golden_doc: Value = serde_json::from_str(&golden_text).expect("黄金表是 JSON");
    let golden = golden_doc
        .get("out")
        .and_then(Value::as_array)
        .expect("黄金表有 out 数组");
    assert_eq!(inputs.len(), golden.len(), "输入与黄金表条数不一致");

    let book = FontBook::load(&font_dir(), &SystemFonts::scan());
    let mut plain_total = 0usize;
    let mut exact_plain = 0usize;
    let mut exact_total = 0usize;
    let mut system_total = 0usize;
    let mut system_width_max = 0.0_f64;
    let mut ink_max = 0.0_f64;
    let mut bold_ink_max = 0.0_f64;
    let mut bold_total = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for (index, (pair, gold)) in inputs.iter().zip(golden).enumerate() {
        let font = pair.get("font").and_then(Value::as_str).expect("font");
        let text = pair.get("text").and_then(Value::as_str).expect("text");
        let system_fallback = pair
            .get("system_fallback")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let synthetic_bold = is_synthetic_bold(font);
        let metrics = measure(&book, font, text);
        let golden_width = number(gold, "width").expect("golden width");
        let width_exact = f64::from(metrics.width) == golden_width;
        if width_exact {
            exact_total += 1;
        }
        if system_fallback {
            system_total += 1;
            let diff = (f64::from(metrics.width) - golden_width).abs();
            system_width_max = system_width_max.max(diff);
            if diff > TOLERANCE {
                failures.push(format!(
                    "#{index} {font:?} {text:?} width 黄金 {golden_width:?} 测量 {:?} 差 {diff}",
                    f64::from(metrics.width)
                ));
            }
        } else {
            plain_total += 1;
            if width_exact {
                exact_plain += 1;
            } else {
                failures.push(format!(
                    "#{index} {font:?} {text:?} width 黄金 {golden_width:?} 测量 {:?}",
                    f64::from(metrics.width)
                ));
            }
        }
        let ink_tolerance = if synthetic_bold {
            bold_total += 1;
            SYNTHETIC_BOLD_TOLERANCE
        } else {
            TOLERANCE
        };
        for (ours, key) in [
            (metrics.left, "left"),
            (metrics.right, "right"),
            (metrics.ascent, "ascent"),
            (metrics.descent, "descent"),
        ] {
            let golden_value = number(gold, key).expect("golden ink");
            let diff = (f64::from(ours) - golden_value).abs();
            if synthetic_bold {
                bold_ink_max = bold_ink_max.max(diff);
            } else {
                ink_max = ink_max.max(diff);
            }
            if diff > ink_tolerance {
                failures.push(format!(
                    "#{index} {font:?} {text:?} {key} 黄金 {golden_value:?} 测量 {:?} 差 {diff}",
                    f64::from(ours)
                ));
            }
        }
    }

    println!(
        "比较了 {} 对：宽度逐位相同 {}，其中不走系统回退的 {} 对里逐位相同 {}；系统回退 {} 对宽度最大差 {:.3e}；墨迹框最大差（非合成粗体 {:.3e}，合成粗体 {} 对 {:.3e}）",
        inputs.len(),
        exact_total,
        plain_total,
        exact_plain,
        system_total,
        system_width_max,
        ink_max,
        bold_total,
        bold_ink_max
    );
    for failure in failures.iter().take(20) {
        println!("  {failure}");
    }
    assert!(
        failures.is_empty(),
        "测量对照不达标：{} 处，前 20 处见上",
        failures.len()
    );
    assert_eq!(exact_plain, plain_total, "不走系统回退的宽度必须逐位相同");
}

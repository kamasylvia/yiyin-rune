//! `font::resolve` 的单元测试与性质测试。

use std::path::PathBuf;

use proptest::prelude::*;
use unicode_script::Script;

use super::*;

fn book() -> FontBook {
    FontBook::load(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
        &crate::font::SystemFonts::scan(),
    )
}

fn runs_for(font: &str, text: &str) -> Vec<Run> {
    let book = book();
    let css = parse_font(font);
    let style = Style {
        bold: css.bold,
        italic: css.italic,
    };
    let cands = candidates(&book, &css, style);
    let chars: Vec<char> = text.chars().collect();
    split_runs(&book, &chars, &cands, style)
}

proptest! {
    #[test]
    fn parse_font_keeps_flags_size_and_families(
        bold in any::<bool>(),
        italic in any::<bool>(),
        whole in 0u32..300,
        frac in 0u32..1_000_000,
        families in prop::collection::vec("[A-Za-z]([A-Za-z ]{0,10}[A-Za-z])?", 1..4),
    ) {
        let size_text = format!("{whole}.{frac:06}");
        let mut input = String::new();
        if bold { input.push_str("bold "); }
        if italic { input.push_str("italic "); }
        input.push_str(&format!("{size_text}px "));
        input.push_str(&families.join(", "));
        let parsed = parse_font(&input);
        prop_assert_eq!(parsed.bold, bold);
        prop_assert_eq!(parsed.italic, italic);
        prop_assert_eq!(parsed.families, families);
        let parsed_f64 = size_text.parse::<f64>().unwrap_or(0.0);
        #[expect(
            clippy::cast_possible_truncation,
            reason = "字号文本由本测试生成的十进制数字，按 Blink 规则先转 f32 再取有效字号"
        )]
        let parsed_f32 = parsed_f64 as f32;
        let expected = (parsed_f32 * 100.0_f32).floor() / 100.0_f32;
        prop_assert_eq!(parsed.size, expected);
    }
}

#[test]
fn omicron_is_drawn_by_pingfang_without_system_fallback() {
    let book = book();
    let font = "bold 100.02px PingFang SC, PingFang SC";
    let metrics = crate::text::measure::measure(&book, font, "ό");
    // 宽度是纯公式，必须逐位相同。
    assert_eq!(metrics.width, 60.011_993_f32);
    // 墨迹框按任务书第 8 节：路径由系统字体生成、这里按比例缩放，
    // 差 1e-5 像素量级（这里最多约 4e-6），按 1e-4 钉住五个验证值。
    let expected = [
        ("left", -4.000799655914307_f64, f64::from(metrics.left)),
        ("right", 95.91917419433594_f64, f64::from(metrics.right)),
        ("ascent", 72.21443939208984_f64, f64::from(metrics.ascent)),
        (
            "descent",
            1.4002838134765625_f64,
            f64::from(metrics.descent),
        ),
    ];
    for (name, golden, measured) in expected {
        assert!(
            (measured - golden).abs() < 1e-4,
            "{name}: 验证值 {golden}，测量 {measured}"
        );
    }
    let runs = runs_for(font, "ό");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].face.postscript_name, "PingFangSC-Semibold");
    assert_eq!(runs[0].text, "ό");
    assert!(!runs[0].synthetic_bold);
}

#[test]
fn cluster_base_and_combining_mark_is_allocated_as_a_whole() {
    let runs = runs_for("100.02px PingFang SC, PingFang SC", "e\u{301}");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "e\u{301}");
    assert_eq!(runs[0].face.postscript_name, "PingFangSC-Regular");
    // A 有字形而 U+20DD 没有：整簇仍留在首个候选字面，而不是把记号单独交给系统字体。
    let runs = runs_for("100.02px FrederickatheGreat, PingFang SC", "A\u{20DD}");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "A\u{20DD}");
    assert_eq!(runs[0].face.postscript_name, "FrederickatheGreat-Regular");
}

#[test]
fn ideographic_space_skips_font_that_substitutes_space_glyph() {
    let runs = runs_for("100.02px FrederickatheGreat, PingFang SC", "\u{3000}");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].face.postscript_name, "PingFangSC-Regular");
}

#[cfg(target_os = "macos")]
#[test]
fn fallback_queue_finds_menlo_for_blackboard_z() {
    // 其它文字系统先试平台候选字族（Helvetica Neue 不覆盖 ℤ），随后落到 Menlo；
    // 旧平台经 CoreText 回退选到的也是 Menlo。
    let runs = runs_for("bold 100.02px PingFang SC, PingFang SC", "ℤ");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].text, "ℤ");
    assert!(
        runs[0].face.postscript_name.starts_with("Menlo"),
        "回退字面应以 Menlo 开头：{}",
        runs[0].face.postscript_name
    );
    assert!(
        runs[0]
            .face
            .parsed()
            .is_some_and(|face| face.glyph_index('ℤ').is_some_and(|gid| gid.0 != 0)),
        "回退字面 {} 应覆盖 ℤ",
        runs[0].face.postscript_name
    );
}

#[test]
fn fallback_queue_falls_back_to_first_candidate_for_uncovered_char() {
    let runs = runs_for("100.02px PingFang SC, PingFang SC", "\u{10FFFF}");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].face.postscript_name, "PingFangSC-Regular");
    assert_eq!(runs[0].text, "\u{10FFFF}");
}

#[test]
fn single_candidate_uses_system_fallback_for_ideographic_space() {
    let runs = runs_for("100.02px FrederickatheGreat", "\u{3000}");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].face.postscript_name, "PingFangSC-Regular");
    assert_eq!(runs[0].text, "\u{3000}");
}

#[test]
fn emoji_fallback_does_not_get_synthetic_bold() {
    let runs = runs_for("bold 100.02px PingFang SC, PingFang SC", "\u{1F600}");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].face.family, "Apple Color Emoji");
    assert!(!runs[0].synthetic_bold);
}

#[test]
fn parse_font_edges_and_effective_sizes() {
    assert_eq!(parse_font("30.029999999999998px A").size, 30.03);
    assert_eq!(parse_font("15.014999999999999px A").size, 15.01);
    let no_size = parse_font("Bold-ish Family, Other");
    assert_eq!(no_size.size, 0.0);
    assert_eq!(no_size.families, vec!["Bold-ish Family", "Other"]);
    let bold_no_size = parse_font("bold Family");
    assert!(bold_no_size.bold);
    assert_eq!(bold_no_size.size, 0.0);
    assert_eq!(parse_font("12.px A").size, 0.0);
    assert_eq!(parse_font("12.5 A").size, 0.0);
    assert_eq!(parse_font("12em A").size, 0.0);
    assert_eq!(parse_font(".5px A").size, 0.0);
    assert_eq!(parse_font("abcpx A").size, 0.0);
    assert_eq!(parse_font("italic 12px A").size, 12.0);
}

#[test]
fn choose_hint_gives_up_when_hint_already_asked() {
    // A⃝ 的提示字符是 A；问过 A 之后 Blink 放弃，不跳到后面的 한。
    let word = ['A', '\u{20DD}', '한'];
    let clusters = [(0, 2), (2, 3)];
    assert_eq!(choose_hint(&word, &clusters, &[0, 1], &['A']), None);
    assert_eq!(choose_hint(&word, &clusters, &[0, 1], &[]), Some('A'));
    // 首个簇里只有通用字符时，提示字符看下一个有确定文字系统的字符。
    assert_eq!(
        choose_hint(&['!', 'A'], &[(0, 1), (1, 2)], &[0, 1], &[]),
        Some('A')
    );
}

#[test]
fn cluster_ranges_cover_mn_mc_me() {
    assert!(is_cluster_mark('\u{0301}'));
    assert!(is_cluster_mark('\u{093E}'));
    assert!(is_cluster_mark('\u{20DD}'));
    assert!(!is_cluster_mark('A'));
    let chars: Vec<char> = "A\u{0301}\u{093E}\u{20DD}B".chars().collect();
    assert_eq!(cluster_ranges(&chars), vec![(0, 4), (4, 5)]);
    assert_eq!(
        choose_hint(&['A', '\u{0301}'], &[(0, 2)], &[0], &[]),
        Some('A')
    );
    assert_eq!(
        choose_hint(&['\u{200B}'], &[(0, 1)], &[0], &['\u{200B}']),
        None
    );
    assert_eq!(choose_hint(&['\0'], &[(0, 1)], &[0], &[]), None);
    assert_eq!(
        resolve_scripts(&['!', 'A']),
        vec![Some(Script::Latin), Some(Script::Latin)]
    );
    assert_eq!(resolve_scripts(&['!']), vec![None]);
}

/// 字体簿只有内置族与系统 PingFang SC：用户装的其它族（菜单里能选到的）
/// 必须经系统字体索引成为候选字面，而不是静默退回 PingFang SC。
#[cfg(target_os = "macos")]
#[test]
fn installed_system_family_outside_the_book_is_a_candidate() {
    let book = book();
    // menlo ships with macOS; skip on a machine whose scan cannot see it
    if !book.system_fonts().has("Menlo-Bold") {
        return;
    }
    let css = parse_font("bold 40px Menlo, PingFang SC");
    let style = Style {
        bold: true,
        italic: false,
    };
    let cands = candidates(&book, &css, style);
    assert!(!cands.is_empty());
    assert_eq!(cands[0].face.postscript_name, "Menlo-Bold");
    assert!(!cands[0].synthetic_bold);

    let runs = runs_for("bold 40px Menlo, PingFang SC", "SONY");
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].face.postscript_name, "Menlo-Bold");
}

use std::path::PathBuf;

use framing_core::exif::image_meta;
use serde_json::Value;

#[test]
fn image_meta_matches_matrix_manifest() {
    let matrix_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.work/rust-migration/tasks/T4/matrix");
    let manifest_path = matrix_dir.join("manifest.json");
    let text = match std::fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(_) => {
            println!("跳过：无矩阵");
            return;
        }
    };
    let entries: Vec<Value> = serde_json::from_str(&text).expect("manifest 应为 JSON 数组");
    let mut compared = 0usize;
    let mut diffs = Vec::new();
    for entry in &entries {
        let file = entry["file"].as_str().expect("清单项缺少 file");
        let expected = &entry["expected_input"];
        let bytes = std::fs::read(matrix_dir.join(file)).expect("读取矩阵图失败");
        let meta = image_meta::read(&bytes).expect("image_meta 读取矩阵图失败");
        compared += 1;
        let expected_orientation = expected["orientation"].as_u64().expect("缺少 orientation");
        let expected_oriented_width = expected["orientedWidth"]
            .as_u64()
            .expect("缺少 orientedWidth");
        let expected_oriented_height = expected["orientedHeight"]
            .as_u64()
            .expect("缺少 orientedHeight");
        let density_matches = match expected["density"].as_u64() {
            Some(value) => meta.density == u32::try_from(value).ok(),
            None => meta.density.is_none(),
        };
        if u64::from(meta.orientation) != expected_orientation
            || !density_matches
            || u64::from(meta.oriented_width) != expected_oriented_width
            || u64::from(meta.oriented_height) != expected_oriented_height
        {
            diffs.push(format!(
                "{file}: orientation={} density={:?} oriented={}x{}，期望 orientation={} density={:?} oriented={}x{}",
                meta.orientation,
                meta.density,
                meta.oriented_width,
                meta.oriented_height,
                expected_orientation,
                expected["density"],
                expected_oriented_width,
                expected_oriented_height
            ));
        }
    }
    assert!(
        diffs.is_empty(),
        "image_meta 对照有 {} 处差异：\n{}",
        diffs.len(),
        diffs.join("\n")
    );
    assert!(compared > 0, "矩阵清单为空，无法得出对照结论");
    println!("比较了 {compared} 张图、0 差异");
}

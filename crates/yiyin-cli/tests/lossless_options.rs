#![allow(clippy::expect_used, reason = "集成测试：失败直接报出")]

//! 无损选项：`encode_options_for` 的格式/质量/体积行为。

use framing_core::config::{Config, ConfigPaths};
use yiyin_cli::task::encode_options_for;

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "测试辅助：按参数组合输出格式与无损开关"
)]
fn config(output_format: &str, lossless: bool) -> Config {
    let mut config = Config::default_for("1.7.1", ConfigPaths::default());
    config.options.output_format = output_format.to_string();
    config.options.lossless = lossless;
    config.options.max_size_mb = 2.0;
    config.options.quality = 80.0;
    config
}

#[test]
fn lossless_webp_ignores_quality_and_size_limit() {
    let options = encode_options_for(&config("webp", true)).expect("webp lossless 应可用");
    assert!(options.lossless);
    assert!(options.max_size_bytes.is_none());
    let options = encode_options_for(&config("heic", true)).expect("heic lossless 应可用");
    assert!(options.lossless);
}

#[test]
fn lossless_jpeg_is_rejected() {
    let error = encode_options_for(&config("jpeg", true)).expect_err("JPEG 不支持无损");
    assert!(error.to_string().contains("JPEG 不支持无损"), "{error}");
}

#[test]
fn lossy_defaults_unchanged() {
    let options = encode_options_for(&config("webp", false)).expect("有损 webp");
    assert!(!options.lossless);
    assert_eq!(options.quality, 80);
    assert!(options.max_size_bytes.is_some());
}

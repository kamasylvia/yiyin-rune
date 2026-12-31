use framing_core::config::{Config, parse_config};

#[test]
fn max_size_mb_is_disabled_by_default() {
    let config = Config::default();
    assert_eq!(config.options.max_size_mb, 0.0);
}

fn base_with_version() -> Config {
    let mut base = Config::default();
    base.version = "1.7.1".to_string();
    base
}

#[test]
fn max_size_mb_parses_and_survives_round_trip() {
    let base = base_with_version();
    let text = r#"{"version":"1.7.1","options":{"max_size_mb":2.5}}"#;
    let (config, _warnings) = parse_config(Some(text), &base);
    assert_eq!(config.options.max_size_mb, 2.5);

    let out = config.to_json_string();
    let (again, _warnings) = parse_config(Some(&out), &base);
    assert_eq!(again.options.max_size_mb, 2.5);
}

#[test]
fn non_positive_or_invalid_max_size_mb_means_disabled() {
    let base = Config::default();
    for raw in ["0", "-3", "\"abc\""] {
        let text = format!(r#"{{"version":"1.7.1","options":{{"max_size_mb":{raw}}}}}"#);
        let (config, _warnings) = parse_config(Some(&text), &base);
        assert_eq!(config.options.max_size_mb, 0.0, "raw={raw}");
    }
}

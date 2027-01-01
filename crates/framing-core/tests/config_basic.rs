use framing_core::config::{
    AutoImportConfig, Config, ConfigPaths, OutputConflict, cp_obj, normalize, parse_config,
};
use framing_core::fields::FieldType;
use serde_json::json;

fn defaults() -> Config {
    Config::default_for(
        "1.7.1",
        ConfigPaths::new(
            "<dir>",
            "<output>",
            "<cacheDir>",
            "<staticDir>",
            "<font.path>",
            "<font.dir>",
        ),
    )
}

#[test]
fn default_config_matches_legacy_shape() {
    let config = defaults();
    assert_eq!(config.version, "1.7.1");
    assert_eq!(config.dir, "<dir>");
    assert_eq!(config.output, "<output>");
    assert_eq!(config.cache_dir, "<cacheDir>");
    assert_eq!(config.static_dir, "<staticDir>");
    assert_eq!(config.font.path, "<font.path>");
    assert_eq!(config.font.dir, "<font.dir>");
    assert!(config.font.map.is_empty());
    assert_eq!(config.options.solid_color, "#fff");
    assert_eq!(config.options.radius, 2.1);
    assert_eq!(config.options.shadow, 6.0);
    assert_eq!(config.options.font, "PingFang SC");
    assert_eq!(config.options.main_img_w_rate, 90.0);
    assert_eq!(config.options.text_margin, 0.4);
    assert_eq!(config.options.quality, 100.0);
    assert_eq!(config.options.output_format, "jpeg");
    assert_eq!(config.options.bg_blur, 100.0);
    assert_eq!(config.options.preview_pane_width_ratio, 0.5);
    assert_eq!(config.options.preview_pane_height_ratio, 0.85);
    assert!(!config.options.gpu_accel);
    assert_eq!(config.temp_fields.len(), 15);
    assert_eq!(config.temp_fields[0].key, "PersonalSign");
    assert_eq!(config.temp_fields[0].name, "个性签名");
    assert_eq!(config.temp_fields[0].type_, FieldType::Text);
    assert_eq!(config.temp_fields[1].key, "Make");
    assert_eq!(config.temp_fields[9].key, "FocalLengthIn35mmFormat");
    assert_eq!(config.temp_fields[9].name, "等效焦距");
    assert!(config.custom_temp_fields.is_empty());
    assert_eq!(config.temps.len(), 3);
    assert_eq!(config.temps[0].font.size, 3.0);
    assert!(config.temps[0].font.bold);
    assert_eq!(config.temps[1].font.size, 2.2);
    assert_eq!(
        config.temps[1].temp,
        "{FocalLengthIn35mmFormat}mm f/{FNumber} {ExposureTime}s ISO{ISO}"
    );
    assert_eq!(config.version_update_info.version, "1.7.1");
    assert_eq!(config.version_update_info.check_date, 0.0);
    let debug = format!("{config:?}");
    assert!(debug.contains("Config"));
    assert_eq!(Config::default().version, "");
}

#[test]
fn default_serialization_matches_js_number_and_key_order() {
    let text = defaults().to_json_string();
    assert!(text.starts_with("{\n  \"version\": \"1.7.1\",\n  \"dir\": \"<dir>\","));
    assert!(text.contains("\"cacheDir\": \"<cacheDir>\","));
    assert!(text.contains("\"staticDir\": \"<staticDir>\","));
    assert!(text.contains("\"path\": \"<font.path>\","));
    assert!(text.contains("\"dir\": \"<font.dir>\","));
    assert!(text.contains("\"map\": {}"));
    assert!(text.contains("\"main_img_w_rate\": 90,"));
    assert!(text.contains("\"shadow\": 6,"));
    assert!(text.contains("\"preview_pane_height_ratio\": 0.85"));
    assert!(text.contains("\"use\": false,\n        \"bold\": false,"));
    assert!(
        text.contains("\"verticalAlign\": \"baseline\",\n      \"font\": {\n        \"size\": 3,")
    );
    assert!(!text.contains("90.0"));
    assert!(!text.contains("\"height\""));
    assert!(!text.contains("NaN"));
    let value = defaults().to_json_value();
    assert_eq!(value["options"]["bg_rate"]["w"].as_f64(), Some(0.0));
}

#[test]
fn normalization_rules_and_deep_copy() {
    let model = json!({
        "a": 1,
        "nested": {"x": 1, "y": {"z": 2}},
        "list": [{"k": "v", "n": 1}],
        "empty": {},
        "2": "two",
        "1": "one"
    });
    let origin = json!({
        "a": null,
        "nested": {"x": 9, "extra": 1},
        "list": [1, null, {"k": "kept", "extra": true}, "x"],
        "empty": {"anything": 1},
        "2": "override",
        "1": "override",
        "unknown": 5
    });
    let out = normalize(&origin, &model);
    let keys: Vec<_> = out
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(keys, ["1", "2", "a", "nested", "list", "empty"]);
    assert_eq!(out["a"], json!(null));
    assert_eq!(out["nested"], json!({"x": 9, "y": {"z": 2}}));
    assert_eq!(out["list"], json!([{"k": "kept", "n": 1}]));
    assert_eq!(out["empty"], json!({"anything": 1}));
    assert_eq!(
        normalize(&json!(null), &model)["nested"],
        json!({"x": 1, "y": {"z": 2}})
    );
    assert_eq!(normalize(&json!(false), &model)["a"], json!(1));
    assert_eq!(normalize(&json!(0), &model)["a"], json!(1));
    assert_eq!(normalize(&json!(""), &model)["a"], json!(1));
    assert_eq!(normalize(&json!([10, 20]), &model)["1"], json!(20));
    assert_eq!(normalize(&json!(true), &model)["a"], json!(1));
    assert_eq!(normalize(&json!(5), &model)["a"], json!(1));
    let non_object_model = normalize(&json!({}), &json!(5));
    assert_eq!(non_object_model, json!({}));
    assert_eq!(normalize(&json!("x"), &json!("x")), json!({"0": "x"}));
    assert_eq!(
        normalize(&json!("x"), &json!(["a", 1])),
        json!({"0": "x", "1": 1})
    );
    assert_eq!(normalize(&json!(["a", 1]), &json!("x")), json!({"0": "a"}));
    assert_eq!(
        normalize(&json!({"a": "b"}), &json!(["a", 1])),
        json!({"0": "a", "1": 1})
    );
    assert_eq!(
        normalize(&json!({}), &json!([{"k": 1}])),
        json!({"0": {"k": 1}})
    );
    assert_eq!(
        normalize(&json!(null), &json!([1, "a"])),
        json!({"0": 1, "1": "a"})
    );
    assert_eq!(normalize(&json!({}), &json!(null)), json!({}));
    let array_missing = normalize(&json!({}), &json!({"list": [{"k": "v"}]}));
    assert_eq!(array_missing, json!({"list": []}));
    let array_model_no_object = normalize(&json!({"list": [1, 2]}), &json!({"list": [1]}));
    assert_eq!(array_model_no_object, json!({"list": [1, 2]}));
    let empty_key_model = normalize(&json!({"": 3}), &json!({"": 1}));
    assert_eq!(empty_key_model, json!({"": 3}));
    let huge_key_model = normalize(&json!({}), &json!({"9007199254740992": 1}));
    assert_eq!(huge_key_model, json!({"9007199254740992": 1}));
    let copy_source = json!({"a": [1, {"b": "c"}]});
    let copy = cp_obj(&copy_source);
    assert_eq!(copy, copy_source);
}

#[test]
fn parse_config_resets_on_invalid_or_missing_version() {
    let base = defaults();
    for input in [
        None,
        Some("not json"),
        Some("[]"),
        Some("{}"),
        Some("{\"version\":\"\"}"),
        Some("{\"version\":0}"),
        Some("{\"version\":null}"),
    ] {
        let (config, warnings) = parse_config(input, &base);
        assert_eq!(config, base, "{input:?}");
        assert!(warnings.is_empty());
    }
}

#[test]
fn parse_config_merges_and_appends_builtins() {
    let base = defaults();
    let file = json!({
        "version": "1.0.0",
        "output": "/out",
        "font": {"path": "/ignored", "dir": "/ignored", "map": {"x": "y"}},
        "options": {"quality": 80, "custom_unknown": true},
        "versionUpdateInfo": {"version": "9.9.9", "downloadLink": "link", "extra": 1},
        "tempFields": [
            {"key": "Make", "name": "Logo", "value": "v"},
            "bad",
            {"key": "Custom", "name": "自定义", "value": "c"}
        ],
        "customTempFields": [{"key": "c1"}],
        "temps": [
            {"key": "make-model", "name": "Logo型号模版", "temp": "{Make}", "unknownHeight": 120},
            {"key": "custom-temp", "temp": "{ISO}", "use": true}
        ]
    });
    let text = file.to_string();
    let (config, warnings) = parse_config(Some(&text), &base);
    assert!(warnings.is_empty());
    assert_eq!(config.version, "1.7.1");
    assert_eq!(config.output, "/out");
    assert_eq!(config.font.path, "<font.path>");
    assert_eq!(config.options.quality, 80.0);
    assert_eq!(config.options.radius, 2.1);
    assert_eq!(config.options.font, "PingFang SC");
    assert_eq!(config.version_update_info.version, "9.9.9");
    assert_eq!(config.version_update_info.download_link, "link");
    assert_eq!(config.version_update_info.check_date, 0.0);

    let field_keys: Vec<_> = config.temp_fields.iter().map(|f| f.key.as_str()).collect();
    assert_eq!(field_keys[0], "Make");
    assert_eq!(field_keys[1], "Custom");
    assert_eq!(field_keys[2], "PersonalSign");
    assert_eq!(field_keys.len(), 16);
    assert_eq!(config.temp_fields[0].value, "v");
    assert_eq!(config.temp_fields[1].name, "自定义");
    assert_eq!(config.temp_fields[2].name, "个性签名");
    assert_eq!(config.custom_temp_fields.len(), 1);
    assert_eq!(config.custom_temp_fields[0].key, "c1");
    assert!(config.custom_temp_fields[0].show);

    let temp_keys: Vec<_> = config.temps.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(
        temp_keys,
        ["make-model", "custom-temp", "exif-params", "exif-params-1"]
    );
    assert_eq!(config.temps[0].temp, "{Make}");
    assert!(config.temps[1].use_flag);
    let serialized = config.to_json_string();
    assert!(!serialized.contains("\"unknownHeight\""));
    assert!(!serialized.contains("custom_unknown"));
    assert!(serialized.contains("\"tempFields\""));
    assert!(serialized.contains("\"key\": \"Custom\""));
    assert_eq!(config.temp_fields[0].name, "Logo");
    assert!(!config.temps[0].font.bold);

    let minimal = parse_config(Some("{\"version\":\"1.7.1\"}"), &base).0;
    assert_eq!(minimal.temp_fields.len(), 15);
    assert_eq!(minimal.temps.len(), 3);
    assert_eq!(minimal.custom_temp_fields.len(), 0);

    let empty_arrays = parse_config(
        Some("{\"version\":\"1.7.1\",\"tempFields\":[],\"customTempFields\":[],\"temps\":[]}"),
        &base,
    )
    .0;
    assert_eq!(empty_arrays.temp_fields.len(), 15);
    assert_eq!(empty_arrays.temps.len(), 3);

    let null_arrays = parse_config(
        Some("{\"version\":\"1.7.1\",\"output\":\"\",\"options\":null,\"versionUpdateInfo\":null,\"tempFields\":null,\"customTempFields\":null,\"temps\":null}"),
        &base,
    )
    .0;
    assert_eq!(null_arrays.output, "<output>");
    assert_eq!(null_arrays.temp_fields.len(), 15);
    assert_eq!(null_arrays.temps.len(), 3);

    let odd_arrays = parse_config(
        Some(
            "{\"version\":\"1.7.1\",\"tempFields\":\"x\",\"customTempFields\":\"y\",\"temps\":{}}",
        ),
        &base,
    )
    .0;
    assert!(odd_arrays.temp_fields.is_empty());
    assert!(odd_arrays.temps.is_empty());
}

#[test]
fn serialization_escapes_and_nonfinite_numbers() {
    let mut config = defaults();
    config.options.solid_color = "a\"b\\c\n\t\u{0001}".to_string();
    config.options.radius = f64::NAN;
    let text = config.to_json_string();
    assert!(text.contains("\"solid_color\": \"a\\\"b\\\\c\\n\\t\\u0001\""));
    assert!(text.contains("\"radius\": null"));
    let mut custom = defaults();
    custom
        .font
        .map
        .insert("Arial".to_string(), "/fonts/arial.ttf".to_string());
    custom
        .font
        .map
        .insert("Serif".to_string(), "/fonts/serif.ttf".to_string());
    let map_text = custom.to_json_string();
    let a = map_text.find("\"Arial\"").unwrap();
    let b = map_text.find("\"Serif\"").unwrap();
    assert!(a < b);
    let value = custom.to_json_value();
    assert_eq!(value["font"]["map"]["Arial"], "/fonts/arial.ttf");
    let empty = Config {
        temp_fields: vec![],
        temps: vec![],
        ..Config::default()
    };
    let empty_text = empty.to_json_string();
    assert!(empty_text.contains("\"tempFields\": []"));
    assert!(empty_text.contains("\"temps\": []"));
    assert!(empty_text.contains("\"map\": {}"));
}

#[test]
fn auto_import_is_absent_from_default_config() {
    let config = defaults();
    assert_eq!(config.auto_import, None);
    let text = config.to_json_string();
    assert!(!text.contains("autoImport"));
    let value = config.to_json_value();
    assert!(value.get("autoImport").is_none());
    let minimal = parse_config(Some("{\"version\":\"1.7.1\"}"), &config).0;
    assert_eq!(minimal.auto_import, None);
    assert!(!minimal.to_json_string().contains("autoImport"));
}

#[test]
fn auto_import_round_trips_with_fixed_key_order() {
    let base = defaults();
    let file = json!({
        "version": "1.7.1",
        "autoImport": {
            "enabled": true,
            "root": "/data/inbox",
            "includes": ["TIFF-PC/*.tif", "*.jpg"],
            "since": 1_765_000_000_000.0,
            "excludes": ["TIFF-PC/skip", "TIFF-PC/a.tif"]
        }
    });
    let (config, warnings) = parse_config(Some(&file.to_string()), &base);
    assert!(warnings.is_empty());
    let expected = AutoImportConfig {
        enabled: true,
        root: "/data/inbox".to_string(),
        includes: vec!["TIFF-PC/*.tif".to_string(), "*.jpg".to_string()],
        since: Some(1_765_000_000_000.0),
        excludes: vec!["TIFF-PC/skip".to_string(), "TIFF-PC/a.tif".to_string()],
    };
    assert_eq!(config.auto_import, Some(expected.clone()));

    let text = config.to_json_string();
    let section = text
        .split("\"autoImport\": ")
        .nth(1)
        .expect("输出应包含 autoImport");
    let positions: Vec<usize> = [
        "\"enabled\":",
        "\"root\":",
        "\"includes\":",
        "\"since\":",
        "\"excludes\":",
    ]
    .iter()
    .map(|key| section.find(key).expect("键应存在"))
    .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "{positions:?}"
    );
    assert!(section.contains("\"since\": 1765000000000"));

    let reparsed = parse_config(Some(&text), &base).0;
    assert_eq!(reparsed, config);
    assert_eq!(reparsed.auto_import, Some(expected));

    let value = config.to_json_value();
    assert_eq!(value["autoImport"]["enabled"], json!(true));
    assert_eq!(value["autoImport"]["root"], json!("/data/inbox"));
}

#[test]
fn auto_import_keeps_explicit_disabled_section() {
    let base = defaults();
    let file = json!({
        "version": "1.7.1",
        "autoImport": {
            "enabled": false,
            "root": "/data/inbox",
            "includes": ["TIFF-PC/*.tif"],
            "excludes": ["TIFF-PC/skip"]
        }
    });
    let (config, warnings) = parse_config(Some(&file.to_string()), &base);
    assert!(warnings.is_empty());
    let section = config.auto_import.as_ref().expect("显式关闭的节要保留");
    assert!(!section.enabled);
    assert_eq!(section.root, "/data/inbox");
    assert_eq!(section.includes, ["TIFF-PC/*.tif"]);
    assert_eq!(section.since, None);
    assert_eq!(section.excludes, ["TIFF-PC/skip"]);
    assert!(config.to_json_string().contains("\"autoImport\""));
    assert!(config.to_json_string().contains("\"since\": null"));

    // 缺失字段按默认值补齐。
    let (empty, warnings) = parse_config(Some("{\"version\":\"1.7.1\",\"autoImport\":{}}"), &base);
    assert!(warnings.is_empty());
    assert_eq!(empty.auto_import, Some(AutoImportConfig::default()));
}

#[test]
fn auto_import_drops_non_string_items_with_warnings() {
    let base = defaults();
    let file = json!({
        "version": "1.7.1",
        "autoImport": {
            "enabled": true,
            "root": "/data/inbox",
            "includes": ["*.tif", 5, true, null, {"x": 1}],
            "since": null,
            "excludes": ["skip", 7]
        }
    });
    let (config, warnings) = parse_config(Some(&file.to_string()), &base);
    let section = config.auto_import.expect("应有 autoImport");
    assert_eq!(section.includes, ["*.tif"]);
    assert_eq!(section.excludes, ["skip"]);
    assert_eq!(section.since, None);
    assert_eq!(warnings.len(), 2);
    assert_eq!(warnings[0].field, "autoImport.includes");
    assert_eq!(warnings[1].field, "autoImport.excludes");
    assert!(warnings[0].message.contains("非字符串项"));
    assert!(warnings[1].message.contains("非字符串项"));
}

#[test]
fn auto_import_enable_sets_since_to_now() {
    let mut section = AutoImportConfig {
        root: "/data/inbox".to_string(),
        includes: vec!["*.tif".to_string()],
        ..AutoImportConfig::default()
    };
    assert!(!section.enabled);
    section.enable(1_765_000_000_000.0);
    assert!(section.enabled);
    assert_eq!(section.since, Some(1_765_000_000_000.0));
}

#[test]
fn output_conflict_defaults_roundtrips_and_normalizes() {
    let base = defaults();
    assert_eq!(base.options.output_conflict, OutputConflict::Rename);
    assert!(
        base.to_json_string()
            .contains("\"output_conflict\": \"rename\"")
    );
    for (raw, expected) in [
        ("skip", OutputConflict::Skip),
        ("rename", OutputConflict::Rename),
        ("overwrite", OutputConflict::Overwrite),
        ("unknown", OutputConflict::Rename),
    ] {
        let file = json!({
            "version": "1.7.1",
            "options": {"output_conflict": raw}
        });
        let (config, warnings) = parse_config(Some(&file.to_string()), &base);
        assert!(warnings.is_empty());
        assert_eq!(config.options.output_conflict, expected, "raw={raw}");
    }
    let (config, _) = parse_config(Some("{\"version\":\"1.7.1\"}"), &base);
    assert_eq!(config.options.output_conflict, OutputConflict::Rename);
}

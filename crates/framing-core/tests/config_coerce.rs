use serde_json::json;
use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::fields::{CaseType, FieldType};

#[test]
fn from_value_defaults_and_fallbacks() {
    let (empty, warnings) = Config::from_value(&json!({}));
    assert!(warnings.is_empty());
    assert_eq!(empty.version, "");
    assert_eq!(empty.options.radius, 2.1);
    assert!(empty.temp_fields.is_empty());
    assert!(empty.temps.is_empty());
    let (not_object, _) = Config::from_value(&json!(5));
    assert_eq!(not_object.output, "");

    let (config, warnings) = Config::from_value(&json!({
        "version": 1,
        "dir": ["bad"],
        "output": "out",
        "cacheDir": false,
        "staticDir": null,
        "font": {
            "path": "p",
            "dir": "d",
            "map": {"z": "1", "a": "2", "bad": 3}
        },
        "options": {
            "iot": "yes",
            "landscape": true,
            "radius": "2.5",
            "shadow": "bad",
            "bg_rate": {"w": "3", "h": []},
            "output_format": "webp",
            "quality": null
        },
        "tempFields": "not-array",
        "customTempFields": [42, {
            "key": "Custom",
            "name": 9,
            "show": false,
            "forceUse": true,
            "use": true,
            "value": "v",
            "type": "img",
            "bImg": "b",
            "wImg": "w",
            "font": {
                "use": true,
                "bold": true,
                "italic": true,
                "size": "12",
                "font": "F",
                "caseType": "upcase",
                "color": "#f00"
            }
        }],
        "temps": [
            "skip",
            {
                "key": "t",
                "name": "n",
                "temp": "x",
                "use": true,
                "type": "system",
                "verticalAlign": "center",
                "font": {"size": "3", "font": "F", "bold": true, "italic": true, "color": "#000", "caseType": "lowcase"},
                "position": {"left": 1, "right": "2", "top": null, "bottom": "bad"}
            },
            {"position": "bad"},
            {"font": "bad", "position": {}}
        ],
        "versionUpdateInfo": {"version": "v", "downloadLink": "l", "checkDate": "10"}
    }));
    assert_eq!(config.version, "");
    assert_eq!(config.dir, "");
    assert_eq!(config.output, "out");
    assert_eq!(config.cache_dir, "");
    assert_eq!(config.static_dir, "");
    assert_eq!(config.font.path, "p");
    assert_eq!(config.font.dir, "d");
    let map_keys: Vec<_> = config.font.map.keys().map(String::as_str).collect();
    assert_eq!(map_keys, ["z", "a"]);
    assert!(!config.options.iot);
    assert!(config.options.landscape);
    assert_eq!(config.options.radius, 2.5);
    assert_eq!(config.options.shadow, 6.0);
    assert_eq!(config.options.bg_rate.w, 3.0);
    assert_eq!(config.options.bg_rate.h, 0.0);
    assert_eq!(config.options.output_format, "webp");
    assert_eq!(config.options.quality, 100.0);
    assert_eq!(config.temp_fields.len(), 0);
    assert_eq!(config.custom_temp_fields.len(), 1);
    let field = &config.custom_temp_fields[0];
    assert_eq!(field.key, "Custom");
    assert_eq!(field.name, "");
    assert!(!field.show);
    assert!(field.force_use);
    assert!(field.use_flag);
    assert_eq!(field.type_, FieldType::Img);
    assert!(field.font.use_flag);
    assert!(field.font.bold);
    assert!(field.font.italic);
    assert_eq!(field.font.size, 12.0);
    assert_eq!(field.font.font, "F");
    assert_eq!(field.font.case_type, CaseType::Upcase);
    assert_eq!(field.font.color, "#f00");
    assert_eq!(config.temps.len(), 3);
    let temp = &config.temps[0];
    assert_eq!(temp.key, "t");
    assert_eq!(temp.vertical_align, "center");
    assert_eq!(temp.font.size, 3.0);
    assert_eq!(temp.font.case_type, CaseType::Lowcase);
    assert_eq!(temp.position.left, Some(1.0));
    assert_eq!(temp.position.right, Some(2.0));
    assert_eq!(temp.position.top, None);
    assert_eq!(temp.position.bottom, None);
    assert_eq!(config.temps[1].font.size, 2.2);
    assert_eq!(config.temps[1].type_, "custom");
    assert_eq!(config.temps[2].font.font, "");
    assert_eq!(config.version_update_info.check_date, 10.0);

    let fields: Vec<_> = warnings.iter().map(|w| w.field.as_str()).collect();
    assert!(fields.contains(&"options.shadow"));
    assert!(fields.contains(&"options.bg_rate.h"));
    assert!(fields.contains(&"options.quality"));
    assert!(fields.contains(&"temps[1].position.bottom"));
    assert!(warnings[0].message.contains("不是合法数值"));
}

#[test]
fn from_value_numeric_coercion_and_output_format() {
    let (config, warnings) = Config::from_value(&json!({
        "options": {
            "radius": "3",
            "shadow": " 4 ",
            "text_margin": "0x10",
            "quality": "Infinity",
            "output_format": "png"
        },
        "versionUpdateInfo": {"checkDate": "0b101"},
        "tempFields": [{"font": {"size": "2.2", "caseType": "weird"}, "type": "weird"}],
        "temps": [{"font": {"size": " 5 "}, "position": {"left": "1e3", "right": "Infinity"}}]
    }));
    assert_eq!(config.options.radius, 3.0);
    assert_eq!(config.options.shadow, 4.0);
    assert_eq!(config.options.text_margin, 16.0);
    assert_eq!(config.options.quality, 100.0);
    assert_eq!(config.options.output_format, "jpeg");
    assert_eq!(config.version_update_info.check_date, 5.0);
    assert_eq!(config.temp_fields[0].font.size, 2.2);
    assert_eq!(config.temp_fields[0].font.case_type, CaseType::Default);
    assert_eq!(config.temp_fields[0].type_, FieldType::Text);
    assert_eq!(config.temps[0].font.size, 5.0);
    assert_eq!(config.temps[0].position.left, Some(1000.0));
    assert_eq!(config.temps[0].position.right, None);
    let fields: Vec<_> = warnings.iter().map(|w| w.field.as_str()).collect();
    assert_eq!(fields, ["options.quality", "temps[0].position.right"]);
    let (webp, _) = Config::from_value(&json!({"options": {"output_format": "webp"}}));
    assert_eq!(webp.options.output_format, "webp");
    let (jpeg, _) = Config::from_value(&json!({"options": {"output_format": "jpeg"}}));
    assert_eq!(jpeg.options.output_format, "jpeg");
}

#[test]
fn parse_config_numeric_string_coercion_reports_warnings() {
    let base = Config::default_for("1.7.1", ConfigPaths::default());
    let text = json!({
        "version": "1.7.1",
        "options": {"quality": "90", "radius": "bad", "output_format": "png"},
        "tempFields": [{"key": "Make", "font": {"size": "3"}}],
        "temps": [{"key": "t", "font": {"size": "2"}, "position": {"left": "10"}}]
    })
    .to_string();
    let (config, warnings) = parse_config(Some(&text), &base);
    assert_eq!(config.options.quality, 90.0);
    assert_eq!(config.options.radius, 2.1);
    assert_eq!(config.options.output_format, "jpeg");
    assert_eq!(config.temp_fields[0].font.size, 3.0);
    assert_eq!(config.temps[0].font.size, 2.0);
    assert_eq!(config.temps[0].position.left, Some(10.0));
    let fields: Vec<_> = warnings.iter().map(|w| w.field.as_str()).collect();
    assert_eq!(fields, ["options.radius"]);
}

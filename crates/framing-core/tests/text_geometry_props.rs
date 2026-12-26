use std::path::PathBuf;
use std::sync::LazyLock;

use framing_core::config::{Config, ConfigPaths, parse_config};
use framing_core::fields::{CaseType, FontParam};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::jsnum::{math_round, number_to_string};
use framing_core::template::{Template, TemplateFont};
use framing_core::text::js_trim;
use framing_core::text::layout::{
    create_text_img, get_font, get_max_font_param, merge_font_param, svg_natural_size,
};
use framing_core::text::segment::TextItem;
use proptest::prelude::*;
use serde_json::Value;

fn book() -> &'static FontBook {
    static BOOK: LazyLock<FontBook> = LazyLock::new(|| {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        FontBook::load(&dir, &SystemFonts::scan())
    });
    &BOOK
}

fn case_types() -> impl Strategy<Value = CaseType> {
    prop_oneof![
        Just(CaseType::Default),
        Just(CaseType::Lowcase),
        Just(CaseType::Upcase),
    ]
}

fn font_params() -> impl Strategy<Value = FontParam> {
    (
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        prop_oneof![Just(0.0), Just(f64::NAN), -50.0f64..200.0],
        "[A-Za-z ]{0,8}",
        case_types(),
        "[#a-z0-9]{0,6}",
    )
        .prop_map(
            |(use_flag, bold, italic, size, font, case_type, color)| FontParam {
                use_flag,
                bold,
                italic,
                size,
                font,
                case_type,
                color,
            },
        )
}

fn template_fonts() -> impl Strategy<Value = TemplateFont> {
    (
        prop_oneof![Just(0.0), Just(f64::NAN), -50.0f64..200.0],
        "[A-Za-z ]{0,8}",
        any::<bool>(),
        any::<bool>(),
        "[#a-z0-9]{0,6}",
        case_types(),
    )
        .prop_map(
            |(size, font, bold, italic, color, case_type)| TemplateFont {
                size,
                font,
                bold,
                italic,
                color,
                case_type,
            },
        )
}

fn js_truthy_number(value: f64) -> bool {
    value != 0.0 && !value.is_nan()
}

fn same_f64(left: f64, right: f64) -> bool {
    left == right || (left.is_nan() && right.is_nan())
}

proptest! {
    #[test]
    fn get_font_spelling_matches_reference(
        tpl in template_fonts(),
        extra in prop_oneof![Just(None), font_params().prop_map(Some)],
    ) {
        let mut bold = tpl.bold;
        let mut italic = tpl.italic;
        let mut size = tpl.size;
        let mut family = tpl.font.clone();
        if let Some(extra) = extra.as_ref() && extra.use_flag {
            bold = extra.bold;
            italic = extra.italic;
            size = extra.size;
            family = extra.font.clone();
            if !js_truthy_number(tpl.size) {
                size = tpl.size;
            }
        }
        let mut expected = String::new();
        if bold { expected.push_str("bold "); }
        if italic { expected.push_str("italic "); }
        if js_truthy_number(size) {
            expected.push_str(&number_to_string(size));
            expected.push_str("px ");
        }
        if !family.is_empty() {
            expected.push_str(&family);
            expected.push_str(", ");
        }
        expected.push_str("PingFang SC");
        prop_assert_eq!(get_font(&tpl, extra.as_ref()), expected);
    }

    #[test]
    fn merge_font_param_truth_table(
        tpl in template_fonts(),
        slot in prop_oneof![Just(None), font_params().prop_map(Some)],
    ) {
        let merged = merge_font_param(&tpl, slot.as_ref());
        match slot.as_ref() {
            Some(slot) if slot.use_flag => {
                prop_assert!(merged.use_flag);
                prop_assert_eq!(merged.bold, slot.bold || tpl.bold);
                prop_assert_eq!(merged.italic, slot.italic || tpl.italic);
                let expected_size = if js_truthy_number(slot.size) { slot.size } else { tpl.size };
                prop_assert!(same_f64(merged.size, expected_size));
                prop_assert_eq!(merged.font.as_str(), if slot.font.is_empty() { tpl.font.as_str() } else { slot.font.as_str() });
                prop_assert_eq!(merged.color.as_str(), if slot.color.is_empty() { tpl.color.as_str() } else { slot.color.as_str() });
                prop_assert_eq!(merged.case_type, slot.case_type);
            }
            _ => {
                prop_assert!(!merged.use_flag);
                prop_assert_eq!(merged.bold, tpl.bold);
                prop_assert_eq!(merged.italic, tpl.italic);
                prop_assert!(same_f64(merged.size, tpl.size));
                prop_assert_eq!(merged.font, tpl.font);
                prop_assert_eq!(merged.case_type, tpl.case_type);
                prop_assert_eq!(merged.color, tpl.color);
            }
        }
    }

    #[test]
    fn get_max_font_param_reference(
        tpl in template_fonts(),
        slots in prop::collection::vec(font_params(), 0..6),
    ) {
        let max = get_max_font_param(&slots, &tpl);
        let mut bold = tpl.bold;
        let mut size = tpl.size;
        for slot in &slots {
            if slot.use_flag {
                if !bold && slot.bold {
                    bold = true;
                }
                if size < slot.size {
                    size = slot.size;
                }
            }
        }
        prop_assert_eq!(max.bold, bold);
        prop_assert!(same_f64(max.size, size));
        prop_assert_eq!(max.italic, tpl.italic);
        prop_assert_eq!(max.font, tpl.font);
        prop_assert_eq!(max.color, tpl.color);
        prop_assert_eq!(max.case_type, tpl.case_type);
        prop_assert!(!max.use_flag);
    }

    #[test]
    fn js_trim_differs_only_on_feff_and_0085(s in "[\\s\\u{0085}\\u{FEFF}aZ0]{0,20}") {
        let expected = s.trim_matches(|c: char| {
            (c.is_whitespace() && c != '\u{0085}') || c == '\u{FEFF}'
        });
        prop_assert_eq!(js_trim(&s), expected);
        if !s.contains('\u{FEFF}') && !s.contains('\u{0085}') {
            prop_assert_eq!(js_trim(&s), s.trim());
        }
    }

    #[test]
    fn segment_x_chain_and_canvas_width(
        text in "[A-Za-z0-9]{1,12}",
        slot_text in "[a-z0-9]{1,6}",
        size in prop_oneof![Just(0.0), 1.0f64..80.0],
        use_flag in any::<bool>(),
        vertical_center in any::<bool>(),
    ) {
        let template = Template {
            use_flag: true,
            vertical_align: if vertical_center { "center" } else { "baseline" }.to_string(),
            font: TemplateFont {
                size,
                bold: true,
                ..TemplateFont::default()
            },
            ..Template::default()
        };
        let items = vec![
            TextItem::Text(text),
            TextItem::Slot(framing_core::text::segment::SlotItem {
                value: framing_core::text::segment::SlotValue::Text(slot_text),
                font: FontParam {
                    use_flag,
                    bold: true,
                    size: 20.0,
                    color: "#ff0000".to_string(),
                    case_type: CaseType::Upcase,
                    ..FontParam::default()
                },
            }),
        ];
        let options = framing_core::config::Options {
            text_margin: 0.4,
            ..framing_core::config::Options::default()
        };
        let geometry = create_text_img(book(), &template, &items, 3000.0, &options, &|_| None)
            .unwrap()
            .unwrap();
        let mut expected_n = 30.0_f64;
        let mut previous_end: Option<f64> = None;
        for segment in &geometry.segments {
            prop_assert_eq!(segment.x, expected_n);
            if let Some(end) = previous_end {
                prop_assert_eq!(segment.x, end);
            }
            previous_end = Some(segment.x + segment.w);
            expected_n += segment.w;
        }
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "测试断言里的非负有限值")]
        let expected_canvas = expected_n.trunc() as u32 + 30;
        prop_assert_eq!(geometry.canvas_w, expected_canvas);
    }

    #[test]
    fn svg_natural_size_units(
        width in 0.5f64..5000.0,
        height in 0.5f64..5000.0,
        wu in 0usize..8,
        hu in 0usize..8,
    ) {
        let units = ["", "px", "pt", "pc", "in", "cm", "mm", "q"];
        let factors = [1.0, 1.0, 96.0 / 72.0, 16.0, 96.0, 96.0 / 2.54, 96.0 / 25.4, 96.0 / 101.6];
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}{}\" height=\"{height}{}\"/>",
            units[wu], units[hu]
        );
        let (natural_w, natural_h) = svg_natural_size(&svg).unwrap();
        prop_assert_eq!(natural_w, math_round(width * factors[wu]));
        prop_assert_eq!(natural_h, math_round(height * factors[hu]));
    }

    #[test]
    fn svg_natural_size_view_box(width in 1.0f64..5000.0, height in 1.0f64..5000.0) {
        let svg = format!("<svg viewBox=\"0 0 {width} {height}\"/>");
        let (natural_w, natural_h) = svg_natural_size(&svg).unwrap();
        prop_assert_eq!(natural_w, width);
        prop_assert_eq!(natural_h, height);
    }

    #[test]
    fn template_height_parse_and_serialize(
        height in prop_oneof![Just(None), (-1000.0f64..1000.0).prop_map(Some)],
        invalid_kind in 0usize..3,
    ) {
        let template = Template {
            key: "custom-height".to_string(),
            name: "高度".to_string(),
            temp: "{ISO}".to_string(),
            use_flag: true,
            height,
            ..Template::default()
        };
        let mut value = serde_json::to_value(template_value_json(&template)).unwrap();
        if height.is_none() {
            let object = value.as_object_mut().unwrap();
            object.remove("height");
            match invalid_kind {
                0 => {}
                1 => { object.insert("height".to_string(), Value::Null); }
                _ => { object.insert("height".to_string(), Value::String("12".to_string())); }
            }
        }
        let text = format!(
            "{{\"version\":\"1.7.1\",\"temps\":[{}]}}",
            serde_json::to_string(&value).unwrap()
        );
        let defaults = Config::default_for("1.7.1", ConfigPaths::default());
        let (config, _warnings) = parse_config(Some(&text), &defaults);
        prop_assert_eq!(config.temps[0].height, height);
        let serialized = config.to_json_value();
        let first = serialized["temps"][0].as_object().unwrap();
        let keys: Vec<&str> = first.keys().map(String::as_str).collect();
        if let Some(expected) = height {
            prop_assert!(first.contains_key("height"));
            prop_assert_eq!(first["height"].as_f64(), Some(expected));
            let type_pos = keys.iter().position(|k| *k == "type").unwrap();
            let height_pos = keys.iter().position(|k| *k == "height").unwrap();
            let align_pos = keys.iter().position(|k| *k == "verticalAlign").unwrap();
            prop_assert!(type_pos < height_pos && height_pos < align_pos);
        } else {
            prop_assert!(!first.contains_key("height"));
        }
    }
}

fn template_value_json(template: &Template) -> serde_json::Value {
    let mut object = serde_json::Map::new();
    object.insert("key".to_string(), Value::String(template.key.clone()));
    object.insert("name".to_string(), Value::String(template.name.clone()));
    object.insert("temp".to_string(), Value::String(template.temp.clone()));
    object.insert("use".to_string(), Value::Bool(template.use_flag));
    object.insert("type".to_string(), Value::String(template.type_.clone()));
    if let Some(height) = template.height {
        object.insert("height".to_string(), Value::from(height));
    }
    object.insert(
        "verticalAlign".to_string(),
        Value::String(template.vertical_align.clone()),
    );
    Value::Object(object)
}

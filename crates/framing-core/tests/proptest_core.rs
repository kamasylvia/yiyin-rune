use proptest::prelude::*;
use serde_json::json;
use framing_core::config::{BgRate, Config, Options};
use framing_core::exif::format::to_roman;
use framing_core::geom::{ResetSize, bg_size, content_height, reset_size};
use framing_core::jsnum::number_to_string;
use framing_core::naming::output_file_name;
use framing_core::template::match_fields;

proptest! {
    #[test]
    fn match_fields_preserves_js_key_order_and_duplicate_position(
        keys in prop::collection::vec("[A-Za-z0-9]{1,4}", 1..12)
    ) {
        let text: String = keys.iter().map(|k| format!("{{{k}}}")).collect();
        let fields = match_fields(&text).unwrap();
        let mut ints: Vec<u64> = Vec::new();
        let mut others: Vec<String> = Vec::new();
        for key in &keys {
            let canonical = !key.is_empty()
                && key.bytes().all(|b| b.is_ascii_digit())
                && !(key.len() > 1 && key.starts_with('0'));
            if canonical && let Ok(value) = key.parse::<u64>() {
                ints.push(value);
                continue;
            }
            if !others.contains(key) {
                others.push(key.clone());
            }
        }
        ints.sort_unstable();
        ints.dedup();
        let mut expected: Vec<String> = ints.into_iter().map(|n| n.to_string()).collect();
        expected.extend(others);
        let keys_out: Vec<String> = fields.keys().cloned().collect();
        prop_assert_eq!(keys_out, expected);
        for key in keys {
            let matched = fields.get(&key).unwrap();
            prop_assert_eq!(&matched.temp, &format!("{{{key}}}"));
            prop_assert_eq!(&matched.field, &key);
        }
    }

    #[test]
    fn output_file_name_increments_sequence(
        base in "[a-zA-Z]{1,8}",
        start in 0u32..20,
        count in 0u32..20
    ) {
        let mut existing = vec![format!("{base}.jpg")];
        let mut max = 0u32;
        for i in 0..count {
            let index = start + i;
            existing.push(format!("{base}-{index}.jpg"));
            max = max.max(index);
        }
        let expected_max = if count == 0 { 0 } else { max };
        prop_assert_eq!(
            output_file_name(&existing, &format!("{base}.jpg"), "jpg"),
            format!("{base}-{}.jpg", expected_max + 1)
        );
    }

    #[test]
    fn to_roman_reconstructs_nonnegative_integers(n in 0u32..5000) {
        let roman = to_roman(f64::from(n));
        let mut value = 0u32;
        let bytes = roman.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let two = bytes.get(i..i + 2);
            let (step, add) = match two {
                Some(b"CM") => (2, 900),
                Some(b"CD") => (2, 400),
                Some(b"XC") => (2, 90),
                Some(b"XL") => (2, 40),
                Some(b"IX") => (2, 9),
                Some(b"IV") => (2, 4),
                _ => match bytes[i] {
                    b'M' => (1, 1000),
                    b'D' => (1, 500),
                    b'C' => (1, 100),
                    b'L' => (1, 50),
                    b'X' => (1, 10),
                    b'V' => (1, 5),
                    b'I' => (1, 1),
                    _ => (1, 0),
                },
            };
            value += add;
            i += step;
        }
        prop_assert_eq!(value, n);
    }

    #[test]
    fn numeric_string_coercion_roundtrip(
        value in prop_oneof![
            (-1_000_000i64..1_000_000).prop_map(|n| n.to_string()),
            (-1000i32..1000).prop_map(|n| format!("{}.{}", n, n.abs() % 1000)),
            "[a-zA-Z]{1,6}".prop_map(|s| format!("bad-{s}")),
        ]
    ) {
        let payload = json!({
            "options": {"quality": value.clone(), "output_format": "jpeg"}
        });
        let (config, warnings) = Config::from_value(&payload);
        match value.parse::<f64>() {
            Ok(expected) if expected.is_finite() => {
                prop_assert_eq!(config.options.quality, expected);
                prop_assert!(warnings.is_empty());
            }
            _ => {
                prop_assert_eq!(config.options.quality, 100.0);
                prop_assert_eq!(warnings.len(), 1);
                prop_assert_eq!(&warnings[0].field, "options.quality");
            }
        }
    }

    #[test]
    fn number_to_string_never_emits_negative_zero(value in prop::num::f64::NORMAL) {
        let text = number_to_string(value);
        prop_assert_ne!(text.as_str(), "-0");
        prop_assert!(!text.contains("NaN"));
    }

    #[test]
    fn reset_size_is_positive_and_landscape_output_is_wide(
        width in 1000u32..=20_000,
        height in 1000u32..=20_000,
        bg_rate_show in any::<bool>(),
        landscape in any::<bool>(),
        rate_w in prop_oneof![Just(0.0), Just(0.5), Just(1.0), Just(2.0), Just(5.0)],
        rate_h in prop_oneof![Just(0.0), Just(0.5), Just(1.0), Just(2.0), Just(5.0)],
    ) {
        let options = Options {
            landscape,
            bg_rate_show,
            bg_rate: BgRate { w: rate_w, h: rate_h },
            ..Options::default()
        };
        let size = reset_size(width, height, &options);
        prop_assert!(size.reset_w > 0);
        prop_assert!(size.reset_h > 0);
        if landscape {
            prop_assert!(size.reset_w >= size.reset_h);
        }
    }

    #[test]
    fn bg_size_respects_height_and_main_width_invariants(
        image_width in 1000u32..=20_000,
        image_height in 1000u32..=20_000,
        reset_w in 1000u32..=20_000,
        reset_h in 1000u32..=20_000,
        content in 1u32..=50_000,
        main_rate in prop_oneof![Just(0.0), Just(50.0), Just(70.0), Just(90.0), Just(100.0)],
    ) {
        // 不变量一：指定内容高度时背景高度 >= 内容高度；假值分支（None）以
        // 图片高度与 reset 高度的较大值为起点，扩宽后高度只会更大。
        // 不变量二：主图宽度占比约束使最终背景宽度 >= 图片宽度 / mainRate。
        // 注意「第二次高度不小于第一次」并不恒成立：ceil 边界下第二次可能小 1 像素，
        // 因此这里断言的是遗留算式确实保证的两条性质。
        let options = Options {
            main_img_w_rate: main_rate,
            ..Options::default()
        };
        let reset = ResetSize { reset_w, reset_h };
        let first = bg_size(image_width, image_height, reset, None, &options);
        let second = bg_size(image_width, image_height, reset, Some(content), &options);
        let rate = if main_rate == 0.0 { 0.9 } else { main_rate / 100.0 };

        prop_assert!(first.h >= image_height.max(reset_h));
        prop_assert!(second.h >= content);
        prop_assert!(f64::from(image_width) / f64::from(first.w) <= rate + 1e-12);
        prop_assert!(f64::from(image_width) / f64::from(second.w) <= rate + 1e-12);
    }

    #[test]
    fn content_height_empty_and_nonempty_relation(
        bg_height in 1000u32..=10_000,
        main_height in 1000u32..=10_000,
        shadow_show in any::<bool>(),
        shadow in 0.0f64..=20.0,
        margin in 0.0f64..=20.0,
        heights in prop::collection::vec(0.0f64..=500.0, 1..4),
    ) {
        let options = Options {
            shadow_show,
            shadow,
            mini_top_bottom_margin: margin,
            ..Options::default()
        };
        let empty = content_height(bg_height, main_height, &[], &options);
        let filled = content_height(bg_height, main_height, &heights, &options);
        let offset = f64::from(bg_height) * 0.027;
        prop_assert_eq!(empty.main_top, filled.main_top);
        prop_assert!((empty.text_bottom_offset - filled.text_bottom_offset).abs() < 1e-12);
        prop_assert!((filled.text_bottom_offset - offset).abs() < 1e-12);
        prop_assert!(f64::from(empty.content_height) >= f64::from(main_height));
        prop_assert!(f64::from(filled.content_height) >= f64::from(main_height));

        // 空文本时不乘 3/4、不加底部间距；非空时主图间隔乘 3/4 后加底部间距。
        let base_offset = f64::from(empty.main_top) * 2.0;
        let empty_expected = (f64::from(main_height) + base_offset).ceil();
        prop_assert_eq!(f64::from(empty.content_height), empty_expected);
        let text_sum: f64 = heights.iter().sum();
        let filled_expected =
            (text_sum + f64::from(main_height) + base_offset * 0.75 + offset).ceil();
        prop_assert_eq!(f64::from(filled.content_height), filled_expected);
        if empty.main_top == 0 {
            prop_assert!(filled.content_height >= empty.content_height);
        }
    }
}

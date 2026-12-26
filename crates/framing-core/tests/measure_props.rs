//! 文字测量的性质测试：任意文本的非负宽度、有限墨迹框与空文本归零。

use std::path::PathBuf;
use std::sync::LazyLock;

use framing_core::font::{FontBook, SystemFonts};
use framing_core::text::measure::measure;
use proptest::prelude::*;

static BOOK: LazyLock<FontBook> = LazyLock::new(|| {
    FontBook::load(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font"),
        &SystemFonts::scan(),
    )
});

fn book() -> &'static FontBook {
    &BOOK
}

fn sample_char() -> impl Strategy<Value = char> {
    prop_oneof![
        Just('a'),
        Just('M'),
        Just('Z'),
        Just('0'),
        Just(' '),
        Just('\t'),
        Just('\n'),
        Just('评'),
        Just('价'),
        Just('测'),
        Just('光'),
        Just('、'),
        Just('.'),
        Just('\u{200B}'),
        Just('\u{00A0}'),
    ]
}

fn font_string() -> impl Strategy<Value = String> {
    let family = prop_oneof![
        Just("春风楷"),
        Just("千图小兔"),
        Just("FrederickatheGreat"),
        Just("Neoneon"),
        Just("PingFang SC"),
        Just("UnknownFamily"),
    ];
    let size = prop_oneof![
        Just("12".to_string()),
        Just("18.018".to_string()),
        Just("30.029999999999998".to_string()),
        Just("100.02".to_string()),
    ];
    (any::<bool>(), any::<bool>(), size, family).prop_map(|(bold, italic, size, family)| {
        let mut out = String::new();
        if bold {
            out.push_str("bold ");
        }
        if italic {
            out.push_str("italic ");
        }
        out.push_str(&format!("{size}px {family}, PingFang SC"));
        out
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    #[test]
    fn arbitrary_text_measurement_is_nonnegative_and_finite(
        font in font_string(),
        chars in prop::collection::vec(sample_char(), 0..24),
    ) {
        let text: String = chars.into_iter().collect();
        let metrics = measure(book(), &font, &text);
        prop_assert!(metrics.width >= 0.0, "width = {}", metrics.width);
        prop_assert!(
            metrics.ascent + metrics.descent >= 0.0,
            "ascent + descent = {}",
            metrics.ascent + metrics.descent
        );
        prop_assert!(metrics.right >= 0.0, "right = {}", metrics.right);
        // 黄金表里 left = -bounds.x 可以是负数（例如 "Auto" 为 -1.8），
        // 因此这里验证与 Blink 一致的实际不变量：墨迹框各量有限且宽高非负。
        prop_assert!(metrics.left.is_finite());
        prop_assert!(metrics.right.is_finite());
        prop_assert!(metrics.ascent.is_finite());
        prop_assert!(metrics.descent.is_finite());
        prop_assert!(metrics.left + metrics.right >= -1e-4);
    }

    #[test]
    fn empty_text_is_all_zero(font in font_string()) {
        let metrics = measure(book(), &font, "");
        prop_assert_eq!(metrics, Default::default());
    }
}

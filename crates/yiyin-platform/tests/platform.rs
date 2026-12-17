//! 平台 crate 公开接口的集成测试。

#[cfg(target_os = "macos")]
mod macos {
    use yiyin_platform::{FallbackFont, fallback_font, font_in_family, font_tables, has_font};

    fn tag(bytes: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*bytes)
    }

    #[test]
    fn lookup_and_tables() {
        assert!(has_font("Menlo-Regular"));
        assert!(!has_font("NoSuchFont-XYZ"));
        let tables = font_tables("Menlo-Regular").expect("Menlo 表");
        assert!(tables.iter().any(|(t, _)| *t == tag(b"head")));
        assert!(tables.iter().any(|(t, _)| *t == tag(b"morx")));
        assert!(font_tables("NoSuchFont-XYZ").is_none());
    }

    #[test]
    fn fallback_font_probes() {
        let menlo = fallback_font("PingFangSC-Regular", "ℤ").expect("ℤ 回退");
        assert_eq!(
            menlo,
            FallbackFont {
                family: "Menlo".to_string(),
                postscript_name: "Menlo-Regular".to_string(),
                bold: false,
                italic: false,
            }
        );
        let korean = fallback_font("PingFangSC-Semibold", "한").expect("한 回退");
        assert_eq!(korean.family, "Apple SD Gothic Neo");
        assert_eq!(korean.postscript_name, "AppleSDGothicNeo-SemiBold");
        assert!(korean.bold);
        let emoji = fallback_font("PingFangSC-Regular", "\u{1F600}").expect("emoji 回退");
        assert_eq!(emoji.family, "Apple Color Emoji");
        assert!(!emoji.bold && !emoji.italic);
        let _helvetica = fallback_font("PingFangSC-Regular", "A\u{20DD}").expect("A⃝ 回退");
        assert!(fallback_font("PingFangSC-Regular", "\u{10FFFF}").is_none());
    }

    #[test]
    fn font_in_family_probes() {
        assert_eq!(font_in_family("Menlo", false, false, 0.0, "이"), None);
        assert_eq!(
            font_in_family("Menlo", false, false, 0.0, "A"),
            Some("Menlo-Regular".to_string())
        );
        assert_eq!(
            font_in_family("Menlo", true, false, 0.0, "A"),
            Some("Menlo-Bold".to_string())
        );
        assert_eq!(
            font_in_family("Menlo", false, true, 0.0, "A"),
            Some("Menlo-Italic".to_string())
        );
        assert_eq!(
            font_in_family("Menlo", true, true, 0.0, "A"),
            Some("Menlo-BoldItalic".to_string())
        );
        assert_eq!(
            font_in_family("Apple SD Gothic Neo", true, false, 0.0, "한"),
            Some("AppleSDGothicNeo-Bold".to_string())
        );
        assert_eq!(
            font_in_family("Apple SD Gothic Neo", true, false, 0.3, "한"),
            Some("AppleSDGothicNeo-SemiBold".to_string())
        );
        assert_eq!(
            font_in_family("Apple SD Gothic Neo", true, false, 0.0, "한"),
            Some("AppleSDGothicNeo-Bold".to_string())
        );
        assert_eq!(
            font_in_family("NoSuchFamilyXYZ", false, false, 0.0, ""),
            None
        );
        assert_eq!(
            font_in_family("Menlo", false, false, 0.0, "\u{1F600}"),
            None
        );
        assert_eq!(
            font_in_family("Menlo", false, false, 0.0, ""),
            Some("Menlo-Regular".to_string())
        );
        assert_eq!(
            font_in_family("Apple Color Emoji", false, false, 0.0, "\u{1F600}"),
            Some("AppleColorEmoji".to_string())
        );
    }

    #[test]
    fn glyph_mask_and_outline_from_system_and_file_fonts() {
        use yiyin_platform::{FontSource, GlyphFont, glyph_mask, glyph_outline};

        let mut found_mask = false;
        for gid in 1_u16..300 {
            if let Some(mask) = glyph_mask(
                FontSource::System("Menlo-Regular"),
                20.0,
                gid,
                0.25,
                0.0,
                0.0,
            ) {
                assert!(mask.width > 0 && mask.height > 0);
                assert_eq!(mask.luma.len(), (mask.width * mask.height) as usize);
                found_mask = true;
                let skewed = glyph_mask(
                    FontSource::System("Menlo-Regular"),
                    20.0,
                    gid,
                    0.5,
                    0.0,
                    0.25,
                )
                .expect("错切掩码");
                assert_eq!(skewed.luma.len(), (skewed.width * skewed.height) as usize);
                break;
            }
        }
        assert!(found_mask, "Menlo 应至少有一个字形能出掩码");

        let mut found_outline = false;
        for gid in 1_u16..300 {
            if let Some(commands) =
                glyph_outline(FontSource::System("Menlo-Regular"), 20.0, gid, 0.0)
            {
                assert!(!commands.is_empty());
                found_outline = true;
                break;
            }
        }
        assert!(found_outline, "系统字体应至少有一个字形能出轮廓");

        let font_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../web/assets/font/FrederickatheGreat.ttf");
        let bytes = std::fs::read(&font_path).expect("读内置字体");
        let font = GlyphFont::new(FontSource::Data(&bytes), 24.0).expect("文件字体应能建字形字体");
        let mut found_file_mask = false;
        for gid in 1_u16..300 {
            if let Some(mask) = font.mask(gid, 0.0, 0.0, 0.0) {
                assert_eq!(mask.luma.len(), (mask.width * mask.height) as usize);
                found_file_mask = true;
                break;
            }
        }
        assert!(found_file_mask, "内置文件字体应至少有一个字形能出掩码");

        assert!(GlyphFont::new(FontSource::Data(b"not a font"), 20.0).is_none());
        assert!(glyph_mask(FontSource::Data(b"not a font"), 20.0, 1, 0.0, 0.0, 0.0).is_none());
        assert!(glyph_outline(FontSource::Data(b"not a font"), 20.0, 1, 0.0).is_none());
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn non_macos_stub_returns_empty_results() {
    assert!(!yiyin_platform::has_font("Menlo-Regular"));
    assert!(yiyin_platform::font_tables("Menlo-Regular").is_none());
    assert!(yiyin_platform::fallback_font("PingFangSC-Regular", "ℤ").is_none());
    assert!(yiyin_platform::font_in_family("Menlo", false, false, 0.0, "A").is_none());
    assert!(
        yiyin_platform::glyph_mask(
            yiyin_platform::FontSource::System("Menlo-Regular"),
            20.0,
            1,
            0.0,
            0.0,
            0.0,
        )
        .is_none()
    );
    assert!(
        yiyin_platform::glyph_outline(
            yiyin_platform::FontSource::System("Menlo-Regular"),
            20.0,
            1,
            0.0,
        )
        .is_none()
    );
}

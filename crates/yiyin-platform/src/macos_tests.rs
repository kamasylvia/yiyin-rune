use super::*;

fn tag(bytes: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*bytes)
}

fn outline_points(command: &OutlineCommand) -> Vec<(f64, f64)> {
    match *command {
        OutlineCommand::MoveTo(x, y) | OutlineCommand::LineTo(x, y) => vec![(x, y)],
        OutlineCommand::QuadTo(x1, y1, x, y) => vec![(x1, y1), (x, y)],
        OutlineCommand::CurveTo(x1, y1, x2, y2, x, y) => vec![(x1, y1), (x2, y2), (x, y)],
        OutlineCommand::Close => Vec::new(),
    }
}

fn outlines_match(left: &[OutlineCommand], right: &[OutlineCommand]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(a, b)| {
            std::mem::discriminant(a) == std::mem::discriminant(b)
                && outline_points(a)
                    .iter()
                    .zip(outline_points(b))
                    .all(|((ax, ay), (bx, by))| (ax - bx).abs() <= 1e-9 && (ay - by).abs() <= 1e-9)
        })
}

#[expect(unsafe_code, reason = "测试里直接调 CTFontCreateWithName 作对照组")]
fn named_font(name: &str, size: f64) -> CFRetained<CTFont> {
    let name = cf_string(name);
    // SAFETY: name 是有效的 CFString；空矩阵指针表示单位矩阵。
    unsafe { CTFont::with_name(&name, size, ptr::null::<CGAffineTransform>()) }
}

#[expect(unsafe_code, reason = "测试里读 CTFont 的 PostScript 名")]
fn postscript_name(font: &CTFont) -> String {
    // SAFETY: font 是 CoreText 返回的有效字体引用。
    unsafe { font.post_script_name() }.to_string()
}

#[expect(
    unsafe_code,
    reason = "测试里调 CTFontGetGlyphsForCharacters 把汉字映射到字形号"
)]
fn glyph_for(font: &CTFont, ch: char) -> u16 {
    let mut units = [0u16; 2];
    let encoded = ch.encode_utf16(&mut units);
    let mut glyphs = [0u16; 2];
    let count = isize::try_from(encoded.len()).unwrap_or(0);
    let units_ptr = std::ptr::NonNull::from(&mut units[0]);
    let glyphs_ptr = std::ptr::NonNull::from(&mut glyphs[0]);
    // SAFETY: units 与 glyphs 都是长度 2 的可写数组，count 不超过 2。
    let _ = unsafe { font.glyphs_for_characters(units_ptr, glyphs_ptr, count) };
    glyphs[0]
}

#[test]
fn font_lookup_and_tables() {
    assert!(has_font("Menlo-Regular"));
    assert!(!has_font("NoSuchFont-XYZ"));
    let tables = font_tables("Menlo-Regular").expect("Menlo 是系统字体");
    assert!(tables.iter().any(|(t, _)| *t == tag(b"head")));
    assert!(tables.iter().any(|(t, _)| *t == tag(b"morx")));
    assert!(font_tables("NoSuchFont-XYZ").is_none());
}

#[test]
fn fallback_font_returns_traits_and_handles_no_coverage() {
    let menlo = fallback_font("PingFangSC-Regular", "ℤ").expect("ℤ 有系统回退");
    assert_eq!(menlo.family, "Menlo");
    assert_eq!(menlo.postscript_name, "Menlo-Regular");
    assert!(!menlo.bold);
    assert!(!menlo.italic);
    let korean = fallback_font("PingFangSC-Semibold", "한").expect("한 有系统回退");
    assert_eq!(korean.family, "Apple SD Gothic Neo");
    assert_eq!(korean.postscript_name, "AppleSDGothicNeo-SemiBold");
    assert!(korean.bold);
    assert!(!korean.italic);
    let emoji = fallback_font("PingFangSC-Regular", "\u{1F600}").expect("emoji 回退");
    assert_eq!(emoji.family, "Apple Color Emoji");
    assert!(!emoji.bold);
    assert!(fallback_font("PingFangSC-Regular", "\u{10FFFF}").is_none());
    assert!(is_last_resort(".LastResort"));
    assert!(is_last_resort("LastResort"));
    assert!(!is_last_resort("Menlo"));
}

#[test]
fn pingfang_outline_skew_shifts_x_by_y() {
    let font = GlyphFont::new(FontSource::System("PingFangSC-Regular"), 22.022)
        .expect("PingFang SC 应可建字体");
    let mut gids = Vec::new();
    for gid in 1..=800_u16 {
        if font.mask(gid, 0.0, 0.0, 0.0).is_some() {
            gids.push(gid);
            if gids.len() == 5 {
                break;
            }
        }
    }
    assert!(gids.len() >= 3, "应找到有墨迹的字形");
    for gid in gids {
        let plain = font.outline(gid, 0.0).expect("直体轮廓");
        let skewed = font.outline(gid, 0.25).expect("斜体轮廓");
        assert_eq!(plain.len(), skewed.len(), "gid {gid} 命令数");
        for (a, b) in plain.iter().zip(skewed.iter()) {
            assert_eq!(
                std::mem::discriminant(a),
                std::mem::discriminant(b),
                "gid {gid} 命令类型"
            );
            let pa = outline_points(a);
            let pb = outline_points(b);
            assert_eq!(pa.len(), pb.len());
            for ((px, py), (sx, sy)) in pa.into_iter().zip(pb) {
                assert!(
                    (py - sy).abs() <= 1e-9,
                    "gid {gid} 的 y 应相同：直体 {py}，斜体 {sy}"
                );
                assert!(
                    ((sx - px) - py).abs() <= 1e-9,
                    "gid {gid} 的斜体 x − 直体 x 应等于直体 y：直体 ({px}, {py})，斜体 ({sx}, {sy})"
                );
            }
        }
    }
}

#[test]
fn pingfang_descriptor_font_matches_named_font() {
    let chars = [
        '永', '雨', '山', '水', '木', '火', '土', '金', '日', '月', '田', '口', '心', '手', '目',
        '耳', '足', '马', '鸟', '鱼',
    ];
    for size in [12.0, 22.022, 36.0] {
        let via_descriptor = GlyphFont::new(FontSource::System("PingFangSC-Regular"), size)
            .expect("PingFang SC 应可建字体");
        let via_name = GlyphFont {
            font: named_font("PingFangSC-Regular", size),
        };
        for ch in chars {
            let gid = glyph_for(&via_descriptor.font, ch);
            assert_ne!(gid, 0, "{ch} 应有字形");
            for skew in [0.0, 0.25] {
                assert!(
                    outlines_match(
                        &via_descriptor.outline(gid, skew).expect("描述符轮廓"),
                        &via_name.outline(gid, skew).expect("按名轮廓"),
                    ),
                    "{ch} 字号 {size} skew {skew} 的轮廓应相同"
                );
            }
            for sub_x in [0.0, 0.25, 0.5, 0.75] {
                for sub_y in [0.0, 0.5] {
                    for skew in [0.0, 0.25] {
                        let a = via_descriptor.mask(gid, sub_x, sub_y, skew);
                        let b = via_name.mask(gid, sub_x, sub_y, skew);
                        assert_eq!(
                            a, b,
                            "{ch} gid {gid} 字号 {size} sub_x {sub_x} sub_y {sub_y} skew {skew} 的掩码应相同"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn named_font_falls_back_for_non_pingfang() {
    let helvetica = named_ct_font("Helvetica", 22.022);
    assert_eq!(postscript_name(&helvetica), "Helvetica");
}

#[test]
fn named_font_falls_back_for_missing_pingfang_face() {
    let missing = GlyphFont::new(FontSource::System("PingFangNoSuchFace"), 22.022)
        .expect("缺面时落到系统替补");
    let direct = GlyphFont {
        font: named_font("PingFangNoSuchFace", 22.022),
    };
    assert_eq!(
        postscript_name(&missing.font),
        postscript_name(&direct.font)
    );
    assert!(outlines_match(
        &missing.outline(1, 0.0).unwrap_or_default(),
        &direct.outline(1, 0.0).unwrap_or_default(),
    ));
    assert_eq!(
        missing.mask(1, 0.0, 0.0, 0.0),
        direct.mask(1, 0.0, 0.0, 0.0)
    );
}

#[test]
fn font_in_family_matches_traits_and_coverage() {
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
        font_in_family("NoSuchFamilyXYZ", false, false, 0.0, ""),
        None
    );
    assert_eq!(font_in_family("Menlo", false, false, 0.0, "한"), None);
    assert_eq!(
        font_in_family("Menlo", false, false, 0.0, "\u{1F600}"),
        None
    );
    assert_eq!(
        font_in_family("Apple Color Emoji", false, false, 0.0, "\u{1F600}"),
        Some("AppleColorEmoji".to_string())
    );
    assert_eq!(
        font_in_family("Menlo", false, false, 0.0, ""),
        Some("Menlo-Regular".to_string())
    );
}

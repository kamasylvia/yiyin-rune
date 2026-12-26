//! 通过 `framing-core` 公开接口覆盖字体簿、CSS 字体串解析与测量的边界路径。

use std::fs;
use std::path::{Path, PathBuf};

use framing_core::font::{FontBook, FontData, SystemFonts, parse_font};
use framing_core::text::measure::measure;

fn font_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font")
}

#[expect(
    clippy::expect_used,
    reason = "集成测试辅助函数创建临时目录失败时应中止测试"
)]
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("yiyin-t6a-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("创建临时目录");
    dir
}

fn ttc_bytes(base: u32, tags: &[&[u8; 4]]) -> Vec<u8> {
    let mut bytes = vec![0u8; 16];
    bytes[0..4].copy_from_slice(b"ttcf");
    bytes[12..16].copy_from_slice(&base.to_be_bytes());
    if base as usize > bytes.len() {
        return bytes;
    }
    bytes.resize(base as usize, 0);
    bytes.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    let Ok(count) = u16::try_from(tags.len()) else {
        return bytes;
    };
    bytes.extend_from_slice(&count.to_be_bytes());
    bytes.extend_from_slice(&[0u8; 6]);
    for tag in tags {
        bytes.extend_from_slice(*tag);
        bytes.extend_from_slice(&[0u8; 12]);
    }
    bytes
}

#[test]
fn parse_font_public_edges() {
    let bold_italic = parse_font("bold italic 15.014999999999999px PingFang SC, Menlo");
    assert!(bold_italic.bold);
    assert!(bold_italic.italic);
    assert_eq!(bold_italic.size, 15.01);
    assert_eq!(
        bold_italic.families,
        vec!["PingFang SC".to_string(), "Menlo".to_string()]
    );
    assert_eq!(parse_font("30.029999999999998px A").size, 30.03);
    let no_size = parse_font("Bold-ish Family, Other");
    assert_eq!(no_size.size, 0.0);
    assert_eq!(no_size.families, vec!["Bold-ish Family", "Other"]);
    assert_eq!(parse_font("12.px A").size, 0.0);
    assert_eq!(parse_font("12.5 A").size, 0.0);
    assert_eq!(parse_font(".5px A").size, 0.0);
    assert_eq!(parse_font("abcpx A").size, 0.0);
    assert_eq!(parse_font("italic 12px A").size, 12.0);
}

#[test]
fn public_font_book_paths_and_measure_edges() {
    let fred_path = font_dir().join("FrederickatheGreat.ttf");
    let fred_bytes = fs::read(&fred_path).expect("读内置字体");
    let neoneon_path = font_dir().join("Neoneon.otf");

    let mut book = FontBook::empty();
    assert!(
        book.add_font("Missing", Path::new("/no/such/font.ttf"))
            .is_err()
    );
    book.add_font("CustomNeoneon", &neoneon_path)
        .expect("自定义字体");
    let custom = measure(&book, "100.02px CustomNeoneon, PingFang SC", "AV");
    let single_a = measure(&book, "100.02px CustomNeoneon, PingFang SC", "A");
    let single_v = measure(&book, "100.02px CustomNeoneon, PingFang SC", "V");
    assert!(custom.width < single_a.width + single_v.width);

    let data = FontData {
        bytes: fred_bytes.clone(),
        index: 0,
    };
    book.insert_font("Fam", 400, data.clone());
    book.insert_font("Fam", 800, data.clone());
    book.insert_font("Fam", 400, data);
    assert_eq!(
        measure(&book, "20px Fam", "A").width,
        measure(&book, "20px Fam", "A").width
    );
    assert!(measure(&book, "bold 20px Fam", "A").width > 0.0);

    let only = FontData {
        bytes: fred_bytes.clone(),
        index: 0,
    };
    book.insert_font("Only700", 700, only);
    assert!(measure(&book, "20px Only700", "A").width > 0.0);

    book.insert_font(
        "Bad",
        400,
        FontData {
            bytes: Vec::new(),
            index: 0,
        },
    );
    assert!(measure(&book, "20px Bad", "A").width.is_finite());
    assert!(measure(&book, "bold 20px Bad, Fam", "A").width.is_finite());

    let default_book = FontBook::default();
    assert_eq!(
        measure(&default_book, "12px UnknownFamily", "abc"),
        Default::default()
    );
    let missing = FontBook::load(
        Path::new("/definitely/missing/font-dir"),
        &SystemFonts::empty(),
    );
    assert!(measure(&missing, "12px UnknownFamily", "abc") == Default::default());
}

#[test]
fn load_handles_crafted_and_malformed_neoneon_files() {
    let cases: Vec<Vec<u8>> = vec![
        ttc_bytes(16, &[b"kern", b"head"]),
        b"ttcf".to_vec(),
        ttc_bytes(u32::MAX, &[b"kern"]),
        ttc_bytes(8, &[b"kern"]),
        {
            let mut bytes = ttc_bytes(16, &[b"kern"]);
            bytes[20..22].copy_from_slice(&3u16.to_be_bytes());
            bytes
        },
        vec![0u8; 8],
    ];
    for (index, content) in cases.into_iter().enumerate() {
        let dir = temp_dir(&format!("ttc-{index}"));
        fs::write(dir.join("Neoneon.otf"), content).expect("写伪造字体");
        let book = FontBook::load(&dir, &SystemFonts::scan());
        assert!(measure(&book, "12px PingFang SC", "A").width.is_finite());
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn measure_public_branches_stay_finite() {
    let book = FontBook::load(&font_dir(), &SystemFonts::scan());
    assert_eq!(measure(&book, "12px PingFang SC", ""), Default::default());
    assert_eq!(
        measure(&book, "12px PingFang SC", "\u{200B}\u{FEFF}\u{00AD}"),
        Default::default()
    );
    assert_eq!(
        measure(&book, "12px UnknownFamily, Missing", "abc"),
        Default::default()
    );
    let cases = [
        ("bold 8px FrederickatheGreat", "M"),
        ("bold 40px FrederickatheGreat", "M"),
        ("bold 22.022px FrederickatheGreat", "M"),
        ("bold 100.02px PingFang SC, PingFang SC", "ℤ"),
        ("bold 100.02px PingFang SC, PingFang SC", "한"),
        ("100.02px PingFang SC, PingFang SC", "A\u{20DD}"),
        ("bold 100.02px FrederickatheGreat, PingFang SC", "한"),
        ("italic 18.018px PingFang SC, PingFang SC", "ℤ"),
        ("100.02px PingFang SC, PingFang SC", "\u{10FFFF}"),
        ("100.02px PingFang SC, PingFang SC", "\u{1F600}"),
        ("100.02px FrederickatheGreat", "\u{3000}"),
        (
            "20px PingFang SC",
            "é 中\u{0301}\u{200D}\u{1F600}\u{1F3FB}价",
        ),
        ("20px PingFang SC", "a\tb\nc\u{00A0}d"),
        ("20px PingFang SC", "a\u{200B}b"),
    ];
    for (font, text) in cases {
        let metrics = measure(&book, font, text);
        assert!(
            metrics.width.is_finite() && metrics.width >= 0.0,
            "{font} {text:?}"
        );
        assert!(metrics.left.is_finite(), "{font} {text:?}");
        assert!(metrics.right.is_finite(), "{font} {text:?}");
        assert!(metrics.ascent.is_finite(), "{font} {text:?}");
        assert!(metrics.descent.is_finite(), "{font} {text:?}");
    }
}

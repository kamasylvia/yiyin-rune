use std::path::Path;

use super::*;

fn font_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font")
}

fn book() -> FontBook {
    FontBook::load(&font_dir(), &SystemFonts::scan())
}

fn has_table(data: &[u8], tag: &[u8; 4]) -> bool {
    let count = usize::from(read_u16(data, 4).unwrap_or(0));
    (0..count).any(|i| data.get(12 + i * 16..12 + i * 16 + 4) == Some(tag.as_slice()))
}

#[test]
fn weight_traits_and_helpers() {
    assert_eq!(weight_trait(100), -0.8);
    assert_eq!(weight_trait(200), -0.6);
    assert_eq!(weight_trait(300), -0.4);
    assert_eq!(weight_trait(400), 0.0);
    assert_eq!(weight_trait(500), 0.23);
    assert_eq!(weight_trait(600), 0.3);
    assert_eq!(weight_trait(700), 0.4);
    assert_eq!(weight_trait(800), 0.56);
    assert_eq!(weight_trait(900), 0.62);
    assert_eq!(weight_trait(123), 0.0);
    assert_eq!(fallback_weight("Foo-SemiBold"), 600);
    assert_eq!(fallback_weight("Foo-Demibold"), 600);
    assert_eq!(fallback_weight("Foo-Bold"), 700);
    assert_eq!(fallback_weight("Foo-Regular"), 400);
    assert_eq!(read_u16(&[1, 2], 0), Some(0x0102));
    assert_eq!(read_u16(&[1], 0), None);
    assert_eq!(postscript_from_names(&[], 0, "Fallback"), "Fallback");
    let bytes = fs::read(font_dir().join("FrederickatheGreat.ttf")).expect("读字体");
    assert_eq!(
        postscript_from_names(&bytes, 0, "Fallback"),
        "FrederickatheGreat-Regular"
    );
    assert_eq!(head_style(&[], 0), (false, false));
}

#[test]
fn load_skips_missing_files_and_renames_only_neoneon_kern() {
    let missing = FontBook::load(
        Path::new("/definitely/missing/font-dir"),
        &SystemFonts::scan(),
    );
    assert!(!missing.families.contains_key("Neoneon"));
    let book = book();
    assert!(book.families.contains_key("Neoneon"));
    let neoneon = book.families["Neoneon"][0].clone();
    assert!(has_table(&neoneon.data, b"krnX"));
    assert!(!has_table(&neoneon.data, b"kern"));
    assert!(!neoneon.bold_trait);
    assert!(!neoneon.italic_trait);
    let fred = &book.families["FrederickatheGreat"][0];
    assert!(!fred.uses_trak_path());
    let pingfang = &book.families["PingFang SC"];
    assert_eq!(pingfang.len(), 2);
    assert!(pingfang.iter().all(|face| face.uses_trak_path()));
}

#[test]
fn add_font_keeps_custom_kern_and_reports_errors() {
    let mut book = FontBook::empty();
    assert!(
        book.add_font("Missing", Path::new("/no/such/font.ttf"))
            .is_err()
    );
    book.add_font("CustomNeoneon", &font_dir().join("Neoneon.otf"))
        .expect("添加自定义字体");
    let face = &book.families["CustomNeoneon"][0];
    assert!(has_table(&face.data, b"kern"), "自定义字体不改名 kern");
    assert_eq!(face.postscript_name, "Neoneon");
    assert!(
        !book
            .select_face("CustomNeoneon", WeightRequest::Regular)
            .is_some_and(|(f, _)| f.known)
    );
}

#[test]
fn insert_font_replaces_same_weight_and_sorts_new_faces() {
    let bytes = fs::read(font_dir().join("FrederickatheGreat.ttf")).expect("读字体");
    let data = FontData { bytes, index: 0 };
    let mut book = FontBook::empty();
    book.insert_font("Fam", 400, data.clone());
    book.insert_font("Fam", 800, data.clone());
    assert_eq!(book.families["Fam"].len(), 2);
    assert_eq!(book.families["Fam"][0].weight, 400);
    assert_eq!(book.families["Fam"][1].weight, 800);
    book.insert_font("Fam", 400, data);
    assert_eq!(book.families["Fam"].len(), 2);
    assert!(
        book.select_face("Missing", WeightRequest::Regular)
            .is_none()
    );
}

#[test]
fn select_face_covers_weight_fallback_branches() {
    let book = book();
    let (bold_face, synthetic) = book
        .select_face("FrederickatheGreat", WeightRequest::Bold)
        .expect("粗体选中");
    assert!(synthetic);
    assert_eq!(bold_face.weight, 400);
    let (pf_bold, synthetic) = book
        .select_face("PingFang SC", WeightRequest::Bold)
        .expect("粗体选中");
    assert!(!synthetic);
    assert_eq!(pf_bold.postscript_name, "PingFangSC-Semibold");

    let bytes = fs::read(font_dir().join("FrederickatheGreat.ttf")).expect("读字体");
    let data = FontData { bytes, index: 0 };
    let mut custom = FontBook::empty();
    custom.insert_font("Only700", 700, data.clone());
    assert_eq!(
        custom
            .select_face("Only700", WeightRequest::Regular)
            .expect("回落")
            .0
            .weight,
        700
    );
    custom.insert_font("Heavy", 800, data.clone());
    custom.insert_font("Heavy", 400, data);
    assert_eq!(
        custom
            .select_face("Heavy", WeightRequest::Bold)
            .expect("选最重")
            .0
            .weight,
        800
    );
}

#[test]
fn fallback_face_caches_and_reads_weights_and_traits() {
    let book = book();
    assert!(book.fallback_face("NoSuchFont-XYZ", "None").is_none());
    assert!(book.fallback_face("NoSuchFont-XYZ", "None").is_none());
    let regular = book.fallback_face("Menlo-Regular", "Menlo").expect("Menlo");
    let regular_again = book.fallback_face("Menlo-Regular", "Menlo").expect("Menlo");
    assert!(Arc::ptr_eq(&regular, &regular_again));
    assert_eq!(regular.weight, 400);
    assert!(!regular.bold_trait);
    let bold = book
        .fallback_face("Menlo-Bold", "Menlo")
        .expect("Menlo Bold");
    assert_eq!(bold.weight, 700);
    assert!(bold.bold_trait);
    let italic = book
        .fallback_face("Menlo-Italic", "Menlo")
        .expect("Menlo Italic");
    assert!(italic.italic_trait);
    for (name, expected) in [
        ("AppleSDGothicNeo-SemiBold", 600),
        ("AppleSDGothicNeo-Light", 400),
        ("AppleSDGothicNeo-Medium", 400),
        ("AppleSDGothicNeo-Thin", 400),
    ] {
        let face = book
            .fallback_face(name, "Apple SD Gothic Neo")
            .expect("系统字体");
        assert_eq!(face.weight, expected, "{name}");
    }
}

#[test]
fn empty_book_and_invalid_face_data() {
    let default_book = FontBook::default();
    assert!(default_book.families.is_empty());
    let mut book = FontBook::empty();
    book.insert_font(
        "Bad",
        400,
        FontData {
            bytes: vec![],
            index: 0,
        },
    );
    let face = book
        .select_face("Bad", WeightRequest::Regular)
        .expect("插入空数据")
        .0;
    assert!(face.parsed().is_none());
    assert!(!face.uses_trak_path());
}

#[test]
#[expect(clippy::panic, reason = "测试要靠 panic 毒化缓存锁")]
fn poisoned_fallback_cache_still_loads() {
    let book = book();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = book.fallback.lock().expect("锁可用");
        panic!("毒化缓存锁");
    }));
    assert!(result.is_err());
    assert!(book.fallback_face("NoSuchFont-XYZ", "None").is_none());
}

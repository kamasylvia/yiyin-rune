//! 系统字体发现：三个平台同一条纯 Rust 路径（`fontdb` 索引 + 按文字系统的固定回退表）。
//!
//! 读文件只发生在 [`SystemFonts::scan`] 与 [`SystemFonts::load_dir`] 里；构造完成后所有
//! 查询都只碰进程内存里的字体索引，不开线程、不落盘（核心里不放数据库，`fontdb::Database`
//! 只是内存索引，扫描结果要不要做磁盘缓存由宿主决定）。
//!
//! 已知限制：彩色 emoji 走单色轮廓路线时没有墨迹——macOS 的 Apple Color Emoji 是 sbix
//! 位图、Windows 的 Segoe UI Emoji 是 COLR、Linux 的 Noto Color Emoji 是 CBDT，这条路线
//! 第一版不支持，会落到兜底里能覆盖它的单色字面，或者返回 `None`。

use std::path::Path;
use std::sync::{Arc, Mutex};

use unicode_script::UnicodeScript;

/// 需要从系统字面取出的表（四字节大端 tag），与平台层时代的 22 张表清单相同。
const FONT_TABLE_TAGS: [u32; 22] = [
    0x6865_6164, // head
    0x6868_6561, // hhea
    0x686d_7478, // hmtx
    0x6d61_7870, // maxp
    0x636d_6170, // cmap
    0x676c_7966, // glyf
    0x6c6f_6361, // loca
    0x4346_4620, // CFF
    0x4753_5542, // GSUB
    0x4750_4f53, // GPOS
    0x4744_4546, // GDEF
    0x7472_616b, // trak
    0x7362_6978, // sbix
    0x6b65_726e, // kern
    0x6b65_7278, // kerx
    0x6d6f_7278, // morx
    0x6d6f_7274, // mort
    0x616e_6b72, // ankr
    0x6665_6174, // feat
    0x7072_6f70, // prop
    0x6273_6c6e, // bsln
    0x6c63_6172, // lcar
];

/// 缺字时回退选出的系统字面及其粗斜特征。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackFont {
    /// 字族名（字面第一个英文族名），例如 `"Menlo"`。
    pub family: String,
    /// 该字面的 PostScript 名，例如 `"Menlo-Regular"`。
    pub postscript_name: String,
    /// OS/2 `usWeightClass ≥ 600`（与字体簿判粗体的规则一致）。
    pub bold: bool,
    /// OS/2 `fsSelection` 的斜体位或 `head.macStyle` 的斜体位。
    pub italic: bool,
}

/// 系统字体的内存索引；`Clone` 只克隆 `Arc`，共享同一份索引。
#[derive(Debug, Clone)]
pub struct SystemFonts {
    db: Arc<Mutex<fontdb::Database>>,
}

impl Default for SystemFonts {
    fn default() -> Self {
        Self::empty()
    }
}

impl SystemFonts {
    /// 扫系统字体目录建索引：`fontdb::Database::load_system_fonts()`，再补扫 fontdb 不扫的
    /// macOS FontServices 三个目录（存在才扫）。fontdb 0.24 已按前缀
    /// `com_apple_MobileAsset_Font` 覆盖 `/System/Library/AssetsV2` 下的按需下载字体。
    pub fn scan() -> Self {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        #[cfg(target_os = "macos")]
        {
            let base = "/System/Library/PrivateFrameworks/FontServices.framework/Versions/A/Resources/Fonts";
            for sub in ["ApplicationSupport", "Subsets", "Reserved"] {
                let dir = Path::new(base).join(sub);
                if dir.exists() {
                    db.load_fonts_dir(&dir);
                }
            }
        }
        Self {
            db: Arc::new(Mutex::new(db)),
        }
    }

    /// 没有系统字体的空索引，给测试与「只用内置字体」的场合。
    pub fn empty() -> Self {
        Self {
            db: Arc::new(Mutex::new(fontdb::Database::new())),
        }
    }

    /// 额外扫一个目录（给测试用）。
    pub fn load_dir(&mut self, dir: &Path) {
        if let Ok(mut db) = self.db.lock() {
            db.load_fonts_dir(dir);
        }
    }

    /// 字面数，报告与日志用。
    pub fn len(&self) -> usize {
        self.db.lock().map_or(0, |db| db.faces().count())
    }

    /// 索引是否为空。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 全部字族名（去重，按不区分大小写排序），给字体选择器用；索引为空时返回空。
    pub fn families(&self) -> Vec<String> {
        let Ok(db) = self.db.lock() else {
            return Vec::new();
        };
        let mut names: Vec<String> = db
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect();
        names.sort_by_key(|name| name.to_lowercase());
        names.dedup();
        names
    }

    /// 按 PostScript 名查这个字面在不在系统里。
    pub fn has(&self, postscript_name: &str) -> bool {
        self.face_id(postscript_name).is_some()
    }

    /// 取这个字面的表数据，形如 `(tag, bytes)`，tag 是四字节大端的 u32；
    /// 表不存在就不返回那一项。查不到字面时返回 `None`。
    pub fn tables(&self, postscript_name: &str) -> Option<Vec<(u32, Vec<u8>)>> {
        let id = self.face_id(postscript_name)?;
        self.with_face_data(id, |data, index| {
            let face = ttf_parser::Face::parse(data, index).ok()?;
            let raw = face.raw_face();
            let mut out = Vec::new();
            for tag in FONT_TABLE_TAGS {
                let tag_bytes = tag.to_be_bytes();
                if let Some(bytes) = raw.table(ttf_parser::Tag::from_bytes(&tag_bytes)) {
                    out.push((tag, bytes.to_vec()));
                }
            }
            Some(out)
        })
        .flatten()
    }

    /// 按字族与粗斜向系统要一个变体：`weight` 是归一化字重特征值
    /// （−1 到 1，常规 0.0），换算到 fontdb 的 100 到 900 后查询；粗体请求配小于 0.3 的
    /// 字重时按 700 去配，与平台层时代的规则一致。查到的字面必须覆盖 `text` 的全部字符，
    /// 否则返回 `None`。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "对外接口按任务书固定为 bold、italic 两个布尔参数"
    )]
    pub fn in_family(
        &self,
        family: &str,
        bold: bool,
        italic: bool,
        weight: f64,
        text: &str,
    ) -> Option<String> {
        let match_weight = if bold && weight < 0.3 { 0.4 } else { weight };
        let css_weight = core_weight_to_css(match_weight);
        let style = if italic {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        };
        let id = self.query(family, css_weight, style)?;
        if !self.covers(id, text) {
            return None;
        }
        let db = self.db.lock().ok()?;
        let face = db.face(id)?;
        Some(face.post_script_name.clone())
    }

    /// 按字族与粗斜向系统要一个变体的 PostScript 名，不检查文本覆盖。
    /// 给候选字面用：覆盖不到的字符在分运行阶段再逐个走回退队列。
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "与 in_family 的查询口径一致，两个布尔参数分别是粗体与斜体请求"
    )]
    pub fn postscript_in_family(&self, family: &str, bold: bool, italic: bool) -> Option<String> {
        let css_weight = core_weight_to_css(if bold { 0.4 } else { 0.0 });
        let style = if italic {
            fontdb::Style::Italic
        } else {
            fontdb::Style::Normal
        };
        let id = self.query(family, css_weight, style)?;
        let db = self.db.lock().ok()?;
        Some(db.face(id)?.post_script_name.clone())
    }

    /// 缺字回退：基准字面覆盖 `text` 全部字符时返回基准字面本身；否则看第一个不被基准
    /// 覆盖的字符定文字系统，按平台候选字族依次找第一个覆盖 `text` 全部字符的字面；
    /// 都找不到时遍历库里全部字面（同一字族里优先常规字重）取第一个覆盖者；
    /// 都没有才返回 `None`。
    pub fn fallback(&self, base_postscript_name: &str, text: &str) -> Option<FallbackFont> {
        let base_id = self
            .face_id(base_postscript_name)
            .filter(|&id| !self.is_last_resort(id));
        if let Some(id) = base_id
            && self.covers(id, text)
        {
            return self.fallback_font_of(id);
        }
        let bucket_char = self
            .bucket_char(base_id, text)
            .unwrap_or_else(|| text.chars().next().unwrap_or('\0'));
        if text.is_empty() {
            return None;
        }
        for family in bucket_candidates(bucket_of(bucket_char)) {
            if let Some(id) = self.query(family, 400, fontdb::Style::Normal)
                && !self.is_last_resort(id)
                && self.covers(id, text)
            {
                return self.fallback_font_of(id);
            }
        }
        self.universal_fallback(text)
    }

    /// 按 PostScript 名找字面号（内部用，给 `GlyphFont` 按系统来源取数）。
    pub(crate) fn face_id(&self, postscript_name: &str) -> Option<fontdb::ID> {
        let db = self.db.lock().ok()?;
        db.faces()
            .find(|face| face.post_script_name == postscript_name)
            .map(|face| face.id)
    }

    /// 在字面数据上执行闭包（内部用）；文件读失败或字面不存在时返回 `None`。
    pub(crate) fn with_face_data<T>(
        &self,
        id: fontdb::ID,
        f: impl FnOnce(&[u8], u32) -> T,
    ) -> Option<T> {
        let db = self.db.lock().ok()?;
        db.with_face_data(id, f)
    }

    /// 这个字面是否覆盖 `text` 的全部字符（cmap 里有非 0 字形号）。
    pub(crate) fn covers(&self, id: fontdb::ID, text: &str) -> bool {
        self.with_face_data(id, |data, index| {
            let Ok(face) = ttf_parser::Face::parse(data, index) else {
                return false;
            };
            text.chars()
                .all(|ch| face.glyph_index(ch).is_some_and(|gid| gid.0 != 0))
        })
        .unwrap_or(false)
    }

    fn query(&self, family: &str, weight: u16, style: fontdb::Style) -> Option<fontdb::ID> {
        let db = self.db.lock().ok()?;
        db.query(&fontdb::Query {
            families: &[fontdb::Family::Name(family)],
            weight: fontdb::Weight(weight),
            stretch: fontdb::Stretch::Normal,
            style,
        })
    }

    fn is_last_resort(&self, id: fontdb::ID) -> bool {
        let Ok(db) = self.db.lock() else {
            return false;
        };
        let Some(face) = db.face(id) else {
            return false;
        };
        face.post_script_name == "LastResort"
            || face
                .families
                .iter()
                .any(|(name, _)| name == ".LastResort" || name == "LastResort")
    }

    fn fallback_font_of(&self, id: fontdb::ID) -> Option<FallbackFont> {
        let (family, postscript_name) = {
            let db = self.db.lock().ok()?;
            let face = db.face(id)?;
            let family = face
                .families
                .first()
                .map(|(name, _)| name.clone())
                .unwrap_or_default();
            (family, face.post_script_name.clone())
        };
        let (bold, italic) = self
            .with_face_data(id, |data, index| {
                let Ok(face) = ttf_parser::Face::parse(data, index) else {
                    return (false, false);
                };
                let raw = face.raw_face();
                let weight_class = raw
                    .table(ttf_parser::Tag::from_bytes(b"OS/2"))
                    .and_then(|os2| read_u16(os2, 4))
                    .unwrap_or(0);
                let fs_italic = raw
                    .table(ttf_parser::Tag::from_bytes(b"OS/2"))
                    .and_then(|os2| read_u16(os2, 62))
                    .is_some_and(|flags| flags & 0x01 != 0);
                let mac_italic = raw
                    .table(ttf_parser::Tag::from_bytes(b"head"))
                    .and_then(|head| read_u16(head, 44))
                    .is_some_and(|style| style & 0x02 != 0);
                (weight_class >= 600, fs_italic | mac_italic)
            })
            .unwrap_or((false, false));
        Some(FallbackFont {
            family,
            postscript_name,
            bold,
            italic,
        })
    }

    /// 第一个不被基准字面覆盖的字符；基准不存在时取第一个字符。
    fn bucket_char(&self, base_id: Option<fontdb::ID>, text: &str) -> Option<char> {
        match base_id {
            Some(id) => text.chars().find(|&ch| {
                !self
                    .with_face_data(id, |data, index| {
                        ttf_parser::Face::parse(data, index)
                            .ok()
                            .is_some_and(|face| face.glyph_index(ch).is_some_and(|g| g.0 != 0))
                    })
                    .unwrap_or(false)
            }),
            None => text.chars().next(),
        }
    }

    fn universal_fallback(&self, text: &str) -> Option<FallbackFont> {
        let ids: Vec<fontdb::ID> = {
            let db = self.db.lock().ok()?;
            db.faces().map(|face| face.id).collect()
        };
        let mut first: Option<fontdb::ID> = None;
        for id in ids {
            if self.is_last_resort(id) || !self.covers(id, text) {
                continue;
            }
            if first.is_none() {
                let weight = self.face_weight(id).unwrap_or(400);
                if weight == 400 {
                    return self.fallback_font_of(id);
                }
                first = Some(id);
                continue;
            }
            // 同一字族里优先常规字重：第一个覆盖字面非 400 时，只在它的字族里再找 400。
            let first_id = first?;
            if self.same_first_family(first_id, id) && self.face_weight(id) == Some(400) {
                return self.fallback_font_of(id);
            }
        }
        first.and_then(|id| self.fallback_font_of(id))
    }

    fn face_weight(&self, id: fontdb::ID) -> Option<u16> {
        let db = self.db.lock().ok()?;
        db.face(id).map(|face| face.weight.0)
    }

    fn same_first_family(&self, a: fontdb::ID, b: fontdb::ID) -> bool {
        let Ok(db) = self.db.lock() else {
            return false;
        };
        let name = |id: fontdb::ID| {
            db.face(id)
                .and_then(|face| face.families.first())
                .map(|(name, _)| name.clone())
        };
        name(a).is_some() && name(a) == name(b)
    }
}

/// 归一化字重特征值换算到 CSS 100–900：公开对应点
/// 300/−0.4、400/0、500/0.23、600/0.3、700/0.4、800/0.56、900/0.62，中间线性插值；
/// 端点外钳制到 100 与 900（100/−0.8、200/−0.6 与字体簿现有的反向换算表一致）。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "插值结果落在 100..=900 的正数区间，round 后转 u16 不越界也不丢符号"
)]
fn core_weight_to_css(weight: f64) -> u16 {
    const POINTS: [(f64, f64); 9] = [
        (-0.8, 100.0),
        (-0.6, 200.0),
        (-0.4, 300.0),
        (0.0, 400.0),
        (0.23, 500.0),
        (0.3, 600.0),
        (0.4, 700.0),
        (0.56, 800.0),
        (0.62, 900.0),
    ];
    if weight <= POINTS[0].0 {
        return 100;
    }
    for pair in POINTS.windows(2) {
        let (lo_x, lo_y) = pair[0];
        let (hi_x, hi_y) = pair[1];
        if weight <= hi_x {
            let t = (weight - lo_x) / (hi_x - lo_x);
            return (lo_y + t * (hi_y - lo_y)).round() as u16;
        }
    }
    900
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

/// 回退分桶：汉字（含 CJK 标点与全角形式）、假名、谚文、其它一切。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bucket {
    Han,
    Kana,
    Hangul,
    Other,
}

/// CJK 标点与全角形式并入汉字桶：不这样做，全角逗号会被等宽的日文字体接走。
fn is_cjk_punct_or_fullwidth(ch: char) -> bool {
    matches!(ch,
        '\u{3000}'..='\u{303F}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF00}'..='\u{FF60}'
        | '\u{FFE0}'..='\u{FFE6}')
}

fn bucket_of(ch: char) -> Bucket {
    if is_cjk_punct_or_fullwidth(ch) {
        return Bucket::Han;
    }
    match ch.script() {
        unicode_script::Script::Han => Bucket::Han,
        unicode_script::Script::Hiragana | unicode_script::Script::Katakana => Bucket::Kana,
        unicode_script::Script::Hangul => Bucket::Hangul,
        _ => Bucket::Other,
    }
}

/// 按文字系统与本平台取候选字族（第一版固定表，三平台各自的系统默认字体）：
/// macOS 取 PingFang SC / Hiragino Sans / Apple SD Gothic Neo / 系统界面字体；
/// Windows 取 Microsoft YaHei / Yu Gothic、Meiryo / Malgun Gothic / Segoe UI；
/// Linux 与其它平台取 Noto Sans CJK 各简繁日韩变体、Source Han Sans SC、
/// WenQuanYi Micro Hei、Noto Sans 与 DejaVu Sans。
fn bucket_candidates(bucket: Bucket) -> &'static [&'static str] {
    match (bucket, std::env::consts::OS) {
        (Bucket::Han, "macos") => &["PingFang SC"],
        (Bucket::Han, "windows") => &["Microsoft YaHei"],
        (Bucket::Han, _) => &[
            "Noto Sans CJK SC",
            "Source Han Sans SC",
            "WenQuanYi Micro Hei",
        ],
        (Bucket::Kana, "macos") => &["Hiragino Sans"],
        (Bucket::Kana, "windows") => &["Yu Gothic", "Meiryo"],
        (Bucket::Kana, _) => &["Noto Sans CJK JP"],
        (Bucket::Hangul, "macos") => &["Apple SD Gothic Neo"],
        (Bucket::Hangul, "windows") => &["Malgun Gothic"],
        (Bucket::Hangul, _) => &["Noto Sans CJK KR"],
        // macOS 自身的回退链对这类字符选的就是 Menlo（遗留成品由 Chromium 112 经
        // CoreText 回退，量到的宽度就是 Menlo 的前进宽）；Menlo 是 macOS 自带字体，
        // 各机结果确定，不像兜底遍历随装机字体而变；排在 Helvetica Neue 之后只接它
        // 不覆盖的字符，对其余逐位相同或系统回退的对照没有影响。
        (Bucket::Other, "macos") => &[".AppleSystemUIFont", "Helvetica Neue", "Menlo"],
        (Bucket::Other, "windows") => &["Segoe UI"],
        (Bucket::Other, _) => &["Noto Sans", "DejaVu Sans"],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FaceSpec<'a> {
        families: &'a [&'a str],
        postscript_name: &'a str,
        weight: u16,
        style: fontdb::Style,
    }

    fn face<'a>(families: &'a [&'a str], postscript_name: &'a str, weight: u16) -> FaceSpec<'a> {
        FaceSpec {
            families,
            postscript_name,
            weight,
            style: fontdb::Style::Normal,
        }
    }

    fn face_with_style<'a>(
        families: &'a [&'a str],
        postscript_name: &'a str,
        weight: u16,
        style: fontdb::Style,
    ) -> FaceSpec<'a> {
        FaceSpec {
            families,
            postscript_name,
            weight,
            style,
        }
    }

    fn system_from_specs(specs: &[FaceSpec<'_>]) -> SystemFonts {
        let bytes: &'static [u8] = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../web/assets/font/千图小兔体.ttf"
        ));
        let source = fontdb::Source::Binary(Arc::new(bytes.to_vec()));
        let mut db = fontdb::Database::new();
        for spec in specs {
            db.push_face_info(fontdb::FaceInfo {
                id: fontdb::ID::dummy(),
                source: source.clone(),
                index: 0,
                families: spec
                    .families
                    .iter()
                    .map(|name| ((*name).to_owned(), fontdb::Language::English_UnitedStates))
                    .collect(),
                post_script_name: spec.postscript_name.to_owned(),
                style: spec.style,
                weight: fontdb::Weight(spec.weight),
                stretch: fontdb::Stretch::Normal,
                monospaced: false,
            });
        }
        SystemFonts {
            db: Arc::new(Mutex::new(db)),
        }
    }

    #[test]
    fn core_weight_to_css_matches_public_points() {
        assert_eq!(core_weight_to_css(-0.8), 100);
        assert_eq!(core_weight_to_css(-0.4), 300);
        assert_eq!(core_weight_to_css(0.0), 400);
        assert_eq!(core_weight_to_css(0.23), 500);
        assert_eq!(core_weight_to_css(0.3), 600);
        assert_eq!(core_weight_to_css(0.4), 700);
        assert_eq!(core_weight_to_css(0.56), 800);
        assert_eq!(core_weight_to_css(0.62), 900);
        assert_eq!(core_weight_to_css(0.115), 450);
        assert_eq!(core_weight_to_css(-1.0), 100);
        assert_eq!(core_weight_to_css(1.0), 900);
    }

    #[test]
    fn bucket_of_classifies_scripts_and_cjk() {
        assert_eq!(bucket_of('永'), Bucket::Han);
        assert_eq!(bucket_of('、'), Bucket::Han);
        assert_eq!(bucket_of('Ａ'), Bucket::Han);
        assert_eq!(bucket_of('あ'), Bucket::Kana);
        assert_eq!(bucket_of('ア'), Bucket::Kana);
        assert_eq!(bucket_of('한'), Bucket::Hangul);
        assert_eq!(bucket_of('Ж'), Bucket::Other);
        assert_eq!(bucket_of('Ω'), Bucket::Other);
    }

    #[test]
    fn families_from_index_are_deduped_and_sorted() {
        assert!(SystemFonts::empty().families().is_empty());

        let system = system_from_specs(&[
            face(&["Beta Serif"], "BetaSerif-Regular", 400),
            face(&["Beta Serif"], "BetaSerif-Bold", 700),
            face(&["Alpha Sans"], "AlphaSans-Bold", 700),
            face(&["Alpha Sans"], "AlphaSans-Regular", 400),
        ]);
        assert_eq!(system.families(), ["Alpha Sans", "Beta Serif"]);
    }

    #[test]
    fn load_dir_finds_builtin_faces_and_in_family() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        let mut system = SystemFonts::empty();
        assert!(system.is_empty());
        system.load_dir(&dir);
        assert!(!system.is_empty());
        assert!(system.has("FrederickatheGreat-Regular"));
        assert!(!system.has("NoSuchFont-XYZ"));
        assert_eq!(
            system.in_family("Fredericka the Great", false, false, 0.0, "A"),
            Some("FrederickatheGreat-Regular".to_string())
        );
        assert_eq!(
            system.in_family("Fredericka the Great", false, false, 0.0, "永"),
            None
        );
        let tables = system
            .tables("FrederickatheGreat-Regular")
            .expect("内置字面应有表");
        assert!(
            tables
                .iter()
                .any(|(tag, _)| *tag == u32::from_be_bytes(*b"head")),
            "head 表应在清单里"
        );
        assert!(system.tables("NoSuchFont-XYZ").is_none());
        let fb = system
            .fallback("FrederickatheGreat-Regular", "永")
            .expect("库里应有覆盖汉字的字面（内置字体目录本身）");
        assert!(!fb.bold && !fb.italic);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn pingfang_faces_found_after_scan() {
        let system = SystemFonts::scan();
        assert!(
            system.has("PingFangSC-Regular"),
            "PingFangSC-Regular 应可找到"
        );
        assert!(
            system.has("PingFangSC-Medium"),
            "PingFangSC-Medium 应可找到"
        );
    }

    #[test]
    fn system_fallback_picks_covering_font() {
        let system = SystemFonts::scan();
        println!("SystemFonts::scan 字面数 {}", system.len());
        // 基准用内置字体（不在系统库里），逐个样例字符问回退选谁。
        let samples: [(&str, char); 10] = [
            ("常用汉字", '永'),
            ("生僻字", '龘'),
            ("平假名", 'あ'),
            ("片假名", 'ア'),
            ("谚文音节", '한'),
            ("西里尔字母", 'Ж'),
            ("希腊字母", 'Ω'),
            ("带声调的拉丁字母", 'ό'),
            ("CJK 标点", '、'),
            ("全角字符", 'Ａ'),
        ];
        for (label, ch) in samples {
            let text = ch.to_string();
            match system.fallback("FrederickatheGreat-Regular", &text) {
                Some(face) => {
                    println!(
                        "{label} U+{:04X} -> {} ({})",
                        ch as u32, face.postscript_name, face.family
                    );
                    assert!(
                        system.has(&face.postscript_name),
                        "{label} 选到的字面 {} 应在本机库里",
                        face.postscript_name
                    );
                    let id = system
                        .face_id(&face.postscript_name)
                        .expect("选到的字面应能按名找回");
                    assert!(
                        system.covers(id, &text),
                        "{label} 选到的 {} 应覆盖该字符",
                        face.postscript_name
                    );
                }
                None => {
                    println!(
                        "{label} U+{:04X} -> None（本机无字体覆盖，样例记缺）",
                        ch as u32
                    );
                }
            }
        }
    }

    #[test]
    fn fallback_empty_text_and_dummy_id_return_none() {
        let system = SystemFonts::empty();
        assert_eq!(system.fallback("NoSuchFont-XYZ", ""), None);
        assert!(!system.is_last_resort(fontdb::ID::dummy()));
        assert!(!system.same_first_family(fontdb::ID::dummy(), fontdb::ID::dummy()));
        assert_eq!(system.fallback_font_of(fontdb::ID::dummy()), None);
    }

    #[test]
    #[expect(clippy::panic, reason = "测试故意 panic 以毒化本测试独立实例的互斥锁")]
    fn poisoned_lock_degrades_defensive_paths() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        let mut system = SystemFonts::empty();
        system.load_dir(&dir);
        let id = system
            .face_id("FrederickatheGreat-Regular")
            .expect("内置字面应能按名找回");
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = system.db.lock().expect("毒化前锁可用");
            panic!("故意毒化互斥锁");
        }));
        assert!(poisoned.is_err(), "catch_unwind 应捕到测试端 panic");
        system.load_dir(&dir);
        assert!(!system.is_last_resort(id));
        assert!(!system.same_first_family(id, id));
    }

    #[test]
    fn universal_fallback_takes_single_non_regular_covering_face() {
        let system = system_from_specs(&[face(&["T6x3 Single"], "T6x3Single-700", 700)]);
        let fb = system
            .fallback("NoSuchFont-XYZ", "永")
            .expect("唯一覆盖字面应返回");
        assert_eq!(fb.family, "T6x3 Single");
        assert_eq!(fb.postscript_name, "T6x3Single-700");
    }

    #[test]
    fn universal_fallback_prefers_same_family_regular_face() {
        let system = system_from_specs(&[
            face(&["T6x3 Family A"], "T6x3FamilyA-700", 700),
            face(&["T6x3 Family A"], "T6x3FamilyA-400", 400),
        ]);
        let fb = system
            .fallback("NoSuchFont-XYZ", "永")
            .expect("同族常规字重应返回");
        assert_eq!(fb.family, "T6x3 Family A");
        assert_eq!(fb.postscript_name, "T6x3FamilyA-400");
    }

    #[test]
    fn universal_fallback_keeps_first_when_same_family_lacks_regular() {
        let system = system_from_specs(&[
            face(&["T6x3 Family B"], "T6x3FamilyB-700", 700),
            face(&["T6x3 Family B"], "T6x3FamilyB-500", 500),
        ]);
        let fb = system
            .fallback("NoSuchFont-XYZ", "永")
            .expect("应返回第一个覆盖字面");
        assert_eq!(fb.family, "T6x3 Family B");
        assert_eq!(fb.postscript_name, "T6x3FamilyB-700");
    }

    #[test]
    fn universal_fallback_rejects_regular_face_from_other_family() {
        let system = system_from_specs(&[
            face(&["T6x3 Family C"], "T6x3FamilyC-700", 700),
            face(&["T6x3 Family D"], "T6x3FamilyD-400", 400),
        ]);
        let fb = system
            .fallback("NoSuchFont-XYZ", "永")
            .expect("应返回第一个覆盖字面");
        assert_eq!(fb.family, "T6x3 Family C");
        assert_eq!(fb.postscript_name, "T6x3FamilyC-700");
    }

    #[test]
    fn last_resort_family_name_matches_both_spellings() {
        let system = system_from_specs(&[
            face(&["T6x3 Dot", ".LastResort"], "T6x3Dot-400", 400),
            face(&["T6x3 Plain", "LastResort"], "T6x3Plain-400", 400),
        ]);
        let dot_id = system
            .face_id("T6x3Dot-400")
            .expect("应找到 .LastResort 字面");
        let plain_id = system
            .face_id("T6x3Plain-400")
            .expect("应找到 LastResort 字面");
        assert!(system.is_last_resort(dot_id));
        assert!(system.is_last_resort(plain_id));
    }

    #[test]
    fn fallback_candidate_loop_skips_last_resort_face() {
        let candidate = bucket_candidates(Bucket::Han)[0];
        let system = system_from_specs(&[
            face(&[candidate, "LastResort"], "T6x3Candidate-400", 400),
            face(&["T6x3 Cover"], "T6x3Cover-400", 400),
        ]);
        let fb = system
            .fallback("NoSuchFont-XYZ", "永")
            .expect("应跳过 LastResort 候选后由兜底遍历取到正常字面");
        assert_eq!(fb.postscript_name, "T6x3Cover-400");
    }

    #[test]
    fn fallback_font_of_invalid_font_bytes_defaults_flags() {
        let mut db = fontdb::Database::new();
        let id = db.push_face_info(fontdb::FaceInfo {
            id: fontdb::ID::dummy(),
            source: fontdb::Source::Binary(Arc::new(vec![0u8; 16])),
            index: 0,
            families: vec![(
                "T6x3 Broken".to_owned(),
                fontdb::Language::English_UnitedStates,
            )],
            post_script_name: "T6x3Broken-Regular".to_owned(),
            style: fontdb::Style::Normal,
            weight: fontdb::Weight(400),
            stretch: fontdb::Stretch::Normal,
            monospaced: false,
        });
        let system = SystemFonts {
            db: Arc::new(Mutex::new(db)),
        };
        let fb = system
            .fallback_font_of(id)
            .expect("坏字体字节仍应返回元数据");
        assert_eq!(fb.family, "T6x3 Broken");
        assert_eq!(fb.postscript_name, "T6x3Broken-Regular");
        assert!(!fb.bold);
        assert!(!fb.italic);
    }

    #[test]
    fn in_family_hits_bold_italic_and_covering_base() {
        let system = system_from_specs(&[
            face(&["T6x3 Family E"], "T6x3FamilyE-700", 700),
            face_with_style(
                &["T6x3 Family F"],
                "T6x3FamilyF-Italic",
                400,
                fontdb::Style::Italic,
            ),
        ]);
        assert_eq!(
            system.in_family("T6x3 Family E", true, false, 0.0, "永"),
            Some("T6x3FamilyE-700".to_string())
        );
        assert_eq!(
            system.in_family("T6x3 Family F", false, true, 0.0, "永"),
            Some("T6x3FamilyF-Italic".to_string())
        );
        let fb = system
            .fallback("T6x3FamilyE-700", "永")
            .expect("基准覆盖时应返回基准字面");
        assert_eq!(fb.postscript_name, "T6x3FamilyE-700");
    }
}

//! 字体簿：字体名到字体数据的映射，内置四族与系统 PingFang SC 的加载。

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::sfnt;
use super::system::SystemFonts;

/// 一个字面的字体文件字节与集合内的序号。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontData {
    /// 字体文件（单字体或 TTC/OTC 集合）的完整字节。
    pub bytes: Vec<u8>,
    /// 字体集合里的第几号字面；单字体文件为 0。
    pub index: u32,
}

/// 已装载的一个字面及其选取、整形所需的事实。
#[derive(Debug)]
pub(crate) struct Face {
    pub(crate) data: Vec<u8>,
    pub(crate) index: u32,
    pub(crate) family: String,
    pub(crate) postscript_name: String,
    pub(crate) weight: u16,
    pub(crate) weight_trait: f64,
    pub(crate) known: bool,
    pub(crate) bold_trait: bool,
    pub(crate) italic_trait: bool,
    /// 是否来自系统字体（用 PostScript 名走系统字体路径），而不是字体文件字节。
    pub(crate) system: bool,
}

/// 这个字面是否属于 Blink 的已知字面列表（前进宽度用公式给出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KnownFace {
    Known,
    Custom,
}

/// 是否剥离老式 `kern` 表（只有内置 Neoneon 剥离）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LegacyKern {
    Strip,
    Keep,
}

/// 选字面时请求的字重：CSS 常规或粗体。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WeightRequest {
    Regular,
    Bold,
}

/// 已知字面：四个内置字体、PingFang SC 的两个字面与 Menlo 的四个字面。
const KNOWN_POSTSCRIPT_NAMES: [&str; 10] = [
    "FrederickatheGreat-Regular",
    "Neoneon",
    "QTxiaotu",
    "Slidechunfeng-Regular",
    "PingFangSC-Regular",
    "PingFangSC-Semibold",
    "Menlo-Regular",
    "Menlo-Bold",
    "Menlo-Italic",
    "Menlo-BoldItalic",
];

/// 内置四个族：族名、文件名、PostScript 名。
const BUILTINS: [(&str, &str, &str); 4] = [
    ("春风楷", "春风楷.ttf", "Slidechunfeng-Regular"),
    ("千图小兔", "千图小兔体.ttf", "QTxiaotu"),
    (
        "FrederickatheGreat",
        "FrederickatheGreat.ttf",
        "FrederickatheGreat-Regular",
    ),
    ("Neoneon", "Neoneon.otf", "Neoneon"),
];

/// PingFang SC 的字面：字重与 PostScript 名。
const PINGFANG_FACES: [(u16, &str); 2] =
    [(400, "PingFangSC-Regular"), (600, "PingFangSC-Semibold")];

/// 字重到归一化字重特征的换算（公开对应见 `font::system` 的换算说明）。
fn weight_trait(weight: u16) -> f64 {
    match weight {
        100 => -0.8,
        200 => -0.6,
        300 => -0.4,
        400 => 0.0,
        500 => 0.23,
        600 => 0.3,
        700 => 0.4,
        800 => 0.56,
        900 => 0.62,
        _ => 0.0,
    }
}

fn is_known_postscript(name: &str) -> bool {
    KNOWN_POSTSCRIPT_NAMES.contains(&name)
}

/// 按 PostScript 名里的字重词估计系统字面的字重。
fn fallback_weight(postscript_name: &str) -> u16 {
    let lower = postscript_name.to_ascii_lowercase();
    if lower.contains("semibold") || lower.contains("demibold") {
        600
    } else if lower.contains("bold") {
        700
    } else {
        400
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset.checked_add(2)?)?;
    Some(u16::from_be_bytes([slice[0], slice[1]]))
}

/// 从 `head` 表的 macStyle 字段读粗体位（bit 0）与斜体位（bit 1）。
fn head_style(data: &[u8], index: u32) -> (bool, bool) {
    let Ok(face) = ttf_parser::Face::parse(data, index) else {
        return (false, false);
    };
    let style = face
        .raw_face()
        .table(ttf_parser::Tag::from_bytes(b"head"))
        .and_then(|head| read_u16(head, 44))
        .unwrap_or(0);
    (style & 1 != 0, style & 2 != 0)
}

/// 从字体 `name` 表读 PostScript 名；没有时按族名回退。
fn postscript_from_names(data: &[u8], index: u32, fallback: &str) -> String {
    let Ok(face) = ttf_parser::Face::parse(data, index) else {
        return fallback.to_string();
    };
    for name in face.names() {
        if name.name_id == 6
            && let Some(text) = name.to_string()
        {
            return text;
        }
    }
    fallback.to_string()
}

impl Face {
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "字面的全部元数据与数据都在构建时一次给定，保持单一构建入口"
    )]
    fn build(
        family: &str,
        weight: u16,
        postscript_name: &str,
        known: KnownFace,
        legacy_kern: LegacyKern,
        data: FontData,
        system: bool,
    ) -> Arc<Self> {
        // Chromium 112 不应用 Neoneon 的 `kern` 表，而新版整形器会应用；
        // 其它已知字面、系统字面与运行时加入的自定义字体都保留原样。
        let bytes = if legacy_kern == LegacyKern::Strip {
            sfnt::without_legacy_kern(data.bytes, data.index)
        } else {
            data.bytes
        };
        let (bold_trait, italic_trait) = head_style(&bytes, data.index);
        Arc::new(Self {
            data: bytes,
            index: data.index,
            family: family.to_string(),
            postscript_name: postscript_name.to_string(),
            weight,
            weight_trait: weight_trait(weight),
            known: known == KnownFace::Known,
            bold_trait,
            italic_trait,
            system,
        })
    }

    /// 解析出 `ttf-parser` 的字体视图（用于 cmap、hmtx 与轮廓查询）。
    pub(crate) fn parsed(&self) -> Option<ttf_parser::Face<'_>> {
        ttf_parser::Face::parse(&self.data, self.index).ok()
    }

    /// 这个字面是否走 `trak` 表的前进宽度来路（有 `trak` 且无 `sbix`）。
    pub(crate) fn uses_trak_path(&self) -> bool {
        let Some(face) = self.parsed() else {
            return false;
        };
        let raw = face.raw_face();
        raw.table(ttf_parser::Tag::from_bytes(b"trak")).is_some()
            && raw.table(ttf_parser::Tag::from_bytes(b"sbix")).is_none()
    }
}

/// 一组字体的集合：族名 → 若干字面。
///
/// 载入后不可变地共享；系统回退字面的表数据按 PostScript 名缓存在内部。
#[derive(Debug)]
pub struct FontBook {
    families: HashMap<String, Vec<Arc<Face>>>,
    fallback: Mutex<HashMap<String, Option<Arc<Face>>>>,
    system: Arc<SystemFonts>,
}

impl Default for FontBook {
    fn default() -> Self {
        Self::empty()
    }
}

impl FontBook {
    /// 空的字体簿，不加载任何族。
    pub fn empty() -> Self {
        Self {
            families: HashMap::new(),
            fallback: Mutex::new(HashMap::new()),
            system: Arc::new(SystemFonts::empty()),
        }
    }

    /// 系统字体索引（缺字回退与系统字面表数据都走它）。
    pub(crate) fn system_fonts(&self) -> &Arc<SystemFonts> {
        &self.system
    }

    /// 从字体目录加载四个内置字体族，并经系统字体索引加载系统 PingFang SC。
    ///
    /// 字体目录里缺少某个内置文件时跳过那个族；系统索引没有 PingFang SC 时也跳过。
    /// `system` 在这里克隆一份（共享同一内存索引），之后只读库存活。
    pub fn load(font_dir: &Path, system: &SystemFonts) -> Self {
        let mut book = Self::empty();
        book.system = Arc::new(system.clone());
        for (family, file, postscript) in BUILTINS {
            let path = font_dir.join(file);
            if let Ok(bytes) = fs::read(path) {
                let legacy_kern = if postscript == "Neoneon" {
                    LegacyKern::Strip
                } else {
                    LegacyKern::Keep
                };
                book.insert_loaded(
                    family,
                    400,
                    postscript,
                    KnownFace::Known,
                    legacy_kern,
                    FontData { bytes, index: 0 },
                    false,
                );
            }
        }
        let pingfang = PINGFANG_FACES
            .into_iter()
            .filter_map(|(weight, postscript)| {
                system
                    .has(postscript)
                    .then(|| system.tables(postscript))
                    .flatten()
                    .and_then(sfnt::build_sfnt)
                    .map(|sfnt_bytes| (weight, postscript, sfnt_bytes))
            });
        for (weight, postscript, sfnt_bytes) in pingfang {
            book.insert_loaded(
                "PingFang SC",
                weight,
                postscript,
                KnownFace::Known,
                LegacyKern::Keep,
                FontData {
                    bytes: sfnt_bytes,
                    index: 0,
                },
                true,
            );
        }
        book
    }

    /// 运行时按文件路径追加一个族，作为 Regular（字重 400，第 0 号字面）。
    ///
    /// 文件不存在或读不了时返回底层 IO 错误。
    pub fn add_font(&mut self, family: &str, path: &Path) -> std::io::Result<()> {
        let bytes = fs::read(path)?;
        let data = FontData { bytes, index: 0 };
        let postscript = postscript_from_names(&data.bytes, data.index, family);
        self.insert_loaded(
            family,
            400,
            &postscript,
            KnownFace::Custom,
            LegacyKern::Keep,
            data,
            false,
        );
        Ok(())
    }

    /// 直接插入一个内存字面；`weight` 是 CSS 字重（如 400、600、700）。
    pub fn insert_font(&mut self, family: &str, weight: u16, data: FontData) {
        let postscript = postscript_from_names(&data.bytes, data.index, family);
        let known = if is_known_postscript(&postscript) {
            KnownFace::Known
        } else {
            KnownFace::Custom
        };
        self.insert_loaded(
            family,
            weight,
            &postscript,
            known,
            LegacyKern::Keep,
            data,
            false,
        );
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::fn_params_excessive_bools,
        reason = "加载入口需要族、字重、PostScript 名、已知表、kern 处理、数据与系统标记"
    )]
    fn insert_loaded(
        &mut self,
        family: &str,
        weight: u16,
        postscript: &str,
        known: KnownFace,
        legacy_kern: LegacyKern,
        data: FontData,
        system: bool,
    ) {
        let face = Face::build(family, weight, postscript, known, legacy_kern, data, system);
        let faces = self.families.entry(family.to_string()).or_default();
        if let Some(existing) = faces.iter_mut().find(|item| item.weight == weight) {
            *existing = face;
        } else {
            faces.push(face);
            faces.sort_by_key(|item| item.weight);
        }
    }

    /// 按族名与 CSS 粗体请求选字面；返回（字面，是否合成粗体）。
    ///
    /// 选不到这个族时返回 `None`。
    pub(crate) fn select_face(
        &self,
        family: &str,
        request: WeightRequest,
    ) -> Option<(Arc<Face>, bool)> {
        let faces = self.families.get(family)?;
        let wanted = match request {
            WeightRequest::Regular => 400u16,
            WeightRequest::Bold => 700u16,
        };
        let exact = faces.iter().find(|face| face.weight == wanted);
        let picked = if let Some(face) = exact {
            Arc::clone(face)
        } else if wanted > 500 {
            faces
                .iter()
                .filter(|face| face.weight > wanted)
                .min_by_key(|face| face.weight)
                .or_else(|| faces.iter().max_by_key(|face| face.weight))
                .map(Arc::clone)?
        } else {
            faces
                .iter()
                .filter(|face| face.weight < wanted)
                .max_by_key(|face| face.weight)
                .or_else(|| faces.iter().min_by_key(|face| face.weight))
                .map(Arc::clone)?
        };
        let synthetic = request == WeightRequest::Bold && picked.weight < 600;
        Some((picked, synthetic))
    }

    /// 经系统字体索引取系统字面表数据并拼成 sfnt，按 PostScript 名缓存。
    pub(crate) fn fallback_face(&self, postscript_name: &str, family: &str) -> Option<Arc<Face>> {
        if let Ok(cache) = self.fallback.lock()
            && let Some(entry) = cache.get(postscript_name)
        {
            return entry.clone();
        }
        let loaded = self.load_fallback(postscript_name, family);
        if let Ok(mut cache) = self.fallback.lock() {
            cache.insert(postscript_name.to_string(), loaded.clone());
        }
        loaded
    }

    fn load_fallback(&self, postscript_name: &str, family: &str) -> Option<Arc<Face>> {
        if !self.system.has(postscript_name) {
            return None;
        }
        let tables = self.system.tables(postscript_name)?;
        let bytes = sfnt::build_sfnt(tables)?;
        let known = if is_known_postscript(postscript_name) {
            KnownFace::Known
        } else {
            KnownFace::Custom
        };
        let weight = fallback_weight(postscript_name);
        Some(Face::build(
            family,
            weight,
            postscript_name,
            known,
            LegacyKern::Keep,
            FontData { bytes, index: 0 },
            true,
        ))
    }
}

#[cfg(test)]
#[path = "book_tests.rs"]
mod tests;

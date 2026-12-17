//! PingFang 字体描述符的装载与按 PostScript 名建字体。
//!
//! `CTFontCreateWithName` 对按需下载的 PingFang 会触发字体激活（新进程要 2 秒上下）；
//! 直接从 `PingFang.ttc` 取描述符再按描述符建字体不触发激活，字形结果与按名建字体相同。

use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::LazyLock;

use objc2_core_foundation::{CFArray, CFRetained, CFString, CFURL, CGAffineTransform};
use objc2_core_text::{
    CTFont, CTFontDescriptor, CTFontManagerCreateFontDescriptorsFromURL, kCTFontNameAttribute,
};

use super::cf_string;

/// CoreText 的描述符属性键是 extern static，读取需要 unsafe 块。
#[expect(
    unsafe_code,
    reason = "CoreText 的描述符属性键是 extern static，读取需要 unsafe 块"
)]
fn font_name_key() -> &'static CFString {
    // SAFETY: 这是 CoreText 导出的不可变 CFString 常量。
    unsafe { kCTFontNameAttribute }
}

/// 找 PingFang.ttc 的文件路径：老系统的固定位置优先，其次按目录名排序枚举
/// AssetsV2 下的按需字体资源，取第一个存在的文件。
fn pingfang_font_file() -> Option<PathBuf> {
    let legacy = PathBuf::from("/System/Library/Fonts/PingFang.ttc");
    if legacy.is_file() {
        return Some(legacy);
    }
    let assets = Path::new("/System/Library/AssetsV2");
    let mut roots: Vec<PathBuf> = std::fs::read_dir(assets)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("com_apple_MobileAsset_Font"))
        })
        .collect();
    roots.sort();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(&root) else {
            continue;
        };
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect();
        dirs.sort();
        for dir in dirs {
            let candidate = dir.join("AssetData/PingFang.ttc");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// 从 PingFang.ttc 取出的字体描述符及其 PostScript 名；每个进程只装载一次。
struct CachedDescriptors {
    entries: Vec<(String, CFRetained<CTFontDescriptor>)>,
}

// SAFETY: 缓存只装载一次且之后只读；CoreText 字体描述符是不可变对象，
// 读取属性与按描述符建字体可以在多个线程使用。
#[expect(unsafe_code, reason = "CoreText 描述符不可变，缓存跨线程只读")]
unsafe impl Send for CachedDescriptors {}

// SAFETY: 同上，只读共享不可变描述符。
#[expect(unsafe_code, reason = "CoreText 描述符不可变，缓存跨线程只读")]
unsafe impl Sync for CachedDescriptors {}

#[expect(
    unsafe_code,
    reason = "CFURL 与 CTFontManagerCreateFontDescriptorsFromURL 是 unsafe 接口，调用处写明 SAFETY"
)]
fn load_pingfang_descriptors() -> CachedDescriptors {
    let Some(path) = pingfang_font_file() else {
        return CachedDescriptors {
            entries: Vec::new(),
        };
    };
    let Some(url) = CFURL::from_file_path(&path) else {
        return CachedDescriptors {
            entries: Vec::new(),
        };
    };
    // SAFETY: url 是有效的文件 CFURL；返回的数组由调用方持有。
    let Some(array) = (unsafe { CTFontManagerCreateFontDescriptorsFromURL(&url) }) else {
        return CachedDescriptors {
            entries: Vec::new(),
        };
    };
    // SAFETY: CoreText 文档保证该数组的元素是 CTFontDescriptor。
    let descriptors: &CFArray<CTFontDescriptor> = unsafe { array.cast_unchecked() };
    let mut entries = Vec::new();
    for descriptor in descriptors.iter() {
        // SAFETY: descriptor 有效；kCTFontNameAttribute 是只读常量键，值应为 CFString。
        let Some(value) = (unsafe { descriptor.attribute(font_name_key()) }) else {
            continue;
        };
        let Ok(name) = value.downcast::<CFString>() else {
            continue;
        };
        entries.push((name.to_string(), descriptor));
    }
    CachedDescriptors { entries }
}

static PINGFANG_DESCRIPTORS: LazyLock<CachedDescriptors> = LazyLock::new(load_pingfang_descriptors);

fn pingfang_descriptors() -> &'static [(String, CFRetained<CTFontDescriptor>)] {
    &PINGFANG_DESCRIPTORS.entries
}

/// 按 PostScript 名建字体：PingFang 从字体文件的描述符建，避免触发按需字体激活；
/// 其它名字、找不到文件或找不到同名描述符时回落到 `CTFontCreateWithName`。
#[expect(
    unsafe_code,
    reason = "CTFontCreateWithName 与 CTFontCreateWithFontDescriptor 是 unsafe 接口"
)]
pub(super) fn named_ct_font(postscript_name: &str, size: f64) -> CFRetained<CTFont> {
    if postscript_name.starts_with("PingFang")
        && let Some((_, descriptor)) = pingfang_descriptors()
            .iter()
            .find(|(name, _)| name == postscript_name)
    {
        // SAFETY: descriptor 是有效的字体描述符；空矩阵指针表示单位矩阵。
        return unsafe {
            CTFont::with_font_descriptor(descriptor, size, ptr::null::<CGAffineTransform>())
        };
    }
    let name = cf_string(postscript_name);
    // SAFETY: name 是有效的 CFString；空矩阵指针表示单位矩阵。
    unsafe { CTFont::with_name(&name, size, ptr::null::<CGAffineTransform>()) }
}

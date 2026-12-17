//! macOS 上基于 CoreText 的平台字体查询实现。

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2_core_foundation::{
    CFData, CFDictionary, CFNumber, CFRange, CFRetained, CFString, CFType, CGAffineTransform,
    CGPoint, CGRect,
};
use objc2_core_graphics::{
    CGAffineTransformConcat, CGAffineTransformInvert, CGAffineTransformMake,
    CGAffineTransformMakeScale, CGBitmapContextCreate, CGColorSpace, CGContext, CGDataProvider,
    CGFont, CGGlyph, CGImageAlphaInfo, CGImageByteOrderInfo, CGPath, CGPathElement,
    CGPathElementType, CGPointApplyAffineTransform, CGRectApplyAffineTransform, CGTextDrawingMode,
};
use objc2_core_text::{
    CTFont, CTFontDescriptor, CTFontOrientation, CTFontTableOptions, kCTFontFamilyNameAttribute,
    kCTFontSymbolicTrait, kCTFontTraitsAttribute, kCTFontWeightTrait,
};

#[path = "macos_pingfang.rs"]
mod pingfang;

use pingfang::named_ct_font;

use crate::{FallbackFont, FontSource, GlyphMask, OutlineCommand};

/// CoreText 表标识（四字节大端）。只需要整形、轮廓、`trak`/`sbix` 与 AAT 表。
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

/// 符号特征里的粗体位。
const TRAIT_BOLD: u32 = 1 << 1;
/// 符号特征里的斜体位。
const TRAIT_ITALIC: u32 = 1;

fn cf_string(text: &str) -> CFRetained<CFString> {
    CFString::from_str(text)
}

#[expect(
    unsafe_code,
    reason = "CoreText 的 trait 键是 extern static，读取需要 unsafe 块"
)]
fn symbolic_trait_key() -> &'static CFString {
    // SAFETY: 这是 CoreText 导出的不可变 CFString 常量。
    unsafe { kCTFontSymbolicTrait }
}

#[expect(
    unsafe_code,
    reason = "CoreText 的 trait 键是 extern static，读取需要 unsafe 块"
)]
fn weight_trait_key() -> &'static CFString {
    // SAFETY: 这是 CoreText 导出的不可变 CFString 常量。
    unsafe { kCTFontWeightTrait }
}

#[expect(
    unsafe_code,
    reason = "CoreText 的描述符属性键是 extern static，读取需要 unsafe 块"
)]
fn family_name_key() -> &'static CFString {
    // SAFETY: 这是 CoreText 导出的不可变 CFString 常量。
    unsafe { kCTFontFamilyNameAttribute }
}

#[expect(
    unsafe_code,
    reason = "CoreText 的描述符属性键是 extern static，读取需要 unsafe 块"
)]
fn traits_key() -> &'static CFString {
    // SAFETY: 这是 CoreText 导出的不可变 CFString 常量。
    unsafe { kCTFontTraitsAttribute }
}

/// 检查 CoreText 给出的字体是否就是请求的 PostScript 名。
#[expect(
    unsafe_code,
    reason = "objc2-core-text 的 CoreText 接口是 unsafe 函数，调用处已写明 SAFETY 注释"
)]
fn font_with_postscript(postscript_name: &str) -> Option<CFRetained<CTFont>> {
    let font = named_ct_font(postscript_name, 12.0);
    // SAFETY: font 是 CoreText 返回的有效字体引用。
    let actual = unsafe { font.post_script_name() };
    (actual.to_string() == postscript_name).then_some(font)
}

/// 从字体特征字典读出符号特征位与归一化字重。
#[expect(
    unsafe_code,
    reason = "CTFontCopyTraits 经 objc2 绑定返回 CFDictionary，需要按文档解释其键值类型"
)]
fn traits_of(font: &CTFont) -> (u32, f64) {
    // SAFETY: font 是有效 CTFont；CTFontCopyTraits 返回带符号特征与字重的字典。
    let dict = unsafe { font.traits() };
    // SAFETY: CoreText 文档规定字体特征字典的键是 CFString、值都是 CFType。
    let typed: &CFDictionary<CFString, CFType> = unsafe { dict.cast_unchecked() };
    let symbolic = typed
        .get(symbolic_trait_key())
        .and_then(|value| value.downcast::<CFNumber>().ok())
        .and_then(|number| number.as_i64())
        .and_then(|value| u32::try_from(value).ok())
        .unwrap_or(0);
    let weight = typed
        .get(weight_trait_key())
        .and_then(|value| value.downcast::<CFNumber>().ok())
        .and_then(|number| number.as_f64())
        .unwrap_or(0.0);
    (symbolic, weight)
}

/// 字体是否覆盖文本里的每个字符（非 BMP 字符检查代理对的首个字形）。
#[expect(
    unsafe_code,
    reason = "CTFontGetGlyphsForCharacters 经 objc2 绑定调用，需要传入有效缓冲区"
)]
fn covers(font: &CTFont, text: &str) -> bool {
    for ch in text.chars() {
        let mut units = [0u16; 2];
        let encoded = ch.encode_utf16(&mut units);
        let mut glyphs = [0u16; 2];
        let count = isize::try_from(encoded.len()).unwrap_or(0);
        let units_ptr = std::ptr::NonNull::from(&mut units[0]);
        let glyphs_ptr = std::ptr::NonNull::from(&mut glyphs[0]);
        // SAFETY: units 与 glyphs 都是长度 2 的可写数组，count 不超过 2。
        let _ = unsafe { font.glyphs_for_characters(units_ptr, glyphs_ptr, count) };
        if glyphs[0] == 0 {
            return false;
        }
    }
    true
}

/// 字形文字变换：直体是单位矩阵，合成斜体横向错切 0.25。
fn text_transform(skew: f64) -> CGAffineTransform {
    CGAffineTransformMake(1.0, 0.0, skew, 1.0, 0.0, 0.0)
}

/// `CTFontCreatePathForGlyph` 用的变换：先文字变换，再横向放大 4 倍保留纵向 hint。
fn outline_transform(skew: f64) -> CGAffineTransform {
    CGAffineTransformConcat(text_transform(skew), CGAffineTransformMakeScale(4.0, 1.0))
}

/// CoreGraphics 的线性化覆盖率表：`lin(c) = (c × c + 128) / 255`。
#[expect(
    clippy::cast_possible_truncation,
    reason = "查表值已由公式保证落在 0..=255"
)]
const fn linear_coverage() -> [u8; 256] {
    let mut table = [0_u8; 256];
    let mut index = 0_usize;
    while index < 256 {
        table[index] = ((index * index + 128) / 255) as u8;
        index += 1;
    }
    table
}

const LINEAR_COVERAGE: [u8; 256] = linear_coverage();

/// 已创建的平台字形字体对象，按（来源、字号）复用。
pub struct GlyphFont {
    font: CFRetained<CTFont>,
}

impl std::fmt::Debug for GlyphFont {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("GlyphFont")
    }
}

#[expect(unsafe_code, reason = "CTFontCreateWithGraphicsFont 是 unsafe 接口")]
fn make_ct_font(source: FontSource<'_>, size: f64) -> Option<CFRetained<CTFont>> {
    match source {
        FontSource::System(name) => Some(named_ct_font(name, size)),
        FontSource::Data(bytes) => {
            let data = CFData::from_bytes(bytes);
            let provider = CGDataProvider::with_cf_data(Some(&data))?;
            let cg_font = CGFont::with_data_provider(&provider)?;
            // SAFETY: cg_font 是有效 CGFont；空矩阵指针表示单位矩阵，无附加属性。
            let font = unsafe {
                CTFont::with_graphics_font(&cg_font, size, ptr::null::<CGAffineTransform>(), None)
            };
            Some(font)
        }
    }
}

impl GlyphFont {
    /// 按来源与字号创建平台字形字体；字体数据无效时返回 `None`。
    pub fn new(source: FontSource<'_>, size: f64) -> Option<Self> {
        make_ct_font(source, size).map(|font| Self { font })
    }

    /// 按 Skia 的 macOS 缩放器流程生成字形小位图掩码；没有墨迹时返回 `None`。
    #[expect(
        unsafe_code,
        reason = "CGBitmapContextCreate、CTFontGetBoundingRectsForGlyphs 与 CTFontDrawGlyphs 是 unsafe 接口"
    )]
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "字形包围盒与亮度的取值域由字体坐标系与 8 位公式约束"
    )]
    pub fn mask(&self, gid: u16, sub_x: f64, sub_y: f64, skew: f64) -> Option<GlyphMask> {
        let transform = text_transform(skew);
        let mut glyph: CGGlyph = gid;
        let glyph_ptr = NonNull::from(&mut glyph);
        let mut rects = [CGRect::ZERO; 1];
        // SAFETY: font 与 glyph 有效，rects 是长度 1 的可写数组。
        let _overall = unsafe {
            self.font.bounding_rects_for_glyphs(
                CTFontOrientation::Horizontal,
                glyph_ptr,
                rects.as_mut_ptr(),
                1,
            )
        };
        let rect = rects[0];
        let transformed = CGRectApplyAffineTransform(rect, transform);
        if transformed.size.width == 0.0 || transformed.size.height == 0.0 {
            return None;
        }
        let bx = transformed.origin.x;
        let by = -transformed.origin.y - transformed.size.height;
        let bw = transformed.size.width;
        let bh = transformed.size.height;
        let right = bx + bw + sub_x;
        let bottom = by + bh + sub_y;
        let left_i = bx.floor() as i32;
        let top_i = by.floor() as i32;
        let right_i = right.ceil() as i32;
        let bottom_i = bottom.ceil() as i32;
        let left = left_i - 1;
        let top = top_i - 1;
        let width_i = right_i - left_i + 2;
        let height_i = bottom_i - top_i + 2;
        if width_i <= 0 || height_i <= 0 {
            return None;
        }
        let width = width_i as u32;
        let height = height_i as u32;
        let context_width = width.checked_next_power_of_two()?;
        let context_height = height.checked_next_power_of_two()?;
        let context_width_usize = usize::try_from(context_width).ok()?;
        let context_height_usize = usize::try_from(context_height).ok()?;
        let width_usize = usize::try_from(width).ok()?;
        let height_usize = usize::try_from(height).ok()?;
        let pixel_count = context_width_usize.checked_mul(context_height_usize)?;
        let mut buffer = vec![0_u32; pixel_count];
        let row_start = context_height_usize.checked_sub(height_usize)?;
        for row in row_start..context_height_usize {
            let base = row.checked_mul(context_width_usize)?;
            for col in 0..width_usize {
                buffer[base + col] = u32::MAX;
            }
        }
        let space = CGColorSpace::new_device_rgb()?;
        let bitmap_info = CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::NoneSkipFirst.0;
        let row_bytes = context_width_usize.checked_mul(4)?;
        // SAFETY: buffer 在 context 存活期间不会被移动，大小覆盖 4 字节 × 像素数。
        let context = unsafe {
            CGBitmapContextCreate(
                buffer.as_mut_ptr().cast::<c_void>(),
                context_width_usize,
                context_height_usize,
                8,
                row_bytes,
                Some(&space),
                bitmap_info,
            )
        }?;
        CGContext::set_allows_font_subpixel_quantization(Some(&context), false);
        CGContext::set_should_subpixel_quantize_fonts(Some(&context), false);
        CGContext::set_allows_font_subpixel_positioning(Some(&context), true);
        CGContext::set_should_subpixel_position_fonts(Some(&context), true);
        CGContext::set_text_drawing_mode(Some(&context), CGTextDrawingMode::Fill);
        CGContext::set_gray_fill_color(Some(&context), 0.0, 1.0);
        CGContext::set_text_matrix(Some(&context), transform);
        CGContext::set_should_antialias(Some(&context), true);
        CGContext::set_should_smooth_fonts(Some(&context), true);
        let device_y = f64::from(top) + f64::from(height) - sub_y;
        let point = CGPoint::new(-f64::from(left) + sub_x, device_y);
        let inverse = CGAffineTransformInvert(transform);
        let position = CGPointApplyAffineTransform(point, inverse);
        let mut positions = [position];
        let positions_ptr = NonNull::from(&mut positions[0]);
        // SAFETY: glyph 与 positions 都是长度 1 的有效数组，context 仍存活。
        unsafe {
            self.font.draw_glyphs(glyph_ptr, positions_ptr, 1, &context);
        }
        drop(context);
        let raw_len = pixel_count.checked_mul(4)?;
        // SAFETY: buffer 已对齐且按 u32 分配；context 释放后不再写入，raw 只读切片。
        let raw = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), raw_len) };
        let mut luma = Vec::with_capacity(width_usize.checked_mul(height_usize)?);
        for row_offset in 0..height_usize {
            let row = row_start + row_offset;
            for col in 0..width_usize {
                let index = (row * context_width_usize + col) * 4;
                let blue = raw[index];
                let green = raw[index + 1];
                let red = raw[index + 2];
                let linear_red = LINEAR_COVERAGE[usize::from(red)];
                let linear_green = LINEAR_COVERAGE[usize::from(green)];
                let linear_blue = LINEAR_COVERAGE[usize::from(blue)];
                let value = (u32::from(255 - linear_red) * 54
                    + u32::from(255 - linear_green) * 183
                    + u32::from(255 - linear_blue) * 19)
                    >> 8;
                luma.push(value as u8);
            }
        }
        Some(GlyphMask {
            left,
            top,
            width,
            height,
            luma,
        })
    }

    /// 取字形的 CoreText 轮廓命令（坐标已过 `T × scale(4, 1)`）。
    #[expect(
        unsafe_code,
        reason = "CTFontCreatePathForGlyph 与 CGPathApply 是 unsafe 接口"
    )]
    pub fn outline(&self, gid: u16, skew: f64) -> Option<Vec<OutlineCommand>> {
        let matrix = outline_transform(skew);
        // SAFETY: font 有效；matrix 是有效栈上变换。
        let path = unsafe { self.font.path_for_glyph(gid, &matrix) }?;
        let mut collector = OutlineCollector {
            commands: Vec::new(),
        };
        // SAFETY: collector 在调用期间存活；回调只向它的 Vec 追加命令。
        unsafe {
            CGPath::apply(
                Some(&path),
                std::ptr::from_mut(&mut collector).cast::<c_void>(),
                Some(collect_path_element),
            );
        }
        Some(collector.commands)
    }
}

struct OutlineCollector {
    commands: Vec<OutlineCommand>,
}

#[expect(unsafe_code, reason = "CGPathElement 的点数组只能经裸指针读取")]
fn path_point(points: NonNull<CGPoint>, index: usize) -> CGPoint {
    // SAFETY: CoreGraphics 按元素类型保证点数组长度覆盖 index。
    unsafe { *points.as_ptr().add(index) }
}

#[expect(
    unsafe_code,
    reason = "CGPath 回调经裸上下文指针取回收集器，并读取 CoreGraphics 给的 CGPathElement"
)]
unsafe extern "C-unwind" fn collect_path_element(
    context: *mut c_void,
    element: NonNull<CGPathElement>,
) {
    // SAFETY: 调用方传入的是 OutlineCollector 的可变指针，生命周期覆盖整个 CGPathApply。
    let collector = unsafe { &mut *context.cast::<OutlineCollector>() };
    // SAFETY: element 由 CoreGraphics 在回调期间保证有效。
    let element = unsafe { element.as_ref() };
    if element.r#type == CGPathElementType::MoveToPoint {
        let point = path_point(element.points, 0);
        collector
            .commands
            .push(OutlineCommand::MoveTo(point.x, point.y));
    } else if element.r#type == CGPathElementType::AddLineToPoint {
        let point = path_point(element.points, 0);
        collector
            .commands
            .push(OutlineCommand::LineTo(point.x, point.y));
    } else if element.r#type == CGPathElementType::AddQuadCurveToPoint {
        let control = path_point(element.points, 0);
        let end = path_point(element.points, 1);
        collector
            .commands
            .push(OutlineCommand::QuadTo(control.x, control.y, end.x, end.y));
    } else if element.r#type == CGPathElementType::AddCurveToPoint {
        let first = path_point(element.points, 0);
        let second = path_point(element.points, 1);
        let end = path_point(element.points, 2);
        collector.commands.push(OutlineCommand::CurveTo(
            first.x, first.y, second.x, second.y, end.x, end.y,
        ));
    } else if element.r#type == CGPathElementType::CloseSubpath {
        collector.commands.push(OutlineCommand::Close);
    }
}

/// 取字形掩码：按来源建字体并调 [`GlyphFont::mask`]。
///
/// 字体或字形没有墨迹时返回 `None`。
pub fn glyph_mask(
    source: FontSource<'_>,
    size: f64,
    gid: u16,
    sub_x: f64,
    sub_y: f64,
    skew: f64,
) -> Option<GlyphMask> {
    GlyphFont::new(source, size)?.mask(gid, sub_x, sub_y, skew)
}

/// 取字形轮廓命令：按来源建字体并调 [`GlyphFont::outline`]。
pub fn glyph_outline(
    source: FontSource<'_>,
    size: f64,
    gid: u16,
    skew: f64,
) -> Option<Vec<OutlineCommand>> {
    GlyphFont::new(source, size)?.outline(gid, skew)
}

fn is_last_resort(name: &str) -> bool {
    matches!(name, ".LastResort" | "LastResort")
}

/// 这个 PostScript 名的字体在不在系统里。
pub fn has_font(postscript_name: &str) -> bool {
    font_with_postscript(postscript_name).is_some()
}

/// 取这个字面的表数据，形如 (tag, bytes)。tag 是四字节大端的 u32。
#[expect(
    unsafe_code,
    reason = "CTFontCopyTable 经 objc2 绑定调用，调用处解释了字体与表标识的前提"
)]
pub fn font_tables(postscript_name: &str) -> Option<Vec<(u32, Vec<u8>)>> {
    let font = font_with_postscript(postscript_name)?;
    let mut tables = Vec::new();
    for tag in FONT_TABLE_TAGS {
        // SAFETY: font 是有效 CTFont，tag 是 CoreText 已知的表标识。
        if let Some(data) = unsafe { font.table(tag, CTFontTableOptions::NoOptions) } {
            tables.push((tag, data.to_vec()));
        }
    }
    Some(tables)
}

/// 缺字时系统会选哪个字体：基准是 `base_postscript_name` 的字面。
#[expect(
    unsafe_code,
    reason = "CTFontCreateForString 等 CoreText 接口经 objc2 绑定调用，调用处写明了 SAFETY 前提"
)]
pub fn fallback_font(base_postscript_name: &str, text: &str) -> Option<FallbackFont> {
    let base = named_ct_font(base_postscript_name, 12.0);
    let cf_text = cf_string(text);
    let range = CFRange {
        location: 0,
        length: cf_text.length(),
    };
    // SAFETY: base 与 cf_text 都是有效 CoreFoundation 对象，range 覆盖整段文本。
    let chosen = unsafe { base.for_string(&cf_text, range) };
    // SAFETY: chosen 是 CoreText 返回的有效字体引用。
    let family = unsafe { chosen.family_name() }.to_string();
    // SAFETY: chosen 是 CoreText 返回的有效字体引用。
    let postscript_name = unsafe { chosen.post_script_name() }.to_string();
    if is_last_resort(&family) | is_last_resort(&postscript_name) {
        return None;
    }
    let (symbolic, _weight) = traits_of(&chosen);
    Some(FallbackFont {
        family,
        postscript_name,
        bold: symbolic & TRAIT_BOLD != 0,
        italic: symbolic & TRAIT_ITALIC != 0,
    })
}

/// 按字族与粗斜向系统要一个变体：`weight` 是基准字面的 `kCTFontWeightTrait` 取值。
/// 变体不存在，或变体不覆盖 `text` 里的字时返回 `None`。
#[expect(
    unsafe_code,
    reason = "CTFontDescriptor 匹配与 CTFontGetGlyphsForCharacters 经 objc2 绑定调用"
)]
#[expect(
    clippy::fn_params_excessive_bools,
    reason = "对外接口按任务书固定为 bold、italic 两个布尔参数"
)]
pub fn font_in_family(
    family: &str,
    bold: bool,
    italic: bool,
    weight: f64,
    text: &str,
) -> Option<String> {
    let mut symbolic = 0u32;
    if bold {
        symbolic |= TRAIT_BOLD;
    }
    if italic {
        symbolic |= TRAIT_ITALIC;
    }
    // CoreText 的描述符匹配以 weight trait 为主：粗体请求配常规字重（0.0）时，
    // 要把它抬到粗体字重，才与 NSFontManager 的 fontWithFamily:traits:weight: 一致。
    let match_weight = if bold && weight < 0.3 { 0.4 } else { weight };
    let symbolic_number = CFNumber::new_i64(i64::from(symbolic));
    let weight_number = CFNumber::new_f64(match_weight);
    let symbolic_ref: &CFType = AsRef::<CFType>::as_ref(&*symbolic_number);
    let weight_ref: &CFType = AsRef::<CFType>::as_ref(&*weight_number);
    let traits = CFDictionary::from_slices(
        &[symbolic_trait_key(), weight_trait_key()],
        &[symbolic_ref, weight_ref],
    );
    let family_string = cf_string(family);
    let family_ref: &CFType = AsRef::<CFType>::as_ref(&*family_string);
    let traits_ref: &CFType = AsRef::<CFType>::as_ref(&*traits);
    let attributes = CFDictionary::from_slices(
        &[family_name_key(), traits_key()],
        &[family_ref, traits_ref],
    );
    // SAFETY: attributes 是键为 CFString、值为 CFType 的属性字典。
    let descriptor = unsafe { CTFontDescriptor::with_attributes(attributes.as_opaque()) };
    // SAFETY: descriptor 是有效字体描述符；不限制必须属性。
    let matched = unsafe { descriptor.matching_font_descriptor(None) }?;
    // SAFETY: matched 是有效描述符；空矩阵指针表示单位矩阵。
    let font =
        unsafe { CTFont::with_font_descriptor(&matched, 12.0, ptr::null::<CGAffineTransform>()) };
    if !covers(&font, text) {
        return None;
    }
    // SAFETY: font 是 CoreText 返回的有效字体引用。
    let postscript_name = unsafe { font.post_script_name() }.to_string();
    Some(postscript_name)
}

#[cfg(test)]
#[path = "macos_tests.rs"]
mod tests;

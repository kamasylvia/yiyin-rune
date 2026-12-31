//! 用 libheif 的 HEVC 编码器（x265）把 RGB8 像素编码成 HEIC，并写入 EXIF / XMP / ICC。
//!
//! 与 darktable 的 HEIF 导出口径一致：色度采样按质量分档（>90 用 4:4:4、>80 用 4:2:2、
//! 其余 4:2:0），编码器不支持的档位保持其默认值；ICC 作为原始 `prof` 配置写入。
//! 同时写入 sRGB nclx 色彩标记，供只识别 nclx 的缩略图/预览路径使用。
//! IPTC 在 HEIF 里没有对应项，不写。
#![allow(unsafe_code, reason = "libheif 是 C 库，这里直接声明并调用它的 C API")]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use super::metadata::OutputMetadata;
use crate::error::Error;

const HEIF_COMPRESSION_HEVC: c_int = 1;
const HEIF_COLORSPACE_RGB: c_int = 1;
const HEIF_CHROMA_INTERLEAVED_RGB: c_int = 10;
const HEIF_CHANNEL_INTERLEAVED: c_int = 10;

/// HEIC 编码参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeicOptions {
    /// 质量 1 到 100（100 最高）；`lossless` 为真时忽略。
    pub quality: u8,
    /// 无损（x265 `lossless`，4:4:4；仅 8 位输入）。
    pub lossless: bool,
}

#[repr(C)]
struct HeifError {
    code: c_int,
    subcode: c_int,
    message: *const c_char,
}

#[repr(C)]
struct HeifContext {
    _private: [u8; 0],
}

#[repr(C)]
struct HeifEncoder {
    _private: [u8; 0],
}

#[repr(C)]
struct HeifImage {
    _private: [u8; 0],
}

#[repr(C)]
struct HeifImageHandle {
    _private: [u8; 0],
}

#[repr(C)]
struct HeifEncodingOptions {
    _private: [u8; 0],
}

#[repr(C)]
struct HeifColorProfileNclx {
    _private: [u8; 0],
}

/// libheif `heif_encoding_options` 的前缀，字段与头文件中的 v1–v4 布局一致。
/// `output_nclx_profile` 与 `save_two_colr_boxes_when_ICC_and_nclx_available`
/// 分别从 v4、v3 起存在；调用前会用 `version` 字段确认。
#[repr(C)]
struct HeifEncodingOptionsPrefix {
    version: u8,
    save_alpha_channel: u8,
    macos_compatibility_workaround: u8,
    save_two_colr_boxes_when_icc_and_nclx_available: u8,
    output_nclx_profile: *mut HeifColorProfileNclx,
}

type WriteCallback =
    unsafe extern "C" fn(*mut HeifContext, *const c_void, usize, *mut c_void) -> HeifError;

#[repr(C)]
struct HeifWriter {
    writer_api_version: c_int,
    write: Option<WriteCallback>,
}

unsafe extern "C" {
    fn heif_context_alloc() -> *mut HeifContext;
    fn heif_context_free(context: *mut HeifContext);
    fn heif_context_get_encoder_for_format(
        context: *mut HeifContext,
        format: c_int,
        out_encoder: *mut *mut HeifEncoder,
    ) -> HeifError;
    fn heif_encoder_release(encoder: *mut HeifEncoder);
    fn heif_encoder_set_lossy_quality(encoder: *mut HeifEncoder, quality: c_int) -> HeifError;
    fn heif_encoder_set_parameter_string(
        encoder: *mut HeifEncoder,
        name: *const c_char,
        value: *const c_char,
    ) -> HeifError;
    fn heif_encoder_set_lossless(encoder: *mut HeifEncoder, enable: c_int) -> HeifError;
    fn heif_encoding_options_alloc() -> *mut HeifEncodingOptions;
    fn heif_encoding_options_free(options: *mut HeifEncodingOptions);
    fn heif_nclx_color_profile_alloc() -> *mut HeifColorProfileNclx;
    fn heif_nclx_color_profile_free(nclx_profile: *mut HeifColorProfileNclx);
    fn heif_image_create(
        width: c_int,
        height: c_int,
        colorspace: c_int,
        chroma: c_int,
        out_image: *mut *mut HeifImage,
    ) -> HeifError;
    fn heif_image_add_plane(
        image: *mut HeifImage,
        channel: c_int,
        width: c_int,
        height: c_int,
        bit_depth: c_int,
    ) -> HeifError;
    fn heif_image_get_plane(
        image: *mut HeifImage,
        channel: c_int,
        out_stride: *mut c_int,
    ) -> *mut u8;
    fn heif_image_set_raw_color_profile(
        image: *mut HeifImage,
        profile_type: *const c_char,
        data: *const c_void,
        size: usize,
    ) -> HeifError;
    fn heif_image_release(image: *const HeifImage);
    fn heif_context_encode_image(
        context: *mut HeifContext,
        image: *const HeifImage,
        encoder: *mut HeifEncoder,
        options: *const HeifEncodingOptions,
        out_handle: *mut *mut HeifImageHandle,
    ) -> HeifError;
    fn heif_image_handle_release(handle: *const HeifImageHandle);
    fn heif_context_add_exif_metadata(
        context: *mut HeifContext,
        handle: *const HeifImageHandle,
        data: *const c_void,
        size: c_int,
    ) -> HeifError;
    fn heif_context_add_XMP_metadata(
        context: *mut HeifContext,
        handle: *const HeifImageHandle,
        data: *const c_void,
        size: c_int,
    ) -> HeifError;
    fn heif_context_write(
        context: *mut HeifContext,
        writer: *mut HeifWriter,
        userdata: *mut c_void,
    ) -> HeifError;
}

impl HeifError {
    fn is_ok(&self) -> bool {
        self.code == 0
    }

    fn describe(&self) -> String {
        if self.message.is_null() {
            return format!("code={} subcode={}", self.code, self.subcode);
        }
        // SAFETY: libheif 承诺 message 是有效的 NUL 结尾 C 字符串。
        let message = unsafe { CStr::from_ptr(self.message) };
        format!(
            "{}（code={} subcode={}）",
            message.to_string_lossy(),
            self.code,
            self.subcode
        )
    }
}

fn check(error: HeifError, what: &str) -> Result<(), Error> {
    if error.is_ok() {
        return Ok(());
    }
    Err(Error::Encode(format!("{what}失败：{}", error.describe())))
}

unsafe extern "C" fn write_chunk(
    _context: *mut HeifContext,
    data: *const c_void,
    size: usize,
    userdata: *mut c_void,
) -> HeifError {
    if size > 0 {
        // SAFETY: userdata 是调用方传入的 `*mut Vec<u8>`；data 是 libheif 给出的 size 字节缓冲区。
        let out = unsafe { &mut *userdata.cast::<Vec<u8>>() };
        let chunk = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size) };
        out.extend_from_slice(chunk);
    }
    HeifError {
        code: 0,
        subcode: 0,
        message: ptr::null(),
    }
}

/// 把 RGB8 像素编码成 HEIC，可选写入元数据。
///
/// `quality` 越界、像素长度不符或 libheif 任一步报错时返回 [`Error::Encode`]。
/// EXIF 写入 TIFF 字节（libheif 自己定位 TIFF 头），XMP 原样写入，ICC 作为 `prof` 写入。
pub fn encode_heic(
    pixels: &[u8],
    width: u32,
    height: u32,
    options: HeicOptions,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    if !options.lossless && !(1..=100).contains(&options.quality) {
        return Err(Error::Encode(format!(
            "HEIC 质量必须在 1 到 100 之间：{}",
            options.quality
        )));
    }
    super::encode::validate_pixels(pixels, width, height, "HEIC")?;
    let width = i32::try_from(width).map_err(|_| Error::Encode("HEIC 宽度超出范围".to_string()))?;
    let height =
        i32::try_from(height).map_err(|_| Error::Encode("HEIC 高度超出范围".to_string()))?;
    // SAFETY: context 由 libheif 分配；每一步失败都释放已获取的资源，context 最后统一释放。
    unsafe {
        let context = heif_context_alloc();
        if context.is_null() {
            return Err(Error::Encode("分配 libheif 上下文失败".to_string()));
        }
        let result = encode_with_context(context, pixels, width, height, options, metadata);
        heif_context_free(context);
        result
    }
}

#[allow(
    unsafe_op_in_unsafe_fn,
    reason = "每个调用点上方都有 SAFETY 注释说明不变量"
)]
unsafe fn encode_with_context(
    context: *mut HeifContext,
    pixels: &[u8],
    width: c_int,
    height: c_int,
    options: HeicOptions,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    let mut encoder = ptr::null_mut();
    // SAFETY: context 非空，encoder 是有效的输出参数。
    let error = heif_context_get_encoder_for_format(context, HEIF_COMPRESSION_HEVC, &mut encoder);
    check(error, "获取 HEVC 编码器")?;
    let result = encode_with_encoder(context, encoder, pixels, width, height, options, metadata);
    // SAFETY: encoder 由上一步取得且尚未释放。
    heif_encoder_release(encoder);
    result
}

#[allow(
    unsafe_op_in_unsafe_fn,
    reason = "每个调用点上方都有 SAFETY 注释说明不变量"
)]
unsafe fn encode_with_encoder(
    context: *mut HeifContext,
    encoder: *mut HeifEncoder,
    pixels: &[u8],
    width: c_int,
    height: c_int,
    options: HeicOptions,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    let chroma: &'static CStr = if options.lossless || options.quality > 90 {
        // 无损必须 4:4:4，色度抽样会丢信息。
        c"444"
    } else if options.quality > 80 {
        c"422"
    } else {
        c"420"
    };
    if options.lossless {
        // SAFETY: encoder 有效；1 表示开启（libheif 约定非零为真）。
        check(heif_encoder_set_lossless(encoder, 1), "设置 HEIC 无损")?;
    } else {
        // SAFETY: encoder 有效；质量已限定在 1..=100。
        check(
            heif_encoder_set_lossy_quality(encoder, c_int::from(options.quality)),
            "设置 HEIC 质量",
        )?;
    }
    // SAFETY: 两个参数都是静态 NUL 结尾字符串；编码器不支持的档位保持默认，不视为错误。
    let _ = heif_encoder_set_parameter_string(encoder, c"chroma".as_ptr(), chroma.as_ptr());

    let mut image = ptr::null_mut();
    // SAFETY: image 是有效的输出参数。
    let error = heif_image_create(
        width,
        height,
        HEIF_COLORSPACE_RGB,
        HEIF_CHROMA_INTERLEAVED_RGB,
        &mut image,
    );
    check(error, "创建 HEIF 图像")?;
    let result = fill_and_encode(context, encoder, image, pixels, width, height, metadata);
    // SAFETY: image 由上一步创建且尚未释放。
    heif_image_release(image);
    result
}

#[allow(
    unsafe_op_in_unsafe_fn,
    reason = "每个调用点上方都有 SAFETY 注释说明不变量"
)]
unsafe fn fill_and_encode(
    context: *mut HeifContext,
    encoder: *mut HeifEncoder,
    image: *mut HeifImage,
    pixels: &[u8],
    width: c_int,
    height: c_int,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    // SAFETY: image 有效；位深固定 8。
    let error = heif_image_add_plane(image, HEIF_CHANNEL_INTERLEAVED, width, height, 8);
    check(error, "分配 HEIF 像素平面")?;
    let mut stride: c_int = 0;
    // SAFETY: image 已有 interleaved 平面，stride 是有效的输出参数。
    let plane = heif_image_get_plane(image, HEIF_CHANNEL_INTERLEAVED, &mut stride);
    let row_bytes = usize::try_from(width)
        .ok()
        .and_then(|value| value.checked_mul(3));
    let (Some(row_bytes), Ok(rows), Ok(stride)) =
        (row_bytes, usize::try_from(height), usize::try_from(stride))
    else {
        return Err(Error::Encode(format!(
            "HEIC 像素平面尺寸无效（{width}×{height}，stride {stride}）"
        )));
    };
    if plane.is_null() || stride < row_bytes {
        return Err(Error::Encode(format!(
            "HEIC 像素平面无效（stride {stride}，需要至少 {row_bytes}）"
        )));
    }
    for row in 0..rows {
        // SAFETY: plane 至少有 stride × rows 字节可写；pixels 已校验为 row_bytes × rows 字节。
        unsafe {
            ptr::copy_nonoverlapping(
                pixels.as_ptr().add(row * row_bytes),
                plane.add(row * stride),
                row_bytes,
            );
        }
    }
    if let Some(icc) = metadata.and_then(|value| value.icc.as_deref()) {
        // SAFETY: icc 是有效切片，libheif 只读取 icc.len() 字节。
        let error = heif_image_set_raw_color_profile(
            image,
            c"prof".as_ptr(),
            icc.as_ptr().cast(),
            icc.len(),
        );
        check(error, "写入 ICC 配置")?;
    }

    // SAFETY: 无参数；失败时返回空指针。
    let options = heif_encoding_options_alloc();
    if options.is_null() {
        return Err(Error::Encode("分配 libheif 编码选项失败".to_string()));
    }
    // SAFETY: 返回的 nclx 配置带 libheif 的 sRGB 默认值（BT.709 primaries、
    // sRGB transfer、BT.601 matrix、full range），调用方在编码结束后释放。
    let nclx = heif_nclx_color_profile_alloc();
    if nclx.is_null() {
        // SAFETY: options 由 alloc 返回且尚未释放。
        heif_encoding_options_free(options);
        return Err(Error::Encode("分配 HEIC NCLX 色彩配置失败".to_string()));
    }
    // SAFETY: options 由 heif_encoding_options_alloc 分配；libheif 1.23 的
    // version 为 8，前缀布局与 HeifEncodingOptionsPrefix 一致。v4 以下不支持
    // output_nclx_profile，此时保持旧的 ICC-only 行为。
    unsafe {
        let prefix = options.cast::<HeifEncodingOptionsPrefix>();
        if (*prefix).version >= 4 {
            (*prefix).save_two_colr_boxes_when_icc_and_nclx_available = 1;
            (*prefix).output_nclx_profile = nclx;
        }
    }
    let mut handle = ptr::null_mut();
    // SAFETY: 全部指针有效，handle 是有效的输出参数。
    let error = heif_context_encode_image(context, image, encoder, options, &mut handle);
    // SAFETY: options 由 alloc 返回且尚未释放。
    heif_encoding_options_free(options);
    // SAFETY: nclx 由 alloc 返回，编码调用已同步复制所需字段。
    heif_nclx_color_profile_free(nclx);
    check(error, "HEVC 编码")?;
    let result = attach_metadata_and_write(context, handle, metadata);
    // SAFETY: handle 由上一步 encode_image 输出。
    heif_image_handle_release(handle);
    result
}

#[allow(
    unsafe_op_in_unsafe_fn,
    reason = "每个调用点上方都有 SAFETY 注释说明不变量"
)]
unsafe fn attach_metadata_and_write(
    context: *mut HeifContext,
    handle: *const HeifImageHandle,
    metadata: Option<&OutputMetadata>,
) -> Result<Vec<u8>, Error> {
    if let Some(exif) = metadata.and_then(|value| value.exif.as_deref()) {
        let size = c_int::try_from(exif.len())
            .map_err(|_| Error::Encode("EXIF 负载过大，无法写入 HEIC".to_string()))?;
        // SAFETY: handle 有效；exif 是有效切片，libheif 只读取 size 字节。
        let error = heif_context_add_exif_metadata(context, handle, exif.as_ptr().cast(), size);
        check(error, "写入 EXIF")?;
    }
    if let Some(xmp) = metadata.and_then(|value| value.xmp.as_deref()) {
        let size = c_int::try_from(xmp.len())
            .map_err(|_| Error::Encode("XMP 负载过大，无法写入 HEIC".to_string()))?;
        // SAFETY: handle 有效；xmp 是有效切片，libheif 只读取 size 字节。
        let error = heif_context_add_XMP_metadata(context, handle, xmp.as_ptr().cast(), size);
        check(error, "写入 XMP")?;
    }
    let mut out = Vec::new();
    let mut writer = HeifWriter {
        writer_api_version: 1,
        write: Some(write_chunk),
    };
    // SAFETY: writer 按头文件约定填写版本 1；userdata 指向存活的 out，回调期间不移动。
    let error = heif_context_write(context, &mut writer, (&mut out as *mut Vec<u8>).cast());
    check(error, "写出 HEIC")?;
    Ok(out)
}

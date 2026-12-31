//! `probe` 与 `encode` 开发子命令。
//!
//! `probe` 只读文件头输出 JSON；带 `--decode` 时再解码并记录三段耗时。
//! `encode` 把输入解码成 RGB8 后按指定格式与质量重新编码，可把源图的元数据写进成品。

use std::path::Path;
use std::time::Instant;

use framing_core::codec::encode::encode_png;
use framing_core::codec::{
    ChromaSubsampling, JpegOptions, JpegScale, Limits, OutputMetadata, WebpOptions, decode,
    decode_jpeg_scaled_with_timing, decode_with_timing, encode_jpeg, encode_webp, probe,
};
use framing_core::error::Error;
use serde_json::{Map, Value, json};

use super::data_error;

fn limits_of(max_megapixels: Option<u64>) -> Limits {
    match max_megapixels {
        Some(megapixels) => Limits {
            max_pixels: megapixels.saturating_mul(1_000_000),
        },
        None => Limits::default(),
    }
}

fn parse_scale(text: &str) -> Result<JpegScale, Error> {
    match text {
        "half" => Ok(JpegScale::Half),
        "quarter" => Ok(JpegScale::Quarter),
        "eighth" => Ok(JpegScale::Eighth),
        other => Err(data_error(format!(
            "不支持的缩小比例 {other}（可选 half、quarter、eighth）"
        ))),
    }
}

/// `probe` 子命令是只看文件头还是连像素一起解码。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProbeMode {
    /// 只读文件头。
    HeaderOnly,
    /// 解码像素以输出转正尺寸与耗时。
    Decode,
}

/// 执行 `probe` 子命令。
pub(crate) fn run_probe(
    input: &Path,
    mode: ProbeMode,
    scale: Option<&str>,
    save_png: Option<&Path>,
    max_megapixels: Option<u64>,
) -> Result<(), Error> {
    let bytes = std::fs::read(input)?;
    let limits = limits_of(max_megapixels);
    let header = probe(&bytes)?;
    let mut object = Map::new();
    object.insert("format".into(), json!(header.format.as_str()));
    object.insert("width".into(), json!(header.width));
    object.insert("height".into(), json!(header.height));
    object.insert("orientation".into(), json!(header.orientation));
    object.insert("density".into(), json!(header.density));
    object.insert("hasExif".into(), json!(header.exif.is_some()));
    object.insert(
        "exifBytes".into(),
        json!(header.exif.as_ref().map_or(0, Vec::len)),
    );
    object.insert("hasIcc".into(), json!(header.icc.is_some()));
    object.insert(
        "iccBytes".into(),
        json!(header.icc.as_ref().map_or(0, Vec::len)),
    );
    let scale = match scale {
        Some(text) => Some(parse_scale(text)?),
        None => None,
    };
    if mode == ProbeMode::Decode || scale.is_some() || save_png.is_some() {
        let (image, timings) = match scale {
            Some(scale) => {
                object.insert("scale".into(), json!(scale_name(scale)));
                decode_jpeg_scaled_with_timing(&bytes, scale, limits)?
            }
            None => decode_with_timing(&bytes, limits)?,
        };
        object.insert("orientedWidth".into(), json!(image.width));
        object.insert("orientedHeight".into(), json!(image.height));
        object.insert("iccApplied".into(), json!(image.icc_applied));
        object.insert("decodeMs".into(), json!(timings.decode_ms));
        object.insert("orientMs".into(), json!(timings.orient_ms));
        object.insert("iccMs".into(), json!(timings.icc_ms));
        if let Some(path) = save_png {
            let png = encode_png(&image.pixels, image.width, image.height)?;
            std::fs::write(path, png)?;
        }
    }
    print_json(Value::Object(object))
}

fn scale_name(scale: JpegScale) -> &'static str {
    match scale {
        JpegScale::Half => "half",
        JpegScale::Quarter => "quarter",
        JpegScale::Eighth => "eighth",
    }
}

/// 执行 `encode` 子命令。
pub(crate) fn run_encode(
    input: &Path,
    format: &str,
    quality: u8,
    chroma: Option<&str>,
    out: &Path,
    source: Option<&Path>,
    max_megapixels: Option<u64>,
) -> Result<(), Error> {
    let bytes = std::fs::read(input)?;
    let limits = limits_of(max_megapixels);
    let started = Instant::now();
    let image = decode(&bytes, limits)?;
    let decode_ms = started.elapsed().as_secs_f64() * 1000.0;
    let metadata = match source {
        Some(path) => {
            let source_bytes = std::fs::read(path)?;
            OutputMetadata::from_original(&source_bytes, image.width, image.height)?
        }
        None => OutputMetadata::bare(),
    };
    let started = Instant::now();
    let encoded = match format {
        "jpeg" => {
            let chroma = match chroma.unwrap_or("420") {
                "420" => ChromaSubsampling::F420,
                "444" => ChromaSubsampling::F444,
                other => {
                    return Err(data_error(format!(
                        "不支持的色度采样 {other}（可选 420、444）"
                    )));
                }
            };
            encode_jpeg(
                &image.pixels,
                image.width,
                image.height,
                JpegOptions { quality, chroma },
                Some(&metadata),
            )?
        }
        "webp" => {
            if let Some(chroma) = chroma
                && chroma != "420"
                && chroma != "444"
            {
                return Err(data_error(format!(
                    "不支持的色度采样 {chroma}（可选 420、444）"
                )));
            }
            encode_webp(
                &image.pixels,
                image.width,
                image.height,
                WebpOptions {
                    quality,
                    lossless: false,
                },
                Some(&metadata),
            )?
        }
        other => {
            return Err(data_error(format!(
                "不支持的输出格式 {other}（可选 jpeg、webp）"
            )));
        }
    };
    let encode_ms = started.elapsed().as_secs_f64() * 1000.0;
    std::fs::write(out, &encoded)?;
    print_json(json!({
        "format": format,
        "quality": quality,
        "width": image.width,
        "height": image.height,
        "decodeMs": decode_ms,
        "encodeMs": encode_ms,
        "bytes": encoded.len(),
    }))
}

fn print_json(value: Value) -> Result<(), Error> {
    let text = serde_json::to_string(&value)
        .map_err(|error| data_error(format!("序列化输出失败：{error}")))?;
    println!("{text}");
    Ok(())
}

//! 预混合查表（八档）与文字颜色的选档规则。
//!
//! 表来自 Skia 的 `SkTMaskGamma_build_correcting_lut`：对比度 0、亮度空间 sRGB。
//! 选档规则按实测：每个颜色通道先取高两位，代入 3 位展开式，再按 Skia 亮度公式
//! 取表号（只会落 0 到 3）。

use std::sync::LazyLock;

use crate::error::Error;

/// 预混合表的档数。
pub const TABLE_COUNT: usize = 8;

/// 解析后的 CSS 文字颜色（8 位通道）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    /// 红色通道（0–255）。
    pub r: u8,
    /// 绿色通道（0–255）。
    pub g: u8,
    /// 蓝色通道（0–255）。
    pub b: u8,
    /// 不透明度（0–255）。
    pub alpha: u8,
}

static TABLES: LazyLock<[[u8; 256]; TABLE_COUNT]> = LazyLock::new(|| {
    let mut tables = [[0_u8; 256]; TABLE_COUNT];
    for (k, table) in tables.iter_mut().enumerate() {
        let k32 = u32::try_from(k).unwrap_or(0);
        let src_i = (k32 << 5) | (k32 << 2) | (k32 >> 1);
        *table = build_table(u8::try_from(src_i).unwrap_or(0));
    }
    tables
});

/// `sRGB` 到线性光（float32）。
fn to_luma(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// 线性光到 `sRGB`（float32）。
fn from_luma(luma: f32) -> f32 {
    if luma <= 0.0031308 {
        luma * 12.92
    } else {
        1.055 * luma.powf(1.0 / 2.4) - 0.055
    }
}

/// 按 Skia 的校正表公式构造一档 256 项查表。
///
/// `src_i` 是 3 位展开的源色强度（0、36、73、…、255）。
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "公式结果按规格四舍五入并夹在 0..=255，转为 u8 不会截断有效值"
)]
fn build_table(src_i: u8) -> [u8; 256] {
    let src = f32::from(src_i) / 255.0;
    let dst = 1.0 - src;
    let lin_src = to_luma(src);
    let lin_dst = to_luma(dst);
    let denominator = src - dst;
    let mut table = [0_u8; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let srca = i as f32 / 255.0;
        let lin_out = lin_src * srca + (1.0 - srca) * lin_dst;
        let out = from_luma(lin_out);
        let value = 255.0 * (out - dst) / denominator;
        *slot = value.round().clamp(0.0, 255.0) as u8;
    }
    table
}

/// 取第 `k` 档预混合查表；`k` 超出 0..8 时返回 `None`。
///
/// ```
/// use framing_core::text::raster::gamma::table;
/// let first = table(0).unwrap();
/// assert_eq!((first[0], first[255]), (0, 255));
/// assert!(table(8).is_none());
/// ```
pub fn table(k: usize) -> Option<&'static [u8; 256]> {
    TABLES.get(k)
}

/// 按文字颜色的 RGB 选预混合表的档号（0 到 3）；alpha 不参与选档。
///
/// ```
/// use framing_core::text::raster::gamma::select_table;
/// assert_eq!(select_table(255, 255, 255), 3);
/// assert_eq!(select_table(0, 0, 0), 0);
/// ```
pub fn select_table(r: u8, g: u8, b: u8) -> usize {
    fn q(k: u32) -> u32 {
        (k << 5) | (k << 2) | (k >> 1)
    }
    let red = q(u32::from(r >> 6));
    let green = q(u32::from(g >> 6));
    let blue = q(u32::from(b >> 6));
    let index = (54 * red + 183 * green + 19 * blue) >> 13;
    usize::try_from(index).unwrap_or(0)
}

/// 解析 CSS 颜色串：`#rgb`、`#rrggbb` 与 `rgba(r, g, b, a)`。
///
/// `a` 是 0 到 1 的小数，乘 255 四舍五入成 8 位不透明度。其它形式报错。
///
/// ```
/// use framing_core::text::raster::gamma::parse_color;
/// assert_eq!(parse_color("#f00").unwrap().r, 255);
/// assert_eq!(parse_color("#ff000080").is_err(), true);
/// let color = parse_color("rgba(255, 255, 255, 0.5)").unwrap();
/// assert_eq!(color.alpha, 128);
/// ```
pub fn parse_color(text: &str) -> Result<Color, Error> {
    let trimmed = text.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        return parse_hex(hex, trimmed);
    }
    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        return parse_rgba(inner, trimmed);
    }
    Err(Error::invalid_data(format!("颜色串不合法：{trimmed}")))
}

fn hex_nibble(ch: char) -> Option<u8> {
    let value = ch.to_digit(16)?;
    u8::try_from(value).ok()
}

fn parse_hex(hex: &str, original: &str) -> Result<Color, Error> {
    let invalid = || Error::invalid_data(format!("颜色串不合法：{original}"));
    match hex.len() {
        3 => {
            let mut digits = [0_u8; 3];
            for (index, ch) in hex.chars().enumerate() {
                let nibble = hex_nibble(ch).ok_or_else(invalid)?;
                digits[index] = nibble * 17;
            }
            Ok(Color {
                r: digits[0],
                g: digits[1],
                b: digits[2],
                alpha: 255,
            })
        }
        6 => {
            let mut bytes = [0_u8; 3];
            let chars: Vec<char> = hex.chars().collect();
            for (index, slot) in bytes.iter_mut().enumerate() {
                let high = hex_nibble(chars[index * 2]).ok_or_else(invalid)?;
                let low = hex_nibble(chars[index * 2 + 1]).ok_or_else(invalid)?;
                *slot = (high << 4) | low;
            }
            Ok(Color {
                r: bytes[0],
                g: bytes[1],
                b: bytes[2],
                alpha: 255,
            })
        }
        _ => Err(invalid()),
    }
}

fn parse_rgba(inner: &str, original: &str) -> Result<Color, Error> {
    let invalid = || Error::invalid_data(format!("颜色串不合法：{original}"));
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    if parts.len() != 4 {
        return Err(invalid());
    }
    let parse_channel = |value: &str| value.parse::<u8>().map_err(|_| invalid());
    let r = parse_channel(parts[0])?;
    let g = parse_channel(parts[1])?;
    let b = parse_channel(parts[2])?;
    let alpha_raw = parts[3].parse::<f64>().map_err(|_| invalid())?;
    if !alpha_raw.is_finite() || !(0.0..=1.0).contains(&alpha_raw) {
        return Err(invalid());
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "alpha 已在 0..=1 内，乘 255 并四舍五入后落在 0..=255"
    )]
    let alpha = (alpha_raw * 255.0).round() as u8;
    Ok(Color { r, g, b, alpha })
}

#[cfg(test)]
mod tests {
    use super::{parse_color, select_table, table, to_luma};
    use crate::error::Error;

    #[test]
    fn tables_are_built_for_all_eight_levels() {
        for k in 0..8 {
            let values = table(k).expect("八档存在");
            assert_eq!(values[0], 0);
            assert_eq!(values[255], 255);
            assert!(values.windows(2).all(|pair| pair[0] <= pair[1]));
        }
        assert!(table(8).is_none());
    }

    #[test]
    fn selection_rule_covers_primary_colors() {
        assert_eq!(select_table(0, 0, 0), 0);
        assert_eq!(select_table(255, 0, 0), 0);
        assert_eq!(select_table(0, 128, 0), 1);
        assert_eq!(select_table(0, 192, 0), 2);
        assert_eq!(select_table(255, 255, 255), 3);
        assert_eq!(select_table(255, 204, 0), 3);
        assert_eq!(select_table(0, 255, 255), 2);
        assert_eq!(select_table(255, 0, 255), 0);
        assert!(select_table(63, 63, 63) <= 3);
        assert!(select_table(64, 64, 64) <= 3);
    }

    #[test]
    fn parse_color_accepts_hex_and_rgba() {
        let short = parse_color("#f0a").expect("三位");
        assert_eq!((short.r, short.g, short.b, short.alpha), (255, 0, 170, 255));
        let long = parse_color("#FFCC00").expect("六位");
        assert_eq!((long.r, long.g, long.b, long.alpha), (255, 204, 0, 255));
        let alpha = parse_color("rgba(255, 255, 255, 0.5)").expect("rgba");
        assert_eq!(
            (alpha.r, alpha.g, alpha.b, alpha.alpha),
            (255, 255, 255, 128)
        );
        let transparent = parse_color("rgba(0, 0, 0, 0)").expect("透明");
        assert_eq!(transparent.alpha, 0);
        let opaque = parse_color("rgba(0, 0, 0, 1)").expect("不透明");
        assert_eq!(opaque.alpha, 255);
    }

    #[test]
    fn parse_color_rejects_invalid_forms() {
        for text in [
            "",
            "red",
            "#",
            "#12",
            "#1234",
            "#ggg",
            "#12345g",
            "rgba(1, 2, 3)",
            "rgba(1, 2, 3, 0.5, 1)",
            "rgba(300, 0, 0, 1)",
            "rgba(0, 0, 0, 1.5)",
            "rgba(0, 0, 0, -0.1)",
            "rgba(0, 0, 0, nan)",
            "rgba(0, 0, 0, abc)",
            "rgb(0, 0, 0)",
        ] {
            assert!(matches!(parse_color(text), Err(Error::Io(_))), "{text:?}");
        }
    }

    #[test]
    fn to_luma_switches_at_srgb_threshold() {
        assert!((to_luma(0.0) - 0.0).abs() < 1e-6);
        assert!((to_luma(1.0) - 1.0).abs() < 1e-5);
        assert!(to_luma(0.5) > 0.2);
    }
}

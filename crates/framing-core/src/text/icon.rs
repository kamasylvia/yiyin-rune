//! 图标固有尺寸：从 SVG 根元素解析自然宽高（对应浏览器 `<img>` 的 `naturalWidth/Height`）。

use crate::error::Error;
use crate::jsnum::math_round;

/// 把 SVG 长度属性换算成 CSS 像素；百分比与未知单位返回 `None`。
fn parse_css_px(raw: &str) -> Option<f64> {
    let text = raw.trim();
    let bytes = text.as_bytes();
    let mut i = 0usize;
    if matches!(bytes.get(i), Some(b'+' | b'-')) {
        i += 1;
    }
    let mut digits = 0usize;
    while matches!(bytes.get(i), Some(b'0'..=b'9')) {
        i += 1;
        digits += 1;
    }
    if bytes.get(i) == Some(&b'.') {
        i += 1;
        while matches!(bytes.get(i), Some(b'0'..=b'9')) {
            i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(bytes.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let exp_start = j;
        while matches!(bytes.get(j), Some(b'0'..=b'9')) {
            j += 1;
        }
        if j == exp_start {
            return None;
        }
        i = j;
    }
    // `i` 只在 ASCII 扫描中停下，必然落在字符边界上，可直接切片。
    let number: f64 = text[..i].parse().ok()?;
    let unit = text[i..].trim().to_ascii_lowercase();
    let factor = match unit.as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "q" => 96.0 / 101.6,
        _ => return None,
    };
    Some(number * factor)
}

/// 解析 `<svg …>` 标签里的属性，返回按出现顺序的 `(名字, 值)`。
fn parse_attributes(tag: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let bytes = tag.as_bytes();
    let mut i = 4.min(bytes.len());
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            break;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && bytes[i] != b'='
            && bytes[i] != b'>'
            && bytes[i] != b'/'
        {
            i += 1;
        }
        // 名字扫描只在 ASCII 分隔符或结尾停下，`name_start..i` 必在字符边界内。
        let name = &tag[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let quote = bytes[i];
                i += 1;
                let value_start = i;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
                value = tag[value_start..i].to_string();
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let value_start = i;
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' {
                    i += 1;
                }
                value = tag[value_start..i].to_string();
            }
        }
        if !name.is_empty() {
            attrs.push((name.to_string(), value));
        }
    }
    attrs
}

/// 在文本开头找到第一个 `<svg …>` 标签（含尖括号）。
fn find_svg_tag(head: &str) -> Option<&str> {
    let mut offset = 0usize;
    // `offset` 恒不超过 `head.len()`：它只取到刚找到的 `<svg` 之后。
    while let Some(pos) = head[offset..].find("<svg") {
        let start = offset + pos;
        let after = start + 4;
        let boundary = head[after..]
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || c == '>' || c == '/');
        if boundary && let Some(end) = head[after..].find('>') {
            return Some(&head[start..after + end + 1]);
        }
        offset = after;
    }
    None
}

/// 解析 SVG 文本的自然宽高（CSS 像素）。
///
/// 只读开头 4 KB，找第一个 `<svg …>` 标签。`width` 与 `height` 同时存在且都能换算成
/// 长度（不是百分比、单位受支持）时，各自按 CSS 单位换算成像素后按 `Math.round`
/// 取整；否则读 `viewBox` 的第三、第四个数作为自然宽高（不取整）。两者都不可用时
/// 返回「图标没有固有尺寸」错误。
///
/// ```
/// let (w, h) = framing_core::text::layout::svg_natural_size("<svg width=\"10px\" height=\"20\"/>").unwrap();
/// assert_eq!((w, h), (10.0, 20.0));
/// let (w, h) = framing_core::text::layout::svg_natural_size("<svg viewBox=\"0 0 30 15\"/>").unwrap();
/// assert_eq!((w, h), (30.0, 15.0));
/// ```
pub fn svg_natural_size(content: &str) -> Result<(f64, f64), Error> {
    let head = content.get(..4096).unwrap_or(content);
    let tag = find_svg_tag(head).ok_or_else(|| Error::invalid_data("图标没有固有尺寸"))?;
    let attrs = parse_attributes(tag);
    let find = |name: &str| {
        attrs
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    };
    if let (Some(width), Some(height)) = (
        find("width").and_then(parse_css_px),
        find("height").and_then(parse_css_px),
    ) {
        return Ok((math_round(width), math_round(height)));
    }
    if let Some(view_box) = find("viewBox") {
        let numbers: Vec<&str> = view_box
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|part| !part.is_empty())
            .collect();
        if numbers.len() >= 4
            && let (Ok(width), Ok(height)) = (numbers[2].parse::<f64>(), numbers[3].parse::<f64>())
        {
            return Ok((width, height));
        }
    }
    Err(Error::invalid_data("图标没有固有尺寸"))
}

#[cfg(test)]
mod tests {
    use super::{find_svg_tag, parse_attributes, parse_css_px, svg_natural_size};

    #[test]
    fn css_px_all_forms() {
        assert_eq!(parse_css_px("12"), Some(12.0));
        assert_eq!(parse_css_px("12px"), Some(12.0));
        assert_eq!(parse_css_px("+12PT"), Some(16.0));
        assert_eq!(parse_css_px("-2pc"), Some(-32.0));
        assert_eq!(parse_css_px("1.5in"), Some(144.0));
        assert_eq!(parse_css_px("2.54cm"), Some(96.0));
        assert_eq!(parse_css_px("25.4mm"), Some(96.0));
        assert_eq!(parse_css_px("101.6q"), Some(96.0));
        assert_eq!(parse_css_px("1e2"), Some(100.0));
        assert_eq!(parse_css_px("1E-2px"), Some(0.01));
        assert_eq!(parse_css_px("1e+2"), Some(100.0));
        assert_eq!(parse_css_px(".5"), Some(0.5));
        assert_eq!(parse_css_px("5."), Some(5.0));
        assert_eq!(parse_css_px(" 12 px "), Some(12.0));
        assert_eq!(parse_css_px(""), None);
        assert_eq!(parse_css_px("px"), None);
        assert_eq!(parse_css_px("%"), None);
        assert_eq!(parse_css_px("12%"), None);
        assert_eq!(parse_css_px("12foo"), None);
        assert_eq!(parse_css_px("1e"), None);
        assert_eq!(parse_css_px("1e+"), None);
        assert_eq!(parse_css_px("."), None);
        assert_eq!(parse_css_px("-"), None);
        assert_eq!(parse_css_px("e5"), None);
    }

    #[test]
    fn attribute_forms() {
        assert!(parse_attributes("<svg>").is_empty());
        assert!(parse_attributes("<svg/>").is_empty());
        assert_eq!(
            parse_attributes("<svg width=\"10\""),
            vec![("width".to_string(), "10".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg width='10' height=20 disabled>"),
            vec![
                ("width".to_string(), "10".to_string()),
                ("height".to_string(), "20".to_string()),
                ("disabled".to_string(), String::new()),
            ]
        );
        assert_eq!(
            parse_attributes("<svg width = \"10\" >"),
            vec![("width".to_string(), "10".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg width=\"unterminated"),
            vec![("width".to_string(), "unterminated".to_string())]
        );
        assert!(parse_attributes("<svg =x>").is_empty());
        assert_eq!(
            parse_attributes("<svg width=>"),
            vec![("width".to_string(), String::new())]
        );
    }

    #[test]
    fn find_tag_edges() {
        assert_eq!(find_svg_tag(""), None);
        assert_eq!(find_svg_tag("x<svg"), None);
        assert_eq!(find_svg_tag("<svg"), None);
        assert_eq!(find_svg_tag("<svg>"), Some("<svg>"));
        assert_eq!(find_svg_tag("<svgx<svg/>"), Some("<svg/>"));
        assert_eq!(find_svg_tag("abc"), None);
    }

    #[test]
    fn long_multibyte_content_still_finds_tag() {
        let mut content = "€".repeat(2000);
        content.push_str("<svg width=\"3\" height=\"4\"/>");
        assert_eq!(svg_natural_size(&content).unwrap(), (3.0, 4.0));
    }

    #[test]
    fn malformed_css_px_and_attribute_branches() {
        assert_eq!(parse_css_px("   "), None);
        assert_eq!(parse_css_px("+1e+2"), Some(100.0));
        assert_eq!(parse_css_px("1.5e1pt"), Some(20.0));
        assert_eq!(parse_css_px("12efoo"), None);
        assert_eq!(parse_css_px("12px%"), None);
        assert_eq!(parse_css_px(".e5"), None);
        assert_eq!(
            parse_attributes("<svg width>"),
            vec![("width".to_string(), String::new())]
        );
        assert_eq!(
            parse_attributes("<svg a=b=c>"),
            vec![("a".to_string(), "b=c".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg width=20"),
            vec![("width".to_string(), "20".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg width='10"),
            vec![("width".to_string(), "10".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg/width=\"3\">"),
            vec![("width".to_string(), "3".to_string())]
        );
        assert_eq!(parse_attributes("<sv"), Vec::<(String, String)>::new());
        assert_eq!(parse_attributes(""), Vec::<(String, String)>::new());
        assert_eq!(parse_attributes("<svg   "), Vec::<(String, String)>::new());
        assert_eq!(
            parse_attributes("<svg width/>"),
            vec![("width".to_string(), String::new())]
        );
        assert_eq!(
            parse_attributes("<svg width=\"10"),
            vec![("width".to_string(), "10".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg a=b>"),
            vec![("a".to_string(), "b".to_string())]
        );
        assert_eq!(
            parse_attributes("<svg a="),
            vec![("a".to_string(), String::new())]
        );
        assert_eq!(
            parse_attributes("<svg a= "),
            vec![("a".to_string(), String::new())]
        );
        assert_eq!(parse_css_px("12."), Some(12.0));
        assert_eq!(parse_css_px("12px "), Some(12.0));
        assert_eq!(
            parse_attributes("<svg width=\"3\"/height=\"4\">"),
            vec![
                ("width".to_string(), "3".to_string()),
                ("height".to_string(), "4".to_string()),
            ]
        );
    }

    #[test]
    fn find_tag_boundary_branches() {
        assert_eq!(find_svg_tag("<svg"), None);
        assert_eq!(find_svg_tag("<svg/"), None);
        assert_eq!(find_svg_tag("<svg/>"), Some("<svg/>"));
        assert_eq!(find_svg_tag("<svg\n>"), Some("<svg\n>"));
        assert_eq!(find_svg_tag("<svgfoo>"), None);
        assert_eq!(find_svg_tag("<svgfoo<svg>"), Some("<svg>"));
    }

    #[test]
    fn natural_size_fallback_and_error_branches() {
        assert_eq!(
            svg_natural_size("<svg width=\"50%\" height=\"20\" viewBox=\"0 0 90 45\"/>").unwrap(),
            (90.0, 45.0)
        );
        assert_eq!(
            svg_natural_size("<svg width=\"10\" height=\"bogus\" viewBox=\"0,0,30,15\"/>").unwrap(),
            (30.0, 15.0)
        );
        assert_eq!(
            svg_natural_size("<svg width='7' height='8'/>").unwrap(),
            (7.0, 8.0)
        );
        assert_eq!(
            svg_natural_size("<svg width=7 height=8 >").unwrap(),
            (7.0, 8.0)
        );
        assert!(svg_natural_size("<svg width=7 height=8/>").is_err());
        assert!(svg_natural_size("<svg width=\"10\"/>").is_err());
        assert!(svg_natural_size("<svg viewBox=\"0 0 30\"/>").is_err());
        assert!(svg_natural_size("<svg viewBox=\"0 0 x 15\"/>").is_err());
        assert!(svg_natural_size("no svg here").is_err());
        assert!(svg_natural_size("<svg width=\"10%\" height=\"20%\"/>").is_err());
    }
}

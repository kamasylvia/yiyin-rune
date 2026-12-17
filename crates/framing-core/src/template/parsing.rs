//! 字段匹配、键序复刻与字符码点映射。

use std::fmt;

use indexmap::IndexMap;

use crate::jsnum::number_to_string;

/// 匹配到的字段记录，对应 `{ temp, field }`。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldMatch {
    /// 含花括号的原始匹配文本。
    pub temp: String,
    /// 花括号内的字段名。
    pub field: String,
}

/// 字段匹配器的动态形式。
///
/// 生产调用只需要 [`Matcher::Default`]；其余变体用于复刻遗留函数可选的
/// `matcher` 参数在 P1 对照中被传入普通值时的行为（字面量按首次出现匹配）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Matcher {
    /// 默认模式 `/\{([A-Z0-9]+)\}/gi`。
    Default,
    /// 空模式（`/(?:)/`），只产生一个空匹配。
    Empty,
    /// 首次出现的字面子串。
    Literal(String),
    /// 字符集合中首次出现的单个字符。
    CharClass(Vec<char>),
}

/// 判断键是否为 JavaScript 普通对象的整数索引键。
pub(crate) fn integer_index(key: &str) -> Option<u64> {
    if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if key.len() > 1 && key.starts_with('0') {
        return None;
    }
    let value = key.parse::<u64>().ok()?;
    if value <= 9_007_199_254_740_991 {
        Some(value)
    } else {
        None
    }
}

/// 按 JavaScript `Object.keys` 规则重排键：整数索引升序在前，其余保持插入顺序。
pub(crate) fn reorder_js_keys<V>(map: IndexMap<String, V>) -> IndexMap<String, V> {
    let mut ints: Vec<(u64, String, V)> = Vec::new();
    let mut others: Vec<(String, V)> = Vec::new();
    for (key, value) in map {
        match integer_index(&key) {
            Some(index) => ints.push((index, key, value)),
            None => others.push((key, value)),
        }
    }
    ints.sort_by_key(|(index, _, _)| *index);
    let mut out = IndexMap::with_capacity(ints.len() + others.len());
    for (_, key, value) in ints {
        out.insert(key, value);
    }
    for (key, value) in others {
        out.insert(key, value);
    }
    out
}

fn insert_match(raw: &mut Vec<(String, String)>, temp: String, field: String) {
    raw.push((temp, field));
}

fn build_map(raw: Vec<(String, String)>) -> Option<IndexMap<String, FieldMatch>> {
    if raw.is_empty() {
        return None;
    }
    let mut map = IndexMap::new();
    for (temp, field) in raw {
        map.insert(field.clone(), FieldMatch { temp, field });
    }
    Some(reorder_js_keys(map))
}

/// 用 `/\{([A-Z0-9]+)\}/gi` 解析模版中的字段引用。
///
/// 输入为空或没有匹配时返回 `None`；否则返回按键名索引的有序映射，重复键保留首次
/// 出现位置、采用后出现的值，键序按 JavaScript 对象规则（整数键升序在前）。
///
/// ```
/// let fields = framing_core::template::match_fields("{Make} {Model} {Make}").unwrap();
/// let keys: Vec<_> = fields.keys().map(String::as_str).collect();
/// assert_eq!(keys, ["Make", "Model"]);
/// assert_eq!(fields["Make"].temp, "{Make}");
/// ```
pub fn match_fields(text: &str) -> Option<IndexMap<String, FieldMatch>> {
    if text.is_empty() {
        return None;
    }
    let bytes = text.as_bytes();
    let mut raw = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                j += 1;
            }
            if j > i + 1 && j < bytes.len() && bytes[j] == b'}' {
                let temp = text[i..=j].to_string();
                let field = text[i + 1..j].to_string();
                insert_match(&mut raw, temp, field);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    build_map(raw)
}

fn allowed_any_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || ('\u{4E00}'..='\u{9FA5}').contains(&c)
}

/// 用 `/\{([\u4E00-\u9FA5a-z0-9]+)\}/gi` 解析模版中的字段引用。
///
/// 与 [`match_fields`] 类似，但允许中文汉字（U+4E00–U+9FA5）与 ASCII 字母数字。
///
/// ```
/// let fields = framing_core::template::match_any_str_fields("{中文}{abc}").unwrap();
/// assert_eq!(fields.len(), 2);
/// assert!(fields.contains_key("中文"));
/// ```
pub fn match_any_str_fields(text: &str) -> Option<IndexMap<String, FieldMatch>> {
    if text.is_empty() {
        return None;
    }
    let mut raw = Vec::new();
    let mut i = 0usize;
    while i < text.len() {
        let ch = text[i..].chars().next().unwrap_or('\0');
        if ch == '{' {
            let mut j = i + 1;
            let mut count = 0usize;
            while let Some(inner) = text[j..].chars().next() {
                if allowed_any_char(inner) {
                    j += inner.len_utf8();
                    count += 1;
                } else {
                    break;
                }
            }
            if count > 0 && text[j..].starts_with('}') {
                let temp = text[i..=j].to_string();
                let field = text[i + 1..j].to_string();
                insert_match(&mut raw, temp, field);
                i = j + 1;
                continue;
            }
            i += 1;
        } else {
            i += ch.len_utf8();
        }
    }
    build_map(raw)
}

fn js_substring(value: &str, start: i64, end: i64) -> String {
    let units: Vec<u16> = value.encode_utf16().collect();
    let len = i64::try_from(units.len()).unwrap_or(i64::MAX);
    let clamp = |n: i64| -> usize { usize::try_from(n.clamp(0, len)).unwrap_or(0) };
    let a = clamp(start);
    let b = clamp(end);
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    String::from_utf16_lossy(&units[lo..hi])
}

fn custom_result(matched: Option<&str>, field: String) -> Option<IndexMap<String, FieldMatch>> {
    let temp = matched?;
    let mut map = IndexMap::new();
    if !field.is_empty() {
        map.insert(
            field.clone(),
            FieldMatch {
                temp: temp.to_string(),
                field,
            },
        );
    }
    Some(map)
}

/// 带动态匹配器的字段解析，供 P1 对照适配遗留函数的可选 `matcher` 参数。
///
/// [`Matcher::Default`] 与 [`match_fields`] 完全一致；其他变体按首次匹配构造结果，
/// 输入为空或无匹配时返回 `None`，有匹配但字段为空时返回空映射。
///
/// ```
/// use framing_core::template::{Matcher, match_fields_with};
/// let fields = match_fields_with("{A}", &Matcher::Default).unwrap();
/// assert!(fields.contains_key("A"));
/// ```
pub fn match_fields_with(text: &str, matcher: &Matcher) -> Option<IndexMap<String, FieldMatch>> {
    if text.is_empty() {
        return None;
    }
    match matcher {
        Matcher::Default => match_fields(text),
        Matcher::Empty => custom_result(Some(""), String::new()),
        Matcher::Literal(needle) => {
            if needle.is_empty() {
                return custom_result(Some(""), String::new());
            }
            match text.find(needle.as_str()) {
                Some(pos) => {
                    let temp = &text[pos..pos + needle.len()];
                    let len = i64::try_from(temp.encode_utf16().count()).unwrap_or(i64::MAX);
                    let field = js_substring(temp, 1, len - 1);
                    custom_result(Some(temp), field)
                }
                None => custom_result(None, String::new()),
            }
        }
        Matcher::CharClass(chars) => {
            let found = text.chars().find(|c| chars.contains(c));
            match found {
                Some(ch) => {
                    let temp = ch.to_string();
                    let len = i64::try_from(temp.encode_utf16().count()).unwrap_or(i64::MAX);
                    let field = js_substring(&temp, 1, len - 1);
                    custom_result(Some(&temp), field)
                }
                None => custom_result(None, String::new()),
            }
        }
    }
}

/// `charToNumberChar` 的码点越界错误，对应 JavaScript `RangeError`。
#[derive(Debug, Clone, PartialEq)]
pub struct CharRangeError {
    /// 触发 `String.fromCodePoint` 失败的码点值。
    pub code: f64,
}

impl fmt::Display for CharRangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Invalid code point {}", number_to_string(self.code))
    }
}

impl std::error::Error for CharRangeError {}

const DEFAULT_MATHEMATICAL_FONT_START: f64 = 120_380.0;

/// `charToNumberChar` 的 UTF-16 版本，保留可能的孤立代理项。
///
/// ASCII 小写字母映射到 `start + 26 + offset`，大写字母映射到 `start + offset`，
/// 其余 UTF-16 码元原样保留；码点不是 `0..=0x10FFFF` 的整数时返回
/// [`CharRangeError`]。`mathematical_font_start` 为 `None` 时取默认 `0x1D63C`。
///
/// ```
/// let units = framing_core::template::char_to_number_char_units("aA", None).unwrap();
/// assert_eq!(String::from_utf16(&units).unwrap(), "𝙖𝘼");
/// ```
pub fn char_to_number_char_units(
    origin_str: &str,
    mathematical_font_start: Option<f64>,
) -> Result<Vec<u16>, CharRangeError> {
    let start = mathematical_font_start.unwrap_or(DEFAULT_MATHEMATICAL_FONT_START);
    let mut out = Vec::new();
    for unit in origin_str.encode_utf16() {
        let code = if (u16::from(b'a')..=u16::from(b'z')).contains(&unit) {
            let offset = f64::from(unit - u16::from(b'a'));
            start + 26.0 + offset
        } else if (u16::from(b'A')..=u16::from(b'Z')).contains(&unit) {
            let offset = f64::from(unit - u16::from(b'A'));
            start + offset
        } else {
            out.push(unit);
            continue;
        };
        if !code.is_finite() || code.fract() != 0.0 || code < 0.0 || code > 1_114_111.0 {
            return Err(CharRangeError { code });
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "已校验 code 为 0..=0x10FFFF 的整数"
        )]
        let scalar = code as u32;
        if (0xD800..=0xDFFF).contains(&scalar) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "已校验 scalar 位于 0xFFFF 以内"
            )]
            out.push(scalar as u16);
        } else {
            let ch = char::from_u32(scalar).unwrap_or('\u{FFFD}');
            let mut buf = [0u16; 2];
            out.extend_from_slice(ch.encode_utf16(&mut buf));
        }
    }
    Ok(out)
}

/// 把 ASCII 字母映射为数学字体字符（遗留 `web/util/util.ts` 的 `charToNumberChar`）。
///
/// 返回值统一为 Rust 字符串；若结果含孤立代理项（仅在自定义起点落到代理区时出现），
/// 使用 [`char_to_number_char_units`] 可无损取得 UTF-16 码元。
///
/// ```
/// assert_eq!(
///     framing_core::template::char_to_number_char("aZ1", None).unwrap(),
///     "𝙖𝙕1"
/// );
/// ```
pub fn char_to_number_char(
    origin_str: &str,
    mathematical_font_start: Option<f64>,
) -> Result<String, CharRangeError> {
    let units = char_to_number_char_units(origin_str, mathematical_font_start)?;
    Ok(String::from_utf16_lossy(&units))
}

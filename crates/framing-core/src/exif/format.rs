//! EXIF 展示格式化（`common/modules/exif-format/`）。

use std::fmt;

use indexmap::IndexMap;

use super::model::Exif;

pub use super::value::{FieldValue, FormatError, RawValue};

/// 罗马数字表，按数值从大到小排列。
const ROMAN_TABLE: [(f64, &str); 13] = [
    (1000.0, "M"),
    (900.0, "CM"),
    (500.0, "D"),
    (400.0, "CD"),
    (100.0, "C"),
    (90.0, "XC"),
    (50.0, "L"),
    (40.0, "XL"),
    (10.0, "X"),
    (9.0, "IX"),
    (5.0, "V"),
    (4.0, "IV"),
    (1.0, "I"),
];

/// 单个罗马数字最多重复的次数，防止极大输入把进程拖死。
const MAX_REPEAT: usize = 3_000_000;

/// 把数值转成罗马数字（遗留 `toRoman`）。
///
/// 对正数按表循环递减，小数部分不取整（例如 `3.9` 得 `"III"`）；`0`、负数、
/// `NaN` 返回空串。非有限值或单个数位需要重复超过 `3000000` 次时返回空串，
/// 避免遗留实现对正无穷或极大有限数的死循环。
///
/// ```
/// use framing_core::exif::format::to_roman;
/// assert_eq!(to_roman(1994.0), "MCMXCIV");
/// assert_eq!(to_roman(3.9), "III");
/// assert_eq!(to_roman(-1.0), "");
/// ```
pub fn to_roman(num: f64) -> String {
    if !num.is_finite() || num <= 0.0 {
        return String::new();
    }
    let mut remaining = num;
    let mut roman = String::new();
    for (value, numeral) in ROMAN_TABLE {
        if remaining / value > MAX_REPEAT as f64 {
            return String::new();
        }
        while remaining >= value {
            roman.push_str(numeral);
            remaining -= value;
        }
    }
    roman
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Base,
    Nikon,
    Sony,
}

fn is_trim_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

fn normalize_make(make: &str) -> String {
    if make.is_empty() {
        return String::new();
    }
    make.replacen("CORPORATION", "", 1)
        .trim_matches(is_trim_space)
        .to_string()
}

pub(super) fn first_upper_rest_lower(value: &str) -> String {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::new();
    out.push(first);
    out.push_str(&chars.as_str().to_lowercase());
    out
}

/// 遗留 `formatAll` 的固定键序。
const FIELD_KEYS: [&str; 14] = [
    "Make",
    "Model",
    "LensMake",
    "LensModel",
    "FNumber",
    "ISO",
    "FocalLength",
    "FocalLengthIn35mmFormat",
    "ExposureTime",
    "DateTimeOriginal",
    "ExposureCompensation",
    "WhiteBalance",
    "ExposureProgram",
    "MeteringMode",
];

/// EXIF 展示格式化器。
///
/// 构造时把 `Make` 中第一处 `CORPORATION` 去掉并去首尾空白；`Make` 精确等于
/// `NIKON` 或 `SONY` 时使用对应机型特化，其余使用通用规则。每个字段方法返回
/// [`FieldValue`]，保留遗留 JavaScript 返回值的类型（字符串、数字、`null` 或
/// `undefined`）。遗留实现会抛出 `TypeError` 的输入改为返回 [`FormatError`]。
///
/// ```
/// use framing_core::exif::format::{ExifFormat, FieldValue};
/// use framing_core::exif::model::Exif;
/// let mut exif = Exif::default();
/// exif.make = "NIKON CORPORATION".to_string();
/// exif.model = "NIKON Z 6_2".to_string();
/// let format = ExifFormat::from_exif(exif);
/// assert_eq!(format.format_field("Make"), Ok(FieldValue::String("Nikon".into())));
/// assert_eq!(format.format_field("Model"), Ok(FieldValue::String(" ℤ 6 II".into())));
/// ```
pub struct ExifFormat {
    pub(super) fields: IndexMap<String, RawValue>,
    pub(super) mode: Mode,
}

impl fmt::Debug for ExifFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExifFormat")
            .field("fields", &self.fields)
            .field("mode", &self.mode)
            .finish()
    }
}

impl ExifFormat {
    /// 由字段原始值构造格式化器，并归一化 `Make`。
    ///
    /// 字段迭代器给出每个字段的原始标量值；缺失字段按 `undefined` 处理。顶层输入不是
    /// 对象（由适配层拒绝）或 `Make` 是非空非字符串真值时返回 [`FormatError`]。
    ///
    /// ```
    /// use framing_core::exif::format::{ExifFormat, FieldValue, RawValue};
    /// let format = ExifFormat::new(vec![
    ///     ("Make".to_string(), RawValue::String("Canon".to_string())),
    ///     ("FocalLength".to_string(), RawValue::String("50".to_string())),
    /// ]).unwrap();
    /// assert_eq!(format.format_field("FocalLength"), Ok(FieldValue::Number(50.0)));
    /// ```
    pub fn new<I>(fields: I) -> Result<Self, FormatError>
    where
        I: IntoIterator<Item = (String, RawValue)>,
    {
        let mut map = IndexMap::new();
        for (key, value) in fields {
            map.insert(key, value);
        }
        let make_value = map.get("Make").cloned().unwrap_or(RawValue::Undefined);
        let make = match &make_value {
            RawValue::Undefined | RawValue::Null => String::new(),
            RawValue::Bool(false) => String::new(),
            RawValue::Number(number) if *number == 0.0 => String::new(),
            RawValue::Number(number) if number.is_nan() => String::new(),
            RawValue::String(text) if text.is_empty() => String::new(),
            RawValue::String(text) => normalize_make(text),
            other => {
                return Err(FormatError::new(
                    "Make",
                    other,
                    "this.exif.Make.replace is not a function",
                ));
            }
        };
        map.insert("Make".to_string(), RawValue::String(make.clone()));
        let mode = match make.as_str() {
            "NIKON" => Mode::Nikon,
            "SONY" => Mode::Sony,
            _ => Mode::Base,
        };
        Ok(Self { fields: map, mode })
    }

    /// 由产品侧 [`Exif`] 模型（14 个字符串字段）构造格式化器。
    ///
    /// 每个字段转成 [`RawValue::String`] 后按遗留构造逻辑归一化 `Make`。
    ///
    /// ```
    /// use framing_core::exif::format::{ExifFormat, FieldValue};
    /// use framing_core::exif::model::Exif;
    /// let mut exif = Exif::default();
    /// exif.focal_length = "2.5".to_string();
    /// let format = ExifFormat::from_exif(exif);
    /// assert_eq!(format.display("FocalLength"), "3");
    /// assert_eq!(format.format_field("FocalLength"), Ok(FieldValue::Number(3.0)));
    /// ```
    pub fn from_exif(exif: Exif) -> Self {
        let mut fields = IndexMap::new();
        for key in FIELD_KEYS {
            let value = exif.get(key).unwrap_or("").to_string();
            fields.insert(key.to_string(), RawValue::String(value));
        }
        let make = normalize_make(exif.get("Make").unwrap_or(""));
        fields.insert("Make".to_string(), RawValue::String(make.clone()));
        let mode = match make.as_str() {
            "NIKON" => Mode::Nikon,
            "SONY" => Mode::Sony,
            _ => Mode::Base,
        };
        Self { fields, mode }
    }

    /// 归一化后的 `Make`（已去掉 `CORPORATION` 并去空白）。
    ///
    /// `Make` 字段的 Logo 文件名判断使用这个值。
    pub fn make_source(&self) -> &str {
        match self.fields.get("Make") {
            Some(RawValue::String(text)) => text,
            _ => "",
        }
    }

    /// 按字段名格式化一个 EXIF 字段，保留遗留 JavaScript 返回类型。
    ///
    /// 未知字段返回 [`FieldValue::Undefined`]。对应遗留方法会抛出 `TypeError` 的输入
    /// 返回 [`FormatError`]（如 `Model` 缺失或不是字符串、`Make` 不是字符串）。
    ///
    /// ```
    /// use framing_core::exif::format::{ExifFormat, FieldValue};
    /// use framing_core::exif::model::Exif;
    /// let mut exif = Exif::default();
    /// exif.exposure_time = "0.008".to_string();
    /// let format = ExifFormat::from_exif(exif);
    /// assert_eq!(format.format_field("ExposureTime"), Ok(FieldValue::String("1/125".into())));
    /// assert_eq!(format.format_field("NoSuch"), Ok(FieldValue::Undefined));
    /// ```
    pub fn format_field(&self, key: &str) -> Result<FieldValue, FormatError> {
        match key {
            "Make" => Ok(self.make_value()),
            "Model" => self.model_value(),
            "LensMake" => self.or_empty("LensMake"),
            "LensModel" => self.or_empty("LensModel"),
            "FNumber" => self.raw_field("FNumber"),
            "ISO" => self.or_empty("ISO"),
            "FocalLength" => Ok(self.rounded_field("FocalLength")),
            "FocalLengthIn35mmFormat" => Ok(self.rounded_field("FocalLengthIn35mmFormat")),
            "ExposureTime" => self.exposure_time(),
            "DateTimeOriginal" => self.raw_field("DateTimeOriginal"),
            "ExposureCompensation" => self.raw_field("ExposureCompensation"),
            "WhiteBalance" => self.raw_field("WhiteBalance"),
            "ExposureProgram" => self.raw_field("ExposureProgram"),
            "MeteringMode" => self.raw_field("MeteringMode"),
            _ => Ok(FieldValue::Undefined),
        }
    }

    /// 按遗留 `formatAll` 的固定键序格式化全部 14 个字段。
    ///
    /// 任一字段返回错误时整体返回该错误。
    ///
    /// ```
    /// use framing_core::exif::format::{ExifFormat, FieldValue};
    /// use framing_core::exif::model::Exif;
    /// let map = ExifFormat::from_exif(Exif::default()).format_all().unwrap();
    /// assert_eq!(map.len(), 14);
    /// assert_eq!(map.keys().next().map(String::as_str), Some("Make"));
    /// assert_eq!(map.get("FocalLength"), Some(&FieldValue::String(String::new())));
    /// ```
    pub fn format_all(&self) -> Result<IndexMap<String, FieldValue>, FormatError> {
        let mut out = IndexMap::with_capacity(FIELD_KEYS.len());
        for key in FIELD_KEYS {
            out.insert(key.to_string(), self.format_field(key)?);
        }
        Ok(out)
    }

    /// 产品侧展示文本：对应遗留 `exif._[key]?.() || ''`。
    ///
    /// 字段方法结果为假值（`undefined`、`null`、空串、`0`、`NaN`）时返回空串；否则按
    /// JavaScript 规则转字符串，数字用最短往返表示，如 `NaN` 为 `"NaN"`、`Infinity`
    /// 为 `"Infinity"`。出错时返回空串。
    ///
    /// ```
    /// use framing_core::exif::format::ExifFormat;
    /// use framing_core::exif::model::Exif;
    /// let mut exif = Exif::default();
    /// exif.focal_length = "2.5".to_string();
    /// exif.iso = "400".to_string();
    /// let format = ExifFormat::from_exif(exif);
    /// assert_eq!(format.display("FocalLength"), "3");
    /// assert_eq!(format.display("ISO"), "400");
    /// assert_eq!(format.display("DateTimeOriginal"), "");
    /// assert_eq!(format.display("NoSuch"), "");
    ///
    /// let mut broken = Exif::default();
    /// broken.focal_length = "abc".to_string();
    /// assert_eq!(ExifFormat::from_exif(broken).display("FocalLength"), "");
    /// ```
    pub fn display(&self, key: &str) -> String {
        match self.format_field(key) {
            Ok(value) if value.is_truthy() => value.to_js_string(),
            _ => String::new(),
        }
    }
}

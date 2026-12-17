//! `ExifFormat` 各字段方法的实现。

use crate::jsnum::{math_round, number_to_string, unary_plus};

use super::format::{ExifFormat, Mode, to_roman};
use super::value::{FieldValue, FormatError, RawValue};

impl ExifFormat {
    pub(super) fn raw(&self, key: &str) -> RawValue {
        self.fields.get(key).cloned().unwrap_or(RawValue::Undefined)
    }

    pub(super) fn make_value(&self) -> FieldValue {
        match self.fields.get("Make") {
            Some(RawValue::String(text)) => {
                FieldValue::String(super::format::first_upper_rest_lower(text))
            }
            _ => FieldValue::String(String::new()),
        }
    }

    pub(super) fn model_value(&self) -> Result<FieldValue, FormatError> {
        let value = self.raw("Model");
        match self.mode {
            Mode::Base => {
                if !value.is_truthy() {
                    return Ok(FieldValue::String(String::new()));
                }
                match value {
                    RawValue::String(text) => Ok(FieldValue::String(text.to_lowercase())),
                    other => Err(FormatError::new(
                        "Model",
                        &other,
                        "v.toLowerCase is not a function",
                    )),
                }
            }
            Mode::Sony => match value {
                RawValue::String(text) => Ok(FieldValue::String(
                    text.replacen("ILCE-", "α", 1).to_lowercase(),
                )),
                RawValue::Undefined | RawValue::Null => Err(FormatError::new(
                    "Model",
                    &value,
                    "Cannot read properties of undefined or null (reading 'replace')",
                )),
                other => Err(FormatError::new(
                    "Model",
                    &other,
                    "this.exif.Model.replace is not a function",
                )),
            },
            Mode::Nikon => {
                let model = match value {
                    RawValue::String(text) => text,
                    RawValue::Undefined | RawValue::Null => {
                        return Err(FormatError::new(
                            "Model",
                            &value,
                            "Cannot read properties of undefined or null (reading 'replace')",
                        ));
                    }
                    other => {
                        return Err(FormatError::new(
                            "Model",
                            &other,
                            "this.exif.Model.replace is not a function",
                        ));
                    }
                };
                let make_upper = self.make_source().to_uppercase();
                let removed = model.replacen(&make_upper, "", 1);
                let with_z: String = removed
                    .chars()
                    .map(|c| if c == 'Z' || c == 'z' { 'ℤ' } else { c })
                    .collect();
                let parts: Vec<&str> = with_z.split('_').collect();
                if parts.len() <= 1 {
                    return Ok(FieldValue::String(with_z));
                }
                let last = parts.last().copied().unwrap_or("");
                let prefix = parts[..parts.len() - 1].join(" ");
                if !last.is_empty()
                    && let Some(number) = unary_plus(last)
                {
                    return Ok(FieldValue::String(format!("{prefix} {}", to_roman(number))));
                }
                Ok(FieldValue::String(format!("{prefix} {last}")))
            }
        }
    }

    pub(super) fn raw_field(&self, key: &'static str) -> Result<FieldValue, FormatError> {
        match self.raw(key) {
            RawValue::Undefined => Ok(FieldValue::Undefined),
            RawValue::Null => Ok(FieldValue::Null),
            RawValue::Number(number) => Ok(FieldValue::Number(number)),
            RawValue::String(text) => Ok(FieldValue::String(text)),
            RawValue::Bool(flag) => Ok(FieldValue::Bool(flag)),
        }
    }

    pub(super) fn or_empty(&self, key: &'static str) -> Result<FieldValue, FormatError> {
        let value = self.raw(key);
        if !value.is_truthy() {
            return Ok(FieldValue::String(String::new()));
        }
        match value {
            RawValue::String(text) => Ok(FieldValue::String(text)),
            RawValue::Number(number) => Ok(FieldValue::Number(number)),
            RawValue::Bool(flag) => Ok(FieldValue::Bool(flag)),
            other => Err(FormatError::new(
                key,
                &other,
                "该字段的真值返回值无法用 FieldValue 表示",
            )),
        }
    }

    pub(super) fn rounded_field(&self, key: &'static str) -> FieldValue {
        let value = self.raw(key);
        if !value.is_truthy() {
            return FieldValue::String(String::new());
        }
        FieldValue::Number(math_round(value.to_number()))
    }

    pub(super) fn exposure_time(&self) -> Result<FieldValue, FormatError> {
        let value = self.raw("ExposureTime");
        if !value.is_truthy() {
            return Ok(FieldValue::String(String::new()));
        }
        let number = value.to_number();
        if number < 1.0 {
            let rounded = math_round(1.0 / number);
            return Ok(FieldValue::String(format!(
                "1/{}",
                number_to_string(rounded)
            )));
        }
        match value {
            RawValue::String(text) => Ok(FieldValue::String(text)),
            RawValue::Number(number) => Ok(FieldValue::Number(number)),
            RawValue::Bool(flag) => Ok(FieldValue::Bool(flag)),
            other => Err(FormatError::new(
                "ExposureTime",
                &other,
                "该字段的返回值无法用 FieldValue 表示",
            )),
        }
    }
}

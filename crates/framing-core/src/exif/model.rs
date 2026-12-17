//! EXIF 的 14 个字符串字段模型（`electron/src/modules/exiftool/interface.ts`）。

/// EXIF 信息，字段均为字符串。
///
/// 对应遗留 `Exif` 接口的 14 个字段；缺失字段用空串表示。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Exif {
    /// 相机厂商（Logo）。
    pub make: String,
    /// 相机型号。
    pub model: String,
    /// 镜头厂商（镜头 Logo）。
    pub lens_make: String,
    /// 镜头型号。
    pub lens_model: String,
    /// 快门速度。
    pub exposure_time: String,
    /// 光圈值。
    pub f_number: String,
    /// ISO 感光度。
    pub iso: String,
    /// 物理焦距。
    pub focal_length: String,
    /// 等效焦距（35mm 格式）。
    pub equivalent_focal_length: String,
    /// 曝光档位／程序。
    pub exposure_program: String,
    /// 拍摄日期时间。
    pub date_time_original: String,
    /// 曝光补偿。
    pub exposure_compensation: String,
    /// 测光模式。
    pub metering_mode: String,
    /// 白平衡。
    pub white_balance: String,
}

impl Exif {
    /// 14 个字段是否全部为空串。
    ///
    /// 对应遗留 `parse()` 的全空判断（全空时对外返回 `null`）。
    ///
    /// ```
    /// use framing_core::exif::model::Exif;
    /// assert!(Exif::default().is_empty());
    /// let mut exif = Exif::default();
    /// exif.make = "NIKON CORPORATION".to_string();
    /// assert!(!exif.is_empty());
    /// ```
    pub fn is_empty(&self) -> bool {
        [
            &self.make,
            &self.model,
            &self.lens_make,
            &self.lens_model,
            &self.exposure_time,
            &self.f_number,
            &self.iso,
            &self.focal_length,
            &self.equivalent_focal_length,
            &self.exposure_program,
            &self.date_time_original,
            &self.exposure_compensation,
            &self.metering_mode,
            &self.white_balance,
        ]
        .iter()
        .all(|value| value.is_empty())
    }

    /// 按遗留 `exif.json` 的 14 个键顺序序列化为 JSON 文本。
    ///
    /// 键顺序为 `Make`、`Model`、`LensMake`、`LensModel`、`FNumber`、`ISO`、
    /// `FocalLength`、`FocalLengthIn35mmFormat`、`ExposureTime`、`DateTimeOriginal`、
    /// `ExposureCompensation`、`WhiteBalance`、`ExposureProgram`、`MeteringMode`。
    ///
    /// ```
    /// use framing_core::exif::model::Exif;
    /// let mut exif = Exif::default();
    /// exif.make = "Canon".to_string();
    /// let json = exif.to_json_string();
    /// assert!(json.starts_with("{\"Make\":\"Canon\",\"Model\":\"\""));
    /// ```
    pub fn to_json_string(&self) -> String {
        let mut map = serde_json::Map::new();
        map.insert("Make".to_string(), self.make.clone().into());
        map.insert("Model".to_string(), self.model.clone().into());
        map.insert("LensMake".to_string(), self.lens_make.clone().into());
        map.insert("LensModel".to_string(), self.lens_model.clone().into());
        map.insert("FNumber".to_string(), self.f_number.clone().into());
        map.insert("ISO".to_string(), self.iso.clone().into());
        map.insert("FocalLength".to_string(), self.focal_length.clone().into());
        map.insert(
            "FocalLengthIn35mmFormat".to_string(),
            self.equivalent_focal_length.clone().into(),
        );
        map.insert(
            "ExposureTime".to_string(),
            self.exposure_time.clone().into(),
        );
        map.insert(
            "DateTimeOriginal".to_string(),
            self.date_time_original.clone().into(),
        );
        map.insert(
            "ExposureCompensation".to_string(),
            self.exposure_compensation.clone().into(),
        );
        map.insert(
            "WhiteBalance".to_string(),
            self.white_balance.clone().into(),
        );
        map.insert(
            "ExposureProgram".to_string(),
            self.exposure_program.clone().into(),
        );
        map.insert(
            "MeteringMode".to_string(),
            self.metering_mode.clone().into(),
        );
        serde_json::Value::Object(map).to_string()
    }

    /// 按 EXIF 字段名取值；未知键返回 `None`。
    ///
    /// ```
    /// let mut exif = framing_core::exif::model::Exif::default();
    /// exif.make = "NIKON CORPORATION".to_string();
    /// assert_eq!(exif.get("Make"), Some("NIKON CORPORATION"));
    /// assert_eq!(exif.get("NoSuch"), None);
    /// ```
    pub fn get(&self, key: &str) -> Option<&str> {
        let value = match key {
            "Make" => &self.make,
            "Model" => &self.model,
            "LensMake" => &self.lens_make,
            "LensModel" => &self.lens_model,
            "ExposureTime" => &self.exposure_time,
            "FNumber" => &self.f_number,
            "ISO" => &self.iso,
            "FocalLength" => &self.focal_length,
            "FocalLengthIn35mmFormat" => &self.equivalent_focal_length,
            "ExposureProgram" => &self.exposure_program,
            "DateTimeOriginal" => &self.date_time_original,
            "ExposureCompensation" => &self.exposure_compensation,
            "MeteringMode" => &self.metering_mode,
            "WhiteBalance" => &self.white_balance,
            _ => return None,
        };
        Some(value.as_str())
    }
}

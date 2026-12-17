//! 字段信息解析与文本模版展开（`web/modules/temp-field/index.ts`）。

use indexmap::IndexMap;

use crate::exif::format::ExifFormat;
use crate::exif::model::Exif;
use crate::fields::{FieldItem, FieldType};
use crate::jsnum::math_round;

use super::model::Template;
use super::parsing::reorder_js_keys;

/// 计算字段信息，供后续文本布局使用。
///
/// 先按 `bg_height` 缩放每个字段的字体字号（`size` 为真值时取
/// `Math.round(bgHeight * size / 100)`，否则 0），再以 `ExifFormat` 格式化出的值作为
/// 初始值；`Make` 字段会尝试 `file://<logo_path>/<厂商小写>-w.svg` 与
/// `-b.svg`，由 `logo_exists` 判断文件是否存在，存在则记录地址并把类型设为图片。
/// 最后，字段 `use` 为真且（`forceUse` 为真或当前值为空）时，用字段自身的类型、值、
/// 图片与字体覆盖。
///
/// 返回有序映射；重复键保留首次出现位置并采用后出现的字段配置，每个字段项都是独立副本。
/// `logo_exists` 收到的参数是完整的 `file://` 地址。
///
/// ```
/// use framing_core::exif::model::Exif;
/// use framing_core::fields::FieldItem;
/// use framing_core::template::get_field_temp_info;
/// let fields = vec![FieldItem::default_option("Model", "型号", "")];
/// let info = get_field_temp_info(&Exif::default(), &fields, "/logo", 100.0, &|_| false);
/// assert_eq!(info["Model"].value, "");
/// ```
pub fn get_field_temp_info(
    exif: &Exif,
    fields: &[FieldItem],
    logo_path: &str,
    bg_height: f64,
    logo_exists: &dyn Fn(&str) -> bool,
) -> IndexMap<String, FieldItem> {
    let mut scaled: IndexMap<String, FieldItem> = IndexMap::new();
    for field in fields {
        let mut item = field.clone();
        item.font.size = if field.font.size != 0.0 && !field.font.size.is_nan() {
            math_round(bg_height * (field.font.size / 100.0))
        } else {
            0.0
        };
        scaled.insert(item.key.clone(), item);
    }
    let scaled = reorder_js_keys(scaled);
    let format = ExifFormat::from_exif(exif.clone());
    let mut out: IndexMap<String, FieldItem> = IndexMap::new();
    for (key, info) in scaled {
        let mut item = FieldItem {
            key: info.key.clone(),
            name: info.name.clone(),
            show: info.show,
            force_use: info.force_use,
            use_flag: info.use_flag,
            value: format.display(&key),
            type_: FieldType::Text,
            b_img: String::new(),
            w_img: String::new(),
            font: info.font.clone(),
        };
        if key == "Make" && !format.make_source().is_empty() {
            let lower = format.make_source().to_lowercase();
            let w_url = format!("file://{logo_path}/{lower}-w.svg");
            let b_url = format!("file://{logo_path}/{lower}-b.svg");
            if logo_exists(&w_url) {
                item.w_img = w_url;
                item.type_ = FieldType::Img;
            }
            if logo_exists(&b_url) {
                item.b_img = b_url;
                item.type_ = FieldType::Img;
            }
        }
        if info.use_flag && (info.force_use || item.value.is_empty()) {
            item.type_ = info.type_;
            item.value = info.value.clone();
            item.b_img = info.b_img.clone();
            item.w_img = info.w_img.clone();
            item.font = info.font.clone();
        }
        out.insert(key, item);
    }
    out
}

/// 过滤出启用的模版并计算字号、默认字体与颜色。
///
/// 只保留 `use` 为真的模版；`font.font` 为空时取 `def_font`，`font.color` 为空时取
/// `color`，`font.size = bg_height * size / 100`（不取整）。
///
/// ```
/// use framing_core::template::{Template, get_text_temp_list};
/// let temp = Template { use_flag: true, ..Template::default() };
/// let list = get_text_temp_list(&[temp], 200.0, "#fff", "PingFang SC");
/// assert_eq!(list[0].font.font, "PingFang SC");
/// assert_eq!(list[0].font.size, 4.4);
/// ```
pub fn get_text_temp_list(
    temps: &[Template],
    bg_height: f64,
    color: &str,
    def_font: &str,
) -> Vec<Template> {
    temps
        .iter()
        .filter(|temp| temp.use_flag)
        .map(|temp| {
            let mut out = temp.clone();
            if out.font.font.is_empty() {
                out.font.font = def_font.to_string();
            }
            if out.font.color.is_empty() {
                out.font.color = color.to_string();
            }
            out.font.size = bg_height * (out.font.size / 100.0);
            out
        })
        .collect()
}

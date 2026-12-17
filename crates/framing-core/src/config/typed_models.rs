//! 字段项与模版值的类型化转换。

use serde_json::Value;

use crate::fields::{CaseType, FieldItem, FieldType, FontParam};
use crate::template::{Position, Template, TemplateFont};

use super::coerce::{
    ConfigWarning, bool_value, map_get, number_value, optional_number_value, string_value,
};

pub(crate) fn font_param_from(
    value: Option<&Value>,
    path: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> FontParam {
    let default = FontParam::default();
    let map = value.and_then(Value::as_object);
    let size_path = format!("{path}.size");
    let case_text = string_value(map_get(map, "caseType"), default.case_type.as_str());
    FontParam {
        use_flag: bool_value(map_get(map, "use"), default.use_flag),
        bold: bool_value(map_get(map, "bold"), default.bold),
        italic: bool_value(map_get(map, "italic"), default.italic),
        size: number_value(map_get(map, "size"), default.size, &size_path, warnings),
        font: string_value(map_get(map, "font"), &default.font),
        case_type: CaseType::parse(&case_text),
        color: string_value(map_get(map, "color"), &default.color),
    }
}

pub(crate) fn field_item_from(
    value: &Value,
    path: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> FieldItem {
    let default = FieldItem::default_option("", "", "");
    let map = value.as_object();
    let type_text = string_value(map_get(map, "type"), default.type_.as_str());
    let font_path = format!("{path}.font");
    FieldItem {
        key: string_value(map_get(map, "key"), &default.key),
        name: string_value(map_get(map, "name"), &default.name),
        show: bool_value(map_get(map, "show"), default.show),
        force_use: bool_value(map_get(map, "forceUse"), default.force_use),
        use_flag: bool_value(map_get(map, "use"), default.use_flag),
        value: string_value(map_get(map, "value"), &default.value),
        type_: FieldType::parse(&type_text),
        b_img: string_value(map_get(map, "bImg"), &default.b_img),
        w_img: string_value(map_get(map, "wImg"), &default.w_img),
        font: font_param_from(map_get(map, "font"), &font_path, warnings),
    }
}

pub(crate) fn field_list_from(
    value: Option<&Value>,
    prefix: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Vec<FieldItem> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.is_object())
        .map(|(index, item)| field_item_from(item, &format!("{prefix}[{index}]"), warnings))
        .collect()
}

pub(crate) fn position_from(
    value: Option<&Value>,
    path: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Position {
    let map = value.and_then(Value::as_object);
    let mut read = |key: &str| {
        let field = format!("{path}.{key}");
        optional_number_value(map_get(map, key), &field, warnings)
    };
    Position {
        left: read("left"),
        right: read("right"),
        top: read("top"),
        bottom: read("bottom"),
    }
}

pub(crate) fn template_font_from(
    value: Option<&Value>,
    path: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> TemplateFont {
    let default = TemplateFont::default();
    let map = value.and_then(Value::as_object);
    let size_path = format!("{path}.size");
    let case_text = string_value(map_get(map, "caseType"), default.case_type.as_str());
    TemplateFont {
        size: number_value(map_get(map, "size"), default.size, &size_path, warnings),
        font: string_value(map_get(map, "font"), &default.font),
        bold: bool_value(map_get(map, "bold"), default.bold),
        italic: bool_value(map_get(map, "italic"), default.italic),
        color: string_value(map_get(map, "color"), &default.color),
        case_type: CaseType::parse(&case_text),
    }
}

pub(crate) fn template_from(
    value: &Value,
    path: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Template {
    let default = Template::default();
    let map = value.as_object();
    let font_path = format!("{path}.font");
    let position_path = format!("{path}.position");
    Template {
        key: string_value(map_get(map, "key"), &default.key),
        name: string_value(map_get(map, "name"), &default.name),
        temp: string_value(map_get(map, "temp"), &default.temp),
        use_flag: bool_value(map_get(map, "use"), default.use_flag),
        type_: string_value(map_get(map, "type"), &default.type_),
        height: match map_get(map, "height") {
            Some(Value::Number(number)) => number.as_f64(),
            _ => None,
        },
        vertical_align: string_value(map_get(map, "verticalAlign"), &default.vertical_align),
        font: template_font_from(map_get(map, "font"), &font_path, warnings),
        position: position_from(map_get(map, "position"), &position_path, warnings),
    }
}

pub(crate) fn template_list_from(
    value: Option<&Value>,
    prefix: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Vec<Template> {
    let Some(Value::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.is_object())
        .map(|(index, item)| template_from(item, &format!("{prefix}[{index}]"), warnings))
        .collect()
}

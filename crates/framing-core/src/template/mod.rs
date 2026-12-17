//! 模版模型、字段匹配、字段信息解析与文本模版展开。
//!
//! 对应遗留 `common/const/def-temps.ts`、`common/utils/temp.ts` 与
//! `web/modules/temp-field/index.ts` 的纯逻辑部分。

mod field_info;
mod model;
mod parsing;

pub use field_info::{get_field_temp_info, get_text_temp_list};
pub use model::{Position, Template, TemplateFont, builtin_templates, get_def_temp};
pub(crate) use parsing::integer_index;
pub use parsing::{
    CharRangeError, FieldMatch, Matcher, char_to_number_char, char_to_number_char_units,
    match_any_str_fields, match_fields, match_fields_with,
};

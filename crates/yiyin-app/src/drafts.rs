//! 设置页对话框草稿与子导航类型（纯状态，交互在 `settings_actions.rs`）。

use std::path::PathBuf;

use framing_core::config::Config;
use framing_core::fields::{CaseType, FieldItem, FieldType};
use rune::TextEdit;

use crate::settings_model::{
    all_fields, default_template_font, display_template_text, edit_at_end, new_custom_field,
    size_text,
};

/// 设置页左侧子导航；首次打开为模板设置。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    /// 模板设置。
    Templates,
    /// 参数设置。
    Fields,
    /// 字体。
    Fonts,
    /// 高级。
    Advanced,
    /// 自动导入。
    Auto,
}

/// 图片素材槽位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageSlot {
    /// 模糊背景图（`wImg`，白字图片）。
    Blurred,
    /// 纯色背景图（`bImg`，黑字图片）。
    Solid,
}

/// 模板编辑对话框草稿。
pub struct TemplateDraft {
    /// 编辑已有模板的下标；`None` 为新增。
    pub index: Option<usize>,
    /// 是否启用。
    pub use_flag: bool,
    /// 名称。
    pub name: TextEdit,
    /// 模板内容（显示态，字段用显示名）。
    pub content: TextEdit,
    /// 垂直对齐：`baseline` / `center`。
    pub vertical_align: String,
    /// 粗体。
    pub bold: bool,
    /// 斜体。
    pub italic: bool,
    /// 字号百分比。
    pub size: TextEdit,
    /// 字体名（空串 = 跟随默认）。
    pub font: String,
    /// 字体颜色（空串 = 默认）。
    pub color: TextEdit,
    /// 大小写变换。
    pub case_type: CaseType,
    /// 校验/保存错误（就地显示）。
    pub error: Option<String>,
}

impl TemplateDraft {
    /// 新建模板默认草稿。
    pub fn new() -> Self {
        let font = default_template_font();
        Self {
            index: None,
            use_flag: false,
            name: edit_at_end(""),
            content: edit_at_end(""),
            vertical_align: "baseline".to_string(),
            bold: font.bold,
            italic: font.italic,
            size: edit_at_end(&size_text(font.size)),
            font: font.font,
            color: edit_at_end(&font.color),
            case_type: font.case_type,
            error: None,
        }
    }

    /// 编辑已有模板的草稿（内容转成显示态）。
    pub fn for_edit(config: &Config, index: usize) -> Option<Self> {
        let temp = config.temps.get(index)?;
        let fields = all_fields(config);
        let content = display_template_text(&temp.temp, &fields);
        Some(Self {
            index: Some(index),
            use_flag: temp.use_flag,
            name: edit_at_end(&temp.name),
            content: edit_at_end(&content),
            vertical_align: temp.vertical_align.clone(),
            bold: temp.font.bold,
            italic: temp.font.italic,
            size: edit_at_end(&size_text(temp.font.size)),
            font: temp.font.font.clone(),
            color: edit_at_end(&temp.font.color),
            case_type: temp.font.case_type,
            error: None,
        })
    }
}

/// 字段编辑目标。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldTarget {
    /// `temp_fields` 第 index 项（内置）。
    Builtin(usize),
    /// `custom_temp_fields` 第 index 项（自定义）。
    Custom(usize),
    /// 新增自定义字段。
    New,
}

/// 字段编辑对话框草稿。
pub struct FieldDraft {
    /// 编辑目标。
    pub target: FieldTarget,
    /// 对话框标题（`设置{name}` / `添加参数`）。
    pub title: String,
    /// 名称是否可编辑（仅自定义）。
    pub name_editable: bool,
    /// 是否显示。
    pub show: bool,
    /// 字段名称。
    pub name: TextEdit,
    /// 字体参数：生效（`font.use`）。
    pub font_use: bool,
    /// 自定义参数：是否生效（字段 `use`）。
    pub use_flag: bool,
    /// 字体参数：粗体。
    pub bold: bool,
    /// 字体参数：斜体。
    pub italic: bool,
    /// 字体参数：大小。
    pub size: TextEdit,
    /// 字体参数：字体名（空 = 跟随默认）。
    pub font: String,
    /// 字体参数：颜色。
    pub color: TextEdit,
    /// 字体参数：格式化。
    pub case_type: CaseType,
    /// 强制替换。
    pub force_use: bool,
    /// 类型是否为图片（内置字段只读保留）。
    pub type_img: bool,
    /// 类型是否可切换。
    pub type_editable: bool,
    /// 文本内容。
    pub value: TextEdit,
    /// 模糊背景图片路径。
    pub w_img: String,
    /// 纯色背景图片路径。
    pub b_img: String,
    /// 当前展开的 Logo 网格槽位。
    pub open_logo: Option<ImageSlot>,
    /// 校验/保存错误（就地显示）。
    pub error: Option<String>,
    /// 已保存的原始字段（内置保留 name/type；编辑保留位置）。
    pub original: FieldItem,
}

impl FieldDraft {
    fn from_item(target: FieldTarget, title: String, editable: bool, item: &FieldItem) -> Self {
        let font = &item.font;
        let type_img = item.type_ == FieldType::Img;
        Self {
            target,
            title,
            name_editable: editable,
            show: item.show,
            name: edit_at_end(&item.name),
            font_use: font.use_flag,
            use_flag: item.use_flag,
            bold: font.bold,
            italic: font.italic,
            size: edit_at_end(&size_text(font.size)),
            font: font.font.clone(),
            color: edit_at_end(&font.color),
            case_type: font.case_type,
            force_use: item.force_use,
            type_img,
            type_editable: editable,
            value: edit_at_end(&item.value),
            w_img: item.w_img.clone(),
            b_img: item.b_img.clone(),
            open_logo: None,
            error: None,
            original: item.clone(),
        }
    }

    /// 编辑内置字段。
    pub fn for_builtin(config: &Config, index: usize) -> Option<Self> {
        let item = config.temp_fields.get(index)?;
        Some(Self::from_item(
            FieldTarget::Builtin(index),
            format!("设置{}", item.name),
            false,
            item,
        ))
    }

    /// 编辑自定义字段。
    pub fn for_custom(config: &Config, index: usize) -> Option<Self> {
        let item = config.custom_temp_fields.get(index)?;
        Some(Self::from_item(
            FieldTarget::Custom(index),
            format!("设置{}", item.name),
            true,
            item,
        ))
    }

    /// 新增自定义字段。
    pub fn new_field(config: &Config) -> Self {
        let item = new_custom_field(config);
        Self::from_item(FieldTarget::New, "添加参数".to_string(), true, &item)
    }

    /// 当前槽位图片路径（只读）。
    pub fn image_path(&self, slot: ImageSlot) -> &str {
        match slot {
            ImageSlot::Blurred => &self.w_img,
            ImageSlot::Solid => &self.b_img,
        }
    }

    /// 设置槽位图片路径。
    pub fn set_image_path(&mut self, slot: ImageSlot, path: String) {
        match slot {
            ImageSlot::Blurred => self.w_img = path,
            ImageSlot::Solid => self.b_img = path,
        }
    }
}

/// 字体添加对话框草稿。
pub struct FontDraft {
    /// 字体名称输入。
    pub name: TextEdit,
    /// 名称过滤/输入提示。
    pub name_hint: Option<String>,
    /// 选中的字体文件。
    pub path: Option<PathBuf>,
    /// 校验/保存错误（就地显示）。
    pub error: Option<String>,
}

impl FontDraft {
    /// 空草稿。
    pub fn new() -> Self {
        Self {
            name: edit_at_end(""),
            name_hint: None,
            path: None,
            error: None,
        }
    }
}

/// 当前打开的对话框。
pub enum DialogState {
    /// 帮助（使用说明与限制）。
    Help,
    /// 模板编辑/新增。
    TemplateEdit(Box<TemplateDraft>),
    /// 删除自定义模板确认。
    TemplateDelete {
        /// 模板 key。
        key: String,
        /// 模板名称。
        name: String,
    },
    /// 字段编辑/新增。
    FieldEdit(Box<FieldDraft>),
    /// 删除自定义字段确认。
    FieldDelete {
        /// 字段 key。
        key: String,
        /// 字段名称。
        name: String,
    },
    /// 添加字体。
    FontAdd(Box<FontDraft>),
    /// 删除用户字体确认。
    FontDelete {
        /// 字体名称。
        name: String,
    },
}

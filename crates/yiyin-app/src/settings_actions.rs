//! 设置页交互动作：模板/字段/字体的增删改、校验、素材复制与配置写盘。

use std::path::{Path, PathBuf};

use framing_core::fields::{FieldItem, FieldType, FontParam};
use framing_core::template::TemplateFont;

use crate::app::State;
use crate::config_store;
use crate::drafts::{
    DialogState, FieldDraft, FieldTarget, FontDraft, ImageSlot, SettingsTab, TemplateDraft,
};
use crate::settings_model::{
    DEFAULT_FONT, all_fields, filter_font_name, font_name_duplicate, font_name_valid,
    insert_at_edit, new_custom_template, next_field_key, normalize_font_color, parse_font_size,
    stored_template_text, template_unknown_field,
};

fn set_dialog_error(state: &mut State, message: String) {
    match &mut state.dialog {
        Some(DialogState::TemplateEdit(draft)) => draft.error = Some(message),
        Some(DialogState::FieldEdit(draft)) => draft.error = Some(message),
        Some(DialogState::FontAdd(draft)) => draft.error = Some(message),
        _ => state.config_error = Some(message),
    }
}

impl State {
    /// 切换设置页子导航项。
    pub fn select_settings_tab(&mut self, tab: SettingsTab) {
        self.settings_tab = tab;
        self.open_select = None;
    }

    // ── 模板设置 ───────────────────────────────────────────────────────
    /// 打开新增模板对话框。
    pub fn open_template_new(&mut self) {
        self.open_dialog(DialogState::TemplateEdit(Box::new(TemplateDraft::new())));
    }

    /// 打开编辑模板对话框。
    pub fn open_template_edit(&mut self, index: usize) {
        if let Some(draft) = TemplateDraft::for_edit(&self.config, index) {
            self.open_dialog(DialogState::TemplateEdit(Box::new(draft)));
        }
    }

    /// 在模板内容光标处插入字段显示名。
    pub fn template_insert_field(&mut self, field_name: &str) {
        if let Some(DialogState::TemplateEdit(draft)) = &mut self.dialog {
            let text = format!("{{{field_name}}}");
            insert_at_edit(&mut draft.content, &text);
            draft.error = None;
        }
    }

    /// 模板行开关：立即写盘。
    pub fn toggle_template_use(&mut self, index: usize) {
        let mut candidate = self.config.clone();
        let Some(temp) = candidate.temps.get_mut(index) else {
            return;
        };
        temp.use_flag = !temp.use_flag;
        let _ = self.persist_candidate(candidate);
    }

    /// 模板上移/下移（`delta` 为 -1 / 1）：交换相邻项并写盘。
    pub fn move_template(&mut self, index: usize, delta: isize) {
        let Some(target) = index.checked_add_signed(delta) else {
            return;
        };
        let mut candidate = self.config.clone();
        if index >= candidate.temps.len() || target >= candidate.temps.len() {
            return;
        }
        candidate.temps.swap(index, target);
        let _ = self.persist_candidate(candidate);
    }

    /// 请求删除自定义模板（系统模板无删除入口）。
    pub fn request_template_delete(&mut self, index: usize) {
        let Some(temp) = self.config.temps.get(index) else {
            return;
        };
        if temp.type_ == "system" {
            return;
        }
        let key = temp.key.clone();
        let name = temp.name.clone();
        self.open_dialog(DialogState::TemplateDelete { key, name });
    }

    /// 确认删除模板：移除并写盘。
    pub fn confirm_delete_template(&mut self) {
        let Some(DialogState::TemplateDelete { key, .. }) = &self.dialog else {
            return;
        };
        let key = key.clone();
        let mut candidate = self.config.clone();
        let before = candidate.temps.len();
        candidate
            .temps
            .retain(|temp| temp.key != key || temp.type_ == "system");
        if candidate.temps.len() == before {
            self.close_dialog();
            return;
        }
        if self.persist_candidate(candidate).is_ok() {
            self.close_dialog();
        }
    }

    /// 保存模板编辑对话框（校验名称/内容/字段/数值/颜色）。
    pub fn save_template_dialog(&mut self) {
        let Some(DialogState::TemplateEdit(draft)) = &self.dialog else {
            return;
        };
        let name = draft.name.text.trim().to_string();
        if name.is_empty() {
            set_dialog_error(self, "请输入模板名称".to_string());
            return;
        }
        let display = draft.content.text.trim().to_string();
        if display.is_empty() {
            set_dialog_error(self, "请输入模板内容".to_string());
            return;
        }
        let fields = all_fields(&self.config);
        let stored = stored_template_text(&display, &fields);
        if let Some(missing) = template_unknown_field(&stored, &fields) {
            set_dialog_error(self, format!("模板引用了未定义的字段：{{{missing}}}"));
            return;
        }
        let size = match parse_font_size(&draft.size.text) {
            Ok(size) => size,
            Err(error) => {
                set_dialog_error(self, error);
                return;
            }
        };
        let color = match normalize_font_color(&draft.color.text) {
            Ok(color) => color,
            Err(error) => {
                set_dialog_error(self, error);
                return;
            }
        };
        let index = draft.index;
        let use_flag = draft.use_flag;
        let vertical_align = draft.vertical_align.clone();
        let bold = draft.bold;
        let italic = draft.italic;
        let font = draft.font.clone();
        let case_type = draft.case_type;
        let mut candidate = self.config.clone();
        let mut template = match index {
            Some(pos) => match candidate.temps.get(pos) {
                Some(existing) => existing.clone(),
                None => {
                    set_dialog_error(self, "模板已不存在，请关闭后重试".to_string());
                    return;
                }
            },
            None => new_custom_template(&candidate),
        };
        template.name = name;
        template.temp = stored;
        template.use_flag = use_flag;
        template.vertical_align = vertical_align;
        template.font = TemplateFont {
            size,
            font,
            bold,
            italic,
            color,
            case_type,
        };
        if let Some(pos) = index {
            candidate.temps[pos] = template;
        } else {
            candidate.temps.push(template);
        }
        match self.persist_candidate(candidate) {
            Ok(()) => self.close_dialog(),
            Err(error) => set_dialog_error(self, error),
        }
    }

    // ── 参数设置 ───────────────────────────────────────────────────────
    /// 切换字段显示开关（`show`）：立即写盘。
    pub fn toggle_field_show(&mut self, custom: bool, index: usize) {
        let mut candidate = self.config.clone();
        let list = if custom {
            &mut candidate.custom_temp_fields
        } else {
            &mut candidate.temp_fields
        };
        let Some(field) = list.get_mut(index) else {
            return;
        };
        field.show = !field.show;
        let _ = self.persist_candidate(candidate);
    }

    /// 打开新增自定义字段对话框。
    pub fn open_field_new(&mut self) {
        self.open_dialog(DialogState::FieldEdit(Box::new(FieldDraft::new_field(
            &self.config,
        ))));
    }

    /// 打开内置字段编辑对话框。
    pub fn open_field_builtin(&mut self, index: usize) {
        if let Some(draft) = FieldDraft::for_builtin(&self.config, index) {
            self.open_dialog(DialogState::FieldEdit(Box::new(draft)));
        }
    }

    /// 打开自定义字段编辑对话框。
    pub fn open_field_custom(&mut self, index: usize) {
        if let Some(draft) = FieldDraft::for_custom(&self.config, index) {
            self.open_dialog(DialogState::FieldEdit(Box::new(draft)));
        }
    }

    /// 请求删除自定义字段。
    pub fn request_field_delete(&mut self, index: usize) {
        let Some(field) = self.config.custom_temp_fields.get(index) else {
            return;
        };
        let key = field.key.clone();
        let name = field.name.clone();
        self.open_dialog(DialogState::FieldDelete { key, name });
    }

    /// 确认删除自定义字段：从 `custom_temp_fields` 移除并写盘。
    pub fn confirm_delete_field(&mut self) {
        let Some(DialogState::FieldDelete { key, .. }) = &self.dialog else {
            return;
        };
        let key = key.clone();
        let mut candidate = self.config.clone();
        candidate
            .custom_temp_fields
            .retain(|field| field.key != key);
        if self.persist_candidate(candidate).is_ok() {
            self.close_dialog();
        }
    }

    /// 选择内置 Logo 作为字段图片素材。
    pub fn field_pick_logo(&mut self, slot: ImageSlot, name: &str) {
        let path = self.logos_dir.join(name).to_string_lossy().into_owned();
        if let Some(DialogState::FieldEdit(draft)) = &mut self.dialog {
            draft.set_image_path(slot, path);
            draft.open_logo = None;
            draft.error = None;
        }
    }

    /// 原生文件选择返回的字段图片路径（保存时才复制到 static）。
    pub fn field_set_image_path(&mut self, slot: ImageSlot, path: &Path) {
        if let Some(DialogState::FieldEdit(draft)) = &mut self.dialog {
            draft.set_image_path(slot, path.to_string_lossy().into_owned());
            draft.open_logo = None;
            draft.error = None;
        }
    }

    /// 记录字段对话框错误（选择文件失败等）。
    pub fn field_dialog_error(&mut self, message: String) {
        set_dialog_error(self, message);
    }

    fn materialize_image(&self, key: &str, kind: &str, value: &str) -> Result<String, String> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        let path = PathBuf::from(trimmed);
        if path.is_absolute() {
            if path.parent() == Some(self.static_dir.as_path()) {
                if path.is_file() {
                    return Ok(trimmed.to_string());
                }
                return Err(format!("图片素材不存在：{trimmed}"));
            }
        } else {
            let in_static = self.static_dir.join(&path);
            if in_static.is_file() {
                return Ok(in_static.to_string_lossy().into_owned());
            }
        }
        config_store::copy_static_material(&self.static_dir, key, kind, &path)
    }

    /// 保存字段编辑对话框：校验并复制图片素材，写盘后关闭。
    pub fn save_field_dialog(&mut self) {
        let Some(DialogState::FieldEdit(draft)) = &self.dialog else {
            return;
        };
        let target = draft.target;
        let original = draft.original.clone();
        let name = if draft.name_editable {
            let trimmed = draft.name.text.trim().to_string();
            if trimmed.is_empty() {
                set_dialog_error(self, "请输入参数名称".to_string());
                return;
            }
            trimmed
        } else {
            original.name.clone()
        };
        let size = match parse_font_size(&draft.size.text) {
            Ok(size) => size,
            Err(error) => {
                set_dialog_error(self, error);
                return;
            }
        };
        let color = match normalize_font_color(&draft.color.text) {
            Ok(color) => color,
            Err(error) => {
                set_dialog_error(self, error);
                return;
            }
        };
        let key = match target {
            FieldTarget::Builtin(_) => original.key.clone(),
            FieldTarget::Custom(_) => original.key.clone(),
            FieldTarget::New => next_field_key(&self.config),
        };
        let type_ = match target {
            FieldTarget::Builtin(_) => original.type_,
            FieldTarget::Custom(_) | FieldTarget::New => {
                if draft.type_img {
                    FieldType::Img
                } else {
                    FieldType::Text
                }
            }
        };
        let mut b_img = draft.b_img.clone();
        let mut w_img = draft.w_img.clone();
        if type_ == FieldType::Img {
            if b_img.trim() != original.b_img.trim() {
                match self.materialize_image(&key, "bImg", &b_img) {
                    Ok(path) => b_img = path,
                    Err(error) => {
                        set_dialog_error(self, error);
                        return;
                    }
                }
            }
            if w_img.trim() != original.w_img.trim() {
                match self.materialize_image(&key, "wImg", &w_img) {
                    Ok(path) => w_img = path,
                    Err(error) => {
                        set_dialog_error(self, error);
                        return;
                    }
                }
            }
        }
        let item = FieldItem {
            key: key.clone(),
            name,
            show: draft.show,
            force_use: draft.force_use,
            use_flag: draft.use_flag,
            value: draft.value.text.clone(),
            type_,
            b_img,
            w_img,
            font: FontParam {
                use_flag: draft.font_use,
                bold: draft.bold,
                italic: draft.italic,
                size,
                font: draft.font.clone(),
                case_type: draft.case_type,
                color,
            },
        };
        let mut candidate = self.config.clone();
        match target {
            FieldTarget::Builtin(index) => {
                if index >= candidate.temp_fields.len() {
                    set_dialog_error(self, "字段已不存在，请关闭后重试".to_string());
                    return;
                }
                candidate.temp_fields[index] = item;
            }
            FieldTarget::Custom(index) => {
                if index >= candidate.custom_temp_fields.len() {
                    set_dialog_error(self, "字段已不存在，请关闭后重试".to_string());
                    return;
                }
                candidate.custom_temp_fields[index] = item;
            }
            FieldTarget::New => candidate.custom_temp_fields.push(item),
        }
        match self.persist_candidate(candidate) {
            Ok(()) => self.close_dialog(),
            Err(error) => set_dialog_error(self, error),
        }
    }

    // ── 字体 ───────────────────────────────────────────────────────────
    /// 切换默认字体并写盘。
    pub fn choose_default_font(&mut self, label: &str) {
        self.open_select = None;
        let mut candidate = self.config.clone();
        candidate.options.font = label.to_string();
        let _ = self.persist_candidate(candidate);
    }

    /// 打开添加字体对话框。
    pub fn open_font_add(&mut self) {
        self.open_dialog(DialogState::FontAdd(Box::new(FontDraft::new())));
    }

    /// 字体名称实时过滤 `[中文 a-z_]`。
    pub fn font_name_changed(&mut self) {
        let Some(DialogState::FontAdd(draft)) = &mut self.dialog else {
            return;
        };
        let raw = draft.name.text.clone();
        let filtered = filter_font_name(&raw);
        if filtered != raw {
            draft.name.text = filtered;
            let len = draft.name.text.len();
            draft.name.set_caret(len);
            draft.name_hint = Some("仅支持中文、字母与下划线".to_string());
        } else {
            draft.name_hint = if filtered.trim().is_empty() {
                Some("请填写字体名称".to_string())
            } else {
                None
            };
        }
        draft.error = None;
    }

    /// 原生文件选择返回的字体文件路径。
    pub fn set_font_dialog_file(&mut self, path: &Path) {
        if let Some(DialogState::FontAdd(draft)) = &mut self.dialog {
            draft.path = Some(path.to_path_buf());
            draft.error = None;
        }
    }

    /// 记录字体对话框错误。
    pub fn font_dialog_error(&mut self, message: String) {
        set_dialog_error(self, message);
    }

    /// 保存字体添加对话框：校验、复制字体文件、更新 `font.map` 并写盘。
    pub fn save_font_dialog(&mut self) {
        let Some(DialogState::FontAdd(draft)) = &self.dialog else {
            return;
        };
        let name = draft.name.text.trim().to_string();
        let Some(source) = draft.path.clone() else {
            set_dialog_error(self, "请填写完整".to_string());
            return;
        };
        if name.is_empty() {
            set_dialog_error(self, "请填写完整".to_string());
            return;
        }
        if !font_name_valid(&name) {
            set_dialog_error(
                self,
                "字体名称不合法（仅支持中文、字母、下划线）".to_string(),
            );
            return;
        }
        if font_name_duplicate(&self.config, &name) {
            set_dialog_error(self, "名称重复".to_string());
            return;
        }
        if !source.is_file() {
            set_dialog_error(self, "字体文件不存在".to_string());
            return;
        }
        let file_name = match config_store::copy_user_font(&self.font_dir, &name, &source) {
            Ok(file_name) => file_name,
            Err(error) => {
                set_dialog_error(self, error);
                return;
            }
        };
        let mut candidate = self.config.clone();
        candidate.font.dir = self.font_dir.to_string_lossy().into_owned();
        candidate.font.map.insert(name.clone(), file_name.clone());
        match self.persist_candidate(candidate) {
            Ok(()) => self.close_dialog(),
            Err(error) => {
                let _ = config_store::remove_font_file(&self.font_dir, &file_name);
                set_dialog_error(self, error);
            }
        }
    }

    /// 请求删除用户字体。
    pub fn request_font_delete(&mut self, name: &str) {
        if self.config.font.map.contains_key(name) {
            self.open_dialog(DialogState::FontDelete {
                name: name.to_string(),
            });
        }
    }

    /// 确认删除用户字体：删除文件与记录，被引用的默认/模板/字段字体回退，写盘。
    pub fn confirm_delete_font(&mut self) {
        let Some(DialogState::FontDelete { name }) = &self.dialog else {
            return;
        };
        let name = name.clone();
        let mut candidate = self.config.clone();
        let Some(file) = candidate.font.map.shift_remove(&name) else {
            self.close_dialog();
            self.config_error = Some(format!("记录不存在：{name}"));
            return;
        };
        if let Err(error) = config_store::remove_font_file(&self.font_dir, &file) {
            self.close_dialog();
            self.config_error = Some(error);
            return;
        }
        if candidate.options.font == name {
            candidate.options.font = DEFAULT_FONT.to_string();
        }
        for temp in &mut candidate.temps {
            if temp.font.font == name {
                temp.font.font.clear();
            }
        }
        for field in candidate
            .temp_fields
            .iter_mut()
            .chain(candidate.custom_temp_fields.iter_mut())
        {
            if field.font.font == name {
                field.font.font.clear();
            }
        }
        let _ = self.persist_candidate(candidate);
        self.close_dialog();
    }
}

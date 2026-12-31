//! 设置页纯逻辑：模板/字段 key、字段名双向转换、字体与颜色校验、素材命名。

use framing_core::config::Config;
use framing_core::fields::{CaseType, FieldItem, FontParam};
use framing_core::template::{Template, TemplateFont, match_any_str_fields, match_fields};
use rune::TextEdit;
use rune_kit::ComboboxOption;

/// 无指定字体时回退的默认字体。
pub const DEFAULT_FONT: &str = "PingFang SC";

/// 内置字体（系统 + 随资源目录加载的 4 个字体族）与来源标签。
pub const BUILTIN_FONTS: [(&str, &str); 5] = [
    ("PingFang SC", "系统"),
    ("春风楷", "内置"),
    ("千图小兔", "内置"),
    ("FrederickatheGreat", "内置"),
    ("Neoneon", "内置"),
];

/// 模板/字段字体下拉选项：5 个内置 + `config.font.map` 中的用户字体（去重、保持顺序）。
pub fn font_choices(config: &Config) -> Vec<String> {
    let mut names: Vec<String> = BUILTIN_FONTS
        .iter()
        .map(|(name, _)| (*name).to_string())
        .collect();
    for key in config.font.map.keys() {
        if !names.contains(key) {
            names.push(key.clone());
        }
    }
    names
}

/// 字体来源标签。
pub fn font_source(name: &str) -> &'static str {
    BUILTIN_FONTS
        .iter()
        .find(|(builtin, _)| *builtin == name)
        .map_or("用户", |(_, label)| *label)
}

/// 字体选择器候选项：5 个内置 + 全部系统族（去重；已在内置里出现过的跳过）。
/// `detail` 是来源标签，内置过滤会同时搜名称与标签。
pub fn font_picker_options(system_families: &[String]) -> Vec<ComboboxOption> {
    let mut options: Vec<ComboboxOption> = BUILTIN_FONTS
        .iter()
        .map(|(name, _)| ComboboxOption::new(*name, *name).detail("内置"))
        .collect();
    for family in system_families {
        if family.trim().is_empty()
            || family.starts_with('.')
            || options.iter().any(|option| option.id == *family)
        {
            continue;
        }
        options.push(ComboboxOption::new(family.clone(), family.clone()).detail("系统"));
    }
    options
}

/// 下一张新自定义模板的唯一 key（`custom-template-<n>`）。
pub fn next_template_key(config: &Config) -> String {
    let mut n = 1usize;
    loop {
        let candidate = format!("custom-template-{n}");
        if !config.temps.iter().any(|temp| temp.key == candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// 下一个新自定义字段的唯一 key（`customField<n>`）。
pub fn next_field_key(config: &Config) -> String {
    let mut n = 1usize;
    loop {
        let candidate = format!("customField{n}");
        let used = config
            .temp_fields
            .iter()
            .chain(config.custom_temp_fields.iter())
            .any(|field| field.key == candidate);
        if !used {
            return candidate;
        }
        n += 1;
    }
}

/// 按 Electron 规则过滤字体名称：只保留中文字符、ASCII 字母与下划线。
pub fn filter_font_name(raw: &str) -> String {
    raw.chars()
        .filter(|ch| {
            ('\u{4E00}'..='\u{9FA5}').contains(ch) || ch.is_ascii_alphabetic() || *ch == '_'
        })
        .collect()
}

/// 字体名称是否非空且合法（过滤后与原文一致）。
pub fn font_name_valid(name: &str) -> bool {
    let trimmed = name.trim();
    !trimmed.is_empty() && filter_font_name(trimmed) == trimmed
}

/// 字体名称是否与内置或用户字体重复。
pub fn font_name_duplicate(config: &Config, name: &str) -> bool {
    BUILTIN_FONTS.iter().any(|(builtin, _)| *builtin == name) || config.font.map.contains_key(name)
}

/// 解析字体大小百分比：非负有限数，保留两位小数。
pub fn parse_font_size(text: &str) -> Result<f64, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("请输入字体大小".to_string());
    }
    let value = trimmed
        .parse::<f64>()
        .map_err(|_| "字体大小必须是数字".to_string())?;
    if !value.is_finite() || value < 0.0 {
        return Err("字体大小必须是不小于 0 的数字".to_string());
    }
    Ok((value * 100.0).round() / 100.0)
}

fn alpha_text(alpha: f64) -> String {
    let clamped = alpha.clamp(0.0, 1.0);
    let rounded = (clamped * 1000.0).round() / 1000.0;
    let mut text = format!("{rounded:.3}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text.is_empty() {
        "0".to_string()
    } else {
        text
    }
}

fn rgba_text(r: u8, g: u8, b: u8, alpha: f64) -> String {
    format!("rgba({r}, {g}, {b}, {})", alpha_text(alpha))
}

/// 校验并规范化字体颜色：空串表示默认；支持 `#rgb`、`#rrggbb`、`#rrggbbaa`、
/// `rgba(...)`、`rgb(...)` 与 CSS 颜色名。返回可交给 core 解析的字符串。
pub fn normalize_font_color(text: &str) -> Result<String, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if framing_core::text::raster::gamma::parse_color(trimmed).is_ok() {
        return Ok(trimmed.to_string());
    }
    if let Some(hex) = trimmed.strip_prefix('#') {
        let bytes = hex.as_bytes();
        if bytes.len() == 4 && bytes.iter().all(u8::is_ascii_hexdigit) {
            let nibble = |ch: u8| -> u8 {
                match ch {
                    b'0'..=b'9' => ch - b'0',
                    b'a'..=b'f' => ch - b'a' + 10,
                    _ => ch - b'A' + 10,
                }
            };
            let r = nibble(bytes[0]) * 17;
            let g = nibble(bytes[1]) * 17;
            let b = nibble(bytes[2]) * 17;
            let a = f64::from(nibble(bytes[3]) * 17) / 255.0;
            return Ok(rgba_text(r, g, b, a));
        }
        if bytes.len() == 8 && bytes.iter().all(u8::is_ascii_hexdigit) {
            let byte = |pair: &[u8]| -> u8 {
                let hi = match pair[0] {
                    b'0'..=b'9' => pair[0] - b'0',
                    b'a'..=b'f' => pair[0] - b'a' + 10,
                    _ => pair[0] - b'A' + 10,
                };
                let lo = match pair[1] {
                    b'0'..=b'9' => pair[1] - b'0',
                    b'a'..=b'f' => pair[1] - b'a' + 10,
                    _ => pair[1] - b'A' + 10,
                };
                hi * 16 + lo
            };
            let r = byte(&bytes[0..2]);
            let g = byte(&bytes[2..4]);
            let b = byte(&bytes[4..6]);
            let a = f64::from(byte(&bytes[6..8])) / 255.0;
            return Ok(rgba_text(r, g, b, a));
        }
    }
    if let Ok([r, g, b]) = framing_core::render::bg::parse_color(trimmed) {
        let alpha = if trimmed.eq_ignore_ascii_case("transparent") {
            0.0
        } else {
            1.0
        };
        return Ok(rgba_text(r, g, b, alpha));
    }
    Err(format!(
        "颜色无效：{trimmed}（支持 #rrggbb、#rrggbbaa、rgba(...) 或 CSS 颜色名）"
    ))
}

/// 所有可被模板引用的字段（相机参数在前、自定义参数在后）。
pub fn all_fields(config: &Config) -> Vec<FieldItem> {
    config
        .temp_fields
        .iter()
        .chain(config.custom_temp_fields.iter())
        .cloned()
        .collect()
}

/// 存储态 `{Key}` → 显示态 `{字段名}`。
pub fn display_template_text(stored: &str, fields: &[FieldItem]) -> String {
    let Some(matched) = match_fields(stored) else {
        return stored.to_string();
    };
    let mut out = stored.to_string();
    for (key, field_match) in matched {
        if let Some(field) = fields.iter().find(|field| field.key == key) {
            out = out.replace(&field_match.temp, &format!("{{{}}}", field.name));
        }
    }
    out
}

/// 显示态 `{字段名}`（或手输 `{Key}`）→ 存储态 `{Key}`。
pub fn stored_template_text(display: &str, fields: &[FieldItem]) -> String {
    let Some(matched) = match_any_str_fields(display) else {
        return display.to_string();
    };
    let mut out = display.to_string();
    for (inner, field_match) in matched {
        let field = fields.iter().find(|field| field.name == inner).or_else(|| {
            fields
                .iter()
                .find(|field| field.key.eq_ignore_ascii_case(&inner))
        });
        if let Some(field) = field {
            out = out.replace(&field_match.temp, &format!("{{{}}}", field.key));
        }
    }
    out
}

/// 校验模板内容引用的字段都已定义；返回第一个未定义字段的错误。
pub fn template_unknown_field(stored: &str, fields: &[FieldItem]) -> Option<String> {
    let matched = match_fields(stored)?;
    matched.keys().find_map(|key| {
        if fields.iter().any(|field| field.key == *key) {
            None
        } else {
            Some(key.clone())
        }
    })
}

/// 在光标/选区处插入文本；没有选区时插入到当前光标，初始状态构造时把光标放在末尾。
pub fn insert_at_edit(edit: &mut TextEdit, text: &str) {
    let (start, end) = edit.range();
    let start = start.min(edit.text.len());
    let end = end.min(edit.text.len()).max(start);
    if !edit.text.is_char_boundary(start) || !edit.text.is_char_boundary(end) {
        edit.text.push_str(text);
        let len = edit.text.len();
        edit.set_caret(len);
        return;
    }
    edit.text.replace_range(start..end, text);
    edit.set_caret(start + text.len());
}

/// 构造一个光标位于末尾的 [`TextEdit`]（无焦点时字段插入落在末尾）。
pub fn edit_at_end(text: &str) -> TextEdit {
    let mut edit = TextEdit::new(text);
    let len = edit.text.len();
    edit.set_caret(len);
    edit
}

/// 字段/模板字体默认值（模板字体大小默认 2.2）。
pub fn default_template_font() -> TemplateFont {
    TemplateFont::default()
}

/// 字段字体默认值（大小默认 2.2，与模板一致）。
pub fn default_field_font() -> FontParam {
    FontParam {
        size: 2.2,
        ..FontParam::default()
    }
}

/// 新自定义模板的默认值。
pub fn new_custom_template(config: &Config) -> Template {
    Template {
        key: next_template_key(config),
        name: String::new(),
        temp: String::new(),
        use_flag: false,
        type_: "custom".to_string(),
        height: None,
        vertical_align: "baseline".to_string(),
        font: default_template_font(),
        position: Default::default(),
    }
}

/// 新自定义字段的默认值。
pub fn new_custom_field(config: &Config) -> FieldItem {
    FieldItem {
        key: next_field_key(config),
        name: String::new(),
        show: true,
        force_use: false,
        use_flag: false,
        value: String::new(),
        type_: framing_core::fields::FieldType::Text,
        b_img: String::new(),
        w_img: String::new(),
        font: default_field_font(),
    }
}

/// 文件名（兼容路径分隔符）。
pub fn file_name_of(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
        .to_string()
}

/// 素材键名在文件名中的安全形式（仅保留 ASCII 字母数字、`-`、`_`）。
pub fn safe_material_key(key: &str) -> String {
    let cleaned: String = key
        .chars()
        .map(|ch| {
            if ch.is_alphanumeric() || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "field".to_string()
    } else {
        cleaned
    }
}

/// 图片扩展名是否受支持。
pub fn image_ext_allowed(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "svg" | "png" | "jpg" | "jpeg" | "webp" | "gif"
    )
}

/// 字体文件扩展名是否受支持。
pub fn font_ext_allowed(ext: &str) -> bool {
    matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc")
}

/// 提取并规范化受支持的图片扩展名。
pub fn image_ext_of(path: &str) -> Option<String> {
    let ext = path.rsplit('.').next()?;
    let lower = ext.to_ascii_lowercase();
    image_ext_allowed(&lower).then_some(lower)
}

/// 根据文件头识别图片扩展名（源文件无扩展名或扩展名不受支持时使用）。
pub fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some("png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("jpg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("gif");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("webp");
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(1024)]);
    if head.to_ascii_lowercase().contains("<svg") {
        return Some("svg");
    }
    None
}

/// 素材目标文件名：`<key>_bImg.<ext>` / `<key>_wImg.<ext>`。
pub fn material_file_name(key: &str, kind: &str, ext: &str) -> String {
    format!("{}_{kind}.{ext}", safe_material_key(key))
}

/// 字段字体参数从一个已有 [`FontParam`] 构造文本输入初值。
pub fn size_text(size: f64) -> String {
    let mut text = format!("{size:.2}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

/// 大小写选择下拉的选项标签。
pub fn case_type_label(case_type: CaseType) -> &'static str {
    match case_type {
        CaseType::Default => "默认",
        CaseType::Lowcase => "小写",
        CaseType::Upcase => "大写",
    }
}

/// 从下拉标签解析大小写变换。
pub fn parse_case_type(label: &str) -> CaseType {
    match label {
        "大写" => CaseType::Upcase,
        "小写" => CaseType::Lowcase,
        _ => CaseType::Default,
    }
}

/// 垂直对齐下拉标签。
pub fn vertical_align_label(value: &str) -> &'static str {
    if value == "center" {
        "居中对齐"
    } else {
        "基线对齐"
    }
}

/// 从垂直对齐标签解析存储值。
pub fn parse_vertical_align(label: &str) -> String {
    if label == "居中对齐" {
        "center".to_string()
    } else {
        "baseline".to_string()
    }
}

/// 字体大小写变换的显示标签列表。
pub const CASE_LABELS: [&str; 3] = ["默认", "大写", "小写"];

/// 对齐标签列表。
pub const ALIGN_LABELS: [&str; 2] = ["基线对齐", "居中对齐"];

#[cfg(test)]
mod tests {
    use super::*;
    use framing_core::fields::FieldType;

    fn field(key: &str, name: &str) -> FieldItem {
        FieldItem::default_option(key, name, "")
    }

    #[test]
    fn template_and_field_keys_skip_existing() {
        let mut config = Config::default();
        assert_eq!(next_template_key(&config), "custom-template-1");
        config.temps[0].key = "custom-template-1".to_string();
        config.temps.push(Template {
            key: "other-key".to_string(),
            ..Template::default()
        });
        assert_eq!(next_template_key(&config), "custom-template-2");
        assert_eq!(next_field_key(&config), "customField1");
        config.custom_temp_fields.push(FieldItem {
            key: "customField1".to_string(),
            ..FieldItem::default_option("", "", "")
        });
        config.temp_fields.push(FieldItem {
            key: "customField2".to_string(),
            ..FieldItem::default_option("", "", "")
        });
        assert_eq!(next_field_key(&config), "customField3");
    }

    #[test]
    fn template_text_round_trips_field_names_and_accepts_typed_keys() {
        let fields = vec![field("Make", "Logo"), field("Model", "型号")];
        let display = display_template_text("{Make} {Model}", &fields);
        assert_eq!(display, "{Logo} {型号}");
        assert_eq!(stored_template_text(&display, &fields), "{Make} {Model}");
        assert_eq!(stored_template_text("{Model}", &fields), "{Model}");
        assert_eq!(stored_template_text("{型号}", &fields), "{Model}");
        assert_eq!(stored_template_text("{Unknown}", &fields), "{Unknown}");
    }

    #[test]
    fn template_unknown_field_reports_missing_key() {
        let fields = vec![field("Model", "型号")];
        assert_eq!(template_unknown_field("{Model}", &fields), None);
        assert_eq!(
            template_unknown_field("{Model} {Nope}", &fields),
            Some("Nope".to_string())
        );
    }

    #[test]
    fn insert_at_edit_replaces_selection_and_moves_caret() {
        let mut edit = edit_at_end("ab");
        insert_at_edit(&mut edit, "{型号}");
        assert_eq!(edit.text, "ab{型号}");
        edit.set_selection(0, 1);
        insert_at_edit(&mut edit, "X");
        assert_eq!(edit.text, "Xb{型号}");
        assert_eq!(edit.range(), (1, 1));
    }

    #[test]
    fn font_name_filter_duplicate_and_validity() {
        assert_eq!(filter_font_name("My_Font 123-!"), "My_Font");
        assert_eq!(filter_font_name("细体_abc"), "细体_abc");
        assert!(font_name_valid("细体_abc"));
        assert!(!font_name_valid("abc123"));
        assert!(!font_name_valid(""));
        let mut config = Config::default();
        assert!(font_name_duplicate(&config, "PingFang SC"));
        assert!(font_name_duplicate(&config, "春风楷"));
        assert!(!font_name_duplicate(&config, "自定义字体"));
        config
            .font
            .map
            .insert("自定义字体".to_string(), "x.ttf".to_string());
        assert!(font_name_duplicate(&config, "自定义字体"));
        let options = font_choices(&config);
        assert_eq!(options.len(), 6);
        assert_eq!(font_source("PingFang SC"), "系统");
        assert_eq!(font_source("千图小兔"), "内置");
        assert_eq!(font_source("自定义字体"), "用户");
    }

    #[test]
    fn font_size_and_color_validation() {
        assert_eq!(parse_font_size(" 2.345 "), Ok(2.35));
        assert_eq!(parse_font_size("0"), Ok(0.0));
        assert!(parse_font_size("").is_err());
        assert!(parse_font_size("-1").is_err());
        assert!(parse_font_size("inf").is_err());
        assert_eq!(normalize_font_color("").unwrap(), "");
        assert_eq!(normalize_font_color("#ff0000").unwrap(), "#ff0000");
        assert_eq!(
            normalize_font_color("#ff000080").unwrap(),
            "rgba(255, 0, 0, 0.502)"
        );
        assert_eq!(
            normalize_font_color("rgba(10, 20, 30, 0.5)").unwrap(),
            "rgba(10, 20, 30, 0.5)"
        );
        assert_eq!(normalize_font_color("red").unwrap(), "rgba(255, 0, 0, 1)");
        assert!(normalize_font_color("not-a-color").is_err());
        assert!(normalize_font_color("#12").is_err());
    }

    #[test]
    fn image_extensions_sniffing_and_material_names() {
        assert_eq!(image_ext_of("a.PNG"), Some("png".to_string()));
        assert_eq!(image_ext_of("a.bmp"), None);
        assert_eq!(detect_image_ext(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(detect_image_ext(b"<svg xmlns=\"...\"></svg>"), Some("svg"));
        assert_eq!(detect_image_ext(b"nope"), None);
        assert_eq!(
            material_file_name("customField1", "bImg", "svg"),
            "customField1_bImg.svg"
        );
        assert_eq!(
            material_file_name("../bad key", "wImg", "png"),
            "___bad_key_wImg.png"
        );
        assert!(font_ext_allowed("TTF"));
        assert!(!font_ext_allowed("woff"));
    }

    #[test]
    fn defaults_for_new_template_and_field() {
        let config = Config::default();
        let empty = new_custom_template(&config);
        assert_eq!(empty.key, "custom-template-1");
        assert!(!empty.use_flag);
        assert_eq!(empty.vertical_align, "baseline");
        assert_eq!(empty.type_, "custom");
        assert_eq!(empty.font.size, 2.2);
        assert!(empty.height.is_none());
        let field = new_custom_field(&config);
        assert_eq!(field.key, "customField1");
        assert_eq!(field.type_, FieldType::Text);
        assert_eq!(field.font.size, 2.2);
    }

    #[test]
    fn font_picker_options_dedup_and_label_sources() {
        let system = vec![
            "PingFang SC".to_string(),
            "Songti SC".to_string(),
            ".Hidden Internal".to_string(),
            " ".to_string(),
        ];
        let options = font_picker_options(&system);
        let ids: Vec<&str> = options.iter().map(|option| option.id.as_str()).collect();
        assert_eq!(ids[0], "PingFang SC");
        assert_eq!(ids.iter().filter(|id| **id == "PingFang SC").count(), 1);
        assert!(ids.contains(&"Songti SC"));
        assert!(!ids.iter().any(|id| id.starts_with('.')));
        assert!(!ids.iter().any(|id| id.trim().is_empty()));
        let detail = |id: &str| {
            options
                .iter()
                .find(|option| option.id == id)
                .map(|option| option.detail.as_str())
        };
        assert_eq!(detail("Songti SC"), Some("系统"));
        assert_eq!(detail("春风楷"), Some("内置"));
    }
}

use std::sync::LazyLock;

use framing_core::config::Options;
use framing_core::exif::model::Exif;
use framing_core::fields::{CaseType, FieldItem, FieldType, FontParam};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::template::{Template, TemplateFont};
use framing_core::text::layout::{get_font, get_max_font_param, merge_font_param};
use framing_core::text::segment::{SlotItem, SlotValue, TextItem, gen_text_img};

#[expect(dead_code, reason = "拆分时两边各留一份辅助函数，本文件前半段暂未用到")]
fn book() -> &'static FontBook {
    static BOOK: LazyLock<FontBook> = LazyLock::new(|| {
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        FontBook::load(&dir, &SystemFonts::empty())
    });
    &BOOK
}

fn template(temp: &str) -> Template {
    Template {
        use_flag: true,
        temp: temp.to_string(),
        font: TemplateFont {
            size: 10.0,
            ..TemplateFont::default()
        },
        ..Template::default()
    }
}

fn field(key: &str) -> FieldItem {
    FieldItem::default_option(key, key, "")
}

fn no_logo(_: &str) -> bool {
    false
}

#[test]
fn font_spelling_edge_cases() {
    let tpl = TemplateFont {
        size: 0.0,
        bold: true,
        italic: true,
        ..TemplateFont::default()
    };
    assert_eq!(get_font(&tpl, None), "bold italic PingFang SC");
    // extra.use 为真用 extra 的四个字段全覆盖（含粗体清零），但字号仍被模板假值拉回
    let extra = FontParam {
        use_flag: true,
        size: 50.0,
        ..FontParam::default()
    };
    assert_eq!(get_font(&tpl, Some(&extra)), "PingFang SC");
    let nan_size = TemplateFont {
        size: f64::NAN,
        ..TemplateFont::default()
    };
    let extra = FontParam {
        use_flag: true,
        size: 50.0,
        ..FontParam::default()
    };
    assert_eq!(get_font(&nan_size, Some(&extra)), "PingFang SC");
    assert_eq!(get_font(&nan_size, None), "PingFang SC");
    // extra.use 假时完全忽略 extra
    let tpl = TemplateFont {
        size: 120.0,
        font: "Arial".to_string(),
        ..TemplateFont::default()
    };
    let extra = FontParam {
        use_flag: false,
        bold: true,
        italic: true,
        size: 9.0,
        font: "Serif".to_string(),
        ..FontParam::default()
    };
    assert_eq!(get_font(&tpl, Some(&extra)), "120px Arial, PingFang SC");
    // 具体字号字符串要用 JS 数值转字符串
    let tpl = TemplateFont {
        size: 125.03999999999999,
        ..TemplateFont::default()
    };
    assert_eq!(get_font(&tpl, None), "125.03999999999999px PingFang SC");
    let tpl = TemplateFont {
        size: 134.16,
        ..TemplateFont::default()
    };
    assert_eq!(get_font(&tpl, None), "134.16px PingFang SC");
}

#[test]
fn merge_and_max_edges() {
    let tpl = TemplateFont {
        size: 10.0,
        font: "Arial".to_string(),
        bold: true,
        italic: false,
        color: "#tpl".to_string(),
        case_type: CaseType::Upcase,
    };
    // slot 不存在
    let merged = merge_font_param(&tpl, None);
    assert!(!merged.use_flag);
    assert_eq!(merged.case_type, CaseType::Upcase);
    // slot.use 假：返回模板字体，use 为假
    let slot = FontParam {
        use_flag: false,
        size: 99.0,
        color: "#x".to_string(),
        case_type: CaseType::Lowcase,
        ..FontParam::default()
    };
    let merged = merge_font_param(&tpl, Some(&slot));
    assert!(!merged.use_flag);
    assert_eq!(merged.size, 10.0);
    assert_eq!(merged.case_type, CaseType::Upcase);
    // slot.use 真：bold 假不能关掉模板粗体；size 0、空串回退模板；caseType 恒取 slot
    let slot = FontParam {
        use_flag: true,
        size: 0.0,
        case_type: CaseType::Lowcase,
        ..FontParam::default()
    };
    let merged = merge_font_param(&tpl, Some(&slot));
    assert!(merged.use_flag);
    assert!(merged.bold);
    assert_eq!(merged.size, 10.0);
    assert_eq!(merged.font, "Arial");
    assert_eq!(merged.color, "#tpl");
    assert_eq!(merged.case_type, CaseType::Lowcase);
    // max：空列表就是模板；只看 use 为真的；已有粗体不回退
    let max = get_max_font_param(&[], &tpl);
    assert_eq!(max.size, 10.0);
    assert!(max.bold);
    assert!(!max.use_flag);
    let small = FontParam {
        use_flag: true,
        size: 3.0,
        ..FontParam::default()
    };
    let unused = FontParam {
        use_flag: false,
        bold: true,
        size: 999.0,
        ..FontParam::default()
    };
    let max = get_max_font_param(&[small, unused], &tpl);
    assert_eq!(max.size, 10.0);
    let mut tpl_not_bold = tpl.clone();
    tpl_not_bold.bold = false;
    let bold_slot = FontParam {
        use_flag: true,
        bold: true,
        size: 3.0,
        ..FontParam::default()
    };
    let max = get_max_font_param(&[bold_slot], &tpl_not_bold);
    assert!(max.bold);
    assert_eq!(max.size, tpl_not_bold.size);
}

#[test]
fn segment_skips_empty_and_undefined_field_errors() {
    let options = Options::default();
    let exif = Exif::default();
    let fields = vec![field("Model")];
    let plans = gen_text_img(
        &exif,
        &options,
        &fields,
        &[template("  "), template("{Model}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert!(plans.is_empty());
    let error = gen_text_img(
        &exif,
        &options,
        &[],
        &[template("{Nope}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap_err();
    assert!(error.to_string().contains("模板引用了未定义的字段"));
}

#[test]
fn segment_no_field_plain_text() {
    let plans = gen_text_img(
        &Exif::default(),
        &Options::default(),
        &[],
        &[template(" hello world ")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(
        plans[0].items,
        vec![TextItem::Text("hello world".to_string())]
    );
}

#[test]
fn segment_shown_false_and_empty_values_keep_alignment() {
    let exif = Exif {
        model: "X1".to_string(),
        iso: "400".to_string(),
        ..Exif::default()
    };
    let mut make = field("Make");
    make.show = false;
    let fields = vec![make, field("Model")];
    let plans = gen_text_img(
        &exif,
        &Options::default(),
        &fields,
        &[template("{Make} {Model}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans.len(), 1);
    // "{Make} {Model}" 中 Make 隐藏后文本先 trim 再切分，两端公共文本都是空串；
    // Model 经 ExifFormat 格式化后是小写的 "x1"。
    assert_eq!(
        plans[0].items,
        vec![
            TextItem::Text(String::new()),
            TextItem::Slot(SlotItem {
                value: SlotValue::Text("x1".to_string()),
                font: FontParam::default(),
            }),
            TextItem::Text(String::new()),
        ]
    );
    // Make 字段显 false 且无其他有效槽位时整模板跳过
    let plans = gen_text_img(
        &exif,
        &Options::default(),
        &fields,
        &[template("{Make}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert!(plans.is_empty());
    // 值为空白的文本槽位是占位空槽：与另一有效槽位共存时对象被跳过，但下标对齐
    let plans = gen_text_img(
        &exif,
        &Options::default(),
        &[field("Make"), field("Model")],
        &[template("{Make}{Model}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans.len(), 1);
    assert!(matches!(
        &plans[0].items[2],
        TextItem::Slot(slot) if slot.value == SlotValue::Text("x1".to_string())
    ));
    // 只有空槽位且多段时跳过模板
    let plans = gen_text_img(
        &Exif::default(),
        &Options::default(),
        &[field("Make"), field("ISO")],
        &[template("{Make}  {ISO}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert!(plans.is_empty());
}

#[test]
fn segment_same_field_twice_only_replaces_first() {
    let exif = Exif {
        model: "X1".to_string(),
        ..Exif::default()
    };
    let plans = gen_text_img(
        &exif,
        &Options::default(),
        &[field("Model")],
        &[template("{Model} {Model}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(
        plans[0].items.last(),
        Some(&TextItem::Text(" {Model}".to_string()))
    );
}

#[test]
fn segment_single_part_without_marker_survives() {
    // 字段隐藏替换为空后只剩一段非空公共文本：单段且非空，不跳过模板
    let mut make = field("Make");
    make.show = false;
    let plans = gen_text_img(
        &Exif::default(),
        &Options::default(),
        &[make],
        &[template("{Make}x")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].items, vec![TextItem::Text("x".to_string())]);
}

#[test]
fn segment_template_case_transforms_common_text_only() {
    let mut tpl = template("{Model} abc");
    tpl.font.size = 10.0;
    tpl.font.case_type = CaseType::Upcase;
    let exif = Exif {
        model: "x1".to_string(),
        ..Exif::default()
    };
    let plans = gen_text_img(
        &exif,
        &Options::default(),
        &[field("Model")],
        &[tpl],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans[0].items[0], TextItem::Text(String::new()));
    assert_eq!(
        plans[0].items[1],
        TextItem::Slot(SlotItem {
            value: SlotValue::Text("x1".to_string()),
            font: FontParam::default(),
        })
    );
    assert_eq!(plans[0].items[2], TextItem::Text(" ABC".to_string()));
}

#[test]
fn segment_image_field_solid_bg_selection() {
    let mut make = field("Make");
    make.type_ = FieldType::Img;
    make.use_flag = true;
    make.force_use = true;
    make.b_img = "file:///logo/sony-b.svg".to_string();
    make.w_img = "file:///logo/sony-w.svg".to_string();
    let make_exif = Exif {
        make: "SONY".to_string(),
        ..Exif::default()
    };
    let dark = Options {
        solid_bg: false,
        ..Options::default()
    };
    let plans = gen_text_img(
        &make_exif,
        &dark,
        &[make.clone()],
        &[template("{Make}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert!(matches!(
        &plans[0].items[1],
        TextItem::Slot(slot) if slot.value == SlotValue::Image("file:///logo/sony-w.svg".to_string())
    ));
    let light = Options {
        solid_bg: true,
        ..Options::default()
    };
    let plans = gen_text_img(
        &make_exif,
        &light,
        &[make.clone()],
        &[template("{Make}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert!(matches!(
        &plans[0].items[1],
        TextItem::Slot(slot) if slot.value == SlotValue::Image("file:///logo/sony-b.svg".to_string())
    ));
    // 地址为空时是空槽；与另一有效槽位共存时计划仍在
    let mut empty_url = field("Make");
    empty_url.type_ = FieldType::Img;
    empty_url.use_flag = true;
    empty_url.force_use = true;
    let model_exif = Exif {
        model: "M2".to_string(),
        ..Exif::default()
    };
    let plans = gen_text_img(
        &model_exif,
        &dark,
        &[empty_url, field("Model")],
        &[template("{Make}{Model}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert_eq!(plans.len(), 1);
    assert!(matches!(
        &plans[0].items[2],
        TextItem::Slot(slot) if matches!(slot.value, SlotValue::Text(_))
    ));
    // 地址为 "false" 时是空槽；模板里只有这一个槽位时整模板被跳过
    make.w_img = "false".to_string();
    let plans = gen_text_img(
        &make_exif,
        &dark,
        &[make.clone()],
        &[template("x{Make}")],
        100.0,
        "/logo",
        &no_logo,
    )
    .unwrap();
    assert!(plans.is_empty());
    let _ = FieldType::Img;
}

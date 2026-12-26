use std::sync::LazyLock;

use framing_core::config::{Config, Options};
use framing_core::exif::model::Exif;
use framing_core::fields::{CaseType, FieldItem, FontParam};
use framing_core::font::{FontBook, SystemFonts};
use framing_core::template::{Template, TemplateFont};
use framing_core::text::layers::build_layers;
use framing_core::text::layout::{SegmentType, create_text_img, svg_natural_size};
use framing_core::text::segment::{SlotItem, SlotValue, TextItem};

fn book() -> &'static FontBook {
    static BOOK: LazyLock<FontBook> = LazyLock::new(|| {
        let dir =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/assets/font");
        FontBook::load(&dir, &SystemFonts::scan())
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

#[expect(dead_code, reason = "拆分时两边各留一份辅助函数，本文件后半段暂未用到")]
fn field(key: &str) -> FieldItem {
    FieldItem::default_option(key, key, "")
}

#[expect(dead_code, reason = "拆分时两边各留一份辅助函数，本文件后半段暂未用到")]
fn no_logo(_: &str) -> bool {
    false
}

#[test]
fn layout_empty_and_whitespace_items() {
    let template = template("x");
    let empty_book = FontBook::empty();
    let options = Options::default();
    assert!(
        create_text_img(&empty_book, &template, &[], 100.0, &options, &|_| None)
            .unwrap()
            .is_none()
    );
    // 只有空白字符串项时遗留仍返回一层（宽 60、高为默认高、无段）
    let whitespace = vec![TextItem::Text("  ".to_string())];
    let geometry = create_text_img(
        &empty_book,
        &template,
        &whitespace,
        100.0,
        &options,
        &|_| None,
    )
    .unwrap()
    .unwrap();
    assert!(geometry.segments.is_empty());
    assert_eq!(geometry.canvas_w, 60);
    // 中间空白保留，首尾空白跳过
    let items = vec![
        TextItem::Text("  ".to_string()),
        TextItem::Text("a".to_string()),
        TextItem::Text(" ".to_string()),
        TextItem::Text("b".to_string()),
        TextItem::Text("\t".to_string()),
    ];
    let geometry = create_text_img(book(), &template, &items, 100.0, &options, &|_| None)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.segments.len(), 3);
    assert_eq!(geometry.segments[1].value, " ");
    assert_eq!(geometry.segments[1].h, 0.0);
    assert_eq!(geometry.segments[0].x, 30.0);
}

#[test]
fn layout_template_height_truncation_and_defaults() {
    let empty_book = FontBook::empty();
    let options = Options::default();
    let items = vec![TextItem::Text("a".to_string())];
    for (height, expected) in [
        (Some(41.9), 41),
        (Some(0.0), 0),
        (Some(f64::NAN), 0),
        (Some(-5.0), 0),
        (Some(f64::INFINITY), 0),
    ] {
        let mut tpl = template("x");
        tpl.height = height;
        tpl.font.size = 0.0;
        let geometry = create_text_img(&empty_book, &tpl, &items, 0.0, &options, &|_| None)
            .unwrap()
            .unwrap();
        assert_eq!(geometry.canvas_h, expected, "height={height:?}");
    }
    // 无高度且文字边距为 0 时默认高取最大槽字体（此处模板字号经 get_text_temp_list 外的直接对象）
    let mut tpl = template("x");
    tpl.font.size = 33.0;
    let geometry = create_text_img(&empty_book, &tpl, &items, 0.0, &options, &|_| None)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.canvas_h, 33);
    // 边距分支：margin 较大时默认高由测量项给出
    let options = Options {
        text_margin: 10.0,
        ..Options::default()
    };
    let geometry = create_text_img(&empty_book, &tpl, &items, 1000.0, &options, &|_| None)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.canvas_h, 200);
    // text_margin 为 0 时按 0
    let options = Options {
        text_margin: 0.0,
        ..Options::default()
    };
    let geometry = create_text_img(&empty_book, &tpl, &items, 1000.0, &options, &|_| None)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.canvas_h, 33);
    // text_margin 为 NaN 时按 0
    let options = Options {
        text_margin: f64::NAN,
        ..Options::default()
    };
    let geometry = create_text_img(&empty_book, &tpl, &items, 1000.0, &options, &|_| None)
        .unwrap()
        .unwrap();
    assert_eq!(geometry.canvas_h, 33);
}

#[test]
fn layout_colors_and_case_and_alignment() {
    let empty_book = FontBook::empty();
    let options = Options::default();
    let mut tpl = template("x");
    tpl.height = Some(100.0);
    tpl.font.color = "#111".to_string();
    tpl.font.case_type = CaseType::Upcase;
    tpl.vertical_align = "center".to_string();
    // 槽位 use 假：颜色仍用槽位原始颜色；值按合并后的模板大写转换
    let slot = SlotItem {
        value: SlotValue::Text("ab".to_string()),
        font: FontParam {
            color: "#222".to_string(),
            ..FontParam::default()
        },
    };
    let geometry = create_text_img(
        &empty_book,
        &tpl,
        &[TextItem::Slot(slot)],
        100.0,
        &options,
        &|_| None,
    )
    .unwrap()
    .unwrap();
    assert_eq!(geometry.segments[0].value, "AB");
    assert_eq!(geometry.segments[0].color, "#222");
    // 槽位原始颜色为空回退模板颜色；模板颜色也空时文本段回退 #000
    let slot = SlotItem {
        value: SlotValue::Text("ab".to_string()),
        font: FontParam::default(),
    };
    let geometry = create_text_img(
        &empty_book,
        &tpl,
        &[TextItem::Slot(slot.clone())],
        100.0,
        &options,
        &|_| None,
    )
    .unwrap()
    .unwrap();
    assert_eq!(geometry.segments[0].color, "#111");
    tpl.font.color.clear();
    let geometry = create_text_img(
        &empty_book,
        &tpl,
        &[TextItem::Slot(slot)],
        100.0,
        &options,
        &|_| None,
    )
    .unwrap()
    .unwrap();
    assert_eq!(geometry.segments[0].color, "#000");
    // 纯文本项在文本颜色为空时也回退 #000
    let geometry = create_text_img(
        &empty_book,
        &tpl,
        &[TextItem::Text("ab".to_string())],
        100.0,
        &options,
        &|_| None,
    )
    .unwrap()
    .unwrap();
    assert_eq!(geometry.segments[0].color, "#000");
    assert_eq!(geometry.segments[0].kind, SegmentType::Text);
    // baseline 与 center 两分支都执行（空字体书数值都是 0，仅验其可达与公式形状）
    let mut tpl2 = tpl.clone();
    tpl2.vertical_align = "baseline".to_string();
    let _ = create_text_img(
        &empty_book,
        &tpl2,
        &[TextItem::Text("ab".to_string())],
        100.0,
        &options,
        &|_| None,
    )
    .unwrap()
    .unwrap();
}

#[test]
fn layout_icon_paths_and_errors() {
    let tpl = template("x");
    let empty_book = FontBook::empty();
    let options = Options::default();
    let icon = vec![TextItem::Slot(SlotItem {
        value: SlotValue::Image("file:///logo/sony-w.svg".to_string()),
        font: FontParam::default(),
    })];
    // 读不到图标
    let error = create_text_img(&empty_book, &tpl, &icon, 100.0, &options, &|_| None).unwrap_err();
    assert!(error.to_string().contains("无法读取图标"));
    // 图标没有固有尺寸
    let error = create_text_img(&empty_book, &tpl, &icon, 100.0, &options, &|_| {
        Some("<html/>".to_string())
    })
    .unwrap_err();
    assert!(error.to_string().contains("图标没有固有尺寸"));
    // viewBox 兜底
    let geometry = create_text_img(&empty_book, &tpl, &icon, 100.0, &options, &|_| {
        Some("<svg viewBox=\"0 0 40 20\"/>".to_string())
    })
    .unwrap()
    .unwrap();
    assert_eq!(geometry.segments[0].kind, SegmentType::Img);
    assert_eq!(geometry.segments[0].src, "sony-w.svg");
    assert_eq!(geometry.segments[0].value, "");
    // center 对齐分支与模板颜色为空时图标段颜色为空串
    let mut centered = tpl.clone();
    centered.vertical_align = "center".to_string();
    centered.height = Some(100.0);
    let geometry = create_text_img(&empty_book, &centered, &icon, 100.0, &options, &|_| {
        Some("<svg width=\"40\" height=\"20\"/>".to_string())
    })
    .unwrap()
    .unwrap();
    assert_eq!(geometry.segments[0].kind, SegmentType::Img);
    assert_eq!(geometry.segments[0].color, "");
}

#[test]
fn svg_units_percent_and_attribute_forms() {
    for (svg, expected) in [
        ("<svg width=\"1in\" height=\"2pc\"/>", (96.0, 32.0)),
        ("<svg width=\"2.54cm\" height=\"25.4mm\"/>", (96.0, 96.0)),
        ("<svg width=\"101.6q\" height=\"72pt\"/>", (96.0, 96.0)),
        ("<svg width=\"1.5e1\" height=\"20\"/>", (15.0, 20.0)),
        ("<svg width='30' height=15 />", (30.0, 15.0)),
        ("<svg width=\" 42px \" height=\"+8\"/>", (42.0, 8.0)),
    ] {
        assert_eq!(svg_natural_size(svg).unwrap(), expected, "{svg}");
    }
    // 百分比或单属性走 viewBox
    assert_eq!(
        svg_natural_size("<svg width=\"50%\" height=\"20\" viewBox=\"0 0 90 45\"/>").unwrap(),
        (90.0, 45.0)
    );
    assert_eq!(
        svg_natural_size("<svg width=\"10\" viewBox=\"0,0,30,15\"/>").unwrap(),
        (30.0, 15.0)
    );
    // 各种不可用形态
    for svg in [
        "plain text",
        "<svg/>",
        "<svg width=\"10\"/>",
        "<svg width=\"10foo\" height=\"2\"/>",
        "<svg width=\"\" height=\"2\"/>",
        "<svg width=\"e5\" height=\"2\"/>",
        "<svg width=\"1e\" height=\"2\"/>",
        "<svg viewBox=\"0 0 10\"/>",
        "<svg viewBox=\"a b c d\"/>",
        "<svgx width=\"3\" height=\"4\"/>",
    ] {
        let error = svg_natural_size(svg).unwrap_err();
        assert!(
            error.to_string().contains("图标没有固有尺寸"),
            "{svg}: {error}"
        );
    }
    // 前缀里有同名假标签时用第一个真标签
    assert_eq!(
        svg_natural_size("<svgx/><svg width=\"3\" height=\"4\"/>").unwrap(),
        (3.0, 4.0)
    );
    // 超过 4KB 的内容没有标签
    let long = format!("{}{}", " ".repeat(4200), "<svg width=\"3\" height=\"4\"/>");
    assert!(svg_natural_size(&long).is_err());
}

#[test]
fn layers_end_to_end_and_empty() {
    let mut config = Config::default();
    let exif = Exif {
        make: "SONY".to_string(),
        model: "A7".to_string(),
        ..Exif::default()
    };
    let logo_exists = |url: &str| url.ends_with("sony-w.svg") || url.ends_with("sony-b.svg");
    let read_logo = |url: &str| -> Option<String> {
        if url.contains("sony") {
            Some("<svg width=\"100\" height=\"50\"/>".to_string())
        } else {
            None
        }
    };
    let layers = build_layers(
        &config,
        &exif,
        3000,
        3000,
        book(),
        "/logo",
        &logo_exists,
        &read_logo,
    )
    .unwrap();
    assert!(!layers.is_empty());
    assert_eq!(layers[0].segments[0].kind, SegmentType::Img);
    assert_eq!(layers[0].segments[0].src, "sony-w.svg");
    // 空 EXIF、默认模板全部槽位为空：没有图层
    let layers = build_layers(
        &config,
        &Exif::default(),
        3000,
        3000,
        book(),
        "/logo",
        &logo_exists,
        &read_logo,
    )
    .unwrap();
    assert!(layers.is_empty());
    // 自定义字段只在 customTempFields 时也能被串起来
    let mut personal = FieldItem::default_option("PersonalSign", "个性签名", "");
    personal.use_flag = true;
    personal.force_use = true;
    personal.value = "hello".to_string();
    let mut custom_template = template("{PersonalSign}");
    custom_template.key = "custom".to_string();
    custom_template.font.size = 2.0;
    config.custom_temp_fields = vec![personal];
    config.temps = vec![custom_template];
    let layers = build_layers(
        &config,
        &Exif::default(),
        3000,
        3000,
        book(),
        "/logo",
        &|_| false,
        &|_| None,
    )
    .unwrap();
    assert_eq!(layers.len(), 1);
    assert_eq!(layers[0].segments[0].value, "hello");
}

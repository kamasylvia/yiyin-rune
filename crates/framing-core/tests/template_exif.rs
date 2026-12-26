use framing_core::exif::format::{ExifFormat, FieldValue, to_roman};
use framing_core::exif::model::Exif;
use framing_core::fields::{CaseType, FieldItem, FieldType, FontParam};
use framing_core::template::{
    CharRangeError, Matcher, Template, builtin_templates, char_to_number_char,
    char_to_number_char_units, get_def_temp, get_field_temp_info, get_text_temp_list,
    match_any_str_fields, match_fields, match_fields_with,
};
use serde_json::json;

#[test]
fn match_fields_order_and_duplicates() {
    let fields = match_fields("{2}{1}{Make}{Make}{01}{x}").unwrap();
    let keys: Vec<_> = fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["1", "2", "Make", "01", "x"]);
    assert_eq!(fields["Make"].temp, "{Make}");
    assert_eq!(fields["Make"].field, "Make");
    assert!(match_fields("").is_none());
    assert!(match_fields("no fields").is_none());
    assert_eq!(match_fields("{中文}"), None);
    assert!(match_fields("{A1_B}").is_none());
    assert!(match_fields("{A}").is_some());
    assert!(match_fields("{}").is_none());
    assert!(match_fields("{A").is_none());
    assert!(match_fields("{!").is_none());
    let huge = match_fields("{9007199254740992}{1}").unwrap();
    let huge_keys: Vec<_> = huge.keys().map(String::as_str).collect();
    assert_eq!(huge_keys, ["1", "9007199254740992"]);
}

#[test]
fn match_any_str_fields_unicode_and_cases() {
    let fields = match_any_str_fields("{中文}{abc}{123}{A_B}{}\u{9FA6}").unwrap();
    let keys: Vec<_> = fields.keys().map(String::as_str).collect();
    assert_eq!(keys, ["123", "中文", "abc"]);
    assert!(match_any_str_fields("").is_none());
    assert!(match_any_str_fields("none").is_none());
    assert!(match_any_str_fields("{!}").is_none());
    assert!(match_any_str_fields("abc").is_none());
    let long = "x{中文";
    assert!(match_any_str_fields(long).is_none());
}

#[test]
fn match_fields_with_custom_matchers() {
    assert!(match_fields_with("", &Matcher::Default).is_none());
    assert_eq!(
        match_fields_with("{A}", &Matcher::Default).unwrap().len(),
        1
    );
    assert!(
        match_fields_with("abc", &Matcher::Empty)
            .unwrap()
            .is_empty()
    );
    assert!(match_fields_with("", &Matcher::Empty).is_none());
    let lit = match_fields_with("abc", &Matcher::Literal(String::new())).unwrap();
    assert!(lit.is_empty());
    let lit = match_fields_with("xO", &Matcher::Literal("O".to_string())).unwrap();
    assert_eq!(lit["O"].temp, "O");
    let inner = match_fields_with("abcd", &Matcher::Literal("abcd".to_string())).unwrap();
    assert_eq!(inner["bc"].temp, "abcd");
    assert!(match_fields_with("abc", &Matcher::Literal("z".to_string())).is_none());
    let class = match_fields_with("Hello", &Matcher::CharClass("aeiou".chars().collect())).unwrap();
    assert!(class.contains_key("e"));
    assert!(match_fields_with("xyz", &Matcher::CharClass("aeiou".chars().collect())).is_none());
    let class = match_fields_with("x", &Matcher::CharClass("x".chars().collect())).unwrap();
    assert!(class.contains_key("x"));
}

#[test]
fn char_to_number_char_maps_and_errors() {
    assert_eq!(char_to_number_char("aZ1", None).unwrap(), "𝙖𝙕1");
    assert_eq!(char_to_number_char("abc", Some(42.0)).unwrap(), "DEF");
    let err = char_to_number_char("a", Some(0.5)).unwrap_err();
    assert_eq!(err, CharRangeError { code: 26.5 });
    assert_eq!(err.to_string(), "Invalid code point 26.5");
    let nan = char_to_number_char("a", Some(f64::NAN)).unwrap_err();
    assert_eq!(nan.to_string(), "Invalid code point NaN");
    let units = char_to_number_char_units("a", Some(0.5)).unwrap_err();
    assert_eq!(units, err);
    let surrogate = char_to_number_char_units("a", Some(f64::from(0xD800u32) - 26.0)).unwrap();
    assert_eq!(surrogate, vec![0xD800]);
    let lossy = char_to_number_char("a", Some(f64::from(0xD800u32) - 26.0)).unwrap();
    assert_eq!(lossy, "\u{FFFD}");
    assert_eq!(char_to_number_char("😀", Some(1e300)).unwrap(), "😀");
    let overflow = char_to_number_char("A", Some(2_000_000.0)).unwrap_err();
    assert_eq!(overflow.to_string(), "Invalid code point 2000000");
    let neg = char_to_number_char("A", Some(-1.0)).unwrap_err();
    assert_eq!(neg.to_string(), "Invalid code point -1");
}

#[test]
fn to_roman_boundaries() {
    assert_eq!(to_roman(0.0), "");
    assert_eq!(to_roman(-0.0), "");
    assert_eq!(to_roman(-3.0), "");
    assert_eq!(to_roman(f64::NAN), "");
    assert_eq!(to_roman(f64::INFINITY), "");
    assert_eq!(to_roman(f64::NEG_INFINITY), "");
    assert_eq!(to_roman(3.9), "III");
    assert_eq!(to_roman(4000.0), "MMMM");
    assert_eq!(to_roman(1994.0), "MCMXCIV");
}

#[test]
fn exif_base_and_specialized_formatting() {
    let exif = Exif {
        make: "Canon".to_string(),
        model: "EOS R5".to_string(),
        lens_make: "CANON".to_string(),
        lens_model: "RF 24-70".to_string(),
        f_number: "2.8".to_string(),
        iso: "100".to_string(),
        focal_length: "2.5".to_string(),
        equivalent_focal_length: "abc".to_string(),
        exposure_time: "0.5".to_string(),
        date_time_original: "2024:01:01".to_string(),
        exposure_compensation: "0".to_string(),
        metering_mode: "Spot".to_string(),
        white_balance: "Auto".to_string(),
        exposure_program: "M".to_string(),
    };
    let format = ExifFormat::from_exif(exif);
    assert_eq!(format.display("Make"), "Canon");
    assert_eq!(format.display("Model"), "eos r5");
    assert_eq!(format.display("LensMake"), "CANON");
    assert_eq!(format.display("LensModel"), "RF 24-70");
    assert_eq!(
        format.format_field("FocalLength"),
        Ok(FieldValue::Number(3.0))
    );
    assert!(matches!(
        format.format_field("FocalLengthIn35mmFormat"),
        Ok(FieldValue::Number(number)) if number.is_nan()
    ));
    assert_eq!(format.display("ExposureTime"), "1/2");
    assert_eq!(format.display("DateTimeOriginal"), "2024:01:01");
    assert_eq!(format.display("ExposureCompensation"), "0");
    assert_eq!(format.display("MeteringMode"), "Spot");
    assert_eq!(format.display("WhiteBalance"), "Auto");
    assert_eq!(format.display("ExposureProgram"), "M");
    assert_eq!(format.display("FNumber"), "2.8");
    assert_eq!(format.display("ISO"), "100");
    assert_eq!(format.format_field("NoSuch"), Ok(FieldValue::Undefined));
    assert_eq!(format.format_all().unwrap().len(), 14);
    assert!(format!("{format:?}").contains("mode: Base"));
}

#[test]
fn exif_nikon_and_sony_models() {
    let nikon = |model: &str| {
        let exif = Exif {
            make: "NIKON CORPORATION".to_string(),
            model: model.to_string(),
            ..Exif::default()
        };
        let format = ExifFormat::from_exif(exif);
        assert_eq!(format.make_source(), "NIKON");
        format.display("Model")
    };
    assert_eq!(nikon("NIKON Z 6_2"), " ℤ 6 II");
    assert_eq!(nikon("NIKON Z 8"), " ℤ 8");
    assert_eq!(nikon("NIKON Zf"), " ℤf");
    assert_eq!(nikon("COOLPIX P1000"), "COOLPIX P1000");
    assert_eq!(nikon("Z 30"), "ℤ 30");
    assert_eq!(nikon(""), "");
    assert_eq!(nikon("NIKON Z 6_"), " ℤ 6 ");
    assert_eq!(nikon("NIKON Z 6_abc"), " ℤ 6 abc");
    assert_eq!(nikon("NIKON Z 6_0"), " ℤ 6 ");
    assert_eq!(nikon("NIKON Z 6_1_2"), " ℤ 6 1 II");
    assert_eq!(nikon("NIKON z_2"), " ℤ II");

    let sony = Exif {
        make: " SONY ".to_string(),
        model: "ILCE-7M4".to_string(),
        ..Exif::default()
    };
    let format = ExifFormat::from_exif(sony);
    assert_eq!(format.display("Make"), "Sony");
    assert_eq!(format.display("Model"), "α7m4");
    assert_eq!(format.format_all().unwrap().len(), 14);

    let empty = Exif {
        make: "CORPORATION   ".to_string(),
        ..Exif::default()
    };
    let format = ExifFormat::from_exif(empty);
    assert_eq!(format.make_source(), "");
    assert_eq!(format.display("Make"), "");
    assert_eq!(format.display("ExposureTime"), "");
    assert_eq!(format.display("FocalLength"), "");
    let slow = Exif {
        exposure_time: "2".to_string(),
        ..Exif::default()
    };
    let format = ExifFormat::from_exif(slow);
    assert_eq!(
        format.format_field("ExposureTime"),
        Ok(FieldValue::String("2".to_string()))
    );
    let text = Exif {
        exposure_time: "abc".to_string(),
        ..Exif::default()
    };
    let format = ExifFormat::from_exif(text);
    assert_eq!(
        format.format_field("ExposureTime"),
        Ok(FieldValue::String("abc".to_string()))
    );

    let zero = Exif {
        exposure_time: "0".to_string(),
        focal_length: "0".to_string(),
        ..Exif::default()
    };
    let format = ExifFormat::from_exif(zero);
    assert_eq!(format.display("ExposureTime"), "1/Infinity");
    assert_eq!(
        format.format_field("FocalLength"),
        Ok(FieldValue::Number(0.0))
    );
    assert_eq!(
        format.format_field("FocalLengthIn35mmFormat"),
        Ok(FieldValue::String(String::new()))
    );

    let smallest = Exif {
        make: "Nikon".to_string(),
        model: "Z 6".to_string(),
        ..Exif::default()
    };
    let format = ExifFormat::from_exif(smallest);
    assert_eq!(format.display("Model"), "z 6");
}

#[test]
fn builtin_templates_and_default_temp() {
    let temps = builtin_templates();
    assert_eq!(temps.len(), 3);
    assert_eq!(temps[0].key, "make-model");
    assert_eq!(temps[1].key, "exif-params");
    assert_eq!(temps[2].key, "exif-params-1");
    assert!(temps[0].position.left.is_none());
    let custom = get_def_temp(None);
    assert_eq!(custom.type_, "custom");
    assert_eq!(custom.font.size, 2.2);
    let base = Template {
        key: "k".to_string(),
        name: "n".to_string(),
        temp: "t".to_string(),
        use_flag: true,
        type_: "system".to_string(),
        height: None,
        vertical_align: "center".to_string(),
        font: Default::default(),
        position: Default::default(),
    };
    assert_eq!(get_def_temp(Some(&base)), base);
}

#[test]
fn field_temp_info_and_text_temps() {
    let exif = Exif {
        make: "NIKON CORPORATION".to_string(),
        model: "NIKON Z 6_2".to_string(),
        lens_model: "LENS".to_string(),
        exposure_time: "0.5".to_string(),
        ..Exif::default()
    };

    let mut make = FieldItem::default_option("Make", "Logo", "CUSTOM");
    make.font.size = 50.0;
    let mut model = FieldItem::default_option("Model", "型号", "OVERRIDE");
    model.use_flag = true;
    model.type_ = FieldType::Img;
    model.b_img = "b.png".to_string();
    model.w_img = "w.png".to_string();
    model.font = FontParam {
        use_flag: true,
        bold: true,
        italic: true,
        size: 10.0,
        font: "serif".to_string(),
        case_type: CaseType::Upcase,
        color: "#000".to_string(),
    };
    let mut forced = FieldItem::default_option("ISO", "ISO", "99");
    forced.use_flag = true;
    forced.force_use = true;
    forced.font.size = 0.0;
    let mut duplicate = FieldItem::default_option("Model", "型号2", "LAST");
    duplicate.use_flag = true;
    duplicate.force_use = true;
    let mut nonempty_use = FieldItem::default_option("LensModel", "镜头", "CUSTOM");
    nonempty_use.use_flag = true;
    let mut empty_use = FieldItem::default_option("LensMake", "镜头Logo", "AUTO");
    empty_use.use_flag = true;
    let mut nan_size = FieldItem::default_option("FocalLength", "焦距", "");
    nan_size.font.size = f64::NAN;

    let fields = vec![
        make,
        model,
        forced,
        duplicate,
        nonempty_use,
        empty_use,
        nan_size,
    ];
    let logo = |url: &str| url.ends_with("-w.svg");
    let info = get_field_temp_info(&exif, &fields, "/logos", 200.0, &logo);
    let keys: Vec<_> = info.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "Make",
            "Model",
            "ISO",
            "LensModel",
            "LensMake",
            "FocalLength"
        ]
    );
    assert_eq!(info["Make"].font.size, 100.0);
    assert_eq!(info["Make"].value, "Nikon");
    assert_eq!(info["Make"].type_, FieldType::Img);
    assert_eq!(info["Make"].w_img, "file:///logos/nikon-w.svg");
    assert_eq!(info["Make"].b_img, "");
    assert_eq!(info["Model"].value, "LAST");
    assert_eq!(info["Model"].type_, FieldType::Text);
    assert_eq!(info["Model"].b_img, "");
    assert_eq!(info["ISO"].value, "99");
    assert_eq!(info["ISO"].font.size, 0.0);
    assert_eq!(info["LensModel"].value, "LENS");
    assert_eq!(info["LensModel"].font.size, 0.0);
    assert_eq!(info["LensMake"].value, "AUTO");
    assert_eq!(info["FocalLength"].font.size, 0.0);
    let empty_make_exif = Exif::default();
    let make_only = vec![FieldItem::default_option("Make", "Logo", "")];
    let no_make = get_field_temp_info(&empty_make_exif, &make_only, "", 100.0, &|_| true);
    assert_eq!(no_make["Make"].type_, FieldType::Text);

    let no_logo = get_field_temp_info(&exif, &fields, "", 200.0, &|_| false);
    assert_eq!(no_logo["Make"].type_, FieldType::Text);
    let b_only = get_field_temp_info(&exif, &fields, "/l", 200.0, &|url| url.ends_with("-b.svg"));
    assert_eq!(b_only["Make"].type_, FieldType::Img);
    assert_eq!(b_only["Make"].b_img, "file:///l/nikon-b.svg");

    let times = Template {
        use_flag: true,
        font: framing_core::template::TemplateFont {
            font: String::new(),
            color: String::new(),
            size: 3.0,
            ..Default::default()
        },
        ..Template::default()
    };
    let off = Template {
        use_flag: false,
        ..Template::default()
    };
    let styled = Template {
        use_flag: true,
        font: framing_core::template::TemplateFont {
            font: "Serif".to_string(),
            color: "#111".to_string(),
            size: 10.0,
            ..Default::default()
        },
        ..Template::default()
    };
    let list = get_text_temp_list(&[times, styled, off], 200.0, "#fff", "Arial");
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].font.font, "Arial");
    assert_eq!(list[0].font.color, "#fff");
    assert_eq!(list[0].font.size, 6.0);
    assert_eq!(list[1].font.font, "Serif");
    assert_eq!(list[1].font.color, "#111");
    assert_eq!(list[1].font.size, 20.0);
    assert_eq!(json!(list[0].font.size), json!(6.0));
}

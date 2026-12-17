use framing_core::exif::format::{ExifFormat, FieldValue, RawValue, to_roman};

#[expect(
    clippy::unwrap_used,
    reason = "测试辅助函数的字段取值均由用例构造，ExifFormat 构造不会失败"
)]
fn format_with(pairs: &[(&str, RawValue)]) -> ExifFormat {
    ExifFormat::new(
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.clone())),
    )
    .unwrap()
}

fn string(value: &str) -> RawValue {
    RawValue::String(value.to_string())
}

#[test]
fn exif_field_value_types_and_errors() {
    let format = format_with(&[
        ("Make", string("Canon")),
        ("FNumber", RawValue::Null),
        ("ISO", RawValue::Number(0.0)),
        ("FocalLength", RawValue::Number(2.5)),
        ("ExposureTime", RawValue::Number(2.0)),
        ("DateTimeOriginal", RawValue::Undefined),
    ]);
    assert_eq!(format.format_field("FNumber"), Ok(FieldValue::Null));
    assert_eq!(
        format.format_field("ISO"),
        Ok(FieldValue::String(String::new()))
    );
    assert_eq!(
        format.format_field("FocalLength"),
        Ok(FieldValue::Number(3.0))
    );
    let false_nulls = format_with(&[
        ("Make", string("Canon")),
        ("FocalLength", RawValue::Null),
        ("LensMake", RawValue::Null),
        ("Model", RawValue::Undefined),
    ]);
    assert_eq!(
        false_nulls.format_field("FocalLength"),
        Ok(FieldValue::String(String::new()))
    );
    assert_eq!(
        false_nulls.format_field("LensMake"),
        Ok(FieldValue::String(String::new()))
    );
    assert_eq!(
        false_nulls.format_field("Model"),
        Ok(FieldValue::String(String::new()))
    );
    assert_eq!(
        format.format_field("ExposureTime"),
        Ok(FieldValue::Number(2.0))
    );
    assert_eq!(
        format.format_field("DateTimeOriginal"),
        Ok(FieldValue::Undefined)
    );
    assert_eq!(format.display("FNumber"), "");
    assert_eq!(format.display("FocalLength"), "3");

    let nan = format_with(&[("FocalLength", string("abc"))]);
    assert!(matches!(
        nan.format_field("FocalLength"),
        Ok(FieldValue::Number(number)) if number.is_nan()
    ));
    assert_eq!(nan.display("FocalLength"), "");
    let zero = format_with(&[("FocalLength", string("0"))]);
    assert_eq!(
        zero.format_field("FocalLength"),
        Ok(FieldValue::Number(0.0))
    );
    assert_eq!(zero.display("FocalLength"), "");

    let truthy_numbers = format_with(&[
        ("Make", string("Canon")),
        ("ISO", RawValue::Number(400.0)),
        ("FNumber", RawValue::Number(2.8)),
        ("LensMake", RawValue::Number(5.0)),
        ("FocalLength", RawValue::Bool(true)),
        ("ExposureTime", RawValue::Bool(false)),
    ]);
    assert_eq!(
        truthy_numbers.format_field("ISO"),
        Ok(FieldValue::Number(400.0))
    );
    assert_eq!(
        truthy_numbers.format_field("FNumber"),
        Ok(FieldValue::Number(2.8))
    );
    assert_eq!(
        truthy_numbers.format_field("LensMake"),
        Ok(FieldValue::Number(5.0))
    );
    assert_eq!(
        truthy_numbers.format_field("FocalLength"),
        Ok(FieldValue::Number(1.0))
    );
    assert_eq!(
        truthy_numbers.format_field("ExposureTime"),
        Ok(FieldValue::String(String::new()))
    );
}

#[test]
fn exif_make_and_model_error_paths() {
    for make in [
        RawValue::Undefined,
        RawValue::Null,
        RawValue::Bool(false),
        RawValue::Number(0.0),
        RawValue::Number(-0.0),
        RawValue::Number(f64::NAN),
        RawValue::String(String::new()),
    ] {
        let format = format_with(&[("Make", make)]);
        assert_eq!(
            format.format_field("Make"),
            Ok(FieldValue::String(String::new()))
        );
        assert_eq!(format.make_source(), "");
    }

    let bad_make = ExifFormat::new(vec![("Make".to_string(), RawValue::Number(1.0))]).unwrap_err();
    assert_eq!(bad_make.field, "Make");
    let message = bad_make.to_string();
    assert!(message.contains("Make"));
    assert!(message.contains("1"));
    let bool_make = ExifFormat::new(vec![("Make".to_string(), RawValue::Bool(true))]).unwrap_err();
    assert!(bool_make.to_string().contains("true"));

    let base_bool = format_with(&[("Make", string("Canon")), ("Model", RawValue::Bool(true))]);
    assert_eq!(base_bool.format_field("Model").unwrap_err().field, "Model");

    let sony_missing = format_with(&[("Make", string("SONY"))]);
    let sony_error = sony_missing.format_field("Model").unwrap_err();
    assert_eq!(sony_error.field, "Model");
    assert_eq!(sony_missing.display("Model"), "");
    let sony_number = format_with(&[("Make", string("SONY")), ("Model", RawValue::Number(1.0))]);
    assert_eq!(
        sony_number.format_field("Model").unwrap_err().field,
        "Model"
    );

    let nikon_null = format_with(&[("Make", string("NIKON")), ("Model", RawValue::Null)]);
    let null_error = nikon_null.format_field("Model").unwrap_err();
    assert!(null_error.to_string().contains("null"));
    let nikon_number = format_with(&[("Make", string("NIKON")), ("Model", RawValue::Number(1.0))]);
    assert_eq!(
        nikon_number.format_field("Model").unwrap_err().field,
        "Model"
    );
    let nikon_undefined = format_with(&[("Make", string("NIKON"))]);
    let undefined_error = nikon_undefined.format_field("Model").unwrap_err();
    assert!(undefined_error.to_string().contains("undefined"));

    for key in [
        "FNumber",
        "DateTimeOriginal",
        "LensMake",
        "ISO",
        "ExposureTime",
    ] {
        let format = format_with(&[("Make", string("Canon")), (key, RawValue::Bool(true))]);
        assert_eq!(format.format_field(key), Ok(FieldValue::Bool(true)));
    }
}

#[test]
fn exif_bool_values_pass_through() {
    let truthy = format_with(&[
        ("Make", string("Canon")),
        ("FNumber", RawValue::Bool(true)),
        ("ISO", RawValue::Bool(true)),
        ("LensMake", RawValue::Bool(true)),
        ("LensModel", RawValue::Bool(true)),
        ("ExposureTime", RawValue::Bool(true)),
        ("DateTimeOriginal", RawValue::Bool(true)),
    ]);
    for key in [
        "FNumber",
        "ISO",
        "LensMake",
        "LensModel",
        "ExposureTime",
        "DateTimeOriginal",
    ] {
        assert_eq!(truthy.format_field(key), Ok(FieldValue::Bool(true)));
        assert_eq!(truthy.display(key), "true");
    }
    let falsy = format_with(&[
        ("Make", string("Canon")),
        ("FNumber", RawValue::Bool(false)),
        ("ISO", RawValue::Bool(false)),
        ("LensMake", RawValue::Bool(false)),
        ("LensModel", RawValue::Bool(false)),
        ("ExposureTime", RawValue::Bool(false)),
        ("DateTimeOriginal", RawValue::Bool(false)),
    ]);
    assert_eq!(falsy.format_field("FNumber"), Ok(FieldValue::Bool(false)));
    assert_eq!(
        falsy.format_field("DateTimeOriginal"),
        Ok(FieldValue::Bool(false))
    );
    for key in ["ISO", "LensMake", "LensModel", "ExposureTime"] {
        assert_eq!(
            falsy.format_field(key),
            Ok(FieldValue::String(String::new()))
        );
    }
    assert_eq!(falsy.display("FNumber"), "");
    assert_eq!(falsy.display("DateTimeOriginal"), "");
}

#[test]
fn to_roman_and_nikon_model_huge_values_terminate() {
    assert_eq!(to_roman(4_000_000_000.0), "");
    assert_eq!(to_roman(9_007_199_254_740_992.0), "");
    assert_eq!(to_roman(2.0f64.powi(63)), "");
    assert_eq!(to_roman(1e20), "");
    let format = format_with(&[
        ("Make", string("NIKON")),
        ("Model", string("NIKON Z_Infinity")),
    ]);
    assert_eq!(format.display("Model"), " ℤ ");
}

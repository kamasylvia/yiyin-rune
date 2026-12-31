use framing_core::jsnum::{math_round, number_to_string, round_decimal_places, unary_plus};
use framing_core::naming::{format_ext, output_file_name};

#[test]
fn number_to_string_matches_js() {
    let cases = [
        (0.0, "0"),
        (-0.0, "0"),
        (1.0, "1"),
        (-7.5, "-7.5"),
        (0.1, "0.1"),
        (0.30000000000000004, "0.30000000000000004"),
        (1e21, "1e+21"),
        (1e-7, "1e-7"),
        (0.000001, "0.000001"),
        (5e-324, "5e-324"),
        (1.7976931348623157e308, "1.7976931348623157e+308"),
        (2.5e-7, "2.5e-7"),
        (9007199254740992.0, "9007199254740992"),
        (-123456789.0, "-123456789"),
        (1e300, "1e+300"),
        (123456789012345680000.0, "123456789012345680000"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "Infinity"),
        (f64::NEG_INFINITY, "-Infinity"),
    ];
    for (value, expected) in cases {
        assert_eq!(number_to_string(value), expected, "{value:?}");
    }
}

#[test]
fn math_round_handles_halves_and_negative_zero() {
    let cases = [
        (2.5, 3.0),
        (-2.5, -2.0),
        (-2.6, -3.0),
        (0.49999999999999994, 0.0),
        (1.5, 2.0),
        (-0.4, -0.0),
        (-0.5, -0.0),
        (4503599627370495.5, 4503599627370496.0),
        (-7.0, -7.0),
        (f64::NAN, f64::NAN),
        (f64::INFINITY, f64::INFINITY),
    ];
    for (value, expected) in cases {
        let got = math_round(value);
        assert_eq!(got.to_bits(), expected.to_bits(), "{value}");
    }
}

#[test]
fn unary_plus_matches_js_to_number() {
    assert_eq!(unary_plus(" 42 "), Some(42.0));
    assert_eq!(unary_plus("+1.5"), Some(1.5));
    assert_eq!(unary_plus("-2.5e2"), Some(-250.0));
    assert_eq!(unary_plus(".5"), Some(0.5));
    assert_eq!(unary_plus("5."), Some(5.0));
    assert_eq!(unary_plus("0x10"), Some(16.0));
    assert_eq!(unary_plus("0X10"), Some(16.0));
    assert_eq!(unary_plus("0o17"), Some(15.0));
    assert_eq!(unary_plus("0O17"), Some(15.0));
    assert_eq!(unary_plus("0b101"), Some(5.0));
    assert_eq!(unary_plus("0B101"), Some(5.0));
    assert_eq!(unary_plus(""), Some(0.0));
    assert_eq!(unary_plus(" \u{FEFF}\n"), Some(0.0));
    assert_eq!(unary_plus("Infinity"), Some(f64::INFINITY));
    assert_eq!(unary_plus("+Infinity"), Some(f64::INFINITY));
    assert_eq!(unary_plus("-Infinity"), Some(f64::NEG_INFINITY));
    assert_eq!(unary_plus("0x"), None);
    assert_eq!(unary_plus("0xG"), None);
    assert_eq!(unary_plus("-0x1"), None);
    assert_eq!(unary_plus("."), None);
    assert_eq!(unary_plus("1e"), None);
    assert_eq!(unary_plus("1e+"), None);
    assert_eq!(unary_plus("1e2"), Some(100.0));
    assert_eq!(unary_plus("1e-2"), Some(0.01));
    assert_eq!(unary_plus("abc"), None);
    assert_eq!(unary_plus("NaN"), None);
    assert_eq!(unary_plus("+"), None);
}

#[test]
fn round_decimal_places_matches_js() {
    assert_eq!(round_decimal_places(1.2345, Some(2.0)), 1.23);
    assert_eq!(round_decimal_places(2.5, None), 3.0);
    assert_eq!(round_decimal_places(-2.5, None), -2.0);
    assert_eq!(round_decimal_places(3.0, Some(-1.0)), 0.0);
    assert!(round_decimal_places(100.0, Some(1_000_000.0)).is_nan());
    assert_eq!(round_decimal_places(0.0, Some(0.0)), 0.0);
}

#[test]
fn format_ext_maps_known_formats() {
    assert_eq!(format_ext(Some("jpeg")), "jpg");
    assert_eq!(format_ext(Some("webp")), "webp");
    assert_eq!(format_ext(Some("heic")), "heic");
    assert_eq!(format_ext(Some("png")), "png");
    assert_eq!(format_ext(Some("gif")), "jpg");
    assert_eq!(format_ext(Some("")), "jpg");
    assert_eq!(format_ext(None), "jpg");
}

#[test]
fn output_file_name_matches_legacy_behavior() {
    let existing: Vec<String> = ["photo.jpg", "photo-1.jpg", "photo-2.jpg"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        output_file_name(&existing, "photo.jpg", "jpg"),
        "photo-3.jpg"
    );
    assert_eq!(output_file_name(&existing, "new.jpg", "jpg"), "new.jpg");

    let only_original = vec!["photo.jpg".to_string()];
    assert_eq!(
        output_file_name(&only_original, "photo.jpg", "jpg"),
        "photo-1.jpg"
    );

    let with_hex: Vec<String> = ["a.jpg", "a-0x10.jpg", "a-blind.jpg", "ab.jpg"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(output_file_name(&with_hex, "a.jpg", "jpg"), "a-17.jpg");

    let with_infinity: Vec<String> = ["a.jpg", "a-Infinity.jpg"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    assert_eq!(
        output_file_name(&with_infinity, "a.jpg", "jpg"),
        "a-Infinity.jpg"
    );

    let extensions = vec!["a.png".to_string(), "a-1.png".to_string()];
    assert_eq!(output_file_name(&extensions, "a.png", "png"), "a-2.png");
    assert_eq!(
        output_file_name(&extensions, "other.png", "png"),
        "other.png"
    );

    let tricky = vec!["tar.tar.jpg".to_string(), "tar.tar-4.jpg".to_string()];
    assert_eq!(
        output_file_name(&tricky, "dir/tar.tar.gz", "jpg"),
        "tar.tar-5.jpg"
    );
    assert_eq!(output_file_name(&tricky, ".hidden", "jpg"), ".hidden.jpg");
    assert_eq!(output_file_name(&tricky, ".", "jpg"), "..jpg");
    assert_eq!(output_file_name(&tricky, "..", "jpg"), "...jpg");
    assert_eq!(output_file_name(&[], "trailing.", "jpg"), "trailing.jpg");
}

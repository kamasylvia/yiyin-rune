use framing_core::exif::date::{DateParts, format_date, parse_strict};
use framing_core::exif::normalize::{
    PrintedRecord, RawTags, format_record, normalize, print_date_time, print_exposure_compensation,
    print_exposure_time, print_f_number, print_focal_length, print_focal_length_35mm, print_tags,
};

#[expect(clippy::panic, reason = "测试辅助函数只接受本文件用到的已知字段名")]
fn record_with(pairs: &[(&str, &str)]) -> PrintedRecord {
    let mut record = PrintedRecord::default();
    for (key, value) in pairs {
        let slot = match *key {
            "Make" => &mut record.make,
            "Model" => &mut record.model,
            "LensMake" => &mut record.lens_make,
            "LensModel" => &mut record.lens_model,
            "FNumber" => &mut record.f_number,
            "ISO" => &mut record.iso,
            "FocalLength" => &mut record.focal_length,
            "FocalLengthIn35mmFormat" => &mut record.focal_length_35mm,
            "ExposureTime" => &mut record.exposure_time,
            "DateTimeOriginal" => &mut record.date_time_original,
            "ExposureCompensation" => &mut record.exposure_compensation,
            "WhiteBalance" => &mut record.white_balance,
            "ExposureProgram" => &mut record.exposure_program,
            "MeteringMode" => &mut record.metering_mode,
            other => panic!("未知字段 {other}"),
        };
        *slot = Some((*value).to_string());
    }
    record
}

#[test]
fn print_strings_match_exiftool() {
    assert_eq!(print_f_number(2.8), "2.8");
    assert_eq!(print_f_number(4.0), "4.0");
    assert_eq!(print_f_number(11.0), "11.0");
    assert_eq!(print_f_number(0.95), "0.95");
    assert_eq!(print_f_number(0.0), "0");
    assert_eq!(print_f_number(-1.0), "-1");
    assert_eq!(print_f_number(f64::NAN), "undef");
    assert_eq!(print_f_number(f64::INFINITY), "inf");
    assert_eq!(print_f_number(f64::NEG_INFINITY), "-inf");

    assert_eq!(print_focal_length(50.0), "50.0 mm");
    assert_eq!(print_focal_length(12.5), "12.5 mm");
    assert_eq!(print_focal_length(f64::NAN), "undef");
    assert_eq!(print_focal_length(f64::INFINITY), "inf");
    assert_eq!(print_focal_length(f64::NEG_INFINITY), "-inf");
    assert_eq!(print_focal_length_35mm(0), "0 mm");

    assert_eq!(print_exposure_time(0.008), "1/125");
    assert_eq!(print_exposure_time(0.000125), "1/8000");
    assert_eq!(print_exposure_time(0.004), "1/250");
    assert_eq!(print_exposure_time(1.0 / 60.0), "1/60");
    assert_eq!(print_exposure_time(0.3), "0.3");
    assert_eq!(print_exposure_time(1.0), "1");
    assert_eq!(print_exposure_time(2.5), "2.5");
    assert_eq!(print_exposure_time(30.0), "30");
    assert_eq!(print_exposure_time(0.0), "0");
    assert_eq!(print_exposure_time(f64::NAN), "undef");
    assert_eq!(print_exposure_time(f64::INFINITY), "inf");
    assert_eq!(print_exposure_time(f64::NEG_INFINITY), "-inf");
    assert_eq!(print_exposure_time(f64::from_bits(1)), "0");

    assert_eq!(print_exposure_compensation(0.0), "0");
    assert_eq!(print_exposure_compensation(-0.0), "0");
    assert_eq!(print_exposure_compensation(-2.0), "-2");
    assert_eq!(print_exposure_compensation(-1.7), "-1.7");
    assert_eq!(print_exposure_compensation(-1.0), "-1");
    assert_eq!(print_exposure_compensation(-0.3), "-0.3");
    assert_eq!(print_exposure_compensation(0.3), "+0.3");
    assert_eq!(print_exposure_compensation(1.0), "+1");
    assert_eq!(print_exposure_compensation(1.7), "+1.7");
    assert_eq!(print_exposure_compensation(2.0), "+2");
    assert_eq!(print_exposure_compensation(0.5), "+1/2");
    assert_eq!(print_exposure_compensation(-0.5), "-1/2");
    assert_eq!(print_exposure_compensation(1.0 / 3.0), "+1/3");
    assert_eq!(print_exposure_compensation(f64::NAN), "undef");
    assert_eq!(print_exposure_compensation(f64::INFINITY), "inf");
    assert_eq!(print_exposure_compensation(f64::NEG_INFINITY), "-inf");
    // 走 %+.3g 的非简单分支。
    assert_eq!(print_exposure_compensation(1.234), "+1.23");
    assert_eq!(print_exposure_compensation(12.32), "+12.3");
    assert_eq!(print_exposure_compensation(123.23), "+123");
    assert_eq!(print_exposure_compensation(1234.0), "+1234");
    assert_eq!(print_exposure_compensation(12.34), "+37/3");
    assert_eq!(print_exposure_compensation(1.004), "+1");
    assert_eq!(print_exposure_compensation(0.0001234), "+0.000123");
    assert_eq!(print_exposure_compensation(0.00001234), "+1.23e-05");
    assert_eq!(print_exposure_compensation(0.00001), "+1e-05");
    assert_eq!(print_exposure_compensation(-1.234), "-1.23");

    assert_eq!(
        print_date_time("2024:01:02 03:04:05", None, None),
        "2024:01:02 03:04:05"
    );
    assert_eq!(
        print_date_time("2024:01:02 03:04:05", Some("16"), Some("+08:00")),
        "2024:01:02 03:04:05.16+08:00"
    );
    assert_eq!(
        print_date_time("2024:01:02 03:04:05", Some(""), Some("  ")),
        "2024:01:02 03:04:05"
    );
    assert_eq!(
        print_date_time("    :  :     :  :  ", None, None),
        ":  :     :  :"
    );
    assert_eq!(print_date_time("", Some("16"), None), "");
}

#[test]
fn normalize_covers_legacy_rules() {
    let record = record_with(&[
        ("Make", "NIKON CORPORATION"),
        ("Model", "NIKON Z 6_2"),
        ("LensMake", "NIKON"),
        ("LensModel", "NIKKOR Z 24-70mm f/2.8 S"),
        ("FNumber", "4.0"),
        ("ISO", "400"),
        ("FocalLength", "12.5 mm"),
        ("FocalLengthIn35mmFormat", "50 mm"),
        ("ExposureTime", "1/125"),
        ("DateTimeOriginal", "2024:01:02 03:04:05"),
        ("ExposureCompensation", "+0.3"),
        ("WhiteBalance", "Auto"),
        ("ExposureProgram", "Manual"),
        ("MeteringMode", "Multi-segment"),
    ]);
    let exif = format_record(&record);
    assert_eq!(exif.make, "NIKON CORPORATION");
    assert_eq!(exif.model, "NIKON Z 6_2");
    assert_eq!(exif.f_number, "4");
    assert_eq!(exif.focal_length, "12");
    assert_eq!(exif.equivalent_focal_length, "50");
    assert_eq!(exif.date_time_original, "2024/01/02 03:04:05");
    assert_eq!(exif.exposure_program, "M");
    assert_eq!(exif.metering_mode, "评价测光");

    // FNumber 缺失、空串、空白与不可解析文本。
    assert_eq!(format_record(&PrintedRecord::default()).f_number, "");
    assert_eq!(record_with(&[("FNumber", "")]).f_number_value(), "0");
    assert_eq!(record_with(&[("FNumber", "  ")]).f_number_value(), "0");
    assert_eq!(record_with(&[("FNumber", "abc")]).f_number_value(), "");

    // 35mm 缺失时回退；为 0 时不回退；焦距缺失得空串。
    let fallback = record_with(&[("FocalLength", "50.0 mm")]);
    assert_eq!(fallback.equivalent_focal_length_value(), "50");
    let zero = record_with(&[
        ("FocalLength", "50.0 mm"),
        ("FocalLengthIn35mmFormat", "0 mm"),
    ]);
    assert_eq!(zero.equivalent_focal_length_value(), "0");
    let none = record_with(&[("FocalLengthIn35mmFormat", " mm")]);
    assert_eq!(none.equivalent_focal_length_value(), "");
    let empty = record_with(&[("FocalLengthIn35mmFormat", "")]);
    assert_eq!(empty.equivalent_focal_length_value(), "");

    // ExposureTime 含 undef 时置空。
    let undef = record_with(&[("ExposureTime", "undef")]);
    assert_eq!(format_record(&undef).exposure_time, "");
    let inf = record_with(&[("ExposureTime", "inf")]);
    assert_eq!(format_record(&inf).exposure_time, "inf");

    // ExposureProgram：首字符大写，Not Defined 特判。
    assert_eq!(
        record_with(&[("ExposureProgram", "Not Defined")]).program_value(),
        "Auto"
    );
    assert_eq!(
        record_with(&[("ExposureProgram", "Aperture-priority AE")]).program_value(),
        "A"
    );
    assert_eq!(record_with(&[("ExposureProgram", "")]).program_value(), "");

    // 日期：空白、只有日期、带次秒/时区、无效日期。
    assert_eq!(
        record_with(&[("DateTimeOriginal", ":  :     :  :")]).date_value(),
        ":  :     :  :"
    );
    assert_eq!(
        record_with(&[("DateTimeOriginal", "2024:01:02")]).date_value(),
        "2024:01:02"
    );
    assert_eq!(
        record_with(&[("DateTimeOriginal", "2024:01:02 03:04:05.16")]).date_value(),
        "2024/01/02 03:04:05"
    );
    assert_eq!(
        record_with(&[("DateTimeOriginal", "2024:01:02 03:04:05+08:00")]).date_value(),
        "2024/01/02 03:04:05"
    );
    assert_eq!(
        record_with(&[("DateTimeOriginal", "0000:00:00 00:00:00")]).date_value(),
        ""
    );
    assert_eq!(
        record_with(&[("DateTimeOriginal", "2024:01:02 03:04:05-07:00")]).date_value(),
        "2024/01/02 03:04:05"
    );
    assert_eq!(
        record_with(&[("DateTimeOriginal", "2024:13:02 03:04:05")]).date_value(),
        ""
    );
    assert_eq!(record_with(&[("DateTimeOriginal", "")]).date_value(), "");

    // 白平衡与测光模式全部分支。
    assert_eq!(
        record_with(&[("WhiteBalance", "Auto")]).white_balance_value(),
        "Auto"
    );
    assert_eq!(
        record_with(&[("WhiteBalance", "Manual")]).white_balance_value(),
        "手动"
    );
    assert_eq!(
        record_with(&[("WhiteBalance", "Unknown (2)")]).white_balance_value(),
        "Unknown (2)"
    );
    assert_eq!(
        record_with(&[("WhiteBalance", "")]).white_balance_value(),
        ""
    );

    for (label, expected) in [
        ("Evaluative", "评价测光"),
        ("multi-segment", "评价测光"),
        ("Multi-Zone", "评价测光"),
        ("Spot", "点测光"),
        ("Partial", "局部测光"),
        ("Average", "平均测光"),
        ("Center-weighted", "中央重点测光"),
        ("Center-weighted average", "中央重点测光"),
        ("Highlight-weighted", "斑马测光"),
        ("Unknown (7)", ""),
    ] {
        assert_eq!(
            record_with(&[("MeteringMode", label)]).metering_value(),
            expected,
            "测光模式 {label}"
        );
    }
    assert_eq!(record_with(&[("MeteringMode", "")]).metering_value(), "");
}

#[test]
fn raw_tags_print_and_normalize() {
    let tags = RawTags {
        make: Some("  NIKON CORPORATION  ".to_string()),
        model: Some("NIKON Z 6_2".to_string()),
        lens_make: Some("NIKON".to_string()),
        lens_model: Some("NIKKOR Z 24-70mm f/2.8 S".to_string()),
        f_number: Some(2.8),
        iso: Some(400),
        focal_length: Some(50.0),
        focal_length_35mm: Some(50),
        exposure_time: Some(0.008),
        date_time_original: Some("2024:01:02 03:04:05".to_string()),
        sub_sec_time_original: Some("16".to_string()),
        offset_time_original: Some("+08:00".to_string()),
        exposure_compensation: Some(0.3),
        white_balance: Some(0),
        exposure_program: Some(1),
        metering_mode: Some(5),
    };
    let record = print_tags(&tags);
    assert_eq!(record.make.as_deref(), Some("NIKON CORPORATION"));
    assert_eq!(
        record.date_time_original.as_deref(),
        Some("2024:01:02 03:04:05.16+08:00")
    );
    let exif = normalize(&tags);
    assert_eq!(exif.f_number, "2.8");
    assert_eq!(exif.iso, "400");
    assert_eq!(exif.exposure_compensation, "+0.3");
    assert_eq!(exif.white_balance, "Auto");
    assert_eq!(exif.exposure_program, "M");
    assert_eq!(exif.metering_mode, "评价测光");
    assert!(!exif.is_empty());

    let all_none = normalize(&RawTags::default());
    assert!(all_none.is_empty());
    assert_eq!(all_none.equivalent_focal_length, "");
}

#[test]
fn date_parsing_and_formatting() {
    let parts = parse_strict("2024/01/02 03:04:05").expect("合法日期");
    assert_eq!(
        format_date("yyyy/MM/dd hh:mm:ss", &parts),
        "2024/01/02 03:04:05"
    );
    assert_eq!(format_date("yy/M/d h:m:s", &parts), "24/1/2 3:4:5");
    assert_eq!(format_date("yyyy", &parts), "2024");
    assert_eq!(format_date("无规则", &parts), "无规则");
    assert_eq!(format_date("yyyyyyyy", &parts), "2024");
    assert_eq!(format_date("yyyy-MM-dd", &parts), "2024-01-02");

    assert!(parse_strict("2024/02/29 00:00:00").is_some());
    assert!(parse_strict("2023/02/29 00:00:00").is_none());
    assert!(parse_strict("2000/02/29 00:00:00").is_some());
    assert!(parse_strict("1900/02/29 00:00:00").is_none());
    assert!(parse_strict("2024/04/31 00:00:00").is_none());
    assert!(parse_strict("2024/12/31 23:59:59").is_some());
    assert!(parse_strict("2024/01/02 24:00:00").is_none());
    assert!(parse_strict("2024/01/02 00:60:00").is_none());
    assert!(parse_strict("2024/01/02 00:00:60").is_none());
    assert!(parse_strict("2024/1/02 00:00:00").is_none());
    assert!(parse_strict("2024/01/02 0a:00:00").is_none());
    assert!(parse_strict("2024-01-02 00:00:00").is_none());
    assert!(parse_strict("2024/01-02 00:00:00").is_none());
    assert!(parse_strict("2024/01/02_00:00:00").is_none());
    assert!(parse_strict("2024/01/02 00-00:00").is_none());
    assert!(parse_strict("2024/01/02 00:00-00").is_none());
    assert!(parse_strict("2024/01/00 00:00:00").is_none());
    assert!(parse_strict("0000/01/01 00:00:00").is_none());
    assert!(parse_strict("2024/01/02 00:00:00 ").is_none());
    assert!(parse_strict("2024/01/02").is_none());
    assert_eq!(
        format_date(
            "yyyy/MM/dd hh:mm:ss",
            &DateParts {
                year: 7,
                month: 12,
                day: 31,
                hour: 23,
                minute: 59,
                second: 9,
            }
        ),
        "7/12/31 23:59:09"
    );
}

trait RecordValueExt {
    fn f_number_value(&self) -> String;
    fn equivalent_focal_length_value(&self) -> String;
    fn program_value(&self) -> String;
    fn date_value(&self) -> String;
    fn white_balance_value(&self) -> String;
    fn metering_value(&self) -> String;
}

impl RecordValueExt for PrintedRecord {
    fn f_number_value(&self) -> String {
        format_record(self).f_number
    }

    fn equivalent_focal_length_value(&self) -> String {
        format_record(self).equivalent_focal_length
    }

    fn program_value(&self) -> String {
        format_record(self).exposure_program
    }

    fn date_value(&self) -> String {
        format_record(self).date_time_original
    }

    fn white_balance_value(&self) -> String {
        format_record(self).white_balance
    }

    fn metering_value(&self) -> String {
        format_record(self).metering_mode
    }
}

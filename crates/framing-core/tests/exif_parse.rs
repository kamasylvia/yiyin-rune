use std::path::PathBuf;

use framing_core::exif::{image_meta, parse};

fn matrix_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.work/rust-migration/tasks/T4/matrix")
        .join(name)
}

#[expect(clippy::expect_used, reason = "测试辅助函数，矩阵图固定存在")]
fn read_image(name: &str) -> Vec<u8> {
    std::fs::read(matrix_path(name)).expect("读取矩阵图失败")
}

#[expect(clippy::expect_used, reason = "测试辅助函数，矩阵图 EXIF 可解析")]
fn read_exif(name: &str) -> Option<framing_core::exif::model::Exif> {
    parse::read(&read_image(name)).expect("解析矩阵图 EXIF 失败")
}

#[test]
fn parse_reads_matrix_variants() {
    let nikon = read_exif("make-nikon.jpg").expect("make-nikon 应有 EXIF");
    assert_eq!(nikon.make, "NIKON CORPORATION");
    assert_eq!(nikon.model, "NIKON Z 6_2");
    assert_eq!(nikon.f_number, "2.8");
    assert_eq!(nikon.focal_length, "50");
    assert_eq!(nikon.equivalent_focal_length, "50");
    assert_eq!(nikon.exposure_time, "1/125");
    assert_eq!(nikon.date_time_original, "2024/01/02 03:04:05");
    assert_eq!(nikon.metering_mode, "评价测光");
    assert!(!nikon.is_empty());
    assert!(
        nikon
            .to_json_string()
            .starts_with("{\"Make\":\"NIKON CORPORATION\"")
    );

    assert!(read_exif("noexif.jpg").is_none());
    assert_eq!(
        read_exif("date-blank.jpg")
            .expect("有 EXIF")
            .date_time_original,
        ":  :     :  :"
    );
    assert_eq!(
        read_exif("date-zero.jpg")
            .expect("有 EXIF")
            .date_time_original,
        ""
    );
    assert_eq!(
        read_exif("date-subsec.jpg")
            .expect("有 EXIF")
            .date_time_original,
        "2024/01/02 03:04:05"
    );
    assert_eq!(
        read_exif("date-tz.jpg")
            .expect("有 EXIF")
            .date_time_original,
        "2024/01/02 03:04:05"
    );
    assert_eq!(
        read_exif("fl35-0.jpg")
            .expect("有 EXIF")
            .equivalent_focal_length,
        "0"
    );
    assert_eq!(
        read_exif("wb-1.jpg").expect("有 EXIF").white_balance,
        "手动"
    );
    assert_eq!(
        read_exif("eprog-0.jpg").expect("有 EXIF").exposure_program,
        "Auto"
    );
    assert_eq!(
        read_exif("meter-nikon-2.jpg")
            .expect("有 EXIF")
            .metering_mode,
        "中央重点测光"
    );
    assert_eq!(
        read_exif("ec-p0_3.jpg")
            .expect("有 EXIF")
            .exposure_compensation,
        "+0.3"
    );
    assert_eq!(
        read_exif("et-1_60.jpg").expect("有 EXIF").exposure_time,
        "1/60"
    );
    assert_eq!(read_exif("fn-4.jpg").expect("有 EXIF").f_number, "4");
    assert_eq!(read_exif("iso-absent.jpg").expect("有 EXIF").iso, "");
    assert_eq!(read_exif("lens-absent.jpg").expect("有 EXIF").lens_make, "");
    assert!(parse::read(b"not an image").is_err());
}

#[test]
fn image_meta_rejects_invalid_jpeg_shapes() {
    assert!(image_meta::read(b"not a jpeg").is_err());
    assert!(image_meta::read(&[0xFF, 0xD8]).is_err());
    assert!(image_meta::read(&[0xFF, 0xD8, 0xFF]).is_err());
    assert!(image_meta::read(&[0xFF, 0xD8, 0xFF, 0xD9]).is_err());
    assert!(image_meta::read(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]).is_err());
    assert!(image_meta::read(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x01]).is_err());
    assert!(image_meta::read(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x05, 0x00]).is_err());
    assert!(image_meta::read(&[0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x04, 0x08, 0x00]).is_err());
    assert!(
        image_meta::read(&[
            0xFF, 0xD8, 0xFF, 0xC0, 0x00, 0x07, 0x08, 0x00, 0x00, 0x00, 0x00,
        ])
        .is_err()
    );

    let minimal = [
        0xFF, 0xD8, 0xFF, 0xD0, 0xFF, 0xC0, 0x00, 0x07, 0x08, 0x01, 0x2C, 0x01, 0x90, 0xFF, 0xD9,
    ];
    let meta = image_meta::read(&minimal).expect("最小 JPEG 应可读取");
    assert_eq!((meta.width, meta.height), (400, 300));
    assert_eq!(meta.orientation, 1);
    assert_eq!(meta.density, Some(72));
    assert_eq!((meta.oriented_width, meta.oriented_height), (400, 300));
}

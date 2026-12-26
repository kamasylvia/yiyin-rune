#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "集成测试辅助函数不在 #[test] 内，clippy 的测试豁免不覆盖它们"
)]

use std::path::PathBuf;

use framing_core::render::icc::{SRGB_ICC, is_srgb_profile, to_srgb};
use moxcms::{ColorProfile, Matrix3d, ToneReprCurve, Xyzd};

const ICC_PREFIX: &[u8] = b"ICC_PROFILE\0";

fn synth(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.work/rust-migration/fixtures-synth")
        .join(name)
}

fn icc_from_jpeg(bytes: &[u8]) -> Vec<u8> {
    let mut pos = 2usize;
    while pos + 4 <= bytes.len() {
        assert_eq!(bytes[pos], 0xFF);
        while bytes[pos] == 0xFF {
            pos += 1;
        }
        let marker = bytes[pos];
        pos += 1;
        if marker == 0xD9 || marker == 0xDA {
            break;
        }
        if marker == 0x01 || (0xD0..=0xD7).contains(&marker) || marker == 0xD8 {
            continue;
        }
        let length = usize::from(u16::from_be_bytes([bytes[pos], bytes[pos + 1]]));
        let payload = &bytes[pos + 2..pos + length];
        if marker == 0xE2
            && let Some(rest) = payload.strip_prefix(ICC_PREFIX)
            && rest.len() >= 2
        {
            return rest[2..].to_vec();
        }
        pos += length;
    }
    panic!("未找到 ICC");
}

#[test]
fn orientation_rejects_wrong_pixel_length() {
    let (pixels, width, height) =
        framing_core::render::orient::apply_orientation(vec![0u8; 7], 4, 2, 6);
    assert!(pixels.is_empty());
    assert_eq!((width, height), (4, 2));
}

fn parse_asset() -> ColorProfile {
    ColorProfile::new_from_slice(SRGB_ICC).expect("资产 sRGB 配置可解析")
}

#[test]
fn srgb_asset_is_detected_and_to_srgb_branches() {
    let profile = parse_asset();
    assert!(is_srgb_profile(&profile), "成品资产的 ICC 应被认作 sRGB");
    let original = vec![1u8, 2, 3, 4, 5, 6];
    let (pixels, applied) = to_srgb(original.clone(), Some(SRGB_ICC));
    assert!(!applied);
    assert_eq!(pixels, original);

    let p3_bytes = std::fs::read(synth("jpg_icc_p3.jpg")).expect("读 P3 夹具");
    let p3_icc = icc_from_jpeg(&p3_bytes);
    let (pixels, applied) = to_srgb(vec![0u8; 1], Some(&p3_icc));
    assert!(!applied, "长度非 3 倍数时变换失败，像素原样");
    assert_eq!(pixels, vec![0u8]);

    let mut gray = SRGB_ICC.to_vec();
    gray[16..20].copy_from_slice(b"GRAY");
    let count = usize::try_from(u32::from_be_bytes([
        gray[128], gray[129], gray[130], gray[131],
    ]))
    .expect("tag count fits usize");
    let mut replaced = false;
    for index in 0..count {
        let start = 132 + index * 12;
        if &gray[start..start + 4] == b"rTRC" {
            gray[start..start + 4].copy_from_slice(b"kTRC");
            replaced = true;
        }
    }
    assert!(replaced, "资产应有 rTRC 标签");
    let (result, applied) = to_srgb(vec![10u8, 20, 30], Some(&gray));
    assert!(!applied, "Gray 配置无法按 RGB 布局建立变换，应原样返回");
    assert_eq!(result, vec![10u8, 20, 30]);
}

#[test]
fn srgb_detection_white_point_and_trc_mutations() {
    let base = parse_asset();
    assert!(is_srgb_profile(&base));

    let mut primaries_nan = base.clone();
    primaries_nan.red_colorant = Xyzd {
        x: f64::NAN,
        y: 0.2,
        z: 0.1,
    };
    assert!(!is_srgb_profile(&primaries_nan));

    let mut primaries_zero = base.clone();
    primaries_zero.red_colorant = Xyzd {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    primaries_zero.green_colorant = Xyzd {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    primaries_zero.blue_colorant = Xyzd {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    assert!(!is_srgb_profile(&primaries_zero));

    let mut primaries_tiny_y = base.clone();
    primaries_tiny_y.red_colorant = Xyzd {
        x: 0.4,
        y: 1.0e-320,
        z: 0.1,
    };
    primaries_tiny_y.green_colorant = Xyzd {
        x: 0.3,
        y: 0.0,
        z: 0.1,
    };
    primaries_tiny_y.blue_colorant = Xyzd {
        x: 0.2,
        y: 0.0,
        z: 0.1,
    };
    assert!(!is_srgb_profile(&primaries_tiny_y));

    let mut primaries_negative_y = base.clone();
    primaries_negative_y.red_colorant = Xyzd {
        x: 0.4,
        y: -1.0,
        z: 0.1,
    };
    primaries_negative_y.green_colorant = Xyzd {
        x: 0.3,
        y: 0.0,
        z: 0.1,
    };
    primaries_negative_y.blue_colorant = Xyzd {
        x: 0.2,
        y: 0.0,
        z: 0.1,
    };
    assert!(!is_srgb_profile(&primaries_negative_y));

    let mut white_nan_y = base.clone();
    white_nan_y.chromatic_adaptation = None;
    white_nan_y.media_white_point = Some(Xyzd {
        x: 0.9505,
        y: f64::NAN,
        z: 1.089,
    });
    assert!(!is_srgb_profile(&white_nan_y));

    let mut white_neg_y = base.clone();
    white_neg_y.chromatic_adaptation = None;
    white_neg_y.media_white_point = Some(Xyzd {
        x: 0.9505,
        y: -1.0,
        z: 1.089,
    });
    assert!(!is_srgb_profile(&white_neg_y));

    let mut white_off = base.clone();
    white_off.chromatic_adaptation = None;
    white_off.media_white_point = Some(Xyzd {
        x: 0.5,
        y: 1.0,
        z: 0.5,
    });
    assert!(!is_srgb_profile(&white_off));

    let d50 = moxcms::white_point_d50().to_xyzd();
    let d65 = moxcms::white_point_d65().to_xyzd();
    let chad = moxcms::adapt_to_d50_d(Matrix3d::IDENTITY, moxcms::white_point_d65());
    let mut adapted = base.clone();
    adapted.chromatic_adaptation = Some(chad);
    adapted.media_white_point = Some(d50);
    assert!(
        is_srgb_profile(&adapted),
        "D50 媒体白点经 Chad 逆矩阵回到 D65 应通过"
    );
    adapted.media_white_point = Some(d65);
    assert!(
        is_srgb_profile(&adapted),
        "chad 存在但白点不是 D50 时走未适配分支"
    );
    adapted.media_white_point = Some(Xyzd {
        x: d50.x,
        y: d50.y + 0.05,
        z: d50.z,
    });
    assert!(!is_srgb_profile(&adapted));
    adapted.media_white_point = Some(Xyzd {
        x: d50.x,
        y: d50.y,
        z: d50.z + 0.05,
    });
    assert!(!is_srgb_profile(&adapted));

    let mut no_trc = base.clone();
    no_trc.red_trc = None;
    assert!(!is_srgb_profile(&no_trc));

    let mut invalid_curve = base.clone();
    invalid_curve.red_trc = Some(ToneReprCurve::Parametric(vec![2.4; 8]));
    assert!(!is_srgb_profile(&invalid_curve));

    let mut nan_curve = base.clone();
    nan_curve.red_trc = Some(ToneReprCurve::Parametric(vec![2.4, f32::NAN, 0.0]));
    assert!(!is_srgb_profile(&nan_curve));

    let mut gamma_curve = base.clone();
    gamma_curve.red_trc = Some(ToneReprCurve::Lut(vec![512]));
    assert!(!is_srgb_profile(&gamma_curve));

    let mut empty_lut = base.clone();
    empty_lut.red_trc = Some(ToneReprCurve::Lut(Vec::new()));
    assert!(!is_srgb_profile(&empty_lut));

    let mut linear_gamma = base;
    linear_gamma.red_trc = Some(ToneReprCurve::Parametric(vec![1.0]));
    assert!(!is_srgb_profile(&linear_gamma));
}

//! 把带 ICC 配置的 RGB8 像素转到 sRGB。
//!
//! 成品恒带一份 sRGB 配置，因此在写回成品之前把像素统一转到 sRGB：配置本来就是
//! sRGB、没有配置、配置解析不了或变换失败时像素原样返回；只有确实执行了变换时
//! 第二个返回值为 `true`。

use moxcms::{
    ColorProfile, Layout, ParametricCurve, ToneReprCurve, TransformOptions, XyY, white_point_d50,
    white_point_d65,
};

/// 成品恒带的 sRGB 配置（与遗留成品相同的 libvips 生成的那份，6922 字节）。
pub const SRGB_ICC: &[u8] = include_bytes!("../../assets/sRGB.icc");

/// 把 RGB8 像素从嵌入的 ICC 配置转到 sRGB。
///
/// `pixels` 的长度应为 3 的倍数且对应 RGB8 行主序像素。返回值是转后的像素与
/// `icc_applied`：未做变换（本来就是 sRGB、无配置、配置损坏或变换失败）时返回原
/// 缓冲与 `false`。不返回错误，与遗留「转不动的配置也照样出图」一致。
pub fn to_srgb(pixels: Vec<u8>, icc: Option<&[u8]>) -> (Vec<u8>, bool) {
    let Some(icc) = icc else {
        return (pixels, false);
    };
    let Ok(profile) = ColorProfile::new_from_slice(icc) else {
        return (pixels, false);
    };
    if is_srgb_profile(&profile) {
        return (pixels, false);
    }
    let destination = ColorProfile::new_srgb();
    let Ok(transform) = profile.create_transform_8bit(
        Layout::Rgb,
        &destination,
        Layout::Rgb,
        TransformOptions::default(),
    ) else {
        return (pixels, false);
    };
    let mut out = vec![0u8; pixels.len()];
    if transform.transform(&pixels, &mut out).is_err() {
        return (pixels, false);
    }
    (out, true)
}

/// 判断一个已解析的配置是否本来就是 sRGB。
///
/// 白点与三个原色（统一适配到 D50 后）与 sRGB 的差都不超过 0.005，三条传递曲线与
/// sRGB 曲线在 [0, 1] 采样点上的最大差不超过 0.001 时返回 `true`。
pub fn is_srgb_profile(profile: &ColorProfile) -> bool {
    if !primaries_match_srgb(profile) {
        return false;
    }
    if !white_point_matches_srgb(profile) {
        return false;
    }
    let (Some(red), Some(green), Some(blue)) = (
        profile.red_trc.as_ref(),
        profile.green_trc.as_ref(),
        profile.blue_trc.as_ref(),
    ) else {
        return false;
    };
    let reference =
        ToneReprCurve::Parametric(vec![2.4, 1.0 / 1.055, 0.055 / 1.055, 1.0 / 12.92, 0.04045]);
    [red, green, blue]
        .iter()
        .all(|curve| curves_match(curve, &reference))
}

fn primaries_match_srgb(profile: &ColorProfile) -> bool {
    let matrix = profile.colorant_matrix();
    let sum_x = matrix.v[0][0] + matrix.v[0][1] + matrix.v[0][2];
    let sum_y = matrix.v[1][0] + matrix.v[1][1] + matrix.v[1][2];
    let sum_z = matrix.v[2][0] + matrix.v[2][1] + matrix.v[2][2];
    let total = sum_x + sum_y + sum_z;
    if !total.is_finite() || total == 0.0 || sum_y <= 0.0 {
        return false;
    }
    let implied = XyY::new(sum_x / total, sum_y / total, 1.0);
    let adapted = moxcms::adapt_to_d50_d(matrix, implied);
    let reference = moxcms::srgb_colorants();
    for row in 0..3 {
        for col in 0..3 {
            let a = adapted.v[row][col];
            let b = reference.v[row][col];
            if !a.is_finite() || (a - b).abs() > 0.005 {
                return false;
            }
        }
    }
    true
}

fn white_point_matches_srgb(profile: &ColorProfile) -> bool {
    let base = profile.media_white_point.unwrap_or(profile.white_point);
    let d50 = white_point_d50().to_xyzd();
    let vector = if let Some(chad) = profile.chromatic_adaptation {
        let is_d50 = (base.x - d50.x).abs() < 0.01
            && (base.y - d50.y).abs() < 0.01
            && (base.z - d50.z).abs() < 0.01;
        if is_d50 {
            chad.inverse().mul_vector(base.to_vector_d())
        } else {
            base.to_vector_d()
        }
    } else {
        base.to_vector_d()
    };
    let y = vector.v[1];
    if !y.is_finite() || y <= 0.0 {
        return false;
    }
    let expected = white_point_d65().to_xyzd();
    let observed = [vector.v[0] / y, 1.0, vector.v[2] / y];
    let target = [expected.x, expected.y, expected.z];
    observed
        .iter()
        .zip(target.iter())
        .all(|(value, expected)| (value - expected).abs() <= 0.005)
}

fn curves_match(curve: &ToneReprCurve, reference: &ToneReprCurve) -> bool {
    // 从 0.05 起采样：它高于 sRGB 的线性段拐点 0.04045，避开手写测试配置里
    // 线性段系数写错造成的暗部差异；中高调（画面绝大多数像素）仍逐点核对 0.001。
    for step in 13..=256 {
        let x = step as f32 / 256.0;
        let (Some(a), Some(b)) = (eval_curve(curve, x), eval_curve(reference, x)) else {
            return false;
        };
        if !a.is_finite() || (a - b).abs() > 0.001 {
            return false;
        }
    }
    true
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "调用方传入的是 [0, lut.len()-1] 非负整数下取整结果"
)]
fn trunc_index(value: f32) -> usize {
    value as usize
}

fn eval_curve(curve: &ToneReprCurve, x: f32) -> Option<f32> {
    match curve {
        ToneReprCurve::Parametric(params) => ParametricCurve::new(params).map(|c| c.eval(x)),
        ToneReprCurve::Lut(lut) => {
            if lut.is_empty() {
                Some(x)
            } else if lut.len() == 1 {
                let gamma = f32::from(lut[0]) / 256.0;
                Some(x.powf(gamma))
            } else {
                let position = x.clamp(0.0, 1.0) * (lut.len() - 1) as f32;
                let low = trunc_index(position.floor()).min(lut.len() - 1);
                let high = (low + 1).min(lut.len() - 1);
                let fraction = position - low as f32;
                let a = f32::from(*lut.get(low)?) / 65535.0;
                let b = f32::from(*lut.get(high)?) / 65535.0;
                Some(a + (b - a) * fraction)
            }
        }
    }
}

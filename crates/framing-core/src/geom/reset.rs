//! 重置宽高比（对应 `electron/src/modules/image-tool/index.ts` 的 `init()`）。

use crate::config::Options;
use crate::jsnum::math_round;

use super::types::ResetSize;
use super::{to_u32, truthy};

/// 按背景占比与横屏开关换算重置后的画布宽高。
///
/// 对应遗留 `init()` 的 `:120-140`：`bg_rate_show` 为真且 `bg_rate` 的两个分量都为
/// 真值时，横向图按 `w / rate` 四舍五入高度，纵向图按 `h * rate` 四舍五入宽度；
/// 随后若开启 `landscape` 且重置后的宽小于高，则交换两者。`rate` 的分量在遗留里
/// 经过一元加号转换，Rust 版在配置解析阶段已按 T3 的宽松数值转换读成 `f64`。
///
/// 输入宽高为转正后的图片尺寸（像素）；选项为任意 [`Options`]。返回重置后的宽高。
///
/// ```
/// use framing_core::config::Options;
/// use framing_core::geom::reset_size;
///
/// let options = Options::default();
/// let size = reset_size(4024, 6048, &options);
/// assert_eq!((size.reset_w, size.reset_h), (4024, 6048));
///
/// let landscape = Options { landscape: true, ..Options::default() };
/// let size = reset_size(4024, 6048, &landscape);
/// assert_eq!((size.reset_w, size.reset_h), (6048, 4024));
/// ```
pub fn reset_size(width: u32, height: u32, options: &Options) -> ResetSize {
    let mut reset_w = f64::from(width);
    let mut reset_h = f64::from(height);

    if options.bg_rate_show && truthy(options.bg_rate.w) && truthy(options.bg_rate.h) {
        let rate = options.bg_rate.w / options.bg_rate.h;
        if width >= height {
            reset_h = math_round(f64::from(width) / rate);
        } else {
            reset_w = math_round(f64::from(height) * rate);
        }
    }

    let land = options.landscape && reset_w < reset_h;
    let w = if land { reset_h } else { reset_w };
    let h = if land { reset_w } else { reset_h };
    ResetSize {
        reset_w: to_u32(w),
        reset_h: to_u32(h),
    }
}

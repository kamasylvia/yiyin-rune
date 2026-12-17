//! 对比屏素材的 PNG 解码，转成 gpui 可直接绘制的 `RenderImage`。

use std::path::Path;
use std::sync::Arc;

use gpui_kit::{RenderImage, img, Styled, Img};

/// 对比屏需要的三张素材。
#[derive(Clone)]
pub struct CompareImages {
    /// 6016×6016 的完整原图，在对比屏中按 1/16、1/32 显示。
    pub sonoma: Arc<RenderImage>,
    /// 240×160 原生尺寸裁切。
    pub native: Arc<RenderImage>,
    /// 3576×3576 预览合成图。
    pub preview: Arc<RenderImage>,
}

/// 用 `image` crate 解码 PNG 为 RGBA8，再包装成 gpui 的 `RenderImage`。
/// 这里只负责解码，不预先缩放；缩小交给 gpui 的默认图片采样路径处理。
fn load_png(path: &Path) -> Result<Arc<RenderImage>, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|error| format!("打开图片 {} 失败：{error}", path.display()))?;
    let decoded = reader
        .decode()
        .map_err(|error| format!("解码图片 {} 失败：{error}", path.display()))?;
    // gpui 的 `RenderImage` 按 BGRA 解释字节（与 gpui 自带 `decode_static_image` 的
    // `pixel.swap(0, 2)` 一致），而 image crate 解出来是 RGBA，所以这里交换红蓝通道。
    let mut rgba = decoded.to_rgba8();
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let frame = image::Frame::new(rgba);
    Ok(Arc::new(RenderImage::new(vec![frame])))
}

/// 从 `--assets` 目录读取对比屏的三张图片。
pub fn load_compare_images(dir: &Path) -> Result<CompareImages, String> {
    Ok(CompareImages {
        sonoma: load_png(&dir.join("sonoma-6016.png"))?,
        native: load_png(&dir.join("native-240x160.png"))?,
        preview: load_png(&dir.join("preview-3576.png"))?,
    })
}

/// 按指定区域尺寸生成一张铺满区域的图片元素。
pub fn fitted_image(source: Arc<RenderImage>) -> Img {
    img(source).size_full()
}

/// 供编译期检查：确认 `Styled` 扩展方法在图片元素上可见。
pub fn _styled_probe(image: Img) -> Img {
    image.w_full()
}

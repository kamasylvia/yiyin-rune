//! Optional OpenCL main-plane compositor.
//!
//! The CPU path stays the reference. This module only replaces the per-pixel
//! main loop when `FRAMING_FFI_OPENCL=1` and a usable OpenCL device exists;
//! any failure falls back to the CPU loop.

#[cfg(target_os = "macos")]
use std::ffi::{CString, c_int};
use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

use crate::geom::MaskGeometry;
use crate::render::image::{GrayImage, RgbImage};

type ClInt = i32;
type ClUint = u32;
type ClUlong = u64;
type ClHandle = *mut c_void;

const CL_SUCCESS: ClInt = 0;
const CL_DEVICE_TYPE_GPU: ClUlong = 4;
const CL_DEVICE_TYPE_ALL: ClUlong = 0xFFFF_FFFF;
const CL_MEM_READ_ONLY: ClUlong = 1 << 2;
const CL_MEM_WRITE_ONLY: ClUlong = 1 << 1;
const CL_MEM_COPY_HOST_PTR: ClUlong = 1 << 5;
const CL_TRUE: ClUint = 1;
const CL_PROGRAM_BUILD_LOG: ClUint = 0x1183;

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

type FnGetPlatformIDs = unsafe extern "C" fn(ClUint, *mut ClHandle, *mut ClUint) -> ClInt;
type FnGetDeviceIDs =
    unsafe extern "C" fn(ClHandle, ClUlong, ClUint, *mut ClHandle, *mut ClUint) -> ClInt;
type FnCreateContext = unsafe extern "C" fn(
    *const isize,
    ClUint,
    *mut ClHandle,
    *mut c_void,
    *mut c_void,
    *mut ClInt,
) -> ClHandle;
type FnCreateCommandQueue =
    unsafe extern "C" fn(ClHandle, ClHandle, ClUlong, *mut ClInt) -> ClHandle;
type FnCreateProgramWithSource = unsafe extern "C" fn(
    ClHandle,
    ClUint,
    *const *const c_char,
    *const usize,
    *mut ClInt,
) -> ClHandle;
type FnBuildProgram = unsafe extern "C" fn(
    ClHandle,
    ClUint,
    *mut ClHandle,
    *const c_char,
    *mut c_void,
    *mut c_void,
) -> ClInt;
type FnGetProgramBuildInfo =
    unsafe extern "C" fn(ClHandle, ClHandle, ClUint, usize, *mut c_void, *mut usize) -> ClInt;
type FnCreateKernel = unsafe extern "C" fn(ClHandle, *const c_char, *mut ClInt) -> ClHandle;
type FnSetKernelArg = unsafe extern "C" fn(ClHandle, ClUint, usize, *const c_void) -> ClInt;
type FnCreateBuffer =
    unsafe extern "C" fn(ClHandle, ClUlong, usize, *mut c_void, *mut ClInt) -> ClHandle;
type FnEnqueueReadBuffer = unsafe extern "C" fn(
    ClHandle,
    ClHandle,
    ClUint,
    usize,
    usize,
    *mut c_void,
    ClUint,
    *mut ClHandle,
    *mut ClHandle,
) -> ClInt;
type FnEnqueueNDRangeKernel = unsafe extern "C" fn(
    ClHandle,
    ClHandle,
    ClUint,
    *const usize,
    *const usize,
    *const usize,
    ClUint,
    *mut ClHandle,
    *mut ClHandle,
) -> ClInt;
type FnFinish = unsafe extern "C" fn(ClHandle) -> ClInt;
type FnRelease = unsafe extern "C" fn(ClHandle) -> ClInt;

struct Api {
    get_platform_ids: FnGetPlatformIDs,
    get_device_ids: FnGetDeviceIDs,
    create_context: FnCreateContext,
    create_command_queue: FnCreateCommandQueue,
    create_program_with_source: FnCreateProgramWithSource,
    build_program: FnBuildProgram,
    get_program_build_info: FnGetProgramBuildInfo,
    create_kernel: FnCreateKernel,
    set_kernel_arg: FnSetKernelArg,
    create_buffer: FnCreateBuffer,
    enqueue_read_buffer: FnEnqueueReadBuffer,
    enqueue_nd_range_kernel: FnEnqueueNDRangeKernel,
    finish: FnFinish,
    release_mem_object: FnRelease,
    release_kernel: FnRelease,
    release_program: FnRelease,
    release_command_queue: FnRelease,
    release_context: FnRelease,
}

struct OpenCl {
    api: Api,
    context: ClHandle,
    queue: ClHandle,
    program: ClHandle,
    kernel: ClHandle,
    _library: ClHandle,
}

unsafe impl Send for OpenCl {}
unsafe impl Sync for OpenCl {}

impl Drop for OpenCl {
    fn drop(&mut self) {
        // SAFETY: handles were created by this context and are released once here.
        unsafe {
            let _ = (self.api.release_kernel)(self.kernel);
            let _ = (self.api.release_program)(self.program);
            let _ = (self.api.release_command_queue)(self.queue);
            let _ = (self.api.release_context)(self.context);
        }
    }
}

const KERNEL_SOURCE: &str = r#"
static inline uchar f2u(float v) {
  float r = round(v);
  if (r < 0.0f) r = 0.0f;
  if (r > 255.0f) r = 255.0f;
  return (uchar)(int)r;
}

static float gray_sample(__global const uchar* src, int sw, int sh, float mx, float my, int dw, int dh) {
  float fx = mx * (float)sw / (float)dw - 0.5f;
  float fy = my * (float)sh / (float)dh - 0.5f;
  float maxx = (float)(sw > 0 ? sw - 1 : 0);
  float maxy = (float)(sh > 0 ? sh - 1 : 0);
  fx = clamp(fx, 0.0f, maxx);
  fy = clamp(fy, 0.0f, maxy);
  int x0 = (int)floor(fx);
  int y0 = (int)floor(fy);
  int x1 = min(x0 + 1, sw - 1);
  int y1 = min(y0 + 1, sh - 1);
  float dx = fx - (float)x0;
  float dy = fy - (float)y0;
  float top = (float)src[y0 * sw + x0] * (1.0f - dx) + (float)src[y0 * sw + x1] * dx;
  float bot = (float)src[y1 * sw + x0] * (1.0f - dx) + (float)src[y1 * sw + x1] * dx;
  return top * (1.0f - dy) + bot * dy;
}

__kernel void framing_region(
    __global const uchar* img, int img_w, int img_h, int img_left, int img_top,
    int main_at_left, int main_at_top, int pic_w, int pic_h,
    __global const uchar* bg, int bg_w, int bg_h, int has_bg, int bg_dst_w, int bg_dst_h,
    int solid_r, int solid_g, int solid_b, int dim, int gray,
    __global const uchar* shadow, int shadow_w, int shadow_h, int mask_w, int mask_h, int has_shadow,
    float rect_x, float rect_y, float rect_w, float rect_h, float radius,
    float mask_fx, float mask_fy,
    int region_left, int region_top, int out_w, int out_h,
    __global uchar* out_rgb, __global uchar* out_cov)
{
  int i = (int)get_global_id(0);
  int j = (int)get_global_id(1);
  if (i >= out_w || j >= out_h) return;
  int x_canvas = region_left + i;
  int y_canvas = region_top + j;
  float mx = ((float)x_canvas + 0.5f) * mask_fx;
  float my = ((float)y_canvas + 0.5f) * mask_fy;

  float half_w = rect_w * 0.5f;
  float half_h = rect_h * 0.5f;
  float r = clamp(radius, 0.0f, min(half_w, half_h));
  float cx = rect_x + half_w;
  float cy = rect_y + half_h;
  float qx = fabs(mx - cx) - (half_w - r);
  float qy = fabs(my - cy) - (half_h - r);
  float ox = fmax(qx, 0.0f);
  float oy = fmax(qy, 0.0f);
  float outside = sqrt(ox * ox + oy * oy);
  float inside_term = fmin(fmax(qx, qy), 0.0f);
  float inside = clamp(0.5f - (outside + inside_term - r), 0.0f, 1.0f);

  int px = x_canvas - main_at_left;
  int py = y_canvas - main_at_top;
  int under0 = 255, under1 = 255, under2 = 255;
  int has_under = 0;
  if (px >= 0 && py >= 0 && px < pic_w && py < pic_h) {
    int ix = px - img_left;
    int iy = py - img_top;
    if (ix >= 0 && iy >= 0 && ix < img_w && iy < img_h) {
      int src = (iy * img_w + ix) * 3;
      under0 = img[src]; under1 = img[src + 1]; under2 = img[src + 2];
      has_under = 1;
    }
  }
  int out_index = (j * out_w + i) * 3;
  int cov_index = j * out_w + i;
  if (inside >= 1.0f && has_under) {
    out_rgb[out_index] = (uchar)under0;
    out_rgb[out_index + 1] = (uchar)under1;
    out_rgb[out_index + 2] = (uchar)under2;
    out_cov[cov_index] = 255;
    return;
  }

  int rgb0, rgb1, rgb2;
  if (has_bg) {
    float fx = ((float)x_canvas + 0.5f) * (float)bg_w / (float)bg_dst_w - 0.5f;
    float fy = ((float)y_canvas + 0.5f) * (float)bg_h / (float)bg_dst_h - 0.5f;
    fx = clamp(fx, 0.0f, (float)(bg_w - 1));
    fy = clamp(fy, 0.0f, (float)(bg_h - 1));
    int x0 = (int)floor(fx);
    int y0 = (int)floor(fy);
    int x1 = min(x0 + 1, bg_w - 1);
    int y1 = min(y0 + 1, bg_h - 1);
    float dx = fx - (float)x0;
    float dy = fy - (float)y0;
    int i00 = (y0 * bg_w + x0) * 3;
    int i10 = (y0 * bg_w + x1) * 3;
    int i01 = (y1 * bg_w + x0) * 3;
    int i11 = (y1 * bg_w + x1) * 3;
    float top0 = (float)bg[i00] * (1.0f - dx) + (float)bg[i10] * dx;
    float top1 = (float)bg[i00 + 1] * (1.0f - dx) + (float)bg[i10 + 1] * dx;
    float top2 = (float)bg[i00 + 2] * (1.0f - dx) + (float)bg[i10 + 2] * dx;
    float bot0 = (float)bg[i01] * (1.0f - dx) + (float)bg[i11] * dx;
    float bot1 = (float)bg[i01 + 1] * (1.0f - dx) + (float)bg[i11 + 1] * dx;
    float bot2 = (float)bg[i01 + 2] * (1.0f - dx) + (float)bg[i11 + 2] * dx;
    rgb0 = (int)f2u(top0 * (1.0f - dy) + bot0 * dy);
    rgb1 = (int)f2u(top1 * (1.0f - dy) + bot1 * dy);
    rgb2 = (int)f2u(top2 * (1.0f - dy) + bot2 * dy);
  } else if (solid_r >= 0) {
    rgb0 = solid_r; rgb1 = solid_g; rgb2 = solid_b;
  } else {
    rgb0 = 255; rgb1 = 255; rgb2 = 255;
  }
  if (dim) {
    rgb0 = (int)f2u((float)rgb0 * 0.8f + (float)gray * 0.2f);
    rgb1 = (int)f2u((float)rgb1 * 0.8f + (float)gray * 0.2f);
    rgb2 = (int)f2u((float)rgb2 * 0.8f + (float)gray * 0.2f);
  }
  int alpha = (int)f2u((1.0f - inside) * 255.0f);
  int m0 = 0, m1 = 0, m2 = 0;
  if (alpha > 0) {
    float opacity = 0.0f;
    if (has_shadow) opacity = gray_sample(shadow, shadow_w, shadow_h, mx, my, mask_w, mask_h) / 255.0f;
    float keep = 1.0f - opacity;
    m0 = (int)f2u((float)rgb0 * keep);
    m1 = (int)f2u((float)rgb1 * keep);
    m2 = (int)f2u((float)rgb2 * keep);
  }
  float a = (float)alpha / 255.0f;
  float inv = 1.0f - a;
  out_rgb[out_index] = f2u((float)m0 * a + (float)under0 * inv);
  out_rgb[out_index + 1] = f2u((float)m1 * a + (float)under1 * inv);
  out_rgb[out_index + 2] = f2u((float)m2 * a + (float)under2 * inv);
  out_cov[cov_index] = f2u(inside * 255.0f);
}
"#;

#[cfg(target_os = "macos")]
unsafe fn get_symbol(lib: ClHandle, name: &str) -> *mut c_void {
    let Ok(cname) = CString::new(name) else {
        return std::ptr::null_mut();
    };
    // SAFETY: lib is a valid dlopen handle and cname is NUL-terminated.
    unsafe { dlsym(lib, cname.as_ptr()) }
}

#[cfg(target_os = "macos")]
unsafe fn sym<T: Copy>(lib: ClHandle, name: &str) -> Option<T> {
    // SAFETY: get_symbol only reads the valid library handle.
    let pointer = unsafe { get_symbol(lib, name) };
    if pointer.is_null() {
        return None;
    }
    // SAFETY: OpenCL function pointer layout matches the declared C signatures.
    Some(unsafe { std::mem::transmute_copy::<*mut c_void, T>(&pointer) })
}

unsafe fn load_api() -> Option<(Api, ClHandle)> {
    #[cfg(not(target_os = "macos"))]
    {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        // SAFETY: static NUL-terminated path to the macOS OpenCL framework.
        let lib = unsafe {
            dlopen(
                c"/System/Library/Frameworks/OpenCL.framework/OpenCL".as_ptr(),
                2,
            )
        };
        if lib.is_null() {
            return None;
        }
        // SAFETY: each symbol is looked up from the valid OpenCL handle and
        // transmuted to its documented C prototype.
        let api = unsafe {
            Api {
                get_platform_ids: sym(lib, "clGetPlatformIDs")?,
                get_device_ids: sym(lib, "clGetDeviceIDs")?,
                create_context: sym(lib, "clCreateContext")?,
                create_command_queue: sym(lib, "clCreateCommandQueue")?,
                create_program_with_source: sym(lib, "clCreateProgramWithSource")?,
                build_program: sym(lib, "clBuildProgram")?,
                get_program_build_info: sym(lib, "clGetProgramBuildInfo")?,
                create_kernel: sym(lib, "clCreateKernel")?,
                set_kernel_arg: sym(lib, "clSetKernelArg")?,
                create_buffer: sym(lib, "clCreateBuffer")?,
                enqueue_read_buffer: sym(lib, "clEnqueueReadBuffer")?,
                enqueue_nd_range_kernel: sym(lib, "clEnqueueNDRangeKernel")?,
                finish: sym(lib, "clFinish")?,
                release_mem_object: sym(lib, "clReleaseMemObject")?,
                release_kernel: sym(lib, "clReleaseKernel")?,
                release_program: sym(lib, "clReleaseProgram")?,
                release_command_queue: sym(lib, "clReleaseCommandQueue")?,
                release_context: sym(lib, "clReleaseContext")?,
            }
        };
        Some((api, lib))
    }
}

impl OpenCl {
    fn new() -> Option<Self> {
        // SAFETY: load_api returns a valid framework handle and matched symbols.
        let (api, library) = unsafe { load_api() }?;
        let mut count: ClUint = 0;
        // SAFETY: valid API handle and out pointer.
        if unsafe { (api.get_platform_ids)(0, std::ptr::null_mut(), &mut count) } != CL_SUCCESS
            || count == 0
        {
            return None;
        }
        let mut platforms = vec![std::ptr::null_mut(); count as usize];
        // SAFETY: buffer holds count platform handles.
        if unsafe { (api.get_platform_ids)(count, platforms.as_mut_ptr(), &mut count) }
            != CL_SUCCESS
        {
            return None;
        }
        let mut device: ClHandle = std::ptr::null_mut();
        let mut found = false;
        for platform in platforms {
            let mut n: ClUint = 0;
            // SAFETY: valid platform handle and out pointers.
            let gpu = unsafe {
                (api.get_device_ids)(platform, CL_DEVICE_TYPE_GPU, 1, &mut device, &mut n)
            };
            if gpu == CL_SUCCESS && n > 0 && !device.is_null() {
                found = true;
                break;
            }
            // SAFETY: valid platform handle and out pointers.
            let any = unsafe {
                (api.get_device_ids)(platform, CL_DEVICE_TYPE_ALL, 1, &mut device, &mut n)
            };
            if any == CL_SUCCESS && n > 0 && !device.is_null() {
                found = true;
                break;
            }
        }
        if !found {
            return None;
        }
        let mut err: ClInt = 0;
        // SAFETY: device came from the platform and no callbacks are passed.
        let context = unsafe {
            (api.create_context)(
                std::ptr::null(),
                1,
                &mut device,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut err,
            )
        };
        if err != CL_SUCCESS || context.is_null() {
            return None;
        }
        // SAFETY: context is valid; default queue properties.
        let queue = unsafe { (api.create_command_queue)(context, device, 0, &mut err) };
        if err != CL_SUCCESS || queue.is_null() {
            // SAFETY: context was created above.
            unsafe {
                let _ = (api.release_context)(context);
            }
            return None;
        }
        let source = KERNEL_SOURCE.as_ptr().cast::<c_char>();
        let length = KERNEL_SOURCE.len();
        // SAFETY: source points to the string for the duration of the call.
        let program =
            unsafe { (api.create_program_with_source)(context, 1, &source, &length, &mut err) };
        if err != CL_SUCCESS || program.is_null() {
            // SAFETY: queue/context were created above.
            unsafe {
                let _ = (api.release_command_queue)(queue);
                let _ = (api.release_context)(context);
            }
            return None;
        }
        // SAFETY: program and device handle are valid; no notify callback.
        let build = unsafe {
            (api.build_program)(
                program,
                1,
                &mut device,
                std::ptr::null(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if build != CL_SUCCESS {
            let mut log_size: usize = 0;
            // SAFETY: valid program/device handles.
            unsafe {
                let _ = (api.get_program_build_info)(
                    program,
                    device,
                    CL_PROGRAM_BUILD_LOG,
                    0,
                    std::ptr::null_mut(),
                    &mut log_size,
                );
            }
            if log_size > 0 && std::env::var_os("FRAMING_DEBUG_OPENCL").is_some() {
                let mut log = vec![0u8; log_size];
                // SAFETY: log buffer is writable and sized by the query above.
                unsafe {
                    let _ = (api.get_program_build_info)(
                        program,
                        device,
                        CL_PROGRAM_BUILD_LOG,
                        log_size,
                        log.as_mut_ptr().cast::<c_void>(),
                        &mut log_size,
                    );
                }
                eprintln!(
                    "[framing-opencl] build log: {}",
                    String::from_utf8_lossy(&log)
                );
            }
            // SAFETY: program/queue/context were created above.
            unsafe {
                let _ = (api.release_program)(program);
                let _ = (api.release_command_queue)(queue);
                let _ = (api.release_context)(context);
            }
            return None;
        }
        let mut err: ClInt = 0;
        // SAFETY: program is built and kernel name is NUL-terminated.
        let kernel = unsafe { (api.create_kernel)(program, c"framing_region".as_ptr(), &mut err) };
        if err != CL_SUCCESS || kernel.is_null() {
            // SAFETY: program/queue/context were created above.
            unsafe {
                let _ = (api.release_program)(program);
                let _ = (api.release_command_queue)(queue);
                let _ = (api.release_context)(context);
            }
            return None;
        }
        Some(Self {
            api,
            context,
            queue,
            program,
            kernel,
            _library: library,
        })
    }

    fn create_buffer(&self, flags: ClUlong, size: usize, host: Option<&[u8]>) -> Option<ClHandle> {
        let mut err: ClInt = 0;
        let host_ptr = host.map_or(std::ptr::null_mut(), |bytes| {
            bytes.as_ptr().cast::<c_void>().cast_mut()
        });
        // SAFETY: context is valid and host_ptr points to `size` bytes when set.
        let buffer =
            unsafe { (self.api.create_buffer)(self.context, flags, size, host_ptr, &mut err) };
        if err == CL_SUCCESS && !buffer.is_null() {
            Some(buffer)
        } else {
            None
        }
    }

    fn release_mem(&self, buffer: ClHandle) {
        if !buffer.is_null() {
            // SAFETY: buffer was created by this context and released once.
            unsafe {
                let _ = (self.api.release_mem_object)(buffer);
            }
        }
    }

    fn set_arg<T>(&self, kernel: ClHandle, index: ClUint, value: &T) -> bool {
        // SAFETY: value points to size_of::<T>() bytes read synchronously.
        let status = unsafe {
            (self.api.set_kernel_arg)(
                kernel,
                index,
                std::mem::size_of::<T>(),
                std::ptr::from_ref(value).cast(),
            )
        };
        status == CL_SUCCESS
    }

    fn read_buffer(&self, buffer: ClHandle, len: usize, target: *mut c_void) -> bool {
        // SAFETY: target points to len writable bytes; queue is valid.
        let status = unsafe {
            (self.api.enqueue_read_buffer)(
                self.queue,
                buffer,
                CL_TRUE,
                0,
                len,
                target,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        status == CL_SUCCESS
    }

    fn run_kernel(&self, global: &[usize; 2]) -> bool {
        // SAFETY: kernel has been fully configured with clSetKernelArg.
        let status = unsafe {
            (self.api.enqueue_nd_range_kernel)(
                self.queue,
                self.kernel,
                2,
                std::ptr::null(),
                global.as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        status == CL_SUCCESS
    }

    fn finish(&self) -> bool {
        // SAFETY: queue is valid.
        let status = unsafe { (self.api.finish)(self.queue) };
        status == CL_SUCCESS
    }
}

fn instance() -> Option<&'static OpenCl> {
    static INSTANCE: OnceLock<Option<OpenCl>> = OnceLock::new();
    INSTANCE.get_or_init(OpenCl::new).as_ref()
}

pub(super) fn enabled() -> bool {
    match std::env::var("FRAMING_FFI_OPENCL") {
        Ok(value) => matches!(value.as_str(), "1" | "true" | "on" | "yes"),
        Err(_) => false,
    }
}

pub(super) fn warmup() -> bool {
    enabled() && instance().is_some()
}

pub(super) struct Job<'a> {
    pub(super) image: &'a RgbImage,
    pub(super) img_left: i64,
    pub(super) img_top: i64,
    pub(super) main_at_left: i64,
    pub(super) main_at_top: i64,
    pub(super) pic_w: i64,
    pub(super) pic_h: i64,
    pub(super) bg_proxy: Option<&'a RgbImage>,
    pub(super) scaled_bg_w: u32,
    pub(super) scaled_bg_h: u32,
    pub(super) solid: Option<[u8; 3]>,
    pub(super) dim: bool,
    pub(super) gray: u8,
    pub(super) indicator: Option<&'a GrayImage>,
    pub(super) mask_w: u32,
    pub(super) mask_h: u32,
    pub(super) mask: &'a MaskGeometry,
    pub(super) mask_fx: f64,
    pub(super) mask_fy: f64,
    pub(super) region_left: u32,
    pub(super) region_top: u32,
    pub(super) out_w: u32,
    pub(super) out_h: u32,
}

pub(super) fn composite(job: &Job<'_>, pixels: &mut [u8], cover: &mut [u8]) -> bool {
    if !enabled() {
        return false;
    }
    let Some(oc) = instance() else {
        return false;
    };
    let out_w = job.out_w as usize;
    let out_h = job.out_h as usize;
    let Some(pixel_count) = out_w.checked_mul(out_h) else {
        return false;
    };
    if pixel_count == 0 || pixels.len() != pixel_count * 3 || cover.len() != pixel_count {
        return false;
    }
    let mut buffers: Vec<ClHandle> = Vec::new();
    let Some(img_buf) = oc.create_buffer(
        CL_MEM_READ_ONLY | CL_MEM_COPY_HOST_PTR,
        job.image.pixels.len(),
        Some(&job.image.pixels),
    ) else {
        return false;
    };
    buffers.push(img_buf);
    let bg_buf = if let Some(proxy) = job.bg_proxy {
        let Some(buf) = oc.create_buffer(
            CL_MEM_READ_ONLY | CL_MEM_COPY_HOST_PTR,
            proxy.pixels.len(),
            Some(&proxy.pixels),
        ) else {
            for b in buffers {
                oc.release_mem(b);
            }
            return false;
        };
        buffers.push(buf);
        buf
    } else {
        img_buf
    };
    let shadow_buf = if let Some(indicator) = job.indicator {
        let Some(buf) = oc.create_buffer(
            CL_MEM_READ_ONLY | CL_MEM_COPY_HOST_PTR,
            indicator.pixels.len(),
            Some(&indicator.pixels),
        ) else {
            for b in buffers {
                oc.release_mem(b);
            }
            return false;
        };
        buffers.push(buf);
        buf
    } else {
        img_buf
    };
    let Some(out_buf) = oc.create_buffer(CL_MEM_WRITE_ONLY, pixels.len(), None) else {
        for b in buffers {
            oc.release_mem(b);
        }
        return false;
    };
    buffers.push(out_buf);
    let Some(cov_buf) = oc.create_buffer(CL_MEM_WRITE_ONLY, cover.len(), None) else {
        for b in buffers {
            oc.release_mem(b);
        }
        return false;
    };
    buffers.push(cov_buf);

    let img_w = i32::try_from(job.image.width).unwrap_or(0);
    let img_h = i32::try_from(job.image.height).unwrap_or(0);
    let img_left = i32::try_from(job.img_left).unwrap_or(0);
    let img_top = i32::try_from(job.img_top).unwrap_or(0);
    let main_at_left = i32::try_from(job.main_at_left).unwrap_or(0);
    let main_at_top = i32::try_from(job.main_at_top).unwrap_or(0);
    let pic_w = i32::try_from(job.pic_w).unwrap_or(0);
    let pic_h = i32::try_from(job.pic_h).unwrap_or(0);
    let bg_w = i32::try_from(job.bg_proxy.map_or(0, |b| b.width)).unwrap_or(0);
    let bg_h = i32::try_from(job.bg_proxy.map_or(0, |b| b.height)).unwrap_or(0);
    let has_bg: i32 = i32::from(job.bg_proxy.is_some());
    let bg_dst_w = i32::try_from(job.scaled_bg_w).unwrap_or(0);
    let bg_dst_h = i32::try_from(job.scaled_bg_h).unwrap_or(0);
    let (solid_r, solid_g, solid_b) = match job.solid {
        Some(color) => (
            i32::from(color[0]),
            i32::from(color[1]),
            i32::from(color[2]),
        ),
        None => (-1, -1, -1),
    };
    let dim = i32::from(job.dim);
    let gray = i32::from(job.gray);
    let shadow_w = i32::try_from(job.indicator.map_or(0, |i| i.width)).unwrap_or(0);
    let shadow_h = i32::try_from(job.indicator.map_or(0, |i| i.height)).unwrap_or(0);
    let mask_w = i32::try_from(job.mask_w).unwrap_or(0);
    let mask_h = i32::try_from(job.mask_h).unwrap_or(0);
    let has_shadow = i32::from(job.indicator.is_some());
    let rect_x = job.mask.rect_x as f32;
    let rect_y = job.mask.rect_y as f32;
    let rect_w = job.mask.rect_width as f32;
    let rect_h = job.mask.rect_height as f32;
    let radius = job.mask.corner_radius as f32;
    let mask_fx = job.mask_fx as f32;
    let mask_fy = job.mask_fy as f32;
    let region_left = i32::try_from(job.region_left).unwrap_or(0);
    let region_top = i32::try_from(job.region_top).unwrap_or(0);
    let out_w_i32 = i32::try_from(job.out_w).unwrap_or(0);
    let out_h_i32 = i32::try_from(job.out_h).unwrap_or(0);
    let kernel = oc.kernel;
    let mut ok = true;
    ok &= oc.set_arg(kernel, 0, &img_buf);
    ok &= oc.set_arg(kernel, 1, &img_w);
    ok &= oc.set_arg(kernel, 2, &img_h);
    ok &= oc.set_arg(kernel, 3, &img_left);
    ok &= oc.set_arg(kernel, 4, &img_top);
    ok &= oc.set_arg(kernel, 5, &main_at_left);
    ok &= oc.set_arg(kernel, 6, &main_at_top);
    ok &= oc.set_arg(kernel, 7, &pic_w);
    ok &= oc.set_arg(kernel, 8, &pic_h);
    ok &= oc.set_arg(kernel, 9, &bg_buf);
    ok &= oc.set_arg(kernel, 10, &bg_w);
    ok &= oc.set_arg(kernel, 11, &bg_h);
    ok &= oc.set_arg(kernel, 12, &has_bg);
    ok &= oc.set_arg(kernel, 13, &bg_dst_w);
    ok &= oc.set_arg(kernel, 14, &bg_dst_h);
    ok &= oc.set_arg(kernel, 15, &solid_r);
    ok &= oc.set_arg(kernel, 16, &solid_g);
    ok &= oc.set_arg(kernel, 17, &solid_b);
    ok &= oc.set_arg(kernel, 18, &dim);
    ok &= oc.set_arg(kernel, 19, &gray);
    ok &= oc.set_arg(kernel, 20, &shadow_buf);
    ok &= oc.set_arg(kernel, 21, &shadow_w);
    ok &= oc.set_arg(kernel, 22, &shadow_h);
    ok &= oc.set_arg(kernel, 23, &mask_w);
    ok &= oc.set_arg(kernel, 24, &mask_h);
    ok &= oc.set_arg(kernel, 25, &has_shadow);
    ok &= oc.set_arg(kernel, 26, &rect_x);
    ok &= oc.set_arg(kernel, 27, &rect_y);
    ok &= oc.set_arg(kernel, 28, &rect_w);
    ok &= oc.set_arg(kernel, 29, &rect_h);
    ok &= oc.set_arg(kernel, 30, &radius);
    ok &= oc.set_arg(kernel, 31, &mask_fx);
    ok &= oc.set_arg(kernel, 32, &mask_fy);
    ok &= oc.set_arg(kernel, 33, &region_left);
    ok &= oc.set_arg(kernel, 34, &region_top);
    ok &= oc.set_arg(kernel, 35, &out_w_i32);
    ok &= oc.set_arg(kernel, 36, &out_h_i32);
    ok &= oc.set_arg(kernel, 37, &out_buf);
    ok &= oc.set_arg(kernel, 38, &cov_buf);
    let global = [out_w, out_h];
    if ok {
        ok = oc.run_kernel(&global);
    }
    if ok {
        ok = oc.read_buffer(out_buf, pixels.len(), pixels.as_mut_ptr().cast::<c_void>());
    }
    if ok {
        ok = oc.read_buffer(cov_buf, cover.len(), cover.as_mut_ptr().cast::<c_void>());
    }
    if ok {
        ok = oc.finish();
    }
    for b in buffers {
        oc.release_mem(b);
    }
    ok
}

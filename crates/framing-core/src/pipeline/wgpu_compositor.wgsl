struct Params {
    img_w: u32,
    img_h: u32,
    img_left: i32,
    img_top: i32,
    main_at_left: i32,
    main_at_top: i32,
    pic_w: i32,
    pic_h: i32,
    bg_w: u32,
    bg_h: u32,
    has_bg: u32,
    bg_dst_w: u32,
    bg_dst_h: u32,
    solid_r: i32,
    solid_g: i32,
    solid_b: i32,
    dim: u32,
    gray: u32,
    shadow_w: u32,
    shadow_h: u32,
    mask_w: u32,
    mask_h: u32,
    has_shadow: u32,
    rect_x: f32,
    rect_y: f32,
    rect_w: f32,
    rect_h: f32,
    radius: f32,
    mask_fx: f32,
    mask_fy: f32,
    region_left: i32,
    region_top: i32,
    out_w: u32,
    out_h: u32,
}

@group(0) @binding(0) var<storage, read> img: array<u32>;
@group(0) @binding(1) var<storage, read> bg: array<u32>;
@group(0) @binding(2) var<storage, read> shadow: array<u32>;
@group(0) @binding(3) var<storage, read_write> out: array<u32>;
@group(0) @binding(4) var<storage, read> params: Params;

fn f2u(v: f32) -> u32 {
    return u32(clamp(floor(v + 0.5), 0.0, 255.0));
}

fn unpack_rgb(p: u32) -> vec3<f32> {
    return vec3<f32>(f32(p & 255u), f32((p >> 8u) & 255u), f32((p >> 16u) & 255u));
}

fn pack_pixel(r: u32, g: u32, b: u32, cov: u32) -> u32 {
    return (r & 255u) | ((g & 255u) << 8u) | ((b & 255u) << 16u) | ((cov & 255u) << 24u);
}

fn gray_sample(mx: f32, my: f32) -> f32 {
    let sw = i32(params.shadow_w);
    let sh = i32(params.shadow_h);
    let dw = i32(params.mask_w);
    let dh = i32(params.mask_h);
    var fx = mx * f32(sw) / f32(dw) - 0.5;
    var fy = my * f32(sh) / f32(dh) - 0.5;
    fx = clamp(fx, 0.0, f32(max(sw - 1, 0)));
    fy = clamp(fy, 0.0, f32(max(sh - 1, 0)));
    let x0 = i32(floor(fx));
    let y0 = i32(floor(fy));
    let x1 = min(x0 + 1, sw - 1);
    let y1 = min(y0 + 1, sh - 1);
    let dx = fx - f32(x0);
    let dy = fy - f32(y0);
    let top = f32(shadow[u32(y0 * sw + x0)] & 255u) * (1.0 - dx)
        + f32(shadow[u32(y0 * sw + x1)] & 255u) * dx;
    let bot = f32(shadow[u32(y1 * sw + x0)] & 255u) * (1.0 - dx)
        + f32(shadow[u32(y1 * sw + x1)] & 255u) * dx;
    return top * (1.0 - dy) + bot * dy;
}

fn sample_bg(x_canvas: i32, y_canvas: i32) -> vec3<f32> {
    let bw = i32(params.bg_w);
    let bh = i32(params.bg_h);
    let dw = i32(params.bg_dst_w);
    let dh = i32(params.bg_dst_h);
    var fx = (f32(x_canvas) + 0.5) * f32(bw) / f32(dw) - 0.5;
    var fy = (f32(y_canvas) + 0.5) * f32(bh) / f32(dh) - 0.5;
    fx = clamp(fx, 0.0, f32(bw - 1));
    fy = clamp(fy, 0.0, f32(bh - 1));
    let x0 = i32(floor(fx));
    let y0 = i32(floor(fy));
    let x1 = min(x0 + 1, bw - 1);
    let y1 = min(y0 + 1, bh - 1);
    let dx = fx - f32(x0);
    let dy = fy - f32(y0);
    let c00 = unpack_rgb(bg[u32(y0 * bw + x0)]);
    let c10 = unpack_rgb(bg[u32(y0 * bw + x1)]);
    let c01 = unpack_rgb(bg[u32(y1 * bw + x0)]);
    let c11 = unpack_rgb(bg[u32(y1 * bw + x1)]);
    let top = c00 * (1.0 - dx) + c10 * dx;
    let bot = c01 * (1.0 - dx) + c11 * dx;
    let c = top * (1.0 - dy) + bot * dy;
    return vec3<f32>(f32(f2u(c.x)), f32(f2u(c.y)), f32(f2u(c.z)));
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    let j = gid.y;
    if (i >= params.out_w || j >= params.out_h) {
        return;
    }
    let x_canvas = params.region_left + i32(i);
    let y_canvas = params.region_top + i32(j);
    let mx = (f32(x_canvas) + 0.5) * params.mask_fx;
    let my = (f32(y_canvas) + 0.5) * params.mask_fy;

    let half_w = params.rect_w * 0.5;
    let half_h = params.rect_h * 0.5;
    let r = clamp(params.radius, 0.0, min(half_w, half_h));
    let cx = params.rect_x + half_w;
    let cy = params.rect_y + half_h;
    let qx = abs(mx - cx) - (half_w - r);
    let qy = abs(my - cy) - (half_h - r);
    let ox = max(qx, 0.0);
    let oy = max(qy, 0.0);
    let outside = sqrt(ox * ox + oy * oy);
    let inside_term = min(max(qx, qy), 0.0);
    let inside = clamp(0.5 - (outside + inside_term - r), 0.0, 1.0);

    let px = x_canvas - params.main_at_left;
    let py = y_canvas - params.main_at_top;
    var under = vec3<f32>(255.0);
    var has_under = 0u;
    if (px >= 0 && py >= 0 && px < params.pic_w && py < params.pic_h) {
        let ix = px - params.img_left;
        let iy = py - params.img_top;
        if (ix >= 0 && iy >= 0 && ix < i32(params.img_w) && iy < i32(params.img_h)) {
            let src = u32(iy) * params.img_w + u32(ix);
            under = unpack_rgb(img[src]);
            has_under = 1u;
        }
    }

    let out_index = j * params.out_w + i;
    if (inside >= 1.0 && has_under != 0u) {
        out[out_index] = pack_pixel(u32(under.x), u32(under.y), u32(under.z), 255u);
        return;
    }

    var rgb = vec3<f32>(255.0);
    if (params.has_bg != 0u) {
        rgb = sample_bg(x_canvas, y_canvas);
    } else if (params.solid_r >= 0) {
        rgb = vec3<f32>(f32(params.solid_r), f32(params.solid_g), f32(params.solid_b));
    }
    if (params.dim != 0u) {
        let g = f32(params.gray);
        rgb = vec3<f32>(
            f32(f2u(rgb.x * 0.8 + g * 0.2)),
            f32(f2u(rgb.y * 0.8 + g * 0.2)),
            f32(f2u(rgb.z * 0.8 + g * 0.2)),
        );
    }

    let alpha = f2u((1.0 - inside) * 255.0);
    var mask_rgb = vec3<f32>(0.0);
    if (alpha > 0u) {
        var opacity = 0.0;
        if (params.has_shadow != 0u) {
            opacity = gray_sample(mx, my) / 255.0;
        }
        let keep = 1.0 - opacity;
        mask_rgb = vec3<f32>(
            f32(f2u(rgb.x * keep)),
            f32(f2u(rgb.y * keep)),
            f32(f2u(rgb.z * keep)),
        );
    }
    let a = f32(alpha) / 255.0;
    let inv = 1.0 - a;
    out[out_index] = pack_pixel(
        f2u(mask_rgb.x * a + under.x * inv),
        f2u(mask_rgb.y * a + under.y * inv),
        f2u(mask_rgb.z * a + under.z * inv),
        f2u(inside * 255.0),
    );
}

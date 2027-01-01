struct FullParams {
    out_w: u32,
    out_h: u32,
    img_w: u32,
    img_h: u32,
    main_left: i32,
    main_top: i32,
    has_mask: u32,
}

@group(0) @binding(0) var<storage, read> img: array<u32>;
@group(0) @binding(1) var<storage, read> mask: array<u32>;
@group(0) @binding(2) var<storage, read_write> out: array<u32>;
@group(0) @binding(3) var<storage, read> params: FullParams;

fn f2u(v: f32) -> u32 {
    return u32(clamp(floor(v + 0.5), 0.0, 255.0));
}

fn unpack_rgb(p: u32) -> vec3<f32> {
    return vec3<f32>(f32(p & 255u), f32((p >> 8u) & 255u), f32((p >> 16u) & 255u));
}

@compute @workgroup_size(8, 8)
fn main_full(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    let j = gid.y;
    if (i >= params.out_w || j >= params.out_h) {
        return;
    }
    var rgb = vec3<f32>(255.0);
    let mx = i32(i) - params.main_left;
    let my = i32(j) - params.main_top;
    if (mx >= 0 && my >= 0 && mx < i32(params.img_w) && my < i32(params.img_h)) {
        rgb = unpack_rgb(img[u32(my) * params.img_w + u32(mx)]);
    }
    if (params.has_mask != 0u) {
        let m = mask[j * params.out_w + i];
        let a = f32((m >> 24u) & 255u) / 255.0;
        let src = vec3<f32>(f32(m & 255u), f32((m >> 8u) & 255u), f32((m >> 16u) & 255u));
        rgb = src + rgb * (1.0 - a);
    }
    out[j * params.out_w + i] =
        (f2u(rgb.x) & 255u) | ((f2u(rgb.y) & 255u) << 8u) | ((f2u(rgb.z) & 255u) << 16u);
}

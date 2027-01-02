struct Globals { view: mat4x4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct Inst {
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) tint: vec4<f32>,
    @location(4) layer: u32,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) @interpolate(flat) layer: u32,
    @location(4) @interpolate(flat) edge: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, i: Inst) -> VsOut {
    return placed(vi, i, 0.0);
}

/// `more`: so many of the picture's own pixels beyond its edge.
fn placed(vi: u32, i: Inst, more: f32) -> VsOut {
    let k = more / max(abs(i.uv.zw - i.uv.xy) * 4096.0, vec2<f32>(1.0));
    let corner = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u)) * (1.0 + 2.0 * k) - k;
    var o: VsOut;
    o.pos = g.view * vec4<f32>(i.pos + corner * i.size, 0.0, 1.0);
    o.uv = mix(i.uv.xy, i.uv.zw, corner);
    o.tint = i.tint;
    o.layer = i.layer;
    o.edge = vec4<f32>(min(i.uv.xy, i.uv.zw), max(i.uv.xy, i.uv.zw));
    return o;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    let c = ordinary(i.uv, i.edge, i.layer == WHOLE, dpdx(i.uv), dpdy(i.uv)) * i.tint;
    if (c.a <= 0.0) { discard; }
    return c;
}

/// An enlarged picture: every pixel of it is as large as the others, though they do not end where
/// those of the screen do. Such a pixel of the screen has the mean of both.
fn even(uv: vec2<f32>, edge: vec4<f32>, whole: bool, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let k = 4096.0 / vec2<f32>(textureDimensions(tex));
    let wide = (abs(dx) + abs(dy)) * 4096.0;
    if (max(wide.x, wide.y) > SMALLER) { return smaller(uv, edge, whole, wide); }
    if (max(wide.x, wide.y) > 0.999) {
        return textureSampleGrad(tex, samp, uv * k, dx * k, dy * k);
    }
    let at = uv * 4096.0 - 0.5;
    let first = floor(at);
    let part = clamp((at - first - 0.5) / max(wide, vec2<f32>(0.0001)) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    // (what lies beside it on the page is another picture)
    let low = vec2<i32>(floor(edge.xy * 4096.0 + 0.01));
    let high = max(vec2<i32>(ceil(edge.zw * 4096.0 - 0.01)) - 1, low);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let step = vec2<i32>(i & 1, i >> 1u);
        let share = mix(1.0 - part, part, vec2<f32>(step));
        let c = textureLoad(tex, clamp(vec2<i32>(first) + step, low, high), 0);
        sum += vec4<f32>(c.rgb * c.a, c.a) * share.x * share.y;
    }
    return vec4<f32>(sum.rgb / max(sum.a, 0.0001), sum.a);
}

@fragment
fn fs_even(i: VsOut) -> @location(0) vec4<f32> {
    let c = even(i.uv, i.edge, i.layer == WHOLE, dpdx(i.uv), dpdy(i.uv)) * i.tint;
    if (c.a <= 0.0) { discard; }
    return c;
}

@fragment
fn fs_soft(i: VsOut) -> @location(0) vec4<f32> {
    let c = soft(i.uv, i.edge, i.layer, dpdx(i.uv), dpdy(i.uv)) * i.tint;
    if (c.a <= 0.0) { discard; }
    return c;
}

/// Without a card, see `plain` in sprite.rs: a pixel of the picture as it is.
@fragment
fn fs_plain(i: VsOut) -> @location(0) vec4<f32> {
    let c = textureLoad(tex, vec2<i32>(i.uv * 4096.0), 0) * i.tint;
    if (c.a <= 0.0) { discard; }
    return c;
}

@fragment
fn fs_even_plain(i: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    let wide = (abs(dx) + abs(dy)) * 4096.0;
    // (the mean of many pixels is too much work for a processor)
    var c = vec4<f32>(0.0);
    if (max(wide.x, wide.y) > SMALLER) {
        c = textureLoad(tex, vec2<i32>(i.uv * 4096.0), 0);
    } else {
        c = even(i.uv, i.edge, i.layer == WHOLE, dx, dy);
    }
    c *= i.tint;
    if (c.a <= 0.0) { discard; }
    return c;
}

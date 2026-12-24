struct Globals { view: mat4x4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct Inst {
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) tint: vec4<f32>,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, i: Inst) -> VsOut {
    let corner = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
    var o: VsOut;
    o.pos = g.view * vec4<f32>(i.pos + corner * i.size, 0.0, 1.0);
    o.uv = mix(i.uv.xy, i.uv.zw, corner);
    o.tint = i.tint;
    return o;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // (a page may not have all its rows yet, see `Atlas`)
    let c = textureSample(tex, samp, i.uv * 4096.0 / vec2<f32>(textureDimensions(tex))) * i.tint;
    if (c.a <= 0.0) { discard; }
    return c;
}

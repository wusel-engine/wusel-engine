// The sprite shader for batches in which finer pictures (fine.rs) stand
// between the ordinary ones.
struct Globals { view: mat4x4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;
@group(2) @binding(0) var colours: texture_2d_array<f32>;
@group(2) @binding(1) var masks: texture_2d_array<f32>;
@group(2) @binding(2) var smooth_samp: sampler;

const ORDINARY: u32 = 0xffffffffu;

struct Inst {
    @location(0) pos: vec2<f32>,
    @location(1) size: vec2<f32>,
    @location(2) uv: vec4<f32>,
    @location(3) tint: vec4<f32>,
    @location(4) layer: u32,
    @location(5) team: vec4<f32>,
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) tint: vec4<f32>,
    @location(2) @interpolate(flat) layer: u32,
    @location(3) team: vec4<f32>,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, i: Inst) -> VsOut {
    let corner = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
    var o: VsOut;
    o.pos = g.view * vec4<f32>(i.pos + corner * i.size, 0.0, 1.0);
    o.uv = mix(i.uv.xy, i.uv.zw, corner);
    o.tint = i.tint;
    o.layer = i.layer;
    o.team = i.team;
    return o;
}

/// Linear light of a shown colour.
fn light(s: vec3<f32>) -> vec3<f32> {
    return select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    if (i.layer == ORDINARY) {
        // (a page may not have all its rows yet, see `Atlas`)
        let k = 4096.0 / vec2<f32>(textureDimensions(tex));
        let c = textureSampleGrad(tex, samp, i.uv * k, dx * k, dy * k) * i.tint;
        if (c.a <= 0.0) { discard; }
        return c;
    }
    // The larger size as long as no pixel of it is skipped, that is down to half of its size, and
    // only then more and more of the next one: the mean of two sizes is soft.
    let near = 0.5;
    // The values are those shown on the screen, not linear light: mixed like that, as the
    // pictures' painters saw it, the dark lines between stones and planks stay dark.
    let c = textureSampleGrad(colours, smooth_samp, i.uv, i.layer, dx * near, dy * near);
    // "transparent" pixels of these files are not quite so
    if (c.a < 5.0 / 255.0) { discard; }
    var s = c.rgb;
    // The figures are painted for a white player. Darker pixels lose the same
    // amount of every channel of the player's colour, as in the originals.
    let m = textureSampleGrad(masks, smooth_samp, i.uv, i.layer, dx * near, dy * near).r * i.team.a;
    s = mix(s, max(i.team.rgb - (1.0 - s.g), vec3<f32>(0.0)), m);
    // Shadows are half-transparent black, meant to be blended as shown.
    let dark = 1.0 - smoothstep(0.0, 0.1, max(s.r, max(s.g, s.b)));
    let a = mix(c.a, 1.0 - pow(1.0 - c.a, 2.2), dark);
    return vec4<f32>(light(s), a) * i.tint;
}

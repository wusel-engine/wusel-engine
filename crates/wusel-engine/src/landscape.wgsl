struct Globals { view: mat4x4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var pages: texture_2d_array<f32>;
@group(0) @binding(2) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) page: u32,
    @location(2) diffuse: vec3<f32>,
    @location(3) spec: vec3<f32>,
};

@vertex
fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) page: u32,
      @location(3) diffuse: vec3<f32>, @location(4) spec: vec3<f32>) -> VsOut {
    var o: VsOut;
    o.pos = g.view * vec4<f32>(p, 0.0, 1.0);
    o.uv = uv;
    o.page = page;
    o.diffuse = diffuse;
    o.spec = spec;
    return o;
}

/// Linear light of a shown colour.
fn light(s: vec3<f32>) -> vec3<f32> {
    return select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // pixel = clamp(texel × diffuse + specular), all of it shown values like the original's
    // 16-bit target
    let s = textureSample(pages, samp, i.uv, i.page).rgb;
    return vec4<f32>(light(clamp(s * i.diffuse + i.spec, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}

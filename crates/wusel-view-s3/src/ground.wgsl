// The ground: triangles between the points of the map. Height and fog of the
// points come from a texture, so that changing them does not touch the
// triangles.

struct Globals {
    view: mat4x4<f32>,
    // width and height of the map in points
    size: vec2<i32>,
    // 1 / size of the ground textures
    texel: vec2<f32>,
    // land pixels per step of height, four times
    step: vec4<f32>,
};
@group(0) @binding(0) var<uniform> g: Globals;
// red: height, green: how much is visible
@group(0) @binding(1) var points: texture_2d<f32>;
@group(1) @binding(0) var textures: texture_2d_array<f32>;
@group(1) @binding(1) var samp: sampler;

// marks triangles of open water, see ground.rs
const WATER: u32 = 0x10000u;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) light: f32,
    @location(2) @interpolate(flat) layer: u32,
};

// land pixels by which a point is lifted
fn lift(p: vec2<i32>) -> f32 {
    return round(textureLoad(points, p, 0).r * 255.0) * g.step.x;
}

@vertex
fn vs(
    @location(0) point: vec2<u32>,
    @location(1) uv: vec2<u32>,
    @location(2) layer: u32,
) -> VsOut {
    let p = vec2<i32>(point);
    let h = lift(p);
    // The sun stands at the left: what falls towards the upper right is dark.
    // The numbers were measured in screenshots of the original. The outermost
    // points are black, so the land fades out at the map's edge.
    var light = 0.0;
    if (p.x > 0 && p.y > 0 && p.x < g.size.x - 2 && p.y < g.size.y - 2) {
        let slope = lift(p - vec2<i32>(0, 1)) - lift(p + vec2<i32>(0, 1));
        light = max(0.97 + select(0.055, 0.034, slope > 0.0) * slope, 0.25);
        // open water has its own brightness
        light = select(light, 1.0, (layer & WATER) != 0u);
        light = light * textureLoad(points, p, 0).g * 2.55;
    }
    let place = vec2<f32>(f32(p.x) * 16.0 - f32(p.y) * 8.0, f32(p.y) * 9.0 - h);
    var o: VsOut;
    o.pos = g.view * vec4<f32>(place, 0.0, 1.0);
    o.uv = vec2<f32>(uv) / 16.0 * g.texel;
    o.light = light;
    o.layer = layer & (WATER - 1u);
    return o;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // the original multiplies the colours as they are on the screen
    let c = textureSample(textures, samp, i.uv, i.layer).rgb * i.light;
    return vec4<f32>(to_linear(min(c, vec3<f32>(1.0))), 1.0);
}

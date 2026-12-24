// Thin colours on the land, see cloth.rs.

struct Globals {
    size: vec2f,
    // 1: the target turns linear colours into sRGB itself
    srgb: f32,
    // from one line of a weave to the next, in pixels
    every: f32,
    // where the land begins: the lines move with it
    origin: vec2f,
    pad: vec2f,
};

@group(0) @binding(0) var<uniform> g: Globals;

struct Patch {
    @location(0) across: vec3f,
    @location(1) tops: vec3f,
    @location(2) lows: vec3f,
    @location(3) color: vec4f,
    @location(4) weave: u32,
};

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) color: vec4f,
    @location(1) @interpolate(flat) weave: u32,
};

@vertex
fn vs(@builtin(vertex_index) i: u32, p: Patch) -> Out {
    let n = i >> 1u;
    let at = vec2f(p.across[n], select(p.tops[n], p.lows[n], (i & 1u) == 1u));
    var o: Out;
    o.pos = vec4f(at.x / g.size.x * 2.0 - 1.0, 1.0 - at.y / g.size.y * 2.0, 0.0, 1.0);
    o.color = p.color;
    o.weave = p.weave;
    return o;
}

fn linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

@fragment
fn fs(v: Out) -> @location(0) vec4f {
    var a = v.color.a;
    if v.weave != 0u {
        let p = v.pos.xy - g.origin;
        let along = select(p.x - p.y, p.x + p.y, v.weave == 1u) / g.every;
        // pixels from the middle of the nearest line
        let d = abs(fract(along) - 0.5) * g.every * 0.7071;
        let line = clamp(g.every * 0.11 - d + 0.5, 0.0, 1.0);
        // (light adds up: little between the lines is much on a dark sea)
        a *= mix(0.08, 1.0, line);
    }
    let c = select(v.color.rgb, linear(v.color.rgb), g.srgb > 0.5);
    return vec4f(c * a, a);
}

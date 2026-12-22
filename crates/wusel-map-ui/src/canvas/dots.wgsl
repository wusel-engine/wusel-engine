// Many small marks at places on the land, each one of a few simple forms.

struct Globals {
    size: vec2f,
    // 1: the target turns linear colours into sRGB itself
    srgb: f32,
    pad: f32,
};

@group(0) @binding(0) var<uniform> g: Globals;

struct Dot {
    @location(0) at: vec2f,
    // half of the width and height
    @location(1) half: vec2f,
    @location(2) color: vec4f,
    @location(3) form: u32,
};

struct Out {
    @builtin(position) pos: vec4f,
    // in pixels from the middle
    @location(0) p: vec2f,
    @location(1) @interpolate(flat) half: vec2f,
    @location(2) @interpolate(flat) color: vec4f,
    @location(3) @interpolate(flat) form: u32,
};

@vertex
fn vs(@builtin(vertex_index) i: u32, d: Dot) -> Out {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let p = corner * (d.half + 1.0);
    let at = d.at + p;
    var o: Out;
    o.pos = vec4f(at.x / g.size.x * 2.0 - 1.0, 1.0 - at.y / g.size.y * 2.0, 0.0, 1.0);
    o.p = p;
    o.half = d.half;
    o.color = d.color;
    o.form = d.form;
    return o;
}

fn linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

@fragment
fn fs(v: Out) -> @location(0) vec4f {
    let q = v.p / v.half;
    let least = min(v.half.x, v.half.y);
    var a = 0.0;
    switch v.form {
        // a piece of ground: six corners, without a soft edge so that they fit together
        case 0u: {
            let d = abs(q);
            a = select(0.0, 1.0, d.x <= 1.0 && d.y <= 1.0 - d.x * 0.5);
        }
        case 1u: {
            a = (1.0 - length(q)) * least + 0.5;
        }
        // a ring
        case 2u: {
            let d = (1.0 - length(q)) * least;
            a = min(d + 0.5, 2.5 - d);
        }
        case 3u: {
            a = min((1.0 - abs(q.x)) * v.half.x, (1.0 - abs(q.y)) * v.half.y) + 0.5;
        }
        // standing on its base, the tip above
        case 4u: {
            a = min((1.0 + q.y) * 0.5 - abs(q.x), 1.0 - q.y) * least + 0.5;
        }
        // like a piece of ground, but it goes on straight down: a cliff
        case 6u: {
            a = select(0.0, 1.0, abs(q.x) <= 1.0 && v.p.y + v.half.y >= abs(v.p.x) * 0.33);
        }
        // on its tip
        default: {
            a = (1.0 - abs(q.x) - abs(q.y)) * least + 0.5;
        }
    }
    a = clamp(a, 0.0, 1.0) * v.color.a;
    if a <= 0.0 {
        discard;
    }
    let c = select(v.color.rgb, linear(v.color.rgb), g.srgb > 0.5);
    return vec4f(c * a, a);
}

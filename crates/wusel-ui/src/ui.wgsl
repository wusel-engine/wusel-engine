// Everything the interface shows is a rectangle: a shape with round corners,
// a rim and a soft edge, a piece of a picture, or a letter.

struct Globals {
    size: vec2f,
    // 1: the target turns linear colours into sRGB itself
    srgb: f32,
    // seconds, for what drifts by itself
    time: f32,
};

@group(0) @binding(0) var<uniform> g: Globals;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var smp: sampler;
// how near the things of a scene are, for what moves behind them
@group(2) @binding(0) var nearness: texture_2d<f32>;
@group(2) @binding(1) var nearness_smp: sampler;

// added to `kind`: light, which is added to what is there; something that
// nearer things hide, `form.y` is how near it is
const LIGHT = 16u;
const BEHIND = 32u;
// a picture that begins to be seen at its left and upper edge: how far is in `more`
const JOINT = 64u;
// a picture that gets darker towards the edges of a larger box, by `form.y`: where in it
// this is, 0 to 1, is in `more`
const DUSK = 128u;

struct Quad {
    @location(0) at: vec4f,
    @location(1) uv: vec4f,
    @location(2) clip: vec4f,
    // radius, rim, softness, radius of the clip
    @location(3) form: vec4f,
    @location(4) fill: vec4f,
    @location(5) fill2: vec4f,
    @location(6) rim: vec4f,
    // 0 shape, 1 picture, 2 letter, 3 line: half its width, 1 if it goes up,
    // 4 mist: the rim is the size of its billows, and it is soft only outside
    // 5 an edge of a letter: where it is and what lies `form.x` pixels to the
    // upper left of it is not, or with `form.y` the other way round
    @location(7) kind: u32,
    // the place on the picture of nearness
    @location(8) more: vec4f,
};

struct Out {
    @builtin(position) pos: vec4f,
    @location(0) p: vec2f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) at: vec4f,
    @location(3) @interpolate(flat) clip: vec4f,
    @location(4) @interpolate(flat) form: vec4f,
    @location(5) @interpolate(flat) fill: vec4f,
    @location(6) @interpolate(flat) fill2: vec4f,
    @location(7) @interpolate(flat) rim: vec4f,
    @location(8) @interpolate(flat) kind: u32,
    @location(9) more: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) i: u32, q: Quad) -> Out {
    let corner = vec2f(f32(i & 1u), f32(i >> 1u));
    // room for the soft edge; letters are exactly their pixels
    let grow = select(q.form.z + 1.0, 0.0, q.kind == 2u || q.kind == 5u);
    let p = q.at.xy - grow + corner * (q.at.zw + 2.0 * grow);
    let t = (p - q.at.xy) / max(q.at.zw, vec2f(0.001));
    var o: Out;
    o.pos = vec4f(p.x / g.size.x * 2.0 - 1.0, 1.0 - p.y / g.size.y * 2.0, 0.0, 1.0);
    o.p = p;
    o.uv = q.uv.xy + t * q.uv.zw;
    o.at = q.at;
    o.clip = q.clip;
    o.form = q.form;
    o.fill = q.fill;
    o.fill2 = q.fill2;
    o.rim = q.rim;
    o.kind = q.kind;
    o.more = q.more.xy + t * q.more.zw;
    return o;
}

// Distance to the edge of a rectangle with round corners, inside negative.
fn edge(p: vec2f, r: vec4f, radius: f32) -> f32 {
    let half = r.zw * 0.5;
    let c = min(radius, min(half.x, half.y));
    let d = abs(p - r.xy - half) - half + c;
    return length(max(d, vec2f(0.0))) + min(max(d.x, d.y), 0.0) - c;
}

fn linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

fn encoded(c: vec3f) -> vec3f {
    return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}

fn chance(p: vec2i) -> f32 {
    var h = (bitcast<u32>(p.x) * 0x27d4eb2du) ^ (bitcast<u32>(p.y) * 0x165667b1u);
    h = (h ^ (h >> 15u)) * 0x85ebca6bu;
    h = (h ^ (h >> 13u)) * 0xc2b2ae35u;
    return f32((h ^ (h >> 16u)) & 0xffffffu) / 16777215.0;
}

fn wave(p: vec2f) -> f32 {
    let i = vec2i(floor(p));
    let f = p - floor(p);
    let t = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = mix(chance(i), chance(i + vec2i(1, 0)), t.x);
    let b = mix(chance(i + vec2i(0, 1)), chance(i + vec2i(1, 1)), t.x);
    return mix(a, b, t.y);
}

// Waves of several sizes on top of each other, each turned against the last.
fn billows(at: vec2f, times: i32) -> f32 {
    var p = at;
    var sum = 0.0;
    var part = 0.5;
    var all = 0.0;
    for (var n = 0; n < times; n++) {
        sum += wave(p) * part;
        all += part;
        part *= 0.5;
        p = vec2f(p.x * 1.62 - p.y * 1.18, p.x * 1.18 + p.y * 1.62) + 17.3;
    }
    return clamp((sum / all - 0.5) * 1.9 + 0.5, 0.0, 1.0);
}

// How thick mist is, `t` of the way from where it is whole to where nothing is
// left of it. It belongs to the place on the screen, so no two edges are alike,
// and whatever the wind does, it ends before its rectangle does.
fn mist(p: vec2f, t: f32, size: f32) -> f32 {
    if t <= 0.0 {
        return 1.0;
    }
    let q = p / size;
    let wind = g.time * vec2f(0.035, 0.012);
    let bend = vec2f(wave(q * 1.7 + wind), wave(q * 1.7 + 41.0 - wind)) - 0.5;
    let n = billows(q + bend * 0.6 + wind, 3);
    let near = 0.3 * n;
    // the eye sees thin mist as thicker than it is
    return pow(1.0 - smoothstep(near, near + 0.7, t), 2.6);
}

@fragment
fn fs(v: Out) -> @location(0) vec4f {
    let texel = textureSample(tex, smp, v.uv);
    let kind = v.kind & 15u;
    var c: vec4f;
    if kind == 2u {
        // light letters on dark look bolder than dark ones on light
        var f = v.fill;
        if v.form.y > 0.0 {
            // metal: three colours over the height of a line
            let t = clamp(v.more.y, 0.0, 1.0);
            f = select(mix(v.fill2, v.rim, (t - v.form.y) / (1.0 - v.form.y)), mix(v.fill, v.fill2, t / v.form.y), t < v.form.y);
        }
        let light = dot(f.rgb, vec3f(0.3, 0.6, 0.1));
        let a = pow(texel.a, mix(0.68, 1.05, light)) * f.a;
        c = vec4f(linear(f.rgb) * a, a);
    } else if kind == 5u {
        let step = v.form.x * 0.7071 / vec2f(textureDimensions(tex));
        let beside = textureSampleLevel(tex, smp, v.uv - step, 0.0).a;
        let a = select(texel.a * (1.0 - beside), (1.0 - texel.a) * beside, v.form.y > 0.0) * v.fill.a;
        c = vec4f(linear(v.fill.rgb) * a, a);
    } else if kind == 3u {
        let a = v.at.xy + vec2f(0.0, v.form.y * v.at.w);
        let ab = vec2f(v.at.z, (1.0 - 2.0 * v.form.y) * v.at.w);
        let on = clamp(dot(v.p - a, ab) / max(dot(ab, ab), 0.0001), 0.0, 1.0);
        let inside = clamp(v.form.x + 0.5 - length(v.p - a - on * ab), 0.0, 1.0) * v.fill.a;
        c = vec4f(linear(v.fill.rgb) * inside, inside);
    } else if kind == 4u {
        let t = edge(v.p, v.at, v.form.x) / max(v.form.z, 1.0);
        let a = mist(v.p, t, max(v.form.y, 1.0)) * v.fill.a;
        c = vec4f(linear(v.fill.rgb) * a, a);
    } else {
        let d = edge(v.p, v.at, v.form.x);
        let inside = select(clamp(0.5 - d, 0.0, 1.0), smoothstep(v.form.z, -v.form.z, d), v.form.z > 0.0);
        if kind == 1u {
            c = texel * vec4f(linear(v.fill.rgb) * v.fill.a, v.fill.a) * inside;
        } else {
            let t = clamp((v.p.y - v.at.y) / max(v.at.w, 1.0), 0.0, 1.0);
            let f = mix(v.fill, v.fill2, t);
            c = vec4f(linear(f.rgb) * f.a, f.a);
            if v.form.y > 0.0 {
                let on = clamp(d + v.form.y + 0.5, 0.0, 1.0) * v.rim.a;
                c = c * (1.0 - on) + vec4f(linear(v.rim.rgb) * on, on);
            }
            c *= inside;
        }
    }
    if (v.kind & JOINT) != 0u {
        c *= clamp(v.more.x, 0.0, 1.0) * clamp(v.more.y, 0.0, 1.0);
    }
    if (v.kind & DUSK) != 0u {
        let far = v.more * 2.0 - 1.0;
        let near = 1.0 - far * far * far * far;
        // (as an sRGB value that gets so much less: near enough for what is dark)
        c = vec4f(c.rgb * pow(1.0 - v.form.y * (1.0 - near.x * near.y), 1.9), c.a);
    }
    c *= clamp(0.5 - edge(v.p, v.clip, v.form.w), 0.0, 1.0);
    if g.srgb < 0.5 && c.a > 0.0 {
        c = vec4f(encoded(c.rgb / c.a) * c.a, c.a);
    }
    if (v.kind & BEHIND) != 0u {
        let near = encoded(textureSampleLevel(nearness, nearness_smp, v.more, 0.0).rgb).r;
        c *= clamp((v.form.y - near) * 90.0 + 1.0, 0.0, 1.0);
    }
    if (v.kind & LIGHT) != 0u {
        c.a = 0.0;
    }
    return c;
}

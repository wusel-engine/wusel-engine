// SPDX-License-Identifier: GPL-3.0-or-later

// What everything that is drawn shares: the frame, noise, clouds, light and shadow.

// How much care is taken with it all; `care.rs` writes here what is so on a slow card.
// Does anything throw shadows? Otherwise the sun is never painted
const SHADES = true;
// Have shadows soft edges?
const SOFT = true;
// Is there a second picture of the sun, for what is far away?
const WIDE = true;
// Has water all of its waves, strokes of light and the sky in it?
const WAVES = true;
// Are there clouds with small tatters, whose shadows go over the land?
const CLOUDS = true;
// What is less solid than this is not there
const EDGE = 0.0;

struct Frame {
    matrix: mat4x4f,
    // From the world to the pictures of the sun, the fine one first
    shade: array<mat4x4f, 2>,
    // Place of the viewer (w 1) or the direction to them (w 0)
    eye: vec4f,
    // Direction to the sun; w: where the haze begins
    to: vec4f,
    // w: where nothing but haze is seen
    sun: vec4f,
    // w: size of a pixel of the fine picture of the sun in the world
    sky: vec4f,
    // w: the same of the coarse one
    ground: vec4f,
    // w: size of a pixel in those pictures
    haze: vec4f,
    // Where the middle of the picture looks; what comes to that at its right and its upper
    // edge. First w: seconds that have passed; second: how many clouds there are; third: nearer than
    // this leaves and wood begin to vanish
    rays: array<vec4f, 3>,
    // How to find a place in `mist`: columns and rows in a unit, by how many columns the map goes on
    // further to the right below its last row, and whether it goes on at all. All 0: nothing is hidden
    mist: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var shades: texture_depth_2d_array;
@group(0) @binding(2) var shade_sampler: sampler_comparison;
// See `noise.rs`
@group(0) @binding(3) var noise: texture_2d<f32>;
@group(0) @binding(4) var noise_sampler: sampler;
// See `mist.rs`
@group(0) @binding(5) var mist: texture_2d<f32>;

fn dice(p: vec2i) -> u32 {
    var n = bitcast<u32>(p.x) * 73856093u ^ bitcast<u32>(p.y) * 19349663u;
    n = (n ^ (n >> 15u)) * 0x2c1b3c6du;
    n = (n ^ (n >> 12u)) * 0x297a2d39u;
    return n ^ (n >> 15u);
}

// (to multiply is faster than `pow`)
fn to_fourth(x: f32) -> f32 {
    return x * x * (x * x);
}

fn to_fifth(x: f32) -> f32 {
    return x * x * (x * x) * x;
}

// Soft hills from 0 to 1, about one on each unit; y and z: how they rise. `size`: so many of them
// (the logarithm of it, to 2) lie below a pixel; those too small to be seen become a plain.
fn hills_of(p: vec2f, size: f32) -> vec3f {
    let n = textureSampleLevel(noise, noise_sampler, p / 64.0, size + 4.0).xyz;
    return vec3f(n.x, n.yz * 4.0 - 2.0);
}

fn hills(p: vec2f) -> vec3f {
    return hills_of(p, -4.0);
}

// Part of the sky that clouds cover, seen from far below; with so many sizes of tatters
fn clouds(at: vec2f, sizes: i32) -> f32 {
    var p = at + frame.rays[0].w * vec2f(0.006, 0.002);
    // Torn by the wind
    p += 0.35 * vec2f(hills(p * 1.9).x, hills(p.yx * 2.1 + 7.0).x);
    var sum = 0.0;
    var much = 0.46;
    for (var i = 0; i < sizes; i++) {
        sum += much * hills(p).x;
        p = mat2x2f(1.6, 1.2, -1.2, 1.6) * p + 3.7;
        much *= 0.54;
    }
    // (the rest is as it is in the middle)
    sum += 0.5 * (much - 0.0061) / 0.46;
    return smoothstep(0.6, 1.0, sum + 0.42 * frame.rays[1].w);
}

// The sky that way, without the sun itself
fn heaven(way: vec3f, sizes: i32) -> vec3f {
    let up = saturate(way.y);
    var c = mix(frame.haze.rgb, frame.sky.rgb, sqrt(up));
    if way.y > 0.02 && frame.rays[1].w > 0.0 {
        let cover = clouds(way.xz / (way.y + 0.12) * 1.9, sizes);
        let white = frame.sun.rgb * 0.62 + frame.sky.rgb * 0.55;
        let shaded = mix(white, white * vec3f(0.66, 0.74, 0.88), cover * cover);
        c = mix(c, shaded, cover * smoothstep(0.02, 0.22, way.y));
    }
    return c;
}

// How much of the sun the clouds let through to a place on the ground
fn between_clouds(world: vec3f) -> f32 {
    if !CLOUDS {
        return 1.0;
    }
    let p = world.xz * 0.011 + frame.rays[0].w * vec2f(0.02, 0.007);
    let cover = hills(p).x * 0.65 + hills(p * 2.3 + 9.0).x * 0.35;
    return 1.0 - 0.5 * smoothstep(0.58, 0.8, cover + 0.2 * frame.rays[1].w) * step(0.001, frame.rays[1].w);
}

// How much of the sun comes there, from 0 to 1
fn sunlight(world: vec3f, normal: vec3f) -> f32 {
    return between_clouds(world) * unshaded(world, normal);
}

// How much of it nothing in the world is in the way of
fn unshaded(world: vec3f, normal: vec3f) -> f32 {
    let at = suns_see(world, normal);
    return unshaded_at(at.fine, at.coarse);
}

struct Suns {
    fine: vec3f,
    coarse: vec3f,
}

// Where it is on both pictures of the sun
fn suns_see(world: vec3f, normal: vec3f) -> Suns {
    // A little off the surface, or it would lie in its own shade
    return Suns(
        (frame.shade[0] * vec4f(world + normal * frame.sky.w * 1.5, 1.0)).xyz,
        (frame.shade[1] * vec4f(world + normal * frame.ground.w * 1.5, 1.0)).xyz,
    );
}

fn unshaded_at(fine: vec3f, coarse: vec3f) -> f32 {
    if !SHADES {
        return 1.0;
    }
    let is_fine = !WIDE || max(abs(fine.x), abs(fine.y)) < 0.98;
    let at = select(coarse, fine, is_fine);
    let out = max(abs(at.x), abs(at.y));
    if out >= 0.98 || at.z >= 1.0 {
        return 1.0;
    }
    let uv = vec2f(at.x, -at.y) * 0.5 + 0.5;
    let layer = select(1, 0, is_fine);
    // The last picture ends somewhere: not with an edge
    let ends = select(smoothstep(0.85, 0.98, out), 0.0, is_fine && WIDE);
    if !SOFT {
        return mix(textureSampleCompareLevel(shades, shade_sampler, uv, layer, at.z), 1.0, ends);
    }
    let a = frame.haze.w * 0.75;
    let sum = textureSampleCompareLevel(shades, shade_sampler, uv + vec2f(-a, -a), layer, at.z)
        + textureSampleCompareLevel(shades, shade_sampler, uv + vec2f(a, -a), layer, at.z)
        + textureSampleCompareLevel(shades, shade_sampler, uv + vec2f(-a, a), layer, at.z)
        + textureSampleCompareLevel(shades, shade_sampler, uv + vec2f(a, a), layer, at.z);
    return mix(sum / 4.0, 1.0, ends);
}

// What comes from there: the haze at the horizon, the sky above it, the ground below
fn around(way: vec3f) -> vec3f {
    let above = mix(frame.haze.rgb, frame.sky.rgb, sqrt(saturate(way.y)));
    return mix(above, frame.ground.rgb, saturate(-way.y * 4.0));
}

// Light as the picture keeps it until it is finished: `paint.wgsl` makes the colours of the screen
// (finer steps where it is dark; more than this is the same white)
const MOST_LIGHT = 2.5;

fn kept_light(light: vec3f) -> vec3f {
    return sqrt(saturate(light / MOST_LIGHT));
}

// What a surface is made of
struct Stuff {
    // With its bumps
    normal: vec3f,
    colour: vec3f,
    rough: f32,
    metal: f32,
    // Part of the sky it sees
    open: f32,
    // Part of the light that goes through, as with leaves
    through: f32,
    // Part of the sun that comes there
    sunny: f32,
}

// Its light for the viewer, without the haze between
fn lit(world: vec3f, s: Stuff) -> vec3f {
    let all = shine(world, s);
    return all.matt * s.colour * (1.0 - s.metal) + all.mirror;
}

struct Shine {
    // What goes into the surface and comes out in its colour
    matt: vec3f,
    // What it throws back at once
    mirror: vec3f,
}

fn shine(world: vec3f, s: Stuff) -> Shine {
    let to_eye = normalize(frame.eye.xyz - world * frame.eye.w);
    let to_sun = frame.to.xyz;
    let half = normalize(to_eye + to_sun);
    let facing = max(dot(s.normal, to_eye), 0.0);
    let rough = clamp(s.rough, 0.05, 1.0);
    // So much is thrown back at once, as by a mirror; metal does it in its colour
    let mirror = mix(vec3f(0.04), s.colour, s.metal);

    let height = max(dot(s.normal, to_sun), 0.0);
    let a2 = to_fourth(rough);
    let near = max(dot(s.normal, half), 0.0);
    let spread = near * near * (a2 - 1.0) + 1.0;
    let hidden = mix(2.0 * height * facing, height + facing, rough) * 2.0 + 0.001;
    let flash = mirror + (1.0 - mirror) * to_fifth(1.0 - max(dot(half, to_eye), 0.0));
    let sun = s.sunny * frame.sun.rgb;
    var matt = sun * height;
    let glint = sun * height * flash * a2 / (spread * spread * hidden);
    if s.through > 0.0 {
        // Brighter and yellower against the sun
        let behind = max(-dot(s.normal, to_sun), 0.0) * 0.6;
        let against = to_fourth(max(-dot(to_eye, to_sun), 0.0)) * 0.7;
        matt += sun * s.through * (behind + against) * vec3f(1.25, 1.15, 0.5);
    }

    var sky = mix(frame.ground.rgb, frame.sky.rgb * 1.1, s.normal.y * 0.5 + 0.5);
    // Between leaves there is light from other leaves
    sky += s.through * frame.sun.rgb * vec3f(0.05, 0.07, 0.02);
    // (leaves turned away from the eye by their crown's directions are no mirrors)
    let gloss = mirror + (1.0 - mirror) * (1.0 - rough) * (1.0 - rough) * to_fifth(1.0 - facing) * select(1.0, 0.0, s.through > 0.0);
    let back = around(reflect(-to_eye, s.normal)) * gloss * (1.0 - 0.6 * rough);
    return Shine(matt + s.open * sky, glint + s.open * back);
}

// How much of what is there the air between hides
fn hidden(world: vec3f) -> f32 {
    return smoothstep(frame.to.w, frame.sun.w, distance(world, frame.eye.xyz) * frame.eye.w);
}

// How much of the light of a place the player is shown: all of it where they see what happens,
// little where they have only been, and none where they have not
fn known(at: vec2f) -> f32 {
    if frame.mist.x == 0.0 {
        return 1.0;
    }
    let size = vec2f(textureDimensions(mist)) - vec2f(0.0, 1.0);
    let row = at.y * frame.mist.y;
    var spot = vec2f(at.x * frame.mist.x + row * 0.5, row);
    if frame.mist.w > 0.0 {
        let times = floor(row / size.y);
        spot -= times * vec2f(frame.mist.z, size.y);
    } else {
        spot = clamp(spot, vec2f(0.0), size - 1.0);
    }
    let much = textureSampleLevel(mist, noise_sampler, (spot + 0.5) / (size + vec2f(0.0, 1.0)), 0.0).r;
    return much * much;
}

// Land that the player does not know is black from above. For somebody who stands there it would be a black wall
// all around: it is lost in haze for them, and so it is in the distance for somebody who looks ahead from
// above. From how flat a place is seen, 0 to 1
fn low(world: vec3f) -> f32 {
    let way = frame.eye.xyz - world;
    return (1.0 - smoothstep(0.1, 0.46, way.y / max(length(way), 0.001))) * frame.eye.w;
}

// What comes to the viewer of the light of a place, and how much of the haze between
fn between(hidden: f32, known: f32, low: f32) -> vec2f {
    return vec2f((1.0 - hidden) * known, max(hidden, saturate(1.0 - known * 8.0) * low));
}

fn air(world: vec3f) -> vec2f {
    return between(hidden(world), known(world.xz), low(world));
}

fn hazy(light: vec3f, air: vec2f) -> vec3f {
    return light * air.x + frame.haze.rgb * air.y;
}

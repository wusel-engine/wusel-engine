// SPDX-License-Identifier: GPL-3.0-or-later

// The land as a net of numbers and the pictures of its kinds of ground, for everything that is
// drawn of it. Places on it are told in columns and rows of the game's fields: a "spot".

const LAYERS: i32 = 12;
const STEPPE: i32 = 1;
const ROCK: i32 = 5;
const SNOW: i32 = 6;
const LAVA: i32 = 7;
const PATH: i32 = 9;
const WOOD: i32 = 10;
const CLIFF: i32 = 11;

// Every kind of ground has two pictures: a painted one, which says how it looks from where one sees
// a village, and a fine one with bumps, which begins to matter when one stands on it.
struct Look {
    // Of each: how often the fine picture comes on a unit, how strong its bumps are, how bright it
    // is in the middle, and whether it may lie flat on a slope
    layers: array<vec4f, 12>,
    // How often the painted one comes on a unit to the east and to the south, how much of the
    // fine one is seen
    paint: array<vec4f, 12>,
    // How high grass grows, where it begins to be thinner, where there is none; a finger's width
    grass: vec4f,
    // Colour of deep water; w: how clear it is
    water: vec4f,
    // And where one sees its bed; w: units of the world for one of the fourth game
    shallow: vec4f,
    // Units from column to column and from row to row; columns and rows of the map
    grid: vec4f,
    // Corners of the net for a field; 1 if the map goes round, and columns one is further right
    // after going round it from top to bottom; dots of the picture of the roads for a field
    net: vec4f,
    // x: how much the water glitters and foams; z: fields between two corners that waves lift, as `lattice` in `land.rs`
    more: vec4f,
}

@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var pictures: sampler;
// Colours; alpha: height
@group(1) @binding(2) var colours: texture_2d_array<f32>;
// Slope to the right and up, roughness, openness
@group(1) @binding(3) var bumps: texture_2d_array<f32>;
@group(1) @binding(4) var painted: texture_2d_array<f32>;
// Where roads and yards are
@group(1) @binding(5) var roads: texture_2d<f32>;
// Of each corner of the net: height of the ground and of the water
@group(1) @binding(6) var heights: texture_2d<f32>;
// Where the ground looks, to the east and to the south; how much a river; how open
@group(1) @binding(7) var faces: texture_2d<f32>;
// How much of each kind of ground, last: how much below trees
@group(1) @binding(8) var mixes: texture_2d_array<f32>;
// How deep the water is, less than 0 where there is none; how much a river
@group(1) @binding(9) var depths: texture_2d<f32>;

// The spot on the map itself that a spot beyond its edge shows
fn home(spot: vec2f) -> vec2f {
    let rounds = floor(spot.y / look.grid.w);
    let around = spot - rounds * vec2f(look.net.z, look.grid.w);
    return select(clamp(spot, vec2f(0.0), look.grid.zw), around, look.net.y > 0.0);
}

fn corner(at: vec2i) -> vec2f {
    let size = vec2i(textureDimensions(heights));
    return textureLoad(heights, vec2i((at.x + size.x) % size.x, min(at.y, size.y - 1)), 0).xy;
}

// Heights of ground and water: every four corners are two triangles
fn stands(spot: vec2f) -> vec2f {
    let at = home(spot) * look.net.x;
    let i = vec2i(floor(at));
    let f = at - floor(at);
    let below = f.y > f.x;
    let third = corner(i + select(vec2i(1, 0), vec2i(0, 1), below));
    let most = max(f.x, f.y);
    let least = min(f.x, f.y);
    return corner(i) * (1.0 - most) + third * (most - least) + corner(i + 1) * least;
}

// Where the net's other numbers for it are on their pictures
fn on_net(spot: vec2f) -> vec2f {
    return (home(spot) * look.net.x + 0.5) / vec2f(textureDimensions(faces));
}

// Its place in the world, as seen from above
fn place_of(spot: vec2f) -> vec2f {
    return vec2f(spot.x - 0.5 * spot.y, spot.y) * look.grid.xy;
}

// A picture without its repetitions: on a grid of triangles each corner has its own piece of it.
// After "Practical Real-Time Hex-Tiling" by Morten S. Mikkelsen, JCGT 11/2 (2022), and its demo
// https://github.com/mmikk/hextile-demo, (c) 2022 mmikk, MIT licence.
struct Corners {
    shift: array<vec2f, 3>,
    much: vec3f,
}

fn corners(uv: vec2f) -> Corners {
    let skewed = mat2x2f(1.0, 0.0, -0.57735027, 1.15470054) * (uv * 1.6);
    let base = vec2i(floor(skewed));
    let part = fract(skewed);
    let last = 1.0 - part.x - part.y;
    let s = step(0.0, -last);
    let k = 2.0 * s - 1.0;
    var much = pow(max(vec3f(-last * k, s - part.y * k, s - part.x * k), vec3f(0.0)), vec3f(9.0));
    much /= much.x + much.y + much.z;
    let si = i32(s);
    let at = array<vec2i, 3>(base + si, base + vec2i(si, 1 - si), base + vec2i(1 - si, si));
    var out: Corners;
    for (var i = 0; i < 3; i++) {
        let n = dice(at[i]);
        out.shift[i] = vec2f(f32(n >> 8u & 0xfffu), f32(n >> 20u)) / 4095.0;
    }
    out.much = much;
    return out;
}

// Meadows are not everywhere the same green: straw in the sun, deep green in the hollows. `size`: of
// a pixel, as for hills
fn tone(at: vec2f, size: f32) -> vec3f {
    let q = at / look.shallow.w;
    let wide = hills_of(q / vec2f(13.0, 9.0), size - 3.2).x * 0.5 + hills_of(q / vec2f(41.0, 33.0) + 5.0, size - 5.0).x * 0.3
        + hills_of(q / vec2f(4.1, 2.6) + 9.0, size - 1.4).x * 0.2;
    let deep = mix(vec3f(0.86, 0.95, 0.9), vec3f(1.0), smoothstep(0.24, 0.46, wide));
    return deep * mix(vec3f(1.03, 1.0, 1.0), vec3f(1.28, 1.12, 1.08), smoothstep(0.5, 0.74, wide));
}

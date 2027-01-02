// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later
//
// The land. One instance is one node of the visible part of the map, and its triangles are made
// from the texture `nodes`; of the seams and roads each is one, from a list of those there are.

struct Frame {
    // Land pixels in the middle of the picture, and from there to clip space.
    center: vec2<f32>,
    scale: vec2<f32>,
    // First visible node (may lie beyond the map), and how many per row.
    first: vec2<i32>,
    columns: i32,
    // Which palette or picture is due.
    step: i32,
    map: vec2<i32>,
    // Picture pixels per land pixel.
    zoom: f32,
    // 1: blend the pixels of enlarged textures.
    smooth_: u32,
    // 1: the target converts to sRGB by itself.
    srgb: u32,
    // 0: `colors` is the picture; 1: `indexes`, `lit` has a row for each brightness;
    // 2: `indexes`, with light by multiplying; 3: `colors` with a layer for each brightness, and
    // for that of level land one for each step behind them.
    indexed: u32,
    road_scale: f32,
    // 1: nothing beyond the edges, and those to the left and right lean.
    leaning: u32,
    // Land pixels from node to node.
    cell: vec2<i32>,
    // The lower edge meets the upper one so many nodes further east.
    shift: i32,
    // Counts up 16 times a round for the waves.
    wave: i32,
    // 1: the land fades out where nobody has been. 0: as in the original game, triangles with
    // an unknown corner are dark, and those with nothing else have one colour.
    soft_fog: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
}

// How much of its light a triangle with an unknown corner keeps, as in the original.
const TWILIGHT: f32 = 0.25;
// What level land has.
const LEVEL_LIGHT: f32 = 64.0;
// Where nobody has been.
const UNKNOWN: vec3<f32> = vec3(0.0, 24.0, 32.0) / 255.0;

struct Terrain {
    // Texture corners of the two triangles: tip, left, right.
    upright_a: vec4<f32>,
    upright_b_down_a: vec4<f32>,
    down_b: vec4<f32>,
    edge: vec4<f32>,
    // Texture's area: x, y, width, height.
    area: vec4<f32>,
    // Texture pixels per land pixel; 0: the texture is laid by triangles.
    repeat: vec4<f32>,
    // The terrains its edge is drawn over, one bit each; then 1 if slopes do
    // not change its light.
    kind: vec4<u32>,
}

struct Tables {
    terrains: array<Terrain, 64>,
    roads: array<vec4<f32>, 4>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> tables: Tables;
// Two texels per node: height, light, fog, roads; the two terrains and how far the node is
// lifted, in 16ths of a land pixel.
@group(0) @binding(2) var nodes: texture_2d<u32>;
// The texture picture: palette numbers, each with those to the right, below, and right below, so
// that four need one look; or colours with a layer per step or brightness.
@group(0) @binding(3) var indexes: texture_2d<u32>;
@group(0) @binding(4) var colors: texture_2d_array<f32>;
// The colour of each number (0: none). Row: brightness, layer: step.
@group(0) @binding(5) var lit_colors: texture_2d_array<f32>;
@group(0) @binding(6) var between: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    // Brightness 0-128 and visibility 0-1.
    @location(1) light: vec2<f32>,
    // The part of the picture that may be shown.
    @location(2) @interpolate(flat) area: vec4<f32>,
    // 1: the area is repeated.
    @location(3) @interpolate(flat) repeat: u32,
    // Its first and its last pixel.
    @location(4) @interpolate(flat) bounds: vec4<f32>,
}

fn bounds_of(area: vec4<f32>) -> vec4<f32> {
    return vec4(floor(area.xy), ceil(area.xy + area.zw) - 1.0);
}

// The node on the map for one beyond its edges. (Whole numbers are slow to divide on the graphics
// cards of phones; the half keeps the quotient away from the next one.)
fn wrap(node: vec2<i32>) -> vec2<i32> {
    let map = vec2<f32>(frame.map);
    let down = i32(floor((f32(node.y) + 0.5) / map.y));
    let x = node.x + down * frame.shift;
    let across = i32(floor((f32(x) + 0.5) / map.x));
    return vec2(x - across * frame.map.x, node.y - down * frame.map.y);
}

fn info(node: vec2<i32>) -> vec4<u32> {
    let n = wrap(node);
    return textureLoad(nodes, vec2(n.x * 2, n.y), 0);
}

fn terrains(node: vec2<i32>) -> vec2<u32> {
    let n = wrap(node);
    return textureLoad(nodes, vec2(n.x * 2 + 1, n.y), 0).xy & vec2(63u);
}

fn node_of(number: u32) -> vec2<i32> {
    let row = i32((f32(number) + 0.5) / f32(frame.columns));
    return frame.first + vec2(i32(number) - row * frame.columns, row);
}

fn odd(node: vec2<i32>) -> i32 {
    return node.y & 1;
}
fn east(n: vec2<i32>) -> vec2<i32> { return n + vec2(1, 0); }
fn south_east(n: vec2<i32>) -> vec2<i32> { return n + vec2(odd(n), 1); }
fn south_west(n: vec2<i32>) -> vec2<i32> { return n + vec2(odd(n) - 1, 1); }

fn flat_place(n: vec2<i32>) -> vec2<f32> {
    return vec2<f32>(f32(n.x * frame.cell.x + odd(n) * frame.cell.x / 2), f32(n.y * frame.cell.y));
}

struct Corner {
    at: vec2<f32>,
    light: vec2<f32>,
}

fn corner(n: vec2<i32>) -> Corner {
    var c: Corner;
    let w = wrap(n);
    let i = textureLoad(nodes, vec2(w.x * 2, w.y), 0);
    let lift = textureLoad(nodes, vec2(w.x * 2 + 1, w.y), 0).zw;
    c.at = flat_place(n) - vec2(0.0, f32(lift.x + lift.y * 256u) / 16.0);
    c.light = vec2(f32(i.y), f32(i.z) * 0.5);
    return c;
}

// The light at a corner of a triangle, seen by one who may not know all of its corners.
// Less than 0: knows none.
fn seen(light: vec2<f32>, corners: array<vec2<i32>, 3>) -> vec2<f32> {
    if frame.soft_fog == 1u {
        return light;
    }
    let known = min(info(corners[0]).z, 1u) + min(info(corners[1]).z, 1u) + min(info(corners[2]).z, 1u);
    if known == 0u {
        return vec2(0.0, -1.0);
    }
    if known < 3u {
        return vec2(light.x * TWILIGHT, 1.0);
    }
    return light;
}

fn clip(at: vec2<f32>) -> vec4<f32> {
    return vec4((at - frame.center) * frame.scale, 0.0, 1.0);
}

// Something that is not there.
fn nothing() -> Out {
    var o: Out;
    o.position = vec4(-9.0, -9.0, 0.0, 1.0);
    return o;
}

@vertex
fn land(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Out {
    let node = node_of(instance);
    let upside_down = vertex >= 3u;
    let which = vertex % 3u;
    var corners = array(node, south_west(node), south_east(node));
    if upside_down {
        corners = array(south_east(node), node, east(node));
    }
    let n = corners[which];
    let c = corner(n);
    let kinds = terrains(node);
    let t = tables.terrains[select(kinds.x, kinds.y, upside_down)];
    var o: Out;
    o.position = clip(c.at);
    o.light = seen(vec2(select(c.light.x, LEVEL_LIGHT, t.kind.z == 1u), c.light.y), corners);
    o.area = t.area;
    o.bounds = bounds_of(t.area);
    if t.repeat.x > 0.0 {
        o.repeat = 1u;
        o.texel = flat_place(n) * t.repeat.xy;
    } else {
        o.repeat = 0u;
        var texels = array(t.upright_a.xy, t.upright_a.zw, t.upright_b_down_a.xy);
        if upside_down {
            texels = array(t.upright_b_down_a.zw, t.down_b.xy, t.down_b.zw);
        }
        o.texel = texels[which];
    }
    return o;
}

// The strip of `t` is drawn over terrain `other`.
fn lies_over(t: Terrain, other: u32) -> bool {
    return ((t.kind[other / 32u] >> (other % 32u)) & 1u) == 1u;
}

// Three seams per node: to the south-east, and the two in the row below.
// `part`: three times the node's number, and which of its seams.
@vertex
fn edge(@builtin(vertex_index) vertex: u32, @location(0) part: u32) -> Out {
    let node = node_of(part / 3u);
    let seam = part % 3u;
    let se = south_east(node);
    let own = terrains(node);
    // The seam's ends, and the third corner of the triangle on either side.
    var a = node;
    var b = se;
    var third = array(south_west(node), east(node));
    var kinds = own;
    switch seam {
        case 0u: {}
        case 1u: {
            a = se;
            b = east(node);
            third = array(node, south_east(b));
            kinds = vec2(own.y, terrains(b).x);
        }
        default: {
            a = south_west(node);
            third = array(node, south_east(a));
            kinds = vec2(own.x, terrains(a).y);
        }
    }
    let t = array(tables.terrains[kinds.x], tables.terrains[kinds.y]);
    var over: u32;
    if lies_over(t[0], kinds.y) {
        over = 0u;
    } else if lies_over(t[1], kinds.x) {
        over = 1u;
    } else {
        return nothing();
    }
    let strip = t[over].edge;
    // The strips run around the triangle they cover, always the same way.
    let back = (seam == 0u) == (over == 0u);
    let ca = corner(a);
    let cb = corner(b);
    var o: Out;
    o.area = strip;
    o.bounds = bounds_of(strip);
    o.repeat = 0u;
    var at: vec2<f32>;
    switch vertex {
        case 0u: {
            at = ca.at;
            o.light = ca.light;
            o.texel = strip.xy + vec2(select(0.0, strip.z, back), 0.0);
        }
        case 1u: {
            at = cb.at;
            o.light = cb.light;
            o.texel = strip.xy + vec2(select(strip.z, 0.0, back), 0.0);
        }
        default: {
            let cc = corner(third[1u - over]);
            at = (ca.at + cb.at + cc.at) / 3.0;
            o.light = (ca.light + cb.light + cc.light) / 3.0;
            o.texel = strip.xy + vec2(strip.z * 0.5, strip.w);
        }
    }
    if t[over].kind.z == 1u {
        o.light.x = LEVEL_LIGHT;
    }
    o.light = seen(o.light, array(a, b, third[1u - over]));
    if o.light.y < 0.0 {
        return nothing();
    }
    if frame.zoom < 0.999 || frame.zoom > 1.001 {
        // Right at the seam, and a hair over the terrain it belongs to: whatever is beneath both
        // would show through the smallest gap. Away from the tip, so that two strips in one
        // triangle still meet in the same line.
        if vertex < 2u {
            at += (at - (ca.at + cb.at + corner(third[1u - over]).at) / 3.0) * 0.02;
        }
        o.position = clip(at);
    } else {
        // Where the original's rounding puts them; `back` ones grow upwards.
        o.position = clip(at + select(vec2(-0.5, 0.0), vec2(-1.0, 0.5), back));
    }
    return o;
}

// Three roads per node: to the east, south-east and south-west.
@vertex
fn road(@builtin(vertex_index) vertex: u32, @location(0) part: u32) -> Out {
    let node = node_of(part / 3u);
    let dir = part % 3u;
    let kinds = info(node).w;
    let kind = array(kinds % 5u, kinds / 5u % 5u, kinds / 25u)[dir];
    let column = node.x + (node.y + 1) / 2;
    let beyond = node.y < 0 || node.y >= frame.map.y || column < 0 || column >= frame.map.x;
    if kind == 0u || (frame.leaning == 1u && beyond) {
        return nothing();
    }
    let strip = tables.roads[kind - 1u];
    // On the way from the node: left start, right start, right end, left end.
    // The numbers were measured in a picture of the original.
    let which = array(0u, 1u, 2u, 2u, 3u, 0u)[vertex];
    var side = array(vec2(0.0, -2.66), vec2(0.0, 3.47), vec2(0.0, 3.47), vec2(0.0, -2.66));
    var to = east(node);
    if dir == 1u {
        side = array(vec2(1.6, -2.8), vec2(-3.7, 2.5), vec2(-2.0, 4.3), vec2(3.4, -1.1));
        to = south_east(node);
    } else if dir == 2u {
        side = array(vec2(2.9, 2.7), vec2(-2.4, -2.6), vec2(-4.1, -0.9), vec2(1.2, 4.4));
        to = south_west(node);
    }
    let at_end = which >= 2u;
    let c = corner(select(node, to, at_end));
    var o: Out;
    o.position = clip(c.at + side[which] * frame.road_scale);
    o.light = seen(c.light, array(node, to, to));
    if o.light.y < 0.0 {
        return nothing();
    }
    o.area = strip;
    o.bounds = bounds_of(strip);
    o.repeat = 0u;
    o.texel = strip.xy + strip.zw * vec2(f32(at_end), f32(which == 0u || which == 3u));
    return o;
}

// What stays the same for a whole picture or longer. Each combination has a pipeline of its own:
// with all of it in one, a tablet took three times as long for every pixel.
// As `frame.indexed`.
override INDEXED: u32 = 0u;
// Some textures are repeated.
override REPEATS: bool = true;
// Several pixels of a texture in one of the target.
override SMALLER: bool = false;
// As `frame.srgb`.
override SRGB: bool = false;
// Width and height of `colors`, and the brightnesses it has, for `INDEXED` 3.
override WIDTH: f32 = 256.0;
override HEIGHT: f32 = 256.0;
const BRIGHTNESSES: i32 = 129;

// The layer of `colors` for a brightness: only that of level land has colours that move.
fn layer_of(light: i32) -> i32 {
    return select(min(light, BRIGHTNESSES - 1), BRIGHTNESSES + frame.step, light == i32(LEVEL_LIGHT));
}

// The colour of a palette number.
fn shown(index: u32, light: i32, factor: f32) -> vec4<f32> {
    if INDEXED == 2u {
        let c = textureLoad(lit_colors, vec2(i32(index), 0), frame.step, 0);
        return vec4(min(c.rgb * factor, vec3(1.0)) * c.a, c.a);
    }
    return textureLoad(lit_colors, vec2(i32(index), light), frame.step, 0);
}

// One pixel of the picture, never from a neighbouring texture.
fn pick(at: vec2<f32>, in: Out, light: i32, factor: f32) -> vec4<f32> {
    var p = floor(at);
    if REPEATS && in.repeat == 1u {
        p = in.bounds.xy + (p - floor(p / in.area.zw) * in.area.zw);
    }
    let texel = vec2<i32>(clamp(p, in.bounds.xy, in.bounds.zw));
    if INDEXED == 3u {
        return textureLoad(colors, texel, layer_of(light), 0);
    }
    if INDEXED == 0u {
        let c = textureLoad(colors, texel, frame.step, 0);
        return vec4(min(c.rgb * factor, vec3(1.0)) * c.a, c.a);
    }
    return shown(textureLoad(indexes, texel, 0).x, light, factor);
}

// Four neighbours from `at` on, blended by `w`, as four times `pick`.
fn blend(at: vec2<f32>, w: vec2<f32>, in: Out, light: i32, factor: f32) -> vec4<f32> {
    if INDEXED == 3u && !REPEATS {
        // (the card blends them by itself)
        let to = clamp(at + w, in.bounds.xy + 0.5, in.bounds.zw + 0.5);
        return textureSampleLevel(colors, between, to / vec2(WIDTH, HEIGHT), layer_of(light), 0.0);
    }
    if INDEXED == 0u || INDEXED == 3u || REPEATS {
        return mix(
            mix(pick(at, in, light, factor), pick(at + vec2(1.0, 0.0), in, light, factor), w.x),
            mix(pick(at + vec2(0.0, 1.0), in, light, factor), pick(at + 1.0, in, light, factor), w.x),
            w.y,
        );
    }
    let p = floor(at);
    let here = clamp(p, in.bounds.xy, in.bounds.zw);
    let n = textureLoad(indexes, vec2<i32>(here), 0);
    // (at the edge of the area the last one goes on)
    let v = select(vec2(0.0), w, clamp(p + 1.0, in.bounds.xy, in.bounds.zw) > here);
    return mix(
        mix(shown(n.x, light, factor), shown(n.y, light, factor), v.x),
        mix(shown(n.z, light, factor), shown(n.w, light, factor), v.x),
        v.y,
    );
}

// From the values of pictures to light. As the usual formula: no value of a picture comes out as
// another one. (`pow` takes a tablet longer than all the rest of a pixel.)
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return c * (0.071287565 + c * (0.03982481 + c * (3.0246589 + c * (-5.5085583 + c * (5.2700582 - c * 1.899747)))));
}

@fragment
fn paint(in: Out) -> @location(0) vec4<f32> {
    let light = i32(clamp(in.light.x + 0.5, 0.0, 255.0));
    // Without a light table: the same factors on average.
    let s = in.light.x / 128.0;
    let factor = 0.5 + s * (1.1 - 0.2 * s);
    let dx = dpdx(in.texel);
    let dy = dpdy(in.texel);
    if in.light.y <= 0.0 {
        // Dark whatever the picture shows, or where nobody has been.
        return vec4(select(vec3(0.0), select(UNKNOWN, to_linear(UNKNOWN), SRGB), in.light.y < 0.0), 1.0);
    }
    var c: vec4<f32>;
    if SMALLER {
        // Several texture pixels in one pixel: take four of them.
        let x = dx * 0.25;
        let y = dy * 0.25;
        c = (pick(in.texel - x - y, in, light, factor)
            + pick(in.texel + x - y, in, light, factor)
            + pick(in.texel - x + y, in, light, factor)
            + pick(in.texel + x + y, in, light, factor)) * 0.25;
    } else {
        // Blend neighbours: all the way, or only where they meet; in the picture's own size not
        // at all.
        let p = in.texel - 0.5;
        let f = fract(p);
        var w = clamp((f - 0.5) / max(abs(dx) + abs(dy), vec2(0.001)) + 0.5, vec2(0.0), vec2(1.0));
        w = select(w, f, frame.smooth_ == 1u);
        w = select(step(vec2(0.5), f), w, frame.zoom > 1.001);
        c = blend(floor(p) + 0.5, w, in, light, factor);
    }
    // (nothing is written where there is nothing: `discard` would only take time)
    var rgb = c.rgb / max(c.a, 0.0001) * in.light.y;
    if SRGB {
        rgb = to_linear(rgb);
    }
    return vec4(rgb * c.a, c.a);
}

// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later
//
// The land. One instance is one node of the visible part of the map, and its triangles are made
// from the texture `nodes`; of the soft edges and roads each is one, from a list of those there are.

struct Frame {
    // Land pixels in the middle of the picture, and from there to clip space.
    center: vec2<f32>,
    scale: vec2<f32>,
    // First visible node (may lie beyond the map), and how many per row.
    first: vec2<i32>,
    columns: i32,
    // Milliseconds.
    time: u32,
    map: vec2<i32>,
    // 1: the target converts to sRGB by itself.
    srgb: u32,
    pad: u32,
}

struct Tables {
    // First picture, how many, layer of the soft edges, milliseconds for each.
    terrains: array<vec4<u32>, 512>,
    // By tribe: first picture and number for usual and busy roads; the same
    // for waterways.
    roads: array<vec4<u32>, 64>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> tables: Tables;
// Two texels per node: height, light, roads, tribe; the two terrains.
@group(0) @binding(2) var nodes: texture_2d<u32>;
@group(0) @binding(3) var terrain: texture_2d_array<f32>;
@group(0) @binding(4) var road: texture_2d_array<f32>;
@group(0) @binding(5) var mask: texture_2d_array<f32>;
@group(0) @binding(6) var repeated: sampler;
@group(0) @binding(7) var clamped: sampler;

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) fade: vec2<f32>,
    @location(2) light: f32,
    @location(3) @interpolate(flat) picture: u32,
}

// (Whole numbers are slow to divide on the graphics cards of phones; the half keeps the quotient
// away from the next one.)
fn wrap(p: vec2<i32>) -> vec2<i32> {
    return p - vec2<i32>(floor((vec2<f32>(p) + 0.5) / vec2<f32>(frame.map))) * frame.map;
}

fn texel(p: vec2<i32>, n: i32) -> vec4<u32> {
    let q = wrap(p);
    return textureLoad(nodes, vec2<i32>(q.x * 2 + n, q.y), 0);
}

fn flat_place(p: vec2<i32>) -> vec2<f32> {
    return vec2<f32>(f32(p.x * 64 + (p.y & 1) * 32), f32(p.y * 32));
}

struct Corner {
    place: vec2<f32>,
    uv: vec2<f32>,
    light: f32,
}

fn corner(p: vec2<i32>) -> Corner {
    let t = texel(p, 0);
    let flat_ = flat_place(p);
    return Corner(flat_ - vec2<f32>(0.0, f32(t.x) * 5.0), flat_ / 64.0, f32(t.y) / 255.0);
}

fn on_screen(place: vec2<f32>) -> vec4<f32> {
    return vec4<f32>((place - frame.center) * frame.scale, 0.0, 1.0);
}

fn node_of(number: u32) -> vec2<i32> {
    let row = i32((f32(number) + 0.5) / f32(frame.columns));
    return frame.first + vec2(i32(number) - row * frame.columns, row);
}

fn right(p: vec2<i32>) -> vec2<i32> { return p + vec2<i32>(1, 0); }
fn below_right(p: vec2<i32>) -> vec2<i32> { return p + vec2<i32>(p.y & 1, 1); }
fn below_left(p: vec2<i32>) -> vec2<i32> { return p + vec2<i32>((p.y & 1) - 1, 1); }
fn above_right(p: vec2<i32>) -> vec2<i32> { return p + vec2<i32>(p.y & 1, -1); }

// The right (0) or the lower (1) triangle of a node.
fn terrain_of(p: vec2<i32>, which: i32) -> u32 {
    let t = texel(p, 1);
    return select(t.x | (t.y << 8u), t.z | (t.w << 8u), which == 1);
}

fn picture_of(terrain_: u32) -> u32 {
    let t = tables.terrains[terrain_ & 511u];
    return t.x + (frame.time / max(t.w, 1u)) % max(t.y, 1u);
}

@vertex
fn land(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Out {
    let n = node_of(instance);
    let which = i32(vertex / 3u);
    var p = n;
    switch vertex {
        case 1u, 5u: { p = below_right(n); }
        case 2u: { p = right(n); }
        case 4u: { p = below_left(n); }
        default: {}
    }
    let c = corner(p);
    return Out(on_screen(c.place), c.uv, vec2<f32>(0.0, 1.0), c.light, picture_of(terrain_of(n, which)));
}

// A neighbour's ground creeps over the edge. `part`: six times the node's number, and which edge.
@vertex
fn edge(@builtin(vertex_index) vertex: u32, @location(0) part: u32) -> Out {
    let n = node_of(part / 6u);
    let side = part % 6u;
    let r = right(n);
    let br = below_right(n);
    let bl = below_left(n);
    let which = i32(side / 3u);
    // The first two lie on the edge.
    var corners: array<vec2<i32>, 3>;
    var from_ = n;
    switch side {
        case 0u: { corners = array(n, br, r); }
        case 1u: { corners = array(br, r, n); from_ = r; }
        case 2u: { corners = array(r, n, br); from_ = above_right(n); }
        case 3u: { corners = array(br, n, bl); }
        case 4u: { corners = array(bl, br, n); from_ = bl; }
        default: { corners = array(n, bl, br); from_ = n - vec2<i32>(1, 0); }
    }
    let other = terrain_of(from_, 1 - which);
    let c = corner(corners[vertex]);
    var fades = array<vec2<f32>, 3>(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 0.0), vec2<f32>(0.5, 1.0));
    return Out(on_screen(c.place), c.uv, fades[vertex], c.light, picture_of(other));
}

// `part`: three times the node's number, and which of its roads.
@vertex
fn roads(@builtin(vertex_index) vertex: u32, @location(0) part: u32) -> Out {
    let n = node_of(part / 3u);
    let dir = part % 3u;
    let t = texel(n, 0);
    let kind = (t.z >> (dir * 2u)) & 3u;
    var to = right(n);
    if dir == 1u { to = below_right(n); }
    if dir == 2u { to = below_left(n); }
    let a = corner(n);
    let b = corner(to);
    let way = b.place - a.place;
    let over = way * 0.1;
    let side = vec2<f32>(-way.y, way.x) / length(way) * 5.0;
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 1.0), vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0),
    );
    let uv = corners[vertex];
    let place = mix(a.place - over, b.place + over, uv.x) + side * (uv.y * 2.0 - 1.0);
    let set_ = tables.roads[(t.w * 2u + u32(kind == 3u)) & 63u];
    let pictures = select(set_.xy, set_.zw, kind == 2u);
    let at = wrap(n);
    let picture = pictures.x + (u32(at.x + at.y) + dir) % max(pictures.y, 1u);
    return Out(on_screen(place), uv, vec2<f32>(0.0, 1.0), mix(a.light, b.light, uv.x), picture);
}

// Light works on the stored values, as in the original.
fn finish(color: vec3<f32>, light: f32, alpha: f32) -> vec4<f32> {
    var c = color * light;
    if frame.srgb == 1u {
        c = select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
    }
    return vec4<f32>(c, alpha);
}

@fragment
fn paint_land(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(terrain, repeated, in.uv, in.picture);
    return finish(c.rgb, in.light, 1.0);
}

@fragment
fn paint_edge(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(terrain, repeated, in.uv, in.picture);
    let m = textureSample(mask, clamped, in.fade, 0u).r;
    return finish(c.rgb, in.light, 1.0 - m);
}

@fragment
fn paint_road(in: Out) -> @location(0) vec4<f32> {
    let c = textureSample(road, clamped, in.uv, in.picture);
    return finish(c.rgb, in.light, c.a);
}

// SPDX-License-Identifier: GPL-3.0-or-later
//
// The land of Settlers I. Its triangles have no even edges: each is one of 81 masks, chosen by
// its slopes, laid over one of eight shades of its ground. The masks reach a little over their
// neighbours, which is how grounds blend. One instance is one node, drawn from back to front;
// of the roads and waves each is one, from a list of those there are.

struct Frame {
    center: vec2<f32>,
    scale: vec2<f32>,
    first: vec2<i32>,
    columns: i32,
    step: i32,
    map: vec2<i32>,
    zoom: f32,
    smooth_: u32,
    srgb: u32,
    indexed: u32,
    road_scale: f32,
    leaning: u32,
    cell: vec2<i32>,
    shift: i32,
    wave: i32,
}

struct Tables {
    // Where each mask's top left corner lies from the point it hangs on, and its size.
    masks: array<vec4<i32>, 189>,
    // The same for the waves, all of one size.
    wave: vec4<i32>,
    // The size of a tile and how many there are in a row; the number of the first of two tiles
    // with the masks of the level triangles.
    tile: vec4<i32>,
    // For each mask of the land a triangle around all of it, in pixels from its top left corner.
    // The rectangle would be more than twice as large, and every pixel costs.
    around: array<vec4<f32>, 324>,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> tables: Tables;
@group(0) @binding(2) var nodes: texture_2d<u32>;
// Each mask with each of the grounds that it can lie on: the ground everywhere, transparent
// outside the mask, with one more pixel on all sides.
@group(0) @binding(3) var tiles: texture_2d<f32>;
// Column: mask, row: kind of ground. The number of the tile, 65535: none.
@group(0) @binding(4) var choice: texture_2d<u32>;
@group(0) @binding(5) var waves: texture_2d_array<f32>;

const UPRIGHT: i32 = 0;
const UPSIDE_DOWN: i32 = 81;
const ROADS: i32 = 162;
const LAST_WATER: u32 = 3u;

struct Out {
    @builtin(position) position: vec4<f32>,
    // Pixels from the picture's top left corner.
    @location(0) at: vec2<f32>,
    // Visibility 0-1.
    @location(1) fog: f32,
    // Where the tile is in its picture; and the size of the mask.
    @location(2) @interpolate(flat) tile: vec2<i32>,
    @location(3) @interpolate(flat) size: vec2<f32>,
    // The picture's top left corner on the land.
    @location(4) @interpolate(flat) corner: vec2<i32>,
}

struct Wave {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) fog: f32,
    // Which picture; and the tile with the mask that cuts it: -1 is none.
    @location(2) @interpolate(flat) which: i32,
    @location(3) @interpolate(flat) tile: vec2<i32>,
    // From the wave's corner to that of the mask that cuts it.
    @location(4) @interpolate(flat) cut: vec2<i32>,
    // The wave's corner on the land.
    @location(5) @interpolate(flat) corner: vec2<i32>,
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

struct Node {
    height: i32,
    fog: f32,
    roads: u32,
    // The ground of the upright triangle and of the one upside down.
    kinds: vec2<u32>,
}

fn info(node: vec2<i32>) -> Node {
    let n = wrap(node);
    let a = textureLoad(nodes, vec2(n.x * 2, n.y), 0);
    let b = textureLoad(nodes, vec2(n.x * 2 + 1, n.y), 0);
    return Node(i32(a.x), f32(a.z) * 0.5, a.w, b.xy & vec2(15u));
}

fn odd(node: vec2<i32>) -> i32 {
    return node.y & 1;
}

// In the order of the directions: east, south-east, south-west.
fn next(n: vec2<i32>, direction: i32) -> vec2<i32> {
    switch direction {
        case 0: { return n + vec2(1, 0); }
        case 1: { return n + vec2(odd(n), 1); }
        default: { return n + vec2(odd(n) - 1, 1); }
    }
}

fn node_of(number: u32) -> vec2<i32> {
    let row = i32((f32(number) + 0.5) / f32(frame.columns));
    return frame.first + vec2(i32(number) - row * frame.columns, row);
}

fn place(n: vec2<i32>, height: i32) -> vec2<i32> {
    return vec2(n.x * frame.cell.x + odd(n) * frame.cell.x / 2, n.y * frame.cell.y - height * 4);
}

fn nothing() -> Out {
    var o: Out;
    o.position = vec4(-9.0, -9.0, 0.0, 1.0);
    return o;
}

// A corner of the rectangle from `start`, with fog that is even over the triangle abc.
fn corner(vertex: u32, start: vec2<i32>, size: vec2<i32>) -> vec2<f32> {
    let which = array(vec2(0, 0), vec2(1, 0), vec2(0, 1), vec2(0, 1), vec2(1, 0), vec2(1, 1));
    return vec2<f32>(start + which[vertex % 6u] * size);
}

fn clip(at: vec2<f32>) -> vec4<f32> {
    return vec4((at - frame.center) * frame.scale, 0.0, 1.0);
}

// What is 'fog' at three points, at a fourth one in their plane.
fn even(p: vec2<f32>, at: array<vec2<i32>, 3>, fog: vec3<f32>) -> f32 {
    let a = vec2<f32>(at[0]);
    let u = vec2<f32>(at[1]) - a;
    let v = vec2<f32>(at[2]) - a;
    let q = p - a;
    let d = u.x * v.y - u.y * v.x;
    let s = (q.x * v.y - q.y * v.x) / d;
    let t = (u.x * q.y - u.y * q.x) / d;
    return fog.x + s * (fog.y - fog.x) + t * (fog.z - fog.x);
}

fn tile_of(mask: i32, kind: u32) -> i32 {
    let t = textureLoad(choice, vec2(mask, i32(kind)), 0).x;
    return select(i32(t), -1, t == 65535u);
}

// The top left pixel of a tile, within its border.
fn place_of(tile: i32) -> vec2<i32> {
    return vec2(tile % tables.tile.z, tile / tables.tile.z) * tables.tile.xy + 1;
}

// A corner of the triangle around a mask, a little further out: at least by as much as one pixel
// of the target looks around when it holds several of the picture.
fn around(mask: i32, vertex: u32) -> vec2<f32> {
    let ab = tables.around[mask * 2];
    let c = tables.around[mask * 2 + 1].xy;
    let sides = vec3(distance(ab.zw, c), distance(c, ab.xy), distance(ab.xy, ab.zw));
    let whole = max(sides.x + sides.y + sides.z, 0.001);
    let middle = (ab.xy * sides.x + ab.zw * sides.y + c * sides.z) / whole;
    let u = ab.zw - ab.xy;
    let v = c - ab.xy;
    let inside = max(abs(u.x * v.y - u.y * v.x) / whole, 0.001);
    let more = 0.02 + select(0.0, 0.36 / frame.zoom, frame.zoom < 0.999);
    let corner = array(ab.xy, ab.zw, c)[vertex];
    return middle + (corner - middle) * (1.0 + more / inside);
}

@vertex
fn land(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Out {
    let node = node_of(instance);
    let own = info(node);
    let down = vertex >= 3u;
    let tip = select(node, next(node, 1), down);
    let left = select(next(node, 2), node, down);
    let right = select(next(node, 1), next(node, 0), down);
    let t = info(tip);
    let l = info(left);
    let r = info(right);
    // Slopes of -4 to 4.
    var slope = vec2(t.height - l.height, t.height - r.height);
    if down {
        slope = -slope;
    }
    slope = clamp(slope, vec2(-4), vec2(4)) + 4;
    let mask = select(UPRIGHT, UPSIDE_DOWN, down) + slope.x + 9 * slope.y;
    let tile = tile_of(mask, select(own.kinds.x, own.kinds.y, down));
    if tile < 0 {
        return nothing();
    }
    let hangs = place(tip, t.height);
    let shape = tables.masks[mask];
    var o: Out;
    o.at = around(mask, vertex % 3u);
    let p = vec2<f32>(hangs + shape.xy) + o.at;
    o.position = clip(p);
    o.fog = even(p, array(hangs, place(left, l.height), place(right, r.height)), vec3(t.fog, l.fog, r.fog));
    o.tile = place_of(tile);
    o.size = vec2<f32>(shape.zw);
    o.corner = hangs + shape.xy;
    return o;
}

// Three roads per node: to the east, south-east and south-west.
// `part`: three times the node's number, and which of its roads.
@vertex
fn road(@builtin(vertex_index) vertex: u32, @location(0) part: u32) -> Out {
    let node = node_of(part / 3u);
    let own = info(node);
    let direction = i32(part % 3u);
    let kind = array(own.roads % 5u, own.roads / 5u % 5u, own.roads / 25u)[direction];
    if kind == 0u {
        return nothing();
    }
    let to = next(node, direction);
    let end = info(to);
    let slope = clamp(own.height - end.height, -4, 4) + 4;
    // The ground on both sides; the higher number counts.
    var sides = own.kinds;
    if direction == 0 {
        sides.x = info(node + vec2(odd(node), -1)).kinds.x;
    } else if direction == 2 {
        sides.y = info(node + vec2(-1, 0)).kinds.y;
    }
    var under = max(sides.x, sides.y);
    if kind == 3u {
        under = 0u;
    } else {
        under = max(under, LAST_WATER + 1u);
    }
    let mask = ROADS + 9 * direction + slope;
    let tile = tile_of(mask, under);
    if tile < 0 {
        return nothing();
    }
    let shape = tables.masks[mask];
    let p = corner(vertex, place(node, own.height) + shape.xy, shape.zw);
    let a = vec2<f32>(place(node, own.height));
    let b = vec2<f32>(place(to, end.height));
    var o: Out;
    o.position = clip(p);
    o.at = corner(vertex, vec2(0), shape.zw);
    o.fog = mix(own.fog, end.fog, clamp(dot(p - a, b - a) / dot(b - a, b - a), 0.0, 1.0));
    o.tile = place_of(tile);
    o.size = vec2<f32>(shape.zw);
    o.corner = place(node, own.height) + shape.xy;
    return o;
}

// Waves on the water, sixteen pictures one after another.
@vertex
fn wave(@builtin(vertex_index) vertex: u32, @location(0) part: u32) -> Wave {
    let node = node_of(part / 3u);
    let own = info(node);
    let wet = own.kinds <= vec2(LAST_WATER);
    let n = wrap(node);
    let start = place(node, own.height) + tables.wave.xy;
    let p = corner(vertex, start, tables.wave.zw);
    var o: Wave;
    o.position = clip(p);
    o.at = corner(vertex, vec2(0), tables.wave.zw);
    o.fog = own.fog;
    let number = (n.y * frame.map.x + (n.x + (n.y + 1) / 2) % frame.map.x) ^ 5;
    o.which = (number + frame.wave) & 15;
    o.corner = start;
    o.tile = vec2(-1);
    // On the shore only over the water's triangle, which is always level.
    if !wet.y {
        o.tile = place_of(tables.tile.w);
        o.cut = place(node, own.height) + tables.masks[UPRIGHT + 40].xy - start;
    } else if !wet.x {
        o.tile = place_of(tables.tile.w + 1);
        o.cut = place(next(node, 1), own.height) + tables.masks[UPSIDE_DOWN + 40].xy - start;
    }
    return o;
}

// From the values of pictures to light. As the usual formula: no value of a picture comes out as
// another one. (`pow` takes a tablet longer than all the rest of a pixel.)
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return c * (0.071287565 + c * (0.03982481 + c * (3.0246589 + c * (-5.5085583 + c * (5.2700582 - c * 1.899747)))));
}

// A pixel of a tile. Alpha is 1 within the mask, else 0.
fn pixel(tile: vec2<i32>, p: vec2<i32>) -> vec4<f32> {
    return textureLoad(tiles, tile + clamp(p, vec2(-1), tables.tile.xy - 2), 0);
}

fn painted(rgb: vec3<f32>, fog: f32) -> vec3<f32> {
    let c = rgb * clamp(fog, 0.0, 1.0);
    if frame.srgb == 1u {
        return to_linear(c);
    }
    return c;
}

// Where the middle of a pixel of the target is in a picture whose top left corner lies at `corner`.
// `at` says nearly the same, but not to all triangles: a graphics card moves their corners by up to a
// 256th of a pixel. Where a pixel of the land begins just there, each of two neighbours would take it
// for the other's, and a black point would be left. So it is reckoned from the pixel's number, which
// `at` tells for sure.
fn exact(at: vec2<f32>, corner: vec2<i32>) -> vec2<f32> {
    let half = vec2(1.0, -1.0) * frame.zoom / frame.scale;
    let start = vec2<f32>(corner);
    let number = floor((at + start - frame.center) * frame.zoom + half);
    return frame.center + (number + 0.5 - half) / frame.zoom + NUDGE - start;
}

// (Not between two pixels of the land.)
const NUDGE: f32 = 0.002;

@fragment
fn paint(in: Out) -> @location(0) vec4<f32> {
    let at = exact(in.at, in.corner);
    var sum = vec4(0.0);
    if frame.zoom < 0.999 {
        let dx = vec2(0.25 / frame.zoom, 0.0);
        let dy = dx.yx;
        if any(at < vec2(0.0)) || any(at >= in.size) {
            discard;
        }
        let a = pixel(in.tile, vec2<i32>(floor(at - dx - dy)));
        let b = pixel(in.tile, vec2<i32>(floor(at + dx - dy)));
        let c = pixel(in.tile, vec2<i32>(floor(at - dx + dy)));
        let d = pixel(in.tile, vec2<i32>(floor(at + dx + dy)));
        // Whole pixels only: nothing lies below that could shine through.
        sum = vec4(a.rgb * a.a + b.rgb * b.a + c.rgb * c.a + d.rgb * d.a, a.a + b.a + c.a + d.a);
    } else {
        sum = pixel(in.tile, vec2<i32>(floor(at)));
        if sum.a > 0.0 && frame.zoom > 1.001 {
            // Blend neighbours: all the way, or only where they meet, on one pixel of the target.
            let q = at - NUDGE - 0.5;
            let part = fract(q);
            let f = select(clamp((part - 0.5) * frame.zoom + 0.5, vec2(0.0), vec2(1.0)), part, frame.smooth_ == 1u);
            let o = vec2<i32>(floor(q));
            let c = mix(
                mix(pixel(in.tile, o), pixel(in.tile, o + vec2(1, 0)), f.x),
                mix(pixel(in.tile, o + vec2(0, 1)), pixel(in.tile, o + vec2(1, 1)), f.x),
                f.y,
            );
            sum = vec4(c.rgb, 1.0);
        }
    }
    if sum.a <= 0.0 {
        discard;
    }
    return vec4(painted(sum.rgb / sum.a, in.fog), 1.0);
}

@fragment
fn paint_wave(in: Wave) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(exact(in.at, in.corner)));
    if in.tile.x >= 0 && pixel(in.tile, p - in.cut).a == 0.0 {
        discard;
    }
    let c = textureLoad(waves, clamp(p, vec2(0), tables.wave.zw - 1), in.which, 0);
    if c.a <= 0.0 {
        discard;
    }
    return vec4(painted(c.rgb, in.fog), 1.0);
}

// SPDX-License-Identifier: GPL-3.0-or-later
//
// The land of Settlers I. Its triangles have no even edges: each is one of 81 masks, chosen by
// its slopes, laid over one of eight shades of its ground. The masks reach a little over their
// neighbours, which is how grounds blend. One instance is one node, drawn from back to front.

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
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var<uniform> tables: Tables;
@group(0) @binding(2) var nodes: texture_2d<u32>;
// One layer per mask, not 0 inside.
@group(0) @binding(3) var masks: texture_2d_array<u32>;
@group(0) @binding(4) var grounds: texture_2d_array<f32>;
// Column: mask, row: kind of ground. The layer of `grounds`, 255: none.
@group(0) @binding(5) var choice: texture_2d<u32>;
@group(0) @binding(6) var waves: texture_2d_array<f32>;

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
    // Mask, ground or wave; for waves the masks that cut them: -1 is none.
    @location(2) @interpolate(flat) which: vec3<i32>,
    // From the wave's corner to that of the mask that cuts it.
    @location(3) @interpolate(flat) cut: vec2<i32>,
}

fn wrap(node: vec2<i32>) -> vec2<i32> {
    let y = ((node.y % frame.map.y) + frame.map.y) % frame.map.y;
    let x = node.x + (node.y - y) / frame.map.y * frame.shift;
    return vec2(((x % frame.map.x) + frame.map.x) % frame.map.x, y);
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

fn node_of(instance: u32) -> vec2<i32> {
    let i = i32(instance);
    return frame.first + vec2(i % frame.columns, i / frame.columns);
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

fn layer(mask: i32, kind: u32) -> i32 {
    let l = textureLoad(choice, vec2(mask, i32(kind)), 0).x;
    return select(i32(l), -1, l == 255u);
}

@vertex
fn land(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Out {
    let node = node_of(instance);
    let own = info(node);
    let down = vertex >= 6u;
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
    let ground = layer(mask, select(own.kinds.x, own.kinds.y, down));
    if ground < 0 {
        return nothing();
    }
    let hangs = place(tip, t.height);
    let shape = tables.masks[mask];
    let p = corner(vertex, hangs + shape.xy, shape.zw);
    var o: Out;
    o.position = clip(p);
    o.at = corner(vertex, vec2(0), shape.zw);
    o.fog = even(p, array(hangs, place(left, l.height), place(right, r.height)), vec3(t.fog, l.fog, r.fog));
    o.which = vec3(mask, ground, -1);
    return o;
}

// Three roads per node: to the east, south-east and south-west.
@vertex
fn road(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Out {
    let node = node_of(instance);
    let own = info(node);
    let direction = i32(vertex / 6u);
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
    let ground = layer(mask, under);
    if ground < 0 {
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
    o.which = vec3(mask, ground, -1);
    return o;
}

// Waves on the water, sixteen pictures one after another.
@vertex
fn wave(@builtin(vertex_index) vertex: u32, @builtin(instance_index) instance: u32) -> Out {
    let node = node_of(instance);
    let own = info(node);
    let wet = own.kinds <= vec2(LAST_WATER);
    if !(wet.x || wet.y) {
        return nothing();
    }
    let n = wrap(node);
    let start = place(node, own.height) + tables.wave.xy;
    let p = corner(vertex, start, tables.wave.zw);
    var o: Out;
    o.position = clip(p);
    o.at = corner(vertex, vec2(0), tables.wave.zw);
    o.fog = own.fog;
    let number = (n.y * frame.map.x + (n.x + (n.y + 1) / 2) % frame.map.x) ^ 5;
    o.which = vec3(-1, (number + frame.wave) & 15, -1);
    // On the shore only over the water's triangle, which is always level.
    if !wet.y {
        o.which.z = UPRIGHT + 40;
        o.cut = place(node, own.height) + tables.masks[UPRIGHT + 40].xy - start;
    } else if !wet.x {
        o.which.z = UPSIDE_DOWN + 40;
        o.cut = place(next(node, 1), own.height) + tables.masks[UPSIDE_DOWN + 40].xy - start;
    }
    return o;
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3(2.4)), c / 12.92, c <= vec3(0.04045));
}

// 1 inside the mask.
fn inside(mask: i32, p: vec2<i32>) -> f32 {
    let shape = tables.masks[mask];
    if any(p < vec2(0)) || any(p >= shape.zw) {
        return 0.0;
    }
    return select(0.0, 1.0, textureLoad(masks, p, mask, 0).x != 0u);
}

// The ground's own size is 32 x 20; it goes on beneath higher masks.
fn ground_at(p: vec2<i32>, ground: i32) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(grounds));
    return textureLoad(grounds, ((p % size) + size) % size, ground, 0).rgb;
}

fn painted(rgb: vec3<f32>, fog: f32) -> vec3<f32> {
    let c = rgb * clamp(fog, 0.0, 1.0);
    if frame.srgb == 1u {
        return to_linear(c);
    }
    return c;
}

// (Where two pixels meet, both triangles must decide alike.)
const NUDGE: f32 = 0.002;

@fragment
fn paint(in: Out) -> @location(0) vec4<f32> {
    let at = in.at + NUDGE;
    var sum = vec4(0.0);
    if frame.zoom < 0.999 {
        let dx = dpdx(in.at) * 0.25;
        let dy = dpdy(in.at) * 0.25;
        let around = array(at - dx - dy, at + dx - dy, at - dx + dy, at + dx + dy);
        for (var i = 0; i < 4; i++) {
            let p = vec2<i32>(floor(around[i]));
            let there = inside(in.which.x, p);
            sum += vec4(ground_at(p, in.which.y), 1.0) * there;
        }
        // Whole pixels only: nothing lies below that could shine through.
    } else {
        let p = floor(at);
        if inside(in.which.x, vec2<i32>(p)) > 0.0 {
            var c = ground_at(vec2<i32>(p), in.which.y);
            if frame.smooth_ == 1u && frame.zoom > 1.001 {
                let q = in.at - 0.5;
                let f = fract(q);
                let o = vec2<i32>(floor(q));
                c = mix(
                    mix(ground_at(o, in.which.y), ground_at(o + vec2(1, 0), in.which.y), f.x),
                    mix(ground_at(o + vec2(0, 1), in.which.y), ground_at(o + vec2(1, 1), in.which.y), f.x),
                    f.y,
                );
            }
            sum = vec4(c, 1.0);
        }
    }
    if sum.a <= 0.0 {
        discard;
    }
    return vec4(painted(sum.rgb / sum.a, in.fog), 1.0);
}

@fragment
fn paint_wave(in: Out) -> @location(0) vec4<f32> {
    let p = vec2<i32>(floor(in.at + NUDGE));
    if in.which.z >= 0 && inside(in.which.z, p - in.cut) == 0.0 {
        discard;
    }
    let c = textureLoad(waves, clamp(p, vec2(0), tables.wave.zw - 1), in.which.y, 0);
    if c.a <= 0.0 {
        discard;
    }
    return vec4(painted(c.rgb, in.fog), 1.0);
}

// SPDX-License-Identifier: GPL-3.0-or-later

struct Look {
    colour: vec4f,
    glow: vec3f,
    // Alpha below this is a hole
    cut: f32,
    rough: f32,
    metal: f32,
    // Bits of the maps that lie on uv2: colour, bumps, surface, shade, glow
    second: u32,
    // Part of the light that goes through
    through: f32,
    // Do the numbers of uv2 say how far the wind moves it?
    sway: f32,
    // Bits of the maps there are; the next one: does it belong to something with leaves?
    maps: u32,
}

@group(1) @binding(0) var<uniform> look: Look;
@group(1) @binding(1) var pictures: sampler;
@group(1) @binding(2) var colour_map: texture_2d<f32>;
@group(1) @binding(3) var normal_map: texture_2d<f32>;
@group(1) @binding(4) var surface_map: texture_2d<f32>;
@group(1) @binding(5) var shade_map: texture_2d<f32>;
@group(1) @binding(6) var glow_map: texture_2d<f32>;

// A corner of a model, packed: cards fetch the more slowly the more numbers there are (see `load.rs`)
struct Given {
    // Place, and four bytes of the normal
    @location(0) first: vec4u,
    // uv, two halves of uv2, four bytes of colour
    @location(1) second: vec4u,
}

// Where it stands
struct Stood {
    // w: its size
    @location(2) at: vec4f,
    // Turn, and four bytes of tint
    @location(3) more: vec2u,
}

// Both, readable
struct In {
    place: vec3f,
    normal: vec3f,
    uv: vec2f,
    uv2: vec2f,
    colour: vec4f,
    at: vec4f,
    turn: f32,
    tint: vec4f,
}

fn read(given: Given, stood: Stood) -> In {
    return In(
        bitcast<vec3f>(given.first.xyz),
        unpack4x8snorm(given.first.w).xyz,
        bitcast<vec2f>(given.second.xy),
        unpack2x16float(given.second.z),
        unpack4x8unorm(given.second.w),
        stood.at,
        bitcast<f32>(stood.more.x),
        unpack4x8unorm(stood.more.y),
    );
}

// What moves hangs on bones: where they are in each pose, one after the other; three pixels for each,
// a row of its matrix each, and 512 of them beside each other
@group(2) @binding(0) var poses: texture_2d<f32>;
// The same for those that were made for this picture alone, whose numbers have the highest bit: exact ones
@group(2) @binding(2) var own_poses: texture_2d<f32>;
// The colours of clothes: 16 suits beside each other, with 16 shades of 16 kinds of stuff
@group(2) @binding(1) var dyes: texture_2d<f32>;

struct Moved {
    // As with what stands
    @location(2) at: vec4f,
    // Turn, tint or the owner's colour, number of the first bone of its pose, and of its suit
    @location(3) more: vec4u,
    // Bytes: four bones, and how much of it hangs on each
    @location(4) hold: vec2u,
}

fn bone(number: u32) -> mat3x4f {
    if number >= 1u << 31u {
        let at = vec2u(number % 512u * 3u, (number & 0x7fffffffu) / 512u);
        return mat3x4f(
            textureLoad(own_poses, at, 0),
            textureLoad(own_poses, at + vec2u(1u, 0u), 0),
            textureLoad(own_poses, at + vec2u(2u, 0u), 0),
        );
    }
    let at = vec2u(number % 512u * 3u, number / 512u);
    return mat3x4f(
        textureLoad(poses, at, 0),
        textureLoad(poses, at + vec2u(1u, 0u), 0),
        textureLoad(poses, at + vec2u(2u, 0u), 0),
    );
}

fn posed(given: Given, moved: Moved) -> In {
    var in = read(given, Stood(moved.at, moved.more.xy));
    var parts = unpack4x8unorm(moved.hold.y);
    var pose = bone(moved.more.z + (moved.hold.x & 255u)) * parts.x;
    for (var i = 1u; i < 4u; i++) {
        if parts[i] > 0.0 {
            pose += bone(moved.more.z + (moved.hold.x >> (8u * i) & 255u)) * parts[i];
        }
    }
    in.place = vec4f(in.place, 1.0) * pose;
    in.normal = vec4f(in.normal, 0.0) * pose;
    return in;
}

struct Point {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) uv2: vec2f,
    @location(4) colour: vec4f,
    // Part of the sun that clouds let through, and whether snow lies on it
    @location(5) @interpolate(flat) clear: vec2f,
}

fn turned(p: vec3f, turn: f32) -> vec3f {
    let s = sin(turn);
    let c = cos(turn);
    return vec3f(p.x * c - p.z * s, p.y, p.x * s + p.z * c);
}

// Moved by the wind: uv2.x as a whole, uv2.y each leaf by itself
fn blown(in: In, seconds: f32) -> vec3f {
    var world = in.at.xyz + in.at.w * turned(in.place, in.turn);
    if look.sway > 0.0 {
        let own = dot(in.at.xz, vec2f(0.7, 0.4));
        let gust = 0.6 + 0.4 * sin(seconds * 0.45 + own * 0.1);
        let all = in.uv2.x * (0.6 + sin(seconds * 1.1 + own)) * gust;
        let leaf = in.uv2.y * sin(seconds * 3.7 + own + dot(in.place, vec3f(1.9, 2.7, 2.3)));
        world += look.sway * in.at.w * vec3f(all + leaf, 0.4 * leaf, 0.35 * all - leaf);
    }
    return world;
}

// Where the picture has it: around a viewer in the middle of a tree its leaves vanish (see `fs_leaf`),
// and its wood gets thinner and thinner until nothing is in the way
fn thinned(in: In, world: vec3f) -> vec3f {
    if frame.rays[2].w <= 0.0 || (look.maps >> 5u & 1u) == 0u {
        return world;
    }
    let trunk = vec3f(in.at.x, world.y, in.at.z);
    let left = saturate(distance(frame.eye.xyz, trunk) * 2.0 / frame.rays[2].w - 1.0);
    return mix(trunk, world, left);
}

// How much snow lies on it, which is to be seen where it is level: `up` is how far it looks to the sky.
// (The last number of its tint tells, but for its highest bit: 1 for snow, 2 for what has withered, 127 for an
// owner's colour)
fn snowy(tint: vec4f, up: f32) -> f32 {
    let told = u32(tint.a * 255.0 + 0.5) & 127u;
    return select(select(-9.0, -20.0, told == 2u), up, told == 1u);
}

// Withered leaves have the colour of their tint: only light and dark are left of their own
fn dried(c: vec3f, up: f32) -> vec3f {
    return select(c, vec3f(dot(c, vec3f(0.3, 0.6, 0.1))), up < -15.0);
}

// A colour with that much snow on it: it stays on what is bright, as that is what juts out
fn snowed(c: vec3f, up: f32) -> vec3f {
    let bright = dot(c, vec3f(0.3, 0.6, 0.1));
    let snow = vec3f(0.74, 0.8, 0.9) * (0.75 + min(bright, 0.5));
    return mix(c, snow, smoothstep(0.55, 1.1, up + 1.2 * bright));
}

fn painted(in: In) -> vec4f {
    // (127 as the last number: it isn't a tint, but the owner's colour)
    let tint = select(in.tint * (255.0 / 128.0), vec4f(1.0), abs(in.tint.a * 255.0 - 127.0) < 0.5);
    return in.colour * tint * look.colour;
}

@vertex
fn vs(given: Given, stood: Stood) -> Point {
    return point_of(read(given, stood));
}

@vertex
fn vs_moved(given: Given, moved: Moved) -> Point {
    return point_of(posed(given, moved));
}

fn point_of(in: In) -> Point {
    let world = thinned(in, blown(in, frame.rays[0].w));
    var out: Point;
    out.at = frame.matrix * vec4f(world, 1.0);
    out.world = world;
    out.normal = turned(in.normal, in.turn);
    out.uv = in.uv;
    out.uv2 = in.uv2;
    out.colour = painted(in);
    out.clear = vec2f(between_clouds(in.at.xyz), snowy(in.tint, 0.0));
    return out;
}

// Where map number `map` is looked at
fn on(in: Point, map: u32) -> vec2f {
    return select(in.uv, in.uv2, (look.second >> map & 1u) == 1u);
}

fn has(map: u32) -> bool {
    return (look.maps >> map & 1u) == 1u;
}

// What the maps say of a place
struct Felt {
    normal: vec3f,
    surface: vec2f,
    open: f32,
    glow: vec3f,
    // How the bumps lie there: from pixel to pixel
    px: vec3f,
    py: vec3f,
    ux: vec2f,
    uy: vec2f,
}

fn felt(in: Point) -> Felt {
    var out = Felt(vec3f(0.0, 0.0, 1.0), vec2f(1.0), 1.0, look.glow, dpdx(in.world), dpdy(in.world), dpdx(on(in, 1u)), dpdy(on(in, 1u)));
    if has(1u) {
        out.normal = textureSample(normal_map, pictures, on(in, 1u)).xyz * 2.0 - 1.0;
    }
    if has(2u) {
        out.surface = textureSample(surface_map, pictures, on(in, 2u)).gb;
    }
    if has(3u) {
        out.open = textureSample(shade_map, pictures, on(in, 3u)).r;
    }
    if has(4u) {
        out.glow = textureSample(glow_map, pictures, on(in, 4u)).rgb * look.glow;
    }
    return out;
}

fn seen(in: Point, front: bool, colour: vec3f, there: Felt) -> vec3f {
    // Both sides are drawn, the back lit from its own side
    // (leaves have the directions of their whole crown)
    let flat = normalize(in.normal) * select(-1.0, 1.0, front || look.through > 0.0);
    var normal = flat;
    if has(1u) {
        // The bumps' directions follow from how the picture lies on the surface
        let a = cross(flat, there.py);
        let b = cross(there.px, flat);
        let right = a * there.ux.x + b * there.uy.x;
        let down = a * there.ux.y + b * there.uy.y;
        let size = max(max(dot(right, right), dot(down, down)), 1e-20);
        normal = normalize((right * there.normal.x - down * there.normal.y) / sqrt(size) + flat * there.normal.z);
    }

    let sunny = in.clear.x * unshaded(in.world, flat);
    let stuff = Stuff(normal, snowed(colour, in.clear.y + normal.y), look.rough * there.surface.x, look.metal * there.surface.y, there.open, look.through, sunny);
    return kept_light(hazy(lit(in.world, stuff) + there.glow, air(in.world)));
}

@fragment
fn fs_solid(in: Point, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = textureSample(colour_map, pictures, on(in, 0u)) * in.colour;
    return vec4f(seen(in, front, c.rgb, felt(in)), 1.0);
}

// Small sizes of a picture with holes lose what is thin: leaves would become fewer further away
fn kept(uv: vec2f) -> f32 {
    let size = vec2f(textureDimensions(colour_map));
    let x = dpdx(uv) * size;
    let y = dpdy(uv) * size;
    return 1.0 + 0.25 * max(0.5 * log2(max(max(dot(x, x), dot(y, y)), 1.0)), 0.0);
}

@fragment
fn fs_cut(in: Point, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    // (each leaf is to be seen, not the green they make together: the next larger size of the picture)
    let c = textureSampleBias(colour_map, pictures, on(in, 0u), -0.75) * in.colour;
    // A smooth edge one pixel wide, for the samples of the pixel
    let a = c.a * kept(on(in, 0u));
    let alpha = saturate((a - look.cut) / max(fwidth(a), 0.001) + 0.5);
    let there = felt(in);
    if alpha <= EDGE {
        discard;
    }
    return vec4f(seen(in, front, c.rgb, there), alpha);
}

// Leaves close by: so many lie one behind the other that they are lit at their corners, only the
// shadows on them are finer

struct Leaf {
    @builtin(position) at: vec4f,
    // z: how far away it is. (`at.w` doesn't tell: that is one by the distance with Vulkan, Metal and OpenGL, but
    // the distance itself with DirectX, and nobody makes them the same)
    @location(0) uv: vec3f,
    // What the sun brings; w: of its own colour, as from a mirror
    @location(1) sun: vec4f,
    // And the sky; w: how solid it is
    @location(2) sky: vec4f,
    // What does not come from the leaf's colour; w: how much snow lies on it
    @location(3) haze: vec4f,
    // Where it is on the pictures of the sun
    @location(4) fine: vec3f,
    @location(5) coarse: vec3f,
}

@vertex
fn vs_leaf(given: Given, stood: Stood) -> Leaf {
    return leaf_of(read(given, stood));
}

@vertex
fn vs_leaf_moved(given: Given, moved: Moved) -> Leaf {
    return leaf_of(posed(given, moved));
}

fn leaf_of(in: In) -> Leaf {
    let world = blown(in, frame.rays[0].w);
    let normal = normalize(turned(in.normal, in.turn));
    let colour = painted(in);
    let there = air(world);
    let stuff = Stuff(normal, vec3f(1.0), look.rough, 0.0, 1.0, look.through, 0.0);
    let dark = shine(world, stuff);
    let bright = shine(world, Stuff(normal, vec3f(1.0), look.rough, 0.0, 1.0, look.through, between_clouds(in.at.xyz)));
    var out: Leaf;
    out.at = frame.matrix * vec4f(world, 1.0);
    out.uv = vec3f(select(in.uv, in.uv2, (look.second & 1u) == 1u), out.at.w);
    out.sun = vec4f((bright.matt - dark.matt) * colour.rgb, (bright.mirror.g - dark.mirror.g) / frame.sun.g) * there.x;
    out.sky = vec4f(dark.matt * colour.rgb * there.x, colour.a);
    out.haze = vec4f(hazy(dark.mirror, there), snowy(in.tint, normal.y));
    let at = suns_see(world, normal);
    out.fine = at.fine;
    out.coarse = at.coarse;
    return out;
}

@fragment
fn fs_leaf(in: Leaf) -> @location(0) vec4f {
    let c = textureSampleBias(colour_map, pictures, in.uv.xy, -0.75);
    let a = c.a * in.sky.a * kept(in.uv.xy);
    // (they are gone at half of where they begin to vanish)
    let clear = saturate(2.0 - frame.rays[2].w / in.uv.z);
    let alpha = saturate((a - look.cut) / max(fwidth(a), 0.001) + 0.5) * clear;
    if alpha <= EDGE {
        discard;
    }
    let is_fine = !WIDE || max(abs(in.fine.x), abs(in.fine.y)) < 0.98;
    let at = select(in.coarse, in.fine, is_fine);
    var sunny = 1.0;
    if SHADES && at.z < 1.0 && max(abs(at.x), abs(at.y)) < 0.98 {
        sunny = textureSampleCompareLevel(shades, shade_sampler, vec2f(at.x, -at.y) * 0.5 + 0.5, select(1, 0, is_fine), at.z);
    }
    let light = snowed(dried(c.rgb, in.haze.w), in.haze.w) * (in.sun.rgb * sunny + in.sky.rgb) + in.sun.w * sunny * frame.sun.rgb + in.haze.rgb;
    return vec4f(kept_light(light), alpha);
}

// Surfaces without maps but those of colour and shade, neither metal nor polished: that their light
// comes from their corners is not to be seen, only shadows are finer

struct Plain {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) uv2: vec2f,
    @location(2) colour: vec4f,
    // How it lies to the sun, how to the sky, how much of the sun it throws back at once, and whether
    // snow lies on it
    @location(3) lies: vec4f,
    // What does not come from its colour; w: how much of what does the air lets through
    @location(4) haze: vec4f,
    @location(5) fine: vec3f,
    @location(6) coarse: vec3f,
}

@vertex
fn vs_plain(given: Given, stood: Stood) -> Plain {
    return plain_of(read(given, stood));
}

@vertex
fn vs_plain_moved(given: Given, moved: Moved) -> Plain {
    return plain_of(posed(given, moved));
}

fn plain_of(in: In) -> Plain {
    let world = thinned(in, blown(in, frame.rays[0].w));
    let normal = normalize(turned(in.normal, in.turn));
    let there = air(world);
    let clear = between_clouds(in.at.xyz);
    let light = shine(world, Stuff(normal, vec3f(1.0), look.rough, 0.0, 1.0, 0.0, 0.0));
    let glint = shine(world, Stuff(normal, vec3f(1.0), look.rough, 0.0, 1.0, 0.0, clear)).mirror.g - light.mirror.g;
    let colour = painted(in);
    let at = suns_see(world, normal);
    var out: Plain;
    out.at = frame.matrix * vec4f(world, 1.0);
    out.uv = select(in.uv, in.uv2, (look.second & 1u) == 1u);
    out.uv2 = select(in.uv, in.uv2, (look.second >> 3u & 1u) == 1u);
    out.colour = colour;
    out.lies = vec4f(dot(normal, frame.to.xyz) * clear, normal.y * 0.5, glint / frame.sun.g * there.x, snowy(in.tint, 0.0));
    out.haze = vec4f(hazy(light.mirror, there), there.x);
    out.fine = at.fine;
    out.coarse = at.coarse;
    return out;
}

// (`c` with the colour that it has there itself; `shiny`: times what it would throw back)
fn plain(in: Plain, front: bool, c: vec3f, shiny: f32) -> vec3f {
    var open = 1.0;
    if has(3u) {
        open = textureSample(shade_map, pictures, in.uv2).r;
    }
    // (the back is lit from its own side)
    let lies = select(-in.lies.xyz, in.lies.xyz, front);
    let sunny = unshaded_at(in.fine, in.coarse) * step(0.0, lies.x);
    let sky = mix(frame.ground.rgb, frame.sky.rgb * 1.1, lies.y + 0.5);
    let light = snowed(c, in.lies.w + 2.0 * lies.y) * (frame.sun.rgb * (lies.x * sunny) + sky * open);
    return kept_light(light * in.haze.w + max(lies.z, 0.0) * shiny * sunny * frame.sun.rgb + in.haze.rgb);
}

@fragment
fn fs_plain(in: Plain, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return vec4f(plain(in, front, textureSample(colour_map, pictures, in.uv).rgb * in.colour.rgb, 1.0), 1.0);
}

@fragment
fn fs_plain_cut(in: Plain, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = textureSampleBias(colour_map, pictures, in.uv, -0.75);
    let a = c.a * in.colour.a * kept(in.uv);
    let alpha = saturate((a - look.cut) / max(fwidth(a), 0.001) + 0.5);
    let light = plain(in, front, c.rgb * in.colour.rgb, 1.0);
    if alpha <= EDGE {
        discard;
    }
    return vec4f(light, alpha);
}

// What is only partly there: a house that is being built. (`suit` tells the height in the world where
// it ends, the tint's alpha which side of that is missing.) How far it is beyond that lies in the
// colour's alpha

@vertex
fn vs_grown(given: Given, moved: Moved) -> Plain {
    let in = posed(given, moved);
    var out = plain_of(in);
    out.colour.a = beyond(blown(in, frame.rays[0].w), moved);
    return out;
}

fn beyond(world: vec3f, moved: Moved) -> f32 {
    return (world.y - bitcast<f32>(moved.more.w)) * select(-1.0, 1.0, unpack4x8unorm(moved.more.y).w > 0.25);
}

@fragment
fn fs_grown(in: Plain, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = textureSample(colour_map, pictures, in.uv);
    let a = c.a * kept(in.uv);
    let hole = saturate((a - look.cut) / max(fwidth(a), 0.001) + 0.5);
    let there = saturate(0.5 - in.colour.a / max(fwidth(in.colour.a), 1e-6));
    let alpha = there * select(1.0, hole, look.cut > 0.0);
    let light = plain(in, front, c.rgb * in.colour.rgb, 1.0);
    if alpha <= EDGE {
        discard;
    }
    return vec4f(light, alpha);
}

// What is small in the picture is lit at its corners only

struct Whole {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    // Of the colour of the picture so much is seen; alpha: how solid it is
    @location(1) light: vec4f,
    // And that comes from the air between, and from its surface as from a mirror; w: how much snow lies on it
    @location(2) haze: vec4f,
}

@vertex
fn vs_whole(given: Given, stood: Stood) -> Whole {
    return whole_of(read(given, stood));
}

@vertex
fn vs_whole_moved(given: Given, moved: Moved) -> Whole {
    return whole_of(posed(given, moved));
}

fn whole_of(in: In) -> Whole {
    let world = blown(in, frame.rays[0].w);
    let normal = normalize(turned(in.normal, in.turn));
    let colour = painted(in);
    let there = air(world);
    // (a crown's leaves are large then and their corners deep in it: the light is what falls onto it)
    let lit = world + look.through * in.at.w * normal;
    let sunny = between_clouds(in.at.xyz) * unshaded(lit, normal);
    let light = shine(lit, Stuff(normal, vec3f(1.0), look.rough, 0.0, 1.0, look.through, sunny));
    var out: Whole;
    out.at = frame.matrix * vec4f(world, 1.0);
    out.uv = select(in.uv, in.uv2, (look.second & 1u) == 1u);
    out.light = vec4f(light.matt * colour.rgb * there.x, colour.a);
    out.haze = vec4f(hazy(light.mirror, there), snowy(in.tint, normal.y));
    return out;
}

@fragment
fn fs_whole(in: Whole) -> @location(0) vec4f {
    let c = textureSample(colour_map, pictures, in.uv).rgb;
    return vec4f(kept_light(snowed(c, in.haze.w) * in.light.rgb + in.haze.rgb), 1.0);
}

@fragment
fn fs_whole_cut(in: Whole) -> @location(0) vec4f {
    let c = textureSampleBias(colour_map, pictures, in.uv, -0.75);
    let a = c.a * in.light.a * kept(in.uv);
    let alpha = saturate((a - look.cut) / max(fwidth(a), 0.001) + 0.5);
    if alpha <= EDGE {
        discard;
    }
    return vec4f(kept_light(snowed(dried(c.rgb, in.haze.w), in.haze.w) * in.light.rgb + in.haze.rgb), alpha);
}

@fragment
fn fs_blend(in: Point, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = textureSample(colour_map, pictures, on(in, 0u)) * in.colour;
    return vec4f(seen(in, front, c.rgb, felt(in)), c.a);
}

// People: which stuff is where says a picture, and which colours that has their suit

fn linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

// The colour at one pixel of the picture, times `part`; w: how shiny it is
fn dyed_at(at: vec2i, level: i32, suit: u32, owner: vec3f) -> vec4f {
    let there = textureLoad(colour_map, clamp(at, vec2i(0), vec2i(textureDimensions(colour_map, level)) - 1), level);
    let stuff = max(u32(there.r * 255.0 + 0.5), 1u) - 1u;
    let shade = vec2f(f32(suit % 16u * 16u) + 0.5 + there.g * 15.0, f32(suit / 16u * 16u + stuff) + 0.5);
    let c = textureSampleLevel(dyes, pictures, shade / vec2f(textureDimensions(dyes)), 0.0).rgb;
    return vec4f(mix(linear(saturate(owner * there.g * 2.0)), c, there.a), there.b);
}

// Numbers of stuffs cannot be mixed, their colours can
fn dyed(uv: vec2f, suit: u32, owner: vec3f) -> vec4f {
    let size = vec2f(textureDimensions(colour_map));
    let x = dpdx(uv) * size;
    let y = dpdy(uv) * size;
    let level = clamp(i32(0.5 * log2(max(max(dot(x, x), dot(y, y)), 1.0)) + 0.25), 0, i32(textureNumLevels(colour_map)) - 1);
    let at = uv * vec2f(textureDimensions(colour_map, level)) - 0.5;
    let first = vec2i(floor(at));
    let part = fract(at);
    let above = mix(dyed_at(first, level, suit, owner), dyed_at(first + vec2i(1, 0), level, suit, owner), part.x);
    let below = mix(dyed_at(first + vec2i(0, 1), level, suit, owner), dyed_at(first + vec2i(1, 1), level, suit, owner), part.x);
    return mix(above, below, part.y);
}

// (their corners have no colours of their own: there are the owner's colour and the suit's number)
@vertex
fn vs_dyed(given: Given, moved: Moved) -> Plain {
    let in = posed(given, moved);
    var out = plain_of(in);
    out.colour = vec4f(in.tint.rgb, 1.0);
    out.uv2 = vec2f(f32(moved.more.w), 0.0);
    return out;
}

@fragment
fn fs_dyed(in: Plain, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = dyed(in.uv, u32(in.uv2.x + 0.5), in.colour.rgb);
    return vec4f(plain(in, front, c.rgb, c.a * 2.0), 1.0);
}

// Flags, sails: where the picture has the owner's colour says its alpha, as an amount of light

@vertex
fn vs_owned(given: Given, stood: Stood) -> Plain {
    return owned_of(read(given, stood));
}

@vertex
fn vs_owned_moved(given: Given, moved: Moved) -> Plain {
    return owned_of(posed(given, moved));
}

fn owned_of(in: In) -> Plain {
    var out = plain_of(in);
    out.colour = vec4f(linear(in.tint.rgb), 1.0);
    return out;
}

@fragment
fn fs_owned(in: Plain, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let c = textureSample(colour_map, pictures, in.uv);
    return vec4f(plain(in, front, c.rgb + c.a * in.colour.rgb, 1.0), 1.0);
}

struct WholeDyed {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) light: vec3f,
    @location(2) haze: vec3f,
    // The owner's colour; w: number of the suit
    @location(3) dress: vec4f,
}

@vertex
fn vs_whole_dyed(given: Given, moved: Moved) -> WholeDyed {
    var in = posed(given, moved);
    let dress = vec4f(in.tint.rgb, f32(moved.more.w));
    in.tint = vec4f(128.0 / 255.0);
    let out = whole_of(in);
    return WholeDyed(out.at, out.uv, out.light.rgb, out.haze.rgb, dress);
}

@fragment
fn fs_whole_dyed(in: WholeDyed) -> @location(0) vec4f {
    let c = dyed(in.uv, u32(in.dress.w + 0.5), in.dress.rgb).rgb;
    return vec4f(kept_light(c * in.light + in.haze), 1.0);
}

// The sky, where nothing else is

struct Ray {
    @builtin(position) at: vec4f,
    @location(0) way: vec3f,
}

@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> Ray {
    let at = vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0;
    let way = frame.rays[0].xyz + at.x * frame.rays[1].xyz + at.y * frame.rays[2].xyz;
    return Ray(vec4f(at, 0.0, 1.0), way);
}

@fragment
fn fs_sky(in: Ray) -> @location(0) vec4f {
    let way = normalize(in.way);
    let sun = max(dot(way, frame.to.xyz), 0.0);
    let glare = 0.3 * pow(sun, 40.0) + 20.0 * smoothstep(0.9996, 0.9998, sun);
    return vec4f(kept_light(heaven(way, select(3, 7, CLOUDS)) + glare * frame.sun.rgb), 1.0);
}

// The pictures of the sun

struct Shade {
    matrix: mat4x4f,
    // Where the sun is; w: seconds that have passed
    to: vec4f,
}

@group(0) @binding(0) var<uniform> sun: Shade;

struct Shaded {
    @builtin(position) at: vec4f,
    @location(0) uv: vec2f,
    @location(1) alpha: f32,
}

@vertex
fn vs_shade(given: Given, stood: Stood) -> Shaded {
    return shade_of(read(given, stood));
}

@vertex
fn vs_shade_moved(given: Given, moved: Moved) -> Shaded {
    return shade_of(posed(given, moved));
}

@vertex
fn vs_shade_grown(given: Given, moved: Moved) -> Shaded {
    let in = posed(given, moved);
    var out = shade_of(in);
    out.alpha = beyond(blown(in, sun.to.w), moved);
    return out;
}

@fragment
fn fs_shade_grown(in: Shaded) {
    if in.alpha > 0.0 || (look.cut > 0.0 && textureSample(colour_map, pictures, in.uv).a < look.cut) {
        discard;
    }
}

fn shade_of(in: In) -> Shaded {
    let world = blown(in, sun.to.w);
    let uv = select(in.uv, in.uv2, (look.second & 1u) == 1u);
    return Shaded(sun.matrix * vec4f(world, 1.0), uv, painted(in).a);
}

@fragment
fn fs_shade(in: Shaded) {
    if textureSample(colour_map, pictures, in.uv).a * in.alpha < look.cut {
        discard;
    }
}

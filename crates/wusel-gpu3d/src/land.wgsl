// SPDX-License-Identifier: GPL-3.0-or-later

// Ground, water and grass. Ground and water are drawn in tiles, each a net of its own with corners
// as far apart as the eye can tell from there.

// The painted ground (`page.wgsl`), a layer for each page
@group(2) @binding(0) var page_colours: texture_2d_array<f32>;
@group(2) @binding(1) var page_faces: texture_2d_array<f32>;
@group(2) @binding(2) var page_sampler: sampler;

struct Tile {
    // How far the map is moved, the spot where it begins
    @location(0) at: vec4f,
    // Where its first corner is on its page, how far the next one is away there, which page
    @location(1) own: vec4f,
    // The same for a page that shows more of the land but less of what is on it
    @location(2) other: vec4f,
    // Fields from corner to corner, how much is seen of its own page; ground: how much higher or
    // lower than it should be it may be between the corners; water: how high it is, 1 if it is that
    // high everywhere
    @location(3) more: vec4f,
}

// A corner is told by its number: column, row, and whether it hangs down at the edge of the tile, so
// that nobody looks through between tiles of different kinds
fn spot_of(number: u32, tile: Tile) -> vec2f {
    let at = tile.at.zw + vec2f(f32(number & 63u), f32(number >> 6u & 63u)) * tile.more.x;
    return min(at, look.grid.zw);
}

fn hangs(number: u32, tile: Tile) -> f32 {
    return f32(number >> 12u) * tile.more.x * look.grid.x * 0.4;
}

struct Point {
    @builtin(position) at: vec4f,
    @location(0) own: vec2f,
    @location(1) other: vec2f,
    // Both pages, and how much of the first
    @location(2) @interpolate(flat) pages: vec3f,
    // Where it is on the pictures of the sun
    @location(3) fine: vec3f,
    @location(4) coarse: vec3f,
    // What changes so slowly that the corners are enough: the sun that clouds let through, the part
    // that the haze hides, how hot lava is there
    @location(5) slow: vec3f,
    // Its last: how flat it is seen, as `low`
    @location(6) place: vec3f,
}

@vertex
fn vs_land(@builtin(vertex_index) number: u32, tile: Tile) -> Point {
    let spot = spot_of(number, tile);
    let flat = place_of(spot) + tile.at.xy;
    let world = vec3f(flat.x, stands(spot).x - hangs(number, tile), flat.y);
    let face = textureSampleLevel(faces, pictures, on_net(spot), 0.0).xy;
    let normal = normalize(vec3f(face.x, sqrt(max(1.0 - dot(face, face), 0.01)), face.y));
    let steps = (spot - tile.at.zw) / tile.more.x;
    // (between the corners it may lie below what throws the shadows)
    let suns = suns_see(world + vec3f(0.0, tile.more.z, 0.0), normal);
    // Lava glows now more, now less
    let hot = smoothstep(0.25, 0.7, hills(flat / look.shallow.w * 0.09 + frame.rays[0].w * 0.02).x);
    return Point(frame.matrix * vec4f(world, 1.0), tile.own.xy + steps * tile.own.z,
        tile.other.xy + steps * tile.other.z, vec3f(tile.own.w, tile.other.w, tile.more.y),
        suns.fine, suns.coarse, vec3f(between_clouds(world), hidden(world), hot), vec3f(flat, low(world)));
}

// Dark red at its edge, yellow where it is hottest
fn embers(hot: f32) -> vec3f {
    return hot * mix(vec3f(0.55, 0.03, 0.0), vec3f(1.5, 0.55, 0.05), hot * hot);
}

// (whether the second page is needed is the same for all of a tile, so for neighbouring pixels, too)
@fragment
@diagnostic(off, derivative_uniformity)
fn fs_land(in: Point) -> @location(0) vec4f {
    var colour = textureSample(page_colours, page_sampler, in.own, i32(in.pages.x));
    var face = textureSample(page_faces, page_sampler, in.own, i32(in.pages.x));
    if in.pages.z < 1.0 {
        colour = mix(textureSample(page_colours, page_sampler, in.other, i32(in.pages.y)), colour, in.pages.z);
        face = mix(textureSample(page_faces, page_sampler, in.other, i32(in.pages.y)), face, in.pages.z);
    }
    let bent = face.xy * 2.0 - 1.0;
    let normal = vec3f(bent.x, sqrt(max(1.0 - dot(bent, bent), 0.0)), bent.y);
    // Ground is dull: `shine` without all that a mirror does
    let sun = max(dot(normal, frame.to.xyz), 0.0) * in.slow.x * unshaded_at(in.fine, in.coarse);
    let sky = mix(frame.ground.rgb, frame.sky.rgb * 1.1, normal.y * 0.5 + 0.5) * face.w;
    var light = (sun * frame.sun.rgb + sky) * (colour.rgb * 1.6 + DULL);
    if colour.a > 0.01 {
        light += embers(smoothstep(0.62 - 0.62 * in.slow.z, 1.0, colour.a) * (0.25 + 0.75 * in.slow.z));
    }
    return vec4f(kept_light(hazy(light, between(in.slow.y, known(in.place.xy), in.place.z))), 1.0);
}

// What dull ground throws back in the colour of the light
const DULL: f32 = 0.012;

// The picture of the sun

struct Shade {
    matrix: mat4x4f,
    more: vec4f,
}

@group(0) @binding(0) var<uniform> sun: Shade;

@vertex
fn vs_land_shade(@builtin(vertex_index) number: u32, tile: Tile) -> @builtin(position) vec4f {
    let spot = spot_of(number, tile);
    let flat = place_of(spot) + tile.at.xy;
    return sun.matrix * vec4f(flat.x, stands(spot).x - tile.more.z, flat.y, 1.0);
}

// Water

struct Wet {
    @builtin(position) at: vec4f,
    @location(0) world: vec3f,
    @location(1) spot: vec2f,
    // As in `Point`: on the pictures of the sun, the sun that clouds let through, what the haze hides
    @location(2) fine: vec3f,
    @location(3) coarse: vec3f,
    @location(4) slow: vec2f,
}

fn wet(world: vec3f, spot: vec2f) -> Wet {
    let suns = suns_see(world, vec3f(0.0, 1.0, 0.0));
    return Wet(frame.matrix * vec4f(world, 1.0), world, spot, suns.fine, suns.coarse, vec2f(between_clouds(world), hidden(world)));
}

@vertex
fn vs_water(@builtin(vertex_index) number: u32, tile: Tile) -> Wet {
    let spot = spot_of(number, tile);
    let flat = place_of(spot) + tile.at.xy;
    var high = tile.more.z;
    if tile.more.w == 0.0 {
        high = stands(spot).y;
    }
    return wet(vec3f(flat.x, high + lifted(spot, tile.at.xy), flat.y), spot);
}

// Long waves roll over open water, in groups and never in quite straight rows: how high it stands, from about -1 to 1,
// and how that rises to the east and to the south
fn swell(q: vec2f, seconds: f32) -> vec3f {
    let bend = 4.0 * hills(q * 0.021 - 0.003 * seconds).x;
    let long = vec2f(0.359, 0.269);
    let a = dot(q, long) - 0.75 * seconds + bend;
    if !WAVES {
        return 0.6 * vec3f(sin(a), cos(a) * long);
    }
    let middle = vec2f(0.314, 0.623);
    let small = vec2f(0.983, -0.243);
    let b = dot(q, middle) - 0.95 * seconds + bend;
    let c = dot(q, small) - 1.15 * seconds - bend;
    let group = 0.4 + 1.2 * hills(q * 0.034 - 0.01 * seconds + 17.0).x;
    return group * vec3f(0.5 * sin(a) + 0.3 * sin(b) + 0.2 * sin(c),
        0.5 * cos(a) * long + 0.3 * cos(b) * middle + 0.2 * cos(c) * small);
}

// Where there is depth enough for them: not in brooks, and nowhere at a shore, or the land would be flooded
fn is_open(depth: f32) -> f32 {
    return smoothstep(0.8, 2.5, depth);
}

// So far from the eye, as in `land.rs`
const SWELL: f32 = 90.0;

// So much higher or lower the water stands because of them, near the eye (only there the net is fine enough),
// and not where the even sea around a map begins. Nets of neighbours may be of different kinds: only corners as far
// apart as in the coarsest have waves of their own, all others lie on the lines between them, or there would be gaps
fn lifted(spot: vec2f, moved: vec2f) -> f32 {
    if !WAVES || frame.eye.w == 0.0 {
        return 0.0;
    }
    let before = floor(spot / look.more.z) * look.more.z;
    let next = min(before + look.more.z, look.grid.zw);
    let part = (spot - before) / max(next - before, vec2f(1e-4));
    var lift = 0.0;
    for (var i = 0; i < 4; i++) {
        let other = vec2f(f32(i & 1), f32(i >> 1u));
        let share = mix(1.0 - part, part, other);
        if share.x * share.y > 0.0 {
            lift += share.x * share.y * lifted_at(mix(before, next, other), moved);
        }
    }
    return lift;
}

fn lifted_at(spot: vec2f, moved: vec2f) -> f32 {
    let flat = place_of(spot) + moved;
    let high = stands(spot);
    let far = distance(vec3f(flat.x, high.y, flat.y), frame.eye.xyz) / look.shallow.w;
    if far > SWELL {
        return 0.0;
    }
    var much = (1.0 - smoothstep(0.5 * SWELL, SWELL, far)) * is_open(high.y - high.x);
    if look.net.y == 0.0 {
        let edge = min(spot, look.grid.zw - spot) * look.grid.xy;
        much *= saturate(min(edge.x, edge.y) / 10.0);
    }
    return 0.14 * look.shallow.w * saturate(look.more.x) * much * swell(flat / look.shallow.w, frame.rays[0].w).x;
}

// The sea beyond the edge of a map that ends
@vertex
fn vs_sea(@location(0) world: vec3f, @location(1) depth: f32) -> Wet {
    return wet(world, vec2f(depth, 0.0));
}

// The wind drives waves of six sizes, each on its own way: how they rise
fn waves(at: vec2f, size: f32, seconds: f32) -> vec3f {
    var rise = vec3f(0.0);
    var r = at * 0.2;
    var way = vec2f(0.8, 0.6);
    var turned = vec2f(1.0, 0.0);
    var own = size - 2.32;
    for (var i = 0; i < 6; i++) {
        let part = 0.13 / (1.0 + 0.3 * f32(i));
        // Those smaller than a pixel only make it rough
        let seen = select(saturate(-0.6 - 1.2 * own), 0.0, !WAVES && i > 1);
        if seen > 0.0 {
            let one = hills_of(r + way * seconds * (0.22 + 0.09 * f32(i)), own).yz;
            // (back into the directions of the world)
            rise += vec3f(part * seen * vec2f(turned.x * one.x - turned.y * one.y, turned.y * one.x + turned.x * one.y), 0.0);
        }
        rise.z += part * (1.0 - seen);
        r = mat2x2f(0.62161, -0.78333, 0.78333, 0.62161) * r * 1.9;
        way = -way.yx * vec2f(1.0, -1.0);
        turned = mat2x2f(0.62161, 0.78333, -0.78333, 0.62161) * turned;
        own += 0.926;
    }
    return rise;
}

@fragment
fn fs_sea(in: Wet) -> @location(0) vec4f {
    // (its corners are too far away from each other for anything but where it is)
    let slow = vec2f(between_clouds(in.world), hidden(in.world));
    return water(in.world, in.spot.x, 0.0, vec2f(length(dpdx(in.world.xz)), length(dpdy(in.world.xz))), slow.x, slow.y);
}

@fragment
fn fs_water(in: Wet) -> @location(0) vec4f {
    let there = textureSampleLevel(depths, pictures, on_net(in.spot), 0.0).xy;
    let across = vec2f(length(dpdx(in.world.xz)), length(dpdy(in.world.xz)));
    if there.x <= 0.0 {
        return vec4f(0.0);
    }
    let sunny = in.slow.x * unshaded_at(in.fine, in.coarse);
    return water(in.world, there.x, there.y, across, sunny, in.slow.y);
}

// `depth` of it, how much it is in a `river` and not in the sea, how long a pixel is `across` it to
// the right and up, how much of the sun comes there and what the `haze` hides
fn water(p: vec3f, depth: f32, river: f32, across: vec2f, sunny: f32, haze: f32) -> vec4f {
    let q = p.xz / look.shallow.w;
    let seconds = frame.rays[0].w;
    let pixel = max(across.x, across.y);
    // Size of it for the hills: at a flat angle not as long as it is, or everything would be blurred
    let size = log2(max(min(across.x, across.y) * 1.5, pixel / 6.0));
    let own = size - log2(look.shallow.w);
    let wave_size = log2(pixel);
    let moved = waves(p.xz, wave_size, seconds);
    let rise = moved.xy;
    let lost = moved.z;
    let away = pixel / look.shallow.w;
    // (gone before its rows are as narrow as a pixel)
    var rolling = vec3f(0.0);
    // (a moor is no sea)
    let lively = saturate(look.more.x);
    let open = lively * is_open(depth) * (1.0 - river) * (1.0 - smoothstep(0.7, 2.2, away));
    if open > 0.0 {
        rolling = open * swell(q, seconds);
    }
    let shallow = saturate(depth / 0.8);
    let slope = rise + 0.3 * rolling.yz;
    let normal = normalize(vec3f(-slope.x, 1.0, -slope.y) * vec3f(0.35 + 0.65 * shallow, 1.0, 0.35 + 0.65 * shallow));
    let to_eye = normalize(frame.eye.xyz - p * frame.eye.w);
    let facing = max(dot(normal, to_eye), 0.02);
    // (less of a mirror than real water: its colour is what one wants to see)
    let back = 0.01 + 0.22 * to_fifth(1.0 - facing) * (1.0 - 0.6 * saturate(lost * 3.0));
    var mirrored = reflect(-to_eye, normal);
    mirrored.y = abs(mirrored.y);
    let sharp = mix(500.0, 40.0, saturate(lost * 4.0));
    let glitter = pow(max(dot(mirrored, frame.to.xyz), 0.0), sharp) * sharp * 0.012;
    var above = mix(frame.haze.rgb, frame.sky.rgb, sqrt(saturate(mirrored.y)));
    if WAVES && back > 0.03 {
        above = heaven(mirrored, 3);
    }
    let image = above + sunny * frame.sun.rgb * glitter / max(back, 0.02) * 0.06;

    // From turquoise over the sand to blue, in clouds, darker and lighter with the waves
    let cloud = hills_of(q * vec2f(0.075, 0.12) + 0.012 * seconds, own - 3.3).x * 0.6
        + hills_of(q * vec2f(0.26, 0.4) - 0.02 * seconds, own - 1.6).x * 0.4;
    let deep = smoothstep(0.6, 5.6, depth + 5.0 * (cloud - 0.5)) * (1.0 - 0.75 * river);
    // (by day about 1)
    let light = (0.35 + 0.65 * sunny) * (frame.sun.rgb * frame.to.y + frame.sky.rgb);
    let ripple = hills_of(q * vec2f(0.6, 1.0) + 40.0, own - 0.4).x;
    let far_off = smoothstep(0.09, 0.3, away);
    // At the coast rows of waves come in, one after the other, as far as it is shallow: about how far the shore is tells
    // where they are. What arrives runs up the beach and back
    var row = 0.0;
    var beach = 0.0;
    var back_again = 0.5;
    if depth < 1.9 {
        let arrives = seconds * 1.1 + hills(q * 0.11).x * 9.0;
        row = sin(depth / (0.35 * look.shallow.w) * 1.7 + arrives);
        beach = lively * (1.0 - river) * smoothstep(1.9, 0.9, depth) * smoothstep(0.05, 0.3, depth) * (1.0 - far_off);
        back_again = 0.5 - 0.5 * sin(arrives);
    }
    let wave = clamp(1.0 + 0.7 * rise.x + 0.5 * rise.y, 0.72, 1.3) * (0.86 + 0.28 * ripple)
        * (1.0 + 0.1 * rolling.x + 0.13 * beach * row);
    var colour = mix(look.shallow.rgb, look.water.rgb, deep) * wave * light;
    // (brooks are never deep, and one has to see them from far away)
    var hides = 1.0 - exp(-max(depth, 0.0) * look.water.w * (1.0 + 3.0 * river));

    // The sun on the ripples: thin white strokes that come and go, in swarms with calm water between
    let swarm = hills_of(q * vec2f(0.1, 0.17) + 0.03 * seconds + 7.0, own - 2.9).x * 0.55
        + hills_of(q * vec2f(0.34, 0.6) - 0.07 * seconds, own - 1.1).x * 0.45;
    // (from far away they are only a lighter blue)
    var stroke = 0.0;
    let swarming = smoothstep(0.34, 0.66, swarm);
    // (a stroke is where a wave is just so high, but never all of the line around it)
    let soft = clamp(1.1 * pixel, 0.03, 0.16);
    if !WAVES && far_off < 1.0 && swarming > 0.0 {
        let stretch = q * vec2f(1.7, 2.9) + rise * 2.5;
        let one = hills_of(mat2x2f(0.819, 0.574, -0.574, 0.819) * stretch + vec2f(0.4, 0.25) * seconds, own + 0.7).x;
        stroke = 0.85 * smoothstep(0.05 + soft, 0.05, abs(one - 0.5)) * smoothstep(0.42, 0.58, ripple) * swarming;
    }
    if WAVES && far_off < 1.0 && swarming > 0.0 {
        let bend = (hills_of(q * 0.31 + 0.05 * seconds, own - 1.7).yz) * 0.55;
        let small = hills_of(q * 1.3 - 0.06 * seconds + 23.0, own + 0.4).yz * 0.3;
        let stretch = q * vec2f(1.7, 2.9) + bend * 1.4 + rise * 0.9 + small;
        // (each on a grid turned another way, or one would see the grid)
        let one = hills_of(mat2x2f(0.819, 0.574, -0.574, 0.819) * stretch + vec2f(0.4, 0.25) * seconds, own + 0.7).x;
        let two = hills_of(mat2x2f(0.94, -0.342, 0.342, 0.94) * stretch * 1.45 - vec2f(0.4, 0.2) * seconds + 3.0, own + 1.2).x;
        let three = hills_of(mat2x2f(0.707, -0.707, 0.707, 0.707) * stretch * 1.1 + vec2f(-0.3, 0.3) * seconds + 11.0, own + 0.8).x;
        let lines = max(smoothstep(0.045 + soft, 0.045, abs(one - 0.5)) * smoothstep(0.5, 0.62, two),
            smoothstep(0.035 + soft, 0.035, abs(three - 0.52)) * smoothstep(0.54, 0.44, two));
        stroke = 0.85 * lines * swarming;
    }
    let sparkle = mix(stroke, mix(0.24, 0.08, smoothstep(0.25, 0.9, away)) * smoothstep(0.4, 0.85, swarm), far_off) * (0.25 + 0.75 * sunny);

    // Foam at the shore: a line that comes and goes, and what the last wave left; and a little on waves that break
    var foam = 0.0;
    // (deeper than the line gets there are only waves that break)
    if depth < 0.34 || (depth < 1.3 && beach > 0.0) {
        let mess = hills_of(q * 2.1 + rise * 2.0, own + 1.1).x * 0.6 + hills_of(q * 5.3 - seconds * 0.1, own + 2.4).x * 0.4;
        let reach = 0.08 + 0.17 * back_again;
        let line = smoothstep(0.09, 0.0, abs(depth - reach)) + 0.7 * smoothstep(reach, 0.0, depth);
        foam = saturate(line * smoothstep(0.4, 0.62, mess)) * (0.75 - 0.5 * river);
        let breaks = smoothstep(0.75, 0.97, row) * smoothstep(1.3, 0.7, depth) * smoothstep(0.46, 0.62, hills(q * 0.37 + 0.04 * seconds).x);
        foam = max(foam, 0.5 * beach * breaks * smoothstep(0.36, 0.6, mess));
    }

    colour = colour * (1.0 - back) + image * back;
    hides = 1.0 - (1.0 - hides) * (1.0 - back);
    let white = saturate(max(foam, sparkle * 0.85)) * look.more.x;
    colour = mix(colour * hides, vec3f(0.93, 0.98, 1.0) * light, white);
    hides = mix(hides, 1.0, white);
    // Where it ends it is thin
    let thin = saturate((depth - 0.14 * back_again * lively * (1.0 - river)) / 0.05);
    let air = between(haze, known(p.xz), low(p));
    colour = colour * air.x + frame.haze.rgb * hides * air.y;
    // (the light of what is below is already as it is kept: so is this)
    return vec4f(kept_light(colour / max(hides, 0.001)) * hides, hides) * thin;
}

// Grass: each tuft some blades, made up here. They are so thin that light at their corners is enough

struct Blade {
    @builtin(position) at: vec4f,
    // As the viewer sees it: first what does not come from its own colour
    @location(0) mirror: vec3f,
    @location(1) light: vec3f,
    @location(2) colour: vec3f,
    // Where on a blossom, from its middle; beyond 2: a blade
    @location(3) petal: vec2f,
}

const BLADES: u32 = 7u;
// Further away than these parts of where the last tuft stands only the first 4 blades of a tuft are
// left, then 2 (as in `land.rs`)
const FEWER: vec2f = vec2f(0.22, 0.45);

@vertex
fn vs_grass(
    @builtin(vertex_index) number: u32,
    @location(0) place: vec3f,
    // w: is there a flower?
    @location(1) normal: vec4f,
    // Any number, how high, how dry, how early this one is left out
    @location(2) kind: vec4f,
) -> Blade {
    let blade = number / 5u;
    let point = number % 5u;
    let seconds = frame.rays[0].w;
    let far = distance(place, frame.eye.xyz) * frame.eye.w;
    let share = 1.0 - smoothstep(look.grass.y, look.grass.z, far);
    // (and one right before the eye would hide everything)
    let here = saturate((share - kind.w) * 6.0) * mix(1.0, smoothstep(0.5, 1.6, far), frame.eye.w);
    let n = dice(vec2i(i32(kind.x * 255.0) + i32(floor(place.x * 97.0)), i32(blade) + i32(floor(place.z * 89.0)) * 11));
    let one = f32(n & 0xffu) / 255.0;
    let two = f32(n >> 8u & 0xffu) / 255.0;
    let three = f32(n >> 16u & 0xffu) / 255.0;
    let turn = one * 6.2831853;
    let out = vec3f(cos(turn), 0.0, sin(turn));
    let side = vec3f(-out.z, 0.0, out.x);
    let fewer = smoothstep(FEWER * 0.7, FEWER, vec2f(far / look.grass.z));
    let flower = blade == BLADES;
    let left_out = select(select(0.0, fewer.y, blade > 1u), fewer.x, blade > 3u && !flower);
    let high = look.grass.x * kind.y * (0.55 + 0.6 * two) * here * select(1.0 - left_out, 1.0, flower);

    // Roots and half of the height left and right, and the tip
    let up = select(f32(point / 2u) * 0.5, 1.0, point == 4u);
    let left = select(1.0, -1.0, point % 2u == 1u) * select(1.0, 0.0, point == 4u);
    // Fewer blades are wider ones
    let wide = look.grass.w * (1.0 - 0.45 * up) / sqrt(max(share, 0.12)) * mix(mix(1.0, 1.5, fewer.x), 2.4, fewer.y) * (1.0 - left_out);
    let gust = hills(place.xz * 0.09 - vec2f(0.75, 0.25) * seconds * 0.55).x;
    let bend = (0.25 + 0.55 * three) * up * up;
    let blown = (gust * 0.75 + 0.07 * sin(seconds * 4.0 + turn)) * up * up;
    var at = place + out * (0.18 * three + bend * high) * look.grass.x * 1.6 + side * left * wide
        + vec3f(0.8, 0.0, 0.3) * blown * high;
    at.y += high * up * (1.0 - 0.3 * bend);
    let ground = normal.xyz;
    var facing = normalize(ground * 1.6 + out * 0.5 * (1.0 - up) + vec3f(0.0, 0.4, 0.0));
    // As the ground is painted where it grows: from far away one sees no tufts, only a meadow
    let uv = place.xz * look.paint[0].xy;
    let c = corners(uv);
    let most = select(select(2, 1, c.much.y > c.much.z), 0, c.much.x > max(c.much.y, c.much.z));
    let kind_of = select(0, STEPPE, kind.z > 0.3 + 0.5 * three);
    var colour = textureSampleLevel(painted, pictures, uv + c.shift[most], kind_of, 1.5).rgb * tone(place.xz, -4.0);
    colour *= mix(1.0, mix(0.55, 1.45, up), share) * (0.85 + 0.3 * two);
    var petal = vec2f(9.0);

    if flower {
        // Four corners of a small blossom on top
        let quad = vec2f(f32(point & 1u), f32(point >> 1u & 1u)) * 2.0 - 1.0;
        let shown = normal.w * here * step(f32(point), 3.5);
        let size = (0.035 + 0.02 * one) * look.grass.x * 2.0 * shown * (1.0 - fewer.y);
        petal = quad;
        at = place + vec3f(0.8, 0.0, 0.3) * gust * 0.75 * high;
        at.y += high * 0.95;
        at += vec3f(quad.x, 0.25 * quad.x, quad.y) * size;
        facing = normalize(vec3f(0.1, 1.0, 0.1));
        let which = kind.x * 5.0;
        colour = select(select(select(select(vec3f(0.35, 0.18, 0.75), vec3f(0.85, 0.6, 0.05), which < 4.0),
            vec3f(0.75, 0.06, 0.05), which < 2.6), vec3f(0.75, 0.3, 0.55), which < 2.2), vec3f(0.9, 0.9, 0.85), which < 1.8);
    }
    // Little light comes down to the roots
    let rise = select(max(up, 1.0 - share), 1.0, flower);
    let stuff = Stuff(facing, colour, 0.75, 0.0, 0.35 + 0.65 * rise, 0.55 * rise, sunlight(at, facing));
    let all = shine(at, stuff);
    let there = air(at);
    return Blade(frame.matrix * vec4f(at, 1.0), hazy(all.mirror, there), all.matt * there.x, colour, petal);
}

@fragment
fn fs_grass(in: Blade) -> @location(0) vec4f {
    var colour = in.colour;
    if in.petal.x < 2.0 {
        // Five petals around a yellow middle
        let far = length(in.petal);
        if far > 0.68 + 0.3 * cos(atan2(in.petal.y, in.petal.x) * 5.0) {
            discard;
        }
        colour = mix(vec3f(0.7, 0.42, 0.03), colour * (0.7 + 0.4 * far), smoothstep(0.18, 0.3, far));
    }
    return vec4f(kept_light(colour * in.light + in.mirror), 1.0);
}

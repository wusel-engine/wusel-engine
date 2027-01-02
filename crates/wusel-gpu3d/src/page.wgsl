// SPDX-License-Identifier: GPL-3.0-or-later

// The ground as it is seen in any light, drawn once for a page and then only looked at.

struct Page {
    @builtin(position) at: vec4f,
    // Spot of its left upper corner (without the edge), fields from there to the right one, size
    // of a dot in the world
    @location(0) @interpolate(flat) start: vec4f,
    // How far the map is moved; dots of the edge, and between the edges
    @location(1) @interpolate(flat) more: vec4f,
}

@vertex
fn vs_page(@builtin(vertex_index) i: u32, @location(0) start: vec4f, @location(1) more: vec4f) -> Page {
    return Page(vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, 0.0, 1.0), start, more);
}

struct Baked {
    // As light, 1 / 1.6 of it; alpha: how close the middle of a crack with lava is
    @location(0) colour: vec4f,
    // Where it looks to the east and the south, roughness, openness
    @location(1) face: vec4f,
}

// The painted picture is never turned: its strokes lie from left to right
fn paint(uv: vec2f, dx: vec2f, dy: vec2f, layer: i32) -> vec3f {
    let c = corners(uv);
    var colour = vec3f(0.0);
    var sum = 0.0;
    for (var i = 0; i < 3; i++) {
        if c.much[i] > 0.04 {
            colour += c.much[i] * textureSampleGrad(painted, pictures, uv + c.shift[i], layer, dx, dy).rgb;
            sum += c.much[i];
        }
    }
    return colour / sum;
}

// From above, or from the side on a cliff, where it would be stretched: how much of each of three ways
fn sides_of(normal: vec3f, layer: i32) -> vec3f {
    if look.layers[layer].w > 0.5 {
        return vec3f(0.0, 1.0, 0.0);
    }
    var sides = pow(abs(normal), vec3f(5.0));
    sides *= step(vec3f(0.08), sides / (sides.x + sides.y + sides.z));
    return sides / (sides.x + sides.y + sides.z);
}

// To the right and down on a picture that is seen from there
fn right_of(side: i32) -> vec3f {
    return select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), side == 0);
}

fn down_of(side: i32) -> vec3f {
    return select(vec3f(0.0, -1.0, 0.0), vec3f(0.0, 0.0, 1.0), side == 1);
}

// The place and its neighbours on the ground's picture as seen from a side
struct Seen {
    uv: vec2f,
    dx: vec2f,
    dy: vec2f,
}

struct Where {
    p: vec3f,
    px: vec3f,
    py: vec3f,
    normal: vec3f,
}

fn seen_from(here: Where, side: i32) -> Seen {
    let u = right_of(side);
    let v = down_of(side);
    return Seen(vec2f(dot(here.p, u), dot(here.p, v)), vec2f(dot(here.px, u), dot(here.px, v)), vec2f(dot(here.py, u), dot(here.py, v)));
}

// How high ground number `layer` stands out there
fn height_of(here: Where, layer: i32) -> f32 {
    let often = look.layers[layer].x;
    let sides = sides_of(here.normal, layer);
    var height = 0.0;
    for (var i = 0; i < 3; i++) {
        if sides[i] > 0.0 {
            let s = seen_from(here, i);
            height += sides[i] * textureSampleGrad(colours, pictures, s.uv * often, layer, s.dx * often, s.dy * often).a;
        }
    }
    return height;
}

struct Layer {
    colour: vec3f,
    // Which way the bumps lean in the world
    lean: vec3f,
    rough: f32,
    open: f32,
}

fn on_ground(here: Where, layer: i32, fine: f32) -> Layer {
    let stuff = look.layers[layer];
    let across = look.paint[layer].xy;
    let sides = sides_of(here.normal, layer);
    var out = Layer(vec3f(0.0), vec3f(0.0), 0.0, 0.0);
    for (var i = 0; i < 3; i++) {
        if sides[i] > 0.0 {
            let s = seen_from(here, i);
            let c = textureSampleGrad(colours, pictures, s.uv * stuff.x, layer, s.dx * stuff.x, s.dy * stuff.x).rgb;
            let b = textureSampleGrad(bumps, pictures, s.uv * stuff.x, layer, s.dx * stuff.x, s.dy * stuff.x);
            let grain = clamp(dot(c, vec3f(0.3, 0.6, 0.1)) / stuff.z, 0.25, 2.2);
            out.colour += sides[i] * paint(s.uv * across, s.dx * across, s.dy * across, layer) * mix(1.0, grain, fine * look.paint[layer].z);
            let rise = (b.xy * 2.0 - 1.0) * vec2f(-1.0, 1.0);
            out.lean += sides[i] * (right_of(i) * rise.x + down_of(i) * rise.y);
            out.rough += sides[i] * b.z;
            out.open += sides[i] * b.w;
        }
    }
    out.lean *= stuff.y * (0.35 + 0.65 * fine);
    return out;
}

// How much there is of each kind of ground
struct Kinds {
    a: vec4f,
    b: vec4f,
    c: vec4f,
}

fn most_of(v: vec4f) -> f32 {
    return max(max(v.x, v.y), max(v.z, v.w));
}

fn least_of(v: vec4f) -> f32 {
    return min(min(v.x, v.y), min(v.z, v.w));
}

struct Taken {
    layer: i32,
    height: f32,
    // Of what is higher more is seen
    much: f32,
}

const NUMBERS = vec4f(0.0, 1.0, 2.0, 3.0);

// The number of the kind there is most of, and how much; there is nothing if that is 0
fn first_of(k: Kinds) -> vec2f {
    const NONE = vec4f(99.0);
    let most = max(most_of(k.a), max(most_of(k.b), most_of(k.c)));
    if most <= 0.03 {
        return vec2f(0.0);
    }
    let number = min(least_of(select(NONE, NUMBERS, k.a == vec4f(most))),
        min(least_of(select(NONE, NUMBERS + 4.0, k.b == vec4f(most))), least_of(select(NONE, NUMBERS + 8.0, k.c == vec4f(most)))));
    return vec2f(number, most);
}

fn without(k: Kinds, number: f32) -> Kinds {
    return Kinds(select(k.a, vec4f(0.0), NUMBERS == vec4f(number)), select(k.b, vec4f(0.0), NUMBERS + 4.0 == vec4f(number)),
        select(k.c, vec4f(0.0), NUMBERS + 8.0 == vec4f(number)));
}

// Takes away the kind there is most of
fn take(left: ptr<function, Kinds>, here: Where) -> Taken {
    let first = first_of(*left);
    if first.y == 0.0 {
        return Taken(0, 1.0, 0.0);
    }
    *left = without(*left, first.x);
    let layer = i32(first.x);
    let height = height_of(here, layer);
    return Taken(layer, height, first.y * (0.35 + height));
}

// How trodden the ground is there, and how much of it has stones; `dot`: size of a dot in fields
fn worn(spot: vec2f, dot: f32) -> vec2f {
    let at = (home(spot) + 0.5 / look.net.w) * look.net.w / vec2f(textureDimensions(roads));
    return textureSampleLevel(roads, pictures, at, log2(max(dot * look.net.w, 1.0))).rg;
}

// Colour of a road paved with stones as large as a foot, no two quite alike. `dot`: its size in the world; if it is
// too large for stones, all have the same colour
fn paving(p: vec2f, dot: f32) -> vec3f {
    const PLAIN = vec3f(0.235, 0.245, 0.262);
    let clear = smoothstep(0.18, 0.06, dot / look.shallow.w);
    if clear <= 0.0 {
        return PLAIN;
    }
    let q = p / (0.3 * look.shallow.w);
    let cell = vec2i(floor(q));
    // The two stones whose middles are nearest
    var near = vec2f(9.0);
    var which = 0u;
    for (var i = 0; i < 9; i++) {
        let other = cell + vec2i(i % 3, i / 3) - 1;
        let n = dice(other);
        let off = vec2f(other) + 0.2 + 0.6 * vec2f(f32(n & 0xffu), f32(n >> 8u & 0xffu)) / 255.0 - q;
        let far = length(off);
        if far < near.x {
            near = vec2f(far, near.x);
            which = n;
        } else if far < near.y {
            near.y = far;
        }
    }
    // Earth in the gaps, and each is round above
    let stone = smoothstep(0.05, 0.05 + max(0.16, 3.0 * dot / look.shallow.w), near.y - near.x);
    let own = 0.82 + 0.36 * f32(which >> 16u & 0xffu) / 255.0;
    let warm = f32(which >> 24u) / 255.0;
    let top = PLAIN * own * mix(vec3f(0.96, 1.0, 1.06), vec3f(1.1, 1.02, 0.9), warm) * (1.14 - 0.3 * near.x);
    return mix(PLAIN, mix(vec3f(0.085, 0.075, 0.055), top, stone), clear);
}

// What is withered has the same shapes in other colours: grass the darkest, snow as before
fn withered(colour: vec3f, dead: f32, turf: f32, snow: f32) -> vec3f {
    let grey = mix(vec3f(dot(colour, vec3f(0.3, 0.55, 0.15))), colour, 0.38);
    return mix(colour, grey * mix(vec3f(0.58, 0.59, 0.42), vec3f(0.24, 0.215, 0.22), turf), dead * (1.0 - snow));
}

// Cracks through which lava glows: how close their middle is
fn veins(p: vec2f, size: f32) -> f32 {
    let q = p / look.shallow.w;
    let at = q + 1.6 * vec2f(hills_of(q * 0.6 + 3.0, size - 0.7).x, hills_of(q.yx * 0.6 + 47.0, size - 0.7).x)
        + 0.4 * vec2f(hills_of(q * 2.3, size + 1.2).x, hills_of(q.yx * 2.3 + 11.0, size + 1.2).x);
    let turned = mat2x2f(0.8, 0.6, -0.6, 0.8) * at;
    let crack = min(abs(hills_of(at * 0.21, size - 2.2).x - 0.5), abs(hills_of(turned * 0.33 + 19.0, size - 1.6).x - 0.5) * 1.5);
    return saturate(1.0 - crack / 0.08);
}

// The border between two kinds, where there is something of both (a little is always left: where all kinds
// were torn away the ground would be black)
fn ragged(much: vec4f, rag: vec4f) -> vec4f {
    let torn = max(much + 2.2 * much * (1.0 - much) * rag, 0.15 * much);
    return select(much, torn, (much > vec4f(0.01)) & (much < vec4f(0.99)));
}

@fragment
fn fs_page(in: Page) -> Baked {
    let spot = in.start.xy + (in.at.xy - in.more.z) / in.more.w * in.start.z;
    let ground = stands(spot);
    let flat_place = place_of(spot) + in.more.xy;
    let p = vec3f(flat_place.x, ground.x, flat_place.y);
    let px = dpdx(p);
    let py = dpdy(p);
    let on_it = on_net(spot);
    let face = textureSampleLevel(faces, pictures, on_it, 0.0);
    let flat = vec3f(face.x, sqrt(max(1.0 - dot(face.xy, face.xy), 0.01)), face.y);
    let mix_a = textureSampleLevel(mixes, pictures, on_it, 0, 0.0);
    let mix_b = textureSampleLevel(mixes, pictures, on_it, 1, 0.0);
    let mix_c = textureSampleLevel(mixes, pictures, on_it, 2, 0.0);
    var a = mix_a;
    var b = mix_b;
    // (y: the path; z and w, the floor of a wood and the cliff, are only made here)
    var c = vec4f(mix_c.xy, 0.0, 0.0);
    // How large a dot is there: the finer, the more is seen of the fine picture
    let pixel = in.start.w;
    let fine = 1.0 - 0.75 * smoothstep(0.008, 0.06, pixel);
    let size = log2(pixel / look.shallow.w);

    let roads_here = worn(spot, pixel / look.grid.x);
    let on = roads_here.x;
    // (on bare earth a road is the darker track)
    let track = (on - roads_here.y) * smoothstep(0.2, 0.6, c.y);
    a *= 1.0 - on;
    b *= 1.0 - on;
    c = vec4f(c.xy * (1.0 - on) + vec2f(0.0, on), 0.0, 0.0);
    // Borders are ragged
    let q = p.xz / look.shallow.w;
    let rag = vec2f(hills_of(q * 0.8, size - 0.3).x * 0.9 + hills_of(q * 2.3, size + 1.2).x * 0.7 + hills_of(q * 6.1, size + 2.6).x * 0.4,
        hills_of(q.yx * 0.7 + 31.0, size - 0.5).x * 0.9 + hills_of(q.yx * 2.1, size + 1.1).x * 0.7 + hills_of(q.yx * 5.7, size + 2.5).x * 0.4) - 1.0;
    a = ragged(a, rag.xyxy);
    b = ragged(b, rag.xyxy);
    c = ragged(c, rag.xyxy);
    let below_trees = mix_c.z;
    let wood = smoothstep(0.25, 0.8, below_trees + 0.25 * rag.x) * 0.8;
    c.z = a.x * wood;
    a.x -= c.z;
    // Darker grass in patches, and earth where feet or rain took it
    if a.x > 0.0 {
        let dark = hills_of(q * vec2f(0.13, 0.19) + 17.0, size - 2.6).x * 0.62 + hills_of(q * vec2f(0.5, 0.8), size - 0.6).x * 0.38 + 0.08 * rag.y;
        let other = a.x * smoothstep(0.62, 0.78, dark) * 0.45;
        a.x -= other;
        c.z += other;
        let bare_spot = hills_of(q * vec2f(0.27, 0.42) + 71.0, size - 1.5).x * 0.75 + hills_of(q * 0.07 + 13.0, size - 3.8).x * 0.35 + 0.08 * rag.x;
        let bald = a.x * smoothstep(0.915, 0.94, bare_spot) * look.more.y;
        a.x -= bald;
        c.y += bald;
    }
    let world_size = log2(pixel);
    if b.y > 0.0 {
        let cliff = smoothstep(0.35, 0.65, hills_of(p.xz * 0.13 + p.y * 0.09, world_size - 2.9).x + 0.15 * rag.y);
        c.w = b.y * cliff;
        b.y -= c.w;
    }
    // Where a meadow is too steep, rock is seen
    let bare = a.x * smoothstep(0.72, 0.55, flat.y + 0.08 * rag.x) * 0.8;
    a.x -= bare;
    b.y += bare;

    // What is higher lies over the rest: stones stand out of the sand between them. More than four
    // kinds are not seen in one place
    let here = Where(p, px, py, flat);
    var left = Kinds(a, b, c);
    let first = take(&left, here);
    let second = take(&left, here);
    let third = take(&left, here);
    let fourth = take(&left, here);
    let layers = vec4i(first.layer, second.layer, third.layer, fourth.layer);
    let heights = vec4f(first.height, second.height, third.height, fourth.height);
    let taken = vec4f(first.much, second.much, third.much, fourth.much);
    let much = max(taken - 0.7 * most_of(taken), vec4f(0.0));
    var colour = vec3f(0.0);
    var lean = vec3f(0.0);
    var rough = 0.0;
    var open = 0.0;
    var glow = 0.0;
    var grassy = 0.0;
    let sum = dot(much, vec4f(1.0));
    let green = tone(p.xz, size);
    let grey = 0.9 + 0.2 * hills_of(p.xz / 11.0 + p.y * 0.05, world_size - 3.5).x;
    for (var i = 0; i < 4; i++) {
        let m = much[i];
        if m > 0.0 {
            let number = layers[i];
            let layer = on_ground(here, number, fine);
            let grass = number < 2 || number == WOOD;
            colour += m * layer.colour * select(vec3f(grey), green, grass);
            lean += m * layer.lean;
            rough += m * layer.rough;
            open += m * layer.open;
            grassy += select(0.0, m, grass);
            if number == LAVA {
                glow = m * veins(p.xz, size);
            }
        }
    }
    let part = 1.0 / max(sum, 1e-4);
    colour *= part;
    open *= part;
    // Turf ends with an edge that throws a little shade
    let turf = grassy * part;
    colour *= 1.0 - 0.5 * smoothstep(0.0, 0.25, turf) * smoothstep(0.85, 0.3, turf);

    colour *= 1.0 - 0.5 * track;
    let paved = smoothstep(0.3, 0.6, roads_here.y + 0.12 * rag.y);
    if paved > 0.0 {
        colour = mix(colour, paving(p.xz, pixel), paved);
    }
    let snow = dot(much * part, select(vec4f(0.0), vec4f(1.0), layers == vec4i(SNOW)));
    colour = withered(colour, smoothstep(0.2, 0.8, mix_c.w + 0.25 * rag.x), turf, snow);

    // Wet ground, as high as a wave comes, is darker and shines; so does what stands in the hollows
    // of a swamp
    let moist = saturate(1.0 - (ground.x - ground.y) / max(0.12 * look.grid.x, 0.25));
    let wet = moist * moist;
    let height = least_of(select(vec4f(1.0), heights, (layers == vec4i(2)) & (taken > vec4f(0.0))));
    let puddle = smoothstep(0.42, 0.3, height) * mix_a.z;
    colour *= mix(1.0, 0.62, max(wet, puddle));
    // (a meadow is no mirror: its blades stand)
    rough = mix(mix(max(rough * part, 0.6), 1.0, turf), 0.15, max(wet * 0.5, puddle));
    // From far away slopes are painted steeper than they are
    let more = mix(0.9, 1.5, smoothstep(0.01, 0.055, pixel));
    let steep = normalize(flat * vec3f(more, 1.0, more));
    let bent = normalize(steep - (lean - flat * dot(lean, flat)) * part * (1.0 - 0.9 * puddle));

    open = (0.45 + 0.55 * open) * face.w * (1.0 - 0.2 * smoothstep(0.2, 0.9, below_trees));
    return Baked(vec4f(colour / 1.6, glow * part), vec4f(bent.xz * 0.5 + 0.5, rough, open));
}

// The same for a card with little time: only the two kinds there are most of, each seen from one side, and no
// bumps. How large a dot is on a picture is the same all over a page; phones are much faster when they are told
// that than when they are told how far its neighbours are away.

// The painted picture, mostly only one piece of it
fn paint_once(uv: vec2f, layer: i32, level: f32) -> vec3f {
    let skewed = mat2x2f(1.0, 0.0, -0.57735027, 1.15470054) * (uv * 1.6);
    let base = vec2i(floor(skewed));
    let part = fract(skewed);
    let last = 1.0 - part.x - part.y;
    let s = step(0.0, -last);
    let k = 2.0 * s - 1.0;
    let near = max(vec3f(-last * k, s - part.y * k, s - part.x * k), vec3f(0.0));
    let most = max(near.x, max(near.y, near.z));
    let much = max(near - 0.8 * most, vec3f(0.0));
    let si = i32(s);
    var colour = vec3f(0.0);
    if much.x > 0.0 {
        colour += much.x * textureSampleLevel(painted, pictures, uv + piece(base + si), layer, level).rgb;
    }
    if much.y > 0.0 {
        colour += much.y * textureSampleLevel(painted, pictures, uv + piece(base + vec2i(si, 1 - si)), layer, level).rgb;
    }
    if much.z > 0.0 {
        colour += much.z * textureSampleLevel(painted, pictures, uv + piece(base + vec2i(1 - si, si)), layer, level).rgb;
    }
    return colour / (much.x + much.y + much.z);
}

fn piece(corner: vec2i) -> vec2f {
    let n = dice(corner);
    return vec2f(f32(n >> 8u & 0xfffu), f32(n >> 20u)) / 4095.0;
}

// Colour and height of a kind of ground, from above or from a side; `level`: how large a dot is there (its logarithm)
fn ground_once(above: vec2f, side: vec2f, layer: i32, level: f32, fine: f32) -> vec4f {
    let stuff = look.layers[layer];
    let often = look.paint[layer];
    let uv = select(side, above, stuff.w > 0.5);
    let c = textureSampleLevel(colours, pictures, uv * stuff.x, layer, level + log2(stuff.x * f32(textureDimensions(colours).x)));
    let grain = clamp(dot(c.rgb, vec3f(0.3, 0.6, 0.1)) / stuff.z, 0.25, 2.2);
    let large = level + 0.5 * log2(often.x * often.y) + log2(f32(textureDimensions(painted).x));
    return vec4f(paint_once(uv * often.xy, layer, large) * mix(1.0, grain, fine * often.z), c.a);
}

@fragment
fn fs_page_once(in: Page) -> Baked {
    let spot = in.start.xy + (in.at.xy - in.more.z) / in.more.w * in.start.z;
    let ground = stands(spot);
    let place = place_of(spot) + in.more.xy;
    let on_it = on_net(spot);
    let face = textureSampleLevel(faces, pictures, on_it, 0.0);
    let flat = vec3f(face.x, sqrt(max(1.0 - dot(face.xy, face.xy), 0.01)), face.y);
    let mix_c = textureSampleLevel(mixes, pictures, on_it, 2, 0.0);
    let pixel = in.start.w;
    let fine = 1.0 - 0.75 * smoothstep(0.008, 0.06, pixel);
    let world_size = log2(pixel);
    let size = world_size - log2(look.shallow.w);

    let roads_here = worn(spot, pixel / look.grid.x);
    let on = roads_here.x;
    let track = (on - roads_here.y) * smoothstep(0.2, 0.6, mix_c.y);
    let q = place / look.shallow.w;
    let rag = vec2f(hills_of(q * 2.3, size + 1.2).x, hills_of(q.yx * 0.7 + 31.0, size - 0.5).x) * 2.0 - 1.0;
    let mix_a = textureSampleLevel(mixes, pictures, on_it, 0, 0.0);
    var a = ragged(mix_a * (1.0 - on), rag.xyxy);
    var b = ragged(textureSampleLevel(mixes, pictures, on_it, 1, 0.0) * (1.0 - on), rag.xyxy);
    var c = ragged(vec4f(mix_c.xy * (1.0 - on) + vec2f(0.0, on), 0.0, 0.0), rag.xyxy);
    c.z = a.x * smoothstep(0.25, 0.8, mix_c.z + 0.25 * rag.x) * 0.8;
    a.x -= c.z;
    if b.y > 0.0 {
        c.w = b.y * smoothstep(0.35, 0.65, hills_of(place * 0.13 + ground.x * 0.09, world_size - 2.9).x + 0.15 * rag.y);
        b.y -= c.w;
    }
    let bare = a.x * smoothstep(0.72, 0.55, flat.y + 0.08 * rag.x) * 0.8;
    a.x -= bare;
    b.y += bare;

    let n = abs(flat);
    let side = select(vec2f(select(place.x, place.y, n.x > n.z), -ground.x), place, n.y > 0.8 * max(n.x, n.z));
    let kinds = Kinds(a, b, c);
    let first = first_of(kinds);
    let second = first_of(without(kinds, first.x));
    let layers = vec2i(vec2f(first.x, second.x));
    let one = ground_once(place, side, layers.x, world_size, fine);
    var two = vec4f(0.0, 0.0, 0.0, 1.0);
    if second.y > 0.0 {
        two = ground_once(place, side, layers.y, world_size, fine);
    }
    let taken = vec2f(first.y, second.y) * (0.35 + vec2f(one.a, two.a));
    var much = max(taken - 0.7 * max(taken.x, taken.y), vec2f(0.0));
    much /= max(much.x + much.y, 1e-4);
    let grassy = select(vec2f(0.0), vec2f(1.0), (layers < vec2i(2)) | (layers == vec2i(WOOD)));
    let green = tone(place, size);
    let grey = 0.9 + 0.2 * hills_of(place / 11.0 + ground.x * 0.05, world_size - 3.5).x;
    var colour = much.x * one.rgb * mix(vec3f(grey), green, grassy.x) + much.y * two.rgb * mix(vec3f(grey), green, grassy.y);
    let turf = dot(much, grassy);
    colour *= (1.0 - 0.5 * smoothstep(0.0, 0.25, turf) * smoothstep(0.85, 0.3, turf)) * (1.0 - 0.5 * track);
    let paved = smoothstep(0.3, 0.6, roads_here.y + 0.12 * rag.y);
    if paved > 0.0 {
        colour = mix(colour, paving(place, pixel), paved);
    }
    let snow = dot(much, select(vec2f(0.0), vec2f(1.0), layers == vec2i(SNOW)));
    colour = withered(colour, smoothstep(0.2, 0.8, mix_c.w + 0.25 * rag.x), turf, snow);
    var glow = 0.0;
    let lava = dot(much, select(vec2f(0.0), vec2f(1.0), layers == vec2i(LAVA)));
    if lava > 0.0 {
        glow = lava * veins(place, size);
    }

    let moist = saturate(1.0 - (ground.x - ground.y) / max(0.12 * look.grid.x, 0.25));
    let wet = moist * moist;
    let height = select(1.0, select(two.a, one.a, layers.x == 2), layers.x == 2 || (layers.y == 2 && second.y > 0.0));
    let puddle = smoothstep(0.42, 0.3, height) * mix_a.z;
    colour *= mix(1.0, 0.62, max(wet, puddle));
    let more = mix(0.9, 1.5, smoothstep(0.01, 0.055, pixel));
    let steep = normalize(flat * vec3f(more, 1.0, more));
    let open = 0.945 * face.w * (1.0 - 0.2 * smoothstep(0.2, 0.9, mix_c.z));
    return Baked(vec4f(colour / 1.6, glow), vec4f(steep.xz * 0.5 + 0.5, mix(mix(0.8, 1.0, turf), 0.15, max(wet * 0.5, puddle)), open));
}

// A page at half its size

@group(0) @binding(0) var large_colour: texture_2d<f32>;
@group(0) @binding(1) var large_face: texture_2d<f32>;
@group(0) @binding(2) var soft: sampler;

@vertex
fn vs_half(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_half(@builtin(position) at: vec4f) -> Baked {
    let uv = at.xy * 2.0 / vec2f(textureDimensions(large_colour));
    return Baked(textureSampleLevel(large_colour, soft, uv, 0.0), textureSampleLevel(large_face, soft, uv, 0.0));
}

struct Globals { view: mat4x4<f32>, smoothed: vec4<f32>, waters: array<vec4<f32>, 16>, seas: array<vec4<f32>, 2> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var pages: texture_2d_array<f32>;
@group(0) @binding(2) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) page: u32,
    @location(2) diffuse: vec3<f32>,
    @location(3) spec: vec3<f32>,
    @location(4) @interpolate(flat) smoothed: f32,
};

@vertex
fn vs(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) page: u32,
      @location(3) diffuse: vec3<f32>, @location(4) spec: vec3<f32>) -> VsOut {
    var o: VsOut;
    o.pos = g.view * vec4<f32>(p, 0.0, 1.0);
    o.uv = uv;
    o.page = page;
    o.diffuse = diffuse;
    o.spec = spec;
    o.smoothed = g.smoothed.x;
    return o;
}

/// Linear light of a shown colour.
fn light(s: vec3<f32>) -> vec3<f32> {
    return select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
}

/// A page at a place; `page`: 256 times the hexagon on it, from 1 on, more.
fn read(at: vec2<f32>, page: u32, dx: vec2<f32>, dy: vec2<f32>, smoothed: f32) -> vec3<f32> {
    var uv = at;
    let cell = (page >> 8u) & 127u;
    if cell > 0u {
        // The 16 hexagons of a page lie side by side: whoever reads at the edge of one stays so far
        // inside that nothing of the next one is mixed in (half a pixel of the page, and with smooth
        // ones as much as one of the screen covers).
        let size = f32(textureDimensions(pages).x);
        let covered = max(length(dx), length(dy)) * smoothed;
        let inside = min(max(0.5 / size, covered), 0.0625);
        let corner = vec2<f32>(f32((cell - 1u) & 3u), f32((cell - 1u) >> 2u)) * 0.25;
        uv = clamp(uv, corner + inside, corner + 0.25 - inside);
    }
    return textureSampleGrad(pages, samp, uv, page & 255u, dx, dy).rgb;
}

/// pixel = clamp(texel × diffuse + specular), all of it shown values like the original's 16-bit target
fn lit(s: vec3<f32>, diffuse: vec3<f32>, spec: vec3<f32>) -> vec4<f32> {
    return vec4<f32>(light(clamp(s * diffuse + spec, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    return lit(read(i.uv, i.page, dpdx(i.uv), dpdy(i.uv), i.smoothed), i.diffuse, i.spec);
}

// Edges between grounds, see landscape/edges.rs

/// How wide a cut goes over into the next picture, and how ragged, in parts of a triangle.
const WIDE = 0.10;
const RAGGED = 0.30;
/// Less of a picture than this cannot be seen.
const NOTHING = 0.002;

@group(1) @binding(0) var uneven: texture_2d<f32>;
@group(1) @binding(1) var uneven_samp: sampler;

struct EdgeOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv_at: vec4<f32>,
    @location(1) diffuse: vec3<f32>,
    @location(2) spec: vec3<f32>,
    @location(3) beside01: vec4<f32>,
    @location(4) beside2own0: vec4<f32>,
    @location(5) own12: vec4<f32>,
    /// How near each corner is, from 0 to 1.
    @location(6) corner: vec3<f32>,
    @location(7) @interpolate(flat) beside_page: vec3<u32>,
    @location(8) @interpolate(flat) own_page: vec3<u32>,
    /// The picture's own page, and which of a quad's two triangles it is.
    @location(9) @interpolate(flat) page: vec2<u32>,
    @location(10) @interpolate(flat) smoothed: f32,
    @location(11) @interpolate(flat) seen: f32,
};

/// Where a page is read: a hexagon's place is told, a whole page lies over the map.
fn place(page: u32, told: vec2<u32>, at: vec2<f32>) -> vec2<f32> {
    let planar = vec2<f32>(at.x / 8.0 + 0.0625, at.y / 8.0);
    return select(planar, (vec2<f32>(told) - 8.0) / 16.0, ((page >> 8u) & 127u) > 0u);
}

@vertex
fn vs_edges(@location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) page: u32, @location(3) diffuse: vec3<f32>,
            @location(4) spec: vec3<f32>, @location(5) point: vec2<u32>,
            @location(6) places01: vec4<u32>, @location(7) places23: vec4<u32>, @location(8) places45: vec4<u32>,
            @location(9) pages01: vec2<u32>, @location(10) pages23: vec2<u32>, @location(11) pages45: vec2<u32>,
            @location(12) marks: vec4<u32>) -> EdgeOut {
    let at = vec2<f32>(f32(point.x) - f32(point.y) * 0.5, f32(point.y));
    var o: EdgeOut;
    o.pos = g.view * vec4<f32>(p, 0.0, 1.0);
    o.uv_at = vec4<f32>(uv, at);
    o.diffuse = diffuse;
    o.spec = spec;
    o.beside01 = vec4<f32>(place(pages01.x, places01.xy, at), place(pages01.y, places01.zw, at));
    o.beside2own0 = vec4<f32>(place(pages23.x, places23.xy, at), place(pages23.y, places23.zw, at));
    o.own12 = vec4<f32>(place(pages45.x, places45.xy, at), place(pages45.y, places45.zw, at));
    o.corner = vec3<f32>(f32(marks.x == 0u), f32(marks.x == 1u), f32(marks.x == 2u));
    o.beside_page = vec3<u32>(pages01, pages23.x);
    o.own_page = vec3<u32>(pages23.y, pages45);
    o.page = vec2<u32>(page, marks.y);
    o.smoothed = g.smoothed.x;
    o.seen = g.smoothed.y;
    return o;
}

/// From -1 to 1, the same at each place of the map: one for the cuts, one for the points.
fn noise(at: vec2<f32>) -> vec2<f32> {
    return textureSampleLevel(uneven, uneven_samp, at / 8.0, 0.0).rg * 2.0 - 1.0;
}

@fragment
fn fs_edges(i: EdgeOut) -> @location(0) vec4<f32> {
    let ux = dpdx(i.uv_at.xy); let uy = dpdy(i.uv_at.xy);
    let b01x = dpdx(i.beside01); let b01y = dpdy(i.beside01);
    let box = dpdx(i.beside2own0); let boy = dpdy(i.beside2own0);
    let o12x = dpdx(i.own12); let o12y = dpdy(i.own12);
    let at = i.uv_at.zw;
    let d = max(i.corner, vec3<f32>(0.0));

    // Over a cut: how much there is of the picture beside each edge.
    let cut = vec3<f32>((i.beside_page >> vec3<u32>(15u)) & vec3<u32>(1u));
    var next = vec3<f32>(0.0);
    // (farther away from it than the noise reaches there is nothing)
    let nearest = select(vec3<f32>(1.0), d, cut > vec3<f32>(0.0));
    if min(nearest.x, min(nearest.y, nearest.z)) < WIDE + RAGGED {
        let near = 1.0 / max(d, vec3<f32>(0.0005));
        let side = select(-1.0, 1.0, i.page.y == 0u);
        next = 1.0 - smoothstep(vec3<f32>(-WIDE), vec3<f32>(WIDE), d + noise(at).x * side * RAGGED);
        next *= near / (near.x + near.y + near.z) * cut;
    }
    // Around a point six pictures meet: in the middle there is only its own ground.
    var own = vec3<f32>(0.0);
    if max(d.x, max(d.y, d.z)) > 0.6 {
        own = smoothstep(vec3<f32>(0.70), vec3<f32>(0.95), d + 0.3 * RAGGED * noise(at).y * d * (1.0 - d));
    }
    let rest = 1.0 - own.x - own.y - own.z;
    let drawn = rest * (1.0 - next.x - next.y - next.z);
    next *= rest;
    // The land is there already.
    if drawn > 1.0 - NOTHING { discard; }

    var s = vec3<f32>(0.0);
    if own.x > NOTHING { s += own.x * read(i.beside2own0.zw, i.own_page.x, box.zw, boy.zw, i.smoothed); }
    if own.y > NOTHING { s += own.y * read(i.own12.xy, i.own_page.y, o12x.xy, o12y.xy, i.smoothed); }
    if own.z > NOTHING { s += own.z * read(i.own12.zw, i.own_page.z, o12x.zw, o12y.zw, i.smoothed); }
    if drawn > NOTHING { s += drawn * read(i.uv_at.xy, i.page.x, ux, uy, i.smoothed); }
    if next.x > NOTHING { s += next.x * read(i.beside01.xy, i.beside_page.x, b01x.xy, b01y.xy, i.smoothed); }
    if next.y > NOTHING { s += next.y * read(i.beside01.zw, i.beside_page.y, b01x.zw, b01y.zw, i.smoothed); }
    if next.z > NOTHING { s += next.z * read(i.beside2own0.xy, i.beside_page.z, box.xy, boy.xy, i.smoothed); }
    return vec4<f32>(lit(s, i.diffuse, i.spec).rgb, i.seen);
}

// The soft ground, see landscape/soft.rs

/// How uneven the line is in which a ground ends, in shares of it, and over how much of them it goes into the next.
const LINE = 0.62;
const OVER = 0.14;

struct SoftOut {
    @builtin(position) pos: vec4<f32>,
    /// The place on the map, how much there is of the game's own pictures, and of grass or sand.
    @location(0) at: vec4<f32>,
    @location(1) diffuse: vec3<f32>,
    @location(2) spec: vec3<f32>,
    /// The shares of the lands, in the end that of the water.
    @location(3) shares0: vec4<f32>,
    @location(4) shares1: vec3<f32>,
    /// What the depth of the water adds to the picture of the sea, and how much of that there is, in its share; then
    /// the same of dark water.
    @location(5) water: vec4<f32>,
    @location(6) night: vec4<f32>,
    @location(7) @interpolate(flat) lands0: vec4<u32>,
    @location(8) @interpolate(flat) lands1: vec2<u32>,
    @location(9) @interpolate(flat) smoothed: f32,
};

@vertex
fn vs_soft(@location(0) p: vec2<f32>, @location(1) point: vec2<u32>, @location(2) diffuse: vec4<f32>, @location(3) spec: vec4<f32>,
           @location(4) lands0: vec4<u32>, @location(5) lands1: vec2<u32>, @location(6) marks: vec4<f32>,
           @location(7) shares0: vec4<f32>, @location(8) shares1: vec4<f32>) -> SoftOut {
    // (36 for each step)
    let depth = clamp(marks.x * 255.0 / 36.0, 0.0, 7.0);
    let level = min(u32(depth), 6u);
    let part = depth - f32(level);
    let water = mix(g.waters[level], g.waters[level + 1u], part);
    let night = mix(g.waters[level + 8u], g.waters[level + 9u], part);
    var o: SoftOut;
    o.pos = g.view * vec4<f32>(p, 0.0, 1.0);
    o.at = vec4<f32>(f32(point.x) - f32(point.y) * 0.5, f32(point.y), marks.y, marks.z);
    o.diffuse = diffuse.rgb;
    o.spec = spec.rgb;
    o.shares0 = shares0;
    o.shares1 = shares1.xyz;
    o.water = water * shares1.z * (1.0 - shares1.w);
    o.night = night * shares1.z * shares1.w;
    o.lands0 = lands0;
    o.lands1 = lands1;
    o.smoothed = g.smoothed.x;
    return o;
}

/// How strong a ground is at a place: its share, and around where it meets others more or less of it. `line`: the
/// number of its own uneven line, the same in every triangle.
fn strength(share: f32, line: u32, at: vec2<f32>) -> f32 {
    if share <= 0.0 { return -9.0; }
    let meets = min(share * 6.0, 1.0) * clamp((1.0 - share) * 6.0, 0.0, 1.0);
    if meets <= 0.0 { return share; }
    // (water a little smaller, mud and swamp a little larger: as large as in the game's pictures. 10 more: dark ones)
    var more = 0.0;
    if line == 0u { more = -0.16; }
    if line == 14u || line == 24u { more = 0.10; }
    if line == 16u || line == 26u { more = 0.14; }
    return share + (more + LINE * noise(at + f32(line + 1u) * vec2<f32>(1.37, 2.61)).x) * meets;
}

@fragment
fn fs_soft(i: SoftOut) -> @location(0) vec4<f32> {
    let at = i.at.xy;
    let uv = vec2<f32>(at.x / 8.0 + 0.0625, at.y / 8.0);
    let dx = dpdx(uv); let dy = dpdy(uv);

    // At rivers and paths the game's pictures stay: on grass and sand the whole bank, elsewhere its stones, but not the
    // grass around them.
    var pictures = 0.0;
    if i.at.z > 0.0 {
        let green = smoothstep(0.35, 0.95, i.at.w);
        let uneven_by = mix(0.22, 0.05, green) * min(i.at.z * 8.0, 1.0);
        let rim = i.at.z + noise(at + vec2<f32>(3.3, 0.7)).x * uneven_by;
        pictures = smoothstep(mix(0.30, 0.02, green), mix(0.50, 0.20, green), rim);
    }
    if pictures > 1.0 - NOTHING { discard; }

    var shares = array<f32, 7>(i.shares0.x, i.shares0.y, i.shares0.z, i.shares0.w, i.shares1.x, i.shares1.y, i.shares1.z);
    var lands = array<u32, 7>(i.lands0.x, i.lands0.y, i.lands0.z, i.lands0.w, i.lands1.x, i.lands1.y, 0u);
    var strong = array<f32, 7>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    var strongest = -9.0;
    for (var n = 0u; n < 7u; n++) {
        strong[n] = strength(shares[n], lands[n] >> 8u, at);
        strongest = max(strongest, strong[n]);
    }
    var s = vec3<f32>(0.0);
    var sum = 0.0;
    for (var n = 0u; n < 7u; n++) {
        let much = max(strong[n] - strongest + OVER, 0.0) * clamp(shares[n] * 20.0, 0.0, 1.0);
        if much <= 0.0 { continue; }
        var colour = vec3<f32>(0.0);
        if n < 6u {
            colour = read(uv, lands[n] & 255u, dx, dy, i.smoothed);
        } else {
            // (all depths are one water, so there is no line between them)
            colour = i.water.rgb + i.night.rgb;
            if i.water.a > 0.0 { colour += i.water.a * read(uv, 4u, dx, dy, i.smoothed); }
            if i.night.a > 0.0 { colour += i.night.a * read(uv, 26u, dx, dy, i.smoothed); }
            colour /= shares[n];
        }
        s += much * colour;
        sum += much;
    }
    return vec4<f32>(lit(s / max(sum, 0.00001), i.diffuse, i.spec).rgb, 1.0 - pictures);
}

// The waves, see landscape/waves.rs. Lengths are in steps to the right on the map, and so they are on the screen.

const ROUND = 6.2831853;

struct WaveOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) at: vec2<f32>,
    /// Water or land, its depth in steps, how open the sea is, and how much of the land is sand.
    @location(1) sea: vec4<f32>,
    /// The mean colour of the sea's picture, and the light on it.
    @location(2) colour: vec4<f32>,
    /// Where the waves are, how much there is to see of them, and which line sand has in `fs_soft`.
    @location(3) @interpolate(flat) now: vec3<f32>,
    /// How near the land is.
    @location(4) coast: f32,
};

@vertex
fn vs_waves(@location(0) point: vec2<u32>, @location(1) marks: vec4<f32>, @location(2) more: vec4<f32>) -> WaveOut {
    let at = vec2<f32>(f32(point.x) - f32(point.y) * 0.5, f32(point.y));
    var o: WaveOut;
    // (as `landscape::point_pos`)
    o.pos = g.view * vec4<f32>(at.x * 24.0, at.y * 12.0 - floor(floor(marks.x * 255.0 + 0.5) * 1.2375), 0.0, 1.0);
    o.at = at;
    o.sea = vec4<f32>(marks.z, marks.w * 255.0 / 31.0, more.x * 255.0 / 31.0, more.y);
    o.colour = vec4<f32>(mix(g.seas[0].rgb, g.seas[1].rgb, more.z), marks.y);
    o.now = vec3<f32>(g.smoothed.zw, mix(13.0, 23.0, more.z));
    o.coast = smoothstep(0.0, 0.12, more.w);
    return o;
}

/// From 0 to 1: narrow crests, wide valleys.
fn crest(at: f32) -> f32 {
    let h = 0.5 + 0.5 * sin(at);
    return h * h * h;
}

/// The noise again, wider and from as far as it is seen.
fn wide(at: vec2<f32>) -> vec2<f32> {
    return textureSample(uneven, uneven_samp, at).rg * 2.0 - 1.0;
}

@fragment
fn fs_waves(i: WaveOut) -> @location(0) vec4<f32> {
    let p = vec2<f32>(i.at.x, i.at.y * 0.5);
    // (everything comes round after the same time, so the numbers before it are whole)
    let time = i.now.x;
    let bend = wide(p * 0.0043);
    let groups = wide(vec2<f32>(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8) * 0.0083 + time * vec2<f32>(3.0, -2.0));
    let small = wide(vec2<f32>(p.x * 0.6 + p.y * 0.8, p.y * 0.6 - p.x * 0.8) * 0.045 + time * vec2<f32>(-5.0, 4.0));
    let dot_wide = max(fwidth(p.x), fwidth(p.y));

    // Where the land begins: as in `fs_soft`, between water and sand. 0 there, 1 on the sea.
    let wet = i.sea.x;
    let meets = min(min(wet, 1.0 - wet) * 6.0, 1.0);
    var shore = 2.0 * wet - 1.0;
    if meets > 0.0 {
        shore += (LINE * (noise(i.at + vec2<f32>(1.37, 2.61)).x - noise(i.at + i.now.z * vec2<f32>(1.37, 2.61)).x) - 0.16) * meets;
    }
    // (at a bank there are stones in the water)
    let there = mix(smoothstep(0.55, 1.0, wet), smoothstep(0.0, 0.25, shore), i.sea.w);
    let depth = i.sea.y;
    // (foam has holes and torn edges)
    let torn = 0.7 * small.x + 0.6 * wide(p * vec2<f32>(0.075, 0.13) + time * vec2<f32>(6.0, 5.0)).y;

    // Two long waves on the open sea.
    let far = smoothstep(1.2, 4.0, i.sea.z) * max(smoothstep(1.5, 4.5, depth), 1.0 - i.coast) * there;
    let first = crest(ROUND * (time * 52.0) - 1.75 * (p.y + 0.38 * p.x) + 7.0 * bend.x + 1.2 * groups.y);
    let second = crest(ROUND * (time * 71.0) - 2.60 * (p.y * 0.75 - 0.66 * p.x) + 6.0 * bend.y + 1.5 * groups.x);
    let high = first * (0.62 + 0.5 * groups.x) + second * (0.38 - 0.4 * groups.x);
    var swell = (high - 0.30) * far;
    // (its foam: thin flecks along the ridge, and the sea is seen through them)
    let ridge = vec2<f32>(p.x - 0.38 * p.y, p.y + 0.38 * p.x);
    let flecks = wide(ridge * vec2<f32>(0.11, 0.30) + time * vec2<f32>(6.0, 7.0));
    let holes = wide(ridge * vec2<f32>(0.34, 0.62) + time * vec2<f32>(-5.0, 9.0)).x;
    let top = smoothstep(0.50, 0.95, high + 0.45 * groups.y + 0.35 * small.x);
    var foam = top * smoothstep(-0.05, 0.75, flecks.x + 0.7 * holes) * 0.8 * far;

    // At a beach they run up to the land, on lines of equal depth.
    let near = i.coast * i.sea.w * smoothstep(0.3, 1.0, i.sea.z) * there * clamp(1.5 - 0.27 * depth, 0.0, 1.0);
    let parts = smoothstep(-0.35, 0.25, groups.x + 0.4 * bend.y);
    let run = ROUND * (time * 60.0) + 7.5 * sqrt(depth + 0.35) + 3.0 * bend.x + 1.1 * groups.y + 0.5 * small.y;
    let surf = crest(run) * mix(0.5, 1.0, parts);
    swell += (surf - 0.20) * near * 1.3;
    foam = max(foam, smoothstep(0.55, 1.15, surf + 0.5 * torn) * near * 0.8);

    // The last of them goes to and fro.
    let reaches = 0.24 + 0.17 * sin(run - 1.9) + 0.10 * small.y;
    let thin = min(0.12 + 2.0 * dot_wide, 0.4);
    let rim = (1.0 - smoothstep(thin * 0.4, thin, abs(shore - reaches))) * smoothstep(0.0, 0.08, shore);
    let behind = smoothstep(0.0, 0.08, shore) * (1.0 - smoothstep(reaches - 0.05, reaches + 0.02, shore)) * 0.22;
    foam = max(foam, max(rim * 0.8, behind) * meets * i.sea.w * smoothstep(0.2, 0.7, i.sea.z));

    foam = clamp(foam, 0.0, 1.0) * i.now.y;
    swell *= i.now.y;
    let sea = light(i.colour.rgb * i.colour.a);
    let white = light(vec3<f32>(0.90, 0.97, 0.98) * i.colour.a);
    // (what is there is as bright as before, lighter by some of the sea's own light or darker, and foam lies on it)
    let darker = max(-swell, 0.0) * 0.9;
    return vec4<f32>(sea * max(swell, 0.0) * (1.0 - foam) + white * foam, 1.0 - (1.0 - darker) * (1.0 - foam));
}

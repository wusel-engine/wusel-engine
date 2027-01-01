struct Globals { view: mat4x4<f32>, smoothed: vec4<f32> };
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

struct EdgeOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv_at: vec4<f32>,
    @location(1) diffuse: vec3<f32>,
    @location(2) spec: vec3<f32>,
    @location(3) beside01: vec4<f32>,
    @location(4) beside2own0: vec4<f32>,
    @location(5) own12: vec4<f32>,
    /// Which corner it is, and whether water and land meet there.
    @location(6) corner: vec4<f32>,
    /// Whether pictures that do not fit meet there.
    @location(7) rough: f32,
    @location(8) @interpolate(flat) beside_page: vec3<u32>,
    @location(9) @interpolate(flat) own_page: vec3<u32>,
    /// The picture's own page, and which of a quad's two triangles it is.
    @location(10) @interpolate(flat) page: vec2<u32>,
    @location(11) @interpolate(flat) smoothed: f32,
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
    o.corner = vec4<f32>(f32(marks.z == 0u), f32(marks.z == 1u), f32(marks.z == 2u), f32(marks.y));
    o.rough = f32(marks.x);
    o.beside_page = vec3<u32>(pages01, pages23.x);
    o.own_page = vec3<u32>(pages23.y, pages45);
    o.page = vec2<u32>(page, marks.w);
    o.smoothed = g.smoothed.x;
    return o;
}

fn chance(p: vec2<i32>, seed: u32) -> f32 {
    var h = u32(p.x) * 374761393u + u32(p.y) * 668265263u + seed * 2147483647u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 32767.5 - 1.0;
}

fn waves(p: vec2<f32>, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(chance(i, seed), chance(i + vec2<i32>(1, 0), seed), s.x),
               mix(chance(i + vec2<i32>(0, 1), seed), chance(i + vec2<i32>(1, 1), seed), s.x), s.y);
}

/// From -1 to 1, the same at each place of the map.
fn noise(at: vec2<f32>, seed: u32) -> f32 {
    return waves(at * 4.3, seed) * 0.55 + waves(at * 9.7 + 31.0, seed + 7u) * 0.3 + waves(at * 21.0 + 77.0, seed + 13u) * 0.15;
}

@fragment
fn fs_edges(i: EdgeOut) -> @location(0) vec4<f32> {
    let ux = dpdx(i.uv_at.xy); let uy = dpdy(i.uv_at.xy);
    let b01x = dpdx(i.beside01); let b01y = dpdy(i.beside01);
    let box = dpdx(i.beside2own0); let boy = dpdy(i.beside2own0);
    let o12x = dpdx(i.own12); let o12y = dpdy(i.own12);
    let at = i.uv_at.zw;
    let d = max(i.corner.xyz, vec3<f32>(0.0));

    // Every ground goes over into the next one by itself: how much of each corner's own there is.
    let n = vec3<f32>(noise(at, i.own_page.x * 5u), noise(at, i.own_page.y * 5u), noise(at, i.own_page.z * 5u));
    var own = max(d + n * RAGGED * 3.0 * d * (1.0 - d), vec3<f32>(0.0));
    own = own * own * own * own;
    own /= own.x + own.y + own.z;

    // At the shore there are the game's pictures instead.
    let shore = smoothstep(0.0, 1.0, i.corner.w);
    var drawn = shore;
    var next = vec3<f32>(0.0);
    own *= 1.0 - shore;
    if shore > 0.0 && i.rough > 0.0 {
        let cut = vec3<f32>((i.beside_page >> vec3<u32>(15u)) & vec3<u32>(1u));
        let near = 1.0 / max(d, vec3<f32>(0.0005));
        let side = select(-1.0, 1.0, i.page.y == 0u);
        next = 1.0 - smoothstep(vec3<f32>(-WIDE), vec3<f32>(WIDE), d + noise(at, 1u) * side * RAGGED);
        next *= near / (near.x + near.y + near.z) * cut;
        // (the six pictures around a point: in the middle only its own ground)
        let middle = smoothstep(vec3<f32>(0.70), vec3<f32>(0.95), d + 0.3 * RAGGED * noise(at, 3u) * d * (1.0 - d));
        let rest = shore * (1.0 - middle.x - middle.y - middle.z);
        drawn = rest * (1.0 - next.x - next.y - next.z);
        next *= rest;
        own += shore * middle;
    }

    var s = vec3<f32>(0.0);
    if own.x > NOTHING { s += own.x * read(i.beside2own0.zw, i.own_page.x, box.zw, boy.zw, i.smoothed); }
    if own.y > NOTHING { s += own.y * read(i.own12.xy, i.own_page.y, o12x.xy, o12y.xy, i.smoothed); }
    if own.z > NOTHING { s += own.z * read(i.own12.zw, i.own_page.z, o12x.zw, o12y.zw, i.smoothed); }
    if drawn > NOTHING { s += drawn * read(i.uv_at.xy, i.page.x, ux, uy, i.smoothed); }
    if next.x > NOTHING { s += next.x * read(i.beside01.xy, i.beside_page.x, b01x.xy, b01y.xy, i.smoothed); }
    if next.y > NOTHING { s += next.y * read(i.beside01.zw, i.beside_page.y, b01x.zw, b01y.zw, i.smoothed); }
    if next.z > NOTHING { s += next.z * read(i.beside2own0.xy, i.beside_page.z, box.xy, boy.xy, i.smoothed); }
    return lit(s, i.diffuse, i.spec);
}

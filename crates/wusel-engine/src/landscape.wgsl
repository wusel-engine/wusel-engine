struct Globals { view: mat4x4<f32>, smoothed: vec4<f32> };
@group(0) @binding(0) var<uniform> g: Globals;
@group(0) @binding(1) var pages: texture_2d_array<f32>;
@group(0) @binding(2) var samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec4<f32>,
    @location(1) @interpolate(flat) page: u32,
    @location(2) diffuse: vec3<f32>,
    @location(3) spec: vec3<f32>,
    @location(4) @interpolate(flat) edges: vec4<f32>,
    @location(5) beside01: vec4<f32>,
    @location(6) beside2own0: vec4<f32>,
    @location(7) own12: vec4<f32>,
    @location(8) @interpolate(flat) beside_page: vec3<u32>,
    @location(9) @interpolate(flat) own_page: vec3<u32>,
    @location(10) corner: vec3<f32>,
    @location(11) meets: vec2<f32>,
    @location(12) @interpolate(flat) side: f32,
};

@vertex
fn vs(@builtin(vertex_index) n: u32, @location(0) p: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) page: u32,
      @location(3) diffuse: vec3<f32>, @location(4) spec: vec3<f32>, @location(5) at: vec2<f32>,
      @location(6) b0: vec2<f32>, @location(7) b1: vec2<f32>, @location(8) b2: vec2<f32>,
      @location(9) o0: vec2<f32>, @location(10) o1: vec2<f32>, @location(11) o2: vec2<f32>,
      @location(12) beside_page: vec3<u32>, @location(13) own_page: vec3<u32>, @location(14) meets: vec2<f32>) -> VsOut {
    var o: VsOut;
    o.pos = g.view * vec4<f32>(p, 0.0, 1.0);
    o.uv = vec4(uv, at);
    o.page = page;
    o.diffuse = diffuse;
    o.spec = spec;
    o.edges = g.smoothed;
    o.beside01 = vec4(b0, b1);
    o.beside2own0 = vec4(b2, o0);
    o.own12 = vec4(o1, o2);
    o.beside_page = beside_page;
    o.own_page = own_page;
    o.corner = vec3(f32(n % 3u == 0u), f32(n % 3u == 1u), f32(n % 3u == 2u));
    o.meets = meets;
    o.side = select(-1.0, 1.0, n % 6u < 3u);
    return o;
}

/// Linear light of a shown colour.
fn light(s: vec3<f32>) -> vec3<f32> {
    return select(pow((s + 0.055) / 1.055, vec3<f32>(2.4)), s / 12.92, s <= vec3<f32>(0.04045));
}

fn read(at: vec2<f32>, page: u32, dx: vec2<f32>, dy: vec2<f32>, smoothed: f32) -> vec3<f32> {
    var uv = at;
    let cell = (page >> 8u) & 255u;
    if cell > 0u {
        // The 16 hexagons of a page lie side by side: whoever reads at the edge of one stays so far
        // inside that nothing of the next one is mixed in.
        let size = f32(textureDimensions(pages).x);
        let covered = max(length(dx), length(dy)) * smoothed;
        let inside = min(max(0.5 / size, covered), 0.0625);
        let corner = vec2<f32>(f32((cell - 1u) & 3u), f32((cell - 1u) >> 2u)) * 0.25;
        uv = clamp(uv, corner + inside, corner + 0.25 - inside);
    }
    return textureSampleGrad(pages, samp, uv, page & 255u, dx, dy).rgb;
}

fn chance(p: vec2<i32>, seed: u32) -> f32 {
    var h = u32(p.x) * 374761393u + u32(p.y) * 668265263u + seed * 2147483647u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h = h ^ (h >> 16u);
    return f32(h & 65535u) / 32767.5 - 1.0;
}

fn noise1(p: vec2<f32>, seed: u32) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    return mix(mix(chance(i, seed), chance(i + vec2(1, 0), seed), s.x),
               mix(chance(i + vec2(0, 1), seed), chance(i + vec2(1, 1), seed), s.x), s.y);
}

/// From -1 to 1, the same at each place of the map.
fn noise(at: vec2<f32>, seed: u32) -> f32 {
    return noise1(at * 4.3, seed) * 0.55 + noise1(at * 9.7 + 31.0, seed + 7u) * 0.3 + noise1(at * 21.0 + 77.0, seed + 13u) * 0.15;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    let smoothed = i.edges.x;
    let way = i.edges.y;
    let wide = i.edges.z;
    let ragged = i.edges.w;
    let dx = dpdx(i.uv);
    let dy = dpdy(i.uv);
    let b01x = dpdx(i.beside01); let b01y = dpdy(i.beside01);
    let box = dpdx(i.beside2own0); let boy = dpdy(i.beside2own0);
    let o12x = dpdx(i.own12); let o12y = dpdy(i.own12);
    let at = i.uv.zw;
    var s = read(i.uv.xy, i.page, dx.xy, dy.xy, smoothed);
    if way > 0.5 {
        let rough = max(i.meets.x, 0.0);
        let d = max(i.corner, vec3(0.0));
        let own = mat3x3<f32>(
            read(i.beside2own0.zw, i.own_page.x, box.zw, boy.zw, smoothed),
            read(i.own12.xy, i.own_page.y, o12x.xy, o12y.xy, smoothed),
            read(i.own12.zw, i.own_page.z, o12x.zw, o12y.zw, smoothed));
        if rough > 0.0 {
            let there = vec3<f32>((i.beside_page >> vec3(16u)) & vec3(1u));
            let near = 1.0 / max(d, vec3(0.0005));
            let which = near / (near.x + near.y + near.z);
            var w: vec3<f32>;
            if way < 1.5 {
                w = 0.5 * (1.0 - smoothstep(vec3(0.0), vec3(wide), d));
            } else {
                let n = noise(at, 1u) * i.side * ragged;
                w = 1.0 - smoothstep(vec3(-wide), vec3(wide), d + n);
            }
            w *= which * there;
            s = s * (1.0 - w.x - w.y - w.z)
                + w.x * read(i.beside01.xy, i.beside_page.x, b01x.xy, b01y.xy, smoothed)
                + w.y * read(i.beside01.zw, i.beside_page.y, b01x.zw, b01y.zw, smoothed)
                + w.z * read(i.beside2own0.xy, i.beside_page.z, box.xy, boy.xy, smoothed);
            // the six pictures around a point: in the middle only its own ground
            let v = smoothstep(vec3(0.70), vec3(0.95), d + 0.3 * ragged * noise(at, 3u) * d * (1.0 - d)) ;
            s = s * (1.0 - v.x - v.y - v.z) + own * v;
        }
        if way > 2.5 {
            // every ground goes over into the next one by itself
            let n = vec3(noise(at, i.own_page.x * 5u), noise(at, i.own_page.y * 5u), noise(at, i.own_page.z * 5u));
            var w = max(d + n * ragged * 3.0 * d * (1.0 - d), vec3(0.0));
            w = pow(w, vec3(4.0));
            w /= w.x + w.y + w.z;
            s = mix(own * w, s, smoothstep(0.0, 1.0, i.meets.y));
        }
    }
    // pixel = clamp(texel × diffuse + specular), all of it shown values like the original's
    // 16-bit target
    return vec4<f32>(light(clamp(s * i.diffuse + i.spec, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}

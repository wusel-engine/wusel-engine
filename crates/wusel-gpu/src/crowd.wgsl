// Very many small pictures that stay where they are, see crowd.rs.
struct Globals {
    view: mat4x4<f32>,
    /// Pixels of the screen for one of the land.
    zoom: f32,
    tick: u32,
    /// The clock of what the wind moves, see `sways` in crowd.rs.
    wind: u32,
    pad: u32,
};
@group(0) @binding(0) var<uniform> g: Globals;
/// Two texels for each picture: where it is on the sheet (left, top, width and height) and how it
/// lies around its place and whether it is a mark.
@group(0) @binding(1) var table: texture_2d<f32>;
@group(0) @binding(2) var sheet: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;

const ONCE: u32 = 0x80000000u;
const TO_AND_FRO: u32 = 0x40000000u;
const IN_WIND: u32 = 0x20000000u;
/// Pixels of the land for one of the sheet.
const SMALLER: f32 = 4.0;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) tint: vec4<f32>,
    /// How much of what is empty in a mark is filled: all of it if it is as small as a pixel.
    @location(2) @interpolate(flat) filled: f32,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, @location(0) place: vec2<f32>, @location(1) tint: vec4<f32>,
      @location(2) pictures: u32, @location(3) since: u32) -> VsOut {
    let count = max((pictures >> 16u) & 0x1fffu, 1u);
    let in_wind = (pictures & IN_WIND) != 0u;
    var n = (select(g.tick, g.wind, in_wind) + since) % count;
    if ((pictures & TO_AND_FRO) != 0u) {
        let round = max(2u * count - 2u, 1u);
        if (in_wind) {
            // (the same as `sways`)
            n = min((g.wind + since * 17u) % (round * 3u + 28u + since % 83u) / 3u, round);
        } else {
            n = (g.tick + since) % round;
        }
        n = min(n, round - n);
    }
    if ((pictures & ONCE) != 0u) {
        n = min(g.tick - since, count - 1u);
    }
    let entry = ((pictures & 0xffffu) + n) * 2u;
    let wide = u32(textureDimensions(table).x);
    let on_sheet = textureLoad(table, vec2<u32>(entry % wide, entry / wide), 0);
    let beside = textureLoad(table, vec2<u32>(entry % wide + 1u, entry / wide), 0);
    let corner = vec2<f32>(f32(vi & 1u), f32((vi >> 1u) & 1u));
    // (on whole pixels of the screen, as near)
    let begin = floor((place + beside.xy) * g.zoom + 0.5) / g.zoom;
    var o: VsOut;
    var size = on_sheet.zw * SMALLER;
    o.filled = 0.0;
    if (beside.z > 0.0) {
        o.filled = clamp((3.0 - size.y * g.zoom) * 0.5, 0.0, 1.0);
        size = max(size, vec2<f32>(1.0 / g.zoom));
    }
    o.pos = g.view * vec4<f32>(begin + corner * size, 0.0, 1.0);
    o.uv = (on_sheet.xy + corner * on_sheet.zw) / vec2<f32>(textureDimensions(sheet));
    o.tint = tint;
    return o;
}

@fragment
fn fs(i: VsOut) -> @location(0) vec4<f32> {
    // (its colours are multiplied by its alpha already)
    var c = textureSample(sheet, samp, i.uv);
    c = mix(c, c / max(c.a, 0.01), i.filled * step(0.01, c.a));
    return vec4<f32>(c.rgb * i.tint.rgb * i.tint.a, c.a * i.tint.a);
}

// SPDX-License-Identifier: GPL-3.0-or-later
//
// Pictures over the land, one instance each, drawn in the order of the list.

struct Frame {
    // Size of the target in pixels.
    size: vec2<f32>,
    smooth_: u32,
    // 1: the target converts to sRGB by itself.
    srgb: u32,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var atlas: texture_2d_array<f32>;
@group(0) @binding(2) var linear: sampler;
// Finer pictures, only for `paint_finer`: their colours, and how much of each pixel has the
// player's.
@group(1) @binding(0) var colours: texture_2d_array<f32>;
@group(1) @binding(1) var masks: texture_2d_array<f32>;
@group(1) @binding(2) var soft: sampler;

struct In {
    // Top left corner and size in pixels of the target.
    @location(0) at: vec2<f32>,
    @location(1) size: vec2<f32>,
    // Place in the atlas: x, y, width, height. Of a finer picture: its corners in
    // 65535ths of the page.
    @location(2) texels: vec4<u32>,
    // Layer of the atlas; 1: shadow, 2: with player colours (right of the
    // picture), 4 with 1: a shadow in the tint's colour, 8: a finer picture.
    @location(3) layer: vec2<u32>,
    @location(4) tint: vec4<f32>,
    // The player's colour for the brightnesses in `STEPS`.
    @location(5) player0: vec4<f32>,
    @location(6) player1: vec4<f32>,
    @location(7) player2: vec4<f32>,
    @location(8) player3: vec4<f32>,
}

struct Out {
    @builtin(position) position: vec4<f32>,
    @location(0) texel: vec2<f32>,
    @location(1) @interpolate(flat) texels: vec4<f32>,
    @location(2) @interpolate(flat) layer: vec2<u32>,
    @location(3) @interpolate(flat) tint: vec4<f32>,
    @location(4) @interpolate(flat) player0: vec3<f32>,
    @location(5) @interpolate(flat) player1: vec3<f32>,
    @location(6) @interpolate(flat) player2: vec3<f32>,
    @location(7) @interpolate(flat) player3: vec3<f32>,
}

// The brightnesses of the four shades that Settlers II has of each player's
// colour (255, 232, 184 and 156). They need not be the same hue: its blue
// goes from cyan to a deep blue.
const STEPS = vec4<f32>(1.0, 0.90980, 0.72157, 0.61176);

fn player_color(layer: vec3<f32>, in: Out) -> vec3<f32> {
    let v = max(layer.r, max(layer.g, layer.b));
    if v <= 0.0 {
        return vec3(0.0);
    }
    var c = in.player3 * min(v / STEPS.w, 1.0);
    c = mix(c, in.player2, clamp((v - STEPS.w) / (STEPS.z - STEPS.w), 0.0, 1.0));
    c = mix(c, in.player1, clamp((v - STEPS.z) / (STEPS.y - STEPS.z), 0.0, 1.0));
    c = mix(c, in.player0, clamp((v - STEPS.y) / (STEPS.x - STEPS.y), 0.0, 1.0));
    return c * layer / v;
}

@vertex
fn place(@builtin(vertex_index) vertex: u32, in: In) -> Out {
    let corner = vec2(f32(vertex & 1u), f32(vertex >> 1u));
    let size = vec2<f32>(in.texels.zw);
    // One texture pixel more on each side for soft edges.
    let texel = corner * (size + 2.0) - 1.0;
    var at = in.at + texel * in.size / size;
    var o: Out;
    o.texel = texel;
    if (in.layer.y & 8u) != 0u {
        at = in.at + corner * in.size;
        o.texel = mix(vec2<f32>(in.texels.xy), vec2<f32>(in.texels.zw), corner) / 65535.0;
    }
    o.position = vec4(at.x / frame.size.x * 2.0 - 1.0, 1.0 - at.y / frame.size.y * 2.0, 0.0, 1.0);
    o.texels = vec4<f32>(in.texels);
    o.layer = in.layer;
    o.tint = in.tint;
    o.player0 = in.player0.rgb;
    o.player1 = in.player1.rgb;
    o.player2 = in.player2.rgb;
    o.player3 = in.player3.rgb;
    return o;
}

// What is the same for a whole picture. With all of it in one pipeline a tablet took several times
// as long for every pixel.
// Some pictures are made smaller.
override SMALLER: bool = true;
// As `frame.srgb`.
override SRGB: bool = false;
// Width and height of the atlas.
override PAGE: f32 = 2048.0;

fn look_up(at: vec2<f32>, in: Out) -> vec4<f32> {
    let p = clamp(at, vec2(-0.5), in.texels.zw + 0.5) + in.texels.xy;
    var c = textureSampleLevel(atlas, linear, p / PAGE, in.layer.x, 0.0);
    if (in.layer.y & 2u) != 0u {
        let q = p + vec2(in.texels.z + 2.0, 0.0);
        let l = textureSampleLevel(atlas, linear, q / PAGE, in.layer.x, 0.0);
        if l.a > 0.0 {
            c = c * (1.0 - l.a) + vec4(player_color(l.rgb / l.a, in) * l.a, l.a);
        }
    }
    return c;
}

// From the values of pictures to light. As the usual formula: no value of a picture comes out as
// another one. (`pow` takes a tablet longer than all the rest of a pixel.)
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    return c * (0.071287565 + c * (0.03982481 + c * (3.0246589 + c * (-5.5085583 + c * (5.2700582 - c * 1.899747)))));
}

@fragment
fn paint(in: Out) -> @location(0) vec4<f32> {
    return ordinary(in, fwidth(in.texel));
}

@fragment
fn paint_finer(in: Out) -> @location(0) vec4<f32> {
    let dx = dpdx(in.texel);
    let dy = dpdy(in.texel);
    if (in.layer.y & 8u) == 0u {
        return ordinary(in, abs(dx) + abs(dy));
    }
    return finer(in, dx, dy);
}

// As in `fine.wgsl` of the crate `wusel-gpu`, which says why.
fn finer(in: Out, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let near = 0.5;
    let c = textureSampleGrad(colours, soft, in.texel, in.layer.x, dx * near, dy * near);
    if c.a < 5.0 / 255.0 {
        discard;
    }
    let mask = textureSampleGrad(masks, soft, in.texel, in.layer.x, dx * near, dy * near).r;
    let m = select(0.0, mask, (in.layer.y & 2u) != 0u);
    // (this game has a colour of the player for each brightness)
    let own = mix(c.rgb, player_color(vec3(c.g), in), m);
    let rgb = own * in.tint.rgb;
    let a = c.a * in.tint.a;
    if !SRGB {
        return vec4(rgb * a, a);
    }
    let dark = 1.0 - smoothstep(0.0, 0.1, max(own.r, max(own.g, own.b)));
    let covers = mix(a, 1.0 - pow(1.0 - a, 2.2), dark);
    return vec4(to_linear(rgb) * covers, covers);
}

// `along`: texture pixels per pixel of the target.
fn ordinary(in: Out, along: vec2<f32>) -> vec4<f32> {
    var c: vec4<f32>;
    if SMALLER && max(along.x, along.y) > 1.001 {
        // Made smaller: four samples per pixel.
        let d = along * 0.25;
        c = (look_up(in.texel - d, in)
            + look_up(in.texel + d, in)
            + look_up(in.texel + vec2(d.x, -d.y), in)
            + look_up(in.texel + vec2(-d.x, d.y), in)) * 0.25;
    } else {
        // Square pixels that are blended only where they meet.
        let p = in.texel - 0.5;
        let w = clamp((fract(p) - 0.5) / max(along, vec2(0.001)) + 0.5, vec2(0.0), vec2(1.0));
        c = look_up(select(floor(p) + w + 0.5, in.texel, frame.smooth_ == 1u), in);
    }
    c *= in.tint.a;
    // (nothing is written where there is nothing: `discard` would only take time)
    c = select(vec4(0.0), c, c.a > 0.002);
    if (in.layer.y & 5u) == 5u {
        // (a shadow has a quarter of full alpha)
        let a = min(c.a * 4.0, 1.0);
        return vec4(select(in.tint.rgb, to_linear(in.tint.rgb), SRGB) * a, a);
    }
    if (in.layer.y & 1u) != 0u {
        // Darkens the stored value by this part.
        let a = select(c.a, 1.0 - pow(1.0 - c.a, 2.2), SRGB);
        return vec4(0.0, 0.0, 0.0, a);
    }
    var rgb = c.rgb / max(c.a, 0.0001) * in.tint.rgb;
    if SRGB {
        rgb = to_linear(rgb);
    }
    return vec4(rgb * c.a, c.a);
}

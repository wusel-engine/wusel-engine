// The end of sprite.wgsl and fine.wgsl: enlarged pictures without visible pixels, and small ones.

/// `Inst.layer` of a picture that is there as a whole, of a part of one, and of one that is
/// stretched over a place (as in sprite.rs).
const WHOLE: u32 = 0xfffffffeu;
const STRETCHED: u32 = 0xffffffffu;

/// From so many pixels of a picture in one of the screen it is drawn smaller than it is.
const SMALLER: f32 = 1.01;

/// The colour of an ordinary picture in a pixel of the screen.
fn ordinary(uv: vec2<f32>, edge: vec4<f32>, whole: bool, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let wide = (abs(dx) + abs(dy)) * 4096.0;
    if (max(wide.x, wide.y) > SMALLER) { return smaller(uv, edge, whole, wide); }
    // (a page may not have all its rows yet, see `Atlas`; and there is only one size of it)
    let k = 4096.0 / vec2<f32>(textureDimensions(tex));
    return textureSampleLevel(tex, samp, uv * k, 0.0);
}

/// A picture that is drawn smaller: the mean of its pixels that lie in the one of the screen, as light and by how much
/// is seen of each. So nothing flickers when the land moves, and no outline is darker than the picture. Up to `PLACES`
/// of them each way (sprite.rs adds that, by what the card can do) every one counts with the share of it that lies
/// there; farther out so many places, evenly spread, have to do.
fn smaller(uv: vec2<f32>, edge: vec4<f32>, whole: bool, across: vec2<f32>) -> vec4<f32> {
    let low = vec2<i32>(floor(edge.xy * 4096.0 + 0.01));
    let high = max(vec2<i32>(ceil(edge.zw * 4096.0 - 0.01)) - 1, low);
    // (a line may be drawn narrower one way and stretched the other: there it has next to no pixels)
    let wide = max(across, vec2<f32>(0.25));
    let begin = uv * 4096.0 - 0.5 * wide;
    let end = begin + wide;
    let far = wide > vec2<f32>(PLACES + 0.01);
    let step = select(vec2<f32>(1.0), wide / PLACES, far);
    let first = select(floor(begin + 0.01), begin, far);
    // (not more rounds than there is something to read: near by that is two each way)
    let most = select(vec2<f32>(PLACES + 1.0), vec2<f32>(PLACES), far);
    let count = vec2<i32>(clamp(ceil((end - first) / step - 0.002), vec2<f32>(1.0), most));
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < count.y; y++) {
        for (var x = 0; x < count.x; x++) {
            let here = first + vec2<f32>(f32(x), f32(y)) * step;
            let share = clamp(min(here + step, end) - max(here, begin), vec2<f32>(0.0), step);
            let at = vec2<i32>(floor(here + 0.5 * step));
            let inside = clamp(at, low, high);
            // (beside the whole picture is nothing; a part of one ends in the middle of it)
            if (whole && any(at != inside)) { continue; }
            let c = textureLoad(tex, inside, 0);
            sum += vec4<f32>(c.rgb * c.a, c.a) * share.x * share.y;
        }
    }
    return vec4<f32>(sum.rgb / max(sum.a, 0.0001), min(sum.a / (wide.x * wide.y), 1.0));
}

@vertex
fn vs_soft(@builtin(vertex_index) vi: u32, i: Inst) -> VsOut {
    // (its outline fades over half a pixel to each side)
    return placed(vi, i, select(0.0, 0.5, i.layer == WHOLE));
}

/// A pixel as the mean of the four around it, as they are shown: with linear light the bright ones
/// would eat the thin dark lines. Between two pictures the page is empty, so that nothing of a
/// neighbour is seen. What is not enlarged stays as it is without this.
fn soft(uv: vec2<f32>, edge: vec4<f32>, layer: u32, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let size = vec2<i32>(textureDimensions(tex));
    let wide = (abs(dx) + abs(dy)) * 4096.0;
    if (max(wide.x, wide.y) > 0.999) {
        if (any(uv < edge.xy) || any(uv > edge.zw)) { return vec4<f32>(0.0); }
        return ordinary(uv, edge, layer == WHOLE, dx, dy);
    }
    let place = uv * 4096.0 - 0.5;
    let first = floor(place);
    let part = place - first;
    let low = vec2<i32>(floor(edge.xy * 4096.0 + 0.01));
    let high = max(vec2<i32>(ceil(edge.zw * 4096.0 - 0.01)) - 1, low);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let step = vec2<i32>(i & 1, i >> 1u);
        let share = mix(1.0 - part, part, vec2<f32>(step));
        var at = vec2<i32>(first) + step;
        if (layer == STRETCHED) { at = clamp(at, low, high); }
        // (a page may not have all its rows yet)
        if (any(at < vec2<i32>(0)) || any(at >= size)) { continue; }
        let c = textureLoad(tex, at, 0);
        // the colour of what is transparent does not count; the root is close to how light is shown
        sum += vec4<f32>(sqrt(c.rgb) * c.a, c.a) * share.x * share.y;
    }
    let shown = sum.rgb / max(sum.a, 0.0001);
    return vec4<f32>(shown * shown, sum.a);
}

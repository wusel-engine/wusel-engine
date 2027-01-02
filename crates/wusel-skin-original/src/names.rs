// SPDX-License-Identifier: GPL-3.0-or-later

//! The names of the four games above our own menus: from the player's own files, but free of what lies around them there (rock,
//! a wreath, a line below), and large enough for a screen of today. They are small and hard pixels: made larger the usual way
//! they are blurred or have steps, so their contours are made steep along their own direction afterwards.

use crate::{art, i, ii, iii, iv};
use std::path::Path;
use wusel_input::draw::Image;
use wusel_match::GameId;

/// Of each pixel red, green, blue and how much of it is seen, the colours multiplied with that.
type Planes = [Vec<f32>; 4];

/// Another number when they are made in another way.
const FORM: u32 = 1;

/// Making one takes a second or more. Whoever can keep it gets a word for it, which is another one for every name in the files
/// and every way to make it, and gives back what was kept, or makes it.
pub type Keep = fn(&str, &dyn Fn() -> Image) -> Image;

/// The name of this game in our menu. German has its own, all others the English one.
pub fn of(game: GameId, folder: &Path, language: &str, keep: Keep) -> Result<Image, String> {
    // (not every copy of the second game has its German name)
    let german = language == "de" && (game != GameId::S2 || ii::name_in(folder, "de") == Some(ii::NAMES[0]));
    let own = if german { "de" } else { "en" };
    let raw = match game {
        GameId::S1 => i::raw_name(folder, own)?,
        GameId::S2 => ii::logo(folder, own)?,
        GameId::S3 => iii::raw_name(folder, german)?,
        GameId::S4 => iv::raw_name(folder, german)?,
        GameId::Wl => return Err("it has none of these".into()),
    };
    let sum = raw.rgba.iter().fold(0xcbf2_9ce4_8422_2325_u64, |s, b| (s ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    let make = || {
        let done = match game {
            GameId::S1 => larger(&closer(&first(&raw), 6), 5, 0.36, 5),
            GameId::S2 if german => raw.clone(),
            GameId::S2 => orange(&raw),
            GameId::S3 => larger(&third(&raw), 3, 0.36, 3),
            _ => larger(&fourth(raw.clone()), 6, 0.36, 5),
        };
        shadowed(&art::trimmed(&done), if game == GameId::S2 { 5.0 } else { 6.0 })
    };
    Ok(keep(&format!("{}-{own}-{sum:016x}-{FORM}", wusel_menu::world::tag(game)), &make))
}

/// The same for each of these, on a processor of its own.
fn each_one<const N: usize>(all: [Vec<f32>; N], of: impl Fn(Vec<f32>) -> Vec<f32> + Sync) -> [Vec<f32>; N] {
    let of = &of;
    std::thread::scope(|s| all.map(|f| s.spawn(move || of(f))).map(|t| t.join().expect("a plane of a name")))
}

fn each(i: &Image, of: impl Fn([f32; 3], usize, usize) -> [f32; 4]) -> Image {
    let w = i.w as usize;
    let one = |(n, p): (usize, &[u8])| of([p[0], p[1], p[2]].map(f32::from), n % w, n / w).map(|v| v.clamp(0.0, 255.0) as u8);
    Image { w: i.w, h: i.h, rgba: i.rgba.chunks_exact(4).enumerate().flat_map(one).collect() }
}

/// Red letters on grey rock, with a line in another colour below them.
fn first(i: &Image) -> Image {
    let red = each(i, |[r, g, b], _, _| {
        let seen = if r < g - 6.0 { 0.0 } else { ((r - b - 28.0) / 36.0).clamp(0.0, 1.0) };
        [r * 1.14 + 6.0, g * 0.98, b * 0.9, seen * 255.0]
    });
    without_small(red, 6)
}

/// A gap between two words that is much wider than others becomes a usual one, so wide.
fn closer(i: &Image, usual: usize) -> Image {
    let (w, h) = (i.w as usize, i.h as usize);
    let empty = |x: usize| (0..h).all(|y| i.rgba[(y * w + x) * 4 + 3] < 40);
    let (mut best, mut from, mut seen) = ((0, 0), None, false);
    for x in 0..w {
        match (empty(x), from) {
            (true, None) => from = Some(x),
            (false, f) => {
                if let Some(f) = f.filter(|f| seen && x - f > best.1 - best.0) {
                    best = (f, x);
                }
                (from, seen) = (None, true);
            }
            _ => {}
        }
    }
    if best.1 - best.0 <= usual {
        return i.clone();
    }
    let (left, right) = (best.0 + usual / 2, best.1 - (usual - usual / 2));
    let rgba = (0..h).flat_map(|y| [&i.rgba[y * w * 4..(y * w + left) * 4], &i.rgba[(y * w + right) * 4..(y + 1) * w * 4]].concat()).collect();
    Image { w: (w - (right - left)) as u32, h: i.h, rgba }
}

/// Only the blue numeral and the red letters over it, not the wreath, nor the words below that are blue, too.
fn third(i: &Image) -> Image {
    // (they begin at the lower end of the numeral)
    let below = i.h as usize * 213 / 280;
    let name = each(i, |[r, g, b], _, y| {
        if y >= below {
            return [0.0; 4];
        }
        let (blue, red) = (((b - r + 20.0) / 60.0).clamp(0.0, 1.0), ((r - g - 34.0) / 50.0).clamp(0.0, 1.0));
        match blue >= red {
            true => [r.min(g), g * 1.3 + 10.0, b * 1.3 + 20.0, blue * 255.0],
            false => [r, g.min(r * 0.55), b.min(r * 0.5), red * 255.0],
        }
    });
    // (a letter of the small word over it is hardly larger than a spot that the leaves leave behind, but it is red)
    let only_red = name.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2], if p[0] > p[2] { p[3] } else { 0 }]).collect();
    let letters = Image { w: name.w, h: name.h, rgba: only_red };
    let (all, letters) = (without_small(name, 90), without_small(letters, 7));
    let one = |(a, l): (&[u8], &[u8])| if a[3] >= l[3] { [a[0], a[1], a[2], a[3]] } else { [l[0], l[1], l[2], l[3]] };
    Image { w: all.w, h: all.h, rgba: all.rgba.chunks_exact(4).zip(letters.rgba.chunks_exact(4)).flat_map(one).collect() }
}

/// Without the sign beside it that says whose mark it is, and without the light seam that lies around it in the files, as if it
/// were pressed into the board of the menu. Letters and numeral stay whole: between them the seam gets the colour of the dark
/// beside it.
fn fourth(mut i: Image) -> Image {
    let (w, h) = (i.w as usize, i.h as usize);
    for (n, p) in i.rgba.chunks_exact_mut(4).enumerate() {
        if n % w >= 142 && n / w < 42 {
            p[3] = 0;
        }
    }
    let beside = |n: usize| {
        let (x, y) = (n % w, n / w);
        let all = (y.saturating_sub(1)..(y + 2).min(h)).flat_map(move |y| (x.saturating_sub(1)..(x + 2).min(w)).map(move |x| y * w + x));
        all.filter(move |m| *m != n)
    };
    let of = |i: &Image, n: usize| [0, 1, 2].map(|c| f32::from(i.rgba[n * 4 + c]));
    let light = |i: &Image, n: usize| of(i, n).iter().zip([0.3, 0.59, 0.11]).map(|(v, much)| v * much).sum::<f32>();
    let there = |i: &Image, n: usize| i.rgba[n * 4 + 3] >= 30;
    // (cream, while the contours of the letters are golden)
    let seam = |i: &Image, n: usize, least: f32| {
        let [r, g, b] = of(i, n);
        there(i, n) && light(i, n) > least && r > b + 12.0 && (r - g).abs() < 24.0
    };
    let mixed = |i: &Image, from: &[usize]| [0, 1, 2].map(|c| (from.iter().map(|n| f32::from(i.rgba[n * 4 + c])).sum::<f32>() / from.len() as f32) as u8);
    let paint = |i: &mut Image, all: Vec<(usize, [u8; 3])>| all.into_iter().for_each(|(n, c)| i.rgba[n * 4..][..3].copy_from_slice(&c));
    // from outside
    for least in [84.0, 84.0, 84.0, 70.0] {
        let free = |n: usize| {
            let (x, y) = (n % w, n / w);
            x == 0 || y == 0 || x == w - 1 || y == h - 1 || [n - 1, n + 1, n - w, n + w].iter().any(|m| !there(&i, *m))
        };
        let goes: Vec<usize> = (0..w * h).filter(|n| seam(&i, *n, least) && free(*n)).collect();
        goes.into_iter().for_each(|n| i.rgba[n * 4 + 3] = 0);
    }
    // between the letters
    for _ in 0..4 {
        let one = |n: usize| {
            let dark: Vec<usize> = beside(n).filter(|m| there(&i, *m) && !seam(&i, *m, 95.0) && light(&i, *m) < 70.0).collect();
            (seam(&i, n, 95.0) && !dark.is_empty()).then(|| (n, mixed(&i, &dark)))
        };
        let all = (0..w * h).filter_map(one).collect();
        paint(&mut i, all);
    }
    // single ones, and holes of one
    for _ in 0..2 {
        let old = i.clone();
        for n in 0..w * h {
            let some: Vec<usize> = beside(n).filter(|m| there(&old, *m)).collect();
            match there(&old, n) {
                true if some.len() <= 2 => i.rgba[n * 4 + 3] = 0,
                false if some.len() >= 6 => {
                    paint(&mut i, vec![(n, mixed(&old, &some))]);
                    i.rgba[n * 4 + 3] = 255;
                }
                _ => {}
            }
        }
    }
    // light ones that are left at the edge, neither golden nor blue
    for _ in 0..2 {
        let one = |n: usize| {
            let [r, _, b] = of(&i, n);
            let pale = there(&i, n) && light(&i, n) > 88.0 && (-8.0..72.0).contains(&(r - b)) && beside(n).any(|m| !there(&i, m));
            let dark: Vec<usize> = beside(n).filter(|m| pale && there(&i, *m) && light(&i, *m) < 88.0).collect();
            (!dark.is_empty()).then(|| (n, mixed(&i, &dark)))
        };
        let all = (0..w * h).filter_map(one).collect();
        paint(&mut i, all);
    }
    i
}

/// The numeral of the English name is pink, that of the German one orange as both are remembered.
fn orange(i: &Image) -> Image {
    each_seen(i, |[r, g, b]| if r > 110.0 && (b > g + 12.0 || r > 200.0 && g < r * 0.5 && b > r * 0.18) { [r, r * 0.4, r * 0.04] } else { [r, g, b] })
}

fn each_seen(i: &Image, of: impl Fn([f32; 3]) -> [f32; 3]) -> Image {
    let one = |p: &[u8]| {
        let [r, g, b] = of([p[0], p[1], p[2]].map(f32::from)).map(|v| v.clamp(0.0, 255.0) as u8);
        [r, g, b, p[3]]
    };
    Image { w: i.w, h: i.h, rgba: i.rgba.chunks_exact(4).flat_map(one).collect() }
}

/// Pieces of fewer pixels than this go.
fn without_small(mut i: Image, least: usize) -> Image {
    let (w, h) = (i.w as usize, i.h as usize);
    let mut known = vec![false; w * h];
    for start in 0..w * h {
        if known[start] || i.rgba[start * 4 + 3] < 60 {
            continue;
        }
        let mut piece = vec![start];
        known[start] = true;
        let mut at = 0;
        while let Some(&p) = piece.get(at) {
            at += 1;
            let (x, y) = (p % w, p / w);
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < w && ny < h && !known[ny * w + nx] && i.rgba[(ny * w + nx) * 4 + 3] >= 60 {
                    known[ny * w + nx] = true;
                    piece.push(ny * w + nx);
                }
            }
        }
        if piece.len() < least {
            piece.into_iter().for_each(|p| i.rgba[p * 4 + 3] = 0);
        }
    }
    // (what is hardly there belongs to no piece)
    let near = |n: usize| {
        let (x, y) = ((n % w) as i32, (n / w) as i32);
        (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))).any(|(x, y)| x >= 0 && y >= 0 && x < w as i32 && y < h as i32 && known[y as usize * w + x as usize] && i.rgba[(y as usize * w + x as usize) * 4 + 3] >= 60)
    };
    let lost: Vec<usize> = (0..w * h).filter(|n| (1..60).contains(&i.rgba[n * 4 + 3]) && !near(*n)).collect();
    lost.into_iter().for_each(|n| i.rgba[n * 4 + 3] = 0);
    i
}

/// So many times as large, without steps and with clear contours. `soft`: how much of a pixel is blurred before its contours
/// are made steep, `times` times.
fn larger(i: &Image, k: usize, soft: f32, times: usize) -> Image {
    const EDGE: usize = 2;
    let (sw, sh) = (i.w as usize + 2 * EDGE, i.h as usize + 2 * EDGE);
    let mut small: Planes = std::array::from_fn(|_| vec![0.0; sw * sh]);
    for (n, p) in i.rgba.chunks_exact(4).enumerate() {
        let to = (n / i.w as usize + EDGE) * sw + n % i.w as usize + EDGE;
        let seen = f32::from(p[3]) / 255.0;
        (0..3).for_each(|c| small[c][to] = f32::from(p[c]) * seen);
        small[3][to] = f32::from(p[3]);
    }
    let (w, h) = (sw * k, sh * k);
    let large = each_one(small, |f| blurred(&stretched(&f, (sw, sh), k), (w, h), k as f32 * soft));
    // (some of the colours that the blurring took comes back)
    let [r, g, b, seen] = large;
    let [r, g, b] = each_one([r, g, b], |f| {
        let wide = blurred(&f, (w, h), k as f32 * 0.8);
        f.iter().zip(&wide).map(|(v, w)| (v + (v - w) * 0.45).clamp(0.0, 255.0)).collect()
    });
    let mut all: Planes = [r, g, b, seen];
    for _ in 0..times {
        all = steeper(all, (w, h), k as f32);
    }
    // (a little softer than it could be: what is too sharp looks as if it had been made larger)
    let all = each_one(all, |f| blurred(&f, (w, h), k as f32 * 0.17));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for n in 0..w * h {
        let seen = all[3][n].max(1.0);
        rgba.extend([0, 1, 2].map(|c| (all[c][n] * 255.0 / seen).clamp(0.0, 255.0) as u8));
        rgba.push(((all[3][n] - 127.0) * 1.5 + 127.0).clamp(0.0, 255.0) as u8);
    }
    Image { w: w as u32, h: h as u32, rgba }
}

/// Between four pixels in each direction.
fn stretched(f: &[f32], (w, h): (usize, usize), k: usize) -> Vec<f32> {
    let part = |t: f32| match t.abs() {
        t if t < 1.0 => 1.5 * t * t * t - 2.5 * t * t + 1.0,
        t if t < 2.0 => -0.5 * t * t * t + 2.5 * t * t - 4.0 * t + 2.0,
        _ => 0.0,
    };
    let of = |n: usize, most: usize| -> [(usize, f32); 4] {
        let u = (n as f32 + 0.5) / k as f32 - 0.5;
        let from = u.floor();
        std::array::from_fn(|j| ((from as i32 + j as i32 - 1).clamp(0, most as i32 - 1) as usize, part(u - from - (j as f32 - 1.0))))
    };
    let across: Vec<_> = (0..w * k).map(|x| of(x, w)).collect();
    let mut out = Vec::with_capacity(w * h * k * k);
    for y in 0..h * k {
        let down = of(y, h);
        out.extend(across.iter().map(|xs| down.iter().map(|(y, b)| b * xs.iter().map(|(x, a)| a * f[y * w + x]).sum::<f32>()).sum::<f32>()));
    }
    out
}

fn blurred(f: &[f32], (w, h): (usize, usize), by: f32) -> Vec<f32> {
    let far = (by * 3.0).ceil() as i32;
    let part: Vec<f32> = (-far..=far).map(|d| (-(d * d) as f32 / (2.0 * by * by)).exp()).collect();
    let all: f32 = part.iter().sum();
    let mut across = vec![0.0; w * h];
    for (line, out) in f.chunks_exact(w).zip(across.chunks_exact_mut(w)) {
        for (x, o) in out.iter_mut().enumerate() {
            *o = (-far..=far).zip(&part).map(|(d, p)| p * line[(x as i32 + d).clamp(0, w as i32 - 1) as usize]).sum::<f32>() / all;
        }
    }
    let mut out = vec![0.0; w * h];
    for (y, line) in out.chunks_exact_mut(w).enumerate() {
        for (d, p) in (-far..=far).zip(&part) {
            let from = (y as i32 + d).clamp(0, h as i32 - 1) as usize * w;
            line.iter_mut().zip(&across[from..from + w]).for_each(|(o, v)| *o += v * p / all);
        }
    }
    out
}

/// One step towards contours without anything between their sides: what lies on the lighter side of one gets the lightest of
/// its neighbours, and the other way round. Which side that is follows from how the picture bends across the contour there.
fn steeper(all: Planes, (w, h): (usize, usize), k: f32) -> Planes {
    let grey: Vec<f32> = (0..w * h).map(|n| 0.35 * all[0][n] + 0.45 * all[1][n] + 0.2 * all[2][n] + 0.5 * all[3][n]).collect();
    let even = blurred(&grey, (w, h), k * 0.3);
    let at = |x: usize, y: usize| even[y.min(h - 1) * w + x.min(w - 1)];
    let mut ways = [vec![0.0; w * h], vec![0.0; w * h], vec![0.0; w * h]];
    for y in 0..h {
        for x in 0..w {
            let (gx, gy) = (at(x + 1, y) - at(x.saturating_sub(1), y), at(x, y + 1) - at(x, y.saturating_sub(1)));
            let n = y * w + x;
            (ways[0][n], ways[1][n], ways[2][n]) = (gx * gx, gx * gy, gy * gy);
        }
    }
    let [a, b, c] = each_one(ways, |f| blurred(&f, (w, h), k * 0.55));
    let mut side = vec![0.0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let n = y * w + x;
            let (sin, cos) = (0.5 * (2.0 * b[n]).atan2(a[n] - c[n])).sin_cos();
            let xx = even[n + 1] - 2.0 * even[n] + even[n - 1];
            let yy = even[n + w] - 2.0 * even[n] + even[n - w];
            let xy = (even[n + w + 1] - even[n + w - 1] - even[n - w + 1] + even[n - w - 1]) / 4.0;
            side[n] = (-1.2 * (cos * cos * xx + 2.0 * cos * sin * xy + sin * sin * yy)).clamp(-1.0, 1.0);
        }
    }
    each_one(all, |f| {
        let mut out = f.clone();
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let n = y * w + x;
                let most = |a: f32, b: f32| if side[n] > 0.0 { a.max(b).max(0.0) } else { a.min(b).min(0.0) };
                let (gx, gy) = (most(f[n + 1] - f[n], f[n - 1] - f[n]), most(f[n + w] - f[n], f[n - w] - f[n]));
                out[n] = f[n] + 0.35 * side[n] * gx.hypot(gy);
            }
        }
        out
    })
}

/// With a dark line around it and a soft shadow to the lower right, so that it can be read on every ground.
fn shadowed(i: &Image, by: f32) -> Image {
    let edge = (by * 3.0).ceil() as usize;
    let (w, h) = (i.w as usize + 2 * edge, i.h as usize + 2 * edge);
    let mut seen = vec![0.0; w * h];
    for (n, p) in i.rgba.chunks_exact(4).enumerate() {
        seen[(n / i.w as usize + edge) * w + n % i.w as usize + edge] = f32::from(p[3]) / 255.0;
    }
    let (line, soft) = (blurred(&seen, (w, h), by * 0.28), blurred(&seen, (w, h), by * 0.8));
    let moved = (by * 0.6) as usize;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for n in 0..w * h {
        let (x, y) = (n % w, n / w);
        let below = if x >= moved && y >= moved { soft[(y - moved) * w + x - moved] } else { 0.0 };
        let dark = (line[n] * 2.4).min(0.9).max(below * 0.75);
        let own = seen[n];
        let all = own + dark * (1.0 - own);
        let colour = match (x.checked_sub(edge), y.checked_sub(edge)) {
            (Some(x), Some(y)) if x < i.w as usize && y < i.h as usize => {
                let p = &i.rgba[(y * i.w as usize + x) * 4..];
                [p[0], p[1], p[2]].map(f32::from)
            }
            _ => [0.0; 3],
        };
        rgba.extend(colour.map(|c| (c * own / all.max(0.001)) as u8));
        rgba.push((all * 255.0) as u8);
    }
    Image { w: w as u32, h: h as u32, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block() -> Image {
        let seen = |n: usize| (4..12).contains(&(n % 20)) && (3..9).contains(&(n / 20));
        Image { w: 20, h: 12, rgba: (0..240).flat_map(|n| if seen(n) { [200, 40, 30, 255] } else { [0; 4] }).collect() }
    }

    #[test]
    fn it_is_larger_and_its_contours_are_clear() {
        let l = larger(&block(), 5, 0.34, 6);
        assert_eq!((l.w, l.h), (24 * 5, 16 * 5));
        let at = |x: usize, y: usize| &l.rgba[(y * 120 + x) * 4..][..4];
        assert!(at(50, 40)[3] == 255 && at(50, 40)[0] > 180 && at(5, 5)[3] == 0);
        // between seen and not seen lie only few pixels
        let between = (0..120).filter(|x| (10..245).contains(&at(*x, 40)[3])).count();
        assert!(between <= 8, "{between}");
    }

    /// The light seam goes from around a letter, and a hole in it is no hole afterwards.
    #[test]
    fn a_letter_without_its_seam_is_whole() {
        let at = |n: usize| match (n % 30, n / 30) {
            (14, 14) => [230, 225, 190, 255],
            (10..18, 10..18) => [30, 24, 20, 255],
            (9..20, 9..20) => [220, 215, 170, 255],
            _ => [0; 4],
        };
        let i = fourth(Image { w: 30, h: 30, rgba: (0..900).flat_map(at).collect() });
        let seen = |x: usize, y: usize| i.rgba[(y * 30 + x) * 4 + 3] > 0;
        assert!(seen(14, 14) && i.rgba[(14 * 30 + 14) * 4] < 60);
        assert!(seen(10, 12) && !seen(9, 12) && !seen(18, 12) && !seen(19, 12) && !seen(12, 19));
    }

    #[test]
    fn small_pieces_go_and_wide_gaps_close() {
        let mut i = block();
        i.rgba[(2 * 20 + 17) * 4 + 3] = 255;
        assert_eq!(without_small(i.clone(), 4), block());
        // (the lonely one is a word of its own here: five columns between them become two)
        assert_eq!(closer(&i, 2).w, 17);
        assert_eq!(closer(&block(), 2).w, 20);
    }

    /// For looking at them: `WUSEL_NAMES` is the folder for the pictures.
    #[test]
    fn names_of_the_games() {
        for game in [GameId::S1, GameId::S2, GameId::S3, GameId::S4] {
            let Some(folder) = wusel_match::files::folder(game) else { continue };
            for language in ["de", "en"] {
                let begun = std::time::Instant::now();
                let name = match of(game, &folder, language, |_, make| make()) {
                    Ok(name) => name,
                    // (not every edition has every language)
                    Err(e) => {
                        eprintln!("{game:?} {language}: {e}");
                        continue;
                    }
                };
                eprintln!("{game:?} {language}: {}x{} in {} ms", name.w, name.h, begun.elapsed().as_millis());
                let seen = name.rgba.chunks_exact(4).filter(|p| p[3] > 200).count() as f32 / (name.w * name.h) as f32;
                assert!(name.w > 500 && (0.1..0.9).contains(&seen), "{game:?} {language}: {}x{}, {seen}", name.w, name.h);
                if let Some(to) = std::env::var_os("WUSEL_NAMES").map(std::path::PathBuf::from) {
                    let file = std::fs::File::create(to.join(format!("{}-{language}.png", wusel_menu::world::tag(game)))).unwrap();
                    let mut e = png::Encoder::new(file, name.w, name.h);
                    e.set_color(png::ColorType::Rgba);
                    e.write_header().unwrap().write_image_data(&name.rgba).unwrap();
                }
            }
        }
    }
}

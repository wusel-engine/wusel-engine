// SPDX-License-Identifier: GPL-3.0-or-later

//! Our own emblems for campaigns: one simple shape in gold on the colour of a people. They are
//! drawn from a few lines each, at any size.
//!
//! ```
//! let ship = wusel_drawings::emblems::emblem("viking", 320, 240).unwrap();
//! assert_eq!((ship.width, ship.height, ship.rgba.len()), (320, 240, 320 * 240 * 4));
//! assert!(wusel_drawings::emblems::emblem("nobody", 320, 240).is_none());
//! ```

/// Red, green, blue, four bytes a pixel, nothing is seen through.
pub struct Emblem {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

struct Sign {
    name: &'static str,
    /// The colour in the middle, and at the edge.
    ground: [[u8; 3]; 2],
    /// Forms in a square of 100 by 100, each as an outline: `M x y` begins one, `L x y` goes
    /// straight on, `Q x y x y` in a curve (its bend, its end), `Z` closes it, `O x y r` is a
    /// circle. What lies inside of two outlines of one form is a hole.
    forms: &'static [&'static str],
}

const fn sign(name: &'static str, ground: [[u8; 3]; 2], forms: &'static [&'static str]) -> Sign {
    Sign { name, ground, forms }
}

/// The peoples by the names the catalogue has for them, and what is not about one people.
const ALL: [Sign; 19] = [
    // a helmet with its crest
    sign("roman", [[163, 36, 31], [82, 13, 13]], &[
        "M 34 82 L 34 66 Q 30 60 30 50 Q 30 32 50 32 Q 70 32 70 50 L 70 54 L 60 54 L 60 60 L 70 60 L 68 82 Q 64 86 58 84 L 56 66 L 44 66 L 42 84 Q 38 86 34 82 Z",
        "M 24 40 Q 22 13 50 12 Q 78 13 78 40 L 71 38 Q 68 26 50 26 Q 32 26 29 38 Z",
    ]),
    // a ship under sail
    sign("viking", [[36, 83, 143], [13, 36, 66]], &[
        "M 12 60 Q 50 74 88 60 Q 84 80 66 82 L 34 82 Q 16 80 12 60 Z",
        "M 12 62 Q 5 46 13 34 Q 19 32 21 38 L 16 40 Q 14 50 20 62 Z",
        "M 88 62 Q 95 46 87 34 Q 81 32 79 38 L 84 40 Q 86 50 80 62 Z",
        "M 47 68 L 47 14 L 53 14 L 53 68 Z",
        "M 28 21 L 72 21 Q 66 38 73 54 Q 50 48 27 54 Q 34 38 28 21 Z",
    ]),
    // a temple on its steps
    sign("maya", [[43, 122, 61], [14, 52, 25]], &[
        "M 10 84 L 10 72 L 90 72 L 90 84 Z",
        "M 21 69 L 21 57 L 79 57 L 79 69 Z",
        "M 32 54 L 32 43 L 68 43 L 68 54 Z",
        "M 39 40 L 39 26 L 61 26 L 61 40 L 55 40 L 55 31 L 45 31 L 45 40 Z",
        "M 33 23 L 50 11 L 67 23 Z",
    ]),
    // the head of a horse
    sign("trojan", [[176, 106, 26], [84, 45, 6]], &[
        "M 30 86 Q 30 66 41 56 L 29 59 Q 20 58 20 50 L 38 29 L 40 14 L 49 24 Q 74 26 76 56 Q 77 72 72 86 Z O 43 38 3.4",
        "M 55 17 Q 88 22 86 64 L 80 64 Q 81 34 55 23 Z",
    ]),
    // a mushroom
    sign("dark", [[91, 42, 134], [34, 11, 58]], &[
        "M 12 52 Q 14 16 50 15 Q 86 16 88 52 Q 70 60 50 60 Q 30 60 12 52 Z O 32 40 6 O 54 29 5 O 68 45 7",
        "M 41 64 Q 50 65 59 64 Q 57 76 64 87 L 36 87 Q 43 76 41 64 Z",
    ]),
    // the cross with a handle
    sign("egyptian", [[196, 148, 44], [92, 60, 8]], &[
        "O 50 29 18 O 50 29 9.5",
        "M 45 45 L 55 45 L 55 51 L 78 49 L 78 61 L 55 59 L 58 88 L 42 88 L 45 59 L 22 61 L 22 49 L 45 51 Z",
    ]),
    // a tower with three roofs
    sign("asian", [[176, 44, 62], [80, 10, 30]], &[
        "M 47 8 L 53 8 L 54 15 Q 60 24 73 27 L 73 32 L 27 32 L 27 27 Q 40 24 46 15 Z",
        "M 38 34 L 62 34 Q 68 46 82 49 L 82 54 L 18 54 L 18 49 Q 32 46 38 34 Z",
        "M 33 56 L 67 56 Q 74 68 90 71 L 90 76 L 10 76 L 10 71 Q 26 68 33 56 Z",
        "M 32 78 L 68 78 L 68 88 L 56 88 L 56 81 L 44 81 L 44 88 L 32 88 Z",
    ]),
    // an axe with two blades
    sign("amazon", [[34, 128, 110], [8, 54, 48]], &[
        "M 46 10 L 54 10 L 54 90 L 46 90 Z",
        "M 57 27 Q 70 26 82 14 Q 94 34 82 56 Q 70 44 57 43 Z",
        "M 43 27 Q 30 26 18 14 Q 6 34 18 56 Q 30 44 43 43 Z",
    ]),
    // an axe with one
    sign("barbarians", [[124, 82, 40], [54, 32, 12]], &[
        "M 54 10 L 63 10 L 57 90 L 47 90 Z",
        "M 51 18 Q 34 20 22 12 Q 8 38 24 62 Q 34 46 50 44 Z",
        "M 65 22 L 76 26 L 75 38 L 64 40 Z",
    ]),
    // a column
    sign("empire", [[142, 42, 74], [62, 10, 30]], &[
        "M 22 12 L 78 12 L 78 20 L 22 20 Z",
        "M 26 23 L 74 23 Q 74 32 64 32 L 36 32 Q 26 32 26 23 Z",
        "M 35 35 L 43 35 L 43 76 L 35 76 Z",
        "M 46 35 L 54 35 L 54 76 L 46 76 Z",
        "M 57 35 L 65 35 L 65 76 L 57 76 Z",
        "M 28 79 L 72 79 L 78 89 L 22 89 Z",
    ]),
    // a trident
    sign("atlanteans", [[30, 122, 150], [6, 46, 66]], &[
        "M 46 28 L 42 28 L 50 8 L 58 28 L 54 28 L 54 90 L 46 90 Z",
        "M 25 32 L 20 32 L 28 14 L 36 32 L 32 32 Q 32 48 50 49 Q 68 48 68 32 L 64 32 L 72 14 L 80 32 L 75 32 Q 76 57 50 58 Q 24 57 25 32 Z",
    ]),
    // a windmill
    sign("frisians", [[62, 104, 160], [20, 40, 76]], &[
        "M 40 46 L 60 46 L 68 90 L 56 90 L 56 76 L 44 76 L 44 90 L 32 90 Z",
        "M 38 43 Q 50 26 62 43 Z",
        "M 47 36 L 24 6 L 14 14 L 43 40 Z",
        "M 53 36 L 76 6 L 86 14 L 57 40 Z",
        "M 43 44 L 14 66 L 21 75 L 40 54 Z",
        "M 57 44 L 86 66 L 79 75 L 60 54 Z",
    ]),
    // a long shield
    sign("nubian", [[152, 88, 34], [70, 34, 8]], &[
        "M 50 7 Q 79 15 79 50 Q 79 85 50 93 Q 21 85 21 50 Q 21 15 50 7 Z M 50 18 Q 69 24 69 50 Q 69 76 50 82 Q 31 76 31 50 Q 31 24 50 18 Z",
        "M 50 29 L 61 50 L 50 71 L 39 50 Z",
    ]),
    // lessons: a book
    sign("lessons", [[126, 128, 44], [54, 56, 10]], &[
        "M 48 28 Q 30 15 10 21 L 10 74 Q 30 68 48 81 Z",
        "M 52 28 Q 70 15 90 21 L 90 74 Q 70 68 52 81 Z",
    ]),
    // building: a house
    sign("house", [[132, 94, 46], [58, 38, 12]], &[
        "M 50 13 L 91 48 L 83 55 L 50 27 L 17 55 L 9 48 Z",
        "M 24 55 L 50 33 L 76 55 L 76 86 L 58 86 L 58 65 L 42 65 L 42 86 L 24 86 Z",
    ]),
    // fighting: two swords
    sign("swords", [[104, 110, 122], [38, 42, 52]], &[
        "M 12 10 L 20 12 L 68 60 L 60 68 L 12 20 Z",
        "M 74 54 L 80 60 L 72 67 L 84 79 L 79 85 L 66 73 L 60 80 L 54 74 Z",
        "M 88 10 L 88 20 L 57 51 L 49 43 L 80 12 Z",
        "M 43 49 L 51 57 L 40 68 L 46 74 L 40 80 L 34 73 L 21 85 L 16 79 L 28 67 L 20 60 L 26 54 L 32 60 Z",
    ]),
    // one mission: a star
    sign("star", [[31, 127, 134], [8, 52, 58]], &[
        "M 50 9 L 61 38 L 92 40 L 68 59 L 76 89 L 50 72 L 24 89 L 32 59 L 8 40 L 39 38 Z",
    ]),
    // from land to land: a globe
    sign("world", [[44, 104, 158], [10, 38, 72]], &[
        "O 50 50 39 O 50 50 34",
        "M 50 13 Q 76 50 50 87 Q 24 50 50 13 Z M 50 19 Q 68 50 50 81 Q 32 50 50 19 Z",
        "M 13 47.5 L 87 47.5 L 87 52.5 L 13 52.5 Z",
        "M 19 30 L 81 30 L 83 34.5 L 17 34.5 Z",
        "M 17 65.5 L 83 65.5 L 81 70 L 19 70 Z",
    ]),
    // any other: a banner
    sign("banner", [[94, 100, 60], [38, 42, 18]], &[
        "M 18 10 L 82 10 L 82 17 L 18 17 Z",
        "M 25 20 L 75 20 L 75 86 L 50 70 L 25 86 Z O 50 42 12",
    ]),
];

/// How many points of the drawing one pixel has in each direction.
const FINE: usize = 4;

/// The outlines of a form as lines, in the units of the drawing.
fn lines(form: &str) -> Vec<[(f32, f32); 2]> {
    let mut words = form.split_ascii_whitespace();
    let mut out = Vec::new();
    let (mut first, mut at) = ((0.0, 0.0), (0.0, 0.0));
    while let Some(what) = words.next() {
        let mut number = || words.next().and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
        let mut go = |to: (f32, f32), at: &mut (f32, f32)| {
            out.push([*at, to]);
            *at = to;
        };
        match what {
            "M" => {
                at = (number(), number());
                first = at;
            }
            "L" => go((number(), number()), &mut at),
            "Q" => {
                let (from, bend, to) = (at, (number(), number()), (number(), number()));
                const STEPS: usize = 16;
                for n in 1..=STEPS {
                    let t = n as f32 / STEPS as f32;
                    let on = |a: f32, b: f32, c: f32| (1.0 - t) * (1.0 - t) * a + 2.0 * t * (1.0 - t) * b + t * t * c;
                    go((on(from.0, bend.0, to.0), on(from.1, bend.1, to.1)), &mut at);
                }
            }
            "O" => {
                let (x, y, r) = (number(), number(), number());
                const STEPS: usize = 48;
                let on = |n: usize| {
                    let a = n as f32 / STEPS as f32 * std::f32::consts::TAU;
                    (x + r * a.cos(), y + r * a.sin())
                };
                at = on(0);
                (1..=STEPS).for_each(|n| go(on(n), &mut at));
            }
            _ => go(first, &mut at),
        }
    }
    out
}

/// How much of each pixel the forms cover, 0 to 255. The square of the drawing stands in the middle
/// and is `size` pixels large, `up` pixels above the middle.
fn cover(forms: &[&str], (w, h): (usize, usize), size: f32, up: f32) -> Vec<u8> {
    let (fw, fh) = (w * FINE, h * FINE);
    let scale = size * FINE as f32 / 100.0;
    let (left, top) = ((fw as f32 - 100.0 * scale) / 2.0, (fh as f32 - 100.0 * scale) / 2.0 - up * FINE as f32);
    let mut full = vec![false; fw * fh];
    for form in forms {
        let lines: Vec<_> = lines(form).into_iter().map(|l| l.map(|p| (left + p.0 * scale, top + p.1 * scale))).collect();
        for (y, row) in full.chunks_exact_mut(fw).enumerate() {
            let y = y as f32 + 0.5;
            let crosses = |[a, b]: &[(f32, f32); 2]| ((a.1 <= y) != (b.1 <= y)).then(|| a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
            let mut at: Vec<f32> = lines.iter().filter_map(crosses).collect();
            at.sort_by(f32::total_cmp);
            for pair in at.chunks_exact(2) {
                let to = |x: f32| ((x - 0.5).ceil().max(0.0) as usize).min(fw);
                row[to(pair[0])..to(pair[1]).max(to(pair[0]))].fill(true);
            }
        }
    }
    let of = |(x, y): (usize, usize)| {
        let n = (0..FINE).map(|r| full[(y * FINE + r) * fw + x * FINE..][..FINE].iter().filter(|f| **f).count()).sum::<usize>();
        (n * 255 / (FINE * FINE)) as u8
    };
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(of).collect()
}

/// Soft, over so many pixels to each side.
fn soft(of: &[u8], (w, h): (usize, usize), r: usize) -> Vec<u8> {
    let along = |from: &[u8], count: usize, step: usize, lines: usize, next: usize| {
        let mut out = vec![0u8; from.len()];
        for line in 0..lines {
            let at = |n: usize| line * next + n * step;
            let mut sum: usize = (0..r.min(count)).map(|n| usize::from(from[at(n)])).sum();
            for n in 0..count {
                if n + r < count {
                    sum += usize::from(from[at(n + r)]);
                }
                if n > r {
                    sum -= usize::from(from[at(n - r - 1)]);
                }
                out[at(n)] = (sum / (2 * r + 1)).min(255) as u8;
            }
        }
        out
    };
    along(&along(of, w, 1, h, w), h, w, w, 1)
}

/// The emblem of this name, or `None` if there is none. A wide one has room above and below: the
/// cards of the campaigns are lower than their pictures, and cut some of them off there.
pub fn emblem(name: &str, width: u32, height: u32) -> Option<Emblem> {
    drawn(name, (width, height), if width > height { 0.6 } else { 0.8 })
}

/// The same on a round badge with a rim and a little shadow, clear around it: for a place on a map.
pub fn badge(name: &str, size: u32) -> Option<Emblem> {
    let mut e = drawn(name, (size, size), 0.6)?;
    let r = size as f32 / 2.0;
    for (n, p) in e.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((n as u32 % size) as f32 + 0.5 - r, (n as u32 / size) as f32 + 0.5 - r);
        let from = x.hypot(y) / r;
        // (how much of the pixel lies inside of a circle that large)
        let within = |part: f32| ((part - from) * r + 0.5).clamp(0.0, 1.0);
        let (ground, all) = (within(0.78), within(0.9));
        let light = 1.0 - 0.35 * (y / r + 1.0) / 2.0;
        for (c, rim) in p.iter_mut().zip([250.0, 238.0, 206.0]) {
            *c = (f32::from(*c) * ground + rim * light * (1.0 - ground)) as u8;
            // (what is outside of the rim is its shadow)
            *c = (f32::from(*c) * all) as u8;
        }
        p[3] = (255.0 * all.max(0.55 * ((1.0 - from) / 0.1).clamp(0.0, 1.0))) as u8;
    }
    Some(e)
}

/// Where the point of a [`pin`] is, in parts of its size.
pub const POINT: (f32, f32) = (0.1, 0.92);

/// A pin with a red head: here somebody begins. It leans to the right.
pub fn pin(size: u32) -> Emblem {
    let (w, h) = (size as usize, size as usize);
    let of = |form: &str| cover(&[form], (w, h), size as f32, 0.0);
    let (needle, head) = (of("M 10 92 L 56 36 L 64 43 Z"), of("O 67 30 24"));
    let (shade, light) = (soft(&of("M 10 93 L 66 49 L 72 57 Z O 80 46 18"), (w, h), w / 24 + 1), of("O 60 22 7"));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for n in 0..w * h {
        let at = |of: &[u8]| f32::from(of[n]) / 255.0;
        let y = (n / w) as f32 / h as f32;
        // below each other, the shadow first
        let mut color = [0.0f32; 3];
        let mut there = at(&shade) * 0.5;
        let red = 1.0 - (y - 0.06).max(0.0) * 1.1;
        for (part, c) in [(at(&needle), [226.0, 230.0, 236.0]), (at(&head), [226.0 * red, 36.0 * red, 30.0 * red]), (at(&light) * 0.75, [255.0, 214.0, 206.0])] {
            let all = part + there * (1.0 - part);
            if all > 0.0 {
                color = [0, 1, 2].map(|i| (c[i] * part + color[i] * there * (1.0 - part)) / all);
            }
            there = all;
        }
        rgba.extend(color.map(|c| c.round().clamp(0.0, 255.0) as u8));
        rgba.push((there * 255.0) as u8);
    }
    Emblem { width: size, height: size, rgba }
}

/// `part`: of the smaller side, for the square of the drawing.
fn drawn(name: &str, (width, height): (u32, u32), part: f32) -> Option<Emblem> {
    let s = ALL.iter().find(|s| s.name == name)?;
    let (w, h) = (width as usize, height as usize);
    let size = part * w.min(h) as f32;
    let shape = cover(s.forms, (w, h), size, 0.0);
    let shade = soft(&shape, (w, h), (size / 40.0).ceil() as usize);
    // the light comes from above left: an edge that looks there is lit, the other one in shade
    let edge = (size / 110.0).max(1.0) as usize;
    let near = |x: isize, y: isize| {
        let there = (0..w as isize).contains(&x) && (0..h as isize).contains(&y);
        if there { f32::from(shape[y as usize * w + x as usize]) / 255.0 } else { 0.0 }
    };
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|n| a[n] + (b[n] - a[n]) * t.clamp(0.0, 1.0));
    let ground = s.ground.map(|c| c.map(f32::from));
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let (dx, dy) = ((x as f32 / w as f32 - 0.5) * 1.15, y as f32 / h as f32 - 0.42);
            let mut c = mix(ground[0], ground[1], (dx * dx + dy * dy).sqrt() * 1.5);
            // its shadow lies a little below
            let below = y.checked_sub((size / 45.0) as usize).map_or(0.0, |y| f32::from(shade[y * w + x]) / 255.0);
            c = mix(c, [0.0; 3], below * 0.6);
            let own = near(x as isize, y as isize);
            if own > 0.0 {
                let t = (y as f32 - (h as f32 - size) / 2.0) / size;
                let gold = match t {
                    _ if t < 0.5 => mix([255.0, 240.0, 176.0], [233.0, 185.0, 74.0], t * 2.0),
                    _ => mix([233.0, 185.0, 74.0], [164.0, 108.0, 24.0], t * 2.0 - 1.0),
                };
                let e = edge as isize;
                let (lit, dark) = (1.0 - near(x as isize - e, y as isize - e), 1.0 - near(x as isize + e, y as isize + e));
                let gold = mix(mix(gold, [255.0, 252.0, 226.0], lit * 0.7), [86.0, 50.0, 8.0], dark * 0.6);
                c = mix(c, gold, own);
            }
            rgba.extend(c.map(|v| v.round().clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Some(Emblem { width, height, rgba })
}

/// All names.
pub fn names() -> impl Iterator<Item = &'static str> {
    ALL.iter().map(|s| s.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_emblem_is_seen_and_stays_inside() {
        for s in &ALL {
            let shape = cover(s.forms, (100, 100), 80.0, 0.0);
            let part = shape.iter().filter(|p| **p > 127).count() as f32 / 6400.0;
            assert!((0.12..0.65).contains(&part), "{}: {part}", s.name);
            let edge = (0..100).flat_map(|n| [n, 9900 + n, n * 100, n * 100 + 99]);
            assert!(edge.map(|n| shape[n]).all(|p| p == 0), "{} is cut", s.name);
        }
    }

    #[test]
    fn marks_are_clear_around_them() {
        for name in names() {
            let b = badge(name, 80).unwrap();
            let clear = |x: usize, y: usize| b.rgba[(y * 80 + x) * 4 + 3];
            assert_eq!([clear(0, 0), clear(79, 79), clear(40, 40)], [0, 0, 255], "{name}");
        }
        let p = pin(80);
        let at = |x: f32, y: f32| p.rgba[((y * 80.0) as usize * 80 + (x * 80.0) as usize) * 4..][..4].to_vec();
        assert!(at(0.67, 0.3)[3] == 255 && at(0.67, 0.3)[0] > 150 && at(0.67, 0.3)[1] < 80);
        assert_eq!(at(0.02, 0.02)[3], 0);
        // (half way up its needle)
        assert!(at(POINT.0 + 0.30, POINT.1 - 0.32)[3] > 200);
    }

    #[test]
    fn a_hole_is_a_hole() {
        let shape = cover(&["O 50 50 40 O 50 50 20"], (100, 100), 100.0, 0.0);
        assert_eq!([shape[5050], shape[5020], shape[5002]], [0, 255, 0]);
    }

    #[test]
    fn softness_keeps_what_is_even() {
        assert!(soft(&[200; 400], (20, 20), 3)[210..212].iter().all(|v| (199..=200).contains(v)));
    }
}

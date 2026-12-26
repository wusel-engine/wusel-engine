// SPDX-License-Identifier: GPL-3.0-or-later

//! Colours that lie on the land like a thin cloth: whose land it is, where nobody can walk, what is
//! selected. Its pieces have their corners in common, on slopes as well: no place is covered twice,
//! and none is left out.

use crate::eye::{Eye, Measure};
use wusel_map::grid::{Hex, hex};

/// How a colour covers the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Weave {
    #[default]
    Full,
    /// Lines that rise to the right, with a hint of the colour between them.
    Rising,
    /// The same the other way, so that both can be seen over each other.
    Falling,
}

/// The colour of a point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tint {
    pub color: [u8; 4],
    pub weave: Weave,
    /// Whose it is: a line goes along the edge of what belongs together. 0: nobody's, without one.
    pub of: u8,
}

impl Tint {
    pub fn plain(color: [u8; 4]) -> Tint {
        Tint { color, ..Tint::default() }
    }
}

/// A piece of the cloth: three upright lines, from `tops` to `lows` on the screen, and all that is
/// between them.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Patch {
    pub across: [f32; 3],
    pub tops: [f32; 3],
    pub lows: [f32; 3],
    pub color: [u8; 4],
    weave: u32,
}

/// Neighbours have exactly the same corner, however it was worked out.
fn exact(v: f32) -> f32 {
    (v * 16.0).round() / 16.0
}

/// So many points of a row and rows become one piece: nobody can see smaller ones, and on a large
/// screen so many of them would take longer than a picture may.
pub fn step(eye: &Eye, m: &Measure) -> i32 {
    let (w, h) = (m.across * eye.zoom, m.down * eye.zoom);
    let seen = eye.size.0 as f32 * eye.size.1 as f32 / (w * h);
    (7.0 / w).ceil().max((seen / 60_000.0).sqrt().ceil()).max(1.0) as i32
}

/// The cloth over all that can be seen. `look`: the height of a point and its colour, `None` beyond
/// the edge of the land; `line`: how thick the lines along the edges are, in pixels.
pub fn lay(eye: &Eye, m: &Measure, highest: u16, line: f32, look: impl Fn(Hex) -> Option<(f32, Option<Tint>)>) -> Vec<Patch> {
    let step = step(eye, m);
    let (half, down) = (m.across * eye.zoom * step as f32 / 2.0, m.down * eye.zoom * step as f32);
    // always the same points, wherever somebody looks
    let row = |n: i32| {
        let b = n * step;
        let columns = eye.columns(m, b);
        let first = columns.start().div_euclid(step) - 2;
        let all = first..=columns.end().div_euclid(step) + 3;
        let point = |k: i32| {
            let p = hex(k * step, b);
            let (height, tint) = look(p)?;
            let (x, y) = m.flat(p);
            Some((eye.to_screen((x, y - height * m.lift)), tint))
        };
        (first, all.map(point).collect::<Vec<_>>())
    };
    let get = |r: &(i32, Vec<Option<((f32, f32), Option<Tint>)>>), k: i32| *r.1.get(usize::try_from(k - r.0).ok()?)?;
    let rows = eye.rows(m, highest);
    let (first, last) = (rows.start().div_euclid(step) - 1, rows.end().div_euclid(step) + 1);
    let mut out = Vec::new();
    let (mut above, mut here) = (row(first - 1), row(first));
    let mut edges = Vec::new();
    for n in first..=last {
        let below = row(n + 1);
        for k in here.0..here.0 + here.1.len() as i32 {
            let Some((at, Some(tint))) = get(&here, k) else { continue };
            // to the left, above to the left and right, to the right, below to the right and left
            let around = [get(&here, k - 1), get(&above, k - 1), get(&above, k), get(&here, k + 1), get(&below, k + 1), get(&below, k)];
            let flat = [0.0, -down, -down, 0.0, down, down];
            let y: [f32; 6] = std::array::from_fn(|i| around[i].map_or(at.1 + flat[i], |p| p.0.1));
            let corner = |i: usize, j: usize| exact((at.1 + y[i] + y[j]) / 3.0);
            let across = [exact(at.0 - half), exact(at.0), exact(at.0 + half)];
            let (tops, mut lows) = ([corner(0, 1), corner(1, 2), corner(2, 3)], [corner(5, 0), corner(4, 5), corner(3, 4)]);
            // the back of a hill
            (0..3).for_each(|i| lows[i] = lows[i].max(tops[i]));
            if across[2] < 0.0 || across[0] > eye.size.0 as f32 || lows.iter().all(|y| *y < 0.0) || tops.iter().all(|y| *y > eye.size.1 as f32) {
                continue;
            }
            out.push(Patch { across, tops, lows, color: tint.color, weave: tint.weave as u32 });
            if tint.of == 0 {
                continue;
            }
            let other = |i: usize| around[i].is_some_and(|p| p.1.is_none_or(|t| t.of != tint.of));
            let [r, g, b, _] = tint.color;
            let mut edge = |across: [f32; 3], tops: [f32; 3], lows: [f32; 3]| edges.push(Patch { across, tops, lows, color: [r, g, b, 240], weave: Weave::Full as u32 });
            // lines that lean are measured straight down
            let thick = line * 1.15;
            for (i, left) in [(1, 0), (2, 1)] {
                let a = [across[left], (across[left] + across[left + 1]) / 2.0, across[left + 1]];
                if other(i) {
                    let t = [tops[left], (tops[left] + tops[left + 1]) / 2.0, tops[left + 1]];
                    edge(a, t, t.map(|y| y + thick));
                }
                if other(6 - i) {
                    let l = [lows[left], (lows[left] + lows[left + 1]) / 2.0, lows[left + 1]];
                    edge(a, l.map(|y| y - thick), l);
                }
            }
            for (i, side, inside) in [(0, 0, line), (3, 2, -line)] {
                if other(i) {
                    let x = across[side];
                    let (from, to) = (x.min(x + inside), x.max(x + inside));
                    edge([from, (from + to) / 2.0, to], [tops[side]; 3], [lows[side]; 3]);
                }
            }
        }
        (above, here) = (here, below);
    }
    out.append(&mut edges);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEASURE: Measure = Measure { across: 16.0, down: 9.0, lift: 2.0 };

    /// How often each pixel is covered, as the graphics card counts it.
    fn covered(patches: &[Patch], (w, h): (u32, u32)) -> Vec<u8> {
        let mut out = vec![0u8; (w * h) as usize];
        for p in patches {
            for i in 0..2 {
                let (from, to) = (p.across[i], p.across[i + 1]);
                for x in 0..w {
                    let at = x as f32 + 0.5;
                    if at < from || at >= to {
                        continue;
                    }
                    let part = (at - from) / (to - from);
                    let y = |c: &[f32; 3]| c[i] + (c[i + 1] - c[i]) * part;
                    let (top, low) = (y(&p.tops), y(&p.lows));
                    for y in 0..h {
                        out[(y * w + x) as usize] += u8::from((top..low).contains(&(y as f32 + 0.5)));
                    }
                }
            }
        }
        out
    }

    /// Hills that are not steeper than land that is seen from the front.
    fn height(p: Hex) -> f32 {
        ((p.a * 7 + p.b * 5) % 4) as f32
    }

    #[test]
    fn every_place_is_covered_once() {
        let size = (300, 200);
        for zoom in [0.17, 0.3, 0.45, 1.0, 2.3] {
            for middle in [(0.0, 0.0), (311.7, -95.3)] {
                let eye = Eye { middle, zoom, size };
                // (nobody sees the hills between the points of a coarse cloth)
                let of = |p: Hex| if step(&eye, &MEASURE) == 1 { height(p) } else { 0.0 };
                let all = lay(&eye, &MEASURE, 4, 2.0, |p| Some((of(p), Some(Tint::plain([255; 4])))));
                let covered = covered(&all, size);
                // (a pixel exactly on a line may go to both)
                let wrong = covered.iter().filter(|n| **n != 1).count();
                assert!(wrong * 1000 < covered.len(), "zoom {zoom}, {middle:?}: {wrong} of {}", covered.len());
                assert!(!covered.contains(&0), "zoom {zoom}, {middle:?}: a gap");
            }
        }
    }

    #[test]
    fn a_line_goes_along_every_edge() {
        let eye = Eye { middle: (0.0, 0.0), zoom: 1.0, size: (300, 200) };
        let tint = |of: u8| Tint { color: [of, 0, 0, 60], weave: Weave::Full, of };
        let lay = |look: &dyn Fn(Hex) -> Option<Tint>| lay(&eye, &MEASURE, 0, 2.0, |p| Some((0.0, look(p))));
        let lines = |all: &[Patch]| all.iter().filter(|p| p.color[3] == 240).count();
        assert_eq!(lines(&lay(&|_| Some(tint(1)))), 0);
        // one point alone has six sides, and its neighbours the same six
        assert_eq!(lines(&lay(&|p| Some(tint(if p == hex(0, 0) { 2 } else { 1 })))), 12);
        assert_eq!(lines(&lay(&|p| (p == hex(0, 0)).then(|| tint(2)))), 6);
        assert_eq!(lines(&lay(&|p| Some(tint(u8::from(p == hex(0, 0)))))), 6);
        // beyond the edge of the land there is no neighbour
        let alone = super::lay(&eye, &MEASURE, 0, 2.0, |p| (p == hex(0, 0)).then(|| (0.0, Some(tint(1)))));
        assert_eq!((alone.len(), lines(&alone)), (1, 0));
    }

    #[test]
    fn a_far_view_has_few_pieces() {
        for size in [(1920, 1080), (3840, 2160)] {
            for zoom in [0.03, 0.1, 0.5, 1.0] {
                let eye = Eye { middle: (0.0, 0.0), zoom, size };
                let all = lay(&eye, &MEASURE, 0, 2.0, |_| Some((0.0, Some(Tint::plain([9; 4])))));
                assert!(all.len() < 70_000, "{size:?} {zoom}: {}", all.len());
            }
        }
    }
}

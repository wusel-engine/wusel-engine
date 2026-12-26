// SPDX-License-Identifier: GPL-3.0-or-later

//! Small pictures of our own for Settlers IV: a list, a speech bubble and an exclamation mark for
//! messages and chat, arrows for the size of their box, and a plus for the numbers to choose. They are lit from above on the left like
//! the metal of its panel, and drawn in the size they are shown in, so that they stay clear at 16
//! pixels.

use crate::objects::SpriteCache;
use crate::sprite::{Batch, SpriteRef};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Sign {
    /// Everything: three lines.
    All,
    /// What people say.
    Talk,
    /// What the game tells.
    Note,
    /// Something can be added.
    More,
    /// A box opens, or folds up.
    Up,
    Down,
    /// To where it was before.
    Back,
    /// It gets large, or smaller again.
    Larger,
    Smaller,
    /// A box is folded up.
    Folded,
    /// Something can be pulled to another place.
    Grip,
    /// A window closes.
    Cross,
    /// To look at a place without going there.
    Eye,
    /// How strong a computer player is: so many of three steps, as in the menus.
    Level(u8),
}

/// A colour in the light, as it is, and in the shadow.
type Tone = [[f32; 3]; 3];

pub(super) const GOLD: [u8; 3] = [226, 170, 52];
/// The same of what is chosen.
pub(super) const BRIGHT: [u8; 3] = [255, 232, 140];
pub(super) const ORANGE: [u8; 3] = [240, 138, 30];
pub(super) const RED: [u8; 3] = [226, 60, 28];
pub(super) const PALE: [u8; 3] = [206, 204, 180];
/// The levels of computer players.
pub(super) const EASY: [u8; 3] = [246, 206, 52];
pub(super) const FAIR: [u8; 3] = [240, 138, 32];
pub(super) const HARD: [u8; 3] = [214, 44, 36];
/// The steps that are not reached.
const EMPTY: [u8; 3] = [150, 146, 136];
const EDGE: [f32; 3] = [24.0, 16.0, 8.0];
/// They go from -1 to 1, with a little room around them for the edge.
const HALF: f32 = 1.1;

fn tone(colour: [u8; 3]) -> Tone {
    let c = colour.map(f32::from);
    [c.map(|v| v + (255.0 - v) * 0.55), c, c.map(|v| v * 0.45)]
}

/// Distance to the edge of a box with round corners, negative within: its middle, half its size.
fn plate([x, y]: [f32; 2], [cx, cy]: [f32; 2], [w, h]: [f32; 2], round: f32) -> f32 {
    let (dx, dy) = ((x - cx).abs() - w + round, (y - cy).abs() - h + round);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round
}

/// The same of a stroke from one point to another, with the width it has at both.
fn stroke([x, y]: [f32; 2], a: [f32; 2], b: [f32; 2], wide: [f32; 2]) -> f32 {
    let (ux, uy) = (b[0] - a[0], b[1] - a[1]);
    let t = (((x - a[0]) * ux + (y - a[1]) * uy) / (ux * ux + uy * uy)).clamp(0.0, 1.0);
    (x - a[0] - t * ux).hypot(y - a[1] - t * uy) - (wide[0] + (wide[1] - wide[0]) * t)
}

/// An arrow without a shaft that points up, its tip here.
fn arrow(at: [f32; 2], tip: f32) -> f32 {
    let side = |x: f32| stroke(at, [0.0, tip], [x, tip + 0.62], [0.19, 0.17]);
    side(-0.74).min(side(0.74))
}

fn shape(sign: Sign, at: [f32; 2]) -> f32 {
    let [x, y] = at;
    match sign {
        Sign::All => {
            let line = |c: f32| ((x + 0.68).hypot(y - c) - 0.17).min(plate(at, [0.2, c], [0.62, 0.145], 0.12));
            line(-0.58).min(line(0.0)).min(line(0.58))
        }
        Sign::Talk => plate(at, [0.0, -0.2], [0.86, 0.58], 0.34).min(stroke(at, [-0.28, 0.25], [-0.52, 0.8], [0.2, 0.03])),
        Sign::Note => stroke(at, [0.0, -0.72], [0.0, 0.2], [0.27, 0.13]).min(x.hypot(y - 0.68) - 0.22),
        Sign::More => plate(at, [0.0, 0.0], [0.8, 0.22], 0.08).min(plate(at, [0.0, 0.0], [0.22, 0.8], 0.08)),
        Sign::Up => arrow(at, -0.34),
        Sign::Down => arrow([x, -y], -0.34),
        Sign::Back => arrow([y, x], -0.34),
        // (up to a line, or down from it: two arrows would be those that turn the pages of a list)
        Sign::Larger => plate(at, [0.0, -0.66], [0.8, 0.16], 0.08).min(arrow(at, -0.12)),
        Sign::Smaller => plate(at, [0.0, -0.66], [0.8, 0.16], 0.08).min(arrow([x, -y], -0.7)),
        Sign::Cross => stroke(at, [-0.6, -0.6], [0.6, 0.6], [0.18, 0.18]).min(stroke(at, [0.6, -0.6], [-0.6, 0.6], [0.18, 0.18])),
        // (where two circles meet, and the pupil in it)
        Sign::Eye => {
            let lens = (x.hypot(y - 0.56) - 1.12).max(x.hypot(y + 0.56) - 1.12);
            ((lens + 0.12).abs() - 0.12).min(x.hypot(y) - 0.26)
        }
        Sign::Folded => arrow([y, -x], -0.34),
        Sign::Grip => [-0.55, 0.0, 0.55].into_iter().fold(f32::MAX, |d, c| d.min(plate(at, [0.0, c], [0.8, 0.12], 0.08))),
        // (of those that are not reached only the foot is there)
        Sign::Level(full) => (0..3).fold(f32::MAX, |d, i| {
            let high = if i < full { 0.35 + 0.27 * f32::from(i) } else { 0.18 };
            d.min(plate(at, [0.64 * (f32::from(i) - 1.0), 0.9 - high], [0.24, high], 0.08))
        }),
    }
}

/// The three dots in the bubble.
fn dots(sign: Sign, [x, y]: [f32; 2]) -> f32 {
    let dot = |c: f32| (x - c).hypot(y + 0.2) - 0.13;
    if sign == Sign::Talk { dot(-0.42).min(dot(0.0)).min(dot(0.42)) } else { f32::MAX }
}

/// A step that is not reached.
fn is_empty(sign: Sign, [x, _]: [f32; 2]) -> bool {
    matches!(sign, Sign::Level(full) if x > 0.64 * (f32::from(full) - 1.5))
}

/// One of them, `side` pixels wide and high.
fn picture(sign: Sign, side: u32, colour: [u8; 3]) -> Vec<u8> {
    let tones = [tone(colour), tone(EMPTY)];
    let pixel = 2.0 * HALF / side as f32;
    let within = |d: f32| (0.5 - d / pixel).clamp(0.0, 1.0);
    let mut out = Vec::with_capacity((side * side * 4) as usize);
    for n in 0..side * side {
        let at = [n % side, n / side].map(|v| (v as f32 + 0.5) * pixel - HALF);
        let [x, y] = at;
        let [light, middle, dark] = tones[usize::from(is_empty(sign, at))];
        let d = shape(sign, at);
        let slope = [shape(sign, [x + pixel, y]) - shape(sign, [x - pixel, y]), shape(sign, [x, y + pixel]) - shape(sign, [x, y - pixel])];
        let long = slope[0].hypot(slope[1]).max(1e-6);
        let lit = -(0.6 * slope[0] + 0.8 * slope[1]) / long * (1.0 + d / 0.16).clamp(0.0, 1.0) - 0.3 * y;
        let (to, part) = if lit > 0.0 { (light, lit.min(1.0)) } else { (dark, (-lit).min(1.0)) };
        let body = within(d) * (1.0 - within(dots(sign, at)));
        let c: [f32; 3] = std::array::from_fn(|i| EDGE[i] * (1.0 - body) + (middle[i] * (1.0 - part) + to[i] * part) * body);
        // (the dark line around it is never thinner than a pixel)
        let seen = within(d - (0.9 * pixel).max(0.1));
        out.extend([c[0], c[1], c[2], seen * 255.0].map(|v| v.clamp(0.0, 255.0) as u8));
    }
    out
}

/// Those that have been drawn.
#[derive(Default)]
pub(super) struct Signs(HashMap<(Sign, u32, [u8; 3]), SpriteRef>);

impl Signs {
    /// Draws one in the middle of a place, as large as fits.
    pub(super) fn draw(&mut self, (device, queue): (&wgpu::Device, &wgpu::Queue), cache: &mut SpriteCache, batch: &mut Batch, sign: Sign, colour: [u8; 3], [x, y, w, h]: [f32; 4]) {
        let side = w.min(h).round().clamp(8.0, 128.0);
        let n = side as u32;
        let s = *self.0.entry((sign, n, colour)).or_insert_with(|| cache.atlas.add(device, queue, n, n, &picture(sign, n, colour), [0.0; 2]));
        batch.push_rect(&s, [x + ((w - side) / 2.0).round(), y + ((h - side) / 2.0).round(), side, side], [255; 4]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing is cut off at the edge, and at 16 pixels no two look alike.
    #[test]
    fn small_and_still_different() {
        const ALL: [Sign; 11] = [
            Sign::All, Sign::Talk, Sign::Note, Sign::More, Sign::Up, Sign::Down, Sign::Larger, Sign::Smaller, Sign::Level(1), Sign::Level(2), Sign::Level(3),
        ];
        for side in [16_u32, 18, 24, 40] {
            let seen = |sign: Sign| picture(sign, side, GOLD).chunks(4).map(|p| p[3] > 127).collect::<Vec<_>>();
            for sign in ALL {
                let all = seen(sign);
                assert_eq!(all.len(), (side * side) as usize);
                let corner = [0, side - 1, side * (side - 1), side * side - 1];
                assert!(corner.iter().all(|&n| !all[n as usize]), "{sign:?} {side}");
                assert!(all.iter().filter(|s| **s).count() > (side * side / 8) as usize, "{sign:?} {side}");
            }
            for (a, b) in [(0, 1), (1, 2), (0, 2), (2, 3), (4, 5), (4, 6), (5, 7), (6, 7)] {
                let (a, b) = (seen(ALL[a]), seen(ALL[b]));
                let other = a.iter().zip(&b).filter(|(a, b)| a != b).count();
                assert!(other > (side * side / 6) as usize, "{side}: {other}");
            }
            // (whoever sees no colours counts them)
            let steps = [1, 2, 3].map(|n| seen(Sign::Level(n)).into_iter().filter(|s| *s).count());
            assert!(steps[0] + steps[0] / 4 < steps[1] && steps[1] + steps[1] / 4 < steps[2], "{side}: {steps:?}");
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies behind and around things: banks of mist, pegs with and without
//! a flag, strips of cloth. All of them are frames that are stretched in the
//! middle only (`Cmd::Nine`), so everything with a shape stands in a corner.
//!
//! Sizes are units of a screen 1080 high; the frames are painted `FINE`
//! times as large, mist (which has no fine lines) just as large.

use crate::{
    figures::*,
    pen::{Pen, Put, Rgb, long, noise, rough, round_box, smooth},
};

pub const FINE: f32 = 2.0;
pub const MIST: [f32; 3] = [251.0, 244.0, 226.0];
const SUN: [f32; 3] = [250.0, 208.0, 112.0];

/// How deep a point lies inside a box with round corners.
fn depth(x: f32, y: f32, (l, t, r, b): (f32, f32, f32, f32), round: f32) -> f32 {
    let dx = (x - (l + r) / 2.0).abs() - (r - l) / 2.0 + round;
    let dy = (y - (t + b) / 2.0).abs() - (b - t) / 2.0 + round;
    round - long(dx.max(0.0), dy.max(0.0)) - dx.max(dy).min(0.0)
}

/// Morning mist: thick in the middle, torn at its edge. Everything `rim`
/// units inside the picture is thick enough to read on, whatever moves
/// behind it.
pub struct Mist {
    pub w: f32,
    pub h: f32,
    pub rim: f32,
    /// Size of the billows and how far they reach.
    pub size: f32,
    pub wild: f32,
    pub round: f32,
    pub thick: f32,
    pub seed: u32,
}

impl Mist {
    /// Alpha at a point.
    fn at(&self, x: f32, y: f32) -> f32 {
        let n = |seed: u32| (rough(x / self.size, y / (self.size * 0.7), seed, 2) - 0.5) * 4.6 * self.wild;
        let (dx, dy) = (n(self.seed).clamp(-self.wild, self.wild), n(self.seed + 20).clamp(-self.wild, self.wild));
        // the place where it is half there, before the wind came
        let half = (self.rim - self.wild) * 0.42;
        let d = depth(x + dx, y + dy, (half, half, self.w - half, self.h - half), self.round);
        let soft = self.rim - self.wild - half;
        // it frays a little where it is thin
        let frays = (rough(x / 34.0, y / 24.0, self.seed + 40, 2) - 0.5) * soft * 0.4;
        let a = smooth(-soft * 1.25, soft, d + frays * (1.0 - smooth(0.0, soft, d)));
        a * self.thick * smooth(0.0, 12.0, x.min(y).min(self.w - x).min(self.h - y))
    }

    /// `k`: pixels per unit.
    pub fn paint(&self, k: f32) -> Pen {
        let size = |v: f32| (v * k) as usize;
        Pen::made(size(self.w), size(self.h), |x, y| [MIST[0], MIST[1], MIST[2], self.at(x / k, y / k)])
    }
}

/// Mist has no fine lines: half as many pixels as units are enough.
pub const COARSE: f32 = 0.5;
pub const BANK_EDGE: f32 = 150.0;
pub const BANK_OUT: f32 = 46.0;

/// The large bank behind a page, a sheet or along the lower edge. About as
/// large as it is used, so that the billows keep their shape.
pub fn bank() -> Pen {
    Mist { w: 1500.0, h: 760.0, rim: 74.0, size: 150.0, wild: 27.0, round: 80.0, thick: 0.965, seed: 3 }.paint(COARSE)
}

pub const PATCH_EDGE: f32 = 84.0;
pub const PATCH_OUT: f32 = 42.0;

/// A patch for a few words.
pub fn patch() -> Pen {
    Mist { w: 560.0, h: 184.0, rim: 58.0, size: 84.0, wild: 19.0, round: 46.0, thick: 0.96, seed: 12 }.paint(1.0)
}

fn fine(w: f32, h: f32) -> Pen {
    let mut p = Pen::new((w * FINE) as usize, (h * FINE) as usize);
    p.put = Put::at(0.0, 0.0, FINE);
    p
}

/// Of a place on the map: how much its frame reaches out of it, and the size
/// of the corners.
pub const PLACE_OUT: f32 = 62.0;
pub const PLACE_EDGE: f32 = 128.0;
/// Where the pole of a place stands, from the left of the frame.
const POLE: f32 = 103.0;

/// A place that can be chosen: mist and a bare pole, or, for whoever is
/// there, a flag and the settler who carries it.
pub fn place(there: bool, seed: u32) -> Pen {
    let (w, h) = (PLACE_EDGE * 2.0 + 90.0, PLACE_EDGE * 2.0 + 4.0);
    let mut p = fine(w, h);
    // the mist begins at the pole
    let m = Mist { w: w - 54.0, h, rim: 66.0, size: 104.0, wild: 24.0, round: 56.0, thick: 0.955, seed };
    p.pixels(|x, y| {
        let (x, y) = (x / FINE, y / FINE);
        [MIST[0], MIST[1], MIST[2], if x < 54.0 { 0.0 } else { m.at(x - 54.0, y) }]
    });
    let foot = h - 40.0;
    if there {
        let cloth = Cloth { top: 9.0, w: 92.0, h: 54.0, color: RED };
        p.at(Put::at(POLE, foot, 1.0).flipped(), |p| flag(p, 192.0, Some(cloth), 0.92));
        p.at(Put::at(POLE - 34.0, foot + 4.0, 0.56), |p| settler(p, &Settler::new(Pose::Hold)));
    } else {
        p.at(Put::at(POLE, foot, 1.0), |p| flag(p, 78.0, None, 0.92));
    }
    p
}

#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Still,
    Here,
    Chosen,
    Down,
}

/// Corners of the frames of rows and buttons, and how far they reach out.
pub const ROW_EDGE: f32 = 42.0;
pub const ROW_OUT: f32 = 10.0;
/// Where the pegs stand.
const PEG: f32 = 32.0;

/// A line of a list, a stop along a trail: a peg, a flag for whoever is
/// there. `trail`: dots lead from one to the next. Rows can be high: only
/// what is the same everywhere (the pole) goes through the middle.
pub fn stop(s: State, trail: bool) -> Pen {
    let (w, h) = (ROW_EDGE * 2.0 + 60.0, ROW_EDGE * 2.0 + 2.0);
    let mut p = fine(w, h);
    let here = s == State::Here || s == State::Down;
    if here {
        let sun = if s == State::Down { [244.0, 186.0, 78.0] } else { SUN };
        // a patch of sunlight, torn at its right end
        p.pixels(|x, y| {
            let (x, y) = (x / FINE, y / FINE);
            let torn = (noise(y / 9.0, 1.0, 5) - 0.5) * 16.0 + (noise(y / 3.0, 2.0, 6) - 0.5) * 6.0;
            let d = depth(x + torn * smooth(w / 2.0, w, x), y, (PEG - 8.0, 11.0, w - 13.0, h - 11.0), 13.0);
            [sun[0], sun[1], sun[2], smooth(-1.5, 3.0, d) * 0.92]
        });
    }
    if trail {
        for y in [4.0, 13.0, h - 13.0, h - 4.0] {
            p.oval(PEG, y, 2.3, 2.3, INK, 0.4);
        }
    }
    let foot = h - 17.0;
    if here {
        let cloth = Cloth { top: 5.0, w: 28.0, h: 21.0, color: RED };
        p.at(Put::at(PEG, foot + 3.0, 1.0).flipped(), |p| flag(p, foot - 5.0, Some(cloth), 0.6));
    } else if s == State::Chosen {
        // chosen before: a golden pennant
        let cloth = Cloth { top: 4.0, w: 22.0, h: 16.0, color: [201, 138, 28] };
        p.at(Put::at(PEG, foot, 1.0).flipped(), |p| flag(p, foot - 13.0, Some(cloth), 0.5));
        let y = h - 14.0;
        p.line(&format!("M{} {y}H{}", ROW_EDGE + 4.0, w - 22.0), 4.4, RED, 1.0);
        p.line(&format!("M{} {y}H{}", ROW_EDGE - 2.0, ROW_EDGE + 8.0), 4.4, RED, 1.0);
    } else {
        p.at(Put::at(PEG, foot, 1.0).flipped(), |p| flag(p, 19.0, None, 0.5));
    }
    p
}

fn underline(p: &mut Pen, from: f32, to: f32, y: f32, wide: f32) {
    p.line(&format!("M{} {y}H{}", from + wide, to - wide - 2.0), wide, RED, 1.0);
}

pub const TAB_EDGE: f32 = 14.0;

/// Words that can be pressed, without a pole: lit and underlined.
pub fn word(s: State) -> Pen {
    let (w, h) = (TAB_EDGE * 2.0 + 24.0, TAB_EDGE * 2.0 + 4.0);
    let mut p = fine(w, h);
    if s != State::Chosen {
        let sun = if s == State::Down { [244.0, 186.0, 78.0] } else { SUN };
        p.pixels(|x, y| {
            let d = depth(x / FINE, y / FINE, (1.5, 1.5, w - 1.5, h - 1.5), 10.0);
            [sun[0], sun[1], sun[2], smooth(-1.5, 1.5, d) * 0.92]
        });
    }
    underline(&mut p, 6.0, w - 6.0, h - 5.0, 5.0);
    p
}

pub const SLIP_EDGE: f32 = 16.0;
pub const SLIP_OUT: f32 = 4.0;

/// A strip of light cloth with an ink edge.
pub fn slip(fill: Rgb, line: Rgb, wide: f32, low: f32) -> Pen {
    let n = SLIP_EDGE * 2.0 + 16.0;
    let mut p = fine(n, n);
    let (a, r) = (SLIP_OUT + wide / 2.0, 9.0);
    let side = n - 2.0 * a;
    if low > 0.0 {
        p.fill(&round_box(a, a + low, side, side - 1.0, r), [28, 18, 8], 0.35);
    }
    let d = round_box(a, a, side, side, r);
    p.fill(&d, fill, 1.0);
    p.inside(&d, |p| p.line(&format!("M0 {}H{n}", n - a - 1.0), 7.0, [120, 84, 40], 0.14));
    p.line(&d, wide, line, 1.0);
    p
}

pub const SAIL_EDGE: f32 = 84.0;
pub const SAIL_OUT: f32 = 38.0;

/// The one button a page is about: a large flag with its name on it.
pub fn sail(s: State) -> Pen {
    let (w, h) = (SAIL_EDGE * 2.0 + 120.0, SAIL_EDGE * 2.0 + 4.0);
    let mut p = fine(w, h);
    let (x, top, low) = (SAIL_OUT + 6.0, SAIL_OUT + 1.0, h - SAIL_OUT - 1.0);
    let (r, notch) = (w - SAIL_OUT + 4.0, 26.0);
    let m = (top + low) / 2.0;
    let cloth = format!(
        "M{x} {top}C{} {} {} {} {r} {top}L{} {m}L{r} {low}C{} {} {} {} {x} {low}Z",
        x + w * 0.2,
        top - 7.0,
        x + w * 0.4,
        top + 8.0,
        r - notch,
        x + w * 0.4,
        low + 8.0,
        x + w * 0.2,
        low - 7.0
    );
    let here = s == State::Here || s == State::Down;
    if here {
        // sunlight around it
        for n in 0..7 {
            p.line(&cloth, 38.0 - 3.0 * n as f32, [255, 226, 150], 0.11);
        }
        p.line(&cloth, 17.0, [255, 226, 150], 1.0);
    }
    let color = match s {
        State::Here => [208, 52, 34],
        State::Down => [150, 30, 20],
        _ => RED,
    };
    p.fill(&cloth, color, 1.0);
    p.inside(&cloth, |p| {
        p.line(&format!("M{} {}q20 {} -8 {}", w * 0.36, top - 20.0, h * 0.4, h), 30.0, [255; 3], 0.12);
        p.line(&format!("M{} {}q18 {} -8 {}", w * 0.62, top - 20.0, h * 0.4, h), 34.0, [0; 3], 0.16);
    });
    p.line(&cloth, 4.4, INK, 1.0);
    p.oval(x + 4.0, h - 7.0, 15.0, 5.0, [28, 18, 8], 0.4);
    pole(&mut p, h - 8.0, 14.0, x, 1.0);
    knob(&mut p, x, 14.0, if here { 1.25 } else { 1.0 });
    p
}

pub const CARD_EDGE: f32 = 136.0;
pub const CARD_OUT: f32 = 12.0;

/// Behind an island: the flag planted on its far shore, light around it, and
/// the boat that has just arrived.
pub fn landed(down: bool) -> Pen {
    let (w, h) = (CARD_EDGE * 2.0 + 4.0, CARD_EDGE * 2.0 + 4.0);
    let mut p = fine(w, h);
    let glow = if down { 1.0 } else { 0.85 };
    p.pixels(|x, y| {
        let d = depth(x / FINE, y / FINE, (46.0, 40.0, w - 46.0, h - 150.0), 90.0);
        [255.0, 222.0, 140.0, smooth(-40.0, 22.0, d) * glow]
    });
    let cloth = Cloth { top: 8.0, w: 80.0, h: 44.0, color: RED };
    p.at(Put::at(w - 52.0, 132.0, 1.0).flipped(), |p| flag(p, 120.0, Some(cloth), 0.85));
    // all of it in a corner of the frame, or it would be stretched
    p.at(Put::at(40.0, 86.0, 0.36), boat);
    p
}

pub fn knob_picture() -> Pen {
    let mut p = Pen::new(96, 96);
    p.put = Put::at(48.0, 48.0, 1.0);
    p.oval(0.0, 3.0, 45.0, 45.0, [28, 18, 8], 0.3);
    p.oval(0.0, 0.0, 44.0, 44.0, INK, 1.0);
    p.oval(0.0, 0.0, 36.0, 36.0, GOLD, 1.0);
    p.oval(-9.0, -11.0, 15.0, 12.0, [250, 214, 128], 0.9);
    p
}

pub const LIT_EDGE: f32 = 26.0;
pub const LIT_OUT: f32 = 10.0;

/// Sunlight around a control or a banner that somebody is at. The middle
/// stays open for what stands there.
pub fn lit(down: bool) -> Pen {
    let n = LIT_EDGE * 2.0 + 20.0;
    let mut p = fine(n, n);
    let sun = if down { [250.0, 190.0, 70.0] } else { [255.0, 214.0, 110.0] };
    p.pixels(|x, y| {
        let d = depth(x / FINE, y / FINE, (3.0, 3.0, n - 3.0, n - 3.0), 14.0);
        [sun[0], sun[1], sun[2], smooth(-3.0, 1.5, d) * 0.95]
    });
    p.line(&round_box(5.0, 5.0, n - 10.0, n - 10.0, 12.0), 2.6, INK, 0.85);
    p
}

/// Pieces of a cloth for a name: at the pole, the middle, the tail. White,
/// so that they can be tinted; the ink stays ink.
pub fn cloth(tail: bool) -> Pen {
    let (w, h) = if tail { (CLOTH_TAIL, CLOTH_H) } else { (900.0, CLOTH_H) };
    let mut p = fine(w, h);
    let (t, b) = (3.5, h - 3.5);
    if tail {
        let d = format!("M-9 {t}H{}L{} {}L{} {b}H-9Z", w - 4.0, w - 21.0, h / 2.0, w - 4.0);
        p.fill(&d, [255; 3], 1.0);
        p.inside(&d, |p| p.fill(&format!("M-9 {t}H8L-2 {b}H-9Z"), [0; 3], 0.12));
        p.line(&d, 3.6, INK, 1.0);
    } else {
        let d = format!("M-9 {t}H{}V{b}H-9Z", w + 9.0);
        p.fill(&d, [255; 3], 1.0);
        p.inside(&d, |p| p.fill(&format!("M-9 {}H{}V{b}H-9Z", b - 8.0, w + 9.0), [0; 3], 0.1));
        p.line(&d, 3.6, INK, 1.0);
    }
    p
}

/// Height of the cloth, and how long its tail is.
pub const CLOTH_H: f32 = 64.0;
pub const CLOTH_TAIL: f32 = 34.0;

/// The pole of a banner: its top, and a piece of any length.
pub fn mast(top: bool) -> Pen {
    let mut p = fine(24.0, if top { 22.0 } else { 300.0 });
    if top {
        pole(&mut p, 40.0, 12.0, 12.0, 0.9);
        knob(&mut p, 12.0, 11.0, 0.95);
    } else {
        pole(&mut p, 340.0, -40.0, 12.0, 0.9);
    }
    p
}

/// A stop on the road of a campaign: the size of its picture, and where its
/// pole stands.
pub const STOP: (f32, f32) = (150.0, 132.0);
pub const STOP_FOOT: (f32, f32) = (54.0, 118.0);

/// `Chosen`: this mission is won. `Still`: it can be played. `Down`: not yet.
pub fn stop_flag(s: State) -> Pen {
    let mut p = fine(STOP.0, STOP.1);
    let color = match s {
        State::Chosen => RED,
        State::Down => [205, 196, 176],
        _ => CREAM,
    };
    if s == State::Down {
        // still in the mist
        let m = Mist { w: STOP.0 - 24.0, h: STOP.1, rim: 44.0, size: 50.0, wild: 11.0, round: 50.0, thick: 0.9, seed: 21 };
        p.pixels(|x, y| [MIST[0], MIST[1], MIST[2], if x < 48.0 { 0.0 } else { m.at(x / FINE - 24.0, y / FINE) }]);
    }
    let cloth = Cloth { top: 8.0, w: 82.0, h: 46.0, color };
    p.at(Put::at(STOP_FOOT.0, STOP_FOOT.1, 1.0), |p| flag(p, 104.0, Some(cloth), 0.8));
    p
}

/// Behind the stop where somebody is: light, and the settler who has walked
/// there. `Chosen`: only light.
pub fn stop_here(s: State) -> Pen {
    let mut p = fine(STOP.0, STOP.1);
    let (cx, cy) = (92.0, 48.0);
    let a = if s == State::Chosen { 0.75 } else { 1.0 };
    p.pixels(|x, y| {
        let d = long((x / FINE - cx) / 57.0, (y / FINE - cy) / 47.0);
        [255.0, 218.0, 116.0, (1.0 - smooth(0.72, 1.0, d)) * a]
    });
    if s != State::Chosen {
        p.at(Put::at(24.0, STOP_FOOT.1 + 3.0, 0.5), |p| settler(p, &Settler::new(Pose::Walk)));
    }
    p
}

/// One of the dots a road is made of.
pub const DOT: f32 = 18.0;

pub fn dot() -> Pen {
    let mut p = fine(DOT, DOT);
    p.oval(DOT / 2.0, DOT / 2.0 + 0.6, 8.0, 6.2, INK, 0.85);
    p.oval(DOT / 2.0, DOT / 2.0, 5.6, 3.9, CREAM, 1.0);
    p
}

/// The golden flag on an island where everything is won.
pub fn won() -> Pen {
    let mut p = fine(76.0, 92.0);
    let cloth = Cloth { top: 6.0, w: 54.0, h: 34.0, color: [214, 150, 34] };
    p.at(Put::at(12.0, 84.0, 1.0), |p| flag(p, 74.0, Some(cloth), 0.72));
    p.line("M31 32l6 7l12 -14", 4.4, CREAM, 1.0);
    p
}

/// Mist over an island whose files are missing.
pub fn veil() -> Pen {
    let (w, h) = crate::sea::ISLE;
    let mut p = Mist { w, h, rim: 74.0, size: 70.0, wild: 15.0, round: 88.0, thick: 0.93, seed: 33 }.paint(1.0);
    p.put = Put::at(w / 2.0, h / 2.0 + 2.0, 1.0);
    p.line("M-13 -4V-14Q-13 -28 0 -28Q13 -28 13 -14V-4", 6.0, INK, 1.0);
    p.fill(&round_box(-19.0, -5.0, 38.0, 30.0, 5.0), INK, 1.0);
    p.oval(0.0, 8.0, 4.0, 5.0, CREAM, 1.0);
    p
}

/// The way back. White, to be tinted.
pub fn arrow() -> Pen {
    let mut p = fine(44.0, 36.0);
    p.line("M40 18H6M20 4L6 18L20 32", 4.6, [255; 3], 1.0);
    p
}

/// Nobody and nothing is here yet.
pub fn asleep() -> Pen {
    let mut p = fine(210.0, 150.0);
    p.oval(104.0, 136.0, 84.0, 9.0, [28, 18, 8], 0.25);
    // against a milestone
    p.inked("M22 134V84Q22 58 46 58Q70 58 70 84V134Z", [176, 168, 154], 3.4, INK);
    p.line("M36 82H56M36 94H56", 3.0, [112, 104, 92], 1.0);
    p.at(Put::at(96.0, 134.0, 0.62), |p| settler(p, &Settler::new(Pose::Sleep)));
    snore(&mut p, 138.0, 62.0, 0.62);
    p
}

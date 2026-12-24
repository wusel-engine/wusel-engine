// SPDX-License-Identifier: GPL-3.0-or-later

//! The things that stand on the map: flags, the small settler, his boat.
//! Drawn by hand as paths, all with the same thick ink line.

use crate::pen::{Pen, Put, Rgb, oval, round_box};

pub const INK: Rgb = [42, 28, 16];
pub const CREAM: Rgb = [255, 246, 223];
pub const RED: Rgb = [185, 40, 27];
pub const GOLD: Rgb = [230, 172, 56];
pub const WOOD: Rgb = [168, 113, 58];
const LEATHER: Rgb = [90, 55, 25];
const SHOE: Rgb = [109, 68, 32];
const TROUSERS: Rgb = [166, 120, 68];
const SKIN: Rgb = [243, 189, 140];
const NOSE: Rgb = [233, 154, 114];
const BLUE: Rgb = [61, 107, 140];

/// The cloth of a flag, waving, with a swallow's tail.
pub struct Cloth {
    /// How far below the top of the pole it hangs.
    pub top: f32,
    pub w: f32,
    pub h: f32,
    pub color: Rgb,
}

/// The banner of somebody who plays, in units.
pub const BANNER: (f32, f32) = (60.0, 58.0);

/// `own`: only its cloth, white where the person's colour shall be. Else all
/// but the cloth.
pub fn banner(p: &mut Pen, own: bool) {
    const FOOT: (f32, f32) = (9.0, 54.0);
    let cloth = Cloth { top: 5.0, w: 45.0, h: 31.0, color: [255; 3] };
    p.at(Put::at(FOOT.0, FOOT.1, 1.0), |p| {
        if own {
            // the pole that comes with it lies below the other one
            flag(p, 48.0, Some(cloth), 0.55);
        } else {
            pole(p, 0.0, -48.0, 0.0, 0.62);
            knob(p, 0.0, -48.0, 0.62);
        }
    });
}

/// A place nobody has: a pole and a rolled up cloth.
pub fn bare(p: &mut Pen) {
    p.at(Put::at(9.0, 54.0, 1.0), |p| {
        flag(p, 48.0, None, 0.55);
        let cloth = "M2 -42Q24 -48 44 -42Q24 -36 2 -38Z";
        p.inked(cloth, CREAM, 2.0, INK);
    });
}

pub const TENT: (f32, f32) = (46.0, 38.0);

pub fn tent(p: &mut Pen) {
    p.oval(23.0, 34.0, 22.0, 4.0, [28, 18, 8], 0.3);
    p.line("M23 5V1", 2.6, INK, 1.0);
    p.inked("M23 4C19 16 12 26 3 33H43C34 26 27 16 23 4Z", CREAM, 2.4, INK);
    p.fill("M23 5C26 16 33 26 41 32H33C28 24 24 14 23 5Z", RED, 0.85);
    p.inked("M23 12C21 21 18 28 16 33H29C27 28 25 21 23 12Z", LEATHER, 1.8, INK);
}

/// A pole in the ground at 0, 0; the cloth flies to the right (use
/// `Put::flipped` for the other way).
pub fn flag(p: &mut Pen, high: f32, cloth: Option<Cloth>, k: f32) {
    p.oval(5.0 * k, 1.0 * k, 17.0 * k, 6.0 * k, [28, 18, 8], 0.38);
    pole(p, 0.0, -high, 0.0, k);
    if let Some(c) = cloth {
        let (t, w, h) = (-high + c.top, c.w, c.h);
        let wave = h * 0.16;
        let shape = format!(
            "M0 {t}C{} {} {} {} {w} {t}L{} {}L{w} {}C{} {} {} {} 0 {}Z",
            w * 0.3,
            t - wave,
            w * 0.55,
            t + wave * 1.2,
            w - h * 0.32,
            t + h * 0.52,
            t + h,
            w * 0.55,
            t + h + wave * 1.2,
            w * 0.3,
            t + h - wave,
            t + h
        );
        p.fill(&shape, c.color, 1.0);
        p.inside(&shape, |p| {
            let fold = |x: f32| format!("M{} {}q{} {} {} {}", w * x, t - 20.0, w * 0.13, h * 0.7, -w * 0.04, h + 50.0);
            p.line(&fold(0.22), w * 0.13, [255; 3], 0.13);
            p.line(&fold(0.64), w * 0.17, [0; 3], 0.17);
        });
        p.line(&shape, 4.0 * k, INK, 1.0);
        // the pole again, over the edge of the cloth
        pole(p, 0.0, -high, 0.0, k);
    }
    knob(p, 0.0, -high, k);
}

pub fn pole(p: &mut Pen, from: f32, to: f32, x: f32, k: f32) {
    p.line(&format!("M{x} {from}V{to}"), 10.0 * k, INK, 1.0);
    p.line(&format!("M{x} {}V{}", from - k, to + k), 4.6 * k, WOOD, 1.0);
}

pub fn knob(p: &mut Pen, x: f32, y: f32, k: f32) {
    p.oval(x, y, 9.2 * k, 9.2 * k, INK, 1.0);
    p.oval(x, y, 5.9 * k, 5.9 * k, GOLD, 1.0);
    p.oval(x - 1.6 * k, y - 1.8 * k, 1.9 * k, 1.7 * k, [255, 226, 150], 1.0);
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pose {
    Stand,
    /// One arm stretched out to a pole at his right side.
    Hold,
    Walk,
    Sleep,
}

pub struct Settler {
    pub pose: Pose,
    pub coat: Rgb,
    pub cap: Rgb,
    pub beard: Rgb,
}

impl Settler {
    pub fn new(pose: Pose) -> Settler {
        Settler { pose, coat: BLUE, cap: RED, beard: [207, 141, 69] }
    }
}

/// Round, with a large nose and always busy. His feet are at 0, 0, he is
/// about 160 high and looks to the right.
pub fn settler(p: &mut Pen, s: &Settler) {
    const L: f32 = 4.2;
    p.oval(0.0, 0.0, 42.0, 8.0, [28, 18, 8], 0.35);
    if s.pose == Pose::Walk {
        p.line("M-14 -34L-27 -12", 17.0, INK, 1.0);
        p.line("M-14 -34L-27 -12", 9.5, [138, 98, 54], 1.0);
        p.inked("M-39 -11q2 -11 13 -9l7 9q-3 8 -12 8z", LEATHER, L, INK);
        p.line("M10 -34L20 -13", 17.0, INK, 1.0);
        p.line("M10 -34L20 -13", 9.5, TROUSERS, 1.0);
        p.inked("M10 -14h17q15 2 14 13h-30z", SHOE, L, INK);
    } else {
        for x in [-14.0, 12.0] {
            p.line(&format!("M{x} -34V-10"), 17.0, INK, 1.0);
            p.line(&format!("M{x} -34V-10"), 9.5, TROUSERS, 1.0);
        }
        p.inked("M-24 -13h18q12 2 12 13h-30z", SHOE, L, INK);
        p.inked("M2 -13h18q12 2 12 13h-30z", SHOE, L, INK);
    }
    // coat and belt
    let coat = "M-27 -80C-36 -58 -37 -40 -36 -29Q0 -18 35 -29C36 -46 32 -64 25 -80Z";
    p.fill(coat, s.coat, 1.0);
    p.inside(coat, |p| p.line("M-30 -84Q-40 -50 -34 -20", 14.0, [0; 3], 0.16));
    p.line(coat, L, INK, 1.0);
    p.inked("M-35 -47Q0 -36 34 -47L35 -37Q0 -26 -36 -37Z", LEATHER, L, INK);
    p.inked(&round_box(1.0, -45.0, 15.0, 13.0, 3.0), GOLD, 3.0, INK);
    // head, beard, cap
    p.inked(&oval(0.0, -98.0, 29.0, 29.0), SKIN, L, INK);
    p.inked(
        "M-29 -97C-33 -72 -16 -52 6 -56C24 -60 31 -74 29 -88C18 -78 8 -82 -2 -84C-14 -86 -20 -92 -29 -97Z",
        s.beard,
        L,
        INK,
    );
    let cap = "M-32 -108C-32 -128 -20 -142 -2 -146C-14 -150 -26 -150 -38 -142C-28 -164 14 -168 24 -142C30 -130 33 -120 32 -108Z";
    p.fill(cap, s.cap, 1.0);
    p.inside(cap, |p| p.line("M-30 -106C-30 -124 -20 -136 -4 -142", 13.0, [0; 3], 0.15));
    p.line(cap, L, INK, 1.0);
    p.inked("M-35 -103C-16 -116 16 -117 34 -104L33 -115C15 -127 -15 -126 -34 -114Z", [138, 90, 44], L, INK);
    if s.pose == Pose::Sleep {
        p.line("M7 -97q5 5 10 0", 3.6, INK, 1.0);
    } else {
        p.oval(12.0, -98.0, 4.0, 4.4, INK, 1.0);
    }
    p.inked(&oval(29.0, -90.0, 13.0, 10.5), NOSE, L, INK);
    p.oval(25.0, -93.0, 3.6, 2.6, [255, 206, 178], 0.9);
    // the ear
    p.fill(&oval(-16.0, -93.0, 7.0, 8.0), SKIN, 1.0);
    p.line("M-11 -99C-18 -104 -25 -98 -23 -91C-21 -85 -14 -85 -11 -89", 3.6, INK, 1.0);
    // the arm
    let (arm, hand) = if s.pose == Pose::Hold || s.pose == Pose::Walk {
        ("M-4 -70Q16 -56 36 -68", (39.0, -69.0))
    } else {
        ("M-12 -70Q2 -52 18 -56", (21.0, -56.0))
    };
    p.line(arm, 18.0, INK, 1.0);
    p.line(arm, 10.0, s.coat, 1.0);
    p.inked(&oval(hand.0, hand.1, 8.5, 8.5), SKIN, L, INK);
}

/// Heading right; 0, 0 is on the water line, about 145 wide and 140 high.
pub fn boat(p: &mut Pen) {
    const L: f32 = 4.0;
    p.line("M-78 10q18 -9 36 0q18 9 36 0q18 -9 36 0q18 9 36 0", 5.0, [223, 243, 245], 0.85);
    p.line("M6 -22V-128", 8.0, INK, 1.0);
    let sail = "M6 -124C52 -112 60 -66 50 -36Q26 -46 6 -38Z";
    p.fill(sail, CREAM, 1.0);
    p.inside(sail, |p| {
        p.fill("M6 -100C36 -92 50 -84 62 -76L62 -56C46 -66 30 -72 6 -76Z", RED, 1.0);
        p.line("M4 -124V-36", 12.0, [0; 3], 0.1);
    });
    p.line(sail, L, INK, 1.0);
    p.at(Put::at(-30.0, -4.0, 0.5), |p| settler(p, &Settler { cap: BLUE, ..Settler::new(Pose::Stand) }));
    let hull = "M-66 -30Q0 -16 68 -36C64 -8 48 8 34 8H-34C-52 8 -62 -8 -66 -30Z";
    p.fill(hull, [138, 90, 44], 1.0);
    p.inside(hull, |p| {
        p.line("M-66 6Q0 16 64 0", 12.0, [0; 3], 0.2);
        p.line("M-60 -15Q0 -3 60 -20", 3.0, INK, 0.55);
    });
    p.line(hull, L, INK, 1.0);
}

/// For somebody who sleeps.
pub fn snore(p: &mut Pen, x: f32, y: f32, k: f32) {
    let z = |p: &mut Pen, x: f32, y: f32, k: f32| p.at(Put::at(x, y, k), |p| p.line("M-8 -9H8L-8 9H8", 5.0, [89, 67, 45], 1.0));
    z(p, x, y, k);
    z(p, x + 20.0 * k, y - 26.0 * k, k * 1.3);
    z(p, x + 46.0 * k, y - 60.0 * k, k * 1.7);
}

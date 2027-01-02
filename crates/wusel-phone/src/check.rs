// SPDX-License-Identifier: GPL-3.0-or-later

//! What must be true of every page on every phone. For tests: here with made-up pages, and in a game with its own.

use crate::arrange::Laid;
use crate::size::{FINGER, Glass, POINT, SMALLEST};

/// Phones as people have them: dots, and how many in a millimetre.
pub const PHONES: [(f32, f32, f32); 8] = [
    (2400.0, 1080.0, 15.5),
    (2340.0, 1080.0, 16.5),
    (1600.0, 720.0, 10.6),
    (2778.0, 1284.0, 18.0),
    (2960.0, 1440.0, 20.8),
    (1920.0, 1080.0, 15.8),
    (3120.0, 1440.0, 19.7),
    (2208.0, 1768.0, 14.7),
];

/// Each of them for a right-hander and a left-hander.
pub fn glasses() -> impl Iterator<Item = Glass> {
    PHONES.into_iter().flat_map(|(w, h, mm)| [false, true].map(|left_handed| Glass { left_handed, ..Glass::new(w, h, mm) }))
}

/// What is wrong: things that leave the glass or lie on each other, buttons too small for a finger, words that are
/// too small or cut off.
pub fn faults<D>(l: &Laid<D>, g: Glass) -> Vec<String> {
    let mut all = Vec::new();
    for (i, (a, p)) in l.parts.iter().enumerate() {
        if p.x < 0.0 || p.y < 0.0 || p.right() > g.w || p.bottom() > g.h {
            all.push(format!("{a:?} {p:?} leaves the glass"));
        }
        for (b, q) in l.parts[i + 1..].iter().filter(|b| p.overlaps(&b.1, 0.5)) {
            all.push(format!("{a:?} {p:?} lies on {b:?} {q:?}"));
        }
    }
    let least = FINGER * g.mm - 1.0;
    let end = l.inside.as_ref().map_or(0.0, |i| i.at.bottom() - 1.0);
    for (i, a) in l.spots.iter().enumerate() {
        for b in l.spots[i + 1..].iter().filter(|b| a.at.overlaps(&b.at, 0.5)) {
            all.push(format!("two buttons on each other: {:?} and {:?}", a.at, b.at));
        }
        // (what scrolls is cut off at the edge of its window)
        if (a.at.w < least || a.at.h < least) && (!a.scrolls || a.at.bottom() < end) {
            all.push(format!("a button is too small for a finger: {:?}", a.at));
        }
    }
    for t in &l.told {
        if t.size < SMALLEST * POINT * g.mm {
            all.push(format!("too small to read: {t:?}"));
        }
        if !t.fits {
            all.push(format!("has no room: {t:?}"));
        }
    }
    all
}

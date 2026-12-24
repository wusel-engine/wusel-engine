// SPDX-License-Identifier: GPL-3.0-or-later

//! The sounds of the signals between allies. They are our own, the same in every game: no file
//! of an original is used for something it did not have.

use crate::mixer::Sample;
use std::f32::consts::TAU;
use std::sync::{Arc, LazyLock};

/// What an ally says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Look here: two small bells, the second one higher.
    Look,
    /// Attack here: a horn, twice.
    Attack,
    /// Help here: three quick bells.
    Help,
}

pub const RATE: u32 = 44_100;

/// A note: when it begins (seconds), its pitch, how long it rings, how loud it is.
struct Note(f32, f32, f32, f32);

/// The strength of each partial, and its pitch against that of the note.
const BELL: [(f32, f32); 4] = [(1.0, 1.0), (0.45, 2.0), (0.22, 3.01), (0.1, 5.4)];
const HORN: [(f32, f32); 6] = [(1.0, 1.0), (0.7, 2.0), (0.5, 3.0), (0.28, 4.0), (0.15, 5.0), (0.07, 6.0)];

fn sound(seconds: f32, partials: &[(f32, f32)], rise: f32, notes: &[Note]) -> Vec<f32> {
    let mut out = vec![0.0; (seconds * RATE as f32) as usize];
    let whole: f32 = partials.iter().map(|p| p.0).sum();
    for Note(from, hz, rings, loud) in notes {
        let start = (from * RATE as f32) as usize;
        for (i, v) in out.iter_mut().enumerate().skip(start) {
            let t = (i - start) as f32 / RATE as f32;
            let envelope = (t / rise).min(1.0) * (-t / rings).exp();
            // (high partials fade sooner)
            let tone = partials.iter().map(|(a, k)| a * (-t * (k - 1.0) * 1.5).exp() * (TAU * hz * k * t).sin());
            *v += loud * envelope * tone.sum::<f32>() / whole;
        }
    }
    // no click at the end
    let last = (RATE / 50) as usize;
    let n = out.len();
    for (i, v) in out.iter_mut().rev().take(last.min(n)).enumerate() {
        *v *= i as f32 / last as f32;
    }
    out
}

/// One channel at [`RATE`].
pub fn wave(kind: Kind) -> Vec<f32> {
    match kind {
        Kind::Look => sound(1.1, &BELL, 0.004, &[Note(0.0, 783.99, 0.22, 0.55), Note(0.13, 1174.66, 0.3, 0.6)]),
        Kind::Attack => sound(1.0, &HORN, 0.03, &[Note(0.0, 220.0, 0.16, 0.8), Note(0.24, 293.66, 0.28, 0.95)]),
        Kind::Help => {
            let three = [Note(0.0, 1046.5, 0.1, 0.6), Note(0.12, 1046.5, 0.1, 0.6), Note(0.24, 880.0, 0.3, 0.65)];
            sound(1.0, &BELL, 0.003, &three)
        }
    }
}

/// The same for the mixer.
pub(crate) fn sample(kind: Kind) -> Arc<Sample> {
    static ALL: LazyLock<[Arc<Sample>; 3]> =
        LazyLock::new(|| [Kind::Look, Kind::Attack, Kind::Help].map(|k| Arc::new(Sample::new(RATE, 1, wave(k)))));
    ALL[kind as usize].clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_not_too_loud() {
        for kind in [Kind::Look, Kind::Attack, Kind::Help] {
            let all = wave(kind);
            let most = all.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!((0.2..0.95).contains(&most), "{kind:?}: {most}");
            assert!(all.len() <= RATE as usize * 6 / 5);
            assert!(all.last().is_some_and(|v| v.abs() < 0.01));
        }
    }
}

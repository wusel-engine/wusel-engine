// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What is to be heard: sounds belong to pictures of the work animations. They
//! are found by comparing two moments, so nothing has to be kept about who is
//! working.

use crate::doing::{Act, Doing};
use wusel_formats_s2::content::sound;
use wusel_s2::data::Job;

/// Pictures of a work's whole animation, as the original counts them.
fn pictures(job: Job, act: Act) -> u32 {
    match act {
        Act::Chop => 118,
        Act::Quarry => 64,
        Act::Fish { .. } => 232,
        Act::Harvest | Act::Sow | Act::PickGrapes => 88,
        Act::Plant | Act::PlantVine => 36,
        Act::Hammer => 28,
        Act::BuildShip => 42,
        Act::Level | Act::BuildPile | Act::UncoverPile | Act::TakeCoal => 69,
        Act::Dig => 84,
        Act::Cheer => 16,
        Act::Shoot => 13,
        Act::Gut | Act::Skin => 45,
        Act::Aim => 1,
        Act::Craft => match job {
            Job::Baker | Job::Miller => 120,
            Job::Brewer => 128,
            Job::Miner => 160,
            Job::IronFounder => 272,
            Job::Armorer => 280,
            Job::Metalworker => 230,
            Job::PigBreeder => 240,
            Job::Helper => 112,
            _ => 136,
        },
    }
}

/// The sound that belongs to picture `n`. `side`: where a builder stands.
fn sound_of(job: Job, act: Act, n: u32, side: i8) -> Option<usize> {
    let when = |yes: bool, sound: usize| yes.then_some(sound);
    match act {
        Act::Chop if n == 90 => Some(sound::TREE_FALLS),
        Act::Chop => when((10..82).contains(&n) && (n - 10) % 8 == 3, sound::WOODCUTTER),
        Act::Quarry => when(n % 8 == 5, sound::STONEMASON),
        Act::Fish { .. } => when(n == 2 || n == 218, sound::FISHER),
        Act::Harvest | Act::PickGrapes => when(n % 8 == 3, sound::FARMER),
        Act::Plant | Act::PlantVine if n == 35 => Some(sound::FORESTER),
        Act::Plant | Act::PlantVine => when(n == 7 || n == 18, sound::SHOVEL),
        Act::Hammer if n % 4 != 2 => None,
        Act::Hammer if side != 0 && !(12..=19).contains(&n) => Some(sound::HAMMER),
        Act::Hammer => when(side != 0, sound::HAMMER_KNEELING),
        Act::Level | Act::BuildPile | Act::UncoverPile | Act::TakeCoal => {
            when(matches!(n, 5 | 46 | 60), sound::SHOVEL).or(when(n == 20 || n == 28, sound::BUTCHER))
        }
        Act::BuildShip => when(matches!(n, 1 | 5 | 9 | 23 | 27), sound::HAMMER)
            .or(when(matches!(n, 12 | 20), sound::HAMMER_KNEELING)),
        Act::Dig => match n {
            14 | 36 | 58 => Some(sound::STONEMASON),
            4 | 20 | 26 | 42 | 48 | 64 | 70 | 76 | 82 => Some(81),
            _ => None,
        },
        Act::Cheer => when(n == 4, sound::GEOLOGIST_FOUND),
        Act::Shoot => when(n == 12, sound::HUNTER),
        Act::Sow | Act::Gut | Act::Skin | Act::Aim => None,
        Act::Craft => match job {
            Job::Baker => when(n % 8 == 4 && (n < 16 || n > 104), sound::BAKER),
            Job::Miller => when(n % 40 == 20, sound::MILLER),
            Job::Brewer => when(n == 5, sound::BREWER),
            Job::Miner => when(n % 8 == 3, sound::MINER),
            Job::IronFounder => when(n < 182 && n % 16 == 3, sound::FURNACE),
            Job::Minter => when(n < 91 && n % 8 == 3, sound::FURNACE),
            Job::Armorer => when(n < 200 && n % 8 == 5, sound::ARMORER),
            Job::Metalworker => match n % 23 {
                3 | 7 => Some(sound::HAMMER_KNEELING),
                9 => Some(sound::CARPENTER),
                17 => Some(sound::CARPENTER + 1),
                _ => None,
            },
            Job::Carpenter => match n % 8 {
                3 => Some(sound::CARPENTER),
                7 => Some(sound::CARPENTER + 1),
                _ => None,
            },
            Job::Butcher => when(n % 6 == 5, sound::BUTCHER),
            Job::PigBreeder => when(n == 26, sound::PIGS),
            Job::Helper => when((8..104).contains(&n) && n % 8 == 4, sound::WELL),
            _ => None,
        },
    }
}

/// The sounds of a work after game frame `before` up to `now`.
pub fn of_work(job: Job, doing: Doing, side: i8, before: u32, now: u32) -> impl Iterator<Item = usize> {
    let count = pictures(job, doing.act);
    let picture = |frame: u32| {
        let done = frame.checked_sub(doing.since)? as u64;
        Some((done * count as u64 / doing.length.max(1) as u64).min(count as u64) as u32)
    };
    let first = picture(before).map_or(0, |n| n + 1);
    let end = picture(now).map_or(0, |n| (n + 1).min(count));
    (first..end).filter_map(move |n| sound_of(job, doing.act, n, side))
}

/// Milliseconds between two crackles of a fire, on average.
const CRACKLE: u32 = 1200;

/// Whether a fire crackles between two moments. `who`: any number that belongs
/// to the fire.
pub fn fire(who: u32, before: u32, now: u32) -> bool {
    let shift = who % CRACKLE;
    let round = |ms: u32| ms.wrapping_add(shift) / CRACKLE;
    round(before) != round(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(job: Job, act: Act, length: u32, step: u32) -> Vec<usize> {
        let doing = Doing { act, since: 100, length };
        let mut out = Vec::new();
        let mut before = 99;
        while before < 100 + length {
            let now = before + step;
            out.extend(of_work(job, doing, 1, before, now));
            before = now;
        }
        out
    }

    /// Nothing is lost or doubled, however fast the game runs.
    #[test]
    fn each_sound_once() {
        let chop = all(Job::Woodcutter, Act::Chop, 498, 1);
        assert_eq!(chop.iter().filter(|&&s| s == sound::WOODCUTTER).count(), 9);
        assert_eq!(chop.last(), Some(&sound::TREE_FALLS));
        for step in [2, 7, 50, 1000] {
            assert_eq!(all(Job::Woodcutter, Act::Chop, 498, step), chop, "{step}");
        }
        assert_eq!(all(Job::Fisher, Act::Fish { caught: true }, 232, 1), [sound::FISHER; 2]);
    }

    #[test]
    fn silence_before_and_after() {
        let doing = Doing { act: Act::Quarry, since: 100, length: 50 };
        assert_eq!(of_work(Job::Stonemason, doing, 0, 0, 99).count(), 0);
        assert_eq!(of_work(Job::Stonemason, doing, 0, 150, 200).count(), 0);
        assert_eq!(of_work(Job::Stonemason, doing, 0, 99, 150).count(), 8);
    }

    #[test]
    fn a_fire_crackles_now_and_then() {
        let count = (0..60_000).step_by(50).filter(|&t| fire(77, t, t + 50)).count();
        assert_eq!(count, 50);
    }
}

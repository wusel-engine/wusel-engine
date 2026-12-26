// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Settlers II: which action makes which sound in which step of its animation. Sounds have
//! the numbers of the first editions' archive `SOUND.LST`; [`file`] knows the files of the
//! History Edition.

use crate::ear::Hearing;
use crate::{Notice, Rng, Sound};

/// Everything in the view is equally loud, as in the original; the short way out only
/// avoids sudden ends. `stereo` is ours.
pub const HEARING: Hearing = Hearing { full: 1.0, beyond: 48.0, near: 0.0, stereo: 0.0 };
/// With stereo switched on.
pub const STEREO: f32 = 0.7;

/// Something that can be heard while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Doing {
    // work outside
    Chop,
    Quarry,
    Plant,
    Harvest,
    Fish,
    /// Hunter; to the east he aims longer.
    Shoot {
        east: bool,
    },
    Dig,
    Cheer,
    /// Planer on a building site.
    Level,
    /// Builder at the side of a site; in front of it he is silent.
    Build,
    BuildShip,
    // fights
    Attack,
    /// Three ways to parry, 0-2, against a soldier of this rank, 0-4.
    Parry {
        way: u8,
        rank: u8,
    },
    /// Is hit by a soldier of this rank.
    Hit {
        by: u8,
    },
    Die,
    /// A carrier in his boat, from one point to the next.
    Row,
    // houses at work
    Brewery,
    Sawmill,
    Armory,
    Mint,
    IronSmelter,
    Slaughterhouse,
    Metalworks,
    Mine,
    Bakery,
    Well,
    PigFarm,
    // what goes on and on, without steps
    Mill,
    /// Pigs at their farm, with its productivity in percent.
    Pigs {
        productivity: u8,
    },
    Fire,
    Sheep,
    Duck,
    // buildings of Return to the Roots' own
    Vineyard,
    Winery,
    Temple,
    Charburner,
    Tannery,
}

/// Pictures of the shipwright's 42 steps, from 299.
#[rustfmt::skip]
const SHIPWRIGHT: [u16; 42] = [
    299, 300, 301, 302, 299, 300, 301, 302, 299, 300, 301, 302,
    303, 303, 304, 304, 305, 305, 306, 306, 307, 307,
    299, 300, 301, 302, 299, 300, 301, 302,
    308, 309, 310, 311, 312, 313, 308, 309, 310, 311, 312, 313,
];

impl Doing {
    /// Everything but fights.
    pub fn is_work(self) -> bool {
        !matches!(self, Self::Attack | Self::Parry { .. } | Self::Hit { .. } | Self::Die)
    }

    /// Into how many steps the animation is divided; 0 for what goes on and on.
    pub fn steps(self) -> u32 {
        match self {
            Self::Chop => 118,
            Self::Quarry => 64,
            Self::Plant => 36,
            Self::Harvest => 88,
            Self::Fish => 232,
            Self::Shoot { east } => {
                if east {
                    13
                } else {
                    8
                }
            }
            Self::Dig => 84,
            Self::Cheer | Self::Die => 16,
            Self::Level => 69,
            Self::Build => 28,
            Self::BuildShip => 42,
            Self::Attack | Self::Parry { .. } | Self::Hit { .. } | Self::Row => 8,
            Self::Brewery => 128,
            Self::Sawmill | Self::Mint | Self::Slaughterhouse => 136,
            Self::Armory => 280,
            Self::IronSmelter => 272,
            Self::Metalworks | Self::Tannery => 230,
            Self::Mine => 160,
            Self::Bakery => 120,
            Self::Well => 112,
            Self::PigFarm => 240,
            Self::Winery | Self::Temple | Self::Vineyard | Self::Charburner => 88,
            Self::Mill | Self::Pigs { .. } | Self::Fire | Self::Sheep | Self::Duck => 0,
        }
    }

    /// The sound that begins with step `n`.
    pub fn sound(self, n: u32) -> Option<Sound> {
        let full = |when: bool, number| when.then_some(Sound::new(number, 255.0));
        let less = |when: bool, number, volume| when.then_some(Sound::new(number, volume));
        let hammer = |number| Some(Sound { number, volume: [101.0 / 255.0, 160.0 / 255.0] });
        match self {
            Self::Chop if n == 90 => full(true, 85),
            Self::Chop => full((10..82).contains(&n) && (n - 10) % 8 == 3, 53),
            Self::Quarry => full(n % 8 == 5, 56),
            Self::Plant if n == 35 => full(true, 57),
            Self::Plant => less(n == 7 || n == 18, 76, 200.0),
            Self::Harvest => full(n % 8 == 3, 64),
            Self::Fish => full(n == 2 || n == 218, 62),
            Self::Shoot { east } => full(n == if east { 12 } else { 7 }, 74),
            Self::Dig if matches!(n, 14 | 36 | 58) => full(true, 56),
            Self::Dig => full(matches!(n, 4 | 20 | 26 | 42 | 48 | 64 | 70 | 76 | 82), 81),
            Self::Cheer => full(n == 4, 107),
            Self::Level if n == 20 || n == 28 => less(true, 66, 200.0),
            Self::Level => less(matches!(n, 5 | 46 | 60), 76, 200.0),
            Self::Build if n % 4 != 2 => None,
            Self::Build => hammer(if (12..=19).contains(&n) { 72 } else { 78 }),
            Self::BuildShip => {
                let picture = SHIPWRIGHT[n.min(41) as usize];
                let first = n == 0 || SHIPWRIGHT[n.min(41) as usize - 1] != picture;
                match picture {
                    300 => hammer(78),
                    303 | 307 if first => hammer(72),
                    _ => None,
                }
            }
            Self::Attack => full(n == 3, 103),
            Self::Parry { way, rank } => {
                let clash = if rank < 2 { way < 2 } else { way == 0 };
                full(clash && n == 5, 101)
            }
            Self::Hit { by } => full(n == if by >= 4 { 6 } else { 4 }, 105),
            Self::Die => full(n == 6, 104),
            Self::Row => full(n == 2, 84),
            Self::Brewery => full(n == 5, 51),
            Self::Sawmill if n % 8 == 7 => full(true, 55),
            Self::Sawmill => full(n % 8 == 3, 54),
            Self::Armory => full(n < 200 && n % 8 == 5, 52),
            Self::Mint => full(n < 91 && n % 8 == 3, 58),
            Self::IronSmelter => full(n < 182 && n % 16 == 3, 58),
            Self::Slaughterhouse => full(n % 6 == 5, 66),
            Self::Metalworks | Self::Tannery => match n % 23 {
                3 | 7 => less(true, 72, 100.0),
                9 => full(true, 54),
                17 => full(true, 55),
                _ => None,
            },
            Self::Mine => full(n % 8 == 3, 59),
            Self::Bakery => {
                full(n % 8 == 4 && ((8..16).contains(&n) || (104..112).contains(&n)), 68)
            }
            Self::Well => full(n % 8 == 4 && (8..104).contains(&n), 82),
            Self::PigFarm => full(n == 26, 65),
            Self::Vineyard | Self::Charburner => less(n % 8 == 3, 76, 200.0),
            Self::Winery => full(n == 5, 81),
            Self::Temple => full(n == 5, 93),
            Self::Mill | Self::Pigs { .. } | Self::Fire | Self::Sheep | Self::Duck => None,
        }
    }

    /// What goes on and on is heard again and again, with pauses of this many milliseconds
    /// from one start to the next.
    pub fn pauses(self) -> Option<(Sound, [u32; 2])> {
        let animal = |number| Sound { number, volume: [50.0 / 255.0, 70.0 / 255.0] };
        match self {
            Self::Mill => Some((Sound::new(77, 255.0), [500, 1900])),
            Self::Pigs { productivity } => {
                // in frames of the game, 50 ms each
                let shortest = 600 - 5 * productivity.min(100) as u32;
                Some((Sound::new(86, 255.0), [50 * shortest, 50 * (shortest + 200)]))
            }
            Self::Fire => Some((Sound::new(96, 255.0), [500, 1900])),
            Self::Sheep => Some((animal(94), [8000, 13_000])),
            Self::Duck => Some((animal(95), [8000, 13_000])),
            _ => None,
        }
    }
}

/// The player's messages and clicks.
pub fn notice(n: Notice) -> Option<Sound> {
    Some(match n {
        Notice::Click => Sound::new(112, 255.0),
        Notice::Fold => Sound::new(113, 255.0),
        Notice::Pin => Sound::new(111, 255.0),
        Notice::Message | Notice::Attacked => Sound::new(114, 100.0),
        Notice::Occupied => Sound::new(110, 100.0),
        Notice::Refused => return None,
    })
}

/// One of the five birds.
pub fn bird(rng: &mut Rng) -> Sound {
    Sound { number: 87 + rng.below(5) as u16, volume: [50.0 / 255.0, 70.0 / 255.0] }
}

/// Milliseconds until the next bird after a pause of `pause` (150-1000, chosen by chance):
/// the more trees, the sooner.
pub fn bird_pause(trees: u32, pause: u32) -> u32 {
    pause + 1000u32.saturating_sub(trees.saturating_mul(10))
}

/// One of the three waves, played as a loop.
pub fn wave(rng: &mut Rng) -> u16 {
    98 + rng.below(3) as u16
}

/// Loudness of the sea, by the part of the view that is water.
pub fn sea(water: f32) -> f32 {
    if water < 0.1 { 0.0 } else { (200.0 * water.min(1.0) + 55.0) / 255.0 }
}

/// Every number this module can give.
pub fn numbers() -> Vec<u16> {
    let mut v: Vec<u16> = ALL
        .iter()
        .flat_map(|d| (0..d.steps()).filter_map(|n| d.sound(n)))
        .map(|s| s.number)
        .collect();
    v.extend(ALL.iter().filter_map(|d| d.pauses()).map(|p| p.0.number));
    v.extend(Notice::ALL.iter().filter_map(|&n| notice(n)).map(|s| s.number));
    v.extend((87..=91).chain(98..=100));
    v.sort();
    v.dedup();
    v
}

pub const ALL: &[Doing] = &[
    Doing::Chop,
    Doing::Quarry,
    Doing::Plant,
    Doing::Harvest,
    Doing::Fish,
    Doing::Shoot { east: false },
    Doing::Shoot { east: true },
    Doing::Dig,
    Doing::Cheer,
    Doing::Level,
    Doing::Build,
    Doing::BuildShip,
    Doing::Attack,
    Doing::Parry { way: 0, rank: 0 },
    Doing::Hit { by: 0 },
    Doing::Hit { by: 4 },
    Doing::Die,
    Doing::Row,
    Doing::Brewery,
    Doing::Sawmill,
    Doing::Armory,
    Doing::Mint,
    Doing::IronSmelter,
    Doing::Slaughterhouse,
    Doing::Metalworks,
    Doing::Mine,
    Doing::Bakery,
    Doing::Well,
    Doing::PigFarm,
    Doing::Mill,
    Doing::Pigs { productivity: 50 },
    Doing::Fire,
    Doing::Sheep,
    Doing::Duck,
    Doing::Vineyard,
    Doing::Winery,
    Doing::Temple,
    Doing::Charburner,
    Doing::Tannery,
];

/// The History Edition's file of a sound in `DATA/sound`.
pub fn file(number: u16) -> Option<String> {
    Some(match number {
        // these two change places
        56 => "0031.WAV".into(),
        81 => "0006.WAV".into(),
        101 => "00SCHWE1.WAV".into(),
        102 => "00SCHWE2.WAV".into(),
        51..=115 => format!("{:04}.WAV", number - 50),
        _ => return None,
    })
}

/// Samples per second of a sound in `SOUND.LST`, which does not say it. These are the rates
/// in the History Edition's files, where the recording is the same.
pub fn rate(number: u16) -> u32 {
    match number {
        69 | 77 | 78 => 6000,
        51 | 56 | 66 | 70 | 72 | 76 | 82 | 84 | 91 | 96 | 105 => 8000,
        53 => 10_000,
        74 | 87 | 90 => 16_000,
        52 | 89 | 111 | 112 => 22_050,
        _ => wusel_formats_s2::content::sound_rate(number as usize),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(d: Doing) -> Vec<(u32, u16)> {
        (0..d.steps()).filter_map(|n| d.sound(n).map(|s| (n, s.number))).collect()
    }

    #[test]
    fn steps_of_the_work() {
        let chop = heard(Doing::Chop);
        assert_eq!(chop.len(), 10);
        assert_eq!((chop[0], chop[8], chop[9]), ((13, 53), (77, 53), (90, 85)));
        assert_eq!(heard(Doing::Plant), [(7, 76), (18, 76), (35, 57)]);
        assert_eq!(heard(Doing::Dig).len(), 12);
        assert_eq!(heard(Doing::Shoot { east: true }), [(12, 74)]);
        assert_eq!(heard(Doing::Bakery), [(12, 68), (108, 68)]);
        assert_eq!(heard(Doing::Build).len(), 7);
        assert_eq!(heard(Doing::Build).iter().filter(|h| h.1 == 72).count(), 2);
        assert_eq!(heard(Doing::BuildShip).iter().filter(|h| h.1 == 72).count(), 2);
        assert_eq!(heard(Doing::Metalworks).len(), 40);
        assert!(heard(Doing::Parry { way: 2, rank: 0 }).is_empty());
        assert!(heard(Doing::Parry { way: 1, rank: 3 }).is_empty());
    }

    /// Everything makes a sound, either in steps or again and again.
    #[test]
    fn nothing_is_silent() {
        for &d in ALL {
            assert_eq!(d.steps() == 0, d.pauses().is_some(), "{d:?}");
            assert!(d.steps() == 0 || !heard(d).is_empty(), "{d:?}");
        }
    }

    #[test]
    fn birds_and_sea() {
        assert_eq!(
            (bird_pause(0, 150), bird_pause(40, 150), bird_pause(500, 150)),
            (1150, 750, 150)
        );
        assert_eq!((sea(0.05), sea(1.0)), (0.0, 1.0));
        assert_eq!(file(57).unwrap(), "0007.WAV");
        assert_eq!(file(3), None);
        assert_eq!((rate(78), rate(110), rate(98)), (6000, 9000, 11025));
    }
}

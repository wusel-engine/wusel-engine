// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Settlers III: which action makes which sound, and how far into the action. The numbers
//! are those of `SND/Siedler3_00.dat`; most have several variants, of which one is chosen
//! by chance.

use crate::ear::{Hearing, Nature};
use crate::{Notice, Rng, Sound};
use wusel_formats_s3::contents::{Action, Settler};

/// Quiet towards the edges; zoomed out, everything is quieter (from 50 points of 16 pixels).
pub const HEARING: Hearing = Hearing { full: 0.5, beyond: 0.0, near: 800.0, stereo: 0.8 };

/// Milliseconds between two looks at a point of the landscape.
pub const LISTEN: u32 = 50;

/// Something that can be heard while it lasts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Doing {
    Settler(Settler, Action),
    /// The sails turn.
    Mill,
}

/// Something that happens once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Event {
    Slaughter,
    BuildingCollapses,
    SettlerDies,
    TreeFalls,
    /// Mages turn foreign soldiers, or send them away.
    Convert,
    Gift,
    Curse,
    Eyes,
    /// A machine of war shoots.
    Catapult,
    Ballista,
    Cannon,
    Gong,
}

impl Event {
    pub const ALL: [Self; 12] = [
        Self::Slaughter,
        Self::BuildingCollapses,
        Self::SettlerDies,
        Self::TreeFalls,
        Self::Convert,
        Self::Gift,
        Self::Curse,
        Self::Eyes,
        Self::Catapult,
        Self::Ballista,
        Self::Cannon,
        Self::Gong,
    ];

    pub fn sound(self) -> Sound {
        Sound::full(match self {
            Self::Slaughter => 14,
            Self::BuildingCollapses => 93,
            Self::SettlerDies => 35,
            Self::TreeFalls => 36,
            Self::Convert => 95,
            Self::Gift => 78,
            Self::Curse => 100,
            Self::Eyes => 80,
            Self::Catapult => 84,
            Self::Ballista => 85,
            Self::Cannon => 86,
            Self::Gong => 111,
        })
    }
}

impl Doing {
    /// Everything but fights.
    pub fn is_work(self) -> bool {
        use Settler as S;
        let Self::Settler(settler, _) = self else { return true };
        let swords = matches!(settler, S::SwordsmanL1 | S::SwordsmanL2 | S::SwordsmanL3);
        let bows = matches!(settler, S::BowmanL1 | S::BowmanL2 | S::BowmanL3);
        !(swords || bows || matches!(settler, S::PikemanL1 | S::PikemanL2 | S::PikemanL3))
    }

    /// The sound of an action, and the part of the action (0 to 1) after which it begins.
    pub fn sound(self) -> Option<(f32, Sound)> {
        use Settler as S;
        let Self::Settler(settler, action) = self else { return None };
        let (after, number) = match (action, settler) {
            (Action::Action1, S::Lumberjack) => (0.8, 0),
            (Action::Action1, S::Bricklayer) => (0.7, 1),
            (Action::Action1, S::Digger) => (0.6, 2),
            (Action::Action1, S::Stonecutter) => (0.8, 3),
            (Action::Action1, S::Sawmiller) => (0.2, 5),
            (Action::Action1, S::Smith) => (0.7, 6),
            (Action::Action1, S::Farmer) => (0.8, 9),
            (Action::Action1, S::Fisherman) => (0.8, 16),
            (Action::Action1, S::Dockworker) => (0.8, 20),
            (Action::Action1, S::Healer) => (0.8, 21),
            (Action::Action1, S::SwordsmanL1 | S::SwordsmanL2 | S::SwordsmanL3) => (0.8, 30),
            (Action::Action1, S::BowmanL1 | S::BowmanL2 | S::BowmanL3) => (0.4, 33),
            (Action::Action1, S::PikemanL1 | S::PikemanL2 | S::PikemanL3) => (0.0, 34),
            (Action::Action1, S::Melter) => (0.0, 38),
            (Action::Action1, S::PigFarmer) => (0.4, 39),
            (Action::Action1, S::DonkeyFarmer) => (0.4, 40),
            (Action::Action1, S::CharcoalBurner) => (0.8, 45),
            (Action::Action2, S::Farmer) => (0.8, 12),
            (Action::Action2, S::Fisherman) => (0.5, 15),
            (Action::Action2, S::Lumberjack) => (0.8, 36),
            (Action::Action3, S::Fisherman) => (0.95, 17),
            _ => return None,
        };
        Some((after, Sound::full(number)))
    }

    /// What is heard again and again, with pauses of this many milliseconds from one start
    /// to the next. The geologist knocks on average every 4 seconds, by chance.
    pub fn pauses(self) -> Option<(Sound, [u32; 2])> {
        match self {
            Self::Mill => Some((Sound::full(42), [5000, 5000])),
            Self::Settler(Settler::Geologist, Action::Action1) => {
                Some((Sound::full(24), [1000, 7500]))
            }
            _ => None,
        }
    }
}

/// The player's messages and clicks.
pub fn notice(n: Notice, rng: &mut Rng) -> Option<Sound> {
    Some(match n {
        Notice::Click => Sound { number: 62, volume: [0.5, 0.5] },
        Notice::Message => Sound::full(57 + rng.below(3) as u16),
        Notice::Attacked => Sound::full(80),
        Notice::Refused => Sound::full(116),
        Notice::Fold | Notice::Pin | Notice::Occupied => return None,
    })
}

/// Looks at one point of the view chosen by chance and says what is heard there.
pub fn nature(n: &Nature, rng: &mut Rng) -> Option<Sound> {
    let quiet = |number, volume| Some(Sound { number, volume: [volume, volume] });
    if n.points == 0 {
        return None;
    }
    let points = n.points as f32;
    // a tree is heard two points away: it fills 25 of them, some twice
    let near_trees = 1.0 - (-25.0 * n.trees as f32 / points).exp();
    if rng.unit() < near_trees && rng.unit() < 0.15 {
        return quiet(if rng.unit() < 0.25 { 69 } else { 70 }, 0.3);
    }
    let mut point = rng.unit();
    for (part, number, volume) in
        [(n.desert, 67, 0.05), (n.water, 68, 0.1), (n.mountain, 73, 0.003)]
    {
        if point < part {
            return quiet(number, volume);
        }
        point -= part;
    }
    // of these, the whole row is heard; a view is about as wide as high
    let row = points.sqrt();
    if rng.unit() < n.river * row {
        quiet(71, 0.03)
    } else if rng.unit() < n.hives as f32 / points * row {
        quiet(117, 0.05)
    } else {
        None
    }
}

/// Every number this module can give.
pub fn numbers() -> Vec<u16> {
    let mut v = vec![57, 58, 59, 62, 80, 116, 67, 68, 69, 70, 71, 73, 117, 42];
    v.extend(Event::ALL.iter().map(|e| e.sound().number));
    for settler in Settler::ALL {
        for action in Action::ALL {
            let doing = Doing::Settler(*settler, *action);
            v.extend(doing.sound().map(|s| s.1.number));
            v.extend(doing.pauses().map(|s| s.0.number));
        }
    }
    v.sort();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work() {
        let lumberjack = |a| Doing::Settler(Settler::Lumberjack, a).sound();
        assert_eq!(lumberjack(Action::Action1), Some((0.8, Sound::full(0))));
        assert_eq!(lumberjack(Action::Action2), Some((0.8, Sound::full(36))));
        assert_eq!(lumberjack(Action::Walking), None);
        assert_eq!(numbers().len(), 46);
    }

    #[test]
    fn landscape() {
        let mut rng = Rng::new(7);
        let mut count = |n: Nature| {
            let mut all = std::collections::BTreeMap::new();
            (0..4000)
                .filter_map(|_| nature(&n, &mut rng))
                .for_each(|s| *all.entry(s.number).or_insert(0) += 1);
            all
        };
        assert!(count(Nature::default()).is_empty());
        assert!(count(Nature { points: 2000, ..Default::default() }).is_empty());
        let sea = count(Nature { points: 2000, water: 0.5, ..Default::default() });
        assert!((1800..2200).contains(&sea[&68]) && sea.len() == 1);
        let forest = count(Nature { points: 2000, trees: 1000, ..Default::default() });
        assert!((500..700).contains(&(forest[&69] + forest[&70])) && forest[&69] < forest[&70]);
    }
}

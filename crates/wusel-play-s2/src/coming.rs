// SPDX-License-Identifier: GPL-3.0-or-later

//! Fights, catapults and ships: how they look, from plain values. The rules
//! for them come with later parts of `wusel-s2`; [`crate::eyes`] then only has
//! to call these functions for the new kinds of objects.

use wusel_formats_s2::content::{Job, Nation};
use wusel_view_s2::look::*;
use wusel_view_s2::scene::{Shot, Way, What};

/// One of two in a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fighter {
    pub player: u8,
    pub nation: Nation,
    pub job: Job,
    pub act: Fight,
    pub armored: bool,
}

/// Those who are still there, with their players. The first stands on the left.
pub fn fight(fighters: [Option<Fighter>; 2], progress: Progress) -> impl Iterator<Item = (u8, What)> {
    fighters.into_iter().zip([true, false]).filter_map(move |(fighter, left)| {
        let Fighter { player, nation, job, act, armored } = fighter?;
        let info = SettlerInfo {
            person: Person::Worker(job),
            nation,
            carrying: None,
            direction: if left { Direction::East } else { Direction::West },
            pose: Pose::Fight { left, act, progress },
            armored,
            clothes: None,
            load: None,
        };
        Some((player, What::Settler(info, None)))
    })
}

/// `shooting`: how many sixths of a circle its target is away, and whether the
/// stone has been thrown.
pub fn catapult(shooting: Option<(i8, bool)>, progress: Progress) -> Catapult {
    match shooting {
        None => Catapult::Resting,
        Some((steps, true)) => Catapult::Returning { steps, progress },
        Some((steps, false)) => Catapult::Aiming { steps, progress },
    }
}

/// `progress`: of the flight, or of what is left when it has hit the ground.
pub fn stone(from: (u16, u16), to: (u16, u16), bursting: bool, progress: Progress) -> Shot {
    let there = Progress::new(1, 1);
    Shot {
        from,
        to,
        flight: if bursting { there } else { progress },
        bursting: bursting.then_some(progress),
    }
}

/// `step`: how far it is on its way to the next node.
pub fn ship(info: ShipInfo, step: Option<f32>) -> What {
    What::Ship(info, step.map(Way::ToNext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_in_a_fight() {
        let private = Fighter { player: 0, nation: Nation::Romans, job: Job::Private, act: Fight::Hit { by: 4 }, armored: false };
        let general = Fighter { player: 1, nation: Nation::Vikings, job: Job::General, act: Fight::Attack, armored: true };
        let acts = |fighters| {
            let act = |(player, what)| match what {
                What::Settler(SettlerInfo { pose: Pose::Fight { act, left, .. }, .. }, None) => (player, left, act),
                _ => panic!("not a fighter"),
            };
            fight(fighters, Progress::new(1, 15)).map(act).collect::<Vec<_>>()
        };
        let both = [(0, true, Fight::Hit { by: 4 }), (1, false, Fight::Attack)];
        assert_eq!(acts([Some(private), Some(general)]), both);
        // The winner has gone; the other one stays on his side.
        assert_eq!(acts([None, Some(general)]), both[1..]);
    }

    #[test]
    fn a_stone_flies_and_bursts() {
        let shot = stone((1, 1), (5, 5), false, Progress::new(3, 80));
        assert_eq!((shot.flight.done, shot.bursting), (3, None));
        let shot = stone((1, 1), (5, 5), true, Progress::new(3, 10));
        assert_eq!((shot.flight.fraction(), shot.bursting), (1.0, Some(Progress::new(3, 10))));
        assert_eq!(catapult(None, Progress::new(0, 1)), Catapult::Resting);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! The pace of the original game: its times, in our frames.
//!
//! The original counts in steps of its own clock, of which there are about eight a second at
//! normal speed. Somebody on flat ground needs 18¼ of them for one node on average and here
//! 20 frames, so a step is 400/365 of a frame. The people are as fast as before; everything
//! they do is measured against them.
//!
//! Houses are looked after in **beats** of 48 steps. A workshop works for some beats, then its
//! worker carries the piece out in one, and in one more he gets ready. Whoever works outside
//! leaves the house every so many beats, no matter how long he has been out, unless he comes
//! home too late for it. Whoever finds nothing to do looks again at the next beat.

use crate::State;
use crate::arena::ObjId;
use crate::data::BuildingType;
use crate::figures::STEP_FRAMES;
use crate::figures::worker::WorkState;
use crate::nature::{FIELD_GROW, TREE_GROW};
use crate::numbers::Numbers;
use crate::settings::Pace;

/// Frames for so many steps of the original's clock.
pub(crate) const fn clock(steps: u32) -> u32 {
    (steps * 400 + 182) / 365
}

/// Frames for so many beats.
pub(crate) const fn beats(n: u32) -> u32 {
    clock(48 * n)
}

/// Frames a craftsman stays after the work, before he goes out with the piece.
pub(crate) const AFTER_WORK: u32 = 5;
/// The way to the flag and back.
const CARRY_OUT: u32 = 2 * STEP_FRAMES;

/// Changes the numbers of Return to the Roots into those of the original.
pub(crate) fn numbers(n: &mut Numbers) {
    use BuildingType as B;
    // Beats of work. The add-ons, which the original does not have, are as fast as the houses
    // they were made after.
    let workshops: [(B, u32); 22] = [
        (B::Sawmill, 5),
        (B::Slaughterhouse, 5),
        (B::Mill, 5),
        (B::Bakery, 5),
        (B::Well, 5),
        (B::PigFarm, 5),
        (B::Winery, 5),
        (B::Temple, 5),
        (B::Skinner, 5),
        (B::Tannery, 5),
        (B::LeatherWorks, 5),
        (B::Brewery, 6),
        (B::DonkeyBreeder, 10),
        (B::GraniteMine, 12),
        (B::CoalMine, 12),
        (B::IronMine, 12),
        (B::GoldMine, 12),
        (B::IronSmelter, 12),
        (B::Armory, 12),
        (B::Metalworks, 14),
        (B::Mint, 14),
        (B::Shipyard, 14),
    ];
    for (typ, work) in workshops {
        let house = n.house_mut(typ);
        house.time = beats(work);
        // One beat for the way out, one for the next piece, and it begins with the third.
        house.pause = beats(work + 3) - house.time - AFTER_WORK - CARRY_OUT;
    }
    // Nothing is carried out of the stable.
    let stable = n.house_mut(B::DonkeyBreeder);
    stable.pause = beats(11) - stable.time - AFTER_WORK;

    // Beats from leaving to leaving, and frames at the place of work.
    let outside: [(B, u32, u32); 8] = [
        (B::Woodcutter, 15, clock(103)),
        (B::Forester, 8, clock(41)),
        (B::Quarry, 15, clock(82)),
        (B::Fishery, 18, clock(226)),
        (B::Hunter, 15, clock(55)),
        (B::Farm, 4, clock(67)),
        (B::Vineyard, 4, clock(67)),
        (B::Charburner, 4, clock(67)),
    ];
    for (typ, round, work) in outside {
        let house = n.house_mut(typ);
        (house.pause, house.time) = (beats(round), work);
    }

    // (of a colony; one on own land holds none)
    n.house_mut(B::HarborBuilding).territory = 4;

    // From shot to shot.
    n.house_mut(B::Catapult).pause = beats(4);
    n.catapult_range = 12;
    n.catapult_chance = 71;

    n.house_mut(B::Fishery).radius = 8;
    n.house_mut(B::Hunter).radius = 21;
    n.fishery_chance = 100;

    n.tree_growth = clock(512) - TREE_GROW;
    n.crop_growth = clock(768) - FIELD_GROW;
    n.ripe_time = 0;

    n.helpers_pause = beats(5);
    n.recruit_pause = beats(5);
    // For the smallest houses; towers and fortresses are faster.
    n.promotion_pause = beats(21);
    n.healing_pause = 0;

    n.attack_distance = 13;
    n.attack_way = 64;
}

impl State {
    /// Whose rules hold for this player.
    #[inline]
    pub(crate) fn pace(&self, player: u8) -> Pace {
        self.book(player).pace()
    }

    /// Whose rules hold for what belongs to nobody.
    #[inline]
    pub(crate) fn world_pace(&self) -> Pace {
        self.numbers.pace()
    }

    /// Frames until a worker in his house may begin again.
    pub(crate) fn pause_before_work(&mut self, id: ObjId, building: ObjId) -> u32 {
        let pause = self.house(building).pause.max(1);
        match self.pace(self.fig(id).player) {
            // He looks for work at once, and has his pause when he finds none.
            _ if self.as_first_original(self.fig(id).player) && self.works_outside(building) => 1,
            _ if self.as_first_original(self.fig(id).player) && self.building(building).typ.is_mine() => {
                // Between less than a third of the usual pause and nearly twice as much.
                (pause * 2 / 7).max(1) + self.rng.rand(pause * 10 / 7 + 1)
            }
            Pace::Roots => pause,
            // Goods that come are noticed at the next beat.
            Pace::Original => self.worker(id).rests_until.saturating_sub(self.events.now()).max(beats(1) / 2),
        }
    }

    /// Frames until somebody who has found nothing to do looks again.
    pub(crate) fn pause_before_next_look(&self, id: ObjId, building: ObjId) -> u32 {
        let pause = self.house(building).pause.max(1);
        match self.pace(self.fig(id).player) {
            // Where there is nothing left he need not hurry.
            Pace::Original if !self.usual(building).exhausted => pause.min(beats(1)),
            _ => pause,
        }
    }

    /// One round of work is over, or begins for those who work outside: from now on the pause
    /// runs.
    pub(crate) fn pause_begins(&mut self, id: ObjId, building: ObjId) {
        let until = self.events.now() + self.house(building).pause;
        self.worker_mut(id).rests_until = until;
    }

    /// He is back in his house. Whoever works outside goes again on time if he is there a beat
    /// before; else his next beat ends the round and he goes with the one after it.
    pub(crate) fn back_from_work(&mut self, id: ObjId, building: ObjId) {
        debug_assert_eq!(self.worker(id).state, WorkState::EnterBuilding);
        if self.works_outside(building) {
            let now = self.events.now();
            let worker = self.worker_mut(id);
            let late = (now + beats(1)).saturating_sub(worker.rests_until);
            worker.rests_until += beats(late.div_ceil(beats(1)));
        } else {
            self.pause_begins(id, building);
        }
    }
}

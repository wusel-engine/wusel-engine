// SPDX-License-Identifier: GPL-3.0-or-later

//! What has happened since somebody asked the last time: for scripts that belong to a match
//! (`wusel_match::script`). Nothing of it changes the game, and nothing of it is saved: whoever
//! listens takes it after every tick ([`Game::take_happened`]).

use crate::entity::Id;
use crate::game::Game;
use crate::grid::Pos;

/// Something of a player that is there, with the number that nothing else ever gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named {
    pub id: Id,
    pub uid: u32,
}

/// `by`: whose doing it was, 0 if nobody's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Happened {
    /// A building site.
    Placed { player: u8, building: Named, at: Pos },
    Finished { player: u8, building: Named, at: Pos },
    /// A building or a site is gone.
    Gone { player: u8, building: Named, btype: u16, at: Pos, by: u8 },
    Taken { building: Named, from: u8, to: u8, at: Pos },
    /// Somebody came out of a house, learned a trade or is a soldier now.
    Made { player: u8, unit: Named, at: Pos },
    Died { player: u8, unit: Named, stype: u16, at: Pos, by: u8 },
    /// Every single hit.
    Hit { player: u8, at: Pos, by: u8 },
    /// Of the ground, as in the high half of the resource byte.
    Found { player: u8, what: u8, at: Pos },
    VehicleMade { player: u8, unit: Named, vtype: u8, at: Pos },
    VehicleGone { player: u8, unit: Named, vtype: u8, at: Pos, by: u8 },
    Spell { player: u8, spell: u8, at: Pos },
    PlayerLost { player: u8 },
}

/// So many are kept if nobody asks; more are lost.
const MOST: usize = 4000;

impl Game {
    pub fn take_happened(&mut self) -> Vec<Happened> {
        std::mem::take(&mut self.happened)
    }

    pub(crate) fn happens(&mut self, what: Happened) {
        if self.happened.len() < MOST {
            self.happened.push(what);
        }
    }

    pub fn named(&self, id: Id) -> Option<Named> {
        self.entities.get(id).map(|e| Named { id, uid: e.uid })
    }

    /// The same for something that has just happened to `id`; not for guests, whose own game
    /// tells it.
    pub(crate) fn happens_to(&mut self, id: Id, what: impl FnOnce(u8, Named, Pos) -> Happened) {
        let Some(e) = self.entities.get(id) else { return };
        let (player, named, at) = (e.owner, Named { id, uid: e.uid }, e.pos);
        if player != 0 && !self.is_guest(player) {
            self.happens(what(player, named, at));
        }
    }

    pub(crate) fn unit_made(&mut self, id: Id) {
        self.happens_to(id, |player, unit, at| Happened::Made { player, unit, at });
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules tell the outside: messages for the player, sounds. Notices
//! never influence the simulation and are not saved.

use crate::arena::{BuildingId, MovableId};
use crate::geo::Pos;
use crate::state::World;

/// So many wait for somebody to fetch them; the rest is dropped.
const MOST: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A worker finds nothing to do in the work area.
    NoWork { player: u8, building: BuildingId, at: Pos },
    BuildingFinished { player: u8, building: BuildingId, at: Pos },
    /// Lost or torn down.
    BuildingGone { player: u8, at: Pos },
    MovableDied { player: u8, movable: MovableId, at: Pos },
    PlayerLost { player: u8 },
    PlayerWon { player: u8 },
    ShipFinished { player: u8, movable: MovableId, at: Pos },
    /// Enemies made a donkey drop its goods.
    TradeAttacked { player: u8, movable: MovableId, at: Pos },
    /// The land of a dock belongs to somebody else now.
    DockLost { player: u8, building: BuildingId, at: Pos },
    Sound { sound: Sound, at: Pos },
}

/// Sounds that do not follow from an animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Slaughter,
}

impl World<'_> {
    pub(crate) fn notify(&mut self, notice: Notice) {
        if self.s.notices.len() < MOST {
            self.s.notices.push(notice);
        }
    }
}

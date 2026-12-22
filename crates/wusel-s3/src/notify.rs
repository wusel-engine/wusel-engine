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
    Sound { sound: Sound, at: Pos },
    /// Somebody or a tower of the player was hit by a soldier who stands at
    /// `at`. Comes with every hit; it is up to the interface to say it only
    /// now and then.
    Attacked { player: u8, by: u8, at: Pos },
    /// The tower was the player's and belongs to `by` now.
    TowerConquered { building: BuildingId, player: u8, by: u8, at: Pos },
    /// Only this team is left.
    TeamWon { team: u8 },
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

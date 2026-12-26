// SPDX-License-Identifier: GPL-3.0-or-later

//! What the rules tell the outside: messages for the player, sounds. Notices
//! never influence the simulation and are not saved.

use crate::arena::{BuildingId, MovableId};
use crate::geo::Pos;
use crate::kinds::{BuildingKind, MovableKind, Resource};
use crate::magic::Spell;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Milliseconds without a hit until the next one is a new fight.
pub const FIGHT_ENDS: u32 = 30_000;
/// Hits so many tiles apart belong to the same fight.
const FIGHT_RADIUS: i32 = 30;

/// A fight the player was told about.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fight {
    player: u8,
    by: u8,
    /// Where the last hit came from: a fight may move on.
    at: Pos,
    last: u32,
}

/// So many wait for somebody to fetch them; the rest is dropped.
const MOST: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A worker finds nothing to do in the work area, or a mine is empty.
    NoWork { player: u8, building: BuildingId, at: Pos },
    BuildingFinished { player: u8, building: BuildingId, at: Pos },
    /// A building site.
    BuildingPlaced { player: u8, building: BuildingId, at: Pos },
    /// Somebody was born, bought or taught something.
    Made { player: u8, movable: MovableId, kind: MovableKind, at: Pos },
    /// A tower that was the player's was given to `to`, with everybody inside.
    TowerGiven { building: BuildingId, player: u8, to: u8, at: Pos },
    /// A geologist put up the first sign of this around here.
    Found { player: u8, what: Resource, at: Pos },
    /// Torn down by the player, or lost, with the land, to `by`.
    BuildingGone { player: u8, building: BuildingId, kind: BuildingKind, at: Pos, by: Option<u8> },
    /// `by`: whose soldiers, tower or priest did it. `None`: the player's own
    /// order, or there was no place to stand any more.
    MovableDied { player: u8, movable: MovableId, kind: MovableKind, at: Pos, by: Option<u8> },
    /// So many tiles of the player belong to `by` now; `at` is one of them.
    LandLost { player: u8, by: u8, tiles: u32, at: Pos },
    PlayerLost { player: u8 },
    /// The player gave up; they have lost.
    GaveUp { player: u8 },
    /// The peace of the match lasts one minute more, or is over.
    PeaceEnds,
    PeaceOver,
    PlayerWon { player: u8 },
    ShipFinished { player: u8, movable: MovableId, at: Pos },
    /// Enemies made a donkey drop its goods.
    TradeAttacked { player: u8, movable: MovableId, at: Pos },
    /// The land of a dock belongs to somebody else now.
    DockLost { player: u8, building: BuildingId, at: Pos },
    Sound { sound: Sound, at: Pos },
    /// A fight begins: somebody or a tower of the player was hit by a soldier
    /// of `by` who stands at `at`. More hits near there are the same fight
    /// until there was peace for [`FIGHT_ENDS`].
    Attacked { player: u8, by: u8, at: Pos },
    /// The tower was the player's and belongs to `by` now.
    TowerConquered { building: BuildingId, player: u8, by: u8, at: Pos },
    /// Only this team is left.
    TeamWon { team: u8 },
    /// A priest came out of a big temple.
    NewPriest { player: u8, movable: MovableId, at: Pos },
    SpellCast { player: u8, spell: Spell, at: Pos },
    /// There was not enough mana any more, or the priest `movable` could not
    /// get close enough to `at`.
    CastFailed { player: u8, movable: MovableId, spell: Spell, at: Pos },
    /// `by` would like to be an ally of the player.
    AllianceOffered { player: u8, by: u8 },
    /// Told to both.
    AllianceMade { player: u8, with: u8 },
    AllianceEnded { player: u8, by: u8 },
    /// A machine of war stands in front of its hall.
    MachineFinished { player: u8, movable: MovableId, at: Pos },
}

/// Sounds that do not follow from an animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Slaughter,
    /// A machine of war of this kind shoots.
    Fires(MovableKind),
}

impl World<'_> {
    /// `player` was hit from `at`.
    pub(crate) fn notify_hit(&mut self, player: u8, by: u8, at: Pos) {
        let now = self.s.now;
        let fights = &mut self.s.fights;
        fights.retain(|f| now - f.last < FIGHT_ENDS);
        let same = |f: &&mut Fight| (f.player, f.by) == (player, by) && f.at.distance(at) <= FIGHT_RADIUS;
        if let Some(fight) = fights.iter_mut().find(same) {
            (fight.at, fight.last) = (at, now);
            return;
        }
        fights.push(Fight { player, by, at, last: now });
        self.notify(Notice::Attacked { player, by, at });
    }

    pub(crate) fn notify(&mut self, notice: Notice) {
        if self.s.notices.len() < MOST {
            self.s.notices.push(notice);
        }
    }
}

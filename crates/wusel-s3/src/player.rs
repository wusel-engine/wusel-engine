// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What belongs to a player and to no partition.

use crate::alliances::Treaties;
use crate::building::barrack::Recruits;
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good, People};
use crate::magic::Mana;
use crate::read::Reader;
use crate::scripts::Forbidden;
use serde::{Deserialize, Serialize};
use wusel_players::Handicap;

/// As many as a byte can tell apart: there is no limit of the rules.
pub const MAX_PLAYERS: usize = wusel_players::MOST;

/// Everybody in the match has an entry, so that numbers mean the same in all
/// games of the match.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub people: People,
    /// The team at the beginning. Whether two are allies now says
    /// [`Reader::same_team`].
    pub team: u8,
    pub(crate) treaties: Treaties,
    /// An advantage or a burden, see [`crate::state::State::set_handicap`].
    pub(crate) handicap: Handicap,
    /// Plays The Settlers III. False for players of other games of the match
    /// and for places nobody took.
    pub playing: bool,
    pub lost: bool,
    /// Had a tower at some time.
    pub settled: bool,
    pub won: bool,
    /// The fog is gone, because the game is over for this player's team.
    pub sees_all: bool,
    /// Where the player began.
    pub start: Pos,
    pub(crate) beds: Beds,
    pub mana: Mana,
    pub recruits: Recruits,
    pub statistics: Statistics,
    /// What a script of the match does not let the player build and train.
    pub forbidden: Forbidden,
}

impl Player {
    pub fn new(people: People, team: u8) -> Self {
        Player {
            people,
            team,
            treaties: Treaties::default(),
            handicap: Handicap::NONE,
            playing: true,
            lost: false,
            settled: false,
            won: false,
            sees_all: false,
            start: Pos::default(),
            beds: Beds::default(),
            mana: Mana::default(),
            recruits: Recruits::default(),
            statistics: Statistics::default(),
            forbidden: Forbidden::default(),
        }
    }

    /// Is in the match, here or as a guest who has or had a tower: a place that
    /// nobody took is not.
    pub fn takes_part(&self) -> bool {
        self.playing || self.settled
    }

    pub fn handicap(&self) -> Handicap {
        self.handicap
    }

    /// Beds in the player's houses, and settlers who sleep in them.
    pub fn beds(&self) -> (u32, u32) {
        (self.beds.beds, self.beds.used)
    }
}

/// Every carrier needs a bed; one was brought along by everyone who came into
/// the game or was born in a residence.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Beds {
    beds: u32,
    used: u32,
}

impl Beds {
    pub fn add_with_owner(&mut self) {
        self.beds += 1;
        self.used += 1;
    }

    pub fn remove(&mut self, count: u32) {
        self.beds = self.beds.saturating_sub(count);
    }

    /// Somebody does not need the bed any more.
    pub fn leave(&mut self) {
        self.used = self.used.saturating_sub(1);
    }

    pub fn take_free(&mut self) -> bool {
        let free = self.beds > self.used;
        if free {
            self.used += 1;
        }
        free
    }

    /// Whether the one who asks has lost the bed. More beds are used than
    /// there are, and somebody has to go.
    pub fn is_lost(&mut self) -> bool {
        let lost = self.beds < self.used;
        if lost {
            self.used -= 1;
        }
        lost
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statistics {
    /// Goods made by the workers, by [`Good::index`].
    pub produced: Vec<u32>,
    pub soldiers: u32,
    /// Enemies killed.
    pub kills: u32,
}

impl Default for Statistics {
    fn default() -> Self {
        Statistics { produced: vec![0; Good::COUNT], soldiers: 0, kills: 0 }
    }
}

impl<'a> Reader<'a> {
    /// Finished buildings of a kind.
    pub fn count_buildings(self, player: u8, kind: BuildingKind) -> usize {
        self.s.buildings.iter().filter(|b| b.player == player && b.kind == kind && b.is_finished()).count()
    }
}

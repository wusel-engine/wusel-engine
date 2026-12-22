// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What belongs to a player and to no partition.

use crate::building::Building;
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good, People};
use crate::magic::Mana;
use crate::notify::Notice;
use crate::state::World;
use crate::timer::Task;
use serde::{Deserialize, Serialize};

/// Most players of a match.
pub const MAX_PLAYERS: usize = 20;
/// Time between two looks who has lost.
const PERIOD: u32 = 5000;

/// Everybody in the match has an entry, so that numbers mean the same in all
/// games of the match.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub people: People,
    pub team: u8,
    /// Plays The Settlers III. False for players of other games of the match
    /// and for places nobody took.
    pub playing: bool,
    pub lost: bool,
    /// Where the player began.
    pub start: Pos,
    pub(crate) beds: Beds,
    pub mana: Mana,
    pub statistics: Statistics,
}

impl Player {
    pub fn new(people: People, team: u8) -> Self {
        Player {
            people,
            team,
            playing: true,
            lost: false,
            start: Pos::default(),
            beds: Beds::default(),
            mana: Mana::default(),
            statistics: Statistics::default(),
        }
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

impl World<'_> {
    pub fn same_team(&self, a: u8, b: u8) -> bool {
        let team = |p: u8| self.s.players.get(p as usize).map(|p| p.team);
        a == b || (team(a).is_some() && team(a) == team(b))
    }

    /// Whoever has no finished tower or castle left has lost.
    pub(crate) fn players_turn(&mut self) {
        for i in 0..self.s.players.len() {
            let player = &self.s.players[i];
            if !player.playing || player.lost {
                continue;
            }
            let is_tower = |b: &Building| b.player as usize == i && b.kind.is_military() && b.is_finished();
            if !self.s.buildings.iter().any(is_tower) {
                self.s.players[i].lost = true;
                self.notify(Notice::PlayerLost { player: i as u8 });
            }
        }
        self.find_winner();
        self.s.timer.add(Task::Players, PERIOD);
    }

    /// If only one team is left, it has won.
    fn find_winner(&mut self) {
        let teams = |lost_too: bool| {
            let playing = self.s.players.iter().filter(|p| p.playing && (lost_too || !p.lost));
            playing.map(|p| p.team).collect::<std::collections::BTreeSet<u8>>()
        };
        let left = teams(false);
        // whoever plays alone has nobody to win against
        if let (Some(&team), 1, None, 2..) = (left.first(), left.len(), self.s.war.winner, teams(true).len()) {
            self.s.war.winner = Some(team);
            self.notify(Notice::TeamWon { team });
        }
    }

    /// Finished buildings of a kind.
    pub fn count_buildings(&self, player: u8, kind: BuildingKind) -> usize {
        self.s.buildings.iter().filter(|b| b.player == player && b.kind == kind && b.is_finished()).count()
    }
}

// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! How a game ends. In ordinary games whoever has no finished tower or castle
//! left has lost, and the last team wins. Missions have [`Goals`] for one
//! player, the rest is there to be in the way.

use crate::building::Building;
use crate::geo::Pos;
use crate::kinds::{BuildingKind, Good};
use crate::notify::Notice;
use crate::read::Reader;
use crate::state::{State, World};
use crate::timer::Task;
use serde::{Deserialize, Serialize};
use wusel_players::Players;

/// Time between two looks at who has won and lost.
const PERIOD: u32 = 5000;
/// Length of a minute in milliseconds.
pub const MINUTE: u32 = 60_000;

/// What the player of a mission has to do: all of it. With empty lists: to
/// defeat everybody who is not in the same team.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goals {
    /// Whose goals these are.
    pub player: u8,
    /// These players must lose everything.
    pub defeat: Vec<u8>,
    /// Buildings of this kind of this player must be gone.
    pub destroy: Vec<(u8, BuildingKind)>,
    /// These places must belong to the player.
    pub conquer: Vec<Pos>,
    /// These players must not lose before this time, in milliseconds.
    pub survive: Vec<(u8, u32)>,
    /// So many of these goods must lie in the storage areas of the player or
    /// elsewhere on their land.
    pub store: Vec<(Good, u32)>,
}

/// How far one of the goals is, for showing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Defeat { player: u8, done: bool },
    Destroy { player: u8, kind: BuildingKind, left: u32 },
    Conquer { at: Pos, done: bool },
    /// `left`: milliseconds.
    Survive { player: u8, left: u32 },
    Store { good: Good, amount: u32, wanted: u32 },
}

impl Goal {
    pub fn is_done(&self) -> bool {
        match *self {
            Goal::Defeat { done, .. } | Goal::Conquer { done, .. } => done,
            Goal::Destroy { left, .. } | Goal::Survive { left, .. } => left == 0,
            Goal::Store { amount, wanted, .. } => amount >= wanted,
        }
    }
}

impl<'a> Reader<'a> {
    /// The goals of the mission, if this is one.
    pub fn goals(self) -> Vec<Goal> {
        let Some(goals) = &self.s.goals else { return Vec::new() };
        let is_out = |p: u8| self.s.players.get(p as usize).is_none_or(|p| !p.playing || p.lost);
        let nothing_said = Goals { player: goals.player, ..Goals::default() } == *goals;
        let enemies = (0..self.s.players.len() as u8).filter(|&p| !self.same_team(p, goals.player) && !self.is_absent(p));
        let defeat = if nothing_said { enemies.collect() } else { goals.defeat.clone() };

        let mut list: Vec<Goal> = Vec::new();
        list.extend(defeat.iter().map(|&player| Goal::Defeat { player, done: is_out(player) }));
        list.extend(goals.destroy.iter().map(|&(player, kind)| {
            let left = self.s.buildings.iter().filter(|b| b.player == player && b.kind == kind).count();
            Goal::Destroy { player, kind, left: left as u32 }
        }));
        list.extend(goals.conquer.iter().map(|&at| Goal::Conquer { at, done: self.g.owner(at) == Some(goals.player) }));
        let left = |until: u32| until.saturating_sub(self.s.now);
        list.extend(goals.survive.iter().map(|&(player, until)| Goal::Survive { player, left: left(until) }));
        list.extend(goals.store.iter().map(|&(good, wanted)| {
            Goal::Store { good, amount: self.goods_stored(goals.player, good), wanted }
        }));
        list
    }

    /// Nobody plays there, or they play another game.
    fn is_absent(self, player: u8) -> bool {
        !self.s.players[player as usize].playing
    }

    /// How many places are not water; `each` hears the owner of every one of
    /// them.
    pub fn dry_land(self, mut each: impl FnMut(Option<u8>)) -> u32 {
        let (width, height) = self.g.size();
        let mut land = 0;
        for p in (0..height).flat_map(|y| (0..width).map(move |x| Pos::new(x, y))) {
            if !self.g.landscape(p).is_water() {
                land += 1;
                each(self.g.owner(p));
            }
        }
        land
    }

    /// Goods that lie on the land of a player and may be fetched by everybody
    /// there. Those on the stacks of workshops are as good as used.
    pub fn goods_stored(self, player: u8, good: Good) -> u32 {
        let offers = self.s.economy.offers.iter().map(|(_, o)| o);
        offers.filter(|o| o.good == good && self.g.owner(o.at) == Some(player)).map(|o| o.amount as u32).sum()
    }

    /// Somebody else has won already.
    fn is_mission_failed(self) -> bool {
        self.s.players.iter().any(|p| p.won)
    }

    /// Whether nothing is left to decide: somebody won, or all have lost.
    pub fn is_over(self) -> bool {
        let mut playing = self.s.players.iter().filter(|p| p.playing);
        self.is_mission_failed() || playing.all(|p| p.lost)
    }
}

/// For a match that has a goal of its own.
impl State {
    /// Whether a player has a finished tower or castle.
    pub fn has_tower(&self, player: u8) -> bool {
        self.buildings.iter().any(|b| b.player == player && b.kind.is_military() && b.is_finished())
    }

    /// The player has lost, whatever the usual rule says.
    pub fn declare_lost(&mut self, player: u8) {
        if self.players.get(usize::from(player)).is_some_and(|p| !p.lost && !p.won) {
            self.with(|w| w.lose(player));
        }
    }

    /// The team of this player wins now, unless somebody has won already.
    pub fn decide(&mut self, winner: u8) {
        if usize::from(winner) < self.players.len() && !self.players.iter().any(|p| p.won) {
            self.with(|w| w.end(winner));
        }
    }
}

impl World<'_> {
    pub(crate) fn players_turn(&mut self) {
        self.s.timer.add(Task::Players, PERIOD);
        self.mend_buildings(PERIOD);
        if self.s.options.players_lose {
            self.find_losers();
        }
        match &self.s.goals {
            Some(goals) => self.check_mission(goals.player),
            None if self.s.options.last_team_wins => self.find_last_team(),
            None => {}
        }
    }

    /// Whoever has no finished tower or castle left has lost. Some missions
    /// begin with people only: they may go on as long as there are any.
    fn find_losers(&mut self) {
        let is_tower = |b: &&Building| b.kind.is_military() && b.is_finished();
        let with_tower: Players = self.s.buildings.iter().filter(is_tower).map(|b| b.player).collect();
        for i in 0..self.s.players.len() as u8 {
            let has_tower = with_tower.contains(i);
            let player = &mut self.s.players[i as usize];
            player.settled |= has_tower;
            if !player.playing || player.lost || player.won || has_tower {
                continue;
            }
            if player.settled || !self.s.movables.iter().any(|m| m.player == i) {
                self.lose(i);
            }
        }
    }

    pub(crate) fn lose(&mut self, player: u8) {
        self.s.players[player as usize].lost = true;
        self.notify(Notice::PlayerLost { player });
    }

    /// Winners see the whole map.
    fn win(&mut self, player: u8) {
        self.s.players[player as usize].won = true;
        self.lift_fog(player);
        self.notify(Notice::PlayerWon { player });
    }

    pub(crate) fn lift_fog(&mut self, player: u8) {
        if !std::mem::replace(&mut self.s.players[player as usize].sees_all, true) {
            self.s.fog.lifted(player, self.g.size().1);
        }
    }

    /// The team wins, and all who are left in others lose.
    fn end(&mut self, winner: u8) {
        for i in 0..self.s.players.len() as u8 {
            let p = &self.s.players[i as usize];
            // (a guest is a winner here, too, or the match would end again and again)
            if !p.takes_part() || p.lost || p.won {
                continue;
            }
            if self.same_team(i, winner) { self.win(i) } else { self.lose(i) }
        }
        let team = self.s.players[winner as usize].team;
        self.notify(Notice::TeamWon { team });
    }

    /// The last team wins, if there was more than one.
    fn find_last_team(&mut self) {
        let players = &self.s.players;
        let takes_part = |p: &u8| players[*p as usize].takes_part();
        let everybody: Vec<u8> = (0..players.len() as u8).filter(takes_part).collect();
        if everybody.iter().any(|&p| players[p as usize].won) {
            return;
        }
        let several = everybody.iter().any(|&p| !self.same_team(p, everybody[0]));
        let left: Vec<u8> = everybody.iter().copied().filter(|&p| !players[p as usize].lost).collect();
        match left.first() {
            // (the allies of an ally can be enemies)
            Some(&first) if several && left.iter().all(|&p| left.iter().all(|&q| self.same_team(p, q))) => self.end(first),
            // all fell at the same moment: nobody wins, but they may look
            None => everybody.iter().for_each(|&p| self.lift_fog(p)),
            _ => {}
        }
    }

    fn check_mission(&mut self, player: u8) {
        let Some(p) = self.s.players.get(player as usize) else { return };
        if p.won || !p.playing || self.read().is_mission_failed() {
            return;
        }
        let fell_too_early = |g: &Goal| match *g {
            Goal::Survive { player, left } => {
                left > 0 && self.s.players.get(player as usize).is_some_and(|p| p.lost)
            }
            _ => false,
        };
        let goals = self.goals();
        if p.lost || goals.iter().any(fell_too_early) {
            if !p.lost {
                self.lose(player);
            }
            let mut teams = Vec::new();
            for i in 0..self.s.players.len() as u8 {
                let p = &self.s.players[i as usize];
                if p.playing && !p.lost && !self.same_team(i, player) {
                    teams.push(p.team);
                    self.win(i);
                }
            }
            teams.sort();
            teams.dedup();
            teams.into_iter().for_each(|team| self.notify(Notice::TeamWon { team }));
        } else if goals.iter().all(Goal::is_done) {
            self.end(player);
        }
    }
}

/// Used to check loaded games: whether all numbers name somebody.
pub(crate) fn are_sound(goals: &Goals, players: usize) -> bool {
    (goals.player as usize) < players
}

// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Curves for the statistics window, and who has won.

use crate::{Players, State};
use crate::data::{BuildingType, GOODS, Good, Product, SOLDIERS};
use crate::notes::Note;
use crate::settings::{Comparison, Objective, Task};
use crate::table::{Key, Table};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Stat {
    Country,
    Buildings,
    Inhabitants,
    Merchandise,
    Military,
    /// Gold coins; counted by the mint.
    Gold,
    Productivity,
    /// Beaten enemies: soldiers who lost a fight.
    Vanquished,
    Tournament,
}

pub const STATS: usize = 9;

impl Key for Stat {
    fn key(self) -> usize {
        self as usize
    }
}

/// Kinds of goods in the statistics of merchandise.
pub const GOOD_GROUPS: usize = 14;

/// The curve a good belongs to.
pub fn good_group(good: Good) -> Option<usize> {
    Some(match good {
        Good::Wood => 0,
        Good::Boards => 1,
        Good::Stones => 2,
        Good::Fish | Good::Bread | Good::Meat => 3,
        Good::Water => 4,
        Good::Beer => 5,
        Good::Coal => 6,
        Good::IronOre => 7,
        Good::Gold => 8,
        Good::Iron => 9,
        Good::Coins => 10,
        Good::Boat => 13,
        Good::Sword
        | Good::ShieldRomans
        | Good::ShieldVikings
        | Good::ShieldAfricans
        | Good::ShieldJapanese => 12,
        tool if tool.is_tool() => 11,
        _ => return None,
    })
}

/// Points per curve.
const STEPS: usize = 30;

/// The last 30 points at one interval, the newest at the end.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Curves {
    pub values: VecDeque<[i32; STATS]>,
    pub goods: VecDeque<[u32; GOOD_GROUPS]>,
    counter: u8,
}

impl Curves {
    fn push(&mut self, values: [i32; STATS], goods: [u32; GOOD_GROUPS]) {
        if self.values.len() == STEPS {
            self.values.pop_front();
            self.goods.pop_front();
        }
        self.values.push_back(values);
        self.goods.push_back(goods);
        self.counter += 1;
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Statistics {
    pub current: Table<i32, STATS>,
    /// Goods produced since the last step.
    pub goods: [u32; GOOD_GROUPS],
    /// Goods of all kinds produced since the start.
    pub made: u32,
    /// The same for each of them.
    pub made_of: Table<u32, GOODS>,
    /// A point every 30 seconds, 2 minutes, 8 minutes and 32 minutes: windows of a quarter
    /// of an hour, one, four and sixteen hours.
    pub curves: [Curves; 4],
}

/// Frames between two points of the finest curve.
pub(crate) const STATISTICS_INTERVAL: u32 = 600;

impl State {
    pub(crate) fn change_stat(&mut self, player: u8, stat: Stat, change: i32) {
        self.players[usize::from(player)].statistics.current[stat] += change;
    }

    /// May a player compare himself with another one? (Option `statistics`.)
    pub fn shows_statistics(&self, player: u8, of: u8) -> bool {
        match self.settings.options.statistics {
            Comparison::Everybody => true,
            Comparison::Allies => self.is_ally(player, of),
            Comparison::Nobody => player == of,
        }
    }

    /// Counts a produced good.
    pub fn count_produced(&mut self, player: u8, good: Good) {
        let statistics = &mut self.players[usize::from(player)].statistics;
        statistics.made += 1;
        statistics.made_of[good] += 1;
        if let Some(group) = good_group(good) {
            statistics.goods[group] += 1;
        }
    }

    pub(crate) fn statistics_step(&mut self) {
        for player in 0..self.players.len() {
            let productivity = self.average_productivity(player as u8);
            let p = &mut self.players[player];
            let people = |i: usize| p.stock.people[SOLDIERS[i]] as i32 * (i as i32 + 1);
            let military = (0..SOLDIERS.len()).map(people).sum();
            let now = &mut p.statistics.current;
            now[Stat::Merchandise] = p.stock.goods.iter().sum::<u32>() as i32;
            now[Stat::Inhabitants] = p.stock.people.iter().sum::<u32>() as i32;
            now[Stat::Military] = military;
            now[Stat::Productivity] = productivity as i32;
            now[Stat::Tournament] = military + 3 * now[Stat::Vanquished];
            let values = now.0;
            let goods = std::mem::take(&mut p.statistics.goods);
            p.statistics.curves[0].push(values, goods);
            for coarse in 1..4 {
                let (fine, rest) = p.statistics.curves.split_at_mut(coarse);
                let fine = &mut fine[coarse - 1];
                if fine.counter == 4 {
                    fine.counter = 0;
                    let mut sum = [0; GOOD_GROUPS];
                    for step in fine.goods.iter().rev().take(4) {
                        for (total, n) in sum.iter_mut().zip(step) {
                            *total += n;
                        }
                    }
                    rest[0].push(values, sum);
                }
            }
        }
        self.check_objective();
    }

    /// Average of all buildings that produce something, in percent.
    fn average_productivity(&self, player: u8) -> u32 {
        let own = &self.players[usize::from(player)];
        let mut sum = 0;
        let mut count = 0;
        for &typ in BuildingType::ALL.iter().filter(|t| t.info().product != Product::Nothing) {
            for &id in &own.usual[typ] {
                sum += u32::from(self.productivity(id));
                count += 1;
            }
        }
        if count == 0 { 0 } else { sum / count }
    }

    /// Has the player with most land (or his team) the strongest army by far as well?
    fn has_superiority(&self, best: usize, team: &Players) -> bool {
        let strength = |p: usize| match self.players[p].defeated {
            true => 0,
            false if self.is_first(p as u8) => self.score(p as u8)[2].into(),
            false => u64::from(self.players[p].statistics.current[Stat::Military].max(0) as u32),
        };
        let ours = |p: usize| p == best || team.contains(p);
        let (mut own, mut all) = (0, 0);
        for p in 0..self.players.len() {
            all += strength(p);
            own += if ours(p) { strength(p) } else { 0 };
        }
        own * 100 > all * 74
    }

    /// In the first game nobody wins before there are a few houses in the world.
    fn is_settled(&self) -> bool {
        let first = (0..self.players.len() as u8).filter(|&p| self.is_first(p));
        let points: Vec<u32> = first.map(|p| self.score(p)[1]).collect();
        points.is_empty() || points.iter().sum::<u32>() >= 50
    }

    pub(crate) fn check_objective(&mut self) {
        if matches!(self.settings.objective, Objective::None | Objective::Task(_) | Objective::Economy { .. }) || self.decided || self.script_decides {
            return;
        }
        if (0..self.players.len() as u8).any(|p| self.wants_castle(p)) {
            return;
        }
        let land = |p: usize| match self.players[p].defeated {
            true => 0,
            false => self.players[p].statistics.current[Stat::Country].max(0) as u32,
        };
        let count = self.players.len();
        let (mut best, mut most, mut best_team, mut team_most, mut total) = (0, 0, Players::new(), 0, 0);
        for i in (0..count).filter(|&i| !self.players[i].defeated) {
            let points = land(i);
            if points > most {
                (best, most) = (i, points);
            }
            total += points;
            if self.settings.locked_teams {
                let mut team = Players::one(i);
                let mut sum = points;
                for j in (0..count).filter(|&j| j != i && self.is_ally(i as u8, j as u8)) {
                    team.insert(j);
                    sum += land(j);
                }
                if sum > team_most {
                    (best_team, team_most) = (team, sum);
                }
            }
        }
        if total == 0 {
            return;
        }
        let needed = |points: u32| match self.settings.objective {
            Objective::ConquerThreeQuarters => points * 4 >= total * 3,
            Objective::Superiority => {
                points * 100 > total * 74 && self.has_superiority(best, &best_team) && self.is_settled()
            }
            _ => points == total,
        };
        if needed(most) || needed(team_most) {
            let players = if best_team.is_empty() { Players::one(best) } else { best_team.clone() };
            self.win(players);
        }
    }

    /// These players win now, unless it is decided already: for a match that
    /// has a goal of its own.
    pub fn decide(&mut self, players: Players) {
        if !self.decided {
            self.win(players);
        }
    }

    pub(crate) fn win(&mut self, players: Players) {
        self.decided = true;
        self.winners.add(&players);
        self.note(Note::Won { players });
    }

    /// Looks whether somebody has done what is to be done in a training game.
    pub(crate) fn check_task(&mut self) {
        let Objective::Task(task) = self.settings.objective else { return };
        if self.decided || self.script_decides {
            return;
        }
        let done = |p: &usize| {
            let p = &self.players[*p];
            let made = |good: Good, n: u32| p.statistics.made_of[good] >= n;
            match task {
                Task::Fortresses => [BuildingType::Barracks, BuildingType::Watchtower, BuildingType::Fortress]
                    .iter()
                    .all(|typ| p.military.iter().any(|&b| self.building(b).typ == *typ)),
                Task::BoardsAndStones => made(Good::Boards, 5) && made(Good::Stones, 5),
                Task::FishMeatAndBread => made(Good::Fish, 5) && made(Good::Meat, 5) && made(Good::Bread, 5),
                Task::SteelAndGold => made(Good::Iron, 5) && made(Good::Coins, 5),
                Task::WeaponsAndTools => {
                    let of = |goods: &[Good]| goods.iter().map(|&g| p.statistics.made_of[g]).sum::<u32>();
                    let tools: Vec<Good> = Good::ALL.into_iter().filter(|g| g.is_tool()).collect();
                    of(&[Good::Sword, Good::ShieldRomans]) >= 10 && of(&tools) >= 10
                }
            }
        };
        let winners = (0..self.players.len()).filter(done).collect::<Players>();
        if !winners.is_empty() {
            self.win(winners);
        }
    }
}

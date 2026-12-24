// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Collecting goods as the aim of a match ([`Objective::Economy`]), the "economy mode" of
//! Return to the Roots: seven kinds are drawn at the start, and when the time is up the team
//! with most of the largest stores wins.

use crate::{Players, State};
use crate::data::{Good, Job, SOLDIERS, Tool};
use crate::settings::{Exploration, Objective};
use crate::visibility::Fog;
use serde::{Deserialize, Serialize};

/// What is collected and who collects together.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contest {
    pub goods: Vec<Good>,
    /// The frame in which the winners are chosen, if ever.
    pub end: Option<u32>,
    pub teams: Vec<Team>,
}

/// Allies at the start stay together, whatever treaties come later.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Team {
    pub players: Players,
    /// Of each good, when the match ended; empty before.
    pub result: Vec<u32>,
}

/// Kinds that are drawn, besides one tool.
const KINDS: usize = 6;

const USUAL: [Good; 18] = [
    Good::Beer,
    Good::Water,
    Good::Boat,
    Good::Sword,
    Good::Iron,
    Good::Flour,
    Good::Fish,
    Good::Bread,
    Good::Wood,
    Good::Boards,
    Good::Stones,
    Good::Grain,
    Good::Coins,
    Good::Gold,
    Good::IronOre,
    Good::Coal,
    Good::Meat,
    Good::Ham,
];

/// Frames of a minute.
const MINUTE: u32 = 60 * 1000 / crate::data::FRAME_MS;

impl State {
    /// Draws the goods and puts the teams together. Matches with other objectives draw nothing.
    pub(crate) fn start_contest(&mut self) {
        let Objective::Economy { minutes } = self.settings.objective else { return };
        let options = &self.settings.options;
        let mut pool = USUAL.to_vec();
        if options.leather {
            pool.extend([Good::Armor, Good::Skins, Good::Leather]);
        }
        if options.wine {
            pool.extend([Good::Grapes, Good::Wine]);
        }
        // Gold that is nowhere on the map is not worth a contest.
        if options.gold_deposits != crate::settings::GoldDeposits::Keep {
            pool.retain(|&g| g != Good::Gold && g != Good::Coins);
        }
        let mut goods = Vec::with_capacity(KINDS + 1);
        for _ in 0..KINDS {
            let drawn = self.rng.rand(pool.len() as u32) as usize;
            goods.push(pool.swap_remove(drawn));
        }
        goods.push(Tool::ALL[self.rng.rand(Tool::ALL.len() as u32) as usize].good());

        let mut teams: Vec<Team> = Vec::new();
        for player in 0..self.players.len() as u8 {
            let known = teams.iter().any(|t| t.players.contains(player));
            if known || !self.player(player).is_used() || self.is_guest(player) {
                continue;
            }
            let together = |&other: &u8| {
                other == player
                    || self.player(other).is_used() && !self.is_guest(other) && self.is_ally(player, other)
            };
            let players = (player..self.players.len() as u8).filter(together).collect();
            teams.push(Team { players, result: Vec::new() });
        }
        let end = (minutes > 0).then(|| u32::from(minutes) * MINUTE);
        self.contest = Some(Contest { goods, end, teams });
    }

    /// What a player has of a good, with the tools in his people's hands and with what his
    /// soldiers have drunk and carry.
    pub fn collected(&self, player: u8, good: Good) -> u32 {
        let stock = &self.player(player).stock;
        let in_use = |job: Job| match good {
            Good::Beer | Good::Sword | Good::ShieldRomans => SOLDIERS.contains(&job),
            _ => job.info().recruit.tools().any(|tool| tool == good),
        };
        let people: u32 = Job::ALL.into_iter().filter(|&job| in_use(job)).map(|job| stock.people[job]).sum();
        stock.goods[good] + people
    }

    /// What each team has of each good, now or when the match ended.
    pub fn contest_amounts(&self) -> Vec<Vec<u32>> {
        let Some(contest) = &self.contest else { return Vec::new() };
        let sum = |team: &Team, good: Good| {
            let players = (0..self.players.len() as u8).filter(|&p| team.players.contains(p));
            players.map(|p| self.collected(p, good)).sum()
        };
        let of = |team: &Team| match team.result.is_empty() {
            true => contest.goods.iter().map(|&good| sum(team, good)).collect(),
            false => team.result.clone(),
        };
        contest.teams.iter().map(of).collect()
    }

    /// At the end of the time: whoever leads in most goods has won. Teams with the same number
    /// win together.
    pub(crate) fn contest_step(&mut self) {
        let now = self.now();
        if self.contest.as_ref().is_none_or(|c| c.end != Some(now)) || self.decided {
            return;
        }
        let amounts = self.contest_amounts();
        let wins = leads(&amounts).into_iter().map(|l| l.into_iter().filter(|&l| l).count()).collect::<Vec<_>>();
        let most = wins.iter().copied().max().unwrap_or(0);
        let mut winners = Players::new();
        if let Some(contest) = &mut self.contest {
            for ((team, result), wins) in contest.teams.iter_mut().zip(amounts).zip(wins) {
                team.result = result;
                if wins == most {
                    winners.add(&team.players);
                }
            }
        }
        self.win(winners);
        // Everybody may see how the others have lived.
        self.settings.exploration = Exploration::Disabled;
        for fog in self.world.fog.iter_mut().flatten() {
            *fog = Fog::Visible;
        }
    }
}

/// Which teams have the most of which good. Several can.
pub fn leads(amounts: &[Vec<u32>]) -> Vec<Vec<bool>> {
    let most = |good: usize| amounts.iter().map(|a| a[good]).max().unwrap_or(0);
    amounts.iter().map(|a| a.iter().enumerate().map(|(good, &n)| n >= most(good)).collect()).collect()
}

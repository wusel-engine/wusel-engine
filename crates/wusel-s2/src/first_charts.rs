// SPDX-License-Identifier: GPL-3.0-or-later

//! What the first game's windows of statistics show: how land, buildings and strength have
//! changed in four spans of time, and what was made of each good, minute by minute.

use crate::State;
use crate::data::{BuildingType, GOODS, Good, SOLDIERS};
use crate::statistics::Stat;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Values of a curve.
pub const KEPT: usize = 112;
/// Frames between two values of the four spans, which are half an hour, two, ten and fifty hours.
pub const SPANS: [u32; 4] = [300, 1200, 6000, 30_000];
const MINUTE: u32 = 1200;

/// Nothing but for players of the first game.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Charts {
    /// Land, buildings and strength in each span, the newest at the end.
    shares: [VecDeque<[u32; 3]>; 4],
    /// Of each kind of good per minute, the newest at the end.
    made: Vec<VecDeque<u16>>,
    /// How many had been made of each when the last minute ended.
    before: Vec<u32>,
}

fn keep<T>(list: &mut VecDeque<T>, value: T) {
    if list.len() == KEPT {
        list.pop_front();
    }
    list.push_back(value);
}

impl Charts {
    /// Land, buildings and strength, oldest first, in one of the [`SPANS`].
    pub fn shares(&self, span: usize) -> impl DoubleEndedIterator<Item = [u32; 3]> + '_ {
        self.shares.get(span).into_iter().flatten().copied()
    }

    /// Goods of a kind made in each of the last minutes, oldest first.
    pub fn made(&self, good: Good) -> impl DoubleEndedIterator<Item = u32> + '_ {
        self.made.get(good as usize).into_iter().flatten().map(|&n| n.into())
    }
}

impl State {
    pub(crate) fn charts_step(&mut self, player: u8) {
        let now = self.events.now();
        if !now.is_multiple_of(SPANS[0]) {
            return;
        }
        let values = self.score(player);
        let own = self.player_mut(player);
        for (list, _) in own.charts.shares.iter_mut().zip(SPANS).filter(|(_, span)| now.is_multiple_of(*span)) {
            keep(list, values);
        }
        if now.is_multiple_of(MINUTE) {
            let Charts { made, before, .. } = &mut own.charts;
            made.resize_with(GOODS, VecDeque::new);
            before.resize(GOODS, 0);
            for ((list, before), &all) in made.iter_mut().zip(before).zip(own.statistics.made_of.iter()) {
                keep(list, all.saturating_sub(*before).min(u16::MAX.into()) as u16);
                *before = all;
            }
        }
    }

    /// What a party's size is measured by in the first game: its land, the points for its
    /// buildings, and its knights, each rank twice as strong as the one below.
    pub fn score(&self, player: u8) -> [u32; 3] {
        let own = self.player(player);
        let houses = own.usual.iter().flatten().chain(&own.military).chain(&own.warehouses);
        let strength = SOLDIERS.iter().enumerate().map(|(rank, &job)| own.stock.people[job] << rank).sum();
        [
            own.statistics.current[Stat::Country].max(0) as u32,
            houses.map(|&id| points(self.building(id).typ)).sum(),
            strength,
        ]
    }
}

fn points(typ: BuildingType) -> u32 {
    use BuildingType as B;
    match typ {
        B::Fishery | B::Woodcutter | B::Shipyard | B::Quarry | B::Forester => 2,
        B::Barracks => 3,
        B::Mill | B::CoalMine | B::IronMine | B::GoldMine | B::GraniteMine => 5,
        B::Slaughterhouse | B::Armory | B::Bakery => 4,
        B::Farm | B::PigFarm | B::Mint => 6,
        B::Sawmill | B::IronSmelter => 7,
        B::Watchtower => 8,
        B::Metalworks => 9,
        B::Storehouse => 10,
        B::Fortress => 15,
        B::Headquarters => 20,
        _ => 5,
    }
}

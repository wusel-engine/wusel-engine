// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What miners eat (`AiPlayer.Wishes`), and who gets how much of each good.
//!
//! In the original any food is as good as any other. In our rules a miner works five times as
//! long after a favourite meal, so here every kind of mine gets a chain of its own, and the
//! others leave it what it likes best.

use super::Mind;
use super::economy::{most_farms, needs_food};
use crate::jsettlers::Scene;
use crate::jsettlers::shortage::is_hungry;
use wusel_s3::building::Building;
use wusel_s3::building::status::Idle;
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::economy::settings::Settings;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, Priority};

const MINES: [BuildingKind; 4] = [CoalMine, IronMine, GoldMine, GemsMine];
/// Farms that are built at the same time while miners are hungry, and those the first mines need.
const FARMS_AT_ONCE: u32 = 2;
pub(super) const FIRST_FARMS: u32 = 2;
/// Somebody fishes until there is bread, and as long as somebody is hungry one more for so many
/// tiles with fish, but not more than the third number.
const FISHERS: usize = 2;
const FISH_EACH: usize = 80;
const FISHERS_EARLY: u32 = 3;
const MOST_FISHERS: usize = 8;
/// Shares of a food: for those who like it best, and for others who have nothing better. What
/// they get lasts them a short time only, so they need more of it.
const USUAL: u32 = 100;
const MUCH: u32 = 250;
/// For gold and gems while somebody who digs for coal or iron is hungry.
const LITTLE: u32 = 30;
/// Shares of everything else, whatever a match begins with. Weapons come first: they need twice
/// as much coal as iron, so there is twice as much bread as meat. Tools take a part of the iron,
/// or a smith without orders hoards it. What glitters and what gives mana gets the rest.
const SHARES: [(Good, &[(BuildingKind, u32)]); 5] = [
    (Good::Coal, &[(IronMelt, 100), (Weaponsmith, 100), (Toolsmith, 50), (GoldMelt, 40), (Distillery, 40)]),
    (Good::Iron, &[(Weaponsmith, 100), (Toolsmith, 60)]),
    (Good::Crop, &[(Mill, 100), (PigFarm, 60), (Brewery, 25), (DonkeyFarm, 5)]),
    (Good::Water, &[(Baker, 100), (PigFarm, 100), (Brewery, 50), (MeadBrewery, 50), (AgaveDistillery, 50), (DonkeyFarm, 5)]),
    (Good::Honey, &[(MeadBrewery, 100)]),
];

/// Who makes a food, the last one last. All of them need corn and water.
fn chain(food: Good) -> &'static [BuildingKind] {
    match food {
        Good::Bread => &[Farm, Waterworks, Mill, Baker],
        Good::Meat => &[Farm, Waterworks, PigFarm, Slaughterhouse],
        _ => &[],
    }
}

/// Foods of a mine, the best one first.
fn foods(s: &Scene, mine: BuildingKind) -> &'static [Good] {
    let data = data::building(s.v.people(), mine).and_then(|d| d.mine_work.as_ref());
    data.map_or(&[], |work| &work.foods)
}

/// A favourite meal makes a difference by the numbers of this match.
fn has_favourites(s: &Scene) -> bool {
    let n = s.v.numbers();
    n.favourite_food >= 2 * n.other_food
}

fn hungry<'a>(s: &Scene<'a>, mine: BuildingKind) -> impl Iterator<Item = &'a Building> {
    let r = s.v.reader();
    s.census.of(mine).filter(move |b| matches!(r.why_idle(b.id), Some(Idle::Hungry(_))))
}

impl Mind {
    /// Who shall make more food: everybody the first mines need, and later whoever is missing
    /// where somebody is hungry.
    pub(super) fn food(&self, s: &Scene) -> Vec<BuildingKind> {
        let c = s.census;
        let is_waiting = |b: &&Building| !b.is_finished() || (b.data().worker.is_some() && b.worker.is_none());
        let coming = |kind| c.of(kind).filter(is_waiting).count() as u32;
        let mut kinds = Vec::new();
        if !needs_food(s) {
            return kinds;
        }
        let fishers = (s.home.fish.len() / FISH_EACH).clamp(FISHERS, MOST_FISHERS) as u32;
        // what a miner brings along lasts him some minutes only
        if super::tried(65536) && s.home.fish.len() >= FISH_EACH {
            let mines = c.all[CoalMine] + c.all[IronMine];
            let is_missing = c.all[Fisher] < fishers.min(1 + mines) && coming(Fisher) < 2;
            kinds.extend(is_missing.then_some(Fisher));
            if !super::tried(32768) && c.all[Barrack] == 0 && !is_hungry(s) {
                return kinds;
            }
        }
        // Farms, mills and all the others give nothing for ten minutes and cost as much as the first
        // smiths. Fishers do until there are some.
        let is_early = super::tried(1024) && c.finished[Barrack] == 0 && s.home.fish.len() >= FISH_EACH;
        let has_smiths = !super::tried(4096) || c.finished[Weaponsmith] > 1;
        for mine in [IronMine, CoalMine].into_iter().filter(|&mine| c.all[mine] > 0) {
            let mut favourite = foods(s, mine).first().copied().filter(|_| has_favourites(s)).unwrap_or(Good::Bread);
            // some eat only one thing in some matches
            let has_choice = foods(s, mine).len() > 1;
            if has_choice && is_early {
                let is_needed = hungry(s, mine).next().is_some() && c.all[Fisher] < FISHERS_EARLY && coming(Fisher) == 0;
                kinds.extend(is_needed.then_some(Fisher));
                continue;
            }
            if has_choice && favourite == Good::Meat && !has_smiths {
                favourite = Good::Bread;
            }
            let chain = chain(favourite);
            kinds.extend(chain.iter().copied().filter(|&kind| c.all[kind] == 0));
            kinds.extend((c.all[Farm] < FIRST_FARMS && coming(Farm) < FARMS_AT_ONCE).then_some(Farm));
            if hungry(s, mine).next().is_none() {
                continue;
            }
            let has_any = chain.iter().all(|&kind| c.finished[kind] > 0);
            // sooner there than bread, and cheaper
            if (!has_any || s.home.fish.len() >= FISH_EACH) && c.all[Fisher] < fishers && coming(Fisher) == 0 {
                kinds.insert(0, Fisher);
            }
            // whoever is at work all the time needs help; if nobody is, there is too little corn
            let busy = chain[1..].iter().copied().filter(|&kind| coming(kind) == 0 && self.growth.is_busy(kind));
            kinds.extend(busy);
            let is_idle = chain[2..].iter().any(|&kind| self.growth.is_idle(kind));
            let is_enough = c.all[Farm] >= most_farms(c);
            kinds.extend((has_any && is_idle && !is_enough && coming(Farm) < FARMS_AT_ONCE).then_some(Farm));
        }
        kinds
    }

    /// Every mine gets what it likes best, and what others like only while nobody makes that. Fish
    /// is for whoever is hungry. All other goods have shares of their own.
    pub(super) fn share_goods(&self, s: &Scene, commands: &mut Vec<Command>) {
        let c = s.census;
        let Some(partition) = s.v.reader().partition(c.base) else { return };
        let settings: &Settings = &partition.settings;
        let mut set = |good, building, share| {
            let now = settings.distribution(good).map(|d| d.get(building));
            if data::building(s.v.people(), building).is_some() && now.is_some_and(|now| now != share) {
                commands.push(Command::SetShare { at: c.center, good, building, share });
            }
        };
        let best = |mine| foods(s, mine).first().copied().filter(|_| has_favourites(s));
        let is_made = |food: Good| {
            let last = chain(food).last().copied().unwrap_or(Fisher);
            c.offered(food) > 0 || c.of(last).any(|b| s.v.reader().why_idle(b.id).is_none())
        };
        let is_poor = [CoalMine, IronMine].iter().any(|&mine| hungry(s, mine).next().is_some());
        for food in [Good::Bread, Good::Meat, Good::Fish] {
            let has_fan = MINES.iter().any(|&mine| c.finished[mine] > 0 && best(mine) == Some(food));
            for mine in MINES {
                let share = match best(mine) {
                    _ if is_poor && matches!(mine, GoldMine | GemsMine) => LITTLE,
                    Some(favourite) if favourite == food => USUAL,
                    Some(_) if is_poor && food == Good::Fish => MUCH,
                    Some(favourite) if is_made(favourite) && has_fan => 0,
                    Some(_) if has_fan => MUCH,
                    _ => USUAL,
                };
                set(food, mine, share);
            }
        }
        for (good, users) in SHARES {
            for &(kind, share) in users {
                set(good, kind, share);
            }
        }
        if is_hungry(s) {
            let is_new = |b: &&&Building| matches!(b.kind, PigFarm | Slaughterhouse) && b.priority == Priority::Low;
            let new = c.buildings.iter().filter(is_new);
            commands.extend(new.map(|b| Command::SetPriority { building: b.id, priority: Priority::High }));
        }
    }
}

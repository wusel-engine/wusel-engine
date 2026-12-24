// SPDX-License-Identifier: GPL-3.0-or-later

//! How to get from the first iron to weapons without getting stuck.
//!
//! Every tool needs iron, iron needs miners who have eaten, and food needs tools: whoever spends
//! the first iron on shovels, or feeds the miners what they do not like, never gets any more.

use super::build::threatened;
use super::shortage::has_tool;
use super::{Mind, Scene};
use wusel_s3::building::Building;
use wusel_s3::building::status::Idle;
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, People};

const MINES: [BuildingKind; 4] = [CoalMine, IronMine, GoldMine, GemsMine];
const FOODS: [Good; 3] = [Good::Bread, Good::Meat, Good::Fish];
/// Farms for the first bread and the first meat.
pub const FIRST_FARMS: u32 = 2;
const FIRST_FISHERS: u32 = 2;
/// More iron than the first tools need at once.
const SPARE_IRON: u32 = 2;
/// Tiles with fish that are worth a fisher.
const FISH: usize = 40;
/// So much coal or ore is more than the smiths need soon.
const PLENTY: u32 = 8;
/// So much iron is enough for everybody.
const MUCH_IRON: u32 = 6;
/// Shares of food.
const FULL: u32 = 100;
const LITTLE: u32 = 20;

/// What miners like best.
pub fn best_food(people: People, mine: BuildingKind) -> Good {
    let work = data::building(people, mine).and_then(|d| d.mine_work.as_ref());
    work.and_then(|work| work.foods.first().copied()).unwrap_or(Good::Bread)
}

/// Neither bakers nor pigs can do without.
pub fn has_water(s: &Scene) -> bool {
    s.census.all[Waterworks] > 0 || !s.home.rivers.is_empty()
}

fn maker(food: Good) -> BuildingKind {
    match food {
        Good::Bread => Baker,
        Good::Meat => Slaughterhouse,
        _ => Fisher,
    }
}

impl Mind {
    /// There is little iron, so it goes only into tools that bring food, wood and ore.
    pub(super) fn spares_iron(&self, s: &Scene) -> bool {
        self.fixes.saves_iron && s.census.offered(Good::Iron) < MUCH_IRON
    }

    /// Bread for the first coal mine, then meat for the first iron mine, all of it at the same time:
    /// one after the other they would take half an hour. And a smith for the first iron.
    pub(super) fn first_needs(&self, s: &Scene) -> Vec<BuildingKind> {
        let c = s.census;
        if !self.fixes.right_food || self.level().like_enemies || c.all[CoalMine] == 0 {
            return Vec::new();
        }
        let mut kinds = Vec::new();
        if s.home.fish.len() >= FISH {
            kinds.push(Fisher);
        }
        if c.offered(Good::Iron) >= SPARE_IRON {
            kinds.extend([Weaponsmith, Barrack]);
        }
        if has_water(s) {
            kinds.extend([Farm, Waterworks, Mill, Baker]);
            if c.all[IronMine] > 0 && c.finished[Mill] > 0 {
                kinds.extend([PigFarm, Slaughterhouse]);
            }
        }
        kinds.retain(|&kind| c.all[kind] == 0 && has_tool(s, kind));
        // pigs eat as much as the mill grinds
        let needs_corn = c.all[PigFarm] > 0 && c.all[Farm] < FIRST_FARMS && has_tool(s, Farm);
        kinds.extend(needs_corn.then_some(Farm));
        kinds
    }

    /// What hungry miners should get: somebody fishes sooner than there is bread, but what a miner
    /// likes best is worth five fish.
    pub(super) fn missing_food(&self, s: &Scene, mine: BuildingKind) -> [Good; 2] {
        let best = best_food(s.v.people(), mine);
        if !has_water(s) {
            return [Good::Fish; 2];
        }
        if s.census.all[Fisher] >= FIRST_FISHERS { [best, Good::Fish] } else { [Good::Fish, best] }
    }

    /// Places that need a tower: mines first, then the border close to an enemy.
    pub(super) fn unguarded(&self, s: &Scene) -> Vec<Pos> {
        let c = s.census;
        let has_soldier = || c.infantry() > c.buildings.iter().filter(|b| b.kind.is_military()).count() as u32;
        let is_open = |p: Pos| s.v.reader().tile(p).is_some_and(|t| !s.v.state().economy.is_guarded(t));
        let mines = c.buildings.iter().filter(|b| matches!(b.kind, CoalMine | IronMine)).map(|b| b.pos);
        let mut places = Vec::new();
        if self.fixes.holds_mines && has_soldier() {
            places.extend(mines.filter(|&p| is_open(p)));
        }
        places.extend(threatened(s));
        places
    }

    /// Nobody cuts stones, there are none in the land, and none are left for a tower.
    pub(super) fn is_without_stones(&self, s: &Scene) -> bool {
        let c = s.census;
        let cost = s.v.numbers().cost(s.v.people(), Tower, Good::Stone);
        let is_cut = c.of(Stonecutter).any(|b| b.is_finished() && !b.cannot_work);
        self.fixes.gets_stones && !is_cut && s.home.lacks_stones() && c.offered(Good::Stone) < cost + 4
    }

    /// Bread for coal, meat for iron, and fish for whoever makes what is missing.
    pub(super) fn share_food(&self, s: &Scene, commands: &mut Vec<Command>) {
        let (c, r) = (s.census, s.v.reader());
        let Some(partition) = r.partition(c.base).filter(|_| self.fixes.right_food) else { return };
        let is_hungry = |mine| c.of(mine).any(|b| matches!(r.why_idle(b.id), Some(Idle::Hungry(_))));
        let works = |b: &Building| b.is_occupied() && r.why_idle(b.id).is_none();
        let is_made = |food: Good| c.offered(food) > 0 || c.of(maker(food)).any(works);
        let is_plenty = |mine: BuildingKind| mine.mined().is_some_and(|m| c.offered(m.1) >= PLENTY);
        let are_hungry = [CoalMine, IronMine].map(is_hungry);
        for good in FOODS {
            let fan = MINES.into_iter().find(|&mine| c.finished[mine] > 0 && best_food(s.v.people(), mine) == good);
            for mine in MINES {
                let Some(best) = data::building(s.v.people(), mine).map(|_| best_food(s.v.people(), mine)) else { continue };
                let is_for_iron = matches!(mine, CoalMine | IronMine);
                let share = match fan {
                    // what glitters has to wait
                    _ if !is_for_iron && are_hungry.contains(&true) => 0,
                    _ if best == good => if is_plenty(mine) && are_hungry.contains(&true) { LITTLE } else { FULL },
                    _ if is_for_iron && is_plenty(mine) && are_hungry.contains(&true) => 0,
                    // it has something better
                    _ if is_made(best) => 0,
                    Some(fan) if is_for_iron && !is_plenty(fan) && good != Good::Fish => LITTLE,
                    _ => FULL,
                };
                let now = partition.settings.distribution(good).map(|shares| shares.get(mine));
                if now.is_some_and(|now| now != share) {
                    commands.push(Command::SetShare { at: c.center, good, building: mine, share });
                }
            }
        }
    }
}

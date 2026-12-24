// SPDX-License-Identifier: GPL-3.0-or-later

//! How to get from the first iron to weapons without getting stuck.
//!
//! Every tool needs iron, iron needs miners who have eaten, and food needs tools: whoever spends
//! the first iron on shovels, or feeds the miners what they do not like, never gets any more.

use super::home::Census;
use super::{Mind, Scene};
use wusel_s3::building::Building;
use wusel_s3::building::status::Idle;
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, People};

const MINES: [BuildingKind; 4] = [CoalMine, IronMine, GoldMine, GemsMine];
const FOODS: [Good; 3] = [Good::Bread, Good::Meat, Good::Fish];
/// Farms for the first bread and the first meat.
pub const FIRST_FARMS: u32 = 2;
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

    /// The first mill, pig farm and slaughterhouse need one farm only: a mine does not need more.
    pub(super) fn is_first_food(&self, c: &Census, kind: BuildingKind) -> bool {
        let is_food = matches!(kind, Waterworks | Mill | PigFarm | Slaughterhouse);
        self.fixes.right_food && is_food && c.all[kind] == 0 && c.all[Farm] > 0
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

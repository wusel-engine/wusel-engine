// SPDX-License-Identifier: GPL-3.0-or-later

//! What keeps the smiths from making weapons, and what helps.
//!
//! The original goes through its list, whatever happens in the meantime. When its miners have
//! nothing to eat, or when all picks are gone before the first mine, it never gets any weapons.

use super::{EASY, Mind, Scene};
use std::collections::BTreeMap;
use wusel_ai::s3::Known;
use wusel_s3::arena::BuildingId;
use wusel_s3::building::Building;
use wusel_s3::building::status::Idle;
use wusel_s3::command::Command;
use wusel_s3::data;
use wusel_s3::kinds::BuildingKind::{self, *};
use wusel_s3::kinds::{Good, MovableKind, People, Priority, Resource};
use wusel_s3::state::State;

/// With so many planks to spare there is enough for everything.
const PLENTY: u32 = 12;
const FISHERS_AT_ONCE: u32 = 3;
/// It takes ten minutes until a farm brings anything.
const FARMS_AT_ONCE: u32 = 2;
/// Where nobody has caught a fish for so long there are none.
const IN_VAIN: u32 = 240_000;
/// With fewer heaps of stone at home and no more stones than this lying ready a stone mine is worth
/// its food, but not more than so many of them.
const FEW_STONES: usize = 12;
const MANY_STONES: u32 = 40;
const STONE_MINES: u32 = 2;
/// A full bar on the page of the shares.
const FULL: u32 = 100;

impl Mind {
    /// What to build so that the smiths have more to do, the most important first.
    pub(super) fn shortage(&self, s: &Scene) -> Vec<BuildingKind> {
        let mut kinds = Vec::new();
        let last = [Weaponsmith, IronMelt].into_iter().find(|&kind| s.census.finished[kind] > 0);
        if let Some(kind) = last {
            self.look_for_cause(s, kind, &mut kinds);
        }
        kinds
    }

    /// Whether more of a kind are needed, or something that those there are wait for.
    fn look_for_cause(&self, s: &Scene, kind: BuildingKind, kinds: &mut Vec<BuildingKind>) {
        let (c, r) = (s.census, s.v.reader());
        // a mine needs what several fishers catch
        let at_once = match kind {
            Fisher => FISHERS_AT_ONCE,
            Farm if self.fixes.grows_corn => FARMS_AT_ONCE,
            _ => 1,
        };
        // (a second baker on the way does not help the first one, who has no flour)
        let is_coming = c.all[kind] - c.finished[kind] >= at_once;
        if kinds.contains(&kind) || is_coming && !self.fixes.grows_corn {
            return;
        }
        let mut lacks = Vec::new();
        for b in c.of(kind) {
            match r.why_idle(b.id) {
                Some(Idle::NoGoods(goods)) => lacks.extend(goods),
                // the slaughterhouse needs too much for being the first
                Some(Idle::Hungry(_)) if self.fixes.right_food => lacks.extend(self.missing_food(s, kind)),
                Some(Idle::Hungry(_)) => lacks.extend([Good::Fish, Good::Bread]),
                // it makes enough, or it will soon
                Some(Idle::NoRoom(_) | Idle::NoWorker { .. } | Idle::NoOrders) => return,
                _ => {}
            }
        }
        if lacks.is_empty() {
            let most = match kind {
                _ if is_coming => 0,
                _ if self.level().like_enemies => 1,
                // many smiths only when there is iron for them
                Weaponsmith if c.finished[IronMelt] <= c.all[kind] => EASY.smiths.of(self.counts[kind]),
                Weaponsmith => self.level().smiths.of(self.counts[kind]),
                Farm => self.most_farms().max(2),
                _ => self.counts[kind].max(2),
            };
            if c.all[kind] < most && has_tool(s, kind) {
                kinds.push(kind);
            }
            return;
        }
        for good in lacks {
            if c.offered(good) == 0
                && let Some(maker) = maker(s.v.people(), good)
            {
                self.look_for_cause(s, maker, kinds);
            }
        }
    }

    /// So many farms help against hunger.
    pub(super) fn most_farms(&self) -> u32 {
        let planned = self.counts[Farm];
        if self.fixes.grows_corn { 2 * planned + 2 } else { planned }
    }

    /// Temples and what they need, gold and gems have to wait while there are not enough weapons.
    pub(super) fn puts_off(&self, s: &Scene, kind: BuildingKind, shortage: &[BuildingKind]) -> bool {
        let c = s.census;
        let is_for_mana = matches!(
            kind,
            Winegrower | Brewery | RiceFarm | Distillery | Beekeeping | MeadBrewery | Temple | BigTemple
        ) || matches!(kind, AgaveFarm | AgaveDistillery | SunflowerFarm | OilPress);
        let is_short = c.finished[Weaponsmith] == 0 || !shortage.is_empty();
        // they would take the corn or the food others need more
        let is_waste = match kind {
            PigFarm if self.fixes.right_food => c.all[PigFarm] > 0 && shortage.contains(&Farm),
            PigFarm | Brewery => shortage.contains(&Farm) || is_hungry(s),
            GoldMine | GemsMine => is_short,
            _ => false,
        };
        let is_too_early = is_for_mana && is_short && c.offered(Good::Plank) < PLENTY;
        self.fixes.quick_start && (is_waste || is_too_early || self.is_idle(s, kind))
    }

    /// Half of those there are have nothing to work on, so another one would not help.
    fn is_idle(&self, s: &Scene, kind: BuildingKind) -> bool {
        let r = s.v.reader();
        let waits = |b: &&Building| matches!(r.why_idle(b.id), Some(Idle::NoGoods(_) | Idle::NothingFound));
        let idle = s.census.of(kind).filter(|b| b.is_finished()).filter(waits).count() as u32;
        matches!(kind, Lumberjack | Sawmill | Stonecutter | Mill | Baker | IronMelt | Weaponsmith)
            && 2 * idle > s.census.finished[kind]
    }

    /// Whoever cuts stones and can be done without, when a mine has no pick.
    pub(super) fn spare_stonecutter<'a>(&self, s: &Scene<'a>) -> Option<&'a Building> {
        let c = s.census;
        let waits = |b: &Building| matches!(s.v.reader().why_idle(b.id), Some(Idle::NoWorker { tool: Some(_), .. }));
        let is_needed = [CoalMine, IronMine].iter().any(|&mine| c.of(mine).any(waits));
        let can_go = c.finished[Stonecutter] >= 2 && c.offered(Good::Stone) >= PLENTY;
        let mut others = c.of(Stonecutter).filter(|b| b.is_occupied());
        others.next().filter(|_| self.fixes.quick_start && is_needed && can_go)
    }

    /// Everybody gets the same, as in JSettlers; the plan counts on all mines taking whatever food
    /// there is: it has many fishers and bakers and one slaughterhouse, and that one late. By the
    /// shares a match begins with iron mines only get meat, and coal mines no fish. Those of
    /// building sites are fine: they come first.
    pub(super) fn share_alike(&self, s: &Scene, commands: &mut Vec<Command>) {
        let Some(partition) = s.v.reader().partition(s.census.base) else { return };
        let is_shared = |good: &&Good| match good {
            Good::Plank | Good::Stone | Good::Trunk => false,
            Good::Bread | Good::Meat | Good::Fish => !self.fixes.right_food,
            _ => true,
        };
        for &good in Good::droppable().iter().filter(is_shared) {
            let shares = partition.settings.distribution(good).into_iter().flat_map(|shares| shares.iter());
            let set = |(building, _)| Command::SetShare { at: s.census.center, good, building, share: FULL };
            commands.extend(shares.filter(|s| s.1 != FULL).map(set));
        }
    }
}

/// Notes what the own fishers catch, and what they do not. `catches`: when each of them had a fish
/// the last time.
pub fn watch_fishers(state: &State, me: u8, catches: &mut BTreeMap<BuildingId, u32>, known: &mut Known) {
    let Some(r) = state.read() else { return };
    let own = state.buildings.iter().filter(|b| b.player == me && b.kind == Fisher && b.is_occupied());
    let mut new = BTreeMap::new();
    for b in own {
        let has_fish = b.data().gives.iter().any(|stack| r.stack_size(b.pos.plus(stack.at), Good::Fish) > 0);
        let last = catches.get(&b.id).copied().filter(|_| !has_fish).unwrap_or(state.now);
        new.insert(b.id, last);
        if state.now > last + IN_VAIN {
            known.fished_out(b.work_center, state.numbers().house_of(b.people, b.kind).radius);
        }
    }
    *catches = new;
}

pub fn fishes_in_vain(catches: &BTreeMap<BuildingId, u32>, b: &Building, now: u32) -> bool {
    catches.get(&b.id).is_some_and(|last| now > last + IN_VAIN)
}

/// Stones run out, and the mountains have more of them, for those who have stone mines in this
/// match.
pub fn wants_stone_mine(s: &Scene) -> bool {
    let c = s.census;
    let is_allowed = s.v.state().options.stone_mine && data::building(s.v.people(), StoneMine).is_some();
    let has_granite = s.home.riches.ore[Resource::Gemstone.index()] > 0;
    let is_short = s.home.stones.len() < FEW_STONES && c.offered(Good::Stone) < MANY_STONES;
    let is_coming = c.all[StoneMine] > c.finished[StoneMine] || c.of(StoneMine).any(waits_for_worker);
    let is_worth_it = is_allowed && has_granite && is_short && !is_coming && c.all[StoneMine] < STONE_MINES;
    is_worth_it && has_tool(s, StoneMine)
}

/// The miners of coal or iron have nothing to eat.
pub fn is_hungry(s: &Scene) -> bool {
    let r = s.v.reader();
    let is_hungry = |b: &Building| matches!(r.why_idle(b.id), Some(Idle::Hungry(_)));
    [CoalMine, IronMine].iter().any(|&mine| s.census.of(mine).any(is_hungry))
}

/// Without a word a smith makes the tools most people wait for. But the mines come first, for
/// without them there will be no iron for the next tool, and then what miners eat. `first_farms`: so
/// many come before all food, `farms`: so many there may be.
pub fn order_tools(s: &Scene, first_farms: u32, farms: u32, commands: &mut Vec<Command>) {
    let (c, r) = (s.census, s.v.reader());
    let Some(partition) = r.partition(c.base) else { return };
    let Some(smith) = c.of(Toolsmith).find(|b| b.is_occupied()) else { return };
    let hungry = is_hungry(s);
    let fishers = c.of(Fisher).filter(|b| waits_for_worker(b)).count() as u32;
    let waits = |kind: BuildingKind| !has_worker(s, kind) && c.of(kind).any(waits_for_worker);
    let is_first = |mine: BuildingKind| !has_worker(s, mine) && c.all[mine] == 0;
    let wanted = [
        (Good::Pick, [CoalMine, IronMine].into_iter().any(|mine| waits(mine) || is_first(mine))),
        (Good::Hammer, waits(Weaponsmith)),
        (Good::Scythe, c.all[Farm] < first_farms),
        (Good::FishingRod, hungry && (fishers > 0 || s.home.fish.len() > 100)),
        (Good::Scythe, hungry && c.all[Farm] < farms),
    ];
    let production = &partition.settings.production;
    let mut is_ordered = false;
    for (good, _) in wanted.into_iter().filter(|w| w.1) {
        if c.offered(good) == 0 && production.ordered(good) == 0 {
            commands.push(Command::OrderGoods { at: c.center, good, amount: 1 });
        }
        is_ordered |= c.offered(good) == 0;
    }
    // before the iron becomes weapons
    let priority = if is_ordered { Priority::High } else { Priority::Low };
    if smith.priority != priority {
        commands.push(Command::SetPriority { building: smith.id, priority });
    }
}

fn waits_for_worker(b: &Building) -> bool {
    b.is_finished() && b.worker.is_none()
}

/// Who makes it.
pub fn maker(people: People, good: Good) -> Option<BuildingKind> {
    let makes = |&kind: &BuildingKind| {
        data::building(people, kind).is_some_and(|d| d.gives.iter().any(|stack| stack.good == Some(good)))
    };
    BuildingKind::ALL.iter().copied().find(makes)
}

fn tool_of(people: People, kind: BuildingKind) -> Option<Good> {
    data::building(people, kind)?.worker.and_then(MovableKind::tool)
}

/// Somebody who has learnt the work waits for it.
fn has_worker(s: &Scene, kind: BuildingKind) -> bool {
    free_workers(s, kind) > 0
}

/// Those who have learnt it already, without those who are needed for the buildings there are.
pub fn free_workers(s: &Scene, kind: BuildingKind) -> u32 {
    let worker = |kind| data::building(s.v.people(), kind).and_then(|d| d.worker);
    let Some(learnt) = worker(kind) else { return 1 };
    let places = s.census.buildings.iter().filter(|b| worker(b.kind) == Some(learnt)).count() as u32;
    (s.census.movables(learnt) + if learnt.tool().is_none() { 1 } else { 0 }).saturating_sub(places)
}

/// There is somebody for the work or a tool to learn it, or a smith will make one.
pub fn has_tool(s: &Scene, kind: BuildingKind) -> bool {
    let (c, people) = (s.census, s.v.people());
    let Some(tool) = tool_of(people, kind).filter(|_| kind != Toolsmith || c.all[Toolsmith] > 0) else { return true };
    let free = free_workers(s, kind);
    if free > 0 {
        return true;
    }
    let needs_one = |b: &&&Building| b.worker.is_none() && tool_of(people, b.kind) == Some(tool);
    let waiting = c.buildings.iter().filter(needs_one).count() as u32;
    // Without the first mines there will never be another pick, but without stones no mine.
    let saves_picks = kind == Stonecutter && c.offered(Good::Stone) >= 2;
    let is_saved = |mine: BuildingKind| saves_picks && c.all[mine] == 0 && !has_worker(s, mine);
    let mines = [CoalMine, IronMine].into_iter().filter(|&mine| is_saved(mine)).count() as u32;
    // toolsmiths make what somebody waits for, as long as they have iron
    let has_iron =
        |b: &&Building| b.is_occupied() && !matches!(s.v.reader().why_idle(b.id), Some(Idle::NoGoods(_)));
    let smiths = c.of(Toolsmith).filter(has_iron).count() as u32;
    waiting + mines < c.offered(tool) + 2 * smiths
}

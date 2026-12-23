// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Who gets which goods, what the warehouses keep, which tools are made, and how many
//! soldiers stay where.

use super::Mind;
use wusel_ai::s2::View;
use wusel_ai::s2::roads::Distances;
use wusel_s2::ObjId;
use wusel_s2::buildings::military::Border;
use wusel_s2::buildings::warehouse::{Item, Orders};
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, Job, SOLDIERS, TOOLS, Tool};
use wusel_s2::geometry::Pt;
use wusel_s2::settings::SeaAttack;

use BuildingType as B;

/// Shares of the goods, in the order of [`DISTRIBUTION`](wusel_s2::data::DISTRIBUTION).
const SHARES: [u8; 29] = [
    10, 10, 10, 10, 2, // food: the mines, temple
    10, 10, 10, 10, 10, // grain
    10, 10, // iron
    10, 10, 10, // coal
    10, 10, 2, // wood
    10, 4, 2, 1, // boards: sites, metalworks, shipyard, tannery
    10, 10, 10, 10, 2, // water
    8, 3, // ham
];

fn orders_for(v: View, warehouse: ObjId, item: Item) -> Orders {
    let warehouse = v.state().warehouse(warehouse);
    match item {
        Item::Good(good) => warehouse.good_orders(good),
        Item::Job(job) => warehouse.job_orders(job),
    }
}

impl Mind {
    pub(crate) fn share_out_goods(&mut self) {
        self.order(Command::Distribution { shares: SHARES.to_vec() });
    }

    /// Whether a warehouse still takes something.
    fn set_stop(&mut self, v: View, warehouse: ObjId, item: Item, stop: bool) {
        let now = orders_for(v, warehouse, item);
        if now.stop != stop {
            let orders = Orders { stop, collect: false, ..now };
            self.order(Command::Inventory { at: v.state().pos(warehouse), item, orders });
        }
    }

    /// Whether a warehouse asks the others for something.
    fn set_collect(&mut self, v: View, warehouse: ObjId, item: Item, collect: bool) {
        if orders_for(v, warehouse, item).collect != collect {
            let orders = Orders { collect, ..Orders::default() };
            self.order(Command::Inventory { at: v.state().pos(warehouse), item, orders });
        }
    }

    /// Everything new soldiers are made of goes to one warehouse, the one where they are
    /// promoted.
    pub(crate) fn gather_for_soldiers(&mut self, v: View, chosen: ObjId) {
        const HELPERS: u32 = 50;
        for w in v.warehouses() {
            let here = w == chosen;
            let helpers = here && v.state().warehouse(w).people(Job::Helper) < HELPERS;
            let privates = here && v.state().settings.options.max_rank > 0;
            let wanted = [
                (Item::Good(Good::Beer), here),
                (Item::Good(Good::Sword), here),
                (Item::Good(Good::ShieldRomans), here),
                (Item::Job(Job::Private), privates),
                (Item::Job(Job::Helper), helpers),
            ];
            for (item, collects) in wanted {
                self.set_collect(v, w, item, collects);
            }
        }
    }

    /// The warehouse for [`Mind::gather_for_soldiers`].
    pub(crate) fn soldiers_warehouse(&mut self, v: View) -> Option<ObjId> {
        let near_upgrade = self.find_upgrade(v).and_then(|upgrade| {
            let flag = v.own_flag(v.size().neighbour(upgrade, wusel_s2::geometry::Dir::SE))?;
            let ways = Distances::from(v, flag);
            self.budget.spend(ways.looked_at * 6);
            let far = |w: ObjId| Some((ways.to(v.own_flag(v.flag_place(w))?)?, w));
            v.warehouses().filter_map(far).min_by_key(|&(far, _)| far).map(|(_, w)| w)
        });
        near_upgrade.or_else(|| v.warehouses().next())
    }

    /// Spreads goods over the warehouses: those with more than `enough` take no more as long
    /// as others have less. So there is something everywhere when one is lost.
    pub(crate) fn spread_goods(&mut self, v: View, good: Good, enough: u32) {
        let item = Item::Good(good);
        let own = v.own();
        if own.harbors.len() >= own.warehouses.len() / 2 {
            // Harbours are hard to defend and have enough to carry already.
            for w in v.warehouses() {
                self.set_stop(v, w, item, false);
            }
            return;
        }
        let flag = |w: ObjId| v.own_flag(v.flag_place(w));
        let mut left: Vec<ObjId> = v.warehouses().collect();
        while let Some(&first) = left.first() {
            // Only among those between which goods can be carried.
            let ways = flag(first).map(|flag| Distances::from(v, flag));
            self.budget.spend(ways.as_ref().map_or(0, |w| w.looked_at * 6));
            let leads_to = |flag: ObjId| ways.as_ref().is_some_and(|ways| ways.to(flag).is_some());
            let joined = |&w: &ObjId| w == first || flag(w).is_some_and(leads_to);
            let (group, others): (Vec<_>, Vec<_>) = left.iter().copied().partition(joined);
            let has_enough = |w: ObjId| v.state().warehouse(w).goods(good) > enough;
            let all_have = group.iter().all(|&w| has_enough(w));
            for w in group {
                self.set_stop(v, w, item, !all_have && has_enough(w));
            }
            left = others;
        }
    }

    /// Spreads the best soldiers over the warehouses at the front, and over all others
    /// except the one next to the upgrade building if there is no front.
    pub(crate) fn spread_generals(&mut self, v: View, upgrades: ObjId) {
        const ENOUGH: u32 = 5;
        const NEAR: u32 = 12;
        let state = v.state();
        let best = SOLDIERS[usize::from(state.settings.options.max_rank).min(SOLDIERS.len() - 1)];
        let item = Item::Job(best);
        let warehouses: Vec<ObjId> = v.warehouses().collect();
        if let [only] = warehouses[..] {
            self.set_stop(v, only, item, false);
            return;
        }
        let front: Vec<Pt> = v
            .military()
            .filter(|&m| v.is_front(m) && !state.building(m).never_occupied())
            .map(|m| state.pos(m))
            .collect();
        let at_front = |w: ObjId| front.iter().any(|&m| v.distance(m, state.pos(w)) < NEAR);
        let any_front = warehouses.iter().any(|&w| at_front(w));
        let takes_part = |w: ObjId| if any_front { at_front(w) } else { w != upgrades };
        let has_enough = |w: ObjId| state.warehouse(w).people(best) >= ENOUGH;
        let some_lack = warehouses.iter().any(|&w| takes_part(w) && !has_enough(w));
        for w in warehouses {
            self.set_stop(v, w, item, !takes_part(w) || (some_lack && has_enough(w)));
        }
    }

    /// Everything about the warehouses, every time it plans buildings.
    pub(crate) fn settle_warehouses(&mut self, v: View) {
        let Some(w) = self.soldiers_warehouse(v) else { return };
        self.gather_for_soldiers(v, w);
        if v.state().settings.options.max_rank > 0 {
            self.spread_generals(v, w);
        }
        self.spread_goods(v, Good::Boards, 30);
        self.spread_goods(v, Good::Stones, 50);
    }

    /// How urgently a tool is needed: is somebody missing for the buildings there are?
    fn tool_priority(&self, v: View, tool: Tool) -> u8 {
        let good = tool.good();
        let has = v.goods(good);
        let mut left = has;
        let first = v.own().is_first();
        let takes = |job: &Job| {
            let recruit = if first { wusel_s2::first::recruit(*job) } else { job.info().recruit };
            recruit.tools().any(|tool| tool == good)
        };
        for job in Job::ALL.into_iter().filter(takes) {
            let places = BuildingType::ALL.into_iter().filter(|b| b.info().job == Some(job));
            let places: u32 = places.map(|b| self.counts.all(b)).sum();
            let missing = places.saturating_sub(v.people(job));
            if missing > left {
                return if has == 0 { 4 } else { 2 };
            }
            left -= missing;
        }
        0
    }

    pub(crate) fn choose_tools(&mut self, v: View) {
        if self.counts.all(B::Metalworks) == 0 {
            return;
        }
        let mut priorities = [0; TOOLS];
        // Without wood, boards, stones and iron nothing goes on.
        const FIRST: [Tool; 4] = [Tool::Axe, Tool::Saw, Tool::PickAxe, Tool::Crucible];
        const SECOND: [Tool; 8] = [
            Tool::Hammer, Tool::Scythe, Tool::RollingPin, Tool::Shovel, Tool::Tongs, Tool::Cleaver, Tool::RodAndLine,
            Tool::Bow,
        ];
        let place = |tool| Tool::ALL.iter().position(|&t| t == tool).unwrap_or(0);
        for tool in FIRST {
            priorities[place(tool)] = self.tool_priority(v, tool);
        }
        let few = |good, job| v.goods(good) + v.people(job) < 2;
        for (tool, job, priority) in
            [(Tool::Saw, Job::Carpenter, 10), (Tool::Axe, Job::Woodcutter, 10), (Tool::PickAxe, Job::Stonemason, 7)]
        {
            if few(tool.good(), job) {
                priorities[place(tool)] = priority;
            }
        }
        if FIRST.iter().all(|&tool| priorities[place(tool)] == 0) {
            for tool in SECOND {
                priorities[place(tool)] = self.tool_priority(v, tool);
            }
            // One of these is always of use.
            for tool in [Tool::Hammer, Tool::Shovel, Tool::Tongs] {
                if v.goods(tool.good()) == 0 {
                    priorities[place(tool)] = priorities[place(tool)].max(1);
                }
            }
            if v.goods(Good::Axe) == 0 && v.people(Job::Woodcutter) < 12 {
                priorities[place(Tool::Axe)] = 4;
            }
        }
        if v.own().tools != priorities {
            self.order(Command::Tools { priorities, orders: [0; TOOLS] });
        }
    }

    /// The military settings that suit now.
    pub(crate) fn choose_military_settings(&mut self, v: View) {
        let own = v.own();
        let has_front = v.military().any(|m| v.is_front(m));
        let gold = v.goods(Good::Coins) > 0
            || (v.goods(Good::Gold) > 0 && v.goods(Good::Coal) > 0 && !v.workplaces(B::Mint).is_empty());
        let promotes = self.find_upgrade(v).is_some() && gold;
        let sea = v.state().settings.options.sea_attack != SeaAttack::Off;
        let enough = self.steer.soldiers.is_some_and(|enough| v.soldiers() >= enough);
        // In the first game settlers are few and a knight never works again.
        let recruits = match (own.is_first(), v.in_people(Job::Helper)) {
            (false, _) => 10,
            (true, 0) if v.now() < 20_000 => 0,
            (true, 0) => 1,
            (true, 1..=9) => 3,
            (true, _) => 6,
        };
        let values = [
            if enough { 0 } else { recruits },
            // Without a front the weak ones go out first, that is better for promotions.
            if has_front { 4 } else { 0 },
            3,
            self.pace.attackers,
            if promotes { 10 } else { 0 },
            self.middle_setting(v),
            if sea { 10 } else { 0 },
            10,
        ];
        if own.military_settings != values {
            self.order(Command::Military { values });
        }
    }

    /// Buildings that are neither inland nor at the border are at least half full, and
    /// fuller if there are soldiers enough.
    fn middle_setting(&self, v: View) -> u8 {
        const LEAST: u8 = 5;
        const MOST: u8 = 10;
        let state = v.state();
        let troops = |id: ObjId, setting: u8| {
            let most = wusel_ai::s2::troops_of(state, state.building(id).typ);
            (most - 1) * u32::from(setting) / u32::from(MOST) + 1
        };
        let all = &v.own().military;
        let mut fixed = 0;
        let mut middle = [0; (MOST - LEAST) as usize + 1];
        for (i, &id) in all.iter().enumerate() {
            let joined = i + self.joined_inland(v) > all.len() || self.upgrade == Some(state.pos(id));
            match state.military(id).border {
                Border::Mid => {
                    for (sum, setting) in middle.iter_mut().zip(LEAST..) {
                        *sum += troops(id, setting);
                    }
                }
                Border::Far if !joined => fixed += 1,
                _ => fixed += troops(id, MOST),
            }
        }
        let soldiers = v.soldiers();
        let now = v.own().military_settings[5];
        let enough = |&setting: &u8| {
            let needed = fixed + middle[usize::from(setting - LEAST)];
            needed < soldiers * 10 / 11 || (now >= setting && needed < soldiers)
        };
        (LEAST + 1..=MOST).rev().find(enough).unwrap_or(LEAST)
    }
}

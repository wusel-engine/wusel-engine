// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What to build: how many buildings of each kind it wants. That depends mostly on the
//! number of its military buildings and on the people and tools it has.

use super::Mind;
use super::build::PLANTS;
use wusel_ai::s2::View;
use wusel_s2::data::{BUILDINGS, BuildingType, Good, Job, Recruit};
use wusel_s2::settings::MineBehavior;
use wusel_s2::table::Table;

use BuildingType as B;

/// So many of each kind of building.
pub type Wanted = Table<u32, BUILDINGS>;

pub const MILITARY: [BuildingType; 4] = [B::Barracks, B::Guardhouse, B::Watchtower, B::Fortress];

/// The own buildings and sites.
#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub done: Table<u32, BUILDINGS>,
    pub sites: Table<u32, BUILDINGS>,
}

impl Counts {
    pub fn of(v: View) -> Self {
        let (own, state) = (v.own(), v.state());
        let mut counts = Self::default();
        for typ in BuildingType::ALL {
            counts.done[typ] = own.usual[typ].len() as u32;
        }
        for &id in own.military.iter().chain(&own.warehouses) {
            counts.done[state.building(id).typ] += 1;
        }
        for &id in &own.sites {
            counts.sites[state.site(id).typ] += 1;
        }
        counts
    }

    pub fn all(&self, typ: BuildingType) -> u32 {
        self.done[typ] + self.sites[typ]
    }

    pub fn military(&self) -> u32 {
        MILITARY.iter().map(|&b| self.all(b)).sum()
    }

    pub fn military_sites(&self) -> u32 {
        MILITARY.iter().map(|&b| self.sites[b]).sum()
    }
}

/// Is there an ore mine that never runs dry?
fn has_endless_mines(v: View) -> bool {
    let endless = |b: &MineBehavior| matches!(b, MineBehavior::Inexhaustible | MineBehavior::WorksEverywhere);
    v.state().settings.options.mines[1..].iter().any(endless)
}

/// The usual [`Style::wanted`](super::Style::wanted). Changes only what it knows something
/// about.
pub fn wanted(mind: &Mind, v: View, w: &mut Wanted) {
    let own = v.own();
    let military = own.military.len() as u32;
    let all = |typ| mind.counts.all(typ);
    let harbors = mind.seas_with_harbors(v);
    if harbors > 0 {
        w[B::HarborBuilding] = 99;
        w[B::Shipyard] = if harbors == 1 { 1 } else { 99 };
    }
    if military == 0 && own.warehouses.len() < 2 {
        // The very start.
        for typ in PLANTS {
            if !matches!(typ, B::HarborBuilding | B::Shipyard) {
                w[typ] = 0;
            }
        }
        w[B::Forester] = 1;
        // Mostly there is one saw only, but then it soon makes another one.
        w[B::Sawmill] = 2;
        w[B::Woodcutter] = 2;
        w[B::Quarry] = 2;
        return;
    }
    // It has grown. The number of people and tools for a trade is mostly the limit.
    let people = |job, tool| {
        // (some trades of the first game need no tool)
        let free = own.is_first() && wusel_s2::first::recruit(job) == Recruit::Helper;
        v.people(job) + if free { 10 } else { v.goods(tool) }
    };

    // 1 military building: 1 forester, 2: 2, 4: 3, 8: 4, 16: 5 …
    let mut foresters = if military > 0 { (1.45 * f64::from(military).ln() + 1.0) as u32 } else { w[B::Forester] };
    foresters += all(B::Charburner);
    if own.sites.len() as u32 > (v.goods(Good::Boards) + v.goods(Good::Wood)) * 2 {
        foresters += 1;
    }
    w[B::Forester] = foresters.min(people(Job::Forester, Good::Shovel));
    // Two for each forester, and one for the woods that are there.
    w[B::Woodcutter] = people(Job::Woodcutter, Good::Axe).min(w[B::Forester] * 2 + 1);
    w[B::Fishery] = people(Job::Fisher, Good::RodAndLine).min(military + 1);
    w[B::Hunter] = people(Job::Hunter, Good::Bow).min(4);

    let (miners, masons) = (v.people(Job::Miner), v.people(Job::Stonemason));
    w[B::Quarry] = if people(Job::Miner, Good::PickAxe) < 7 && masons > 0 && miners < 3 {
        masons.min(military).max(2)
    } else if miners > 6 {
        people(Job::Stonemason, Good::PickAxe).min(6).min(military)
    } else {
        (miners / 2).min(military)
    };

    // As many as there is wood for, but at least three.
    let fed = all(B::Woodcutter).saturating_sub(all(B::Charburner) * 2) / 2;
    w[B::Sawmill] = fed.min(people(Job::Carpenter, Good::Saw)).max(3);
    w[B::IronSmelter] = people(Job::IronFounder, Good::Crucible).min(all(B::IronMine));
    w[B::Mint] = all(B::GoldMine);
    let smelters = all(B::IronSmelter);
    w[B::Armory] = if smelters > 1 { smelters.saturating_sub(all(B::Metalworks)) } else { smelters };
    if v.state().settings.options.half_cost_weapons || own.is_first() {
        w[B::Armory] *= 2;
    }
    let endless = has_endless_mines(v);
    w[B::Brewery] = if all(B::Armory) > 0 && all(B::Farm) > 0 { 1 + all(B::Armory) / if endless { 5 } else { 6 } } else { 0 };
    w[B::Metalworks] = u32::from(smelters > 0);

    // Who uses grain, and who works on with it.
    let farms = all(B::Farm);
    let others = all(B::Charburner) + all(B::Brewery) + all(B::PigFarm) + all(B::DonkeyBreeder);
    w[B::Mill] = if farms >= others { (farms - others).min(all(B::Bakery) + 1) } else { all(B::Mill) };
    w[B::Bakery] = all(B::Mill).min(people(Job::Baker, Good::RollingPin) + 1);
    w[B::PigFarm] = if farms < 8 { farms / 4 } else { (farms - 2) / 4 }.min(all(B::Slaughterhouse) + 1);
    w[B::Slaughterhouse] = people(Job::Butcher, Good::Cleaver).min(all(B::PigFarm));
    w[B::Well] = w[B::Bakery] + w[B::PigFarm] + w[B::DonkeyBreeder] + w[B::Brewery];
    w[B::Farm] = people(Job::Farmer, Good::Scythe).min(others + all(B::Mill) + 3);

    if people(Job::Miner, Good::PickAxe) < 3 {
        // Hardly any miners and pick-axes left: everything for new ones.
        for typ in [B::CoalMine, B::IronMine, B::IronSmelter, B::Metalworks] {
            w[typ] = 1;
        }
        for typ in [B::GoldMine, B::Armory, B::GraniteMine, B::Mint] {
            w[typ] = 0;
        }
    } else {
        w[B::CoalMine] = match all(B::IronMine) {
            0 => all(B::GoldMine).max(1),
            iron => iron * 2 - 1 + all(B::GoldMine),
        };
        // No more mines than there is food for.
        let food = farms + all(B::Fishery);
        if w[B::CoalMine] > 2 && w[B::CoalMine] * 2 > food + 1 {
            w[B::CoalMine] = food / 2 + 2;
        }
        let charburner = v.state().settings.options.charburner;
        let burners = people(Job::CharBurner, Good::Shovel);
        if farms > 7 {
            w[B::IronMine] = if endless { farms * 2 / 5 } else { farms / 2 }.min(smelters + 1);
            w[B::GoldMine] = match all(B::Mint) {
                0 => 1,
                mints if mints > 1 && smelters > 10 => 4,
                mints if mints > 1 && smelters > 6 => 3,
                _ => 2,
            };
            w[B::DonkeyBreeder] = 1;
            if charburner && w[B::CoalMine] > all(B::CoalMine) + 4 {
                w[B::Charburner] = (w[B::CoalMine] - all(B::CoalMine) - 1).min(3).min(burners + 1);
            }
        } else {
            let food = all(B::Bakery) + all(B::Slaughterhouse) + all(B::Hunter) + all(B::Fishery);
            let spare = people(Job::Miner, Good::PickAxe) > all(B::CoalMine) + all(B::GoldMine) + 1;
            w[B::IronMine] = if spare && food > 4 { 2 } else { 1 };
            w[B::GoldMine] = u32::from(miners > 2);
            if charburner && all(B::CoalMine) < 1 && all(B::IronMine) + all(B::GoldMine) > 0 {
                w[B::Charburner] = burners.min(1);
            }
        }
        let missing = w[B::Quarry].saturating_sub(all(B::Quarry));
        w[B::GraniteMine] = match () {
            () if missing < 2 || v.in_stock(Good::Stones) >= 100 => 0,
            () if miners > 6 => (military / 15 + 1).min(missing),
            () => 1,
        };
    }
    want_leather(mind, v, w, &people);
    want_wine(mind, v, w, &people);
    // Four stones for each, and only when there are plenty. Each one still needs a good place.
    let stones = v.goods(Good::Stones);
    w[B::Catapult] = if military <= 5 || stones < 50 { 0 } else { ((stones - 50) / 4).min(all(B::Catapult) + 4) };
    if v.state().settings.options.max_rank == 0 {
        w[B::GoldMine] = 0;
    }
}

/// Armour for the soldiers (option `leather`), once there are more pigs than the miners eat. New
/// here, as is [`want_wine`]: in Return to the Roots computer players do without both.
fn want_leather(mind: &Mind, v: View, w: &mut Wanted, people: &dyn Fn(Job, Good) -> u32) {
    let all = |typ| mind.counts.all(typ);
    let begins = v.state().settings.options.leather && mind.counts.done[B::Slaughterhouse] > 0 && all(B::Farm) > 5;
    // One lives on the skins of two or three pig farms.
    let skinners = if begins { 1 + all(B::PigFarm) / 4 } else { 0 };
    w[B::Skinner] = skinners.min(people(Job::Skinner, Good::Cleaver));
    w[B::Tannery] = all(B::Skinner).div_ceil(2).min(people(Job::Tanner, Good::Saw));
    w[B::LeatherWorks] = all(B::Tannery).min(people(Job::LeatherWorker, Good::Tongs));
    w[B::PigFarm] += all(B::Skinner);
}

/// Wine for the temple (option `wine`), as long as there are crucibles to spare and food is not
/// short.
fn want_wine(mind: &Mind, v: View, w: &mut Wanted, people: &dyn Fn(Job, Good) -> u32) {
    let all = |typ| mind.counts.all(typ);
    let fed = mind.counts.done[B::Bakery] + mind.counts.done[B::Slaughterhouse] > 1;
    let temples = people(Job::TempleServant, Good::Crucible);
    let begins = v.state().settings.options.wine && fed && all(B::Farm) > 5 && temples > 0;
    let vineyards = if begins { 2 + all(B::Farm) / 10 } else { 0 };
    w[B::Vineyard] = vineyards.min(people(Job::Winegrower, Good::Shovel));
    w[B::Winery] = all(B::Vineyard).div_ceil(3);
    w[B::Temple] = mind.counts.done[B::Winery].min(temples);
    w[B::Forester] += all(B::Vineyard) / 2;
    w[B::Well] += all(B::Vineyard);
}

impl Mind {
    /// How many more of a kind it wants, those not counted that have just been ordered.
    pub fn missing(&self, typ: BuildingType) -> u32 {
        self.wanted[typ].saturating_sub(self.counts.all(typ))
    }

    /// Would it build one now if it had a place?
    pub fn is_wanted(&self, v: View, typ: BuildingType) -> bool {
        if !v.is_allowed(typ) || (typ == B::Catapult && !v.state().may_build_catapult(self.me)) {
            return false;
        }
        if typ.is_military() || typ == B::Storehouse {
            return self.wants_military(v, typ);
        }
        // From the third one on only with enough wood.
        if typ == B::Sawmill
            && self.counts.all(typ) > 1
            && v.in_stock(Good::Wood) < 15 * (self.counts.sites[typ] + 1)
        {
            return false;
        }
        self.ordered(typ) < self.missing(typ)
    }

    fn wants_military(&self, v: View, typ: BuildingType) -> bool {
        let ordered: u32 = MILITARY.iter().map(|&b| self.ordered(b)).sum();
        if typ.is_military() && self.counts.military_sites() + ordered >= self.pace.military_sites {
            return false;
        }
        if typ.is_military() && self.steer.land.is_some_and(|enough| v.land() >= enough) {
            return false;
        }
        self.must_expand || self.counts.all(B::Sawmill) > 0 || self.counts.military() > 0
    }

    /// Is something important missing for which the own land has no place? With `look` it
    /// searches, otherwise it only finds out whether that is over.
    pub(crate) fn has_to_expand(&mut self, v: View, look: bool) -> bool {
        if (!self.must_expand && !look) || self.counts.military_sites() > 0 || self.counts.military() > 4 {
            return false;
        }
        let mut missing = vec![B::Woodcutter, B::Sawmill, B::Quarry];
        missing.retain(|&typ| self.counts.all(typ) == 0);
        if !self.must_expand {
            for center in v.military().chain(v.warehouses()) {
                let center = v.state().pos(center);
                missing.retain(|&typ| (self.style.place)(self, v, typ, center).is_none());
            }
        }
        !missing.is_empty()
    }
}

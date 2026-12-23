// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Building: from the wish for a building near a place to a site with a road.

use super::plan::MILITARY;
use super::{Awaited, Mind, PATIENCE, Underway};
use wusel_ai::s2::View;
use wusel_ai::s2::roads::{Distances, Plan};
use wusel_s2::ObjId;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, Job, Quality};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::settings::SeaAttack;

use BuildingType as B;

/// Everything it builds around warehouses. The first `GATHERERS` of them also around
/// military buildings.
pub const PLANTS: [BuildingType; 30] = [
    B::HarborBuilding, B::Shipyard, B::Sawmill, B::Forester, B::Farm, B::Fishery, B::Woodcutter, B::Quarry,
    B::GoldMine, B::IronMine, B::CoalMine, B::GraniteMine, B::Hunter, B::Charburner, B::IronSmelter, B::Mint,
    B::Armory, B::Metalworks, B::Brewery, B::Mill, B::PigFarm, B::Slaughterhouse, B::Bakery, B::DonkeyBreeder,
    B::Skinner, B::Tannery, B::LeatherWorks, B::Vineyard, B::Winery, B::Temple,
];
const GATHERERS: usize = 14;

/// Where something has been ordered it builds nothing else for a moment.
const QUIET: u32 = 12;
/// Jobs of each sort in one tick.
const AT_ONCE: usize = 5;
/// A job that has to wait is looked at again after so many frames.
const LATER: u32 = 5;

/// A building it wants near a place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    pub typ: BuildingType,
    pub around: Pt,
    /// Where the site is, once it has been ordered.
    pub target: Option<Pt>,
}

enum Result {
    Done,
    /// It cannot go on yet.
    Wait,
}

/// The nodes a road leads over.
fn nodes(v: View, road: &Plan) -> Vec<Pt> {
    let mut p = road.from;
    road.route
        .iter()
        .map(|&dir| {
            p = v.size().neighbour(p, dir);
            p
        })
        .collect()
}

/// So many sites have a chance to be finished: with few settlers a town grows step by step.
fn sites_for(v: View) -> u32 {
    match v.own().is_first() {
        true => 3 + v.in_people(Job::Helper) / 3 + v.own().military.len() as u32,
        false => u32::MAX,
    }
}

impl Mind {
    /// Wants a building near a place. The same wish counts once, except for military
    /// buildings.
    pub fn want(&mut self, typ: BuildingType, around: Pt) {
        let job = Build { typ, around, target: None };
        if typ.is_military() || !self.build_jobs.iter().any(|j| j.typ == typ && j.around == around) {
            self.build_jobs.push(job);
        }
    }

    pub fn want_military(&mut self, v: View, around: Pt) {
        if let Some(typ) = (self.style.military)(self, v, around) {
            self.want(typ, around);
        }
    }

    pub fn want_connection(&mut self, flag: Pt) {
        if !self.connect_jobs.iter().any(|&f| f == flag) {
            self.connect_jobs.push(flag);
        }
    }

    /// Notes that an order for this place is on its way.
    pub(crate) fn wait_for(&mut self, v: View, at: Pt, what: Awaited) {
        self.underway.push(Underway { at, what, since: v.now() });
    }

    /// May it order something here, or is something underway?
    pub fn is_quiet(&self, p: Pt) -> bool {
        self.underway.iter().all(|u| self.size.distance(p, u.at) >= QUIET)
    }

    /// Sites of a kind that have been ordered and are not there yet.
    pub(crate) fn ordered(&self, typ: BuildingType) -> u32 {
        self.underway.iter().filter(|u| u.what == Awaited::Site(typ)).count() as u32
    }

    /// Has anything been ordered to go away here?
    pub(crate) fn is_going(&self, p: Pt) -> bool {
        self.underway.iter().any(|u| u.at == p && u.what == Awaited::Gone)
    }

    pub(crate) fn run_jobs(&mut self, v: View) {
        let now = v.now();
        let most = (v.own().warehouses.len() + v.own().military.len()).min(40);
        let mut done = 0;
        for _ in 0..self.connect_jobs.len().min(AT_ONCE) {
            if done == most || !self.budget.is_left() {
                return;
            }
            let Some(job) = self.connect_jobs.next(now) else { break };
            done += 1;
            if let Result::Wait = self.connect(v, job.what) {
                self.connect_jobs.later(job, now + LATER);
            }
        }
        for _ in 0..self.build_jobs.len().min(AT_ONCE) {
            if done == most || !self.budget.is_left() {
                return;
            }
            let Some(mut job) = self.build_jobs.next(now) else { break };
            done += 1;
            if let Result::Wait = self.go_on(v, &mut job.what) {
                self.build_jobs.later(job, now + LATER);
            }
        }
    }

    fn go_on(&mut self, v: View, job: &mut Build) -> Result {
        if !self.is_quiet(job.around) {
            return Result::Wait;
        }
        match job.target {
            None => self.put_up(v, job),
            Some(target) => self.join(v, *job, target),
        }
    }

    /// Looks for a place and orders the site.
    fn put_up(&mut self, v: View, job: &mut Build) -> Result {
        if v.own().sites.len() as u32 >= self.pace.sites.min(sites_for(v)) {
            return Result::Wait;
        }
        if !self.is_wanted(v, job.typ) {
            return Result::Done;
        }
        let found = (self.style.place)(self, v, job.typ, job.around);
        self.no_place[job.typ] = if found.is_some() { 0 } else { self.no_place[job.typ] + 1 };
        if job.typ.is_military() {
            let size = |typ: BuildingType| v.needs(typ);
            if let Some(p) = found {
                // A larger one if that is possible and the place looks like a passage.
                let quality = v.quality(p);
                if quality != Quality::Mine && quality > size(job.typ) && self.is_narrow(v, p) {
                    let larger = |&b: &B| size(b) > size(job.typ) && quality.fits(size(b));
                    job.typ = military_kinds(v).find(larger).unwrap_or(job.typ);
                }
            } else if self.must_expand {
                let smaller = |&b: &B| size(b) < size(job.typ);
                if let Some(typ) = military_kinds(v).rev().find(smaller) {
                    self.want(typ, job.around);
                }
            }
        }
        let Some(target) = found.filter(|&p| v.state().may_build(self.me, job.typ, p).is_ok()) else { return Result::Done };
        self.order(Command::Build { building: job.typ, at: target });
        self.wait_for(v, target, Awaited::Site(job.typ));
        job.target = Some(target);
        Result::Wait
    }

    /// The site has been ordered: now it needs a road.
    fn join(&mut self, v: View, job: Build, target: Pt) -> Result {
        if v.own_building(target) != Some(job.typ) || self.is_going(target) {
            // The order was refused, or somebody has torn it down again.
            return Result::Done;
        }
        let flag = v.size().neighbour(target, Dir::SE);
        let Some(flag_id) = v.own_flag(flag) else { return Result::Done };
        let homes = self.home_flag(v, flag).map(|home| Distances::from(v, home));
        let main = if homes.as_ref().is_some_and(|homes| homes.to(flag_id).is_some()) {
            None
        } else {
            let Some(road) = self.plan_road(v, flag, 14, homes.as_ref()) else {
                // It looked reachable, but is not. Another place then, and not this one again
                // too soon.
                self.reach.failed(v, target);
                self.order(Command::DestroyFlag { at: flag });
                self.wait_for(v, flag, Awaited::Gone);
                self.want(job.typ, job.around);
                return Result::Done;
            };
            self.build_road(v, &road);
            Some(road)
        };
        match job.typ {
            B::Forester => self.want(B::Woodcutter, target),
            B::Mill => self.want(B::Bakery, target),
            B::PigFarm => self.want(B::Slaughterhouse, target),
            B::Bakery | B::Slaughterhouse | B::Brewery | B::Vineyard => self.want(B::Well, target),
            _ => {}
        }
        if job.typ.is_mine() && self.has_geologist(v) {
            self.order(Command::CallSpecialist { flag, job: Job::Geologist });
        }
        if !job.typ.is_military() {
            self.build_second_road(v, flag, main.as_ref(), homes.as_ref());
        }
        Result::Done
    }

    /// The flag of the nearest warehouse.
    pub(crate) fn home_flag(&self, v: View, p: Pt) -> Option<ObjId> {
        let home = v.warehouses().min_by_key(|&w| v.distance(p, v.state().pos(w)))?;
        v.own_flag(v.flag_place(home))
    }

    /// The best road from a flag to one that is joined to the nearest warehouse.
    fn plan_road(&mut self, v: View, from: Pt, radius: u32, homes: Option<&Distances>) -> Option<Plan> {
        if v.behind_flag(from).is_some_and(|b| b.is_military()) && !self.wants_road(v, from) {
            return None;
        }
        let homes = homes?;
        self.budget.spend(homes.looked_at * 6);
        let onwards = |flag| if is_through_road(v, flag) { homes.to(v.own_flag(flag)?) } else { None };
        let road = self.roads.best(v, from, radius, onwards, self.style.road_cost);
        self.budget.spend(std::mem::take(&mut self.roads.looked_at));
        road
    }

    pub(crate) fn build_road(&mut self, v: View, road: &Plan) {
        self.order(Command::BuildRoad { from: road.from, route: road.route.clone(), boats: false });
        self.wait_for(v, road.from, Awaited::Road(road.route[0]));
        self.wait_for(v, road.to, Awaited::Flag);
    }

    /// Another road from a new building if it makes the way to some flag much shorter. `main`
    /// is the one that has just been ordered.
    fn build_second_road(&mut self, v: View, flag: Pt, main: Option<&Plan>, homes: Option<&Distances>) {
        const RADIUS: u32 = 10;
        /// It has to be so many times shorter.
        const SHORTER: u32 = 5;
        let Some(homes) = homes else { return };
        let (from, first) = main.map_or((flag, 0), |road| (road.to, road.route.len() as u32));
        let Some(start) = v.own_flag(from) else { return };
        let now = Distances::from(v, start);
        let taken = main.map(|road| nodes(v, road)).unwrap_or_default();
        let mut goal = None;
        self.roads.spread(v, flag, RADIUS * 2, &[], |to, length| {
            let good = to != from && v.distance(flag, to) <= RADIUS && is_through_road(v, to);
            let there = v.own_flag(to).filter(|&f| good && homes.to(f).is_some());
            let pays = there.is_some_and(|f| now.to(f).is_none_or(|old| length * SHORTER < old + first));
            goal = pays.then_some(to);
            pays
        });
        self.budget.spend(now.looked_at * 6 + std::mem::take(&mut self.roads.looked_at));
        let Some(road) = goal.and_then(|to| self.roads.plan(v, to)) else { return };
        if !nodes(v, &road).iter().any(|p| taken.contains(p)) {
            self.build_road(v, &road);
        }
    }

    /// Shall a military building be joined to the roads? Those at the front always. Inland
    /// ones send their soldiers away and need none, as long as there is a place where
    /// soldiers are promoted.
    fn wants_road(&self, v: View, flag: Pt) -> bool {
        let building = v.size().neighbour(flag, Dir::NW);
        let Some(id) = v.state().building_at(building) else { return true };
        let Some(upgrade) = self.upgrade else { return true };
        let all = &v.own().military;
        let place = all.iter().position(|&m| m == id).unwrap_or(0);
        v.is_front(id) || upgrade == building || place + self.joined_inland(v) > all.len()
    }

    /// So many of the youngest inland military buildings stay joined to the roads.
    pub(crate) fn joined_inland(&self, v: View) -> usize {
        (v.own().military.len() / 5).max(6)
    }

    /// Joins a flag to the roads if it is not.
    fn connect(&mut self, v: View, flag: Pt) -> Result {
        if !self.is_quiet(flag) {
            return Result::Wait;
        }
        let Some(id) = v.own_flag(flag) else { return Result::Done };
        // One road is enough for a military building, wherever it leads.
        let has_road = Dir::ALL.iter().any(|&d| d != Dir::NW && v.state().node(id).routes[d as usize].is_some());
        if has_road && v.behind_flag(flag).is_some_and(|b| b.is_military()) {
            return Result::Done;
        }
        let homes = self.home_flag(v, flag).map(|home| Distances::from(v, home));
        if homes.as_ref().is_some_and(|homes| homes.to(id).is_some()) {
            return Result::Done;
        }
        match self.plan_road(v, flag, 24, homes.as_ref()) {
            Some(road) => {
                self.build_road(v, &road);
                Result::Wait
            }
            None => Result::Done,
        }
    }

    /// Sites whose road has got lost.
    pub(crate) fn connect_lonely_sites(&mut self, v: View) {
        if !self.connect_jobs.is_empty() || !self.build_jobs.is_empty() {
            return;
        }
        for site in v.sites() {
            if !v.state().is_connected(site) {
                self.want_connection(v.flag_place(site));
            }
        }
    }

    /// Thinks of what to build around a warehouse and a military building.
    pub(crate) fn plan_buildings(&mut self, v: View) {
        self.update_wanted(v);
        let (warehouses, military) = (&v.own().warehouses, &v.own().military);
        let place = |id: ObjId| v.state().pos(id);
        if let Some(center) = self.chance.pick(warehouses).map(place) {
            self.update_reach(v, center, 15);
            for typ in PLANTS {
                if self.is_wanted(v, typ) {
                    for &w in warehouses {
                        self.want(typ, place(w));
                    }
                }
            }
            if v.now() > 1500 || v.goods(Good::Boards) > 11 {
                self.want_military(v, center);
            }
        }
        if let Some(building) = self.chance.pick(military) {
            let center = place(building);
            self.update_reach(v, center, 15);
            for typ in &PLANTS[..GATHERERS] {
                if self.is_wanted(v, *typ) {
                    for &m in military {
                        self.want(*typ, place(m));
                    }
                }
            }
            self.want_military(v, center);
            self.tear_down_useless(v, building);
        }
        self.plan_what_others_want(v);
    }

    /// Buildings that it would not think of itself.
    fn plan_what_others_want(&mut self, v: View) {
        for (typ, count) in self.steer.buildings.clone() {
            let there = self.counts.all(typ) + self.ordered(typ);
            if PLANTS.contains(&typ) || there >= count.min(v.finished(typ) + 2) {
                continue;
            }
            let homes: Vec<ObjId> = v.warehouses().chain(v.military()).collect();
            if let Some(home) = self.chance.pick(&homes) {
                self.want(typ, v.state().pos(home));
            }
        }
    }

    /// Finds out which orders have been carried out.
    pub(crate) fn look_at_orders(&mut self, v: View) {
        let now = v.now();
        let mut roads = Vec::new();
        self.underway.retain(|u| {
            let late = now.wrapping_sub(u.since) > PATIENCE;
            let done = match u.what {
                Awaited::Site(typ) => v.own_building(u.at) == Some(typ),
                Awaited::Flag => v.own_flag(u.at).is_some(),
                Awaited::Gone => v.own_flag(u.at).is_none() && v.own_building(u.at).is_none(),
                Awaited::Road(dir) => {
                    let flag = v.own_flag(u.at);
                    let there = flag.is_some_and(|f| v.state().node(f).routes[dir as usize].is_some());
                    if there || late {
                        roads.push((u.at, dir, there));
                    }
                    there
                }
            };
            !done && !late
        });
        for (from, dir, there) in roads {
            if there {
                self.set_flags_along(v, from, dir);
            } else {
                self.road_failed(v, from);
            }
        }
    }
}

/// The military buildings that the match allows, the smallest first.
pub fn military_kinds(v: View) -> impl DoubleEndedIterator<Item = BuildingType> {
    MILITARY.into_iter().filter(move |&b| v.is_allowed(b))
}

/// Roads lead from flag to flag, but not over those of military buildings, whose own road may
/// be given up some day.
fn is_through_road(v: View, flag: Pt) -> bool {
    !v.behind_flag(flag).is_some_and(|b| b.is_military())
}

/// The usual [`Style::military`](super::Style::military): small ones in the hinterland, large
/// ones where an enemy is near, and one large one for promotions.
pub fn military(mind: &mut Mind, v: View, around: Pt) -> Option<BuildingType> {
    let smallest = military_kinds(v).next()?;
    let largest = military_kinds(v).next_back()?;
    let mut typ = smallest;
    let quarry = mind.counts.all(B::Quarry) > 0;
    let few_soldiers = v.people(Job::Private) < 15;
    if (few_soldiers || mind.chance.one_in(3)) && (v.goods(Good::Stones) > 6 || quarry) && v.is_allowed(B::Guardhouse) {
        typ = B::Guardhouse;
    }
    let from_sea = v.state().settings.options.sea_attack != SeaAttack::Off
        && mind.is_harbor_place_near(v, around, 19, false);
    if from_sea && !mind.chance.one_in(10) {
        return Some(if v.is_allowed(B::Watchtower) { B::Watchtower } else { largest });
    }
    if matches!(largest, B::Watchtower | B::Fortress)
        && mind.find_upgrade(v).is_none()
        && mind.counts.sites[largest] < 1
        && (v.goods(Good::Stones) > 20 || quarry)
        && !mind.chance.one_in(10)
    {
        return Some(largest);
    }
    if !v.is_enemy_near(around, 34) {
        return Some(typ);
    }
    let catapult_fits = |mind: &Mind| {
        const APART: u32 = 16;
        let home = v.warehouses().next().map_or(0, |w| v.distance(around, v.state().pos(w)));
        mind.is_wanted(v, B::Catapult) && home >= APART && !v.own_near(B::Catapult, around, APART - 1)
    };
    if mind.chance.one_in(8) && catapult_fits(mind) {
        return Some(B::Catapult);
    }
    // Now and then a small one, for there may be no room for others in this direction.
    if mind.chance.one_in(10) {
        return Some(if v.is_allowed(B::Guardhouse) { B::Guardhouse } else { smallest });
    }
    Some(if v.is_allowed(B::Watchtower) && mind.chance.one_in(2) { B::Watchtower } else { largest })
}

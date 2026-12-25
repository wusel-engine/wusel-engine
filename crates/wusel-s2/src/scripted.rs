// SPDX-License-Identifier: GPL-3.0-or-later

//! What the script of a map or a mode can do to a match. Players count from 0, as everywhere in these rules. People
//! are no single persons here: whoever is new waits in a storehouse until somebody needs him.

use crate::arena::ObjId;
use crate::buildings::What;
use crate::data::{BuildingType, Good, Job, Quality, RANKS, SOLDIERS};
use crate::geometry::{Dir, Pt};
use crate::object::{Blocking, Kind};
use crate::pacts::PactKind;
use crate::{Players, State};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// A part of the map that a player sees for a while without anybody there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lookout {
    pub player: u8,
    pub at: Pt,
    pub radius: u16,
    /// The last frame; `None`: for ever.
    pub until: Option<u32>,
}

/// The nodes of the land by the part one can walk around in, 0: nobody can stand there. Whatever stands in the
/// way may be gone one day; only the land and its rocks count, which stay as they are.
#[derive(Clone, Default)]
pub(crate) struct Parts(OnceLock<Vec<u32>>);

impl State {
    fn plays(&self, player: u8) -> bool {
        self.players.get(usize::from(player)).is_some_and(|p| p.is_used() && !p.defeated) && !self.is_guest(player)
    }

    /// The storehouse next to a place, or the first one.
    fn script_store(&self, player: u8, near: Option<Pt>) -> Option<ObjId> {
        let all = &self.players.get(usize::from(player)).filter(|_| self.plays(player))?.warehouses;
        match near {
            Some(p) => all.iter().copied().min_by_key(|&id| self.world.size().distance(self.pos(id), p)),
            None => all.first().copied(),
        }
    }

    /// Answers how many found room.
    pub fn script_give(&mut self, player: u8, good: Good, amount: u32, near: Option<Pt>) -> u32 {
        let Some(place) = self.script_store(player, near) else { return 0 };
        self.add_to_stock(place, &[(good, amount)], &[]);
        amount
    }

    /// Out of the storehouses. Answers how many it were.
    pub fn script_take(&mut self, player: u8, good: Good, most: u32) -> u32 {
        if !self.plays(player) {
            return 0;
        }
        let mut left = most;
        for id in self.players[usize::from(player)].warehouses.clone() {
            let some = self.warehouse(id).goods(good.counted()).min(left);
            if some > 0 {
                self.warehouse_mut(id).change_goods(good, -(some as i32));
                self.player_mut(player).change_goods(good, -(some as i32));
                left -= some;
            }
        }
        most - left
    }

    pub fn script_people(&mut self, player: u8, job: Job, count: u32, near: Option<Pt>) -> u32 {
        let Some(place) = self.script_store(player, near) else { return 0 };
        self.add_to_stock(place, &[], &[(job, count)]);
        count
    }

    /// One more soldier in a building that holds land: at once, not on the way. `false`: it is full.
    pub fn script_man(&mut self, id: ObjId, rank: usize) -> bool {
        let Some(Kind::Building(building)) = self.obj(id).map(|o| &o.kind) else { return false };
        let (player, typ, job) = (building.node.player, building.typ, SOLDIERS[rank.min(RANKS - 1)]);
        if !self.plays(player) {
            return false;
        }
        if typ.is_warehouse() {
            self.add_to_stock(id, &[], &[(job, 1)]);
            return true;
        }
        if !typ.is_military() || self.military(id).capturing || self.all_soldiers(id).count() as u32 >= self.max_troops(id) {
            return false;
        }
        self.guest_moves_in(id, job);
        true
    }

    /// The nearest place for a building, at most so many steps away: on the player's own land; one that holds land
    /// also where there is no owner.
    fn script_place(&self, player: u8, typ: BuildingType, at: Pt, ring: u32) -> Option<Pt> {
        let (size, needs) = (self.world.size(), self.needs(player, typ));
        let nobodys = |p: Pt| self.world.owner(p) == 0 && Dir::ALL.iter().all(|&d| self.world.owner(self.world.next(p, d)) == 0);
        std::iter::once(at).chain(size.around(at, ring)).find(|&p| {
            let land = &self.world;
            if land.owner(p) == player + 1 {
                return self.quality(p, player).fits(needs);
            }
            typ.holds_land() && nobodys(p) && land.quality[land.index(p)].fits(needs)
        })
    }

    /// `finished`: it stands there at once, and a building that holds land has a soldier inside.
    pub fn script_building(&mut self, player: u8, typ: BuildingType, at: Pt, ring: u32, finished: bool) -> Option<ObjId> {
        if !self.plays(player) || typ == BuildingType::Unused || self.needs(player, typ) == Quality::Nothing {
            return None;
        }
        let p = self.script_place(player, typ, at, ring)?;
        // (nobody can build on land that is not his)
        if !finished && self.world.owner(p) != player + 1 {
            return None;
        }
        self.destroy_at(p);
        let id = if finished {
            let nation = self.player(player).nation;
            self.new_building(typ, p, player, nation)
        } else {
            self.new_site(typ, p, player)
        };
        self.update_quality_around(p);
        self.note(crate::notes::Note::NodeChanged { at: p });
        if finished {
            self.note(crate::notes::Note::BuildingFinished { player, at: p, building: typ });
            if typ.is_military() {
                self.guest_moves_in(id, SOLDIERS[0]);
            }
        } else {
            self.note(crate::notes::Note::SitePlaced { player, at: p, building: typ });
        }
        Some(id)
    }

    /// A workshop stands still, or goes on.
    pub fn script_stop(&mut self, id: ObjId, on: bool) {
        if self.is_stopped(id).is_some() {
            self.set_production(id, !on);
        }
    }

    /// `None`: nobody works there, so it cannot stand still.
    pub fn is_stopped(&self, id: ObjId) -> Option<bool> {
        match &self.obj(id)?.kind {
            Kind::Building(b) => if let What::Usual(u) = &b.what { Some(u.stopped) } else { None },
            _ => None,
        }
    }

    /// It burns down.
    pub fn script_remove_building(&mut self, id: ObjId) {
        if self.is_house(id) {
            let at = self.pos(id);
            self.and_who_is_out(|s| s.destroy_at(at));
            self.update_quality_around(at);
        }
    }

    /// If somebody is out by this, that may decide the match. (Within a step the step itself looks.)
    fn and_who_is_out(&mut self, act: impl FnOnce(&mut Self)) {
        let playing = |s: &Self| s.players.iter().filter(|p| !p.defeated).count();
        let before = playing(self);
        act(self);
        if playing(self) < before {
            self.check_objective();
        }
    }

    pub(crate) fn is_house(&self, id: ObjId) -> bool {
        self.obj(id).is_some_and(|o| matches!(o.kind, Kind::Building(_) | Kind::Site(_)))
    }

    /// A military building and all in it belong to somebody else.
    pub fn script_give_tower(&mut self, id: ObjId, heir: u8) -> bool {
        let is_one = matches!(self.obj(id).map(|o| &o.kind), Some(Kind::Building(b)) if b.typ.is_military());
        if !is_one || !self.plays(heir) || self.military(id).never_occupied || self.military(id).capturing {
            return false;
        }
        // (somebody stands in the door and fights)
        if self.building(id).garrison.defender.is_some() {
            return false;
        }
        let owner = self.node(id).player;
        if owner == heir {
            return true;
        }
        let mut troops = Vec::new();
        for soldier in std::mem::take(&mut self.military_mut(id).troops) {
            troops.push(SOLDIERS[self.soldier_rank(soldier)]);
            self.figure_leaves_stock(soldier);
            self.destroy(soldier);
        }
        self.and_who_is_out(|s| s.capture(id, heir));
        if troops.is_empty() {
            troops.push(SOLDIERS[0]);
        }
        troops.into_iter().for_each(|job| self.guest_moves_in(id, job));
        self.note(crate::notes::Note::NodeChanged { at: self.pos(id) });
        true
    }

    /// Nobody can attack anybody from now on, or as usual again.
    pub fn script_peace(&mut self, on: bool) {
        self.settings.options.peace = if on { u16::MAX } else { 0 };
    }

    /// Two players cannot attack each other from now on, or can again.
    pub fn script_treaty(&mut self, a: u8, b: u8, on: bool) {
        if a != b && self.plays(a) && self.plays(b) {
            self.set_pact(PactKind::NonAggression, a, b, on);
        }
    }

    /// These players win and lose together.
    pub fn script_allies(&mut self, a: u8, b: u8) {
        if a != b && a.max(b) < self.players.len() as u8 {
            PactKind::ALL.into_iter().for_each(|kind| self.set_pact(kind, a, b, true));
        }
    }

    /// Shows a part of the map for so many frames.
    pub fn script_reveal(&mut self, player: u8, at: Pt, radius: u16, frames: Option<u32>) {
        if usize::from(player) < self.players.len() {
            let until = frames.map(|n| self.now().saturating_add(n));
            self.lookouts.retain(|l| (l.player, l.at, l.radius) != (player, at, radius));
            self.lookouts.push(Lookout { player, at, radius, until });
            for p in self.circle(at, radius.into()) {
                self.make_visible(p, player);
            }
        }
    }

    /// Every place that is so near, once: a large circle would meet itself on the other side.
    pub fn circle(&self, at: Pt, radius: u32) -> Vec<Pt> {
        let size = self.world.size();
        if radius * 2 < u32::from(size.w.min(size.h)) {
            std::iter::once(at).chain(size.around(at, radius)).collect()
        } else {
            size.points().filter(|&p| size.distance(p, at) <= radius).collect()
        }
    }

    /// Ends what has been shown long enough.
    pub(crate) fn lookouts_step(&mut self) {
        let now = self.now();
        let is_over = |l: &Lookout| l.until.is_some_and(|until| until < now);
        if self.lookouts.iter().any(is_over) {
            let over: Vec<Lookout> = self.lookouts.iter().copied().filter(is_over).collect();
            self.lookouts.retain(|l| !is_over(l));
            for l in over {
                for p in self.circle(l.at, l.radius.into()) {
                    self.recalc_visibility(p, l.player, None);
                }
            }
        }
    }

    /// The player is out, whatever he has.
    pub fn script_lose(&mut self, player: u8) {
        if self.plays(player) {
            self.and_who_is_out(|s| s.defeat(player));
        }
    }

    /// The rules decide nothing any more, or as usual again.
    pub fn set_usual_end(&mut self, on: bool) {
        self.script_decides = !on;
    }

    /// Nobody forbids these from now on, or everybody does.
    pub fn script_forbid(&mut self, player: u8, buildings: &[BuildingType], on: bool) {
        let Some(own) = self.players.get_mut(usize::from(player)) else { return };
        own.forbidden.retain(|b| !buildings.contains(b));
        if on {
            own.forbidden.extend(buildings);
        }
    }

    /// Nobody becomes a soldier from now on, or as usual again. Those who are there stay.
    pub fn script_forbid_soldiers(&mut self, player: u8, on: bool) {
        if !self.plays(player) {
            return;
        }
        self.player_mut(player).no_recruits = on;
        for id in self.player(player).warehouses.clone() {
            if on { self.stop_recruiting_if_needed(id) } else { self.try_recruiting(id) }
        }
    }

    /// Has the player anything that keeps him in the match?
    pub fn holds_on(&self, player: u8) -> bool {
        self.players.get(usize::from(player)).is_some_and(|p| !p.military.is_empty() || !p.warehouses.is_empty())
    }

    /// Whether people could walk from one place to the other if nothing were built between them.
    pub fn connects(&self, from: Pt, to: Pt) -> bool {
        let parts = self.parts.0.get_or_init(|| self.parts_of_the_land());
        let part = |p: Pt| if self.world.size().contains(p) { parts[self.world.index(p)] } else { 0 };
        part(from) != 0 && part(from) == part(to)
    }

    fn parts_of_the_land(&self) -> Vec<u32> {
        let size = self.world.size();
        let is_rock = |p: Pt| {
            let object = self.object_at(p).and_then(|id| self.obj(id));
            object.is_some_and(|o| matches!(&o.kind, Kind::Decoration(d) if d.blocking() != Blocking::None))
        };
        let mut parts = vec![0; size.count()];
        let (mut last, mut open) = (0, Vec::new());
        for start in size.points() {
            if parts[size.index(start)] != 0 || !self.world.reachable(start) || is_rock(start) {
                continue;
            }
            last += 1;
            parts[size.index(start)] = last;
            open.push(start);
            while let Some(p) = open.pop() {
                for dir in Dir::ALL {
                    let q = size.neighbour(p, dir);
                    let free = parts[size.index(q)] == 0 && self.world.reachable(q) && !is_rock(q);
                    if free && self.world.step_possible(p, dir) {
                        parts[size.index(q)] = last;
                        open.push(q);
                    }
                }
            }
        }
        parts
    }

    /// Everybody of a trade, wherever he is, or only those within some steps of a place.
    pub fn count_people(&self, player: u8, job: Job, near: Option<(Pt, u32)>) -> u32 {
        let Some(own) = self.players.get(usize::from(player)) else { return 0 };
        let Some((at, radius)) = near else { return own.stock.people[job] };
        let here = |p: Pt| self.world.size().distance(p, at) <= radius;
        let stored: u32 = own.warehouses.iter().filter(|&&id| here(self.pos(id))).map(|&id| self.warehouse(id).people(job)).sum();
        let is_there = |id: ObjId, o: &crate::object::Object| match &o.kind {
            Kind::Figure(f) => f.player == player && f.job == job && here(self.pos(id)),
            _ => false,
        };
        stored + self.objects().filter(|(id, o)| is_there(*id, o)).count() as u32
    }

    /// Goods in the storehouses, all or those within some steps of a place.
    pub fn count_goods(&self, player: u8, good: Good, near: Option<(Pt, u32)>) -> u32 {
        let Some(own) = self.players.get(usize::from(player)) else { return 0 };
        let here = |id: &&ObjId| near.is_none_or(|(at, radius)| self.world.size().distance(self.pos(**id), at) <= radius);
        own.warehouses.iter().filter(here).map(|&id| self.warehouse(id).goods(good.counted())).sum()
    }

    /// Who is attacking this building.
    pub fn attackers_of(&self, id: ObjId) -> Players {
        match self.obj(id).map(|o| &o.kind) {
            Some(Kind::Building(b)) => b.garrison.attackers.iter().map(|&a| self.fig(a).player).collect(),
            _ => Players::new(),
        }
    }
}

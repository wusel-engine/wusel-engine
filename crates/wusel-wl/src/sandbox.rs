// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody puts into a match in which they only try things (`wusel_match::sandbox`): houses,
//! people, wares and land by hand, while the match runs. The scripts of maps can do the same, and
//! it goes by their rules. Players count from 1, as everywhere in these rules.

use crate::arena::Id;
use crate::building::{Former, Use};
use crate::ground::{Dir, Kind, Pt};
use crate::state::{Note, State, What};
use wusel_formats_wl::model::{BuildingId, BuildingKind, Item, WareId, WorkerId, WorkerKind};

/// As far as land changes hands at once, at most.
const FAR: u32 = 30;
/// Of people and wares at once, at most.
pub const MOST: u16 = 100;

impl State {
    fn may_get(&self, player: u8) -> bool {
        player > 0 && usize::from(player) < self.players.len() && !self.defeated(player)
    }

    /// Is there room for such a house, on the player's land or on nobody's?
    pub fn house_can_be_put(&mut self, player: u8, kind: BuildingId, at: Pt) -> bool {
        if !self.may_get(player) || kind.index() >= self.data.buildings.len() || !self.ground.size.contains(at) {
            return false;
        }
        if !self.tribe(player).buildings.iter().any(|b| b.0 == kind) {
            return false;
        }
        // (as if nobody's land around were the player's already)
        let yard = self.yard(player, at);
        for &p in &yard {
            self.ground[p].owner = player;
        }
        self.ground.recalc(at, 4);
        let fits = self.fits_there(player, self.first_of(kind).0, at);
        for &p in &yard {
            self.ground[p].owner = 0;
        }
        self.ground.recalc(at, 4);
        fits
    }

    /// Nobody's land that the house needs, and its flag.
    fn yard(&self, player: u8, at: Pt) -> Vec<Pt> {
        let door = self.ground.next(at, Dir::SE);
        let all = self.ground.region(at, 2).chain(self.ground.region(door, 1));
        let foreign = |p: Pt| self.ground[p].owner != 0 && self.ground[p].owner != player;
        let mut yard: Vec<Pt> = all.filter(|&p| self.ground[p].owner == 0).collect();
        yard.sort_by_key(|p| self.ground.size.index(*p));
        yard.dedup();
        if foreign(at) || foreign(door) { Vec::new() } else { yard }
    }

    /// The house that a site begins with, and how often it is enhanced then.
    fn first_of(&self, kind: BuildingId) -> (BuildingId, usize) {
        if self.data.buildings[kind.index()].buildcost.is_some() {
            return (kind, 0);
        }
        let houses: Vec<BuildingId> =
            self.chain_of(kind).iter().filter_map(|f| if let Former::Building(b) = f { Some(*b) } else { None }).collect();
        (houses.first().copied().unwrap_or(kind), houses.len().saturating_sub(1))
    }

    /// A house of the player, finished or only its site; a soldier moves into one for soldiers.
    /// False: there is no room for it.
    pub fn put_house(&mut self, player: u8, kind: BuildingId, at: Pt, site: bool) -> bool {
        if !self.house_can_be_put(player, kind, at) {
            return false;
        }
        for p in self.yard(player, at) {
            self.ground[p].owner = player;
        }
        self.ground.recalc(at, 4);
        self.note(Note::Land { at, radius: 4 });
        if site {
            let (first, steps) = self.first_of(kind);
            let id = self.create_building(player, at, first, true, Vec::new());
            for _ in 0..steps {
                self.enhance_site(id);
            }
            return true;
        }
        let former = self.chain_of(kind);
        let id = self.force_building(player, at, former);
        if matches!(self.data.buildings[kind.index()].kind, BuildingKind::MilitarySite(_)) {
            self.station(id, 1);
        }
        true
    }

    /// New soldiers who are inside at once, as many as there is room for. How many.
    fn station(&mut self, id: Id, count: u16) -> u16 {
        let owner = self.owner(id);
        let (kind, at) = (self.tribe(owner).soldier, self.building(id).at);
        let Some((_, most)) = self.soldier_capacity(id) else { return 0 };
        let mut done = 0;
        while done < count && (self.soldiers_at(id, false).len() as u32) < most {
            let soldier = self.create_worker(owner, kind, at, Some(id));
            self.soldier_came(id, soldier);
            done += 1;
        }
        done
    }

    /// The warehouse of the player at the place, or the closest one.
    fn store_near(&self, player: u8, at: Pt) -> Option<Id> {
        let all = self.things().filter(|(id, t)| t.owner == player && self.is_warehouse(*id)).map(|(id, _)| id);
        all.min_by_key(|&id| (self.ground.distance(self.building(id).at, at), id))
    }

    /// The own house at the place.
    fn own_house(&self, player: u8, at: Pt) -> Option<Id> {
        let (id, _) = self.standing(at).filter(|(id, kind)| *kind == Kind::Building && self.owner(*id) == player)?;
        Some(id)
    }

    /// Soldiers come into the own house for soldiers at the place, everybody else and who finds no
    /// room there into the closest warehouse.
    pub fn put_people(&mut self, player: u8, kind: WorkerId, at: Pt, count: u16) -> bool {
        if !self.may_get(player) || !self.ground.size.contains(at) || kind.index() >= self.data.workers.len() {
            return false;
        }
        let what = self.data.workers[kind.index()].kind;
        if matches!(what, WorkerKind::Ferry) || !self.tribe(player).workers.iter().flatten().any(|w| w.worker == kind) {
            return false;
        }
        let mut left = count.min(MOST);
        if what == WorkerKind::Soldier
            && let Some(id) = self.own_house(player, at)
            && matches!(self.building(id).part, Use::Military(_) | Use::Training(..))
        {
            left -= self.station(id, left);
        }
        if left > 0 {
            let Some(store) = self.store_near(player, at) else { return left < count };
            self.stock_add(store, Item::Worker(kind), left.into());
        }
        true
    }

    /// Into the closest warehouse.
    pub fn put_goods(&mut self, player: u8, ware: WareId, at: Pt, count: u16) -> bool {
        if !self.may_get(player) || !self.ground.size.contains(at) || !self.tribe(player).wares.iter().flatten().any(|w| w.ware == ware) {
            return false;
        }
        let Some(store) = self.store_near(player, at) else { return false };
        self.stock_add(store, Item::Ware(ware), count.min(MOST).into());
        true
    }

    /// The land around belongs to the player from now on, except what soldiers of others hold.
    /// Houses of others on it burn.
    pub fn put_land(&mut self, player: u8, at: Pt, radius: u16) -> bool {
        if !self.may_get(player) || !self.ground.size.contains(at) {
            return false;
        }
        let radius = u32::from(radius).min(FAR);
        let mut changed = false;
        for p in self.ground.region(at, radius) {
            let old = self.ground[p].owner;
            if old == player || old != 0 && self.influence_of(old, p) > 0 {
                continue;
            }
            self.ground[p].owner = player;
            changed = true;
        }
        if changed {
            self.land_changed(player, at, radius);
        }
        changed
    }

    /// Away with what stands there: a house or its site, a flag with its roads, a tree. Nothing is
    /// left of it.
    pub fn take_away(&mut self, at: Pt) -> bool {
        if !self.ground.size.contains(at) {
            return false;
        }
        let Some((id, kind)) = self.standing(at) else { return false };
        if kind == Kind::Dock {
            return false;
        }
        if let Some(What::Flag(flag)) = self.thing(id).map(|t| &t.what)
            && let Some(house) = flag.building
        {
            self.remove(house);
        }
        self.remove(id);
        true
    }
}

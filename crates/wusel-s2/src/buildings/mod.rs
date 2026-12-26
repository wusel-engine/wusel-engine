// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Building sites and buildings.
//!
//! [`BuildingType`] and its table ([`BuildingType::info`]) say what a building costs, who
//! works there and which goods go in and out. How it behaves depends on its class, which is
//! the variant of [`What`]:
//!
//! | Variant | Buildings | File |
//! |---|---|---|
//! | [`What::Warehouse`] | headquarters, storehouse, harbour | [`warehouse`]; [`harbor`] |
//! | [`What::Usual`] | everything with one worker | [`usual`]; the work itself in [`figures::work`](crate::figures::work) |
//! | [`What::Military`] | barracks to fortress | [`military`]; under attack, with headquarters and harbours: [`siege`] |
//!
//! The functions that ask for the variant are at the end of this file.

pub mod burned;
pub mod garrison;
pub mod harbor;
pub mod military;
pub mod siege;
pub mod site;
pub mod usual;
pub mod warehouse;

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good, Job, Nation, Quality};
use crate::geometry::{Dir, Pt};
use crate::notes::{Message, Note};
use crate::object::{Blocking, Kind, Object, RoadNode};
use crate::roads::RoadKind;
use crate::wares::WareState;
use crate::world::RoadLook;
pub use burned::BurnedWarehouse;
pub use garrison::Garrison;
pub use military::Military;
use serde::{Deserialize, Serialize};
pub use site::Site;
pub use usual::Usual;
pub use warehouse::Warehouse;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum What {
    Warehouse(Box<Warehouse>),
    Usual(Usual),
    Military(Military),
}

impl What {
    pub fn is_warehouse(&self) -> bool {
        matches!(self, Self::Warehouse(_))
    }
}

/// A finished building.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Building {
    pub node: RoadNode,
    pub typ: BuildingType,
    /// Whose style it is built in; captured buildings keep it.
    pub nation: Nation,
    /// How many people keep the door open, see [`Building::door_is_open`].
    pub(crate) door: i32,
    /// Those about to leave and, with warehouses and military buildings, the soldiers.
    pub garrison: Garrison,
    pub what: What,
    /// Holds land since this frame.
    pub(crate) holds_since: u32,
}

/// The nodes a large building covers besides its own.
pub(crate) const WINGS: [Dir; 3] = [Dir::W, Dir::NW, Dir::NE];

impl BuildingType {
    fn is_large(self) -> bool {
        matches!(self.info().needs, Quality::Castle | Quality::Harbor)
    }
}

impl Building {
    pub fn door_is_open(&self) -> bool {
        self.door > 0
    }

    /// A military building nobody has moved into yet. It holds no land.
    pub fn never_occupied(&self) -> bool {
        matches!(&self.what, What::Military(military) if military.never_occupied)
    }

    pub fn near_border(&self) -> bool {
        matches!(&self.what, What::Military(military) if military.is_near_border())
    }

    pub fn holds_land(&self) -> bool {
        let landless = matches!(&self.what, What::Warehouse(warehouse) if warehouse.harbor.landless);
        self.typ.holds_land() && !self.never_occupied() && !landless
    }

    /// Somebody works here and has arrived.
    pub fn has_worker(&self) -> bool {
        matches!(&self.what, What::Usual(usual) if usual.occupied)
    }
}

impl State {
    pub fn flag_place(&self, building: ObjId) -> Pt {
        self.world.next(self.pos(building), Dir::SE)
    }

    /// The flag in front of a building or site.
    #[track_caller]
    pub fn flag_of(&self, building: ObjId) -> ObjId {
        match self.flag_at(self.flag_place(building)) {
            Some(flag) => flag,
            None => panic!("building {building:?} has no flag"),
        }
    }

    /// Does a road lead to the building? Harbours can be reached by ship.
    pub fn is_connected(&self, building: ObjId) -> bool {
        if self.building_type(building) == BuildingType::HarborBuilding {
            return true;
        }
        let Some(flag) = self.flag_at(self.flag_place(building)) else { return false };
        let routes = self.node(flag).routes;
        Dir::ALL.iter().any(|&d| d != Dir::NW && routes[d as usize].is_some())
    }

    /// The type of a building or of what a site will be.
    #[track_caller]
    pub fn building_type(&self, id: ObjId) -> BuildingType {
        match &self.get(id).kind {
            Kind::Building(building) => building.typ,
            Kind::Site(site) => site.typ,
            _ => panic!("{id:?} is neither a building nor a site"),
        }
    }

    /// Flag, short road and wings of a new site or building, which is on the map already.
    fn connect_building(&mut self, id: ObjId, typ: BuildingType) {
        let (pos, player) = (self.pos(id), self.node(id).player);
        let flag_place = self.world.next(pos, Dir::SE);
        let flag = match self.flag_at(flag_place) {
            Some(flag) => flag,
            None => {
                self.destroy_at(flag_place);
                self.new_flag(flag_place, player)
            }
        };
        let road = self.node(flag).routes[Dir::NW as usize];
        match road {
            Some(road) if self.world.road(pos, Dir::SE) != RoadLook::None => {
                self.node_mut(id).routes[Dir::SE as usize] = Some(road);
                self.road_mut(road).ends[1] = id;
            }
            _ => {
                self.world.set_road(pos, Dir::SE, RoadLook::Normal);
                self.new_road(RoadKind::Normal, [flag, id], vec![Dir::NW]);
            }
        }
        if typ.is_large() && !self.is_guest(player) {
            for dir in WINGS {
                let p = self.world.next(pos, dir);
                let stays = |what: &Object| match what.kind {
                    Kind::Tree(_) if typ == BuildingType::Headquarters => true,
                    _ => what.blocking() == Blocking::Single,
                };
                if self.object_at(p).is_some_and(|there| stays(self.get(there))) {
                    continue;
                }
                self.destroy_at(p);
                self.place(p, Kind::Extension(id));
            }
        }
    }

    /// Puts up a finished building on an empty node.
    pub(crate) fn new_building(&mut self, typ: BuildingType, p: Pt, player: u8, nation: Nation) -> ObjId {
        self.put_building(typ, p, player, nation, false)
    }

    /// `landless`: a harbour that holds no land.
    pub(crate) fn put_building(&mut self, typ: BuildingType, p: Pt, player: u8, nation: Nation, landless: bool) -> ObjId {
        let what = match typ.class() {
            crate::data::Class::Warehouse => {
                let mut warehouse = Warehouse::new(self.is_first(player));
                warehouse.harbor.landless = landless;
                What::Warehouse(Box::new(warehouse))
            }
            crate::data::Class::Usual => What::Usual(Usual::default()),
            crate::data::Class::Military => What::Military(Military::default()),
        };
        let building = Building {
            node: RoadNode::new(player),
            typ,
            nation,
            door: 0,
            garrison: Garrison::default(),
            what,
            holds_since: self.events.now(),
        };
        let id = self.place(p, Kind::Building(Box::new(building)));
        self.connect_building(id, typ);
        match typ.class() {
            crate::data::Class::Warehouse => self.warehouse_built(id),
            crate::data::Class::Usual => self.usual_built(id),
            crate::data::Class::Military => self.military_built(id),
        }
        self.register_building(id);
        self.note(Note::NodeChanged { at: p });
        id
    }

    /// The builder has done the last stroke: the site becomes a building.
    pub(crate) fn site_finished(&mut self, site: ObjId, builder: ObjId) {
        let (typ, nation, p) = (self.site(site).typ, self.site(site).nation, self.pos(site));
        let player = self.node(site).player;
        self.unregister_site(site);
        // Only colonies hold land.
        let landless = typ == BuildingType::HarborBuilding && !self.harbor_sites_from_sea.contains(&site);
        self.harbor_sites_from_sea.retain(|&s| s != site);
        self.unplace(site);
        self.objects.remove(site);
        let building = self.put_building(typ, p, player, nation, landless);
        self.note(Note::BuildingFinished { player, at: p, building: typ });
        if typ.is_warehouse() {
            self.message(player, Message::BuildingFinished(typ), Some(p));
            self.world.remove_figure(p, builder);
            self.warehouse_takes_figure(building, builder, true);
            self.find_carrier_for_all_roads(player);
            self.find_people_for_jobs(player, Some(Job::Helper));
            self.find_goals_for_lost_wares(player);
        } else {
            self.leaves_site(builder, building);
            if crate::economy::MAKES_BOARDS.contains(&typ)
                && self.player(player).emergency
                && !self.saves_material(player)
            {
                self.find_material_for_sites(player);
            }
        }
    }

    /// Called by [`State::destroy`].
    pub(crate) fn end_building(&mut self, id: ObjId) {
        let (typ, player, p) = (self.building(id).typ, self.node(id).player, self.pos(id));
        self.unplace(id);
        let guest = self.is_guest(player);
        if !guest {
            self.start_fire(p, !matches!(self.needs(player, typ), Quality::Hut | Quality::Mine));
        }
        self.unregister_building(id, player);
        match self.building(id).what {
            What::Warehouse(_) => self.end_warehouse(id),
            What::Usual(_) => self.end_usual(id),
            What::Military(_) => self.end_military(id),
        }
        self.disconnect_building(id, typ);
        if !guest {
            self.refund_building(id);
        }
    }

    fn disconnect_building(&mut self, id: ObjId, typ: BuildingType) {
        self.destroy_all_roads(id);
        let (player, at) = (self.node(id).player, self.pos(id));
        self.note(Note::BuildingDestroyed { player, at, building: typ });
        self.note(Note::NodeChanged { at });
        if typ.is_large() {
            for dir in WINGS {
                let p = self.world.next(self.pos(id), dir);
                if let Some(there) = self.object_at(p)
                    && matches!(self.get(there).kind, Kind::Extension(of) if of == id)
                {
                    self.destroy_at(p);
                }
            }
        }
    }

    /// Option: some of the material comes back.
    fn refund_building(&mut self, id: ObjId) {
        let options = &self.settings.options;
        let player = self.node(id).player;
        let quarters = match options.refund_quarters {
            0 if options.refund_in_emergency && self.saves_material(player) => 2,
            quarters => u32::from(quarters),
        };
        let mut left = [
            (Good::Boards, u32::from(self.house(id).boards) * quarters / 4),
            (Good::Stones, u32::from(self.house(id).stones) * quarters / 4),
        ];
        let Some(flag) = self.flag_at(self.flag_place(id)) else { return };
        let mut turn = 0;
        while self.flag_has_space(flag) && left.iter().any(|&(_, count)| count > 0) {
            let (good, count) = &mut left[turn];
            if *count > 0 {
                *count -= 1;
                let good = *good;
                let ware = self.new_ware(good, None, flag);
                self.ware_waits_at_flag(ware, flag);
                self.player_mut(player).change_goods(good, 1);
                let goal = self.find_client_for_ware(ware);
                self.set_ware_goal(ware, goal);
                self.recalc_ware_route(ware);
                self.add_ware_to_flag(flag, ware);
            }
            turn = 1 - turn;
        }
    }

    /// Goods that were ordered are not needed any more.
    pub(crate) fn ware_not_needed(&mut self, ware: ObjId) {
        if self.ware(ware).state == WareState::InWarehouse {
            self.cancel_ware(ware);
        } else {
            self.ware_goal_destroyed(ware);
        }
    }

    // By kind of building

    /// A ware is on its way here.
    pub(crate) fn building_takes_ware(&mut self, building: ObjId, ware: ObjId) {
        match &mut self.get_mut(building).kind {
            Kind::Site(_) => self.site_takes_ware(building, ware),
            Kind::Building(b) => match &mut b.what {
                What::Warehouse(warehouse) => warehouse.coming_wares.push(ware),
                What::Usual(_) => self.usual_takes_ware(building, ware),
                What::Military(_) => self.military_takes_ware(building, ware),
            },
            _ => debug_assert!(false, "a ware for something that is not a building"),
        }
    }

    /// The ware does not come.
    pub(crate) fn building_lost_ware(&mut self, building: ObjId, ware: ObjId) {
        if self.is_harbor(building) {
            self.harbor_loses_ware(building, ware);
        }
        match &mut self.get_mut(building).kind {
            Kind::Site(_) => self.site_lost_ware(building, ware),
            Kind::Building(b) => match &mut b.what {
                What::Warehouse(warehouse) => warehouse.coming_wares.retain(|&w| w != ware),
                What::Usual(_) => self.usual_lost_ware(building, ware),
                What::Military(_) => self.military_lost_ware(building, ware),
            },
            _ => debug_assert!(false, "a ware for something that is not a building"),
        }
    }

    /// The ware is here. It becomes a number and stops being an object.
    pub(crate) fn building_gets_ware(&mut self, building: ObjId, ware: ObjId) {
        if self.is_harbor(building) && self.harbor_gets_ware(building, ware) {
            return;
        }
        match &self.get(building).kind {
            Kind::Site(_) => self.site_gets_ware(building, ware),
            Kind::Building(b) => match &b.what {
                What::Warehouse(_) => self.warehouse_gets_ware(building, ware),
                What::Usual(_) => self.usual_gets_ware(building, ware),
                What::Military(_) => self.military_gets_ware(building, ware),
            },
            _ => debug_assert!(false, "a ware was carried into something that is not a building"),
        }
        self.destroy(ware);
    }

    /// Somebody is on his way to work here.
    pub(crate) fn building_gets_worker(&mut self, building: ObjId, figure: ObjId) {
        match &mut self.get_mut(building).kind {
            Kind::Site(site) => site.worker = Some(figure),
            Kind::Building(b) => match &mut b.what {
                What::Warehouse(warehouse) => warehouse.coming_people.push(figure),
                What::Usual(_) => self.usual_gets_worker(building, figure),
                What::Military(_) => self.military_gets_worker(building, figure),
            },
            _ => {}
        }
    }

    /// There is room at the flag again. Returns whether somebody uses it.
    pub(crate) fn free_place_at_flag(&mut self, building: ObjId) -> bool {
        match &self.building(building).what {
            What::Warehouse(_) => self.warehouse_free_place_at_flag(building),
            What::Usual(usual) => usual.worker.is_some_and(|w| self.worker_free_place_at_flag(w)),
            What::Military(_) => false,
        }
    }

    /// How urgently a site or building needs a good, 0 for not at all.
    pub(crate) fn distribution_points(&self, id: ObjId, good: Good) -> u32 {
        match &self.get(id).kind {
            Kind::Site(_) => self.site_distribution_points(id, good),
            Kind::Building(b) => match &b.what {
                What::Warehouse(_) => self.harbor_distribution_points(id, good),
                What::Usual(_) => self.usual_distribution_points(id, good),
                What::Military(_) => 0,
            },
            _ => 0,
        }
    }

    pub(crate) fn building_event(&mut self, id: ObjId, event: u32) {
        match self.building(id).what {
            What::Warehouse(_) => self.warehouse_event(id, event),
            What::Usual(_) => self.usual_event(id, event),
            What::Military(_) => self.military_event(id, event),
        }
    }
}

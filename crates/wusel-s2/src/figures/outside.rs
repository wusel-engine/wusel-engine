// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Those who work out in the land: woodcutter, forester, stonemason, fisher, farmer,
//! winegrower and charburner.
//!
//! After the pause he looks for a node around his house, reserves it, walks there, works and
//! comes back with what he has got. Nodes are found ring by ring; the kind of node that is
//! wanted most (a ripe field before a place for a new one) wins, among equals the dice.

use super::worker::WorkState;
use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Good};
use crate::geometry::{Dir, Pt};
use crate::ground::{Ground, ResourceKind, SurfaceKind};
use crate::nature::{Crop, FieldState, Trace};
use crate::notes::Note;
use crate::object::{Blocking, Kind};
use crate::pile::PileState;
use crate::queries::WorkNear;
use crate::settings::Pace;

/// Longest way to the place of work, and home again.
const FAR: u32 = 20;
const FAR_HOME: u32 = 40;
/// After so many looks in vain at one node each he makes sure that there is something at all.
const LOOK_AROUND: u8 = 32;

// The first game: a sower is faster than a mower, in parts of 397.
const SOWING: u32 = 294;
const MOWING: u32 = 397;
/// So often a fisher casts his rod before he gives up.
const CASTS: u32 = 10;

/// How good a node is for the work, from best to worst.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    First,
    Second,
    Third,
}

impl State {
    /// How far from the house the people of a player work outside.
    pub fn work_radius(&self, player: u8, typ: BuildingType) -> u32 {
        let options = &self.settings.options;
        match typ {
            BuildingType::Forester => u32::from(options.forester_radius),
            // (the choice is made for the second game, whose masons go farther)
            BuildingType::Quarry if self.as_first_original(player) => {
                u32::from(options.stonemason_radius).saturating_sub(2).max(1)
            }
            BuildingType::Quarry => u32::from(options.stonemason_radius),
            BuildingType::Woodcutter => u32::from(options.woodcutter_radius),
            BuildingType::Charburner
            | BuildingType::Farm
            | BuildingType::Vineyard
            | BuildingType::Fishery
            | BuildingType::Hunter
            | BuildingType::Skinner => self.book(player).house(typ).radius,
            _ => 0,
        }
    }

    /// How far a building reaches on the map: its land, its sight, its shots, or the way of its
    /// people to their work. 0 for all that only work inside.
    pub fn reach(&self, player: u8, typ: BuildingType) -> u32 {
        let house = self.book(player).house(typ);
        match typ {
            BuildingType::LookoutTower => self.numbers.lookout_sight,
            BuildingType::Catapult => self.numbers.catapult_range,
            BuildingType::Well => house.radius,
            _ if typ.is_mine() => house.radius,
            _ if house.territory > 0 => house.territory,
            _ => self.work_radius(player, typ),
        }
    }

    /// Longest way to the place of work; it follows a radius somebody has changed.
    fn far_to_work(&self, building: ObjId) -> u32 {
        FAR.max(self.house(building).radius + FAR / 2)
    }

    pub(super) fn outside_event(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::Pause => match self.find_work(id, building) {
                Some(place) => self.goes_out(id, building, place),
                None => self.pause_again(id, building),
            },
            WorkState::Working => {
                self.outside_finished(id, building);
                self.world.set_reserved(self.pos(id), false);
                self.returns(id, building);
            }
            _ => {}
        }
    }

    pub(super) fn outside_walked(&mut self, id: ObjId, building: ObjId) {
        match self.worker(id).state {
            WorkState::ToWorkplace => self.walk_to_work(id, building),
            WorkState::Return => self.walk_back(id, building, FAR_HOME),
            _ => {}
        }
    }

    fn find_work(&mut self, id: ObjId, building: ObjId) -> Option<Pt> {
        let (typ, player) = (self.building(building).typ, self.node(building).player);
        if self.as_first_original(player) {
            return self.find_work_by_luck(id, building);
        }
        let pos = self.pos(id);
        // One ring more than the first with something in it; the stonemason stops at once.
        let more_rings = u32::from(typ != BuildingType::Quarry);
        let mut found: [Vec<Pt>; 3] = Default::default();
        let mut taken = false;
        let mut rings_found = 0;
        let mut last_ring = 0;
        let far = self.far_to_work(building);
        for (p, ring) in self.world.size().rings(pos, self.work_radius(player, typ)) {
            if last_ring != 0 && ring > last_ring {
                break;
            }
            let Some(class) = self.work_class(typ, player, p, || self.goods_available(building)) else { continue };
            if self.way_on_foot(pos, p, far, false).is_none() {
                continue;
            }
            if self.world.reserved(p) {
                taken = true;
                continue;
            }
            found[class as usize].push(p);
            // The ring is looked at to its end.
            if rings_found != ring {
                if rings_found == 0 && more_rings > 0 {
                    rings_found = ring;
                } else {
                    last_ring = ring;
                }
            }
        }
        if let Some(best) = found.iter().find(|list| !list.is_empty()) {
            return Some(best[self.rng.rand(best.len() as u32) as usize]);
        }
        match typ {
            BuildingType::Fishery => self.building_exhausted(building),
            // Another stonemason is at it: that is not the end.
            BuildingType::Quarry if !taken => self.building_exhausted(building),
            BuildingType::Woodcutter => self.nothing_to_do(building),
            _ => {}
        }
        None
    }

    /// In the first game he looks at one node, wherever it may be, and at another one after the pause. The more there
    /// is to do, the sooner he finds it.
    fn find_work_by_luck(&mut self, id: ObjId, building: ObjId) -> Option<Pt> {
        let (typ, player) = (self.building(building).typ, self.node(building).player);
        let (pos, size) = (self.pos(id), self.world.size());
        let radius = self.work_radius(player, typ).max(1);
        // The farmer leaves the nodes right beside his house alone.
        let skipped = if typ == BuildingType::Farm && radius > 1 { 6 } else { 0 };
        let n = skipped + self.rng.rand(3 * radius * (radius + 1) - skipped);
        let p = size.around(pos, radius).nth(n as usize)?;
        let fits = self.work_class(typ, player, p, || self.goods_available(building)).is_some()
            && !self.world.reserved(p)
            && self.way_on_foot(pos, p, self.far_to_work(building), false).is_some();
        let task = &mut self.worker_mut(id).task;
        task.misses = if fits { 0 } else { task.misses.wrapping_add(1) };
        if fits {
            return Some(p);
        }
        // Now and then it is time to ask whether there is anything at all.
        if task.misses.is_multiple_of(LOOK_AROUND) && self.work_near(typ, player, pos) == WorkNear::default() {
            match typ {
                BuildingType::Fishery | BuildingType::Quarry => self.building_exhausted(building),
                BuildingType::Woodcutter => self.nothing_to_do(building),
                _ => {}
            }
        }
        None
    }

    pub(super) fn nothing_to_do(&mut self, building: ObjId) {
        let (player, at) = (self.node(building).player, self.pos(building));
        self.note(Note::NothingToDo { player, at, building });
    }

    fn goes_out(&mut self, id: ObjId, building: ObjId, place: Pt) {
        self.usual_mut(building).working = true;
        self.usual_stops_idling(building);
        self.pause_begins(id, building);
        self.world.set_reserved(place, true);
        self.start_walking(id, Dir::SE);
        let typ = self.building(building).typ;
        let there = self.object_at(place);
        let harvest = match there.map(|o| &self.get(o).kind) {
            Some(Kind::Field(_)) => true,
            Some(Kind::Pile(pile)) => pile.state != PileState::Wood,
            _ => false,
        };
        let mut load = None;
        if !harvest && matches!(typ, BuildingType::Vineyard | BuildingType::Charburner) {
            self.consume_goods(building);
            if typ == BuildingType::Charburner {
                load = Some(there.map_or(Good::Wood, |pile| self.pile_needs(pile)));
            }
        }
        let worker = self.worker_mut(id);
        worker.state = WorkState::ToWorkplace;
        worker.task.place = Some(place);
        worker.task.harvest = harvest;
        worker.task.load = load;
    }

    fn walk_to_work(&mut self, id: ObjId, building: ObjId) {
        let Some(place) = self.worker(id).task.place else { return };
        let pos = self.pos(id);
        if self.still_work(building, place).is_none() {
            self.gives_up_place(id, building);
        } else if pos == place {
            self.worker_mut(id).state = WorkState::Working;
            let time = self.time_outside(id, building);
            self.set_work_timer(id, time);
            self.outside_started(id, building);
            self.note_work(id);
        } else if let Some(way) = self.way_on_foot(pos, place, self.far_to_work(building), false) {
            self.start_walking(id, way[0]);
        } else {
            self.gives_up_place(id, building);
        }
    }

    /// Frames for the work at the place where he has just come to.
    fn time_outside(&mut self, id: ObjId, building: ObjId) -> u32 {
        let (time, typ) = (self.house(building).time, self.building(building).typ);
        if !self.as_first_original(self.node(building).player) {
            return time;
        }
        match typ {
            BuildingType::Farm if !matches!(self.object_at(self.pos(id)).map(|o| &self.get(o).kind), Some(Kind::Field(_))) => {
                (time * SOWING / MOWING).max(1)
            }
            // He gets his rod ready, and then every cast takes its time.
            BuildingType::Fishery => time * 6 / 7 + time * self.casts_until_a_bite(id),
            _ => time,
        }
    }

    fn gives_up_place(&mut self, id: ObjId, building: ObjId) {
        self.outside_aborted(id);
        self.returns(id, building);
    }

    fn returns(&mut self, id: ObjId, building: ObjId) {
        let worker = self.worker_mut(id);
        worker.state = WorkState::Return;
        worker.task.place = None;
        worker.task.load = None;
        self.walk_back(id, building, FAR_HOME);
    }

    /// The work or the way to it is interrupted.
    pub(super) fn outside_aborted(&mut self, id: ObjId) {
        let worker = self.worker(id);
        let Some(place) = worker.task.place else { return };
        let (working, harvest) = (worker.state == WorkState::Working, worker.task.harvest);
        self.worker_mut(id).task.place = None;
        self.world.set_reserved(place, false);
        if let Some(there) = self.object_at(place).filter(|_| working) {
            match self.get(there).kind {
                Kind::Field(_) if harvest => self.abort_harvest(there),
                Kind::Tree(_) => self.spare_tree(there),
                _ => {}
            }
        }
    }

    // The trades

    /// He is on his way and has everything with him.
    fn still_work(&self, building: ObjId, p: Pt) -> Option<Class> {
        self.work_class(self.building(building).typ, self.node(building).player, p, || true)
    }

    /// What there is to do for a building of this type at a place, whether it stands there
    /// or not. Ways are not looked at, so some of it may be out of reach.
    pub fn work_near(&self, typ: BuildingType, player: u8, at: Pt) -> WorkNear {
        let mut near = WorkNear::default();
        if matches!(typ, BuildingType::Hunter | BuildingType::Skinner) {
            let will_do = if typ == BuildingType::Hunter { Self::can_be_hunted } else { Self::can_be_skinned };
            near.ready = self.animals_near(at, self.work_radius(player, typ), will_do).count() as u32;
        } else if self.work_radius(player, typ) == 0 {
            near.ready = self.mine_yield(typ, at);
        } else {
            for (p, _) in self.world.size().rings(at, self.work_radius(player, typ)) {
                match self.work_class(typ, player, p, || true) {
                    // A forester only plants.
                    Some(Class::First) if typ != BuildingType::Forester => near.ready += 1,
                    Some(_) => near.room += 1,
                    None => {}
                }
            }
        }
        near
    }

    /// Is there work for a worker of this trade on a node, and how much is it wanted?
    /// `has_goods`: does he have what he needs with him? Only asked before he leaves.
    fn work_class(&self, typ: BuildingType, player: u8, p: Pt, has_goods: impl Fn() -> bool) -> Option<Class> {
        let there = self.object_at(p).map(|id| &self.get(id).kind);
        let yes = match typ {
            BuildingType::Woodcutter => matches!(there, Some(Kind::Tree(t)) if t.size == 3 && t.kind != PINEAPPLE),
            BuildingType::Quarry => matches!(there, Some(Kind::Granite(_))),
            BuildingType::Fishery => {
                let fish = |&n: &Pt| self.world.land.resource(n).has(ResourceKind::Fish);
                self.world.size().neighbours(p).iter().any(fish) && self.person_node(p)
            }
            BuildingType::Forester => self.tree_fits(player, p),
            BuildingType::Farm | BuildingType::Vineyard => {
                let crop = if typ == BuildingType::Farm { Crop::Corn } else { Crop::Grapes };
                match there {
                    Some(Kind::Field(f)) if f.crop == crop => f.size == 3 && f.state == FieldState::Ripe,
                    _ => {
                        let fits = match self.as_first_original(player) {
                            true => self.first_field_fits(p),
                            false => (crop == Crop::Corn || has_goods()) && self.field_fits(p),
                        };
                        return fits.then_some(Class::Second);
                    }
                }
            }
            BuildingType::Charburner => match there {
                Some(Kind::Pile(pile)) => match pile.state {
                    PileState::Smoldering => false,
                    PileState::Wood => return has_goods().then_some(Class::Second),
                    PileState::RemoveCover | PileState::Harvest => true,
                },
                _ => return (has_goods() && self.pile_fits(p)).then_some(Class::Third),
            },
            _ => false,
        };
        yes.then_some(Class::First)
    }

    /// Can corn or vines be planted here?
    fn field_fits(&self, p: Pt) -> bool {
        let in_the_way = |n| {
            let kind = self.object_at(n).map(|id| &self.get(id).kind);
            matches!(kind, Some(Kind::Field(_) | Kind::Building(_) | Kind::Site(_)))
        };
        self.clear_ground(p)
            && !self.world.on_road(p)
            && self.world.around(p).iter().all(|s| s.fertile())
            && !self.world.size().neighbours(p).into_iter().any(in_the_way)
    }

    /// And in the first game? There fields lie side by side, but not at the walls of a large house.
    fn first_field_fits(&self, p: Pt) -> bool {
        self.object_at(p).is_none()
            && !self.world.on_road(p)
            && self.world.around(p).iter().all(|s| s.fertile())
            && !self.world.size().neighbours(p).into_iter().any(|n| self.large_house_at(n))
    }

    pub(crate) fn tree_fits(&self, player: u8, p: Pt) -> bool {
        let size = self.world.size();
        let first = self.as_first_original(player);
        if self.world.on_road(p)
            || first && self.object_at(p).is_some()
            || self.blocking(p) != Blocking::None
            || self.world.stones(p)[0] != 0
            || !first && size.neighbours(p).into_iter().any(|n| self.building_at(n).is_some())
        {
            return false;
        }
        let options = &self.settings.options;
        if options.foresters_avoid_farms && if first { self.first_field_fits(p) } else { self.field_fits(p) } {
            let own_farm = |q| {
                self.building_at(q)
                    .map(|id| self.building(id))
                    .is_some_and(|b| b.typ == BuildingType::Farm && b.node.player == player)
            };
            if size.around(p, self.book(player).house(BuildingType::Farm).radius).any(own_farm) {
                return false;
            }
        }
        let granite = |n| self.object_at(n).is_some_and(|id| matches!(self.get(id).kind, Kind::Granite(_)));
        let free_way = options.foresters_avoid_granite || self.world_pace() == Pace::Original;
        if free_way && size.neighbours(p).into_iter().any(granite) {
            return false;
        }
        if options.foresters_avoid_harbors {
            let harbor = |q| self.world.seas.harbor_at(self.world.index(q)).is_some();
            if harbor(p) || size.neighbours(p).into_iter().any(harbor) {
                return false;
            }
        }
        self.world.around(p).iter().all(|s| s.fertile())
    }

    /// A pile needs a free node with nothing around it.
    fn pile_fits(&self, p: Pt) -> bool {
        let free = |n: Pt| self.blocking(n) == Blocking::None;
        free(p)
            && self.world.stones(p)[0] == 0
            && self.world.size().neighbours(p).into_iter().all(|n| free(n) && !self.world.on_road(n))
            && self.world.around(p).iter().all(|s| s.kind == SurfaceKind::Land && s.walkable())
    }

    fn outside_started(&mut self, id: ObjId, building: ObjId) {
        let p = self.pos(id);
        match self.building(building).typ {
            BuildingType::Woodcutter => {
                if let Some(tree) = self.object_at(p) {
                    let work = self.house(building).time;
                    self.fell_tree(tree, work);
                    self.note(Note::TreeFelled { player: self.node(building).player, at: p });
                }
            }
            BuildingType::Farm | BuildingType::Vineyard => {
                let field = self.object_at(p).filter(|&o| matches!(self.get(o).kind, Kind::Field(_)));
                self.worker_mut(id).task.harvest = field.is_some();
                if let Some(field) = field {
                    self.begin_harvest(field);
                }
            }
            BuildingType::Fishery if !self.as_first_original(self.node(building).player) => self.cast_the_rod(id),
            _ => {}
        }
    }

    /// Where a fisher at this node finds fish, and how much.
    fn fish_beside(&mut self, p: Pt) -> Option<(Dir, u32)> {
        let first = Dir::from_index(self.rng.rand(6));
        first.around().into_iter().find_map(|dir| {
            let there = self.world.land.resource(self.world.next(p, dir));
            there.has(ResourceKind::Fish).then_some((dir, u32::from(there.amount)))
        })
    }

    /// The fisher of the first game casts his rod again and again.
    fn casts_until_a_bite(&mut self, id: ObjId) -> u32 {
        const OF: u32 = 64;
        let p = self.pos(id);
        let fish = self.fish_beside(p);
        let chance = fish.map_or(0, |(_, amount)| (self.first_numbers.fishery_chance * OF + 50) / 100 + amount);
        let bite = (1..=CASTS).find(|_| self.rng.rand(OF) < chance);
        let task = &mut self.worker_mut(id).task;
        task.caught = bite.is_some();
        if let Some((dir, _)) = fish {
            task.look = Some(dir);
            if bite.is_some() && !self.settings.options.endless_fish {
                self.world.reduce_resource(self.world.next(p, dir));
            }
        }
        bite.unwrap_or(CASTS)
    }

    fn cast_the_rod(&mut self, id: ObjId) {
        let p = self.pos(id);
        let fish = self.fish_beside(p);
        // The more fish there is, the more often it bites.
        let chance = fish.map_or(0, |(_, amount)| self.numbers.fishery_chance + 10 * amount);
        let caught = self.rng.rand(100) < chance;
        let task = &mut self.worker_mut(id).task;
        task.caught = caught;
        if let Some((dir, _)) = fish {
            task.look = Some(dir);
            if caught && !self.settings.options.endless_fish {
                self.world.reduce_resource(self.world.next(p, dir));
            }
        }
    }

    fn outside_finished(&mut self, id: ObjId, building: ObjId) {
        let p = self.pos(id);
        let there = self.object_at(p);
        let mut ware = None;
        match self.building(building).typ {
            BuildingType::Woodcutter => ware = Some(Good::Wood),
            BuildingType::Fishery => ware = self.worker(id).task.caught.then_some(Good::Fish),
            BuildingType::Quarry => {
                if let Some(stone) = there
                    && let Kind::Granite(granite) = &self.get(stone).kind
                {
                    if granite.size == 0 {
                        self.destroy_at(p);
                        self.update_quality_near(p);
                        self.note(Note::NodeChanged { at: p });
                    } else {
                        self.hew_granite(stone);
                    }
                    ware = Some(Good::Stones);
                }
            }
            BuildingType::Forester => {
                if !self.world.on_road(p) && self.clear_ground(p) {
                    self.destroy_at(p);
                    let trees = self.world.land.trees();
                    let kind = trees[self.rng.rand(trees.len() as u32) as usize];
                    match self.as_first_original(self.node(building).player) {
                        true => self.plant_sapling(p, kind),
                        false => _ = self.plant_tree(p, kind, 0),
                    }
                    self.update_quality_near(p);
                    self.note(Note::NodeChanged { at: p });
                }
            }
            BuildingType::Farm => ware = self.works_on_field(id, building, Crop::Corn),
            BuildingType::Vineyard => ware = self.works_on_field(id, building, Crop::Grapes),
            BuildingType::Charburner => match there.filter(|&o| matches!(self.get(o).kind, Kind::Pile(_))) {
                Some(pile) => {
                    let coal = matches!(&self.get(pile).kind, Kind::Pile(p) if p.state == PileState::Harvest);
                    ware = coal.then_some(Good::Coal);
                    self.work_on_pile(pile);
                }
                None => {
                    if self.still_work(building, p).is_some() && self.clear_ground(p) {
                        self.destroy_at(p);
                        self.new_pile(p);
                        self.update_quality_around(p);
                    }
                }
            },
            _ => {}
        }
        self.worker_mut(id).ware = ware;
    }

    fn first_field_at(&self, p: Pt) -> bool {
        self.object_at(p).is_some_and(|id| matches!(&self.get(id).kind, Kind::Field(f) if f.stage > 0))
    }

    /// Mows the field or plants a new one.
    fn works_on_field(&mut self, id: ObjId, building: ObjId, crop: Crop) -> Option<Good> {
        let p = self.pos(id);
        let mut ware = None;
        if self.worker(id).task.harvest {
            let there = self.object_at(p).map(|o| &self.get(o).kind);
            if !matches!(there, Some(Kind::Field(f)) if f.crop == crop) {
                return None;
            }
            if self.first_field_at(p) {
                self.field_ages(self.object_at(p)?);
                return Some(Good::Grain);
            }
            self.destroy_at(p);
            let (trace, good) = match crop {
                Crop::Corn => (Trace::CutCorn, Good::Grain),
                Crop::Grapes => (Trace::CutGrapes, Good::Grapes),
            };
            self.leave_trace(p, trace);
            ware = Some(good);
        } else {
            self.still_work(building, p)?;
            if self.clear_ground(p) {
                self.destroy_at(p);
                match self.as_first_original(self.node(building).player) && crop == Crop::Corn {
                    true => self.sow_first_field(p),
                    false => self.sow_field(p, crop),
                };
            }
        }
        self.update_quality_near(p);
        ware
    }
}

/// The kind of [`Tree`](crate::nature::Tree) that gives no wood.
const PINEAPPLE: u8 = 5;

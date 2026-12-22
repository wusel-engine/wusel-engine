// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Everything that exists in the game world.
//!
//! Return to the Roots has a class tree here; this is one enum, [`Kind`]. What several kinds
//! have in common is a struct inside them: [`RoadNode`] for flags, sites and buildings (a
//! place roads lead to), [`Walk`] for everything that moves.
//!
//! Adding a kind: a variant here, its [`Object::blocking`], its events in
//! [`State::handle_event`](crate::State::handle_event) and its end in
//! [`State::destroy`](crate::State::destroy).

use crate::State;
use crate::arena::ObjId;
use crate::buildings::{Building, BurnedWarehouse, Site};
use crate::event::Timer;
use crate::catapults::Stone;
use crate::fights::Fight;
use crate::figures::Figure;
use crate::figures::shipwright::ShipSite;
use crate::flags::Flag;
use crate::geometry::{Dir, Pt};
use crate::ground::Resource;
use crate::animals::Animal;
use crate::nature::{Decoration, Fading, Field, Fire, Granite, Skeleton, Tree};
use crate::pile::Pile;
use crate::roads::Road;
use crate::ships::Ship;
use crate::wares::Ware;
use serde::{Deserialize, Serialize};

/// How an object gets in the way of building.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Blocking {
    /// Not at all, it is removed when something is built.
    #[default]
    None,
    /// No other flag next to it.
    Flag,
    Building,
    /// Only the node itself.
    Single,
    /// People pass, but only huts go next to it.
    Tree,
    /// Only flags next to it.
    FlagsAround,
    /// Nothing next to it.
    NothingAround,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Object {
    pub pos: Pt,
    pub kind: Kind,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Kind {
    // On a node
    Tree(Tree),
    Granite(Granite),
    /// Corn or vines.
    Field(Field),
    /// Stones, ruins, mushrooms and so on; part of the map.
    Decoration(Decoration),
    /// Something that lies there for a while and then fades: stumps, cut corn.
    Fading(Fading),
    /// A geologist's sign.
    Sign(Fading, Resource),
    /// Skeleton of a settler.
    Skeleton(Skeleton),
    Fire(Fire),
    /// A ship that is being built.
    ShipSite(ShipSite),
    /// Where a charburner makes coal (add-on).
    Pile(Pile),
    /// Large buildings cover three more nodes; this points to the building.
    Extension(ObjId),
    Flag(Box<Flag>),
    Site(Box<Site>),
    Building(Box<Building>),
    // Among the figures of a node
    Figure(Box<Figure>),
    Animal(Box<Animal>),
    Ship(Box<Ship>),
    /// Lets the people out of a burning warehouse, unseen.
    BurnedWarehouse(Box<BurnedWarehouse>),
    /// Two soldiers; they are not on the map themselves.
    Fight(Box<Fight>),
    // Nowhere on the map
    Road(Box<Road>),
    Ware(Box<Ware>),
    /// Thrown by a catapult.
    Stone(Box<Stone>),
}

/// Common to flags, building sites and buildings.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoadNode {
    pub player: u8,
    /// The roads that start here, by direction.
    pub routes: [Option<ObjId>; 6],
}

impl RoadNode {
    pub fn new(player: u8) -> Self {
        Self { player, routes: [None; 6] }
    }
}

/// The step a figure or an animal is making. A renderer draws it between `pos` and the
/// neighbour in `dir`, as far as `timer` has got; `paused` holds the progress of a figure
/// that was stopped halfway.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Walk {
    pub dir: Dir,
    /// 0 to 2 downhill, 3 level, 4 to 6 uphill: how much the animation is stretched.
    pub ascent: u8,
    /// Frames done and length of the interrupted step.
    pub paused: Option<(u32, u32)>,
    pub moving: bool,
    /// The step, or whatever else the figure waits for.
    pub timer: Option<Timer>,
}

impl Default for Walk {
    fn default() -> Self {
        Self { dir: Dir::SE, ascent: 3, paused: None, moving: false, timer: None }
    }
}

impl Object {
    pub fn blocking(&self) -> Blocking {
        match &self.kind {
            Kind::Tree(_) => Blocking::Tree,
            Kind::Granite(_) | Kind::Field(_) | Kind::Fire(_) => Blocking::FlagsAround,
            Kind::Decoration(d) => d.blocking(),
            Kind::Extension(_) => Blocking::Single,
            Kind::Pile(_) => Blocking::NothingAround,
            Kind::Flag(_) => Blocking::Flag,
            Kind::Site(_) | Kind::Building(_) | Kind::ShipSite(_) => Blocking::Building,
            _ => Blocking::None,
        }
    }

    pub fn node(&self) -> Option<&RoadNode> {
        match &self.kind {
            Kind::Flag(f) => Some(&f.node),
            Kind::Site(s) => Some(&s.node),
            Kind::Building(b) => Some(&b.node),
            _ => None,
        }
    }

    fn node_mut(&mut self) -> Option<&mut RoadNode> {
        match &mut self.kind {
            Kind::Flag(f) => Some(&mut f.node),
            Kind::Site(s) => Some(&mut s.node),
            Kind::Building(b) => Some(&mut b.node),
            _ => None,
        }
    }

    fn walk_mut(&mut self) -> Option<&mut Walk> {
        match &mut self.kind {
            Kind::Figure(f) => Some(&mut f.walk),
            Kind::Animal(a) => Some(&mut a.walk),
            Kind::Ship(s) => Some(&mut s.walk),
            _ => None,
        }
    }
}

/// Access by id. The short names (`fig`, `road`, …) are for ids the rules keep themselves;
/// a wrong one is an error in the rules and stops the program. `obj` and the `…_at`
/// functions answer `None` instead.
impl State {
    pub fn obj(&self, id: ObjId) -> Option<&Object> {
        self.objects.get(id)
    }

    pub fn exists(&self, id: ObjId) -> bool {
        self.objects.get(id).is_some()
    }

    #[track_caller]
    pub(crate) fn get(&self, id: ObjId) -> &Object {
        match self.objects.get(id) {
            Some(object) => object,
            None => panic!("object {id:?} does not exist"),
        }
    }

    #[track_caller]
    pub(crate) fn get_mut(&mut self, id: ObjId) -> &mut Object {
        match self.objects.get_mut(id) {
            Some(object) => object,
            None => panic!("object {id:?} does not exist"),
        }
    }

    #[track_caller]
    pub fn pos(&self, id: ObjId) -> Pt {
        self.get(id).pos
    }

    #[track_caller]
    pub fn node(&self, id: ObjId) -> &RoadNode {
        match self.get(id).node() {
            Some(node) => node,
            None => panic!("{id:?} is not a road node"),
        }
    }

    #[track_caller]
    pub(crate) fn node_mut(&mut self, id: ObjId) -> &mut RoadNode {
        match self.get_mut(id).node_mut() {
            Some(node) => node,
            None => panic!("{id:?} is not a road node"),
        }
    }

    #[track_caller]
    pub fn flag(&self, id: ObjId) -> &Flag {
        match &self.get(id).kind {
            Kind::Flag(flag) => flag,
            _ => panic!("{id:?} is not a flag"),
        }
    }

    #[track_caller]
    pub(crate) fn flag_mut(&mut self, id: ObjId) -> &mut Flag {
        match &mut self.get_mut(id).kind {
            Kind::Flag(flag) => flag,
            _ => panic!("{id:?} is not a flag"),
        }
    }

    #[track_caller]
    pub fn site(&self, id: ObjId) -> &Site {
        match &self.get(id).kind {
            Kind::Site(site) => site,
            _ => panic!("{id:?} is not a building site"),
        }
    }

    #[track_caller]
    pub(crate) fn site_mut(&mut self, id: ObjId) -> &mut Site {
        match &mut self.get_mut(id).kind {
            Kind::Site(site) => site,
            _ => panic!("{id:?} is not a building site"),
        }
    }

    #[track_caller]
    pub fn building(&self, id: ObjId) -> &Building {
        match &self.get(id).kind {
            Kind::Building(building) => building,
            _ => panic!("{id:?} is not a building"),
        }
    }

    #[track_caller]
    pub(crate) fn building_mut(&mut self, id: ObjId) -> &mut Building {
        match &mut self.get_mut(id).kind {
            Kind::Building(building) => building,
            _ => panic!("{id:?} is not a building"),
        }
    }

    #[track_caller]
    pub fn road(&self, id: ObjId) -> &Road {
        match &self.get(id).kind {
            Kind::Road(road) => road,
            _ => panic!("{id:?} is not a road"),
        }
    }

    #[track_caller]
    pub(crate) fn road_mut(&mut self, id: ObjId) -> &mut Road {
        match &mut self.get_mut(id).kind {
            Kind::Road(road) => road,
            _ => panic!("{id:?} is not a road"),
        }
    }

    #[track_caller]
    pub fn ware(&self, id: ObjId) -> &Ware {
        match &self.get(id).kind {
            Kind::Ware(ware) => ware,
            _ => panic!("{id:?} is not a ware"),
        }
    }

    #[track_caller]
    pub(crate) fn ware_mut(&mut self, id: ObjId) -> &mut Ware {
        match &mut self.get_mut(id).kind {
            Kind::Ware(ware) => ware,
            _ => panic!("{id:?} is not a ware"),
        }
    }

    #[track_caller]
    pub fn fig(&self, id: ObjId) -> &Figure {
        match &self.get(id).kind {
            Kind::Figure(figure) => figure,
            _ => panic!("{id:?} is not a figure"),
        }
    }

    #[track_caller]
    pub(crate) fn fig_mut(&mut self, id: ObjId) -> &mut Figure {
        match &mut self.get_mut(id).kind {
            Kind::Figure(figure) => figure,
            _ => panic!("{id:?} is not a figure"),
        }
    }

    #[track_caller]
    pub(crate) fn animal_mut(&mut self, id: ObjId) -> &mut Animal {
        match &mut self.get_mut(id).kind {
            Kind::Animal(animal) => animal,
            _ => panic!("{id:?} is not an animal"),
        }
    }

    #[track_caller]
    pub(crate) fn walk_mut(&mut self, id: ObjId) -> &mut Walk {
        match self.get_mut(id).walk_mut() {
            Some(walk) => walk,
            None => panic!("{id:?} cannot walk"),
        }
    }

    pub fn is_flag(&self, id: ObjId) -> bool {
        matches!(self.obj(id), Some(Object { kind: Kind::Flag(_), .. }))
    }

    pub fn is_site(&self, id: ObjId) -> bool {
        matches!(self.obj(id), Some(Object { kind: Kind::Site(_), .. }))
    }

    pub fn is_warehouse(&self, id: ObjId) -> bool {
        matches!(self.obj(id), Some(Object { kind: Kind::Building(b), .. }) if b.what.is_warehouse())
    }

    /// The object standing on a node.
    pub fn object_at(&self, p: Pt) -> Option<ObjId> {
        self.world.object(p)
    }

    pub fn flag_at(&self, p: Pt) -> Option<ObjId> {
        self.object_at(p).filter(|&id| self.is_flag(id))
    }

    pub fn site_at(&self, p: Pt) -> Option<ObjId> {
        self.object_at(p).filter(|&id| self.is_site(id))
    }

    pub fn building_at(&self, p: Pt) -> Option<ObjId> {
        self.object_at(p).filter(|&id| matches!(self.get(id).kind, Kind::Building(_)))
    }

    pub fn warehouse_at(&self, p: Pt) -> Option<ObjId> {
        self.object_at(p).filter(|&id| self.is_warehouse(id))
    }

    /// A flag, site or building.
    pub fn node_at(&self, p: Pt) -> Option<ObjId> {
        self.object_at(p).filter(|&id| self.get(id).node().is_some())
    }

    pub(crate) fn add(&mut self, pos: Pt, kind: Kind) -> ObjId {
        self.objects.add(Object { pos, kind })
    }
}

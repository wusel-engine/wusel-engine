// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Things in nature that do not move: trees, granite, fields, decorations, fire.

use crate::State;
use crate::arena::ObjId;
use crate::data::BuildingType;
use crate::event::Timer;
use crate::geometry::{Dir, Pt};
use crate::ground::{Ground as _, Resource, ResourceKind};
use crate::notes::Note;
use crate::object::{Blocking, Kind};
use crate::settings::Pace;
use serde::{Deserialize, Serialize};
use wusel_formats_s2::content::MapPicture;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TreeState {
    Grown,
    /// Between two spurts of growth.
    Waiting,
    Growing,
    /// Felled, but still standing.
    AboutToFall,
    Falling,
    Fallen,
    /// Planted by a forester of the [first game](crate::first): one day it is a tree, without anything between.
    Sapling,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tree {
    /// 0 to 8; 3 to 5 are palms, pineapples and the like, which bring no animals.
    pub kind: u8,
    /// 3 is full size.
    pub size: u8,
    pub state: TreeState,
    pub timer: Option<Timer>,
    pub(crate) animals: Option<Timer>,
}

pub(crate) const TREE_GROW: u32 = 15;
/// Frames a tree needs to fall, and then lies there.
pub(crate) const FALLING: u32 = 15;
pub(crate) const FALLEN: u32 = 28;
const TREE_ANIMAL: u32 = 3;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Granite {
    pub kind: u8,
    /// 5 to 0; the last block goes with 0.
    pub size: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Crop {
    Corn,
    Grapes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FieldState {
    Waiting,
    Growing,
    Ripe,
    Withering,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field {
    pub crop: Crop,
    /// One of two looks.
    pub kind: u8,
    /// 3 is ripe.
    pub size: u8,
    pub state: FieldState,
    pub timer: Option<Timer>,
    /// Of a field of the [first game](crate::first), which has more stages than sizes, from 1 to [`FIELD_STAGES`]. 0 for
    /// all others.
    pub stage: u8,
}

pub(crate) const FIELD_GROW: u32 = 16;

// Every node of the original's worlds is looked at once in the same time, however large they are; then saplings may
// become trees, stumps may go and fields change by one stage.
/// One of so many saplings becomes a tree, one of so many stumps goes.
const SAPLINGS: u32 = 4;
/// The first stage of a field that can be mown, and the last. Every sheaf that is taken makes it a stage older.
pub(crate) const FIELD_RIPE: u8 = 6;
pub const FIELD_STAGES: u8 = 12;

impl Field {
    fn has_stage(&mut self, stage: u8) {
        self.stage = stage;
        self.size = stage.saturating_sub(1).min(5) * 3 / 5;
        self.state = if stage < FIELD_RIPE { FieldState::Waiting } else { FieldState::Ripe };
    }

    /// Between two sizes: a field of the first game looks as if it was growing.
    pub fn is_between(&self) -> bool {
        matches!(self.stage, 2 | 3 | 5)
    }
}

/// How a decoration of the map looks, as numbered by the map file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    /// 0 for the pictures of the landscape, `n + 1` for `MIS<n>BOBS`.
    pub archive: u8,
    pub index: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decoration {
    pub picture: Picture,
    /// 0 is in nobody's way, 1 blocks the node, 2 also the three nodes to the upper left.
    pub size: u8,
}

impl Decoration {
    pub fn blocking(&self) -> Blocking {
        if self.size == 0 { Blocking::None } else { Blocking::Single }
    }
}

/// What a fading thing looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trace {
    Stump,
    CutCorn,
    CutGrapes,
    Sign,
    /// What is left of a burned charcoal pile.
    Ashes,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fading {
    pub trace: Trace,
    /// In its last frames it fades out.
    pub fading: bool,
    pub timer: Option<Timer>,
}

const FADE: u32 = 30;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Skeleton {
    /// Decayed to bones.
    pub old: bool,
    pub timer: Option<Timer>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fire {
    /// Of a large building (or a mine).
    pub big: bool,
    pub timer: Option<Timer>,
}

const FIRE_FRAMES: u32 = 3700;

impl From<MapPicture> for Picture {
    fn from(picture: MapPicture) -> Self {
        match picture {
            MapPicture::Map(index) => Self { archive: 0, index: index as u16 },
            MapPicture::First(index) => {
                Self { archive: crate::first_land::FIRST_PICTURES, index: index as u16 }
            }
            MapPicture::Mission { file, index } => Self { archive: file as u8 + 1, index: index as u16 },
        }
    }
}

impl State {
    /// Creates something that stands on a node. The node must be empty.
    pub(crate) fn place(&mut self, p: Pt, kind: Kind) -> ObjId {
        debug_assert!(self.world.object(p).is_none());
        let id = self.add(p, kind);
        self.world.set_object(p, Some(id));
        id
    }

    /// Takes something off its node (if it still stands there) without destroying it.
    pub(crate) fn unplace(&mut self, id: ObjId) {
        let p = self.pos(id);
        if self.world.object(p) == Some(id) {
            self.world.set_object(p, None);
        }
    }

    /// Is there nothing on the node, or only what may be cleared away for a field, a tree or a
    /// sign?
    pub(crate) fn clear_ground(&self, p: Pt) -> bool {
        match self.object_at(p).map(|id| &self.get(id).kind) {
            None | Some(Kind::Fading(_) | Kind::Sign(..) | Kind::Skeleton(_)) => true,
            Some(Kind::Decoration(d)) => d.size == 0,
            _ => false,
        }
    }

    /// The node and its neighbours.
    pub(crate) fn update_quality_near(&mut self, p: Pt) {
        self.update_quality(p);
        for n in self.world.size().neighbours(p) {
            self.update_quality(n);
        }
    }

    // Trees

    /// `size` 0 for a sapling, 3 for a grown tree.
    pub fn plant_tree(&mut self, p: Pt, kind: u8, size: u8) -> ObjId {
        let id = self.place(p, Kind::Tree(Tree { kind, size, state: TreeState::Grown, timer: None, animals: None }));
        let mut timer = None;
        if size == 0 {
            let wait = self.first_growth(self.numbers.tree_growth);
            timer = Some(self.events.add(id, wait, 0));
        }
        let chance = u32::from(self.settings.options.trees_per_animal);
        let mut animals = None;
        // Nobody but settlers walks on the worlds of the first game.
        let wild = !self.world.land.steep();
        if wild && !(3..=5).contains(&kind) && self.rng.rand(chance) == 0 {
            animals = Some(self.next_tree_animal(id));
        }
        if let Some(tree) = self.tree_mut(id) {
            if timer.is_some() {
                tree.state = TreeState::Waiting;
            }
            tree.timer = timer;
            tree.animals = animals;
        }
        id
    }

    /// Like a forester of the first game does it.
    pub(crate) fn plant_sapling(&mut self, p: Pt, kind: u8) {
        let id = self.place(p, Kind::Tree(Tree { kind, size: 0, state: TreeState::Sapling, timer: None, animals: None }));
        let wait = 1 + self.rng.rand(self.first_numbers.tree_growth);
        self.set_tree(id, TreeState::Sapling, wait);
    }

    fn next_tree_animal(&mut self, id: ObjId) -> Timer {
        let least = self.numbers.animal_pause;
        let wait = least + self.rng.rand(least / 3);
        self.events.add(id, wait, TREE_ANIMAL)
    }

    pub(crate) fn tree_mut(&mut self, id: ObjId) -> Option<&mut Tree> {
        match &mut self.get_mut(id).kind {
            Kind::Tree(tree) => Some(tree),
            _ => None,
        }
    }

    fn set_tree(&mut self, id: ObjId, state: TreeState, wait: u32) {
        let timer = Some(self.events.add(id, wait, 0));
        if let Some(tree) = self.tree_mut(id) {
            tree.state = state;
            tree.timer = timer;
        }
    }

    pub(crate) fn tree_event(&mut self, id: ObjId, event: u32) {
        let pos = self.pos(id);
        if event == TREE_ANIMAL {
            self.spawn_wild_animal(pos);
            let next = self.next_tree_animal(id);
            if let Some(tree) = self.tree_mut(id) {
                tree.animals = Some(next);
            }
            return;
        }
        let sapling = self.tree_mut(id).is_some_and(|t| t.state == TreeState::Sapling);
        let grows_up = sapling && self.rng.rand(SAPLINGS) == 0;
        let Some(tree) = self.tree_mut(id) else { return };
        tree.timer = None;
        match tree.state {
            TreeState::Grown => {}
            TreeState::Waiting => self.set_tree(id, TreeState::Growing, TREE_GROW),
            TreeState::Growing => {
                tree.size += 1;
                if tree.size == 3 {
                    tree.state = TreeState::Grown;
                } else {
                    self.set_tree(id, TreeState::Waiting, self.numbers.tree_growth);
                }
            }
            TreeState::Sapling if grows_up => (tree.size, tree.state) = (3, TreeState::Grown),
            TreeState::Sapling => self.set_tree(id, TreeState::Sapling, self.first_numbers.tree_growth),
            TreeState::AboutToFall => self.set_tree(id, TreeState::Falling, FALLING),
            TreeState::Falling => self.set_tree(id, TreeState::Fallen, FALLEN),
            TreeState::Fallen => {
                self.events.kill.push_back(id);
                self.world.set_object(pos, None);
                // A headquarters may have been put next to the tree meanwhile; then its
                // extension takes the place.
                let hq = [Dir::E, Dir::SE, Dir::SW].iter().find_map(|&d| {
                    let near = self.building_at(self.world.next(pos, d))?;
                    (self.building(near).typ == BuildingType::Headquarters).then_some(near)
                });
                if let Some(hq) = hq {
                    self.place(pos, Kind::Extension(hq));
                } else {
                    self.leave_trace(pos, Trace::Stump);
                    self.update_quality_near(pos);
                }
            }
        }
    }

    /// The woodcutter begins; the tree is down when he is done after so many frames.
    pub fn fell_tree(&mut self, id: ObjId, work: u32) {
        self.set_tree(id, TreeState::AboutToFall, work - FALLING - FALLEN);
    }

    /// The woodcutter was interrupted.
    pub fn spare_tree(&mut self, id: ObjId) {
        let Some(tree) = self.tree_mut(id) else { return };
        if tree.state == TreeState::AboutToFall {
            tree.state = TreeState::Grown;
            let mut timer = tree.timer.take();
            self.events.remove(&mut timer);
        }
    }

    // Granite

    /// `kind` is one of the two looks, `size` 0 to 5.
    pub fn place_granite(&mut self, p: Pt, kind: u8, size: u8) -> ObjId {
        self.place(p, Kind::Granite(Granite { kind, size }))
    }

    /// Breaks a block off; what to do with the last one is up to the caller.
    pub fn hew_granite(&mut self, id: ObjId) {
        if let Kind::Granite(granite) = &mut self.get_mut(id).kind {
            granite.size = granite.size.saturating_sub(1);
        }
    }

    // Fields

    pub fn sow_field(&mut self, p: Pt, crop: Crop) -> ObjId {
        let id = self.new_field(p, crop, 0);
        let wait = self.first_growth(self.numbers.crop_growth);
        self.set_field(id, FieldState::Waiting, wait);
        id
    }

    /// Like a farmer of the first game does it.
    pub(crate) fn sow_first_field(&mut self, p: Pt) -> ObjId {
        let id = self.new_field(p, Crop::Corn, 1);
        let wait = 1 + self.rng.rand(self.first_numbers.crop_growth);
        self.set_field(id, FieldState::Waiting, wait);
        id
    }

    fn new_field(&mut self, p: Pt, crop: Crop, stage: u8) -> ObjId {
        let kind = self.rng.rand(2) as u8;
        self.place(p, Kind::Field(Field { crop, kind, size: 0, state: FieldState::Waiting, timer: None, stage }))
    }

    /// A field of the first game is older by one stage. After the last one there is only stubble left; `false` then.
    pub(crate) fn field_ages(&mut self, id: ObjId) -> bool {
        let Some(field) = self.field_mut(id) else { return false };
        if field.stage < FIELD_STAGES {
            field.has_stage(field.stage + 1);
            return true;
        }
        let p = self.pos(id);
        self.destroy_at(p);
        let life = self.first_numbers.crop_growth;
        self.fading(p, Trace::CutCorn, life, 1, None);
        self.update_quality_near(p);
        self.note(Note::NodeChanged { at: p });
        false
    }

    /// Frames until something that was just planted grows for the first time. In the original
    /// all plants of a row of the map grow at the same moment.
    fn first_growth(&mut self, pause: u32) -> u32 {
        match self.world_pace() {
            Pace::Roots => pause,
            Pace::Original => 1 + self.rng.rand(pause),
        }
    }

    fn field_mut(&mut self, id: ObjId) -> Option<&mut Field> {
        match &mut self.get_mut(id).kind {
            Kind::Field(field) => Some(field),
            _ => None,
        }
    }

    fn set_field(&mut self, id: ObjId, state: FieldState, wait: u32) {
        let timer = Some(self.events.add(id, wait, 0));
        if let Some(field) = self.field_mut(id) {
            field.state = state;
            field.timer = timer;
        }
    }

    fn field_is_ripe(&mut self, id: ObjId) {
        let least = self.numbers.ripe_time;
        if least == 0 {
            // It stays ripe.
            if let Some(field) = self.field_mut(id) {
                (field.state, field.timer) = (FieldState::Ripe, None);
            }
            return;
        }
        let wait = least + self.rng.rand(least / 3);
        self.set_field(id, FieldState::Ripe, wait);
    }

    pub(crate) fn field_event(&mut self, id: ObjId) {
        let Some(field) = self.field_mut(id) else { return };
        field.timer = None;
        if field.stage > 0 {
            if self.field_ages(id) {
                self.field_waits(id);
            }
            return;
        }
        match field.state {
            FieldState::Waiting => self.set_field(id, FieldState::Growing, FIELD_GROW),
            FieldState::Growing => {
                field.size += 1;
                if field.size == 3 {
                    self.field_is_ripe(id);
                } else {
                    self.set_field(id, FieldState::Waiting, self.numbers.crop_growth);
                }
            }
            FieldState::Ripe => self.set_field(id, FieldState::Withering, 20),
            FieldState::Withering => {
                self.unplace(id);
                self.events.kill.push_back(id);
            }
        }
    }

    /// Until the next stage of a field of the first game.
    fn field_waits(&mut self, id: ObjId) {
        let timer = Some(self.events.add(id, self.first_numbers.crop_growth, 0));
        if let Some(field) = self.field_mut(id) {
            field.timer = timer;
        }
    }

    /// While somebody works on it a field does not wither.
    pub fn begin_harvest(&mut self, id: ObjId) {
        let Some(field) = self.field_mut(id) else { return };
        if field.stage > 0 {
            return;
        }
        field.state = FieldState::Ripe;
        let mut timer = field.timer.take();
        self.events.remove(&mut timer);
    }

    pub fn abort_harvest(&mut self, id: ObjId) {
        if self.field_mut(id).is_none_or(|f| f.stage > 0) {
            return;
        }
        self.field_is_ripe(id);
    }

    // Things that fade away

    pub(crate) fn leave_trace(&mut self, p: Pt, trace: Trace) -> ObjId {
        if trace == Trace::Stump && self.world.land.steep() && self.first_numbers.as_first_original() {
            let pause = self.first_numbers.tree_growth;
            // (the first time it is only cut off)
            let mut life = pause;
            while self.rng.rand(SAPLINGS) != 0 && life < 40 * pause {
                life += pause;
            }
            return self.fading(p, trace, life, pause, None);
        }
        self.fading(p, trace, 4000, 1000, None)
    }

    /// A geologist puts up a sign.
    pub fn put_sign(&mut self, p: Pt, resource: Resource) -> ObjId {
        let life = 8500 * u32::from(self.settings.options.sign_durability);
        let found = if resource.amount == 0 { Resource::NOTHING } else { resource };
        debug_assert!(found.kind != ResourceKind::Fish);
        self.fading(p, Trace::Sign, life, 500, Some(found))
    }

    fn fading(&mut self, p: Pt, trace: Trace, life: u32, more: u32, sign: Option<Resource>) -> ObjId {
        let wait = life + self.rng.rand(more);
        let thing = Fading { trace, fading: false, timer: None };
        let id = self.place(p, match sign {
            Some(resource) => Kind::Sign(thing, resource),
            None => Kind::Fading(thing),
        });
        let timer = Some(self.events.add(id, wait, 0));
        self.set_fading_timer(id, false, timer);
        id
    }

    fn set_fading_timer(&mut self, id: ObjId, fading: bool, timer: Option<Timer>) {
        if let Kind::Fading(thing) | Kind::Sign(thing, _) = &mut self.get_mut(id).kind {
            thing.fading = fading;
            thing.timer = timer;
        }
    }

    pub(crate) fn fading_event(&mut self, id: ObjId) {
        let (Kind::Fading(thing) | Kind::Sign(thing, _)) = &self.get(id).kind else { return };
        if thing.fading {
            self.set_fading_timer(id, true, None);
            self.unplace(id);
            self.events.kill.push_back(id);
        } else {
            let timer = Some(self.events.add(id, FADE, 1));
            self.set_fading_timer(id, true, timer);
        }
    }

    pub(crate) fn leave_skeleton(&mut self, p: Pt) -> ObjId {
        let id = self.place(p, Kind::Skeleton(Skeleton { old: false, timer: None }));
        let wait = 15_000 + self.rng.rand(10_000);
        self.set_skeleton(id, false, wait);
        id
    }

    fn set_skeleton(&mut self, id: ObjId, old: bool, wait: u32) {
        let timer = Some(self.events.add(id, wait, 0));
        if let Kind::Skeleton(skeleton) = &mut self.get_mut(id).kind {
            *skeleton = Skeleton { old, timer };
        }
    }

    pub(crate) fn skeleton_event(&mut self, id: ObjId) {
        let Kind::Skeleton(skeleton) = &mut self.get_mut(id).kind else { return };
        skeleton.timer = None;
        if skeleton.old {
            self.unplace(id);
            self.events.kill.push_back(id);
        } else {
            let wait = 10_000 + self.rng.rand(10_000);
            self.set_skeleton(id, true, wait);
        }
    }

    pub(crate) fn start_fire(&mut self, p: Pt, big: bool) -> ObjId {
        let id = self.place(p, Kind::Fire(Fire { big, timer: None }));
        let burn = FIRE_FRAMES * u32::from(self.settings.options.burn_percent) / 100;
        let timer = Some(self.events.add(id, burn.max(1), 0));
        if let Kind::Fire(fire) = &mut self.get_mut(id).kind {
            fire.timer = timer;
        }
        id
    }

    pub(crate) fn fire_event(&mut self, id: ObjId) {
        if let Kind::Fire(fire) = &mut self.get_mut(id).kind {
            fire.timer = None;
        }
        self.unplace(id);
        self.events.kill.push_back(id);
    }

    /// The end of anything in this file (called by [`State::destroy`]).
    pub(crate) fn end_nature(&mut self, id: ObjId) {
        let pos = self.pos(id);
        let mut timers = [None, None];
        let mut free_ground = false;
        match &mut self.get_mut(id).kind {
            Kind::Tree(t) => timers = [t.timer.take(), t.animals.take()],
            Kind::Field(f) => {
                timers[0] = f.timer.take();
                free_ground = true;
            }
            Kind::Fading(f) | Kind::Sign(f, _) => timers[0] = f.timer.take(),
            Kind::Skeleton(s) => timers[0] = s.timer.take(),
            Kind::Fire(f) => {
                timers[0] = f.timer.take();
                free_ground = true;
            }
            Kind::Decoration(d) if d.size == 2 => {
                for dir in [Dir::W, Dir::NW, Dir::NE] {
                    self.destroy_at(self.world.next(pos, dir));
                }
            }
            _ => {}
        }
        for timer in &mut timers {
            self.events.remove(timer);
        }
        self.unplace(id);
        if free_ground {
            self.update_quality_near(pos);
        }
    }
}

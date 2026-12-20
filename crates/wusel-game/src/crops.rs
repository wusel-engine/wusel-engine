//! Crops (wheat, grape, agave, sunflower) and beehives.
//!
//! Stages kept in `world.deco_stage`: crops 0..2 growing, 3 ripe, 4 cut,
//! 5 rotten; hives 0..2 growing phases, 3 full.

use crate::entity::{DecoObj, Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{object, plant};
use crate::world::{cost, flag};

const DECO_TICKS: u32 = 31;
/// Updates per crop growth stage.
const CROP_STAGE_UPDATES: u16 = 30;
/// Updates a cut or rotten crop stays before it disappears.
const CROP_REMAINS_UPDATES: u16 = 30;
/// Growth points per hive phase, updates a full hive lasts.
const HIVE_PHASE_POINTS: u16 = 20;
const HIVE_FULL_UPDATES: u16 = 406;

pub const STAGE_RIPE: u8 = 3;
pub const STAGE_CUT: u8 = 4;
pub const STAGE_ROT: u8 = 5;

pub fn is_crop(obj: u16) -> bool {
    matches!(
        obj,
        object::WHEAT1 | object::WHEAT2 | object::GRAPE | object::AGAVE | object::SUNFLOWER
    )
}

/// Crops that rot when the world cursor passes.
fn rots(obj: u16) -> bool {
    matches!(
        obj,
        object::WHEAT1 | object::WHEAT2 | object::GRAPE | object::AGAVE
    )
}

/// Dark Tribe mushroom (blocks its cell like a hive, objectInfo.xml).
pub fn is_mushroom(obj: u16) -> bool {
    (object::MUSHROOM_DARK1..=object::MUSHROOM_DARK3).contains(&obj)
}

fn is_flower(obj: u16) -> bool {
    (object::FLOWER1..=object::FLOWER5).contains(&obj) || obj == object::SPECIAL_FLOWER
}

impl Game {
    /// PLANT: put the settler's plant type at `p` at its first stage.
    pub fn plant(&mut self, p: Pos, plant_type: i32) {
        if !self.world.inside(p) || self.world.deco[self.world.idx(p)] != 0 {
            return;
        }
        let obj = match plant_type {
            plant::TREE => return self.plant_tree(p),
            plant::GRAIN => {
                // the two wheat looks alternate by cell (open question 5)
                if (p.x + p.y) & 1 == 0 {
                    object::WHEAT1
                } else {
                    object::WHEAT2
                }
            }
            plant::VINE => object::GRAPE,
            plant::AGAVE => object::AGAVE,
            plant::SUNFLOWER => object::SUNFLOWER,
            plant::HIVE => object::HIVE,
            plant::MUSHROOM => object::MUSHROOM_DARK1 + ((p.x + 2 * p.y).rem_euclid(3)) as u16,
            _ => return,
        };
        let i = self.world.idx(p);
        if (obj == object::HIVE || is_mushroom(obj)) && self.world.map_obj[i] != 0 {
            return; // blocks its cell: not under a settler standing there
        }
        self.world.deco[i] = obj;
        self.world.deco_stage[i] = 0;
        if obj == object::HIVE || is_mushroom(obj) {
            self.world.flags[i] |= flag::BLOCKED | flag::DECO;
            if let Some(t) = self.tiling.as_mut() {
                t.update(&self.world, &[p]);
            }
        } else {
            // crops do not block; their cell repels
            self.world.flags[i] |= flag::REPELLING | flag::DECO;
            self.world.set_move_class(p, cost::REPELLED);
        }
        self.world.deco_version += 1;
        if let Some(id) = self.entities.create(
            0,
            0,
            p,
            Kind::Deco(DecoObj {
                obj,
                stage: 0,
                timer: 0,
            }),
        ) {
            self.sched.register(id, DECO_TICKS);
        }
    }

    /// Remove the crop or hive at `p`.
    pub(crate) fn remove_plant(&mut self, p: Pos) {
        let i = self.world.idx(p);
        let obj = self.world.deco[i];
        self.world.deco[i] = 0;
        self.world.deco_stage[i] = 3;
        if obj == object::HIVE || is_mushroom(obj) {
            self.world.flags[i] &= !(flag::BLOCKED | flag::DECO);
            if let Some(t) = self.tiling.as_mut() {
                t.update(&self.world, &[p]);
            }
        } else {
            self.world.flags[i] &= !(flag::REPELLING | flag::DECO);
            if self.world.pile[i] == 0 {
                self.world.set_move_class(p, cost::NORMAL);
            }
        }
        self.world.deco_version += 1;
    }

    /// Updating entity for the object at `p` (created if needed).
    fn plant_entity(&mut self, p: Pos) -> Option<Id> {
        let i = self.world.idx(p);
        let obj = self.world.deco[i];
        if let Some(id) = self
            .entities
            .iter()
            .find(|e| e.pos == p && e.alive && matches!(e.kind, Kind::Deco(_)))
            .map(|e| e.id)
        {
            return Some(id);
        }
        let stage = self.world.deco_stage[i];
        self.entities.create(
            0,
            0,
            p,
            Kind::Deco(DecoObj {
                obj,
                stage,
                timer: 0,
            }),
        )
    }

    /// Put the crop at `p` into `stage` (cut / rotten) and let it disappear later.
    pub(crate) fn crop_to_stage(&mut self, p: Pos, stage: u8) {
        let i = self.world.idx(p);
        self.world.deco_stage[i] = stage;
        self.world.deco_version += 1;
        if let Some(id) = self.plant_entity(p) {
            if let Some(Kind::Deco(d)) = self.entities.get_mut(id).map(|e| &mut e.kind) {
                d.stage = stage;
                d.timer = 0;
            }
            self.sched.register(id, DECO_TICKS);
        }
    }

    /// RESOURCE_GATHERING on a ripe crop: one unit, the crop is cut.
    pub fn harvest_crop(&mut self, p: Pos) -> bool {
        let i = self.world.idx(p);
        if !is_crop(self.world.deco[i]) || self.world.deco_stage[i] != STAGE_RIPE {
            return false;
        }
        self.crop_to_stage(p, STAGE_CUT);
        true
    }

    /// WORK_ON_ENTITY on a full hive: empties it.
    pub fn harvest_hive(&mut self, p: Pos) -> bool {
        let i = self.world.idx(p);
        if self.world.deco[i] != object::HIVE || self.world.deco_stage[i] != STAGE_RIPE {
            return false;
        }
        // with probability 1/16 the hive stays full
        if self.rng.modulo(16) != 0 {
            let phase = if self.flowers_near(p) { 1 } else { 0 };
            self.world.deco_stage[i] = phase;
            self.world.deco_version += 1;
            if let Some(id) = self.plant_entity(p) {
                if let Some(Kind::Deco(d)) = self.entities.get_mut(id).map(|e| &mut e.kind) {
                    d.stage = phase;
                    d.timer = 0;
                }
                if !self.sched.is_registered(id) {
                    self.sched.register(id, DECO_TICKS);
                }
            }
        }
        true
    }

    /// A flower object within spiral rings 2..5 of `p`.
    fn flowers_near(&self, p: Pos) -> bool {
        let sp = Spiral::get();
        sp.entries[sp.first(2)..=sp.last(5)].iter().any(|e| {
            let c = p.offset(e.dx as i32, e.dy as i32);
            self.world.inside(c) && is_flower(self.world.deco[self.world.idx(c)])
        })
    }

    /// World cursor: a ripe crop on cell `i` rots.
    pub fn rot_crop(&mut self, i: usize) {
        if rots(self.world.deco[i]) && self.world.deco_stage[i] == STAGE_RIPE {
            let n = self.world.size;
            let p = Pos::new(i as i32 % n, i as i32 / n);
            self.crop_to_stage(p, STAGE_ROT);
        }
    }

    /// Growing / cut / rotten crops and hives, every 31 ticks.
    pub(crate) fn update_plant(&mut self, id: Id, p: Pos, mut d: DecoObj) {
        let i = self.world.idx(p);
        let mut remove_entity = false;
        if d.obj == object::HIVE {
            if d.stage < STAGE_RIPE {
                d.timer += if self.flowers_near(p) { 3 } else { 1 };
                if d.timer >= HIVE_PHASE_POINTS {
                    d.stage += 1;
                    d.timer = 0;
                }
            } else {
                d.timer += 1;
                if d.timer >= HIVE_FULL_UPDATES {
                    self.remove_plant(p);
                    remove_entity = true;
                }
            }
        } else {
            d.timer += 1;
            match d.stage {
                0..=2 => {
                    if d.timer >= CROP_STAGE_UPDATES {
                        d.stage += 1;
                        d.timer = 0;
                        // ripe crops become static objects
                        remove_entity = d.stage == STAGE_RIPE;
                    }
                }
                STAGE_CUT | STAGE_ROT => {
                    if d.timer >= CROP_REMAINS_UPDATES {
                        self.remove_plant(p);
                        remove_entity = true;
                    }
                }
                _ => remove_entity = true,
            }
        }
        if !remove_entity || self.world.deco[i] == d.obj {
            if self.world.deco_stage[i] != d.stage && self.world.deco[i] == d.obj {
                self.world.deco_stage[i] = d.stage;
                self.world.deco_version += 1;
            }
        }
        if let Some(e) = self.entities.get_mut(id) {
            e.kind = Kind::Deco(d);
        }
        if remove_entity {
            self.kill(id);
        } else {
            // the Maya "faster crops" spell shortens the period (spells.rs)
            let t = self.plant_period(id, DECO_TICKS);
            self.sched.register(id, t);
        }
    }
}

//! Crops (wheat, grape, agave, sunflower) and beehives.
//!
//! Stages kept in `world.deco_stage`: crops 0..2 growing, 3 ripe, 4 cut,
//! 5 rotten; hives 0..2 growing phases, 3 full.

use crate::entity::{DecoObj, Id, Kind};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{object, plant};

const DECO_TICKS: u32 = 31;
/// Updates a cut or rotten crop stays before it disappears.
const CROP_REMAINS_UPDATES: u16 = 30;
/// Updates a full hive lasts.
const HIVE_FULL_UPDATES: u16 = 406;

/// How long a shadow herb sprouts, spreads, stands and withers (the frames of its pictures).
const HERB_TICKS: [u32; 4] = [14, 31, 31, 16];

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
    /// PLANT: somebody of `tribe` puts his plant type at `p` at its first stage.
    pub fn plant(&mut self, p: Pos, plant_type: i32, tribe: u8) {
        if !self.world.inside(p) || self.world.deco[self.world.idx(p)] != 0 {
            return;
        }
        let obj = match plant_type {
            plant::TREE => return self.plant_tree_of(p, tribe),
            // (looks only)
            plant::GRAIN if self.rng.percent(50) => object::WHEAT1,
            plant::GRAIN => object::WHEAT2,
            plant::VINE => object::GRAPE,
            plant::AGAVE => object::AGAVE,
            plant::SUNFLOWER => object::SUNFLOWER,
            plant::HIVE => object::HIVE,
            plant::MUSHROOM => match self.rng.modulo(100) {
                0..30 => object::MUSHROOM_DARK1,
                30..70 => object::MUSHROOM_DARK1 + 1,
                _ => object::MUSHROOM_DARK3,
            },
            _ => return,
        };
        let i = self.world.idx(p);
        if (obj == object::HIVE || is_mushroom(obj)) && self.world.map_obj[i] != 0 {
            return; // blocks its cell: not under a settler standing there
        }
        self.world.deco[i] = obj;
        self.world.deco_stage[i] = 0;
        // (crops do not block; their cell repels)
        self.mark_object(p, obj);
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
        self.unmark_object(p, obj);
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
            let p = self.world.pos(i);
            self.crop_to_stage(p, STAGE_ROT);
        }
    }

    /// A dark gardener plants a shadow herb.
    pub(crate) fn plant_herb(&mut self, p: Pos) {
        let obj = object::SHADOW_HERB;
        let i = self.world.idx(p);
        self.world.deco[i] = obj;
        self.world.deco_stage[i] = 0;
        self.mark_object(p, obj);
        self.world.deco_version += 1;
        let d = DecoObj { obj, stage: 0, timer: 0 };
        if let Some(id) = self.entities.create(0, 0, p, Kind::Deco(d)) {
            self.sched.register(id, HERB_TICKS[0]);
        }
    }

    /// It grows, spreads, turns the land around it dark twice and withers.
    fn update_herb(&mut self, id: Id, p: Pos, mut d: DecoObj) {
        let i = self.world.idx(p);
        if d.stage == STAGE_ROT {
            self.remove_plant(p);
            self.kill(id);
            return;
        }
        if d.stage > 0 {
            self.darken(p, true);
        }
        let next = usize::from(d.stage) + 1;
        d.stage = if next == 3 { STAGE_ROT } else { next as u8 };
        self.world.deco_stage[i] = d.stage;
        self.world.deco_version += 1;
        if let Some(e) = self.entities.get_mut(id) {
            e.kind = Kind::Deco(d);
        }
        self.sched.register(id, HERB_TICKS[next]);
    }

    /// Growing / cut / rotten crops and hives, every 31 ticks.
    pub(crate) fn update_plant(&mut self, id: Id, p: Pos, mut d: DecoObj) {
        if d.obj == object::SHADOW_HERB {
            return self.update_herb(id, p, d);
        }
        let i = self.world.idx(p);
        let mut remove_entity = false;
        if d.obj == object::HIVE {
            if d.stage < STAGE_RIPE {
                d.timer += if self.flowers_near(p) { 3 } else { 1 };
                if d.timer as i32 >= self.numbers().hive_stage {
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
                    if d.timer as i32 >= self.numbers().crop_stage(d.obj) {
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

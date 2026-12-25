// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of a Settlers IV installation that the look needs. Graphics are
//! opened when the first picture of a set is asked for.

use crate::look::PictureId;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use wusel_formats::gamedata::{GameData, trigger};
use wusel_formats::gfx::{GfxFile, HEADER, Palettes, PixelFormat};

/// Graphics sets by their numbers.
pub mod set {
    pub const GOODS: u8 = 3;
    /// Effects with smooth transparency, same numbers as [`EFFECTS`].
    pub const EFFECTS_SMOOTH: u8 = 4;
    pub const OBJECTS: u8 = 5;
    pub const EFFECTS: u8 = 6;
    pub const ANIMALS: u8 = 8;
    /// Plus the tribe.
    pub const BUILDINGS: u8 = 10;
    pub const SETTLERS: u8 = 20;
    pub const VEHICLES: u8 = 30;

    /// All that the land and the people of a tribe need.
    pub fn of(tribe: u8) -> [u8; 8] {
        [GOODS, EFFECTS_SMOOTH, OBJECTS, EFFECTS, ANIMALS, BUILDINGS + tribe, SETTLERS + tribe, VEHICLES + tribe]
    }
}
const SETS: usize = 40;

/// Pictures that belong together: number of the first and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frames {
    pub first: u32,
    pub count: u32,
}

/// A graphics set with a table of its animations.
pub struct Set {
    pub gfx: GfxFile,
    /// For every slot of the direction list.
    slots: Vec<Option<Frames>>,
    /// First slot of each job.
    jobs: Vec<Option<u32>>,
    directions: u32,
}

impl Set {
    fn new(gfx: GfxFile) -> Self {
        let slot = |offset: u32| (offset as usize).checked_sub(HEADER).map(|o| (o / 4) as u32);
        let offsets = gfx.dil.as_ref().map(|d| d.offsets.as_slice()).unwrap_or(&[]);
        let mut sorted: Vec<u32> = offsets.iter().copied().filter(|&o| o != 0).collect();
        sorted.sort_unstable();
        sorted.dedup();
        let pictures = gfx.len() as u32;
        let slots = offsets
            .iter()
            .map(|&o| {
                let first = slot(o)?;
                let next = sorted.get(sorted.partition_point(|&s| s <= o));
                let end = next.map_or(Some(pictures), |&n| slot(n))?.min(pictures);
                (first < end).then_some(Frames { first, count: end - first })
            })
            .collect();
        let jobs = gfx.jil.as_ref().map(|j| j.offsets.iter().map(|&o| slot(o)).collect());
        let directions = gfx.directions() as u32;
        Self { slots, jobs: jobs.unwrap_or_default(), directions, gfx }
    }

    /// Pictures of an animation in one direction.
    pub fn frames(&self, job: u32, direction: u32) -> Option<Frames> {
        if direction >= self.directions {
            return None;
        }
        self.slot((*self.jobs.get(job as usize)?)? + direction)
    }

    /// Pictures of a slot; building patches name theirs directly.
    pub fn slot(&self, slot: u32) -> Option<Frames> {
        *self.slots.get(slot as usize)?
    }

    /// A building's scaffold and its finished picture.
    pub fn building(&self, id: u32) -> Option<(Frames, Frames)> {
        let first = (*self.jobs.get(id as usize)?)?;
        Some((self.slot(first)?, self.slot(first + 1)?))
    }
}

/// What a trigger of a worker's list starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// An overlay of the building begins to move, rests or disappears.
    Start(i32),
    Stop(i32),
    Clear(i32),
    /// Smoke or steam, in pixels from the building's point.
    Effect { job: u32, ticks: u32, delay: u32, x: i32, y: i32, smoke: bool },
}

pub struct Files {
    gfx: PathBuf,
    sets: [OnceLock<Option<Set>>; SETS],
    pub data: GameData,
    /// First and last row of pictures that grow from the ground.
    pub rows: Mutex<HashMap<PictureId, Option<[i32; 2]>>>,
}

impl Files {
    pub fn open(root: &Path) -> wusel_formats::Result<Self> {
        let resolve = wusel_formats::install::resolve;
        let game = resolve(&root.join("GameData"));
        let data = GameData::load(&game, false)?;
        let gfx = resolve(&root.join("Gfx"));
        let sets = std::array::from_fn(|_| OnceLock::new());
        Ok(Self { gfx, sets, data, rows: Mutex::default() })
    }

    pub fn set(&self, number: u8) -> Option<&Set> {
        let slot = self.sets.get(number as usize)?;
        let open = || {
            let mut gfx = GfxFile::open(&self.gfx, number as u32).ok()?;
            if number == set::EFFECTS_SMOOTH {
                // The palette file with transparency instead of the opaque one.
                let path = wusel_formats::install::resolve(&self.gfx.join("4.p24"));
                let data = std::fs::read(path).ok()?;
                gfx.pal = Palettes { data, format: PixelFormat::Rgba4444 };
            }
            Some(Set::new(gfx))
        };
        slot.get_or_init(open).as_ref()
    }

    /// Closes a graphics set, which some need for a moment only: those of settlers have 20 MB each.
    /// It opens again when it is asked for.
    pub fn close(&mut self, number: u8) {
        if let Some(slot) = self.sets.get_mut(number as usize) {
            *slot = OnceLock::new();
        }
    }

    pub fn gfx_folder(&self) -> &Path {
        &self.gfx
    }

    /// What a node of a worker's list starts.
    pub fn trigger(&self, tribe: usize, list: i32, node: usize) -> Option<Trigger> {
        let number = self.data.job(tribe, list)?.get(node)?.trigger;
        if let Some((what, slot)) = trigger::slot(number) {
            return Some(match what {
                trigger::Slot::Start => Trigger::Start(slot),
                trigger::Slot::Stop => Trigger::Stop(slot),
                trigger::Slot::Clear => Trigger::Clear(slot),
            });
        }
        let smoke = self.data.triggers.get(tribe)?.get(&number)?.smoke?;
        Some(Trigger::Effect {
            job: u32::try_from(smoke.job).ok()?,
            ticks: smoke.ticks.clamp(1, 1000) as u32,
            delay: smoke.frame.clamp(0, 1000) as u32,
            x: smoke.at.0,
            y: smoke.at.1,
            smoke: smoke.rises,
        })
    }
}

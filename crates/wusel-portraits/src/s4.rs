// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV, with the Dark Tribe.

use crate::Source;
use crate::picture::{Layer, Portrait};
use std::path::Path;
use wusel_formats::defines;
use wusel_looks::s4::files::{Files, set};
use wusel_looks::s4::pictures::{self, Picture};
use wusel_match::setup::DARK_TRIBE;

/// Leads far out to the sea.
const BRIDGE: &str = "_FOOTBRIDGE";

pub struct Fourth {
    files: Files,
    color: [u8; 3],
}

impl Fourth {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let files = Files::open(folder).map_err(|e| e.to_string())?;
        Ok(Self { files, color })
    }

    /// A picture without its shadow, its point at 0, 0.
    fn layer(&self, set: u8, number: u32) -> Option<Layer> {
        let i = pictures::load(&self.files, Picture::new(set, number).id())?;
        let layer = Layer { at: [-i.origin[0], -i.origin[1]], width: i.width, height: i.height, rgba: i.rgba };
        Some(layer.dye(i.player.as_deref(), self.color))
    }
}

impl Source for Fourth {
    fn building(&self, tribe: u8, name: &str) -> Option<Portrait> {
        let id = defines::value(defines::BUILDING_TYPES, name)?;
        let number = set::BUILDINGS.checked_add(tribe)?;
        let gfx = self.files.set(number)?;
        let (_, finished) = gfx.building(u32::try_from(id).ok()?)?;
        let mut all = vec![self.layer(number, finished.first)?];
        // sails, doors, animals: what moves, as it rests
        let info = self.files.data.buildings.get(usize::from(tribe)).and_then(|b| b.get(&id));
        let mut patches: Vec<_> = info.iter().flat_map(|i| &i.patches).filter(|p| p.kind != 2 && p.job > 0).collect();
        patches.sort_by_key(|p| p.slot);
        for p in patches {
            let is_bridge = defines::name(defines::BUILDING_GFX_JOBS_INCL_PATCHES, p.job).is_some_and(|n| n.ends_with(BRIDGE));
            if let Some(frames) = gfx.slot(p.job as u32).filter(|_| !is_bridge) {
                all.extend(self.layer(number, frames.first));
            }
        }
        Portrait::of(&all)
    }

    fn typical(&self, tribe: u8) -> String {
        if tribe == DARK_TRIBE.number { "BUILDING_DARKTEMPLE" } else { "BUILDING_BIGTEMPLE" }.into()
    }
}

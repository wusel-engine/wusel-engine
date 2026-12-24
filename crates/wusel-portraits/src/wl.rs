// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands. Reading all its rules takes a while, so only the script of the building that is
//! wanted runs.

use crate::Source;
use crate::picture::{Layer, Portrait};
use std::path::Path;
use wusel_formats_wl::sheet::{self, Scale};
use wusel_formats_wl::{Files, animations};
use wusel_match::setup::WL_TRIBES;

pub struct Widelands {
    files: Files,
    color: [u8; 3],
}

const BUILDINGS: &str = "tribes/buildings";

impl Widelands {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let mut files = Files::new();
        files.mount("", folder).map_err(|e| e.to_string())?;
        Ok(Self { files, color })
    }

    /// `barbarians_well`: `tribes/buildings/productionsites/barbarians/well/init.lua`.
    fn script(&self, name: &str) -> Option<String> {
        let tribe = WL_TRIBES.iter().find(|t| name.strip_prefix(**t).is_some_and(|rest| rest.starts_with('_')))?;
        let own = &name[tribe.len() + 1..];
        let mut kinds = self.files.list(BUILDINGS).into_iter().filter(|e| e.folder);
        kinds.find_map(|kind| {
            let script = format!("{BUILDINGS}/{}/{tribe}/{own}/init.lua", kind.name);
            self.files.exists(&script).then_some(script)
        })
    }
}

impl Source for Widelands {
    fn building(&self, _tribe: u8, name: &str) -> Option<Portrait> {
        let units = animations(&self.files, &self.script(name)?);
        let units = units.map_err(|e| log::warn!("no picture of {name}: {e}")).ok()?;
        let (_, all) = units.into_iter().find(|u| u.0 == name)?;
        let idle = all.iter().find(|a| a.name == "idle").or(all.first())?;
        let sprites = sheet::sprites(&self.files, idle, Scale::One).map_err(|e| log::warn!("{e}")).ok()?;
        let p = sprites.colored(idle.representative_frame as usize, self.color)?;
        Portrait::of(&[Layer { at: [0, 0], width: p.width, height: p.height, rgba: p.rgba }])
    }

    fn typical(&self, tribe: u8) -> String {
        let tribe = WL_TRIBES.get(usize::from(tribe)).copied().unwrap_or_default();
        format!("{tribe}_headquarters")
    }
}

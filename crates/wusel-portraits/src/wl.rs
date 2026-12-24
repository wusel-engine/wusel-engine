// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands. Reading all its rules takes a while, so only the script of the building that is
//! wanted runs.

use crate::picture::{Layer, Portrait};
use crate::{Source, Who};
use std::path::Path;
use wusel_formats_wl::sheet::{self, Scale};
use wusel_formats_wl::{Files, animations};
use wusel_match::setup::WL_TRIBES;

pub struct Widelands {
    files: Files,
    color: [u8; 3],
}

const BUILDINGS: &str = "tribes/buildings";
const WORKERS: &str = "tribes/workers";
const WARES: &str = "tribes/wares";
const SHIPS: &str = "tribes/ships";

/// `barbarians_well`: the tribe and its own name for it.
pub fn parts(name: &str) -> Option<(&str, &str)> {
    WL_TRIBES.iter().find_map(|t| Some((*t, name.strip_prefix(*t)?.strip_prefix('_')?)))
}

impl Widelands {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let mut files = Files::new();
        files.mount("", folder).map_err(|e| e.to_string())?;
        Ok(Self { files, color })
    }

    /// The thing with this name that the script defines, as it stands there.
    fn idle(&self, script: &str, name: &str) -> Option<Portrait> {
        self.files.exists(script).then_some(())?;
        let units = animations(&self.files, script);
        let units = units.map_err(|e| log::warn!("no picture of {name}: {e}")).ok()?;
        let (_, all) = units.into_iter().find(|u| u.0 == name)?;
        let idle = all.iter().find(|a| a.name == "idle").or(all.first())?;
        let sprites = sheet::sprites(&self.files, idle, Scale::One).map_err(|e| log::warn!("{e}")).ok()?;
        let p = sprites.colored(idle.representative_frame as usize, self.color)?;
        Portrait::of(&[Layer { at: [0, 0], width: p.width, height: p.height, rgba: p.rgba }])
    }
}

impl Source for Widelands {
    /// `barbarians_well`: `tribes/buildings/productionsites/barbarians/well/init.lua`.
    fn building(&mut self, _who: Who, name: &str) -> Option<Portrait> {
        let (tribe, own) = parts(name)?;
        let kinds = self.files.list(BUILDINGS).into_iter().filter(|e| e.folder);
        let mut scripts = kinds.map(|kind| format!("{BUILDINGS}/{}/{tribe}/{own}/init.lua", kind.name));
        scripts.find_map(|script| self.idle(&script, name))
    }

    fn unit(&mut self, _who: Who, name: &str) -> Option<Portrait> {
        let (tribe, own) = parts(name)?;
        if own == "ship" {
            return self.idle(&format!("{SHIPS}/{tribe}/init.lua"), name);
        }
        self.idle(&format!("{WORKERS}/{tribe}/{own}/init.lua"), name)
    }

    fn good(&mut self, _who: Who, name: &str) -> Option<Portrait> {
        // what only one tribe has: `barbarians_bread` in `bread_barbarians`
        let of_tribe = || parts(name).and_then(|(tribe, own)| self.idle(&format!("{WARES}/{own}_{tribe}/init.lua"), name));
        self.idle(&format!("{WARES}/{name}/init.lua"), name).or_else(of_tribe)
    }

    fn typical(&self, tribe: u8) -> String {
        let tribe = WL_TRIBES.get(usize::from(tribe)).copied().unwrap_or_default();
        format!("{tribe}_headquarters")
    }
}

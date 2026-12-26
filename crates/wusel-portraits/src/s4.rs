// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV with the Dark Tribe, also for its tribes by the rules of Settlers III.

use crate::picture::{Layer, Portrait};
use crate::{Source, Who, drawn, guests};
use std::path::Path;
use wusel_formats::defines;
use wusel_formats::gfx::HEADER;
use wusel_formats_s3::contents::{Building, Good, Settler};
use wusel_game::dark::set as dark;
use wusel_looks::equals::Tribe;
use wusel_looks::s4::files::{Files, Set, set};
use wusel_looks::s4::pictures::{self, Paint, Picture};
use wusel_looks::s4_for_s3::{drawings, table};
use wusel_match::setup::DARK_TRIBE;
use wusel_s3::kinds::{BuildingKind, People};

/// Leads far out to the sea.
const BRIDGE: &str = "_FOOTBRIDGE";
/// Side of a settler that looks to the viewer's left; the sides count from the east, clockwise.
const FRONT: u32 = 2;
/// Of a donkey or a ship: to the left.
const LEFT: u32 = 3;
/// The Dark Tribe's flying machine is put together from the layer of the hall where it is made and
/// a rotor among the effects of the add-on.
const HALL_LAYER: u32 = 287;
const ROTORS: (u8, u32) = (37, 11);

/// So many sets of settlers stay open; they are large.
const OPEN: usize = 2;

pub struct Fourth {
    files: Files,
    color: [u8; 3],
    /// The sets of settlers that are open, the last one used comes last.
    settlers: Vec<u8>,
}

impl Fourth {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let files = Files::open(folder).map_err(|e| e.to_string())?;
        Ok(Self { files, color, settlers: Vec::new() })
    }

    /// A picture without its shadow, its point at 0, 0.
    fn layer(&self, picture: Picture) -> Option<Layer> {
        let i = pictures::load(&self.files, picture.id())?;
        let layer = Layer { at: [-i.origin[0], -i.origin[1]], width: i.width, height: i.height, rgba: i.rgba };
        Some(layer.dye(i.player.as_deref(), self.color))
    }

    fn single(&self, picture: Picture) -> Option<Portrait> {
        Portrait::of(&[self.layer(picture)?])
    }

    fn house(&self, tribe: u8, name: &str) -> Option<Portrait> {
        let id = defines::value(defines::BUILDING_TYPES, name)?;
        if tribe != DARK_TRIBE.number {
            return self.building(tribe, id, [255; 3]);
        }
        // its fortress, temple and slave camp have the numbers of other houses, and some wait for
        // pictures of their own: as a match draws them
        let look = dark::look(tribe, u16::try_from(id).ok()?);
        self.building(look.tribe, look.btype.into(), look.tint)
    }

    fn building(&self, tribe: u8, id: i32, tint: [u8; 3]) -> Option<Portrait> {
        let number = set::BUILDINGS.checked_add(tribe)?;
        let gfx = self.files.set(number)?;
        let (_, finished) = gfx.building(u32::try_from(id).ok()?)?;
        let mut all = vec![self.layer(Picture::new(number, finished.first))?];
        // sails, doors, animals: what moves, as it rests
        let info = self.files.data.buildings.get(usize::from(tribe)).and_then(|b| b.get(&id));
        let mut patches: Vec<_> = info.iter().flat_map(|i| &i.patches).filter(|p| p.kind != 2 && p.job > 0).collect();
        patches.sort_by_key(|p| p.slot);
        for p in patches {
            let is_bridge = defines::name(defines::BUILDING_GFX_JOBS_INCL_PATCHES, p.job).is_some_and(|n| n.ends_with(BRIDGE));
            if let Some(frames) = gfx.slot(p.job as u32).filter(|_| !is_bridge) {
                all.extend(self.layer(Picture::new(number, frames.first)));
            }
        }
        let all: Vec<Layer> = all.into_iter().map(|l| l.tint(tint, 1.0)).collect();
        Portrait::of(&all)
    }

    /// The number of the set with the settlers of a tribe.
    fn settlers(&mut self, tribe: u8) -> Option<u8> {
        let number = set::SETTLERS.checked_add(tribe)?;
        self.settlers.retain(|s| *s != number);
        self.settlers.push(number);
        if self.settlers.len() > OPEN {
            self.files.close(self.settlers.remove(0));
        }
        Some(number)
    }

    /// `SETTLER_MILLER`, `VEHICLE_FERRY`.
    fn moving(&mut self, tribe: u8, name: &str) -> Option<Portrait> {
        // (nobody else's file has to be opened for this)
        if guests::only_in_four(name).is_some_and(|t| t != tribe) {
            return None;
        }
        if let Some(id) = defines::value(defines::VEHICLE_TYPES, name) {
            // the first animation of each, as `VEHICLE_FERRY_MOVE`
            let job = defines::VEHICLE_GFX_JOBS.iter().find(|j| id > 0 && j.1.starts_with(name))?.0;
            let number = set::VEHICLES.checked_add(tribe)?;
            let gfx = self.files.set(number)?;
            let frames = [LEFT, FRONT].iter().find_map(|d| gfx.frames(job as u32, *d))?;
            return self.single(Picture::new(number, frames.first));
        }
        if name == "SETTLER_MANACOPTERMASTER" {
            return self.kopter(tribe);
        }
        let id = defines::value(defines::SETTLER_TYPES, name)?;
        let number = self.settlers(tribe)?;
        let gfx = self.files.set(number)?;
        let side = if name == "SETTLER_DONKEY" { LEFT } else { FRONT };
        let job = first_job(gfx, usize::try_from(id).ok()?, side)?;
        self.single(Picture::new(number, gfx.frames(job, side)?.first))
    }

    fn kopter(&self, tribe: u8) -> Option<Portrait> {
        let hall = set::BUILDINGS.checked_add(tribe).filter(|_| tribe == DARK_TRIBE.number)?;
        let gondola = self.files.set(hall)?.slot(HALL_LAYER)?.first;
        // (on the large picture of the hall there is nothing else)
        let gondola = self.single(Picture::new(hall, gondola))?;
        let rotor = || self.single(Picture::new(ROTORS.0, self.files.set(ROTORS.0)?.frames(ROTORS.1, 0)?.first));
        let mut all = Vec::new();
        let (middle, bottom) = (gondola.width as i32 / 2, 12);
        all.push(Layer { at: [-middle, -bottom], width: gondola.width, height: gondola.height, rgba: gondola.rgba });
        if let Some(r) = rotor() {
            all.push(Layer { at: [-(r.width as i32) / 2, -(r.height as i32) / 2], width: r.width, height: r.height, rgba: r.rgba });
        }
        Portrait::of(&all)
    }

    /// One of the settlers of the rules of Settlers III, by the beginning of his animations.
    fn walking(&mut self, tribe: u8, name: &str) -> Option<Portrait> {
        let walk = format!("{name}_WALK");
        let job = defines::value(defines::SETTLER_JOB_PARTS_ANIMATIONS, &walk)?;
        let number = self.settlers(tribe)?;
        let side = if name == "DONKEY" { LEFT } else { FRONT };
        let frames = self.files.set(number)?.frames(u32::try_from(job).ok()?, side)?;
        self.single(Picture::new(number, frames.first))
    }

    fn ware(&self, name: &str, paint: Paint) -> Option<Portrait> {
        let id = u32::try_from(defines::value(defines::GOODS, name)?).ok()?;
        let frames = self.files.set(set::GOODS)?.frames(id, 0)?;
        self.single(Picture::new(set::GOODS, frames.first).paint(paint))
    }
}

/// The first animation of a kind of settlers that shows this side.
fn first_job(gfx: &Set, kind: usize, side: u32) -> Option<u32> {
    let jobs = |offset: &u32| (*offset as usize).checked_sub(HEADER).map(|o| (o / 4) as u32);
    let kinds = &gfx.gfx.sil.as_ref()?.offsets;
    let first = jobs(kinds.get(kind)?)?;
    let last = gfx.gfx.jil.as_ref()?.offsets.len() as u32;
    let end = kinds.iter().filter_map(jobs).filter(|j| *j > first).min().unwrap_or(last);
    (first..end).find(|j| gfx.frames(*j, side).is_some())
}

/// The people that this tribe is by the rules of Settlers III.
fn people(who: Who) -> Option<People> {
    People::ALL.get(usize::from(who.tribe.number)).copied()
}

impl Source for Fourth {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait> {
        if !who.is_guest() {
            return self.house(who.home, name);
        }
        if let Some(own) = guests::four_in_three(name, who.home) {
            return self.house(who.home, own?);
        }
        wusel_s3::data::building(people(who)?, BuildingKind::from_name(name)?)?;
        let tribe = *Tribe::ALL.get(usize::from(who.home))?;
        let found = table::building(Building::from_name(name)?, None, tribe);
        let drawing = drawings::find(found.wanted, tribe).and_then(|d| drawn::house(d.1));
        drawing.or_else(|| self.house(found.tribe as u8, found.name))
    }

    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait> {
        if !who.is_guest() {
            return self.moving(who.home, name);
        }
        if let Some(own) = guests::four_in_three(name, who.home) {
            return self.moving(who.home, own?);
        }
        let tribe = *Tribe::ALL.get(usize::from(who.home))?;
        let kind = Settler::from_name(name)?;
        let is_machine = matches!(kind, Settler::Catapult | Settler::Ballista | Settler::Cannon | Settler::Gong);
        let found = table::settler(kind, tribe);
        // somebody else's trade
        if is_machine || !found.note.is_empty() && found.wanted.is_empty() {
            return None;
        }
        let figure = drawings::figure(found.wanted, tribe).and_then(|(_, who)| {
            drawn::figure(who.tribe, who.walk(None)?, drawn::FRONT, 0, self.color)
        });
        figure.or_else(|| match found.name.starts_with("VEHICLE_") {
            true => self.moving(found.tribe as u8, found.name),
            false => self.walking(found.tribe as u8, found.name),
        })
    }

    fn good(&mut self, who: Who, name: &str) -> Option<Portrait> {
        if !who.is_guest() {
            return self.ware(name, Paint::None);
        }
        if let Some(own) = guests::four_in_three(name, who.home) {
            return self.ware(own?, Paint::None);
        }
        let good = Good::from_name(name)?;
        let own = table::good(good, *Tribe::ALL.get(usize::from(who.home))?)?;
        self.ware(&format!("GOOD_{own}"), table::paint(good))
    }

    fn typical(&self, tribe: u8) -> String {
        if tribe == DARK_TRIBE.number { "BUILDING_DARKTEMPLE" } else { "BUILDING_BIGTEMPLE" }.into()
    }
}

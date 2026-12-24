// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers III, also for its peoples by the rules of Settlers IV.

use crate::picture::{Portrait, layers};
use crate::{Source, Who, drawn, guests};
use std::path::Path;
use wusel_formats::{defines, own};
use wusel_formats_s3::contents::{self, Action, Building, Direction, Good, People, Settler};
use wusel_looks::s3_for_s4::{self, House, figures};
use wusel_view_s3::look::{BuildingInfo, Look, Moment, Parts, SettlerInfo, ShipInfo, ShipLayer};
use wusel_view_s3::s3look::S3Look;

/// What each people throws with, in the order of [`People`].
const MACHINES: [Settler; 4] = [Settler::Catapult, Settler::Ballista, Settler::Cannon, Settler::Gong];

pub struct Third {
    look: S3Look,
    color: [u8; 3],
    /// Whose files are in memory.
    people: Option<People>,
}

impl Third {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let look = S3Look::open(folder).map_err(|e| format!("{e:#}"))?;
        Ok(Self { look, color, people: None })
    }

    /// The people whose pictures are wanted now. Those of all others leave the memory: everybody's
    /// have 100 MB, one people's 20.
    fn people(&mut self, who: Who) -> Option<People> {
        let people = *People::ALL.get(usize::from(who.home))?;
        if self.people.replace(people) != Some(people) {
            self.look.graphics().unload();
        }
        Some(people)
    }

    fn settler(&self, kind: Settler, people: People) -> Option<Portrait> {
        let mut parts = Parts::default();
        if matches!(kind, Settler::Ferry | Settler::CargoShip) {
            let info = ShipInfo { kind, people, direction: Direction::SouthWest, sailing: true };
            for layer in [ShipLayer::Hull, ShipLayer::Sail, ShipLayer::Front] {
                self.look.ship(&info, layer, &mut parts);
            }
        } else {
            let is_animal = matches!(kind, Settler::Donkey | Settler::WhiteflaggedDonkey);
            let direction = if is_animal { Direction::West } else { Direction::SouthWest };
            let info = SettlerInfo { kind, people, action: Action::NoAction, direction, good: Good::NoMaterial, progress: 0.0 };
            self.look.settler(&info, &mut parts).then_some(())?;
        }
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    /// One of our own figures, by its name in Settlers IV.
    fn figure(&self, name: &str, people: People) -> Option<Portrait> {
        let shot = figures::standing(name, people)?;
        drawn::figure(shot.tribe, shot.act, shot.row, shot.frame, self.color)
    }
}

/// Whether a people has settlers of a kind that not all have.
fn has(people: People, kind: Settler) -> bool {
    let place = match kind {
        Settler::Winegrower => Building::Winegrower,
        Settler::Brewer => Building::Brewery,
        Settler::Distiller => Building::Distillery,
        Settler::MeadBrewer => Building::MeadBrewery,
        Settler::RiceFarmer => Building::RiceFarm,
        Settler::Beekeeper => Building::Beekeeping,
        Settler::CharcoalBurner => Building::CharcoalBurner,
        Settler::Alchemist => Building::Laboratory,
        Settler::PowderMaker => Building::PowderMaker,
        _ => return !MACHINES.contains(&kind) || MACHINES[people as usize] == kind,
    };
    contents::building(people, place).is_some()
}

/// Whether a people has such a building.
pub fn is_theirs(people: People, kind: Building) -> bool {
    // (nobody has a mine for stones in this game: matches on maps of Settlers IV add it)
    kind == Building::Stonemine || contents::building(people, kind).is_some()
}

impl Source for Third {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let people = self.people(who)?;
        let House { kind, own } = if who.is_guest() {
            s3_for_s4::building(guests::building_in_four(name, who.tribe.number)?, people)?
        } else {
            House { kind: Building::from_name(name).filter(|b| is_theirs(people, *b))?, own: None }
        };
        let info = BuildingInfo { own, ..BuildingInfo::new(kind, people) };
        let mut parts = Parts::default();
        self.look.building(&info, Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let people = self.people(who)?;
        if !who.is_guest() {
            return self.settler(Settler::from_name(name).filter(|s| has(people, *s))?, people);
        }
        match name {
            "VEHICLE_WARSHIP" => return self.figure("warship", people),
            "VEHICLE_CART" => return self.figure("trade cart", people),
            "VEHICLE_FERRY" => return self.settler(Settler::Ferry, people),
            "VEHICLE_TRANSPORTSHIP" => return self.settler(Settler::CargoShip, people),
            "VEHICLE_WARMACHINE" => return self.settler(MACHINES[people as usize], people),
            _ => {}
        }
        let id = guests::settler_in_four(name, who.tribe.number)?;
        self.figure(name, people).or_else(|| self.settler(s3_for_s4::settler(id, people)?, people))
    }

    fn good(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let good = if who.is_guest() {
            let id = guests::number(defines::GOODS, own::GOODS, name)?;
            s3_for_s4::good(u8::try_from(id).ok()?, self.people(who)?)?
        } else {
            Good::from_name(name)?
        };
        let mut parts = Parts::default();
        self.look.stack(good, 1, &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    /// Each people has another idea of a large temple.
    fn typical(&self, _tribe: u8) -> String {
        Building::BigTemple.name().into()
    }
}

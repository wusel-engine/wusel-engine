// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers II.

use crate::Source;
use crate::picture::{Portrait, layers};
use std::path::Path;
use wusel_formats_s2::content::{Building, Nation};
use wusel_formats_s2::terrain::Landscape;
use wusel_s2::data::BuildingType;
use wusel_view_s2::look::{BuildingInfo, Look, Moment, Own, Parts};
use wusel_view_s2::s2look::S2Look;

/// The building with this name in the rules. Both lists have the same numbers.
pub fn building(name: &str) -> Option<Building> {
    let number = BuildingType::ALL.iter().find(|b| format!("{b:?}") == name).map(|b| *b as usize)?;
    Building::every().find(|b| *b as usize == number)
}

pub struct Second {
    look: S2Look,
    color: [u8; 3],
}

impl Second {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let look = S2Look::open(folder, Landscape::Greenland).map_err(|e| format!("{e:#}"))?;
        Ok(Self { look, color })
    }
}

impl Source for Second {
    fn building(&self, tribe: u8, name: &str) -> Option<Portrait> {
        // (`wusel_match::setup::S2_NATIONS` has the same order)
        let nation = *Nation::ALL.get(usize::from(tribe))?;
        let own = (name == "Charburner").then_some(Own::Charburner);
        let info = BuildingInfo { own, ..BuildingInfo::new(building(name)?, nation) };
        let mut parts = Parts::default();
        self.look.building(&info, Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn typical(&self, _tribe: u8) -> String {
        "Headquarters".into()
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers III.

use crate::Source;
use crate::picture::{Portrait, layers};
use std::path::Path;
use wusel_formats_s3::contents::{Building, People};
use wusel_view_s3::look::{BuildingInfo, Look, Moment, Parts};
use wusel_view_s3::s3look::S3Look;

pub struct Third {
    look: S3Look,
    color: [u8; 3],
}

impl Third {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let look = S3Look::open(folder).map_err(|e| format!("{e:#}"))?;
        Ok(Self { look, color })
    }
}

impl Source for Third {
    fn building(&self, tribe: u8, name: &str) -> Option<Portrait> {
        let people = *People::ALL.get(usize::from(tribe))?;
        let info = BuildingInfo::new(Building::from_name(name)?, people);
        let mut parts = Parts::default();
        self.look.building(&info, Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    /// Each people has another idea of a large temple.
    fn typical(&self, _tribe: u8) -> String {
        Building::BigTemple.name().into()
    }
}

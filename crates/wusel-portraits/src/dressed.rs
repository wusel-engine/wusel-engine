// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers II and III in the pictures of Settlers IV, as their matches show them to whoever wants
//! that.

use crate::picture::{Portrait, layers};
use crate::{Source, Who, s2};
use std::path::Path;
use std::sync::Arc;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::contents::{self, Action, Building, Direction, Good, People, Settler};
use wusel_looks::s4::S4Look;
use wusel_looks::s4_for_s3::{self, table::tribe_for};
use wusel_view_s3::look::{BuildingInfo, Look, Moment, Parts, SettlerInfo};
use wusel_view_s3::s3look::S3Look;

/// `four`: the folder of Settlers IV.
pub fn second(four: &Path, color: [u8; 3]) -> Result<s2::Second, String> {
    let look = S4Look::open(four, Landscape::Greenland, None).map_err(|e| e.to_string())?;
    Ok(s2::Second::with(look, color))
}

pub struct Third {
    source: Arc<s4_for_s3::Source>,
    /// Of the people somebody asked for last.
    look: Option<(People, s4_for_s3::S4Look)>,
    color: [u8; 3],
}

impl Third {
    /// `three`: the folder of Settlers III, whose sites are the measure.
    pub fn open(three: &Path, four: &Path, color: [u8; 3]) -> Result<Self, String> {
        let original = S3Look::open(three).map_err(|e| format!("{e:#}"))?;
        // (nobody goes in and out here)
        let source = s4_for_s3::Source::open(four, Arc::new(original), |_, _| None).map_err(|e| e.to_string())?;
        Ok(Self { source, look: None, color })
    }

    fn look(&mut self, who: Who) -> Option<(People, &s4_for_s3::S4Look)> {
        let people = *People::ALL.get(usize::from(who.home))?;
        if self.look.as_ref().is_none_or(|l| l.0 != people) {
            self.look = Some((people, s4_for_s3::S4Look::new(self.source.clone(), tribe_for(people))));
        }
        self.look.as_ref().map(|l| (l.0, &l.1))
    }
}

impl Source for Third {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let color = self.color;
        let (people, look) = self.look(who)?;
        let kind = Building::from_name(name).filter(|b| contents::building(people, *b).is_some())?;
        let mut parts = Parts::default();
        look.building(&BuildingInfo::new(kind, people), Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(look, parts, color))
    }

    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let color = self.color;
        let (people, look) = self.look(who)?;
        let kind = Settler::from_name(name).filter(|k| !matches!(k, Settler::Ferry | Settler::CargoShip))?;
        let is_animal = matches!(kind, Settler::Donkey | Settler::WhiteflaggedDonkey);
        let direction = if is_animal { Direction::West } else { Direction::SouthWest };
        let info = SettlerInfo { kind, people, action: Action::NoAction, direction, good: Good::NoMaterial, progress: 0.0 };
        let mut parts = Parts::default();
        look.settler(&info, &mut parts).then_some(())?;
        Portrait::of(&layers!(look, parts, color))
    }

    fn good(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let color = self.color;
        let (_, look) = self.look(who)?;
        let mut parts = Parts::default();
        look.stack(Good::from_name(name)?, 1, &mut parts).then_some(())?;
        Portrait::of(&layers!(look, parts, color))
    }

    fn typical(&self, _tribe: u8) -> String {
        Building::BigTemple.name().into()
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers I. Its matches run by the rules of Settlers II, so things have the names of those.

use crate::picture::{Portrait, layers};
use crate::{Source, Who, s2};
use std::path::Path;
use std::sync::Arc;
use wusel_formats_s1::{Game, Language};
use wusel_formats_s2::content::Nation;
use wusel_looks::s1::S1Look;
use wusel_view_s2::look::{BuildingInfo, GoodPlace, Look, Moment, Parts};

pub struct First {
    look: S1Look,
    color: [u8; 3],
}

impl First {
    pub fn open(folder: &Path, color: [u8; 3]) -> Result<Self, String> {
        let game = Game::open(folder).map_err(|e| e.to_string())?;
        // the pictures are the same in all languages, but some copies have only one of them
        let mut archives = Language::ALL.iter().map(|l| game.archive(*l));
        let archive = archives.find_map(Result::ok).ok_or("no archive with pictures")?;
        let look = S1Look::new(Arc::new(archive)).map_err(|e| e.to_string())?;
        Ok(Self { look, color })
    }
}

impl Source for First {
    fn building(&mut self, _who: Who, name: &str) -> Option<Portrait> {
        let info = BuildingInfo::new(s2::building(name)?, Nation::Romans);
        let mut parts = Parts::default();
        self.look.building(&info, Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn unit(&mut self, _who: Who, name: &str) -> Option<Portrait> {
        let info = s2::standing(s2::person(name)?, Nation::Romans);
        let mut parts = Parts::default();
        self.look.settler(&info, Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn good(&mut self, _who: Who, name: &str) -> Option<Portrait> {
        let mut parts = Parts::default();
        self.look.good(s2::good(name)?, GoodPlace::Icon, &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    /// The castle.
    fn typical(&self, _tribe: u8) -> String {
        "Headquarters".into()
    }
}

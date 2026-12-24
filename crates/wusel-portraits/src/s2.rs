// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers II.

use crate::picture::{Portrait, layers};
use crate::{Source, Who};
use std::path::Path;
use wusel_formats_s2::content::{self, Building, Nation};
use wusel_formats_s2::terrain::Landscape;
use wusel_s2::data::{self, BuildingType};
use wusel_s2::numbers::SHIP;
use wusel_view_s2::look::{BuildingInfo, Direction, GoodPlace, Look, Moment, Own, Parts, Person, Pose, SettlerInfo, ShipInfo};
use wusel_view_s2::s2look::S2Look;

/// The building with this name in the rules. Both lists have the same numbers.
pub fn building(name: &str) -> Option<Building> {
    let number = BuildingType::ALL.iter().find(|b| format!("{b:?}") == name).map(|b| *b as usize)?;
    Building::every().find(|b| *b as usize == number)
}

pub fn good(name: &str) -> Option<content::Good> {
    let number = data::Good::ALL.iter().find(|g| format!("{g:?}") == name).map(|g| *g as usize)?;
    content::Good::every().find(|g| *g as usize == number)
}

pub fn person(name: &str) -> Option<Person> {
    let job = data::Job::ALL.into_iter().find(|j| format!("{j:?}") == name)?;
    Some(match job {
        data::Job::PackDonkey => Person::Donkey,
        data::Job::BoatCarrier => Person::Boat,
        data::Job::Helper => Person::Carrier { fat: false },
        _ => Person::Worker(content::Job::every().find(|j| *j as usize == job as usize)?),
    })
}

/// Somebody who does nothing.
pub fn standing(person: Person, nation: Nation) -> SettlerInfo {
    SettlerInfo { person, nation, carrying: None, direction: Direction::SouthWest, pose: Pose::Stand, armored: false, clothes: None, load: None }
}

/// A finished one, with nobody in it.
pub fn house(name: &str, nation: Nation) -> Option<BuildingInfo> {
    let own = (name == "Charburner").then_some(Own::Charburner);
    Some(BuildingInfo { own, ..BuildingInfo::new(building(name)?, nation) })
}

pub fn sailing(nation: Nation) -> ShipInfo {
    ShipInfo { nation, direction: Direction::SouthWest, sailing: true, loaded: false, expedition: false }
}

/// Every nation has shields of its own.
pub fn good_of(name: &str, nation: Nation) -> Option<content::Good> {
    Some(match (good(name)?, nation) {
        (content::Good::ShieldRomans, Nation::Vikings) => content::Good::ShieldVikings,
        (content::Good::ShieldRomans, Nation::Japanese) => content::Good::ShieldJapanese,
        (content::Good::ShieldRomans, Nation::Africans) => content::Good::ShieldAfricans,
        (good, _) => good,
    })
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

/// (`wusel_match::setup::S2_NATIONS` has the same order.)
fn nation(who: Who) -> Option<Nation> {
    Nation::ALL.get(usize::from(who.home)).copied()
}

impl Source for Second {
    fn building(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let info = house(name, nation(who)?)?;
        let mut parts = Parts::default();
        self.look.building(&info, Moment::default(), &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn unit(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let nation = nation(who)?;
        let mut parts = Parts::default();
        let is_there = if name == SHIP {
            self.look.ship(&sailing(nation), Moment::default(), &mut parts)
        } else {
            self.look.settler(&standing(person(name)?, nation), Moment::default(), &mut parts)
        };
        is_there.then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn good(&mut self, who: Who, name: &str) -> Option<Portrait> {
        let good = good_of(name, nation(who)?)?;
        let mut parts = Parts::default();
        self.look.good(good, GoodPlace::Icon, &mut parts).then_some(())?;
        Portrait::of(&layers!(self.look, parts, self.color))
    }

    fn typical(&self, _tribe: u8) -> String {
        "Headquarters".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The numbers of both lists are the same, and so must be what they mean.
    #[test]
    fn everything_of_the_rules_has_its_like() {
        for b in BuildingType::ALL.into_iter().filter(|b| *b != BuildingType::Unused) {
            assert!(building(&format!("{b:?}")).is_some(), "{b:?}");
        }
        for g in data::Good::ALL {
            assert_eq!(good(&format!("{g:?}")).map(|g| format!("{g:?}")), Some(format!("{g:?}")));
        }
        for j in data::Job::ALL {
            let found = person(&format!("{j:?}")).unwrap_or_else(|| panic!("{j:?}"));
            let is_same = match found {
                // (spelled in two ways)
                Person::Worker(k) => format!("{k:?}") == format!("{j:?}") || j == data::Job::Planner,
                _ => true,
            };
            assert!(is_same, "{j:?} is {found:?}");
        }
    }
}

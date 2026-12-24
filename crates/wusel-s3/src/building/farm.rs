// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The animals of pig and donkey farms. They live in their building and are
//! no movables; a donkey becomes one when it is grown.

use super::{Building, Part};
use crate::arena::BuildingId;
use crate::geo::{Pos, rings};
use crate::ground::Standing;
use crate::kinds::{BuildingKind, MovableKind};
use crate::movable::{Movable, cargo};
use crate::state::{State, World};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Animal {
    /// Since when it is here.
    pub since: u32,
    /// The last meal of a donkey, and how many it had.
    fed: u32,
    pub meals: u8,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Farm {
    /// One for each place in `BuildingData::animals`; those at the end may be
    /// missing.
    animals: Vec<Option<Animal>>,
}

impl Farm {
    fn get(&self, place: usize) -> Option<&Animal> {
        self.animals.get(place)?.as_ref()
    }

    fn put(&mut self, place: usize, animal: Option<Animal>) {
        if self.animals.len() <= place {
            self.animals.resize(place + 1, None);
        }
        self.animals[place] = animal;
    }
}

impl Building {
    /// The animals of a farm: pigs or donkeys, and where they stand.
    pub fn animals(&self) -> impl Iterator<Item = (MovableKind, Pos, &Animal)> {
        let kind = if self.kind == BuildingKind::DonkeyFarm { MovableKind::Donkey } else { MovableKind::PigFarmer };
        let farm = match &self.part {
            Part::Farm(farm) => Some(farm),
            _ => None,
        };
        let places = self.data().animals.iter().enumerate();
        places.filter_map(move |(i, &at)| Some((kind, self.pos.plus(at), farm?.get(i)?)))
    }
}

fn farm<'a>(s: &'a State, id: BuildingId) -> Option<(&'a Farm, usize)> {
    let b = s.buildings.get(id)?;
    match &b.part {
        Part::Farm(farm) => Some((farm, b.data().animals.len())),
        _ => None,
    }
}

fn put(w: &mut World<'_>, id: BuildingId, place: usize, animal: Option<Animal>) {
    if let Some(Part::Farm(farm)) = w.s.buildings.get_mut(id).map(|b| &mut b.part) {
        farm.put(place, animal);
    }
}

// --- pigs ---

/// The place of a pig that can be slaughtered.
pub(crate) fn grown_pig(s: &State, id: BuildingId) -> Option<u8> {
    let (farm, places) = farm(s, id)?;
    let is_grown = |a: &Animal| s.now.saturating_sub(a.since) > s.numbers.pig_growth;
    (0..places).find(|&i| farm.get(i).is_some_and(is_grown)).map(|i| i as u8)
}

pub(crate) fn free_place(s: &State, id: BuildingId) -> Option<u8> {
    let (farm, places) = farm(s, id)?;
    (0..places).find(|&i| farm.get(i).is_none()).map(|i| i as u8)
}

pub(crate) fn put_pig(w: &mut World<'_>, id: BuildingId, place: u8) {
    let since = w.s.now;
    put(w, id, place as usize, Some(Animal { since, fed: since, meals: 0 }));
}

pub(crate) fn take_pig(w: &mut World<'_>, id: BuildingId, place: u8) {
    put(w, id, place as usize, None);
}

// --- donkeys ---

/// Whether so many donkeys of the player have nothing to do that the farm rests.
fn has_enough_donkeys(w: &World<'_>, id: BuildingId) -> bool {
    let enough = w.s.numbers.donkeys_idle as usize;
    let Some(player) = w.s.buildings.get(id).map(|b| b.player).filter(|_| enough > 0) else { return false };
    let is_idle = |m: &&Movable| m.player == player && m.kind == MovableKind::Donkey && cargo::is_free(m);
    w.s.movables.iter().filter(is_idle).take(enough).count() == enough
}

/// Feeds the first donkey that is hungry, or begins with a new one. False when
/// all of them have eaten. A grown donkey leaves the farm.
pub(crate) fn feed_donkey(w: &mut World<'_>, id: BuildingId) -> bool {
    if has_enough_donkeys(w, id) {
        return false;
    }
    let (now, digests) = (w.s.now, w.s.numbers.donkey_growth);
    let Some((farm, places)) = farm(w.s, id) else { return false };
    let is_hungry = |a: &Animal| now.saturating_sub(a.fed) >= digests;
    let Some(place) = (0..places).find(|&i| farm.get(i).is_none_or(is_hungry)) else { return false };
    let animal = match farm.get(place) {
        Some(a) => Animal { fed: now, meals: a.meals.saturating_add(1), ..*a },
        None => Animal { since: now, fed: now, meals: 0 },
    };
    if animal.meals < w.s.numbers.donkey_meals {
        put(w, id, place, Some(animal));
        return true;
    }
    let Some(b) = w.s.buildings.get(id) else { return false };
    let (player, at) = (b.player, b.pos.plus(b.data().animals[place]));
    let is_free = |p: &Pos| w.g.inside(*p) && !w.g.is_blocked(*p) && w.g.standing(*p) == Standing::Nobody;
    // without a free place it waits for the next meal
    if let Some(p) = rings(at, 0, 8).find(is_free) {
        put(w, id, place, None);
        let donkey = w.add_movable(MovableKind::Donkey, player, p);
        w.ask_to_leave(donkey);
        w.made(donkey);
    }
    true
}

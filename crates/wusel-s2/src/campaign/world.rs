// Copyright (C) Michael Ott and the Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6,
// data/RTTR/campaigns/world/*.lua
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The nine continents of the Mission CD, in any order. Nothing happens on the way; a
//! continent is won when nobody else owns land there. The game has no script for them.

use super::Character::{self, *};
use super::{Campaign, Event, Mission, MissionId, Seat, Trigger};

const fn seat(character: Character, friends: &'static [u8]) -> Seat {
    Seat { character, friends, hq: None, houses: &[], stock: None }
}

/// `ONGAME`: "You rule this continent!"
static EVENTS: [Event; 1] = [Event::new(1, &[Trigger::AllLand]).says(581).wins()];

const fn continent(number: u8, name: &'static str, map: &'static str, seats: &'static [Seat]) -> Mission {
    Mission {
        id: MissionId { campaign: Campaign::World, number },
        name,
        map,
        seats,
        forbidden: &[],
        animals: &[],
        gate: None,
        barriers: &[],
        tent: false,
        events: &EVENTS,
    }
}

#[rustfmt::skip]
pub static MISSIONS: [Mission; 9] = [
    continent(1, "europe", "DATA/MAPS2/EUROPE.WLD", &[
        seat(Octavius, &[]),
        seat(Knut, &[2, 3, 4, 5]),
        seat(Olof, &[1, 3, 4, 5]),
        seat(Brutus, &[1, 2, 4, 5]),
        seat(Julius, &[1, 2, 3, 5]),
        seat(Erik, &[1, 2, 3, 4]),
    ]),
    continent(2, "namerica", "DATA/MAPS2/NAMERICA.WLD", &[
        seat(Octavius, &[]),
        seat(Knut, &[2]),
        seat(Olof, &[1]),
    ]),
    continent(3, "samerica", "DATA/MAPS2/SAMERICA.WLD", &[
        seat(Octavius, &[]),
        seat(Shaka, &[2]),
        seat(Todo, &[1]),
    ]),
    continent(4, "green", "DATA/MAPS2/GREEN.WLD", &[
        seat(Octavius, &[]),
        seat(Olof, &[]),
    ]),
    continent(5, "africa", "DATA/MAPS2/AFRICA.WLD", &[
        seat(Octavius, &[]),
        seat(Shaka, &[2, 3]),
        seat(Todo, &[1, 3]),
        seat(MngaTscha, &[1, 2]),
    ]),
    continent(6, "nasia", "DATA/MAPS2/NASIA.WLD", &[
        seat(Octavius, &[]),
        seat(Yamauchi, &[2, 3]),
        seat(Tsunami, &[1, 3]),
        seat(Hakirawashi, &[1, 2]),
    ]),
    continent(7, "sasia", "DATA/MAPS2/SASIA.WLD", &[
        seat(Octavius, &[]),
        seat(Tsunami, &[2]),
        seat(Yamauchi, &[1]),
    ]),
    continent(8, "japan", "DATA/MAPS2/JAPAN.WLD", &[
        seat(Octavius, &[]),
        seat(Tsunami, &[]),
    ]),
    continent(9, "austra", "DATA/MAPS2/AUSTRA.WLD", &[
        seat(Octavius, &[]),
        seat(Todo, &[]),
    ]),
];

/// The picture of a continent, by its number.
pub(super) fn picture(number: u8) -> &'static str {
    const PICTURES: [&str; 9] =
        ["EUROPE", "NAMERICA", "SAMERICA", "GREEN", "AFRICA", "NASIA", "SASIA", "JAPAN", "AUSTRA"];
    PICTURES.get(usize::from(number).wrapping_sub(1)).copied().unwrap_or(PICTURES[0])
}

// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Tests with small worlds that look at the insides, most of them after the tests of Return
//! to the Roots, with the numbers from there. Tests that only use what everybody can use are
//! in `tests/`.
//!
//! All of them go at the pace of Return to the Roots; [`pace`] has those for the original's.

mod addons;
mod borders;
mod campaign;
mod colony;
mod crowd;
mod guests;
mod mistakes;
mod pace;
mod paths;
mod peace;
mod quality;
mod queries;
mod roads;
mod sandbox;
mod scripted;
mod sea;
mod sea_war;
mod settlers;
mod stock;
mod trade;
mod trades;
mod troops;
mod war;

use crate::{Players, State};
use crate::arena::ObjId;
use crate::commands::{Command, Refused};
use crate::data::{BuildingType, Nation, Quality, RANKS};
use crate::geometry::{Dir, Pt, Size};
use crate::ground::{Land, S2Ground, Surface};
use crate::settings::{Options, Pace, PlayerSetup, Settings};

/// The rules of Return to the Roots without add-ons.
fn roots() -> Options {
    Options { pace: Pace::Roots, ..Options::default() }
}

fn settings() -> Settings {
    Settings { options: roots(), ..Settings::default() }
}

/// Flat meadow without players' buildings.
fn meadow(w: u16, h: u16, players: usize) -> State {
    let players = vec![PlayerSetup::human(Nation::Romans); players];
    let land = Land::S2(S2Ground::flat(Size::new(w, h), Surface::MEADOW));
    let mut state = State::new(land, &players, settings()).unwrap();
    for p in state.world.size().points() {
        state.update_quality(p);
    }
    state
}

/// One player whose empty headquarters is in the middle.
fn one_player(w: u16, h: u16) -> (State, Pt) {
    let mut state = meadow(w, h, 1);
    let hq = Pt::new(w / 2, h / 2);
    empty_headquarters(&mut state, 0, hq);
    (state, hq)
}

/// Two players next to each other; both know their place.
fn two_players(w: u16, h: u16) -> (State, [Pt; 2]) {
    let mut state = meadow(w, h, 2);
    let places = [Pt::new(w / 4, h / 2), Pt::new(w / 4 + w / 2, h / 2)];
    for (player, hq) in places.into_iter().enumerate() {
        empty_headquarters(&mut state, player as u8, hq);
    }
    (state, places)
}

fn empty_headquarters(state: &mut State, player: u8, at: Pt) -> ObjId {
    let id = put(state, player, BuildingType::Headquarters, at);
    for p in state.world.size().points() {
        state.update_quality(p);
    }
    id
}

/// A finished building, as if it had always been there.
fn put(state: &mut State, player: u8, typ: BuildingType, at: Pt) -> ObjId {
    state.destroy_at(at);
    let id = state.new_building(typ, at, player, Nation::Romans);
    state.update_quality_around(at);
    id
}

fn order(state: &mut State, command: Command) -> Result<(), Refused> {
    state.command(0, &command)
}

/// A warehouse keeps no soldiers back.
fn no_reserve(state: &mut State, at: Pt) {
    for rank in 0..RANKS as u8 {
        order(state, Command::Reserve { at, rank, count: 0 }).unwrap();
    }
}

fn road(state: &mut State, from: Pt, dir: Dir, steps: usize) -> Result<(), Refused> {
    order(state, Command::BuildRoad { from, route: vec![dir; steps], boats: false })
}

fn right(p: Pt, by: u16) -> Pt {
    Pt::new(p.x + by, p.y)
}

/// Lets `max` frames pass at most, until something is true; answers how many it took.
#[track_caller]
fn run_until(state: &mut State, max: u32, done: impl Fn(&State) -> bool) -> u32 {
    for frame in 0..=max {
        if done(state) {
            return frame;
        }
        run(state, 1);
    }
    panic!("not within {max} frames");
}

#[track_caller]
fn run(state: &mut State, frames: u32) {
    for _ in 0..frames {
        state.step();
        let faults = state.check();
        assert!(faults.is_empty(), "frame {}:\n{}", state.now(), faults.join("\n"));
    }
}

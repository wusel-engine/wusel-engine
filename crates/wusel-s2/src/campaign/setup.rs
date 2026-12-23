// Copyright (C) 2005 - 2025 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The start of a mission.

use super::{Goods, Mission, Outcome, Place, Preset, Progress, Seat, Trigger};
use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, RANKS};
use crate::geometry::{Dir, Pt};
use crate::loader::LoadError;
use crate::object::Kind;
use crate::opening::connect;
use crate::player::Stock;
use crate::settings::{Control, Exploration, Options, PlayerSetup, Settings};
use wusel_formats_s2::Map;
use wusel_stats::Changes;

/// The team of allied computer players.
const TEAM: u8 = 1;

/// Starts a mission on its map, always with the usual numbers. The first text comes with the
/// first frame.
pub fn start(map: &Map, mission: &Mission, preset: Preset, seed: u64) -> Result<State, LoadError> {
    start_with(map, mission, preset.options(), seed)
}

/// The same with rules put together by the player.
pub fn start_with(map: &Map, mission: &Mission, options: Options, seed: u64) -> Result<State, LoadError> {
    let inside = |(x, y): Place| x < map.header.width && y < map.header.height;
    if !places(mission).all(inside) {
        return Err(LoadError::OtherMap);
    }
    let players: Vec<_> = (0..mission.seats.len()).map(|i| player(mission.seats, i)).collect();
    let settings = Settings {
        exploration: Exploration::Classic,
        // The events say who has won.
        objective: crate::settings::Objective::None,
        shared_view: false,
        seed,
        options,
        ..Settings::default()
    };
    let on_map = map.start_positions();
    let headquarters = |(i, seat): (usize, &Seat)| {
        let at = seat.hq.or(on_map.get(i).copied().flatten());
        at.map(Pt::from)
    };
    let headquarters: Vec<_> = mission.seats.iter().enumerate().map(headquarters).collect();
    let mut state = State::from_map_at(map, &headquarters, &players, settings, &Changes::default())?;
    state.begin_mission(mission);
    Ok(state)
}

/// Every place the script names.
fn places(mission: &Mission) -> impl Iterator<Item = Place> {
    let events = mission.events.iter().flat_map(|e| e.when).filter_map(|when| match *when {
        Trigger::Occupied(at) | Trigger::Explored(at) => Some(at),
        _ => None,
    });
    let houses = mission.seats.iter().flat_map(|s| s.houses).map(|&(_, at)| at);
    let headquarters = mission.seats.iter().filter_map(|s| s.hq);
    let animals = mission.animals.iter().map(|&(_, _, at)| at);
    events.chain(headquarters).chain(houses).chain(animals).chain(mission.gate)
}

fn player(seats: &[Seat], i: usize) -> PlayerSetup {
    let seat = &seats[i];
    let names = |a: &Seat, b: usize| a.friends.contains(&(b as u8));
    let has_ally = (1..seats.len()).any(|other| other != i && names(seat, other) && names(&seats[other], i));
    PlayerSetup {
        control: if i == 0 { Control::Human } else { Control::Computer },
        nation: seat.character.nation(),
        team: (i > 0 && has_ally).then_some(TEAM),
        first: None,
    }
}

impl State {
    /// Is this one of the places the computer players of the mission stay away from? The rules
    /// let them build there; to heed it is up to them, as in Return to the Roots.
    pub fn behind_barrier(&self, p: Pt) -> bool {
        let mission = self.mission.as_ref().and_then(|progress| progress.id.mission());
        let barriers = mission.map_or(&[][..], |mission| mission.barriers);
        barriers.iter().any(|&(radius, at)| self.world.size().distance(p, at.into()) <= u32::from(radius))
    }

    /// The match has just begun; everybody has a headquarters.
    pub(crate) fn begin_mission(&mut self, mission: &Mission) {
        self.mission = Some(Progress {
            id: mission.id,
            outcome: Outcome::Open,
            history: Vec::new(),
            met: Vec::new(),
            contacts: Vec::new(),
            found: Vec::new(),
        });
        for (player, seat) in mission.seats.iter().enumerate() {
            let player = player as u8;
            if let Some(stock) = &seat.stock
                && let Some(&hq) = self.player(player).warehouses.first()
            {
                self.fill_headquarters(hq, stock);
            }
            for &(typ, at) in seat.houses {
                self.put_up(player, typ, at.into());
            }
            // Roads come last, they would take the ground of the next house.
            for &(_, at) in seat.houses {
                connect(self, player, self.world.next(at.into(), Dir::SE));
            }
        }
        for player in &mut self.players {
            player.forbidden = mission.forbidden.to_vec();
        }
        for &(species, count, at) in mission.animals {
            for _ in 0..count {
                self.spawn_animal(at.into(), species);
            }
        }
    }

    /// Takes away what is there by the settings and puts in what the script says.
    fn fill_headquarters(&mut self, id: ObjId, stock: &Goods) {
        let player = self.node(id).player;
        let warehouse = self.warehouse_mut(id);
        warehouse.visual = Stock::default();
        warehouse.real = Stock::default();
        warehouse.reserve = [0; RANKS];
        warehouse.reserve_armored = [0; RANKS];
        self.player_mut(player).stock = Stock::default();
        self.stop_recruiting_if_needed(id);
        self.add_to_stock(id, stock.goods, stock.people);
    }

    /// A finished building.
    fn put_up(&mut self, player: u8, typ: BuildingType, at: Pt) {
        let taken = |s: &Self, p: Pt| {
            s.world.on_road(p)
                || s.object_at(p).is_some_and(|id| {
                    matches!(s.get(id).kind, Kind::Flag(_) | Kind::Site(_) | Kind::Building(_) | Kind::Extension(_))
                })
        };
        if taken(self, at) {
            return;
        }
        self.destroy_at(at);
        let nation = self.player(player).nation;
        self.new_building(typ, at, player, nation);
        self.update_quality_around(at);
    }
}

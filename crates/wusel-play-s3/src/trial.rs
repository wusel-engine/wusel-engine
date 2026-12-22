// SPDX-License-Identifier: GPL-3.0-or-later

//! Invented worlds, for tests and for trying things out without a map.

use wusel_formats_s3::map::StartGoods;
use wusel_s3::building::trade::{Amount, WAYPOINTS};
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, rings};
use wusel_s3::ground::{Crop, Ground};
use wusel_s3::kinds::{Good, Landscape, MovableKind, People, Resource};
use wusel_s3::land::{S3Ground, Tile};
use wusel_s3::load::start_with_tower;
use wusel_s3::opening::Settlement;
use wusel_s3::player::Player;
use wusel_s3::state::{Options, State};
use wusel_s3::{battle, kinds::BuildingKind};

/// Where the players of a world of this size live: in rows, all with the same
/// room.
fn homes(size: (i32, i32), count: usize) -> Vec<Pos> {
    let count = count.max(1) as i32;
    let columns = (1..=count).find(|c| c * c >= count).unwrap_or(1);
    let rows = (count + columns - 1) / columns;
    let place = |i: i32| Pos::new((2 * (i % columns) + 1) * size.0 / (2 * columns), (2 * (i / columns) + 1) * size.1 / (2 * rows));
    (0..count).map(place).collect()
}

/// Meadows with woods and stones; everybody has a mountain in the east and a
/// lake in the west. Each player begins with a tower.
pub fn meadow(size: (i32, i32), peoples: &[People], options: Options) -> State {
    let homes = homes(size, peoples.len());
    let near = |p: Pos, dx: i32, dy: i32| homes.iter().map(|h| h.plus((dx, dy)).distance(p)).min().unwrap_or(i32::MAX);
    let land = S3Ground::new(size.0, size.1, 5, |p| {
        let (mountain, lake) = (near(p, 34, 4), near(p, -34, -4));
        let ores = [Resource::Coal, Resource::IronOre, Resource::GoldOre, Resource::Gemstone, Resource::Brimstone];
        let ore = ores[(p.x / 5 + p.y / 5) as usize % ores.len()];
        let hill = ((p.x as f32 / 9.0).sin() + (p.y as f32 / 7.0).cos() + 2.0) as u8;
        let plain = Tile { height: 8 + hill, ..Tile::default() };
        match (mountain, lake) {
            (0..=9, _) => {
                let height = plain.height + 2 * (10 - mountain) as u8;
                Tile { landscape: Landscape::Mountain, height, resource: ore, amount: 60 }
            }
            (10, _) => Tile { landscape: Landscape::MountainBorder, ..plain },
            (11, _) => Tile { landscape: Landscape::MountainBorderOuter, ..plain },
            (_, 0..=9) => {
                let depths = [Landscape::Water1, Landscape::Water2, Landscape::Water3, Landscape::Water4];
                let landscape = depths[(9 - lake).clamp(0, 3) as usize];
                Tile { landscape, height: 6, resource: Resource::Fish, amount: 40 }
            }
            (_, 10 | 11) => Tile { landscape: Landscape::Sand, height: 7, ..plain },
            _ => plain,
        }
    });
    let mut players: Vec<Player> = peoples.iter().enumerate().map(|(i, &p)| Player::new(p, i as u8)).collect();
    players.iter_mut().zip(&homes).for_each(|(p, &home)| p.start = home);
    let mut state = State::new(land, players, options, 7);
    state.with(|w| {
        for player in 0..peoples.len() as u8 {
            start_with_tower(w, player, StartGoods::High);
        }
        for y in 0..size.1 {
            for x in 0..size.0 {
                let p = Pos::new(x, y);
                let dice = (x as u32).wrapping_mul(0x9e37_79b1).wrapping_add((y as u32).wrapping_mul(0x85eb_ca77)) >> 7;
                if near(p, 0, 0) < 12 {
                    continue;
                }
                // Trees and stones stand in groups.
                match (x / 17 + y / 13) % 4 {
                    0 if dice.is_multiple_of(9) && w.g.can_plant(p, Crop::Tree) => _ = w.g.plant(p, Crop::Tree, 0),
                    2 if dice.is_multiple_of(37) && w.g.can_plant(p, Crop::Stone) => _ = w.g.plant(p, Crop::Stone, 0),
                    _ => {}
                }
            }
        }
    });
    state
}

/// Players who build by themselves, see [`Settlement`]. They are no computer
/// players: nobody goes on when everything stands.
#[derive(Default)]
pub struct Builders {
    all: Vec<Settlement>,
    /// Everybody has so many soldiers from the start and sends them out.
    pub is_war: bool,
}

impl Builders {
    /// `war`: soldiers for each player.
    pub fn new(state: &mut State, war: usize) -> Self {
        let all = state.players.iter().enumerate().filter(|(_, p)| p.playing);
        let all = all.map(|(i, p)| Settlement::new(i as u8, p.people)).collect();
        for player in 0..state.players.len() as u8 {
            if war > 0 {
                state.with(|w| battle::muster(w, player, war));
            }
        }
        Self { all, is_war: war > 0 }
    }

    /// Before each step of the rules.
    pub fn go_on(&mut self, state: &mut State) {
        if state.now.is_multiple_of(Settlement::PERIOD) {
            self.all.iter_mut().for_each(|s| s.turn(state));
        }
        if self.is_war && state.now % 20_000 == 5_000 {
            battle::march(state);
        }
    }
}

/// Some carriers become units of another kind. Returns whether they did.
pub fn train(state: &mut State, player: u8, to: MovableKind, count: u16) -> bool {
    let at = state.players[player as usize].start;
    state.apply(player, &Command::Convert { from: MovableKind::Bearer, to, count, at }).is_ok()
}

/// Builds something at the nearest place around the start.
pub fn build(state: &mut State, player: u8, kind: BuildingKind) -> Option<Pos> {
    let at = wusel_s3::opening::best_site(state.read()?, player, kind)?;
    state.apply(player, &Command::Build { kind, at }).ok()?;
    Some(at)
}

/// Every market place and harbour sends planks to a place near the start.
pub fn trade(state: &mut State) {
    let places: Vec<_> = state.buildings.iter().filter(|b| b.is_finished() && b.trade().is_some()).map(|b| (b.player, b.id)).collect();
    for (player, building) in places {
        let start = state.players[player as usize].start;
        let at = rings(start, 6, 12).find(|&p| state.land().is_some_and(|l| !l.is_blocked(p)));
        let _ = state.apply(player, &Command::SetWaypoint { building, number: WAYPOINTS as u8 - 1, at });
        let _ = state.apply(player, &Command::OrderTrade { building, good: Good::Plank, amount: Amount::Unlimited });
    }
}

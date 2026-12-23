// SPDX-License-Identifier: GPL-3.0-or-later

//! Beginning somewhere else than the map says, and the land before anybody is there.
//!
//! A map puts down buildings, settlers and goods for its players, or it leaves the start to the
//! script `StartResources`. Whoever begins elsewhere gets what that script gives; what the map
//! has for him stays away, as if he had never been there.

use crate::game::Game;
use crate::grid::{DIRS, Pos};
use crate::military::bt;
use crate::rules::Rules;
use crate::script::{GameSetup, Slot};
use crate::world::{World, flag, ground};
use std::sync::Arc;
use wusel_formats::gamedata::BuildingInfo;
use wusel_formats::map::MapFile;

/// The tribes whose first tower has to fit (all but the Dark Tribe, which needs less).
const TRIBES: [u8; 4] = [0, 1, 2, 4];

/// The players whose things on the map are left out.
pub(crate) struct Gone {
    players: Vec<bool>,
    /// Where the map has them.
    starts: Vec<Pos>,
}

impl Gone {
    /// `starts`: see [`Game::from_map_at`]; empty: everybody begins where the map says. It has
    /// the first `of_map` players.
    pub(crate) fn new(g: &Game, starts: &[Option<Pos>], of_map: usize) -> Gone {
        let closed = |i: usize| !starts.is_empty() && g.script.setup.slots.get(i).is_none_or(|s| s.kind == 0);
        let moved = |i: usize| starts.get(i).is_some_and(|s| s.is_some());
        let players = (0..g.players.len()).map(|i| g.is_guest(i as u8 + 1) || moved(i) || closed(i)).collect();
        // (whoever the map does not know has nothing on it)
        let nowhere = Pos::new(-9999, -9999);
        let starts = (0..).zip(&g.players).map(|(i, p)| if i < of_map { p.start } else { nowhere });
        Gone { players, starts: starts.collect() }
    }

    fn is(&self, player: u8) -> bool {
        player != 0 && self.players.get(usize::from(player) - 1).is_some_and(|g| *g)
    }

    /// Does the map put this down for one of them? Goods belong to nobody (0): then to whoever
    /// begins next to them.
    pub(crate) fn left_out(&self, player: u8, at: Pos) -> bool {
        const HOME: i32 = 40;
        if player != 0 || !self.players.contains(&true) {
            return self.is(player);
        }
        let nearest = (0..self.starts.len()).min_by_key(|&i| (self.starts[i].dist(at), i));
        nearest.is_some_and(|i| self.starts[i].dist(at) < HOME && self.players[i])
    }

    /// Map files say whose the land is at the start.
    pub(crate) fn clear_land(&self, world: &mut World) {
        for i in 0..world.cells() {
            if self.is(world.owner[i]) {
                world.owner[i] = 0;
                world.flags[i] &= !flag::MILITARY;
            }
        }
    }
}

/// Offsets of cells as runs from left to right: first dx, dy, length.
struct Runs(Vec<(i32, i32, u8)>);

impl Runs {
    fn new(mut cells: Vec<(i32, i32)>) -> Runs {
        cells.sort_by_key(|&(dx, dy)| (dy, dx));
        cells.dedup();
        let mut runs: Vec<(i32, i32, u8)> = Vec::new();
        for (dx, dy) in cells {
            match runs.last_mut() {
                Some((x, y, n)) if *y == dy && *x + i32::from(*n) == dx => *n += 1,
                _ => runs.push((dx, dy, 1)),
            }
        }
        // (the longest are the first to fail)
        runs.sort_by_key(|r| (std::cmp::Reverse(r.2), r.1, r.0));
        Runs(runs)
    }
}

impl Game {
    /// Like [`Game::from_map_with`], but the player `i + 1` begins at `starts[i]` if there is a
    /// place, with what everybody gets on an empty map. As soon as somebody does, the map's
    /// things for places that nobody has taken stay away too.
    pub fn from_map_at(map: &MapFile, rules: Arc<Rules>, setup: GameSetup, starts: &[Option<Pos>]) -> wusel_formats::Result<Game> {
        if starts.iter().all(|s| s.is_none()) {
            return Game::from_map_with(map, rules, setup);
        }
        Game::new_game(map, rules, setup, true, starts)
    }

    /// The land of a map before anybody has come: nobody's settlers, buildings or goods, and no
    /// script. To look at, not to play.
    pub fn empty_land(map: &MapFile, rules: Arc<Rules>) -> wusel_formats::Result<Game> {
        let mut setup = GameSetup::from_map(map);
        setup.slots.fill(Slot { team: 0, kind: 0 });
        setup.script = None;
        let nowhere = vec![None; setup.slots.len().max(1)];
        Game::new_game(map, rules, setup, false, &nowhere)
    }

    /// By cell of a land without anybody: does everybody's first tower fit there as the land
    /// is? It has to be level enough for that without digging, so this says no a little more
    /// often than the rules for buildings.
    pub fn first_tower_fits(&self) -> Vec<bool> {
        let w = &self.world;
        let infos: Vec<BuildingInfo> = TRIBES.iter().filter_map(|&t| self.building_info(t, bt::SMALL_TOWER)).collect();
        let mut fits = vec![false; w.cells()];
        if infos.is_empty() {
            return fits;
        }
        let good = |i: usize| {
            let class = w.ground[i] >> 4;
            w.flags[i] & flag::PLACEMENT == 0
                && w.ground[i] != 0x15
                && (class == 1 || (class == 3 && DIRS.iter().all(|&(dx, dy)| !w.flag(w.pos(i).offset(dx, dy), flag::PLACEMENT))))
        };
        // how many good cells follow to the right, this one included
        let mut free = vec![0u8; w.cells()];
        for y in 0..w.h {
            let mut n = 0u8;
            for x in (0..w.w).rev() {
                let i = (y * w.w + x) as usize;
                n = if good(i) { n.saturating_add(1) } else { 0 };
                free[i] = n;
            }
        }
        let of = |mask: fn(&BuildingInfo) -> &wusel_formats::gamedata::Mask| -> Vec<(i32, i32)> {
            infos.iter().flat_map(|i| mask(i).cells(i.hotspot)).collect()
        };
        let mut foot = of(|i| &i.footprint);
        foot.push((0, 0));
        // the ground is made level, and its neighbours must not become too steep by that
        let mut level = of(|i| &i.dig);
        level.extend(level.clone().iter().flat_map(|&(x, y)| [(-1, -1), (0, -1), (1, 1), (0, 1)].map(|(dx, dy)| (x + dx, y + dy))));
        let (foot, level) = (Runs::new(foot), Runs::new(level));
        const EDGE: i32 = 16;
        const STEEP: u8 = 5;
        for y in EDGE..w.h - EDGE {
            for x in EDGE..w.w - EDGE {
                let i = y * w.w + x;
                let at = |&(dx, dy, n): &(i32, i32, u8)| ((i + dy * w.w + dx) as usize, n);
                if free[i as usize] == 0 || !foot.0.iter().map(at).all(|(j, n)| free[j] >= n) {
                    continue;
                }
                let (mut low, mut high) = (u8::MAX, 0);
                fits[i as usize] = level.0.iter().map(at).all(|(j, n)| {
                    for h in &w.height[j..j + usize::from(n)] {
                        low = low.min(*h);
                        high = high.max(*h);
                    }
                    high - low <= STEEP
                });
            }
        }
        fits
    }

    /// Is there room on the cell for whatever comes after the first tower?
    pub fn open_ground(&self, i: usize) -> bool {
        self.world.flags[i] & flag::PLACEMENT == 0 && matches!(self.world.ground[i] >> 4, 1 | 3) && !ground::is_water(self.world.ground[i])
    }
}

// Copyright (c) 2015 - 2019
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What there is on the land that belongs to nobody (`AiStatistics`, the part for all players).
//!
//! The original looks at every tile of the map every ten seconds. Here the map is divided into
//! small squares, some of which are looked at in every tick, and each remembers how much of
//! everything there is in it and one place where it is.

use super::plan::Riches;
use serde::{Deserialize, Serialize};
use wusel_ai::s3::View;
use wusel_s3::geo::{Pos, at};
use wusel_s3::ground::{Crop, Ground};
use wusel_s3::kinds::Resource;

/// Tiles along the side of a square.
const SIDE: i32 = 8;
/// The whole map is looked at once in so many ticks: a minute. The first time it is faster:
/// with many players those whose turn comes later (see [`super::turn`]) take the time until then.
const ROUND: usize = 1200;
const FIRST_ROUND: usize = 100;

/// What pioneers and geologists are sent to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Thing {
    Tree,
    Stone,
    River,
    Fish,
    Coal,
    Iron,
    Gold,
    Gems,
    /// Mountains where nobody has looked for ore yet.
    Hope,
    /// Land of an enemy.
    Enemy,
    /// Land nobody has seen yet.
    Unknown,
}

impl Thing {
    const COUNT: usize = Self::Unknown as usize + 1;

    pub fn of(resource: Resource) -> Option<Self> {
        Some(match resource {
            Resource::Fish => Self::Fish,
            Resource::Coal => Self::Coal,
            Resource::IronOre => Self::Iron,
            Resource::GoldOre => Self::Gold,
            Resource::Gemstone => Self::Gems,
            _ => return None,
        })
    }
}

/// How many tiles have something, and one of them, counted row by row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Found {
    count: u8,
    tile: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Square {
    /// Tiles that belong to somebody, and others the player knows.
    owned: u8,
    known: u8,
    grass: u8,
    moor: u8,
    things: [Found; Thing::COUNT],
}

/// The map in squares.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct World {
    width: i32,
    squares: Vec<Square>,
    /// The square to look at next.
    next: usize,
    /// Every square was looked at.
    complete: bool,
    /// The sum of all squares when that was so the last time.
    riches: Riches,
    owned: u32,
    known: u32,
    /// Of the whole map.
    tiles: u32,
}

impl World {
    pub fn new(size: (i32, i32)) -> Self {
        let (width, squares, tiles) = Self::measures(size);
        Self { width, squares: vec![Square::default(); squares], tiles, ..Self::default() }
    }

    /// Squares side by side, all of them, and tiles.
    fn measures((width, height): (i32, i32)) -> (i32, usize, u32) {
        let (columns, rows) = ((width + SIDE - 1) / SIDE, (height + SIDE - 1) / SIDE);
        (columns, (columns * rows) as usize, (width * height) as u32)
    }

    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// It was not made for a map of this size: there is none yet, or the saved one is broken.
    pub fn is_for_another(&self, size: (i32, i32)) -> bool {
        (self.width, self.squares.len(), self.tiles) != Self::measures(size)
    }

    /// Looks at some more squares.
    pub fn look(&mut self, v: View) {
        let first = FIRST_ROUND.max(super::turn(v) as usize * ROUND / 60_000);
        let count = self.squares.len().div_ceil(if self.complete { ROUND } else { first });
        for _ in 0..count {
            let first = self.corner(self.next);
            if let Some(square) = self.squares.get_mut(self.next) {
                *square = look_at(v, first);
                self.next += 1;
            }
            if self.next >= self.squares.len() {
                self.next = 0;
                self.complete = true;
                self.add_up();
            }
        }
    }

    fn corner(&self, index: usize) -> (i32, i32) {
        let index = index as i32;
        (index % self.width.max(1) * SIDE, index / self.width.max(1) * SIDE)
    }

    fn add_up(&mut self) {
        let mut riches = Riches::default();
        for square in &self.squares {
            let count = |thing: Thing| u32::from(square.things[thing as usize].count);
            riches.grass += u32::from(square.grass);
            riches.moor += u32::from(square.moor);
            riches.stones += count(Thing::Stone);
            for resource in Resource::ALL {
                riches.ore[resource.index()] += Thing::of(*resource).map_or(0, count);
            }
        }
        self.riches = riches;
        self.owned = self.squares.iter().map(|s| u32::from(s.owned)).sum();
        self.known = self.squares.iter().map(|s| u32::from(s.known)).sum();
    }

    /// What belongs to nobody. Unknown land is taken to be like the rest.
    pub fn riches(&self) -> Riches {
        self.riches.stretched(self.known, self.tiles.saturating_sub(self.owned))
    }

    /// The nearest place with at least so many tiles of something around it, closer than
    /// `radius`, that fits.
    pub fn nearest(&self, thing: Thing, least: u8, from: Pos, radius: i32, fits: impl Fn(Pos) -> bool) -> Option<Pos> {
        let mut best: Option<(i32, Pos)> = None;
        for p in self.all(thing, least) {
            let distance = p.distance(from);
            if distance < best.map_or(radius, |b| b.0) && fits(p) {
                best = Some((distance, p));
            }
        }
        best.map(|b| b.1)
    }

    /// The middle of every square with at least so many tiles of grass, none of them owned.
    pub fn meadows(&self, least: u8) -> impl Iterator<Item = Pos> {
        let squares = self.squares.iter().enumerate();
        squares.filter(move |(_, s)| s.owned == 0 && s.grass >= least).map(|(i, _)| {
            let (x, y) = self.corner(i);
            at(x + SIDE / 2, y + SIDE / 2)
        })
    }

    /// The same for moor.
    pub fn moors(&self, least: u8) -> impl Iterator<Item = Pos> {
        let squares = self.squares.iter().enumerate();
        squares.filter(move |(_, s)| s.owned == 0 && s.moor >= least).map(|(i, _)| {
            let (x, y) = self.corner(i);
            at(x + SIDE / 2, y + SIDE / 2)
        })
    }

    /// One place for every square with at least so many tiles of something.
    pub fn all(&self, thing: Thing, least: u8) -> impl Iterator<Item = Pos> {
        let squares = self.squares.iter().map(move |s| s.things[thing as usize]).enumerate();
        squares.filter(move |(_, found)| found.count >= least.max(1)).map(|(i, found)| {
            let (x, y) = self.corner(i);
            at(x + i32::from(found.tile) % SIDE, y + i32::from(found.tile) / SIDE)
        })
    }
}

/// Counts what is in a square.
fn look_at(v: View, (left, top): (i32, i32)) -> Square {
    // One of many players on a large map knows nothing of most squares.
    let (w, h) = v.size();
    if left + SIDE <= w && top + SIDE <= h && !(0..SIDE).any(|y| v.knows_some(at(left, top + y), SIDE as u32)) {
        let mut square = Square::default();
        square.things[Thing::Unknown as usize] = Found { count: (SIDE * SIDE) as u8, tile: 0 };
        return square;
    }
    look_closely(v, (left, top))
}

fn look_closely(v: View, (left, top): (i32, i32)) -> Square {
    let (r, land) = (v.reader(), v.land());
    let mut square = Square::default();
    for tile in 0..(SIDE * SIDE) as u8 {
        let p = at(left + i32::from(tile) % SIDE, top + i32::from(tile) / SIDE);
        if !land.inside(p) {
            continue;
        }
        let mut found = |thing: Thing, tiles: u32| {
            let found = &mut square.things[thing as usize];
            if found.count == 0 {
                found.tile = tile;
            }
            found.count = found.count.saturating_add(tiles as u8);
        };
        if !v.knows(p) {
            found(Thing::Unknown, 1);
            continue;
        }
        if let Some(owner) = r.owner(p) {
            if !r.same_team(owner, v.me()) {
                found(Thing::Enemy, 1);
            }
            square.owned += 1;
            continue;
        }
        let landscape = land.landscape(p);
        if land.can_harvest(p, Crop::Tree) {
            found(Thing::Tree, 1);
        }
        if land.can_harvest(p, Crop::Stone) {
            found(Thing::Stone, 1);
        }
        if landscape.is_river() {
            found(Thing::River, 1);
        }
        if v.is_unexamined(p) {
            found(Thing::Hope, 1);
        }
        if let Some((resource, 1..)) = v.ore(p)
            && let Some(thing) = Thing::of(resource)
        {
            found(thing, v.tiles_per_sign(resource));
        }
        square.known += 1;
        square.grass += u8::from(landscape.is_grass());
        square.moor += u8::from(landscape.is_moor());
    }
    square
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_ai::s3::Known;
    use wusel_formats_s3::map::StartGoods;
    use wusel_s3::kinds::{Landscape, People};
    use wusel_s3::land::{S3Ground, Tile};
    use wusel_s3::load;
    use wusel_s3::player::Player;
    use wusel_s3::state::{Options, State};

    #[test]
    fn the_whole_map_is_looked_at() {
        let coal = |p: Pos| (40..60).contains(&p.x) && (20..30).contains(&p.y);
        let land = S3Ground::new(100, 60, 1, |p| match p {
            _ if coal(p) => Tile { landscape: Landscape::Mountain, resource: Resource::Coal, amount: 5, height: 0 },
            _ => Tile::default(),
        });
        let players = vec![Player::new(People::Roman, 0)];
        let mut state = State::new(land, players, Options { players_lose: false, ..Default::default() }, 7);
        state.with(|w| w.g.plant(at(80, 50), Crop::Tree, 0));
        let known = Known::default();
        let look = |sees_all: bool, state: &State| {
            let mut world = World::new(state.size());
            for _ in 0..FIRST_ROUND {
                world.look(View::new(state, 0, sees_all, &known).unwrap());
            }
            assert!(world.is_complete());
            world
        };
        let world = look(true, &state);
        let riches = world.riches();
        assert_eq!((riches.ore[Resource::Coal.index()], riches.grass), (200, 6000 - 200));
        let near = world.nearest(Thing::Coal, 1, at(0, 25), 100, |_| true).unwrap();
        assert!(coal(near) && near.x == 40, "{near:?}");
        assert_eq!(world.nearest(Thing::Coal, 1, at(0, 25), 30, |_| true), None);
        assert_eq!(world.nearest(Thing::Coal, 1, at(0, 25), 100, |p| p.x > 60), None);

        let fair = look(false, &state);
        assert_eq!(fair.riches(), Riches::default());
        assert!(fair.nearest(Thing::Unknown, 1, at(0, 25), 100, |_| true).is_some());
    }

    /// Squares nobody has seen are passed over, and nothing comes out differently.
    #[test]
    fn unknown_land_is_only_counted() {
        let (w, h) = (205, 131);
        let mut player = Player::new(People::Roman, 0);
        player.start = at(70, 60);
        let mut state = State::new(S3Ground::new(w, h, 1, |_| Tile::default()), vec![player], Options { players_lose: false, ..Default::default() }, 7);
        state.with(|w| load::start_with_tower(w, 0, StartGoods::Low));
        (0..45).for_each(|_| state.step());
        let known = Known::default();
        for sees_all in [false, true] {
            let v = View::new(&state, 0, sees_all, &known).unwrap();
            let mut unknown = 0;
            for corner in (0..h).step_by(SIDE as usize).flat_map(|y| (0..w).step_by(SIDE as usize).map(move |x| (x, y))) {
                let square = look_at(v, corner);
                assert_eq!(square, look_closely(v, corner), "{corner:?}");
                unknown += usize::from(square.things[Thing::Unknown as usize].count == 64);
            }
            assert_eq!(unknown > 100, !sees_all, "{unknown} squares nobody has seen");
        }
    }
}

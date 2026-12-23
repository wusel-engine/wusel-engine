// SPDX-License-Identifier: GPL-3.0-or-later

//! Beginning somewhere else than the map says, and the land before anybody is there.
//!
//! A map puts down buildings, settlers and goods for its players, or it leaves the start to the
//! script `StartResources`. Whoever begins elsewhere gets what that script gives; what the map
//! has for him stays away, as if he had never been there.

use crate::build::builds_on;
use crate::game::Game;
use crate::grid::{DIRS, Pos};
use crate::military::bt;
use crate::rules::Rules;
use crate::script::{GameSetup, Slot};
use crate::world::{World, flag, ground};
use std::sync::Arc;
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

type Cells = Vec<(i32, i32)>;

/// Cells around a place as runs from left to right: the first, relative to the place, and how
/// many. `width`: of the map.
fn runs(cells: &[(i32, i32)], width: i32) -> Vec<(i32, u8)> {
    let mut sorted: Cells = cells.to_vec();
    sorted.sort_by_key(|&(dx, dy)| (dy, dx));
    sorted.dedup();
    let mut runs: Vec<(i32, u8)> = Vec::new();
    for (dx, dy) in sorted {
        let at = dy * width + dx;
        match runs.last_mut() {
            Some((x, n)) if *x + i32::from(*n) == at => *n += 1,
            _ => runs.push((at, 1)),
        }
    }
    // (the longest are the first to fail)
    runs.sort_by_key(|&(at, n)| (std::cmp::Reverse(n), at));
    runs
}

/// How many cells from each on to the right are all `good`.
fn good_runs(w: &World, good: impl Fn(usize) -> bool) -> Vec<u8> {
    let mut runs = vec![0u8; w.cells()];
    for y in 0..w.h {
        let mut n = 0u8;
        for x in (0..w.w).rev() {
            let i = (y * w.w + x) as usize;
            n = if good(i) { n.saturating_add(1) } else { 0 };
            runs[i] = n;
        }
    }
    runs
}

/// Levels the ground for a house again and again, as the rules for buildings do: row by row
/// every cell that has just been moved moves its neighbours if the step to them is too high,
/// and no cell is moved twice.
struct Leveller<'a> {
    w: &'a World,
    /// Sums of the heights of all cells before each.
    sums: &'a [u32],
    /// The cells below the house, and how many.
    house: Vec<(i32, u8)>,
    cells: u32,
    /// By cell of the window: is it below the house?
    below: Vec<bool>,
    /// Those of them that have neighbours around the house.
    rim: Cellset,
    /// The height of the ground there now.
    level: i32,
    /// Those around it, and how much lower and higher than the house they may be.
    around: Vec<((i32, i32), i32, i32)>,
    /// What has been moved so far: whose turn it was, and the new height.
    moved: Vec<(u32, i32)>,
    turn: u32,
}

/// The neighbours that count, and how much lower and higher they may be.
const STEPS: [((i32, i32), i32, i32); 4] = [((-1, -1), 5, 7), ((0, -1), 5, 7), ((1, 1), 7, 5), ((0, 1), 7, 5)];
/// Cells that are looked at, to each side of a house.
const WINDOW: i32 = 15;
const ROW: usize = 2 * WINDOW as usize + 1;

/// One bit for every cell of the window, row by row.
type Cellset = [u64; (ROW * ROW).div_ceil(64)];

fn put(set: &mut Cellset, place: usize) {
    set[place / 64] |= 1 << (place % 64);
}

/// Is a cell as high as it has to be?
enum Step {
    Fits,
    /// It is now; its place in the window.
    Moved(usize),
    /// It cannot be.
    Stuck,
}

impl<'a> Leveller<'a> {
    /// `sums`: [`Leveller::sums`] of the land.
    fn new(w: &'a World, sums: &'a [u32], house: &[(i32, i32)]) -> Leveller<'a> {
        let mut around: Vec<((i32, i32), i32, i32)> = Vec::new();
        let mut rim = Cellset::default();
        for &(x, y) in house {
            for ((dx, dy), low, high) in STEPS {
                let c = (x + dx, y + dy);
                if house.contains(&c) {
                    continue;
                }
                put(&mut rim, Self::place((x, y)));
                match around.iter_mut().find(|a| a.0 == c) {
                    Some(a) => (a.1, a.2) = (a.1.min(low), a.2.min(high)),
                    None => around.push((c, low, high)),
                }
            }
        }
        let mut below = vec![false; ROW * ROW];
        house.iter().for_each(|&c| below[Self::place(c)] = true);
        let house = runs(house, w.w);
        let cells = house.iter().map(|r| u32::from(r.1)).sum::<u32>().max(1);
        Leveller { w, sums, house, cells, below, rim, level: 0, around, moved: vec![(0, 0); ROW * ROW], turn: 0 }
    }

    fn sums(w: &World) -> Vec<u32> {
        let mut sums = vec![0];
        sums.extend(w.height.iter().scan(0, |sum, &h| {
            *sum += u32::from(h);
            Some(*sum)
        }));
        sums
    }

    /// A tree, water, a beach: the ground stays as it is.
    fn fixed(&self, i: usize) -> bool {
        const FIXED: u8 = flag::BLOCKED | flag::BUILDING | flag::DECO | flag::DIG;
        self.w.flags[i] & FIXED != 0 || self.w.ground[i] >> 4 == 3 || ground::is_water(self.w.ground[i])
    }

    /// Can the ground be made level at this cell? It is more than [`WINDOW`] cells away from
    /// the edge.
    fn can_level(&mut self, at: i32) -> bool {
        let sum: u32 = self.house.iter().map(|&(d, n)| self.sums[(at + d) as usize + usize::from(n)] - self.sums[(at + d) as usize]).sum();
        self.level = ((sum + self.cells / 2) / self.cells) as i32;
        // (nearly all places are decided by the cells next to the house)
        let mut level = true;
        for &((dx, dy), low, high) in &self.around {
            let i = (at + dy * self.w.w + dx) as usize;
            let height = i32::from(self.w.height[i]);
            if !(self.level - low..=self.level + high).contains(&height) {
                if self.fixed(i) {
                    return false;
                }
                level = false;
            }
        }
        level || self.can_move(at)
    }

    /// Goes through the cells in the order of the rules: it decides who is moved by whom.
    fn can_move(&mut self, at: i32) -> bool {
        self.turn += 1;
        let (mut now, mut next) = (self.rim, Cellset::default());
        loop {
            for k in 0..now.len() {
                while now[k] != 0 {
                    let from = k * 64 + now[k].trailing_zeros() as usize;
                    now[k] &= now[k] - 1;
                    let height = if self.below[from] { self.level } else { self.moved[from].1 };
                    let (x, y) = ((from % ROW) as i32 - WINDOW, (from / ROW) as i32 - WINDOW);
                    for ((dx, dy), low, high) in STEPS {
                        match self.step(at, (x + dx, y + dy), height - low, height + high) {
                            Step::Fits => {}
                            Step::Moved(to) => put(if to > from { &mut now } else { &mut next }, to),
                            Step::Stuck => return false,
                        }
                    }
                }
            }
            if next == Cellset::default() {
                return true;
            }
            now = std::mem::take(&mut next);
        }
    }

    fn place((x, y): (i32, i32)) -> usize {
        (y + WINDOW) as usize * ROW + (x + WINDOW) as usize
    }

    /// Moves that cell between these heights if it is not.
    fn step(&mut self, at: i32, c: (i32, i32), low: i32, high: i32) -> Step {
        let (i, place) = ((at + c.1 * self.w.w + c.0) as usize, Self::place(c));
        let (below, moved) = (self.below[place], self.moved[place].0 == self.turn);
        let height = match () {
            _ if below => self.level,
            _ if moved => self.moved[place].1,
            _ => self.w.height[i].into(),
        };
        if (low..=high).contains(&height) {
            return Step::Fits;
        }
        let far = c.0.abs().max(c.1.abs()) >= WINDOW;
        if below || moved || far || self.fixed(i) {
            return Step::Stuck;
        }
        self.moved[place] = (self.turn, height.clamp(low, high));
        Step::Moved(place)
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

    /// A house of the map that nobody puts there leaves its marks behind.
    pub(crate) fn clear_site(&mut self, player: u8, btype: u16, at: Pos) {
        let Some(info) = self.building_info(self.tribe_of(player), btype) else { return };
        let w = &mut self.world;
        for (dx, dy) in info.footprint.cells(info.hotspot) {
            let c = at.offset(dx, dy);
            if w.inside(c) {
                let i = w.idx(c);
                let blocked = if w.deco[i] == 0 { flag::BLOCKED } else { 0 };
                w.flags[i] &= !(flag::BUILDING | flag::REPELLING | flag::DIG | blocked);
                w.mark_ground(i);
            }
        }
    }

    /// By cell of a land without anybody: does everybody's first tower fit there? The rules for
    /// buildings, for the whole land at once: they level the ground around a house until no
    /// step is too high, and give up where something fixed (a tree, water, a beach) is in the
    /// way of that.
    pub fn first_tower_fits(&self) -> Vec<bool> {
        // (the distance to the edge that all houses keep)
        const EDGE: i32 = 16;
        let (w, sums) = (&self.world, Leveller::sums(&self.world));
        // by tribe: where one cell of the tower may be, which cells it has, and where it digs
        let mut towers: Vec<(Vec<u8>, Vec<(i32, u8)>, Cells)> = Vec::new();
        for tribe in TRIBES {
            let Some(info) = self.building_info(tribe, bt::SMALL_TOWER) else { continue };
            let shut = |c: Pos| w.flag(c, flag::PLACEMENT);
            let free = good_runs(w, |i| {
                let ground = w.ground[i];
                w.flags[i] & flag::PLACEMENT == 0
                    && ground != 0x15
                    && builds_on(tribe, ground)
                    && (ground >> 4 != 3 || DIRS.iter().all(|&(dx, dy)| !shut(w.pos(i).offset(dx, dy))))
            });
            let foot: Cells = info.footprint.cells(info.hotspot).collect();
            towers.push((free, runs(&foot, w.w), info.dig.cells(info.hotspot).collect()));
        }
        let mut fits = vec![false; w.cells()];
        if towers.is_empty() {
            return fits;
        }
        // (the largest is the first to fail)
        towers.sort_by_key(|t| std::cmp::Reverse(t.2.len()));
        // every place for itself, so all processors can look
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        let part = w.cells().div_ceil(threads).max(1);
        std::thread::scope(|s| {
            for (k, fits) in fits.chunks_mut(part).enumerate() {
                let (towers, sums) = (&towers, &sums);
                s.spawn(move || {
                    let mut ground: Vec<Leveller> = towers.iter().map(|t| Leveller::new(w, sums, &t.2)).collect();
                    for (i, fits) in (k * part..).zip(fits) {
                        let (at, p) = (i as i32, w.pos(i));
                        *fits = w.flags[i] & flag::PLACEMENT == 0
                            && (EDGE..w.w - EDGE).contains(&p.x)
                            && (EDGE..w.h - EDGE).contains(&p.y)
                            && towers.iter().all(|(free, foot, _)| foot.iter().all(|&(d, n)| free[(at + d) as usize] >= n))
                            && ground.iter_mut().all(|g| g.can_level(at));
                    }
                });
            }
        });
        fits
    }

    /// Is there room on the cell for whatever comes after the first tower?
    pub fn open_ground(&self, i: usize) -> bool {
        self.world.flags[i] & flag::PLACEMENT == 0 && matches!(self.world.ground[i] >> 4, 1 | 3) && !ground::is_water(self.world.ground[i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_hold_every_cell_once() {
        assert_eq!(runs(&[(0, 0), (1, 0), (1, 0), (-1, 1), (3, 0)], 100), [(0, 2), (3, 1), (99, 1)]);
    }

    /// The quick answer for the whole land against the rules for a single house.
    #[test]
    fn first_towers_as_the_rules_say() {
        let Some(data) = wusel_formats::install::find() else {
            eprintln!("skipped: no game files");
            return;
        };
        let rules = Arc::new(Rules::load(&data, true).unwrap());
        for name in ["Alien", "Clan Fun", "Marathon", "Rivers", "Virus"] {
            let map = MapFile::open(&data.join("Map/Multiplayer").join(format!("{name}.map"))).unwrap();
            let mut g = Game::empty_land(&map, rules.clone()).unwrap();
            let quick = g.first_tower_fits();
            let (mut both, mut wrong) = (0, Vec::new());
            for i in (0..g.world.cells()).step_by(31) {
                let at = g.world.pos(i);
                let real = TRIBES.iter().all(|&t| {
                    g.players[0].tribe = t;
                    g.can_place_script(1, bt::SMALL_TOWER, at, true)
                });
                both += usize::from(quick[i] && real);
                if quick[i] != real {
                    wrong.push((at.x, at.y, real));
                }
            }
            println!("{name}: {both} places as the rules say, {} not", wrong.len());
            assert!(both > 50 && wrong.is_empty(), "{name}: {} wrong, {:?}", wrong.len(), &wrong[..wrong.len().min(8)]);
        }
    }
}

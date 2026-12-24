//! Pathfinding tiles: each 16×16 square is cut into 6-connected groups
//! of equally-typed cells; tiles are linked when they touch; sectors and
//! eco-sectors are connected components.

use crate::grid::{DIRS, Pos, hex_ring};
use crate::world::{World, flag, ground};
use std::collections::VecDeque;
use std::sync::Arc;
use wusel_threads::pieces::Pieces;

pub const SQUARE: i32 = 16;
/// Tile ids below this are per-owner pseudo tiles of excluded cells: one for every number an
/// owner can have.
pub const FIRST_REAL: u32 = u8::MAX as u32 + 1;

/// The bits of [`Tile::ty`] with the owner.
const OWNER: u32 = 0xFF;

pub const CLASS_LANDING: u32 = 1 << 26;
pub const CLASS_CATAPULT: u32 = 1 << 27;
pub const CLASS_LAND: u32 = 1 << 28;
pub const CLASS_WATER: u32 = 1 << 29;
pub const CLASS_SLOW: u32 = 1 << 30;
const CLASSES: u32 = CLASS_LANDING | CLASS_CATAPULT | CLASS_LAND | CLASS_WATER;

#[derive(Debug, Clone, Default)]
pub struct Tile {
    pub ty: u32,
    pub size: u32,
    pub center: Pos,
    pub sector: u32,
    pub eco: u32,
    pub links: Vec<u32>,
    pub alive: bool,
}

impl Tile {
    pub fn owner(&self) -> u8 {
        (self.ty & OWNER) as u8
    }
}

#[derive(Clone)]
pub struct Tiling {
    /// Size of the map in squares.
    across: i32,
    down: i32,
    pub tile_of: Pieces<u32, 256>,
    /// Copies of the match share it until the land changes.
    pub tiles: Arc<Vec<Tile>>,
    free: Vec<u32>,
    /// Tiles per square (for re-tiling one square).
    by_square: Pieces<Vec<u32>, 64>,
}

/// Type of a cell, or None if excluded (it then belongs to the owner's pseudo tile).
fn cell_type(w: &World, p: Pos) -> Option<u32> {
    let i = w.idx(p);
    let g = w.ground[i];
    let props = ground::props(g);
    let water = props & ground::WATER != 0;
    if !water && w.flags[i] & flag::BLOCKED != 0 {
        return None;
    }
    let mut t = w.owner[i] as u32;
    t |= if water { CLASS_WATER } else { CLASS_LAND };
    if props & ground::SLOW != 0 {
        t |= CLASS_SLOW;
    }
    if (p.x / SQUARE) & 1 == 1 {
        t |= 1 << 22;
    }
    if (p.y / SQUARE) & 1 == 1 {
        t |= 1 << 23;
    }
    Some(t)
}

fn flood(
    tiles: &mut [Tile],
    start: u32,
    value: u32,
    ok: impl Fn(&Tile) -> bool,
    field: impl Fn(&mut Tile) -> &mut u32,
) {
    let mut q = VecDeque::from([start]);
    *field(&mut tiles[start as usize]) = value;
    while let Some(t) = q.pop_front() {
        for k in 0..tiles[t as usize].links.len() {
            let n = tiles[t as usize].links[k];
            let nt = &mut tiles[n as usize];
            if nt.alive && *field(nt) == 0 && ok(nt) {
                *field(nt) = value;
                q.push_back(n);
            }
        }
    }
}

impl Tiling {
    pub fn new(w: &World) -> Self {
        let (across, down) = w.squares(SQUARE);
        let mut t = Tiling {
            across,
            down,
            tile_of: Pieces::of(0, w.cells()),
            tiles: Arc::new((0..FIRST_REAL).map(|_| Tile::default()).collect()),
            free: Vec::new(),
            by_square: Pieces::of(Vec::new(), (across * down) as usize),
        };
        for sy in 0..down {
            for sx in 0..across {
                t.tile_square(w, sx, sy);
            }
        }
        for id in FIRST_REAL..t.tiles.len() as u32 {
            t.relink(w, id);
        }
        t.recompute_components();
        t
    }

    fn alloc(&mut self) -> u32 {
        if let Some(id) = self.free.pop() {
            Arc::make_mut(&mut self.tiles)[id as usize] = Tile::default();
            id
        } else {
            Arc::make_mut(&mut self.tiles).push(Tile::default());
            (self.tiles.len() - 1) as u32
        }
    }

    fn square_index(&self, sx: i32, sy: i32) -> usize {
        (sy * self.across + sx) as usize
    }

    /// Cut one square into tiles (its old tiles must have been removed).
    fn tile_square(&mut self, w: &World, sx: i32, sy: i32) {
        let (x0, y0) = (sx * SQUARE, sy * SQUARE);
        let (x1, y1) = ((x0 + SQUARE).min(w.w), (y0 + SQUARE).min(w.h));
        let mut seen = vec![false; (SQUARE * SQUARE) as usize];
        let local = |p: Pos| ((p.y - y0) * SQUARE + (p.x - x0)) as usize;
        let mut created = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Pos::new(x, y);
                if seen[local(p)] {
                    continue;
                }
                seen[local(p)] = true;
                let Some(ty) = cell_type(w, p) else {
                    let i = w.idx(p);
                    self.tile_of[i] = w.owner[i] as u32;
                    continue;
                };
                let id = self.alloc();
                let mut members = vec![p];
                let mut q = VecDeque::from([p]);
                while let Some(c) = q.pop_front() {
                    for (dx, dy) in DIRS {
                        let n = c.offset(dx, dy);
                        if n.x < x0 || n.y < y0 || n.x >= x1 || n.y >= y1 || seen[local(n)] {
                            continue;
                        }
                        if cell_type(w, n) == Some(ty) {
                            seen[local(n)] = true;
                            members.push(n);
                            q.push_back(n);
                        }
                    }
                }
                let (sxm, sym) = members
                    .iter()
                    .fold((0i64, 0i64), |a, m| (a.0 + m.x as i64, a.1 + m.y as i64));
                let mean = Pos::new(
                    (sxm / members.len() as i64) as i32,
                    (sym / members.len() as i64) as i32,
                );
                for m in &members {
                    self.tile_of[w.idx(*m)] = id;
                }
                let center = if self.tile_of[w.idx(mean)] == id && members.contains(&mean) {
                    mean
                } else {
                    (0..=15)
                        .flat_map(hex_ring)
                        .map(|(dx, dy)| mean.offset(dx, dy))
                        .find(|c| w.inside(*c) && members.contains(c))
                        .unwrap_or(members[0])
                };
                let t = &mut Arc::make_mut(&mut self.tiles)[id as usize];
                *t = Tile {
                    ty,
                    size: members.len() as u32,
                    center,
                    alive: true,
                    ..Default::default()
                };
                created.push(id);
            }
        }
        let si = self.square_index(sx, sy);
        self.by_square[si] = created;
    }

    /// Recompute the links of tile `id` from its member cells.
    fn relink(&mut self, w: &World, id: u32) {
        let t = &self.tiles[id as usize];
        if !t.alive {
            return;
        }
        // members are within the tile's square: scan it
        let (sx, sy) = (t.center.x / SQUARE, t.center.y / SQUARE);
        let mut links = Vec::new();
        for y in (sy * SQUARE - 1).max(0)..((sy + 1) * SQUARE + 1).min(w.h) {
            for x in (sx * SQUARE - 1).max(0)..((sx + 1) * SQUARE + 1).min(w.w) {
                let p = Pos::new(x, y);
                if self.tile_of[w.idx(p)] != id {
                    continue;
                }
                for (dx, dy) in DIRS {
                    let n = p.offset(dx, dy);
                    if !w.inside(n) {
                        continue;
                    }
                    let o = self.tile_of[w.idx(n)];
                    if o >= FIRST_REAL && o != id && !links.contains(&o) {
                        links.push(o);
                    }
                }
            }
        }
        Arc::make_mut(&mut self.tiles)[id as usize].links = links;
    }

    /// Sectors (connectivity over shared class bits) and eco-sectors
    /// (connected tiles of the same owner > 0).
    pub fn recompute_components(&mut self) {
        let tiles = Arc::make_mut(&mut self.tiles);
        for t in tiles.iter_mut() {
            t.sector = 0;
            t.eco = 0;
        }
        let (mut next_sector, mut next_eco) = (1u32, 1u32);
        for start in FIRST_REAL..tiles.len() as u32 {
            if !tiles[start as usize].alive {
                continue;
            }
            if tiles[start as usize].sector == 0 {
                let class = tiles[start as usize].ty & CLASSES;
                flood(tiles, start, next_sector, |t| t.ty & class != 0, |t| &mut t.sector);
                next_sector += 1;
            }
            let owner = tiles[start as usize].owner();
            if owner > 0 && tiles[start as usize].eco == 0 {
                flood(
                    tiles,
                    start,
                    next_eco,
                    |t| t.owner() == owner && t.ty & CLASS_LAND != 0,
                    |t| &mut t.eco,
                );
                next_eco += 1;
            }
        }
    }

    /// Re-tile the squares containing `cells` after flags/owners changed.
    pub fn update(&mut self, w: &World, cells: &[Pos]) {
        let mut squares: Vec<(i32, i32)> =
            cells.iter().map(|p| (p.x / SQUARE, p.y / SQUARE)).collect();
        squares.sort();
        squares.dedup();
        let mut touched: Vec<u32> = Vec::new();
        for &(sx, sy) in &squares {
            let si = self.square_index(sx, sy);
            for id in std::mem::take(&mut self.by_square[si]) {
                Arc::make_mut(&mut self.tiles)[id as usize].alive = false;
                self.free.push(id);
            }
            self.tile_square(w, sx, sy);
            touched.extend(self.by_square[si].iter().copied());
            // neighbouring squares' tiles may link into this square
            for (dx, dy) in [
                (-1, -1),
                (0, -1),
                (1, -1),
                (-1, 0),
                (1, 0),
                (-1, 1),
                (0, 1),
                (1, 1),
            ] {
                let (nx, ny) = (sx + dx, sy + dy);
                if nx >= 0 && ny >= 0 && nx < self.across && ny < self.down {
                    touched.extend(self.by_square[self.square_index(nx, ny)].iter().copied());
                }
            }
        }
        touched.sort();
        touched.dedup();
        for id in touched {
            self.relink(w, id);
        }
        self.canonicalize(w, &squares);
        self.recompute_components();
    }

    /// Renumber tiles in square order, as `new` would number them, so the
    /// tiling only depends on the world and not on its update history
    /// (snapshots rebuild it; multiplayer resync needs identical paths).
    /// `changed`: the squares that were cut anew, sorted. In all others the
    /// numbers follow each other already.
    fn canonicalize(&mut self, w: &World, changed: &[(i32, i32)]) {
        let mut map = vec![0u32; self.tiles.len()];
        let mut tiles: Vec<Tile> = Vec::with_capacity(self.tiles.len());
        tiles.extend((0..FIRST_REAL).map(|_| Tile::default()));
        let old = Arc::make_mut(&mut self.tiles);
        for si in 0..self.by_square.len() {
            let sq = &self.by_square[si];
            let Some(&first) = sq.first() else { continue };
            let now = tiles.len() as u32;
            for &id in sq {
                map[id as usize] = tiles.len() as u32;
                tiles.push(std::mem::take(&mut old[id as usize]));
            }
            let (sx, sy) = (si as i32 % self.across, si as i32 / self.across);
            let anew = changed.binary_search(&(sx, sy)).is_ok();
            if !anew && first == now {
                continue;
            }
            self.by_square[si] = (now..tiles.len() as u32).collect();
            for y in sy * SQUARE..((sy + 1) * SQUARE).min(w.h) {
                let row = w.idx(Pos::new(sx * SQUARE, y));
                let long = SQUARE.min(w.w - sx * SQUARE) as usize;
                for i in row..row + long {
                    let v = self.tile_of[i];
                    if v >= FIRST_REAL {
                        self.tile_of[i] = if anew { map[v as usize] } else { v - first + now };
                    }
                }
            }
        }
        for t in &mut tiles[FIRST_REAL as usize..] {
            for l in &mut t.links {
                *l = map[*l as usize];
            }
        }
        self.tiles = Arc::new(tiles);
        self.free.clear();
    }

    pub fn tile(&self, w: &World, p: Pos) -> Option<&Tile> {
        let id = self.tile_of[w.idx(p)];
        (id >= FIRST_REAL).then(|| &self.tiles[id as usize])
    }

    /// Id of the real tile at `p`.
    pub fn tile_of_pos(&self, w: &World, p: Pos) -> Option<u32> {
        let id = self.tile_of[w.idx(p)];
        (id >= FIRST_REAL).then_some(id)
    }

    pub fn sector(&self, w: &World, p: Pos) -> u32 {
        self.tile(w, p).map_or(0, |t| t.sector)
    }

    pub fn eco(&self, w: &World, p: Pos) -> u32 {
        self.tile(w, p).map_or(0, |t| t.eco)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Edge, tests::world};

    /// However the land came to be as it is: the tiles are those of a new tiling, in the same order.
    #[test]
    fn changed_or_new_is_the_same() {
        let mut w = world(70, 53, Edge::End);
        let mut n = 1u32;
        let mut next = |below: usize| {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (n >> 8) as usize % below
        };
        for _ in 0..600 {
            let i = next(w.cells());
            w.flags[i] |= flag::BLOCKED;
            w.ground[i] = 16;
        }
        let mut t = Tiling::new(&w);
        for round in 0..60 {
            // a few cells here and there, sometimes a whole area
            let mut cells = Vec::new();
            for _ in 0..1 + next(3) {
                let (at, size) = (w.pos(next(w.cells())), [1, 1, 3, 20][next(4)]);
                let (what, owner) = (next(3), next(4) as u8);
                for (x, y) in (0..size).flat_map(|y| (0..size).map(move |x| (x, y))) {
                    let p = at.offset(x, y);
                    if !w.inside(p) {
                        continue;
                    }
                    let i = w.idx(p);
                    match what {
                        0 => w.flags[i] ^= flag::BLOCKED,
                        1 => w.ground[i] = 16,
                        _ => w.owner[i] = owner,
                    }
                    cells.push(p);
                }
            }
            t.update(&w, &cells);
            let new = Tiling::new(&w);
            assert_eq!(t.tile_of, new.tile_of, "round {round}");
            assert_eq!(t.by_square, new.by_square, "round {round}");
            let told = |t: &Tiling| t.tiles.iter().map(|t| (t.ty, t.size, t.center, t.sector, t.eco, t.links.clone())).collect::<Vec<_>>();
            assert_eq!(told(&t), told(&new), "round {round}");
        }
    }
}

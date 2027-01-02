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
/// Those with the side of the wall of peace, all zero without one ([`World::side`]).
const SIDE: u32 = 0xFF << SIDE_SHIFT;
const SIDE_SHIFT: u32 = 8;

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

    /// No wall of peace between them.
    pub fn same_side(&self, other: &Tile) -> bool {
        (self.ty ^ other.ty) & SIDE == 0
    }
}

#[derive(Clone)]
pub struct Tiling {
    /// Size of the map in squares.
    across: i32,
    down: i32,
    pub tile_of: Pieces<u32, 256>,
    pub tiles: Pieces<Tile, 64>,
    free: Vec<u32>,
    /// Tiles per square (for re-tiling one square).
    by_square: Pieces<Vec<u32>, 64>,
    /// The square with the first tile of every sector and of every eco-sector, by their numbers
    /// (from 1 on).
    firsts: [Arc<Vec<usize>>; 2],
    /// What has changed since [`Tiling::hold`].
    late: Option<Vec<Pos>>,
    /// How often all components were worked out.
    #[cfg(test)]
    all_anew: u32,
}

/// How tiles belong together.
#[derive(Clone, Copy, PartialEq)]
enum Bond {
    Sector,
    Eco,
}

const BONDS: [Bond; 2] = [Bond::Sector, Bond::Eco];

impl Bond {
    /// Whether two neighbours do.
    fn joins(self, a: &Tile, b: &Tile) -> bool {
        a.same_side(b)
            && match self {
                Bond::Sector => a.ty & b.ty & CLASSES != 0,
                Bond::Eco => self.has(a) && self.has(b) && a.owner() == b.owner(),
            }
    }

    /// Whether the tile is part of anything.
    fn has(self, t: &Tile) -> bool {
        self == Bond::Sector || t.owner() > 0 && t.ty & CLASS_LAND != 0
    }

    fn number(self, t: &Tile) -> u32 {
        if self == Bond::Sector { t.sector } else { t.eco }
    }

    fn number_mut(self, t: &mut Tile) -> &mut u32 {
        if self == Bond::Sector { &mut t.sector } else { &mut t.eco }
    }

    /// Whether `b` is water that somebody owns, beside their own land `a`. Such water is an eco-sector
    /// for itself. Land beside it belongs to the first of them if that has a lower number than all of
    /// the land.
    fn shore(self, a: &Tile, b: &Tile) -> bool {
        self == Bond::Eco && self.has(a) && b.ty & CLASS_WATER != 0 && a.owner() == b.owner() && a.same_side(b)
    }
}

/// How the land around some squares hangs together through them.
#[derive(Default)]
struct Seams {
    /// Tiles outside that do so, each with the lowest of those.
    outside: Vec<(u32, u32)>,
    /// Owned water outside, each with the lowest tile of the land that it touches there.
    shores: Vec<(u32, u32)>,
    /// The tiles inside, each with one outside that it belongs to.
    inside: Vec<(u32, u32)>,
}

impl Seams {
    /// `None` if there are tiles inside that belong to nothing outside, or water that somebody owns:
    /// what happens there can change more than the squares themselves. `inside`: sorted.
    fn of(tiles: &Pieces<Tile, 64>, inside: &[u32], bond: Bond) -> Option<Seams> {
        fn root(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        let owned_water = |t: &Tile| t.owner() > 0 && t.ty & CLASS_WATER != 0;
        if bond == Bond::Eco && inside.iter().any(|&id| owned_water(&tiles[id as usize])) {
            return None;
        }
        let mut all: Vec<u32> = inside.to_vec();
        let mut shores = Vec::new();
        let mut up: Vec<usize> = (0..all.len()).collect();
        for i in 0..inside.len() {
            let t = &tiles[inside[i] as usize];
            for &link in &t.links {
                let other = &tiles[link as usize];
                if bond.shore(t, other) {
                    shores.push((link, i));
                }
                if !bond.joins(t, other) {
                    continue;
                }
                let known = inside.binary_search(&link).ok();
                let j = known.or_else(|| (inside.len()..all.len()).find(|&j| all[j] == link)).unwrap_or(all.len());
                if j == all.len() {
                    all.push(link);
                    up.push(j);
                }
                let (a, b) = (root(&mut up, i), root(&mut up, j));
                up[a] = b;
            }
        }
        // for every group the lowest one outside
        let mut lowest = vec![u32::MAX; all.len()];
        let mut many = vec![0; all.len()];
        for j in inside.len()..all.len() {
            let r = root(&mut up, j);
            lowest[r] = lowest[r].min(all[j]);
            many[r] += 1;
        }
        let mut seams = Seams::default();
        for (i, &id) in inside.iter().enumerate().filter(|(_, id)| bond.has(&tiles[**id as usize])) {
            let outside = lowest[root(&mut up, i)];
            if outside == u32::MAX {
                return None;
            }
            seams.inside.push((id, outside));
        }
        for j in inside.len()..all.len() {
            let r = root(&mut up, j);
            if many[r] > 1 {
                seams.outside.push((all[j], lowest[r]));
            }
        }
        seams.outside.sort_unstable();
        seams.shores.extend(shores.into_iter().map(|(water, i)| (water, lowest[root(&mut up, i)])));
        seams.shores.sort_unstable();
        seams.shores.dedup();
        Some(seams)
    }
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
    if let Some(&side) = w.side.get(i) {
        t |= u32::from(side) << SIDE_SHIFT;
    }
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

impl Tiling {
    pub fn new(w: &World) -> Self {
        let (across, down) = w.squares(SQUARE);
        let mut t = Tiling {
            across,
            down,
            tile_of: Pieces::of(0, w.cells()),
            tiles: Pieces::of(Tile::default(), FIRST_REAL as usize),
            free: Vec::new(),
            by_square: Pieces::of(Vec::new(), (across * down) as usize),
            firsts: Default::default(),
            late: None,
            #[cfg(test)]
            all_anew: 0,
        };
        for sy in 0..down {
            for sx in 0..across {
                t.tile_square(w, sx, sy);
            }
        }
        (0..t.by_square.len()).for_each(|si| t.relink(w, si));
        BONDS.into_iter().for_each(|bond| t.recompute_components(bond));
        t
    }

    fn alloc(&mut self) -> u32 {
        if let Some(id) = self.free.pop() {
            self.tiles[id as usize] = Tile::default();
            id
        } else {
            self.tiles.push(Tile::default());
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
                    self.tile_of.set(i, w.owner[i] as u32);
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
                    self.tile_of.set(w.idx(*m), id);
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
                let t = &mut self.tiles[id as usize];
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

    /// Recompute the links of the tiles of a square from their cells.
    fn relink(&mut self, w: &World, square: usize) {
        let own = &self.by_square[square];
        let Some(&first) = own.first() else { return };
        // (they mostly follow each other)
        let place = |id: u32| match own.get(id.wrapping_sub(first) as usize) {
            Some(&there) if there == id => Some(id.wrapping_sub(first) as usize),
            _ => own.iter().position(|&o| o == id),
        };
        let mut links = vec![Vec::new(); own.len()];
        let (x0, y0) = (square as i32 % self.across * SQUARE, square as i32 / self.across * SQUARE);
        for y in y0..(y0 + SQUARE).min(w.h) {
            for x in x0..(x0 + SQUARE).min(w.w) {
                let p = Pos::new(x, y);
                let id = self.tile_of[w.idx(p)];
                if id < FIRST_REAL {
                    continue;
                }
                let mut known = None;
                for (dx, dy) in DIRS {
                    let n = p.offset(dx, dy);
                    if !w.inside(n) {
                        continue;
                    }
                    let o = self.tile_of[w.idx(n)];
                    if o < FIRST_REAL || o == id {
                        continue;
                    }
                    if known.is_none() {
                        known = place(id);
                    }
                    let Some(k) = known else { break };
                    if !links[k].contains(&o) {
                        links[k].push(o);
                    }
                }
            }
        }
        for (k, links) in links.into_iter().enumerate() {
            let id = self.by_square[square][k] as usize;
            if self.tiles[id].links != links {
                self.tiles[id].links = links;
            }
        }
    }

    /// Sectors (connectivity over shared class bits) or eco-sectors
    /// (connected tiles of the same owner > 0).
    fn recompute_components(&mut self, bond: Bond) {
        let tiles: Vec<&Tile> = self.tiles.iter().collect();
        let mut numbers = vec![0u32; tiles.len()];
        let mut firsts = Vec::new();
        let mut open = Vec::new();
        for start in FIRST_REAL..tiles.len() as u32 {
            let t = tiles[start as usize];
            if !t.alive || numbers[start as usize] != 0 || bond == Bond::Eco && t.owner() == 0 {
                continue;
            }
            let (class, owner, side) = (t.ty & CLASSES, t.owner(), t.ty & SIDE);
            firsts.push(self.square_index(t.center.x / SQUARE, t.center.y / SQUARE));
            let number = firsts.len() as u32;
            numbers[start as usize] = number;
            open.push(start);
            while let Some(id) = open.pop() {
                for &n in &tiles[id as usize].links {
                    let (own, t) = (&mut numbers[n as usize], tiles[n as usize]);
                    let joins = match bond {
                        Bond::Sector => t.ty & class != 0,
                        Bond::Eco => t.owner() == owner && t.ty & CLASS_LAND != 0,
                    };
                    if *own == 0 && t.alive && joins && t.ty & SIDE == side {
                        *own = number;
                        open.push(n);
                    }
                }
            }
        }
        for (i, number) in numbers.into_iter().enumerate() {
            if bond.number(&self.tiles[i]) != number {
                *bond.number_mut(&mut self.tiles[i]) = number;
            }
        }
        self.firsts[bond as usize] = Arc::new(firsts);
    }

    /// The seams of the tiles in some squares, if none of these tiles belongs to a component that has
    /// its first tile there or later: the numbers go by that.
    fn seams(&self, squares: &[usize], bond: Bond) -> Option<Seams> {
        if !self.begin_earlier(squares, bond) {
            return None;
        }
        let mut inside: Vec<u32> = squares.iter().flat_map(|&s| self.by_square[s].iter().copied()).collect();
        inside.sort_unstable();
        Seams::of(&self.tiles, &inside, bond)
    }

    fn begin_earlier(&self, squares: &[usize], bond: Bond) -> bool {
        let earlier = |square: usize, t: &Tile| match bond.number(t) {
            0 => true,
            n => self.firsts[bond as usize][n as usize - 1] < square,
        };
        squares.iter().all(|&s| self.by_square[s].iter().all(|&id| earlier(s, &self.tiles[id as usize])))
    }

    /// After squares were cut anew: if the land around them hangs together through them as `before`,
    /// all components are what they were, and the new tiles get their numbers.
    fn keep_components(&mut self, squares: &[usize], bond: Bond, before: Seams) -> bool {
        // (the new tiles have no numbers yet)
        let Some(now) = self.seams(squares, bond) else { return false };
        if now.outside != before.outside || now.shores != before.shores {
            return false;
        }
        for (id, outside) in now.inside {
            let number = bond.number(&self.tiles[outside as usize]);
            *bond.number_mut(&mut self.tiles[id as usize]) = number;
        }
        self.begin_earlier(squares, bond)
    }

    /// Much is about to change at once: until [`Tiling::catch_up`] the tiles stay as they are. (For
    /// every single change the whole map may have to be gone through: a town that falls house by
    /// house took the third of a second.)
    pub(crate) fn hold(&mut self) {
        self.late.get_or_insert_default();
    }

    /// The tiles of all that has changed since [`Tiling::hold`].
    pub(crate) fn catch_up(&mut self, w: &World) {
        let cells = self.late.take().unwrap_or_default();
        if !cells.is_empty() {
            self.update(w, &cells);
        }
    }

    /// Re-tile the squares containing `cells` after flags/owners changed.
    pub fn update(&mut self, w: &World, cells: &[Pos]) {
        if let Some(late) = &mut self.late {
            return late.extend_from_slice(cells);
        }
        let mut squares: Vec<(i32, i32)> =
            cells.iter().map(|p| (p.x / SQUARE, p.y / SQUARE)).collect();
        squares.sort();
        squares.dedup();
        let numbers: Vec<usize> = squares.iter().map(|&(sx, sy)| self.square_index(sx, sy)).collect();
        let before = BONDS.map(|bond| self.seams(&numbers, bond));
        let mut touched: Vec<usize> = Vec::new();
        // the tiles have the numbers that they would have in a new tiling
        let mut in_order = true;
        for (&(sx, sy), &si) in squares.iter().zip(&numbers) {
            let old = std::mem::take(&mut self.by_square[si]);
            // (the lowest number is given away first)
            for &id in old.iter().rev() {
                self.tiles[id as usize].alive = false;
                self.free.push(id);
            }
            self.tile_square(w, sx, sy);
            in_order &= self.by_square[si] == old;
            // neighbouring squares' tiles may link into this square
            for (nx, ny) in (sy - 1..=sy + 1).flat_map(|y| (sx - 1..=sx + 1).map(move |x| (x, y))) {
                if nx >= 0 && ny >= 0 && nx < self.across && ny < self.down {
                    touched.push(self.square_index(nx, ny));
                }
            }
        }
        touched.sort_unstable();
        touched.dedup();
        for square in touched {
            self.relink(w, square);
        }
        let mut before = before.into_iter();
        let kept = BONDS.map(|bond| before.next().flatten().is_some_and(|before| self.keep_components(&numbers, bond, before)));
        if !in_order {
            self.canonicalize(w, &squares);
        }
        for (bond, _) in BONDS.into_iter().zip(kept).filter(|(_, kept)| !kept) {
            self.recompute_components(bond);
        }
        #[cfg(test)]
        {
            self.all_anew += kept.contains(&false) as u32;
        }
    }

    /// The wall of peace has gone; `along`: the cells beside which it was. All else of the land is
    /// what it was, so the other squares need not be cut anew.
    pub(crate) fn wall_gone(&mut self, w: &World, along: &[Pos]) {
        for i in FIRST_REAL as usize..self.tiles.len() {
            if self.tiles[i].ty & SIDE != 0 {
                self.tiles[i].ty &= !SIDE;
            }
        }
        self.update(w, along);
        BONDS.into_iter().for_each(|bond| self.recompute_components(bond));
    }

    /// Renumber tiles in square order, as `new` would number them, so the
    /// tiling only depends on the world and not on its update history
    /// (snapshots rebuild it; multiplayer resync needs identical paths).
    /// `changed`: the squares that were cut anew, sorted. In all others the
    /// numbers follow each other already.
    fn canonicalize(&mut self, w: &World, changed: &[(i32, i32)]) {
        let mut old = std::mem::take(&mut self.tiles).to_vec();
        let mut map = vec![0u32; old.len()];
        let mut tiles: Vec<Tile> = Vec::with_capacity(old.len());
        tiles.extend((0..FIRST_REAL).map(|_| Tile::default()));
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
        self.tiles = tiles.into();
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
        change_and_compare(false, false);
        change_and_compare(false, true);
        // Nothing is worked out for nothing: in 32 of the 60 rounds the changed squares have, before or
        // after, the first square of some area. (Counted by another program, cell by cell. This land
        // has many areas for its size; on that of a match it is seldom.)
        assert_eq!(change_and_compare(true, true), 32, "so often all components were worked out");
    }

    /// Changes that wait are all there in the end, as if each had been seen to at once; until then
    /// the tiles are the old ones. (Otherwise people would walk by land that is not there, and a
    /// match that is loaded again would go on in another way.)
    #[test]
    fn held_back_it_catches_up() {
        let mut w = world(70, 53, Edge::End);
        (0..w.cells()).for_each(|i| w.ground[i] = 16);
        let mut t = Tiling::new(&w);
        let before = t.tile_of.clone();
        t.hold();
        for (n, at) in [(1, Pos::new(5, 5)), (2, Pos::new(30, 20)), (0, Pos::new(5, 5)), (3, Pos::new(50, 40))] {
            let cells: Vec<Pos> = (0..64).map(|i| at.offset(i % 8, i / 8)).collect();
            for &c in &cells {
                let i = w.idx(c);
                w.owner[i] = n;
                w.flags[i] ^= if c.x % 3 == 0 { flag::BLOCKED } else { 0 };
            }
            t.update(&w, &cells);
            assert_eq!(t.tile_of, before);
        }
        t.catch_up(&w);
        let new = Tiling::new(&w);
        assert_ne!(t.tile_of, before);
        assert_eq!((&t.tile_of, &t.by_square), (&new.tile_of, &new.by_square));
        assert!(t.firsts == new.firsts && t.late.is_none());
        // and from then on every change is seen to at once again
        let c = Pos::new(60, 10);
        let i = w.idx(c);
        w.owner[i] = 2;
        t.update(&w, &[c]);
        assert_eq!(t.tile_of, Tiling::new(&w).tile_of);
    }

    /// Answers how often all components were worked out. `small`: only little things change, as when
    /// somebody builds on a large land; `dry`: nobody owns water.
    fn change_and_compare(small: bool, dry: bool) -> u32 {
        let mut w = if small { world(200, 150, Edge::End) } else { world(70, 53, Edge::End) };
        let mut n = 1u32;
        let mut next = |below: usize| {
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (n >> 8) as usize % below
        };
        if small {
            for i in 0..w.cells() {
                let p = w.pos(i);
                let is_lake = p.x % 50 < 12 && p.y % 40 < 9;
                w.ground[i] = if is_lake { 0 } else { 16 };
                w.owner[i] = if is_lake { 0 } else { ((p.x / 60 + p.y / 50) % 4) as u8 };
            }
        }
        for _ in 0..if small { 3000 } else { 600 } {
            let i = next(w.cells());
            w.flags[i] |= flag::BLOCKED;
            if !small {
                w.ground[i] = 16;
            }
        }
        let mut t = Tiling::new(&w);
        for round in 0..60 {
            // a few cells here and there, sometimes a whole area
            let mut cells = Vec::new();
            for _ in 0..1 + next(3) {
                let (at, size) = (w.pos(next(w.cells())), if small { 1 + next(3) as i32 } else { [1, 1, 3, 20][next(4)] });
                let (what, owner) = (if small { 0 } else { next(3) }, next(4) as u8);
                for (x, y) in (0..size).flat_map(|y| (0..size).map(move |x| (x, y))) {
                    let p = at.offset(x, y);
                    if !w.inside(p) {
                        continue;
                    }
                    let i = w.idx(p);
                    match what {
                        0 => w.flags[i] ^= flag::BLOCKED,
                        1 => w.ground[i] = 16,
                        _ if dry && w.ground[i] != 16 => {}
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
            assert!(t.firsts == new.firsts, "round {round}");
        }
        t.all_anew
    }
    /// The wall of peace parts the land, and once it is gone, the tiles are those of a land that never had one.
    #[test]
    fn a_wall_comes_and_goes() {
        let mut w = world(120, 90, Edge::End);
        for i in 0..w.cells() {
            let p = w.pos(i);
            // (a lake across the border, land of both, and things in the way)
            w.ground[i] = if p.y % 40 < 9 && (30..90).contains(&p.x) { 0 } else { 16 };
            w.owner[i] = if p.x < 40 { 1 } else { 2 * u8::from(p.x > 80) };
            w.flags[i] = if (p.x * 7 + p.y * 13) % 29 == 0 { flag::BLOCKED } else { 0 };
        }
        let free = Tiling::new(&w);
        let (a, b) = (Pos::new(10, 20), Pos::new(110, 70));
        assert_eq!(free.sector(&w, a), free.sector(&w, b));
        w.side = crate::wall::parts(w.w, w.h, w.edge, &[(a, 1), (b, 2)], &|_| 0).into();
        let mut t = Tiling::new(&w);
        assert_ne!(t.sector(&w, a), t.sector(&w, b));
        let whose = |t: &Tiling, side: u8| {
            let mut all: Vec<u32> = (0..w.cells()).filter(|&i| w.side[i] == side).map(|i| t.sector(&w, w.pos(i))).filter(|s| *s != 0).collect();
            all.sort_unstable();
            all.dedup();
            all
        };
        let (one, two) = (whose(&t, 1), whose(&t, 2));
        assert!(!one.is_empty() && !two.is_empty() && one.iter().all(|s| !two.contains(s)), "{one:?} {two:?}");
        let along = crate::wall::along(&w);
        w.side = Default::default();
        t.wall_gone(&w, &along);
        assert_eq!((&t.tile_of, &t.by_square), (&free.tile_of, &free.by_square));
        let told = |t: &Tiling| t.tiles.iter().map(|t| (t.ty, t.size, t.center, t.sector, t.eco, t.links.clone())).collect::<Vec<_>>();
        assert_eq!(told(&t), told(&free));
        assert!(t.firsts == free.firsts);
    }
}

//! Per-cell world state.

use crate::entity::Id;
use crate::grid::Pos;
use wusel_formats::map::MapFile;
use wusel_threads::pieces::Pieces;

/// World flag bits.
pub mod flag {
    pub const BLOCKED: u8 = 0x01;
    pub const REPELLING: u8 = 0x02;
    pub const DARK: u8 = 0x04;
    pub const BUILDING: u8 = 0x08;
    pub const DIG: u8 = 0x10;
    pub const WORK: u8 = 0x20;
    pub const DECO: u8 = 0x40;
    pub const MILITARY: u8 = 0x80;
    /// Placement test mask (all but WORK and MILITARY).
    pub const PLACEMENT: u8 = 0x5F;
}

/// Ground property bits.
pub mod ground {
    pub const LAND: u8 = 1;
    pub const WATER: u8 = 2;
    pub const SLOW: u8 = 4;
    pub const BLOCKED: u8 = 16;

    pub fn props(g: u8) -> u8 {
        match g {
            0x00..=0x08 => WATER | BLOCKED,
            0x11 | 0x20 | 0x21 | 0x23 => LAND | SLOW,
            0x80 | 0x81 | 0x50 | 0x51 => LAND | BLOCKED,
            0x70..=0x72 => 0,
            _ => LAND,
        }
    }

    pub fn is_water(g: u8) -> bool {
        g <= 8
    }

    /// Grass family: walk counts (roads) exist here.
    pub fn grass_family(g: u8) -> bool {
        g & 0xF0 == 0x10
    }

    pub const DUSTY_PATH: u8 = 0x1C;
    pub const PAVED_PATH: u8 = 0x1D;
    pub const GRASS: u8 = 0x10;

    /// Grass or a path (`new`) may lie beside this ground: there are pictures in which one
    /// runs into the other.
    pub fn goes_beside(new: u8, other: u8) -> bool {
        match new {
            DUSTY_PATH | PAVED_PATH => matches!(other, GRASS | DUSTY_PATH | PAVED_PATH),
            GRASS => matches!(other, 0x10 | 0x11 | 0x12 | 0x14 | 0x15 | 0x17 | 0x19 | 0x1C | 0x1D | 0x30 | 0x60..=0x63 | 0x72),
            _ => new == other,
        }
    }
}

/// Move-cost classes.
pub mod cost {
    pub const PAVED: u8 = 0;
    pub const DUSTY: u8 = 1;
    pub const NORMAL: u8 = 2;
    pub const REPELLED: u8 = 7;
}

/// What lies beyond the map's edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Edge {
    /// Nothing: the map ends there.
    #[default]
    End,
    /// The opposite side. A step over the top or bottom edge also moves
    /// `shift` cells sideways (maps whose rows are staggered lean by half
    /// their height in these axes).
    Wrap { shift: i32 },
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct World {
    /// Cells per row and number of rows.
    pub w: i32,
    pub h: i32,
    pub edge: Edge,
    pub height: Pieces<u8>,
    pub ground: Pieces<u8>,
    /// Landscape byte 2: brightness (bits 0–3) and terrain flags.
    pub shade: Pieces<u8>,
    pub flags: Pieces<u8>,
    /// Moving entity standing on the cell (or building at its hotspot).
    pub map_obj: Pieces<Id, 256>,
    /// Decoration object type on the cell (0 = none).
    pub deco: Pieces<u16>,
    /// Stage of the cell's object (trees: 0..2 growing, 3 grown, 4+ felled).
    pub deco_stage: Pieces<u8>,
    /// Pile entity on the cell (0 = none).
    pub pile: Pieces<Id, 256>,
    /// High nibble kind, low nibble amount.
    pub resource: Pieces<u8>,
    /// Bits 0–2 move-cost class, bits 3–7 walk count.
    pub walk: Pieces<u8, 256>,
    /// Owner: player from 1 on, 0 = nobody.
    pub owner: Pieces<u8>,
    /// Bumped whenever ground types/heights change (renderer refresh).
    pub ground_version: u64,
    /// Cells whose ground changed since the ship water map last looked at
    /// them (vehicle.rs `ensure_water`); `None` = too many, rebuild it all.
    #[serde(skip)]
    pub ground_dirty: Option<Vec<u32>>,
    /// Bumped whenever map objects change (renderer refresh).
    #[serde(default)]
    pub deco_version: u64,
}

impl World {
    /// The ground of cell `i` changed: renderer refresh + water map update.
    pub fn ground_changed(&mut self, i: usize) {
        self.ground_version += 1;
        self.note_ground(i);
    }

    /// The height of cell `c` changed: its brightness and that of the cells above it.
    pub fn relight(&mut self, c: Pos) {
        for p in [c, c.offset(0, -1), c.offset(-1, -1)] {
            if self.inside(p) && self.inside(p.offset(0, 1)) {
                let (a, b) = (self.idx(p), self.idx(p.offset(0, 1)));
                let br = (8 + self.height[a] as i32 - self.height[b] as i32).clamp(3, 15) as u8;
                self.shade[a] = (self.shade[a] & 0xF0) | br;
            }
        }
    }

    /// Remember a changed cell for the water map without a renderer refresh.
    pub fn note_ground(&mut self, i: usize) {
        if let Some(d) = &mut self.ground_dirty {
            if d.len() >= 1 << 16 {
                self.ground_dirty = None;
            } else {
                d.push(i as u32);
            }
        }
    }

    /// Index of a cell. On a map that wraps, any position names a cell.
    #[inline]
    pub fn idx(&self, p: Pos) -> usize {
        if let Edge::Wrap { shift } = self.edge {
            return self.wrap_idx(p, shift);
        }
        (p.y * self.w + p.x) as usize
    }

    /// Out of line: `idx` is everywhere in code that maps with an edge run.
    #[inline(never)]
    fn wrap_idx(&self, p: Pos, shift: i32) -> usize {
        let p = self.wrap(p, shift);
        (p.y * self.w + p.x) as usize
    }

    #[inline]
    fn wrap(&self, p: Pos, shift: i32) -> Pos {
        let k = p.y.div_euclid(self.h);
        Pos::new((p.x - k * shift).rem_euclid(self.w), p.y - k * self.h)
    }

    /// The cell of an index.
    #[inline]
    pub fn pos(&self, i: usize) -> Pos {
        Pos::new(i as i32 % self.w, i as i32 / self.w)
    }

    /// The position within 0..w, 0..h that names the same cell (unchanged
    /// where the map ends at its edge).
    pub fn wrapped(&self, p: Pos) -> Pos {
        match self.edge {
            Edge::End => p,
            Edge::Wrap { shift } => self.wrap(p, shift),
        }
    }

    #[inline]
    pub fn inside(&self, p: Pos) -> bool {
        (p.x >= 0 && p.y >= 0 && p.x < self.w && p.y < self.h) || self.edge != Edge::End
    }

    /// Fewer than `margin` cells from the end of the map.
    #[inline]
    pub fn near_edge(&self, p: Pos, margin: i32) -> bool {
        self.edge == Edge::End
            && (p.x < margin || p.y < margin || p.x >= self.w - margin || p.y >= self.h - margin)
    }

    pub fn cells(&self) -> usize {
        (self.w * self.h) as usize
    }

    /// Number of squares of `side` cells across and down.
    pub fn squares(&self, side: i32) -> (i32, i32) {
        ((self.w + side - 1) / side, (self.h + side - 1) / side)
    }

    pub fn flag(&self, p: Pos, f: u8) -> bool {
        self.inside(p) && self.flags[self.idx(p)] & f != 0
    }

    pub fn blocked(&self, p: Pos) -> bool {
        !self.inside(p) || self.flags[self.idx(p)] & flag::BLOCKED != 0
    }

    /// Free for a settler: not blocked and nobody standing there.
    pub fn free(&self, p: Pos) -> bool {
        !self.blocked(p) && self.map_obj[self.idx(p)] == 0
    }

    pub fn move_class(&self, p: Pos) -> u8 {
        self.walk[self.idx(p)] & 7
    }

    pub fn set_move_class(&mut self, p: Pos, c: u8) {
        let i = self.idx(p);
        self.walk[i] = (self.walk[i] & !7) | (c & 7);
    }

    pub fn owner_at(&self, p: Pos) -> u8 {
        if self.inside(p) {
            self.owner[self.idx(p)]
        } else {
            0
        }
    }

    pub fn from_map(map: &MapFile) -> wusel_formats::Result<Self> {
        let land = map.landscape()?;
        let (w, h) = (land.w as i32, land.h as i32);
        let cells = (w * h) as usize;
        let mut w = World {
            w,
            h,
            edge: Edge::End,
            height: land.tiles.iter().map(|t| t.height).collect(),
            ground: land.tiles.iter().map(|t| t.terrain).collect(),
            shade: land.tiles.iter().map(|t| t.sub).collect(),
            flags: Pieces::of(0, cells),
            map_obj: Pieces::of(0, cells),
            deco: Pieces::of(0, cells),
            deco_stage: Pieces::of(3, cells),
            pile: Pieces::of(0, cells),
            resource: Pieces::of(0, cells),
            walk: Pieces::of(cost::NORMAL, cells),
            owner: Pieces::of(0, cells),
            ground_version: 0,
            ground_dirty: None,
            deco_version: 0,
        };
        if let Some(c) = map.chunk(wusel_formats::map::kind::OBJECTS) {
            let d = map.unpack(c)?;
            let players = map.general().map_or(0, |g| g.player_count as usize).clamp(8, crate::MAX_PLAYERS);
            for i in 0..cells.min(d.len() / 4) {
                let r = &d[i * 4..i * 4 + 4];
                w.deco[i] = r[0] as u16;
                if !ground::is_water(w.ground[i]) {
                    w.owner[i] = r[1].min(players as u8);
                }
                w.flags[i] = r[2] & !flag::DARK;
                w.resource[i] = r[3];
            }
        }
        for i in 0..cells {
            if w.shade[i] & 0x40 != 0 {
                w.flags[i] |= flag::DARK;
            }
            w.mark_ground(i);
        }
        Ok(w)
    }

    /// What follows from the ground of a cell of the map: is it blocked, how fast is it.
    pub(crate) fn mark_ground(&mut self, i: usize) {
        let g = self.ground[i];
        if ground::props(g) & ground::BLOCKED != 0 || self.near_edge(self.pos(i), 1) {
            self.flags[i] |= flag::BLOCKED;
        }
        self.walk[i] = if self.flags[i] & flag::REPELLING != 0 {
            cost::REPELLED
        } else if g == ground::DUSTY_PATH {
            cost::DUSTY
        } else if g == ground::PAVED_PATH {
            cost::PAVED | (15 << 3)
        } else {
            cost::NORMAL
        };
    }

    /// A carrier stepped onto `p`: grow the road there.
    pub fn increase_walk_count(&mut self, p: Pos) {
        let i = self.idx(p);
        if !ground::grass_family(self.ground[i]) {
            return;
        }
        let n = ((self.walk[i] >> 3) + 1) & 31;
        self.walk[i] = (self.walk[i] & 7) | (n << 3);
        match n {
            10 => self.set_road(i, cost::DUSTY, ground::DUSTY_PATH),
            15 => self.set_road(i, cost::PAVED, ground::PAVED_PATH),
            _ => {}
        }
    }

    /// World-time cursor visit: roads fade slowly.
    pub fn decrease_walk_count(&mut self, i: usize) {
        let n = self.walk[i] >> 3;
        if n == 0 || !ground::grass_family(self.ground[i]) {
            return;
        }
        let n = n - 1;
        self.walk[i] = (self.walk[i] & 7) | (n << 3);
        match n {
            10 => self.set_road(i, cost::DUSTY, ground::DUSTY_PATH),
            6 => self.set_road(i, cost::NORMAL, ground::GRASS),
            _ => {}
        }
    }

    /// The ground of a cell may turn into grass or a path (`new`) only where it goes with all
    /// six neighbours. So a site on a beach or in a desert keeps its ground, and paths end
    /// before they reach other ground than grass.
    pub fn may_become(&self, p: Pos, new: u8) -> bool {
        (0..6).map(|d| p.step(d)).all(|n| !self.inside(n) || ground::goes_beside(new, self.ground[self.idx(n)]))
    }

    /// Bare earth, where builders have trodden or dug.
    pub fn bare_earth(&mut self, p: Pos) {
        let i = self.idx(p);
        if self.ground[i] != ground::DUSTY_PATH && self.may_become(p, ground::DUSTY_PATH) {
            self.ground[i] = ground::DUSTY_PATH;
            self.ground_changed(i);
        }
    }

    /// A path becomes grass again.
    pub(crate) fn clear_road(&mut self, i: usize) {
        if matches!(self.ground[i], ground::DUSTY_PATH | ground::PAVED_PATH) {
            let class = if self.walk[i] & 7 == cost::REPELLED { cost::REPELLED } else { cost::NORMAL };
            (self.ground[i], self.walk[i]) = (ground::GRASS, class);
            self.ground_changed(i);
        }
    }

    fn set_road(&mut self, i: usize, class: u8, g: u8) {
        if self.walk[i] & 7 == cost::REPELLED {
            return;
        }
        self.walk[i] = (self.walk[i] & !7) | class;
        // the road texture only replaces ground of the same properties (e.g.
        // not the slow grass→mountain edge): pathfinding tiles stay valid
        if self.ground[i] != g && ground::props(self.ground[i]) == ground::props(g) && self.may_become(self.pos(i), g) {
            self.ground[i] = g;
            self.ground_changed(i);
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::grid::DIRS;

    pub(crate) fn world(w: i32, h: i32, edge: Edge) -> World {
        let n = (w * h) as usize;
        World {
            w,
            h,
            edge,
            height: Pieces::of(0, n),
            ground: Pieces::of(0, n),
            shade: Pieces::of(0, n),
            flags: Pieces::of(0, n),
            map_obj: Pieces::of(0, n),
            deco: Pieces::of(0, n),
            deco_stage: Pieces::of(0, n),
            pile: Pieces::of(0, n),
            resource: Pieces::of(0, n),
            walk: Pieces::of(0, n),
            owner: Pieces::of(0, n),
            ground_version: 0,
            ground_dirty: None,
            deco_version: 0,
        }
    }

    #[test]
    fn rectangle_that_ends() {
        let w = world(12, 7, Edge::End);
        for i in 0..w.cells() {
            assert_eq!(w.idx(w.pos(i)), i);
        }
        assert!(w.inside(Pos::new(11, 6)) && !w.inside(Pos::new(6, 7)) && !w.inside(Pos::new(-1, 0)));
        assert!(w.near_edge(Pos::new(5, 5), 2) && !w.near_edge(Pos::new(5, 4), 2));
        assert_eq!(w.squares(5), (3, 2));
    }

    #[test]
    fn earth_stays_away_from_sand() {
        // grass with a beach (column 6) and an edge of rock (column 0)
        let mut w = world(12, 8, Edge::End);
        for i in 0..w.cells() {
            w.ground[i] = match w.pos(i).x {
                0 => 0x11,
                6 => 0x30,
                _ => ground::GRASS,
            };
        }
        for i in 0..w.cells() {
            w.bare_earth(w.pos(i));
        }
        for i in 0..w.cells() {
            let p = w.pos(i);
            let earth = matches!(p.x, 2..=4 | 8..=11);
            assert_eq!(w.ground[i] == ground::DUSTY_PATH, earth, "{p:?}");
            // everything lies beside something it goes with
            for n in (0..6).map(|d| p.step(d)).filter(|&n| w.inside(n)) {
                let (a, b) = (w.ground[i], w.ground[w.idx(n)]);
                assert!(a == b || ground::goes_beside(a, b) || ground::goes_beside(b, a), "{a} beside {b}");
            }
        }
        // a road over it has the speed of a road, but its picture only on the earth and grass
        let (road, sand) = (Pos::new(3, 4), Pos::new(5, 4));
        for _ in 0..15 {
            w.increase_walk_count(road);
            w.increase_walk_count(sand);
        }
        assert_eq!((w.move_class(road), w.ground[w.idx(road)]), (cost::PAVED, ground::PAVED_PATH));
        assert_eq!((w.move_class(sand), w.ground[w.idx(sand)]), (cost::PAVED, ground::GRASS));
    }

    /// Every cell of a wrapping map has six different neighbours, and each
    /// step can be taken back.
    #[test]
    fn wrapping_neighbours() {
        for (w, h, shift) in [(12, 8, 0), (12, 8, 4), (8, 12, 6)] {
            let g = world(w, h, Edge::Wrap { shift });
            for i in 0..g.cells() {
                let p = g.pos(i);
                let mut seen: Vec<usize> = (0..6).map(|d| g.idx(p.step(d))).collect();
                for (d, &j) in seen.iter().enumerate() {
                    assert_eq!(g.idx(g.pos(j).step(crate::grid::opposite(d as u8))), i);
                }
                seen.sort();
                seen.dedup();
                assert_eq!(seen.len(), DIRS.len());
                assert!(!g.near_edge(p, 16));
            }
            // once around in every direction leads home
            assert_eq!(g.wrapped(Pos::new(3 + w, 2)), Pos::new(3, 2));
            assert_eq!(g.wrapped(Pos::new(3 + shift, 2 + h)), Pos::new(3, 2));
            assert_eq!(g.wrapped(Pos::new(3 - shift, 2 - h)), Pos::new(3, 2));
        }
    }
}

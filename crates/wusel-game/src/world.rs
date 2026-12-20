//! Per-cell world state.

use crate::grid::Pos;
use wusel_formats::map::MapFile;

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
}

/// Move-cost classes.
pub mod cost {
    pub const PAVED: u8 = 0;
    pub const DUSTY: u8 = 1;
    pub const NORMAL: u8 = 2;
    pub const REPELLED: u8 = 7;
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct World {
    pub size: i32,
    pub height: Vec<u8>,
    pub ground: Vec<u8>,
    /// Landscape byte 2: brightness (bits 0–3) and terrain flags.
    pub shade: Vec<u8>,
    pub flags: Vec<u8>,
    /// Moving entity standing on the cell (or building at its hotspot).
    pub map_obj: Vec<u16>,
    /// Decoration object type on the cell (0 = none).
    pub deco: Vec<u16>,
    /// Stage of the cell's object (trees: 0..2 growing, 3 grown, 4+ felled).
    pub deco_stage: Vec<u8>,
    /// Pile entity on the cell (0 = none).
    pub pile: Vec<u16>,
    /// High nibble kind, low nibble amount.
    pub resource: Vec<u8>,
    /// Bits 0–2 move-cost class, bits 3–7 walk count.
    pub walk: Vec<u8>,
    /// Owner player 1..8, 0 = nobody.
    pub owner: Vec<u8>,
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

    pub fn idx(&self, p: Pos) -> usize {
        (p.y * self.size + p.x) as usize
    }

    pub fn inside(&self, p: Pos) -> bool {
        p.x >= 0 && p.y >= 0 && p.x < self.size && p.y < self.size
    }

    pub fn cells(&self) -> usize {
        (self.size * self.size) as usize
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
        let n = land.size as i32;
        let cells = (n * n) as usize;
        let mut w = World {
            size: n,
            height: land.tiles.iter().map(|t| t.height).collect(),
            ground: land.tiles.iter().map(|t| t.terrain).collect(),
            shade: land.tiles.iter().map(|t| t.sub).collect(),
            flags: vec![0; cells],
            map_obj: vec![0; cells],
            deco: vec![0; cells],
            deco_stage: vec![3; cells],
            pile: vec![0; cells],
            resource: vec![0; cells],
            walk: vec![cost::NORMAL; cells],
            owner: vec![0; cells],
            ground_version: 0,
            ground_dirty: None,
            deco_version: 0,
        };
        if let Some(c) = map.chunk(wusel_formats::map::kind::OBJECTS) {
            let d = map.unpack(c)?;
            for i in 0..cells.min(d.len() / 4) {
                let r = &d[i * 4..i * 4 + 4];
                w.deco[i] = r[0] as u16;
                if !ground::is_water(w.ground[i]) {
                    w.owner[i] = r[1].min(8);
                }
                w.flags[i] = r[2] & !flag::DARK;
                w.resource[i] = r[3];
            }
        }
        for i in 0..cells {
            let (x, y) = (i as i32 % n, i as i32 / n);
            let g = w.ground[i];
            if w.shade[i] & 0x40 != 0 {
                w.flags[i] |= flag::DARK;
            }
            if ground::props(g) & ground::BLOCKED != 0
                || x == 0
                || y == 0
                || x == n - 1
                || y == n - 1
            {
                w.flags[i] |= flag::BLOCKED;
            }
            w.walk[i] = if w.flags[i] & flag::REPELLING != 0 {
                cost::REPELLED
            } else if g == ground::DUSTY_PATH {
                cost::DUSTY
            } else if g == ground::PAVED_PATH {
                cost::PAVED | (15 << 3)
            } else {
                cost::NORMAL
            };
        }
        Ok(w)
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

    fn set_road(&mut self, i: usize, class: u8, g: u8) {
        if self.walk[i] & 7 == cost::REPELLED {
            return;
        }
        self.walk[i] = (self.walk[i] & !7) | class;
        // the road texture only replaces ground of the same properties (e.g.
        // not the slow grass→mountain edge): pathfinding tiles stay valid
        if self.ground[i] != g && ground::props(self.ground[i]) == ground::props(g) {
            self.ground[i] = g;
            self.ground_changed(i);
        }
    }
}

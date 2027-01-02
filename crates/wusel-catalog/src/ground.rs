// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of a map in terms all games share: what a picture of it needs.

use crate::maps::Land;

/// What the ground looks like from far above.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Surface {
    #[default]
    Water,
    /// Dark standing water of the wastelands.
    Moor,
    River,
    Beach,
    Grass,
    /// Savannah, steppe.
    Dry,
    Desert,
    Swamp,
    Mud,
    Mountain,
    Snow,
    Ice,
    /// Land in winter that is not all white.
    Tundra,
    /// Land around volcanoes.
    Waste,
    Lava,
    /// Land spoiled by the Dark Tribe.
    Dark,
}

impl Surface {
    /// In the order of their numbers.
    pub const ALL: [Surface; 16] = [
        Surface::Water,
        Surface::Moor,
        Surface::River,
        Surface::Beach,
        Surface::Grass,
        Surface::Dry,
        Surface::Desert,
        Surface::Swamp,
        Surface::Mud,
        Surface::Mountain,
        Surface::Snow,
        Surface::Ice,
        Surface::Tundra,
        Surface::Waste,
        Surface::Lava,
        Surface::Dark,
    ];
    pub const COUNT: usize = Self::ALL.len();

    pub fn is_water(self) -> bool {
        matches!(self, Surface::Water | Surface::Moor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cell {
    pub surface: Surface,
    pub height: u8,
    pub tree: bool,
}

/// How the cells lie next to each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grid {
    /// Every row half a cell further left than the one above (III, IV).
    Skewed,
    /// Two triangles per point; every other row one cell to the right (II).
    Triangles,
    /// Rows straight below each other.
    Square,
}

impl Grid {
    pub(crate) fn row_height(self) -> f32 {
        match self {
            Grid::Skewed => 0.866,
            Grid::Triangles => 1.732,
            Grid::Square => 1.0,
        }
    }
}

/// Where a player starts, in cells.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    /// Counted from 0.
    pub player: u8,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ground {
    pub width: usize,
    /// Row by row.
    pub cells: Vec<Cell>,
    pub grid: Grid,
    pub starts: Vec<Start>,
    /// How many cells the shallow water at the coast is wide.
    pub shelf: u8,
    /// One step of height, compared with the width of a cell.
    pub relief: f32,
}

/// More cells than this is a damaged file, or a land nobody has the memory for: the largest
/// maps have 1024 x 1024, repeated ones as many as the device can bear.
pub const MAX_CELLS: usize = 1 << 28;

impl Ground {
    /// Of a map that is read already, as it may have been changed since.
    pub fn of(map: &wusel_match::setup::MapData) -> Result<Ground, String> {
        crate::format::ground_of(map)
    }

    /// Land without an edge with another first column and row, in points of the map.
    pub fn moved(&self, (right, down): (u16, u16)) -> Ground {
        let each = if self.grid == Grid::Triangles { 2 } else { 1 };
        let mut out = Ground { starts: Vec::new(), cells: self.cells.clone(), ..*self };
        if self.width > 0 {
            out.cells.rotate_right(usize::from(down) % self.height().max(1) * self.width);
            out.cells.chunks_exact_mut(self.width).for_each(|row| row.rotate_right(usize::from(right) * each % self.width));
        }
        out
    }

    /// The land several times side by side, as a picture shows it: seams stay
    /// as they are, and of land with more cells than `most` some are left out.
    pub fn repeated(&self, across: u16, down: u16, mirrored: bool, most: usize) -> Ground {
        // (two cells belong together where there are triangles)
        let each = if self.grid == Grid::Triangles { 2 } else { 1 };
        let (w, h) = (self.width / each, self.height());
        let (across, down) = (usize::from(across.max(1)), usize::from(down.max(1)));
        let all = w * across * h * down * each;
        let step = (1..).find(|n| all / (n * n) <= most.max(1)).unwrap_or(1);
        let (columns, rows) = ((w * across / step).max(1), (h * down / step).max(1));
        let source = |n: usize, side: usize| {
            let (copy, at) = (n * step / side, n * step % side);
            if mirrored && copy % 2 == 1 { side - 1 - at } else { at }
        };
        let of_column: Vec<usize> = (0..columns).map(|x| source(x, w)).collect();
        let mut cells = Vec::with_capacity(columns * rows * each);
        for y in 0..rows {
            let row = &self.cells[source(y, h) * self.width..][..self.width];
            cells.extend(of_column.iter().flat_map(|x| row[x * each..][..each].iter().copied()));
        }
        Ground { width: columns * each, cells, grid: self.grid, starts: Vec::new(), shelf: self.shelf, relief: self.relief }
    }

    pub fn height(&self) -> usize {
        self.cells.len() / self.width.max(1)
    }

    /// Distance of two rows in cells. Seen straight from above, all six
    /// neighbours of a point are equally far away in these games.
    pub fn row_height(&self) -> f32 {
        self.grid.row_height()
    }

    /// How far right cell 0 of row `y` begins; `y` may lie between two rows.
    pub(crate) fn shift(&self, y: f32) -> f32 {
        match self.grid {
            Grid::Skewed => (self.height() as f32 - y) / 2.0,
            Grid::Triangles => (y.floor() as i64 & 1) as f32,
            Grid::Square => 0.0,
        }
    }

    /// Width and height as seen from above, in cells.
    pub fn extent(&self) -> (f32, f32) {
        let more = if self.grid == Grid::Skewed { self.height() as f32 / 2.0 } else { 0.0 };
        (self.width as f32 + more, self.height() as f32 * self.row_height())
    }

    /// Width divided by height of a picture without empty borders.
    pub fn aspect(&self) -> f32 {
        let (w, h) = self.extent();
        w / h.max(1.0)
    }

    /// The kind of land, not counting mountains and beaches. Nearly every map
    /// is mostly green, even one called "Desert": another kind that covers a
    /// quarter gives it its character.
    pub fn land(&self) -> Land {
        let mut count = [0usize; Surface::COUNT];
        for c in &self.cells {
            count[c.surface as usize] += 1;
        }
        let n = |list: &[Surface]| list.iter().map(|&s| count[s as usize]).sum::<usize>();
        use Surface::*;
        let kinds = [
            (Land::Green, n(&[Grass, Dry])),
            (Land::Desert, n(&[Desert])),
            (Land::Winter, n(&[Snow, Ice, Tundra])),
            (Land::Swamp, n(&[Swamp, Mud])),
            (Land::Wasteland, n(&[Waste, Lava, Moor])),
            (Land::Dark, n(&[Dark])),
        ];
        let all: usize = kinds.iter().map(|k| k.1).sum();
        let other = kinds[1..].iter().max_by_key(|k| k.1).copied().unwrap_or(kinds[0]);
        if other.1 * 4 > all { other.0 } else { Land::Green }
    }

    /// There is a sea: a tenth of the map is open water. Ponds, and the water that only lies around a land, are less.
    pub fn sea(&self) -> bool {
        let water = self.cells.iter().filter(|c| c.surface == Surface::Water).count();
        water * 10 >= self.cells.len().max(1)
    }
}

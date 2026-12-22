// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes a world from its number, cell by cell the same as the game: the
//! numbers of the missions and those players exchange mean these worlds.
//!
//! That is why the generator's oddities are kept; they are marked "quirk".
//! All passes go row by row and change the world in place, and every random
//! number has to be drawn in the same order.

use crate::content::object;
use crate::map::{Cell, Direction, LAST_WATER, Map, MapNumber, Mineral, Size, spiral};
use crate::random::Random;
use Direction::{DownLeft, DownRight, Left, Right, UpLeft, UpRight};
use std::ops::RangeInclusive;

/// Highest value while the land is formed; divided by 8 at the end.
const TOP: i32 = 250;
const WATER_LEVEL: i32 = 20;
/// Marks of a lake that grows, and of finished ones. All are above every real
/// height, so a finished lake looks like high land to the next one.
const WATER: i32 = 255;
const SHORE: i32 = 254;
const OLD_WATER: i32 = 253;
const OLD_SHORE: i32 = 252;
const LAKE_RADIUS: i32 = 14;
/// How often a random cell is tried before giving up.
const TRIES: usize = 100;
const DESERT_TRIES: usize = 200;

const MEADOW: u8 = 5;
const DESERT: u8 = 10;
const MOUNTAINS: RangeInclusive<u8> = 11..=14;

pub(crate) fn generate(number: MapNumber, size: Size) -> Map {
    generate_with_state(number, size).0
}

/// Also returns the random generator as it is afterwards.
fn generate_with_state(number: MapNumber, size: Size) -> (Map, Random) {
    let mut g = Generator::new(number, size);
    g.raise_land();
    g.soften();
    g.fill_lakes();
    g.set_types();
    g.remove_islands();
    for h in &mut g.heights {
        *h = (*h + 6) >> 3;
    }
    g.shape_shore();
    g.add_deserts();
    g.add_crosses();
    g.add_objects();
    g.add_minerals();
    g.clean_up();
    for (cell, &h) in g.map.cells.iter_mut().zip(&g.heights) {
        cell.height = h as u8;
    }
    (g.map, g.random)
}

struct Generator {
    random: Random,
    size: Size,
    /// Finer than those of the map until they are divided near the end.
    heights: Vec<i32>,
    map: Map,
}

/// One line of the table of objects that are strewn over the world.
struct Strewn {
    /// Groups per region (1024 cells).
    groups: usize,
    /// Attempts per group.
    count: usize,
    /// Mask for the position on the spiral.
    spread: u16,
    types: RangeInclusive<u8>,
    first: u8,
    /// Mask for the kinds from `first` on.
    kinds: u16,
}

const fn strewn(
    groups: usize,
    count: usize,
    spread: u16,
    types: RangeInclusive<u8>,
    first: u8,
    kinds: u16,
) -> Strewn {
    Strewn { groups, count, spread, types, first, kinds }
}

const OBJECTS: [Strewn; 15] = [
    strewn(8, 10, 255, 5..=6, object::TREE, 15), // and pines
    strewn(1, 45, 63, 5..=6, object::TREE, 7),
    strewn(1, 30, 63, 4..=6, object::PINE, 7),
    strewn(1, 20, 127, 5..=6, object::TREE, 15),
    strewn(1, 40, 63, 5..=6, object::STONE, 7),
    strewn(1, 15, 255, 5..=6, object::STONE, 7),
    strewn(1, 2, 255, 5..=6, object::DEAD_TREE, 0),
    strewn(1, 6, 255, 5..=6, object::SANDSTONE, 1),
    strewn(1, 50, 127, 2..=3, object::WATER_TREE, 3),
    strewn(1, 5, 255, 5..=6, object::STUMP, 0),
    strewn(1, 10, 255, 5..=6, object::SMALL_STONE, 1),
    strewn(1, 2, 15, 10..=10, object::SKELETON, 1),
    strewn(1, 6, 127, 8..=10, object::CACTUS, 1),
    strewn(1, 8, 127, 0..=2, object::WATER_STONE, 1),
    strewn(1, 6, 63, 10..=10, object::PALM, 3),
];

impl Generator {
    fn new(number: MapNumber, size: Size) -> Self {
        let [a, b, c] = number.0;
        Self {
            random: Random([a ^ 0x5a5a, b ^ 0xa5a5, c ^ 0xc3c3]),
            size,
            heights: vec![0; size.cells()],
            map: Map { size, cells: vec![Cell::default(); size.cells()] },
        }
    }

    fn draw(&mut self) -> i32 {
        self.random.draw() as i32
    }

    fn random_cell(&mut self) -> usize {
        let column = self.draw();
        let row = self.draw();
        self.size.index(column, row)
    }

    fn regions(&self) -> usize {
        self.size.cells() / 1024
    }

    fn height(&self, cell: usize, direction: Direction) -> i32 {
        self.heights[self.size.neighbor(cell, direction)]
    }

    /// Random corners every 16 cells, then the points between them, finer and
    /// finer: the average of two neighbours and a random change.
    fn raise_land(&mut self) {
        let (columns, rows) = (self.size.columns() as i32, self.size.rows() as i32);
        self.draw();
        self.draw();
        for row in (0..rows).step_by(16) {
            for column in (0..columns).step_by(16) {
                let height = (self.draw() & 255).min(TOP);
                self.heights[self.size.index(column, row)] = height;
            }
        }
        let first = self.draw();
        let mut range = 128 + (first & 127);
        let mut middle = (range * 0x9999) >> 16;
        // quirk: changes the average for the very first point only
        let mut quirk = first & 0xff00;
        for step in [8, 4, 2, 1] {
            for row in (0..rows).step_by(2 * step as usize) {
                for column in (0..columns).step_by(2 * step as usize) {
                    let corner = self.heights[self.size.index(column, row)];
                    for (x, y) in [(1, 0), (0, 1), (1, 1)] {
                        let far = self.size.index(column + 2 * step * x, row + 2 * step * y);
                        let average = (corner + (self.heights[far] | quirk)) >> 1;
                        quirk = 0;
                        let height = average + ((self.draw() * range) >> 16) - middle;
                        let new = self.size.index(column + step * x, row + step * y);
                        self.heights[new] = height.clamp(0, TOP);
                    }
                }
            }
            range >>= 1;
            middle >>= 1;
        }
    }

    /// Limits the difference between neighbours to 32.
    fn soften(&mut self) {
        let mut changed = true;
        while changed {
            changed = false;
            for cell in 0..self.heights.len() {
                let height = self.heights[cell];
                for direction in [DownLeft, DownRight, Right] {
                    let other = self.size.neighbor(cell, direction);
                    let limited = self.heights[other].clamp(height - 32, height + 32);
                    changed |= limited != self.heights[other];
                    self.heights[other] = limited;
                }
            }
        }
    }

    /// Lakes grow from low points while they stay below the water level.
    /// Afterwards water has height 0, shore 1, land more.
    fn fill_lakes(&mut self) {
        for level in 0..=WATER_LEVEL {
            for cell in 0..self.heights.len() {
                if self.heights[cell] == level {
                    self.fill_lake(cell);
                }
            }
        }
        for cell in 0..self.heights.len() {
            let height = match self.heights[cell] {
                0 => WATER_LEVEL + 1,
                OLD_SHORE => WATER_LEVEL,
                OLD_WATER => {
                    self.map.cells[cell].amount = (self.draw() & 7) as u8;
                    WATER_LEVEL - 1
                }
                h => h,
            };
            self.heights[cell] = height - (WATER_LEVEL - 1);
        }
    }

    fn fill_lake(&mut self, middle: usize) {
        if Direction::ALL.iter().any(|&d| self.height(middle, d) > WATER_LEVEL) {
            self.heights[middle] = 0;
            return;
        }
        self.flood(middle);
        for radius in 1..=LAKE_RADIUS {
            let mut changed = false;
            let mut cell = self.size.moved(middle, (radius, 0));
            for side in [DownLeft, Left, UpLeft, UpRight, Right, DownRight] {
                for _ in 0..radius {
                    let around = Direction::ALL.map(|d| self.height(cell, d));
                    let land = around.iter().any(|h| (WATER_LEVEL + 1..SHORE).contains(h));
                    if !land && around.contains(&WATER) {
                        self.flood(cell);
                        changed = true;
                    }
                    cell = self.size.neighbor(cell, side);
                }
            }
            if !changed {
                break;
            }
        }
        // only this lake has these marks
        for row in -LAKE_RADIUS - 1..=LAKE_RADIUS + 1 {
            for column in -LAKE_RADIUS - 1..=LAKE_RADIUS + 1 {
                let cell = self.size.moved(middle, (column, row));
                match self.heights[cell] {
                    WATER => self.heights[cell] = OLD_WATER,
                    SHORE => self.heights[cell] = OLD_SHORE,
                    _ => {}
                }
            }
        }
    }

    fn flood(&mut self, cell: usize) {
        self.heights[cell] = WATER;
        for direction in Direction::ALL {
            let other = self.size.neighbor(cell, direction);
            if self.heights[other] != WATER {
                self.heights[other] = SHORE;
            }
        }
    }

    /// Height decides what grows.
    fn set_types(&mut self) {
        let kind = |sum: i32| match sum {
            ..3 => 0,
            3..384 => MEADOW,
            384..416 => 6,
            416..448 => 11,
            448..480 => 12,
            480..528 => 13,
            528..560 => 14,
            _ => 15,
        };
        for cell in 0..self.heights.len() {
            let two = self.heights[cell] + self.height(cell, DownRight);
            self.map.cells[cell].up = kind(two + self.height(cell, DownLeft));
            self.map.cells[cell].down = kind(two + self.height(cell, Right));
        }
    }

    /// Floods all land that is not connected with the main land, the first
    /// piece found with at least a quarter of all cells.
    fn remove_islands(&mut self) {
        let cells = self.heights.len();
        let mut visited = vec![false; cells];
        for start in 0..cells {
            if self.heights[start] == 0 || visited[start] {
                continue;
            }
            visited[start] = true;
            let mut found = vec![start];
            let mut next = 0;
            while next < found.len() {
                let cell = found[next];
                next += 1;
                // the triangles around a point lie between two neighbours each
                let around = self.map.around(cell);
                let pairs = [
                    (Right, DownRight),
                    (DownRight, DownLeft),
                    (DownLeft, Left),
                    (UpLeft, UpRight),
                    (Left, UpLeft),
                    (UpRight, Right),
                ];
                for (kind, (a, b)) in around.into_iter().zip(pairs) {
                    if kind <= LAST_WATER {
                        continue;
                    }
                    for direction in [a, b] {
                        let other = self.size.neighbor(cell, direction);
                        if !visited[other] {
                            visited[other] = true;
                            found.push(other);
                        }
                    }
                }
            }
            if found.len() * 4 >= cells {
                break;
            }
        }
        for cell in 0..cells {
            if self.heights[cell] == 0 || visited[cell] {
                continue;
            }
            self.heights[cell] = 0;
            let [left, up_left, above] =
                [Left, UpLeft, UpRight].map(|d| self.size.neighbor(cell, d));
            // quirk: the cell's own down triangle is forgotten
            self.map.cells[cell].up = 0;
            self.map.cells[left].down = 0;
            self.map.cells[up_left].up = 0;
            self.map.cells[up_left].down = 0;
            self.map.cells[above].up = 0;
        }
    }

    /// Triangles of type `from` that share a corner with one of type `next_to`
    /// become `to`.
    fn blend(&mut self, from: u8, next_to: u8, to: u8) {
        for cell in 0..self.map.cells.len() {
            let [right, down_right, down_left] =
                [Right, DownRight, DownLeft].map(|d| self.size.neighbor(cell, d));
            let near = |corner: usize| self.map.around(corner).contains(&next_to);
            let shared = near(cell) || near(down_right);
            let up = shared || near(down_left);
            let down = shared || near(right);
            let own = &mut self.map.cells[cell];
            if up && own.up == from {
                own.up = to;
            }
            if down && own.down == from {
                own.down = to;
            }
        }
    }

    fn shape_shore(&mut self) {
        self.blend(0, MEADOW, 3);
        self.blend(0, 3, 2);
        self.blend(0, 2, 1);
        self.blend(MEADOW, 3, 4);
    }

    fn add_deserts(&mut self) {
        let dry = |kind: u8| kind == MEADOW || kind == DESERT;
        for _ in 0..self.regions() {
            let found = (0..DESERT_TRIES).find_map(|_| {
                let cell = self.random_cell();
                let c = &self.map.cells[cell];
                (c.up == MEADOW && c.down == MEADOW).then_some(cell)
            });
            let Some(middle) = found else { continue };
            for position in (0..256).rev() {
                let cell = self.size.moved(middle, spiral(position));
                let [right, down_left, left, above] =
                    [Right, DownLeft, Left, UpRight].map(|d| self.size.neighbor(cell, d));
                let c = &self.map.cells;
                let around = [c[cell].up, c[cell].down, c[left].down, c[down_left].down];
                if around.into_iter().all(dry) {
                    self.map.cells[cell].up = DESERT;
                }
                let c = &self.map.cells;
                let around = [c[cell].up, c[cell].down, c[right].up, c[above].up];
                if around.into_iter().all(dry) {
                    self.map.cells[cell].down = DESERT;
                }
            }
        }
        // takes three rows of triangles away from every desert, which removes
        // the smallest, and puts a border around what is left
        self.blend(DESERT, MEADOW, 7);
        self.blend(DESERT, 7, 8);
        self.blend(DESERT, 8, 9);
        for c in &mut self.map.cells {
            for kind in [&mut c.up, &mut c.down] {
                if (7..=9).contains(kind) {
                    *kind = MEADOW;
                }
            }
        }
        self.blend(MEADOW, DESERT, 9);
        self.blend(MEADOW, 9, 8);
        self.blend(MEADOW, 8, 7);
    }

    /// Crosses on the peaks.
    fn add_crosses(&mut self) {
        for cell in 0..self.heights.len() {
            let height = self.heights[cell];
            if height >= 26
                && [Right, DownRight, DownLeft].iter().all(|&d| height >= self.height(cell, d))
                && [Left, UpLeft, UpRight].iter().all(|&d| height > self.height(cell, d))
            {
                self.map.cells[cell].object = object::CROSS;
            }
        }
    }

    /// Whether all triangles around a point are of these types.
    fn surrounded(&self, cell: usize, types: &RangeInclusive<u8>) -> bool {
        let mut around = self.map.around(cell);
        // quirk: looks at the wrong triangle of the cell above
        around[5] = self.map.cells[self.size.neighbor(cell, UpRight)].down;
        around.iter().all(|t| types.contains(t))
    }

    fn random_place(&mut self, types: &RangeInclusive<u8>) -> Option<usize> {
        (0..TRIES).find_map(|_| {
            let cell = self.random_cell();
            self.surrounded(cell, types).then_some(cell)
        })
    }

    fn add_objects(&mut self) {
        for line in &OBJECTS {
            for _ in 0..line.groups * self.regions() {
                let Some(middle) = self.random_place(&line.types) else { continue };
                for _ in 0..line.count {
                    let position = self.random.draw() & line.spread;
                    let cell = self.size.moved(middle, spiral(position as usize));
                    if self.surrounded(cell, &line.types) && self.map.cells[cell].object == 0 {
                        let kind = self.random.draw() & line.kinds;
                        self.map.cells[cell].object = line.first + kind as u8;
                    }
                }
            }
        }
    }

    /// Deposits in the mountains, rich in the middle.
    fn add_minerals(&mut self) {
        let table =
            [(Mineral::Coal, 9), (Mineral::Iron, 4), (Mineral::Gold, 2), (Mineral::Stone, 2)];
        for (mineral, count) in table {
            for _ in 0..count * self.regions() {
                let Some(middle) = self.random_place(&MOUNTAINS) else { continue };
                let rings = 2 + (self.draw() >> 2 & 3) as usize;
                let mut position = 0;
                for ring in 0..rings {
                    let amount = 4 * (rings - ring) as u8;
                    for _ in 0..(6 * ring).max(1) {
                        let cell = self.size.moved(middle, spiral(position));
                        position += 1;
                        let c = &mut self.map.cells[cell];
                        if c.mineral.is_none() || c.amount < amount {
                            c.mineral = Some(mineral);
                            c.amount = amount;
                        }
                    }
                }
            }
        }
    }

    /// Takes away obstacles that would close the passage along water or other
    /// obstacles.
    fn clean_up(&mut self) {
        for cell in 0..self.map.cells.len() {
            if !object::is_obstacle(self.map.cells[cell].object) {
                continue;
            }
            let (column, row) = self.size.position(cell);
            let blocked = [Left, UpLeft, UpRight].into_iter().any(|direction| {
                let other = self.size.neighbor(cell, direction);
                let (x, y) = direction.step();
                // quirk: obstacles beyond the edge of the map are not seen
                let inside = column + x >= 0 && row + y >= 0;
                self.map.around(other).iter().all(|&t| t <= LAST_WATER)
                    || inside && object::is_obstacle(self.map.cells[other].object)
            });
            if blocked {
                self.map.cells[cell].object = 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A world as the game makes it.
    struct Known {
        number: &'static str,
        size: u8,
        corners: &'static [i32],
        heights_row_0: [u8; 16],
        heights_row_17: [u8; 16],
        up_row_17: &'static [u8],
        down_row_17: &'static [u8],
        height_sum: usize,
        /// Cells with height 0.
        water: usize,
        /// Up triangles by type.
        up: [usize; 16],
        /// All, trees, pines, palms, water trees, stones.
        objects: [usize; 6],
        /// Column, row, object.
        first_objects: [(i32, i32, u8); 3],
        /// Gold, iron, coal, stone: cells and amounts.
        deposits: [(usize, usize); 4],
        fish: usize,
        random: [u16; 3],
    }

    const KNOWN: [Known; 5] = [
        Known {
            number: "8667715887436237",
            size: 3,
            corners: &[95, 210, 15, 177, 250, 136, 80, 105],
            heights_row_0: [9, 11, 13, 13, 13, 17, 20, 23, 27, 26, 26, 25, 27, 26, 24, 22],
            heights_row_17: [28, 25, 24, 25, 22, 20, 19, 15, 13, 11, 13, 13, 16, 14, 14, 14],
            up_row_17: &[15, 15, 14, 14, 13, 12, 11, 5, 7, 7, 7, 7, 7, 7, 7, 7],
            down_row_17: &[15, 15, 14, 14, 13, 12, 6, 5, 7, 7, 7, 7, 7, 7, 7, 7],
            height_sum: 39708,
            water: 223,
            up: [2, 14, 50, 95, 123, 2481, 176, 145, 127, 109, 217, 138, 113, 141, 50, 115],
            objects: [607, 233, 206, 10, 3, 76],
            first_objects: [(0, 0, 84), (2, 0, 22), (55, 0, 19)],
            deposits: [(42, 384), (172, 1676), (460, 4096), (122, 1124)],
            fish: 362,
            random: [0x788b, 0x26fa, 0xd2e1],
        },
        Known {
            number: "3762665523225478",
            size: 3,
            corners: &[26, 99, 47, 47, 164, 70, 202, 44],
            heights_row_0: [1, 4, 8, 10, 14, 17, 19, 23, 27, 24, 21, 18, 18, 14, 12, 10],
            heights_row_17: [18, 17, 16, 14, 12, 12, 11, 8, 9, 10, 10, 10, 11, 13, 13, 9],
            up_row_17: &[6, 11, 6, 5, 5, 5],
            down_row_17: &[6, 6, 5, 5, 5, 5],
            height_sum: 37119,
            water: 272,
            up: [4, 12, 43, 127, 179, 2769, 173, 140, 116, 92, 72, 143, 80, 107, 23, 16],
            objects: [540, 202, 229, 0, 0, 47],
            first_objects: [(3, 0, 81), (8, 0, 82), (15, 0, 10)],
            deposits: [(34, 352), (122, 1060), (408, 3748), (80, 896)],
            fish: 439,
            random: [0x5b8d, 0x7231, 0x4891],
        },
        Known {
            number: "1111111111111111",
            size: 1,
            corners: &[89, 246, 167, 96],
            heights_row_0: [9, 9, 10, 14, 16, 17, 19, 21, 25, 24, 23, 21, 21, 22, 26, 25],
            heights_row_17: [14, 15, 14, 13, 12, 12, 14, 17, 21, 23, 23, 20, 16, 12, 13, 9],
            up_row_17: &[5, 5, 5, 5, 5, 5, 5, 5, 12, 14, 14, 12, 6, 5, 7, 8],
            down_row_17: &[5, 5, 5, 5, 5, 5, 5, 11, 13, 14, 13, 11, 5, 7, 8, 8],
            height_sum: 13798,
            water: 0,
            up: [0, 0, 0, 0, 0, 531, 46, 47, 41, 35, 42, 58, 41, 70, 49, 64],
            objects: [147, 62, 44, 1, 0, 16],
            first_objects: [(0, 0, 9), (16, 0, 82), (20, 0, 13)],
            deposits: [(23, 188), (104, 872), (183, 1464), (13, 84)],
            fish: 0,
            random: [0x0397, 0x0d72, 0x0c54],
        },
        Known {
            number: "6355174823325876",
            size: 4,
            corners: &[221, 106, 83, 176, 202, 80, 243, 140],
            heights_row_0: [26, 26, 25, 27, 29, 29, 28, 28, 29, 27, 23, 19, 17, 14, 13, 13],
            heights_row_17: [8, 11, 12, 15, 15, 16, 15, 14, 15, 14, 16, 16, 17, 20, 19, 19],
            up_row_17: &[5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 11, 12, 13, 13],
            down_row_17: &[5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 5, 6, 11, 12, 12, 12],
            height_sum: 107311,
            water: 140,
            up: [0, 0, 18, 70, 109, 4069, 637, 355, 307, 259, 352, 505, 421, 510, 237, 343],
            objects: [1024, 402, 340, 12, 0, 120],
            first_objects: [(0, 0, 82), (4, 0, 82), (8, 0, 82)],
            deposits: [(173, 1468), (532, 4688), (1178, 9488), (145, 1332)],
            fish: 153,
            random: [0x7fde, 0x7d5a, 0x5d31],
        },
        Known {
            number: "3638454124726488",
            size: 6,
            corners: &[182, 17, 6, 69, 187, 163, 201, 216],
            heights_row_0: [21, 22, 23, 24, 26, 28, 29, 29, 29, 26, 22, 18, 14, 10, 8, 4],
            heights_row_17: [4, 5, 7, 6, 7, 6, 6, 7, 7, 7, 7, 6, 4, 4, 3, 3],
            up_row_17: &[5, 5, 5, 5, 5, 7, 8, 9, 9, 9, 10],
            down_row_17: &[5, 5, 5, 5, 7, 8, 9, 9, 9, 10],
            height_sum: 363373,
            water: 2641,
            up: [
                102, 213, 566, 1081, 1317, 16684, 1841, 1096, 966, 824, 1418, 1573, 1511, 1722,
                788, 1066,
            ],
            objects: [4208, 1633, 1468, 74, 10, 458],
            first_objects: [(6, 0, 82), (47, 0, 17), (49, 0, 18)],
            deposits: [(666, 6196), (1582, 13492), (4318, 37528), (516, 4672)],
            fish: 4863,
            random: [0x34cb, 0xe4eb, 0xa028],
        },
    ];

    fn start(number: &str, size: u8) -> Generator {
        Generator::new(number.parse().unwrap(), Size::new(size).unwrap())
    }

    #[test]
    fn known_worlds() {
        for k in &KNOWN {
            let name = k.number;
            // the same steps as in `generate`, to see the random state
            let mut g = start(name, k.size);
            g.draw();
            g.draw();
            let corners: Vec<i32> = k.corners.iter().map(|_| (g.draw() & 255).min(TOP)).collect();
            assert_eq!(corners, k.corners, "{name}");

            let (map, random) = generate_with_state(name.parse().unwrap(), g.size);
            let row = |row: i32, n: usize| (0..n).map(move |c| (c as i32, row));
            let heights = |r| row(r, 16).map(|(c, r)| map.cell(c, r).height).collect::<Vec<_>>();
            assert_eq!(heights(0), k.heights_row_0, "{name}");
            assert_eq!(heights(17), k.heights_row_17, "{name}");
            let up: Vec<u8> = row(17, k.up_row_17.len()).map(|(c, r)| map.cell(c, r).up).collect();
            let down: Vec<u8> =
                row(17, k.down_row_17.len()).map(|(c, r)| map.cell(c, r).down).collect();
            assert_eq!((&up[..], &down[..]), (k.up_row_17, k.down_row_17), "{name}");

            let sum: usize = map.cells.iter().map(|c| c.height as usize).sum();
            let count = |test: &dyn Fn(&Cell) -> bool| map.cells.iter().filter(|c| test(c)).count();
            assert_eq!((sum, count(&|c| c.height == 0)), (k.height_sum, k.water), "{name}");
            let types: [usize; 16] = std::array::from_fn(|t| count(&|c| c.up == t as u8));
            assert_eq!(types, k.up, "{name}");

            let ranges = [1..=127, 8..=15, 16..=23, 24..=27, 28..=31, 72..=79];
            let objects = ranges.map(|r: RangeInclusive<u8>| count(&|c| r.contains(&c.object)));
            assert_eq!(objects, k.objects, "{name}");
            let mut found = map.cells.iter().enumerate().filter(|(_, c)| c.object != 0);
            for want in k.first_objects {
                let (cell, c) = found.next().unwrap();
                let (column, row) = map.size.position(cell);
                assert_eq!((column, row, c.object), want, "{name}");
            }

            for (number, want) in (1..).zip(k.deposits) {
                let mineral = Mineral::from_number(number);
                let cells = map.cells.iter().filter(|c| c.mineral == mineral);
                let amounts: Vec<usize> = cells.map(|c| c.amount as usize).collect();
                assert_eq!((amounts.len(), amounts.iter().sum()), want, "{name} {mineral:?}");
            }
            let fish = map.cells.iter().filter(|c| c.mineral.is_none());
            assert_eq!(fish.map(|c| c.amount as usize).sum::<usize>(), k.fish, "{name}");
            assert_eq!(random.0, k.random, "{name}");
        }
    }

    /// Finds the pass with a mistake when `known_worlds` fails.
    #[test]
    fn passes() {
        let first = "8667715887436237";
        let second = "3638454124726488";
        let sum = |g: &Generator| g.heights.iter().sum::<i32>();

        let mut g = start(first, 3);
        g.raise_land();
        assert_eq!(sum(&g), 380_661);
        assert_eq!(g.heights[..9], [95, 102, 117, 121, 123, 150, 177, 209, 250]);
        assert_eq!(g.random.0, [0x203b, 0xb288, 0x7ffa]);
        g.soften();
        assert_eq!(sum(&g), 381_375);
        assert_eq!(g.heights[..9], [88, 102, 117, 121, 123, 150, 177, 203, 235]);
        g.fill_lakes();
        assert_eq!(sum(&g) + 19 * 4096, 385_326);

        let mut g = start(second, 6);
        g.raise_land();
        assert_eq!((sum(&g), g.random.0), (3_414_003, [0xe34f, 0x598c, 0xabdb]));
        g.soften();
        assert_eq!(sum(&g), 3_414_952);
        g.fill_lakes();
        assert_eq!(sum(&g) + 19 * 32768, 3_452_926);
    }

    /// Every number makes a world that can be drawn.
    #[test]
    fn slopes_and_types() {
        let mut random = Random([1, 2, 3]);
        for i in 0..40 {
            let number = MapNumber(std::array::from_fn(|_| random.draw()));
            let map = generate(number, Size::new(i % 5 + 1).unwrap());
            for (cell, c) in map.cells.iter().enumerate() {
                assert!(c.height <= 29 && c.up <= 15 && c.down <= 15, "{number}");
                for d in [Right, DownRight, DownLeft] {
                    let other = map.cells[map.size.neighbor(cell, d)].height;
                    assert!(c.height.abs_diff(other) <= 4, "{number}");
                }
            }
        }
    }
}

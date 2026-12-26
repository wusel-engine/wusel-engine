// SPDX-License-Identifier: GPL-3.0-or-later

//! The world: its size, its number, its cells and their neighbours.
//!
//! A world wraps around at all edges. Each cell has a point with a height and
//! owns two triangles: the *up* triangle (tip above) between its point and the
//! two points below it, and the *down* triangle (tip below) between its point,
//! the one to the right and the one down right.

use crate::{Error, Result, generator, invalid};
use std::fmt;
use std::str::FromStr;

/// Triangle types up to this one are water.
pub const LAST_WATER: u8 = 3;

/// The six neighbours of a point, in the game's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    Right,
    DownRight,
    DownLeft,
    Left,
    UpLeft,
    UpRight,
}

impl Direction {
    pub const ALL: [Self; 6] =
        [Self::Right, Self::DownRight, Self::DownLeft, Self::Left, Self::UpLeft, Self::UpRight];

    /// Columns and rows to the neighbour.
    pub fn step(self) -> (i32, i32) {
        match self {
            Self::Right => (1, 0),
            Self::DownRight => (1, 1),
            Self::DownLeft => (0, 1),
            Self::Left => (-1, 0),
            Self::UpLeft => (-1, -1),
            Self::UpRight => (0, -1),
        }
    }
}

/// Size of a world, 1 to 8: 32 x 32 to 512 x 256 cells. Such a world can also
/// be there several times side by side ([`Size::repeated`]), and land that is
/// no world of the game can have any size ([`Size::of_cells`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Size {
    /// 0: no world of the game; the next two count cells.
    number: u8,
    across: u16,
    down: u16,
}

impl Size {
    /// The size of all missions and training games.
    pub const MISSION: Self = Self { number: 3, across: 1, down: 1 };

    pub fn new(number: u8) -> Result<Self> {
        if !(1..=8).contains(&number) {
            return invalid(format!("world size {number}, there are only 1 to 8"));
        }
        Ok(Self { number, across: 1, down: 1 })
    }

    /// Land that is no world of the game: so many columns, and an even number
    /// of rows.
    pub fn of_cells(columns: u16, rows: u16) -> Option<Self> {
        let fits = |n: u16| (1..=i16::MAX as u16).contains(&n);
        (fits(columns) && fits(rows) && rows % 2 == 0).then_some(Self { number: 0, across: columns, down: rows })
    }

    /// The number of the world, or of each of the copies; 0 for other land.
    pub fn number(self) -> u8 {
        self.number
    }

    /// So many worlds of this size side by side and below each other; `None`
    /// if columns or rows would have no number any more.
    pub fn repeated(self, across: u16, down: u16) -> Option<Self> {
        let new = match self.number {
            0 => Self { number: 0, across: self.across.checked_mul(across)?, down: self.down.checked_mul(down)? },
            number => Self { number, across, down },
        };
        let fits = |n: usize| (1..=i16::MAX as usize).contains(&n);
        (fits(new.columns()) && fits(new.rows())).then_some(new)
    }

    /// How many worlds there are side by side and below each other.
    pub fn repeat(self) -> (u16, u16) {
        if self.number == 0 { (1, 1) } else { (self.across, self.down) }
    }

    /// The size of one copy.
    pub fn once(self) -> Self {
        if self.number == 0 { self } else { Self { number: self.number, across: 1, down: 1 } }
    }

    pub fn columns(self) -> usize {
        let once = if self.number == 0 { 1 } else { 32 << (self.number / 2) };
        once * usize::from(self.across)
    }

    pub fn rows(self) -> usize {
        let once = if self.number == 0 { 1 } else { 32 << ((self.number - 1) / 2) };
        once * usize::from(self.down)
    }

    pub fn cells(self) -> usize {
        self.columns() * self.rows()
    }

    /// Number of a cell, row by row; wraps around at the edges.
    pub fn index(self, column: i32, row: i32) -> usize {
        let wrap = |at: i32, side: usize| match side.is_power_of_two() {
            // right for negative numbers as well
            true => at as usize & (side - 1),
            false => at.rem_euclid(side as i32) as usize,
        };
        wrap(row, self.rows()) * self.columns() + wrap(column, self.columns())
    }

    /// Column and row of a cell.
    pub fn position(self, cell: usize) -> (i32, i32) {
        ((cell % self.columns()) as i32, (cell / self.columns()) as i32)
    }

    pub fn neighbor(self, cell: usize, direction: Direction) -> usize {
        self.moved(cell, direction.step())
    }

    /// The cell some columns and rows away.
    pub fn moved(self, cell: usize, (columns, rows): (i32, i32)) -> usize {
        let (column, row) = self.position(cell);
        self.index(column + columns, row + rows)
    }
}

/// The number that a world is made from, written as 16 digits from 1 to 8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MapNumber(pub [u16; 3]);

impl MapNumber {
    /// From the 16 digits as one number, `None` if a digit is not 1 to 8.
    pub const fn from_digits(mut digits: u64) -> Option<Self> {
        let mut bits: u64 = 0;
        let mut i = 0;
        while i < 16 {
            // the first digit has the lowest bits
            let digit = digits % 10;
            if digit < 1 || digit > 8 {
                return None;
            }
            bits = bits << 3 | (digit - 1);
            digits /= 10;
            i += 1;
        }
        if digits != 0 {
            return None;
        }
        Some(Self([bits as u16, (bits >> 16) as u16, (bits >> 32) as u16]))
    }
}

impl FromStr for MapNumber {
    type Err = Error;

    fn from_str(text: &str) -> Result<Self> {
        let digits = text.parse().ok().and_then(Self::from_digits);
        digits.ok_or_else(|| {
            Error::Invalid(format!("map number {text:?}: needs 16 digits from 1 to 8"))
        })
    }
}

impl fmt::Display for MapNumber {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [a, b, c] = self.0.map(u64::from);
        let bits = a | b << 16 | c << 32;
        (0..16).try_for_each(|i| write!(f, "{}", (bits >> (3 * i) & 7) + 1))
    }
}

/// What a mine can dig. The numbers are those of the saved games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mineral {
    Gold = 1,
    Iron = 2,
    Coal = 3,
    Stone = 4,
}

impl Mineral {
    pub fn from_number(number: u8) -> Option<Self> {
        [Self::Gold, Self::Iron, Self::Coal, Self::Stone]
            .into_iter()
            .find(|&m| m as u8 == number)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cell {
    /// 0 (water) to 31.
    pub height: u8,
    /// Types of the two triangles: 0-3 water (3 next to the shore), 4-7 grass
    /// (4 at the shore, 5 meadow, 6 higher up, 7 next to desert), 8-10 desert
    /// (10 inside), 11-13 mountain, 14-15 snow.
    pub up: u8,
    pub down: u8,
    /// Tree, stone and so on, 0 for none; see [`crate::content::object`].
    pub object: u8,
    pub mineral: Option<Mineral>,
    /// Of the mineral, or fish in water.
    pub amount: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub size: Size,
    /// Row by row, see [`Size::index`].
    pub cells: Vec<Cell>,
}

impl Map {
    /// The world that the game makes from this number.
    pub fn generate(number: MapNumber, size: Size) -> Self {
        generator::generate(number, size)
    }

    /// The cell at a place; wraps around at the edges.
    pub fn cell(&self, column: i32, row: i32) -> &Cell {
        &self.cells[self.size.index(column, row)]
    }

    /// The types of the six triangles around a point.
    pub fn around(&self, cell: usize) -> [u8; 6] {
        let at = |d| &self.cells[self.size.neighbor(cell, d)];
        let (own, left) = (&self.cells[cell], at(Direction::Left));
        let (up_left, above) = (at(Direction::UpLeft), at(Direction::UpRight));
        [own.down, own.up, left.down, up_left.down, up_left.up, above.up]
    }
}

/// Which world: all there is to know, the generator makes the rest. Where the other games
/// have the path of a map, this one has [`World::path`], a file nobody has to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct World {
    pub number: MapNumber,
    pub size: Size,
}

impl World {
    const ENDING: &'static str = "s1world";

    /// `8667715887436237-3.s1world`, or `8667715887436237-3x2x1.s1world` for
    /// two of them side by side.
    pub fn path(&self) -> std::path::PathBuf {
        let times = match self.size.repeat() {
            (1, 1) => String::new(),
            (across, down) => format!("x{across}x{down}"),
        };
        format!("{}-{}{times}.{}", self.number, self.size.number(), Self::ENDING).into()
    }

    pub fn from_path(path: &std::path::Path) -> Option<Self> {
        path.extension().filter(|e| e.eq_ignore_ascii_case(Self::ENDING))?;
        let (number, size) = path.file_stem()?.to_str()?.split_once('-')?;
        let mut parts = size.split('x');
        let size = Size::new(parts.next()?.parse().ok()?).ok()?;
        let size = match (parts.next(), parts.next(), parts.next()) {
            (None, ..) => size,
            (Some(across), Some(down), None) => size.repeated(across.parse().ok()?, down.parse().ok()?)?,
            _ => return None,
        };
        Some(Self { number: number.parse().ok()?, size })
    }

    pub fn map(&self) -> Map {
        let once = Map::generate(self.number, self.size.once());
        if self.size.repeat() == (1, 1) {
            return once;
        }
        // worlds have no edge, so copies fit together
        let (columns, rows) = (self.size.columns() as i32, self.size.rows() as i32);
        let cells = (0..rows).flat_map(|row| (0..columns).map(move |column| (column, row)));
        Map { size: self.size, cells: cells.map(|(column, row)| *once.cell(column, row)).collect() }
    }
}

/// Base points of the spiral, each standing for six positions.
const SPIRAL_BASE: [(i32, i32); 49] = [
    (1, 0), (2, 1), (2, 0), (3, 1), (3, 2), (3, 0), (4, 2), (4, 1), (4, 3), (4, 0),
    (5, 2), (5, 3), (5, 1), (5, 4), (5, 0), (6, 3), (6, 2), (6, 4), (6, 1), (6, 5),
    (6, 0), (7, 3), (7, 4), (7, 2), (7, 5), (7, 1), (7, 6), (7, 0), (8, 4), (8, 3),
    (8, 5), (8, 2), (8, 6), (8, 1), (8, 7), (8, 0), (9, 4), (9, 5), (9, 3), (9, 6),
    (9, 2), (9, 7), (9, 1), (9, 0), (16, 0), (16, 8), (24, 0), (24, 8), (24, 16),
];
pub const SPIRAL_LEN: usize = 1 + SPIRAL_BASE.len() * 6;

/// Places around a cell as columns and rows, from near to far: 0 is the cell,
/// 1-6 the first ring, 7-18 the second and so on. The game picks "a random
/// place nearby" from this list.
pub const fn spiral(position: usize) -> (i32, i32) {
    if position == 0 {
        return (0, 0);
    }
    let (x, y) = SPIRAL_BASE[(position - 1) / 6];
    match (position - 1) % 6 {
        0 => (x, y),
        1 => (x - y, x),
        2 => (-y, x - y),
        3 => (-x, -y),
        4 => (y - x, -x),
        _ => (y, y - x),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        let all: Vec<_> = (1..=8).map(|n| Size::new(n).unwrap()).collect();
        let shapes: Vec<_> = all.iter().map(|s| (s.columns(), s.rows())).collect();
        let want = [
            (32, 32), (64, 32), (64, 64), (128, 64), (128, 128), (256, 128), (256, 256), (512, 256),
        ];
        assert_eq!(shapes, want);
        assert!(Size::new(0).is_err() && Size::new(9).is_err());
        let own = Size::of_cells(48, 20).unwrap();
        assert_eq!((own.columns(), own.rows(), own.repeat(), own.once()), (48, 20, (1, 1), own));
        assert_eq!(own.index(-1, 20), 47);
        assert_eq!(own.repeated(2, 3), Size::of_cells(96, 60));
        assert!(Size::of_cells(48, 21).is_none() && Size::of_cells(0, 20).is_none());
        let s = all[1];
        assert_eq!((s.index(-1, -1), s.index(64, 33)), (31 * 64 + 63, 64));
        assert_eq!(s.position(s.index(5, 7)), (5, 7));
        assert_eq!(s.neighbor(0, Direction::UpLeft), 31 * 64 + 63);
    }

    /// Every cell has the same neighbours as in the one world.
    #[test]
    fn worlds_side_by_side() {
        let number: MapNumber = "3638454124726488".parse().unwrap();
        let once = World { number, size: Size::new(2).unwrap() };
        assert!(once.size.repeated(0, 1).is_none() && once.size.repeated(1000, 1).is_none());
        let many = World { number, size: once.size.repeated(3, 2).unwrap() };
        assert_eq!((many.size.columns(), many.size.rows()), (192, 64));
        assert_eq!(many.path().to_str(), Some("3638454124726488-2x3x2.s1world"));
        assert_eq!(World::from_path(&many.path()), Some(many));
        assert_eq!(World::from_path(&once.path()), Some(once));
        assert_eq!(World::from_path("3638454124726488-2x3.s1world".as_ref()), None);
        let (one, all) = (once.map(), many.map());
        for i in 0..many.size.cells() {
            let (column, row) = many.size.position(i);
            let j = one.size.index(column, row);
            for d in Direction::ALL {
                assert_eq!(all.cells[many.size.neighbor(i, d)], one.cells[one.size.neighbor(j, d)]);
            }
        }
    }

    #[test]
    fn numbers() {
        let n: MapNumber = "3638454124726488".parse().unwrap();
        assert_eq!(n.0, [0x3eaa, 0x990e, 0xfdd3]);
        assert_eq!(n.to_string(), "3638454124726488");
        assert_eq!("1111111111111111".parse::<MapNumber>().unwrap().0, [0; 3]);
        assert_eq!("8888888888888888".parse::<MapNumber>().unwrap().0, [0xFFFF; 3]);
        for bad in ["", "1", "111111111111111", "11111111111111111", "1111111111111119",
            "1111111011111111", "-111111111111111", "99999999999999999999", "x"]
        {
            assert!(bad.parse::<MapNumber>().is_err(), "{bad}");
        }
    }

    #[test]
    fn spiral_rings() {
        // distance on the grid
        let ring = |(x, y): (i32, i32)| x.abs().max(y.abs()).max((x - y).abs());
        let places: Vec<_> = (0..SPIRAL_LEN).map(spiral).collect();
        for (first, distance) in [(1, 1), (7, 2), (19, 3), (37, 4)] {
            assert!((first..first + 6 * distance).all(|i| ring(places[i]) == distance as i32));
        }
        let mut unique = places.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), SPIRAL_LEN);
    }
}

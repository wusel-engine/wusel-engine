// SPDX-License-Identifier: GPL-3.0-or-later

//! Numbers for the tiles of a part of the map. What many places are asked for is worked out
//! for all of them at once: how far the next tree is, how many tiles of a circle are free.

use serde::{Deserialize, Serialize};
use wusel_s3::geo::{Pos, at};

/// A rectangle of tiles.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    /// The part of a map of this size that is at most `radius` away from `center` in either
    /// direction.
    pub fn around(center: Pos, radius: i32, size: (i32, i32)) -> Self {
        let (x, y) = center.xy();
        Self::from_to((x - radius, y - radius), (x + radius, y + radius), size)
    }

    /// From one corner to the other, both included, as far as it is on the map.
    pub fn from_to(from: (i32, i32), to: (i32, i32), (width, height): (i32, i32)) -> Self {
        let (x, y) = (from.0.clamp(0, width), from.1.clamp(0, height));
        Self { x, y, width: (to.0 + 1).clamp(x, width) - x, height: (to.1 + 1).clamp(y, height) - y }
    }

    pub fn count(self) -> usize {
        (self.width * self.height) as usize
    }

    pub fn index(self, p: Pos) -> Option<usize> {
        let (x, y) = (i32::from(p.x) - self.x, i32::from(p.y) - self.y);
        ((0..self.width).contains(&x) && (0..self.height).contains(&y)).then(|| (x + y * self.width) as usize)
    }

    pub fn place(self, index: usize) -> Pos {
        let index = index as i32;
        at(self.x + index % self.width, self.y + index / self.width)
    }

    pub fn places(self) -> impl Iterator<Item = Pos> {
        (0..self.count()).map(move |i| self.place(i))
    }

    /// The places of a row, counted from the top of the rectangle.
    pub fn row(self, row: i32) -> impl Iterator<Item = Pos> {
        (0..self.width).map(move |x| at(self.x + x, self.y + row))
    }
}

/// A number up to `u16::MAX` for every tile of an area.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raster {
    pub area: Area,
    cells: Vec<u16>,
}

/// Farther than anything on a map.
pub const FAR: u16 = u16::MAX;

impl Raster {
    pub fn new(area: Area, number: u16) -> Self {
        Self { area, cells: vec![number; area.count()] }
    }

    pub fn get(&self, p: Pos) -> Option<u16> {
        self.cells.get(self.area.index(p)?).copied()
    }

    pub fn set(&mut self, p: Pos, number: u16) {
        if let Some(cell) = self.area.index(p).and_then(|i| self.cells.get_mut(i)) {
            *cell = number;
        }
    }

    /// How many steps it is from every tile to the nearest of these places, [`FAR`] if there is
    /// none. Places outside of the area do not count.
    pub fn distances(area: Area, places: impl Iterator<Item = Pos>) -> Self {
        let mut raster = Self::new(area, FAR);
        for p in places {
            raster.set(p, 0);
        }
        raster.spread();
        raster
    }

    /// Makes distances of a raster that is 0 at some places and [`FAR`] everywhere else. The
    /// shortest way between two tiles needs at most two directions, so once down the rows and
    /// once up is enough.
    pub fn spread(&mut self) {
        let (width, count) = (self.area.width.max(1) as usize, self.cells.len());
        let step = |cells: &mut [u16], i: usize, from: usize| {
            cells[i] = cells[i].min(cells[from].saturating_add(1));
        };
        let cells = &mut self.cells;
        for i in 0..count {
            let x = i % width;
            if x > 0 {
                step(cells, i, i - 1);
            }
            if i >= width {
                step(cells, i, i - width);
                if x > 0 {
                    step(cells, i, i - width - 1);
                }
            }
        }
        for i in (0..count).rev() {
            let x = i % width;
            if x + 1 < width {
                step(cells, i, i + 1);
            }
            if i + width < count {
                step(cells, i, i + width);
                if x + 1 < width {
                    step(cells, i, i + width + 1);
                }
            }
        }
    }

    /// In every row the number of tiles up to here that are like this, so that
    /// [`Raster::count_in_circle`] can count.
    pub fn counted_rows(area: Area, mut is: impl FnMut(Pos) -> bool) -> Self {
        let mut raster = Self::new(area, 0);
        for row in 0..area.height {
            let mut count = 0;
            for p in area.row(row) {
                count += u16::from(is(p));
                raster.set(p, count);
            }
        }
        raster
    }

    /// The same for a list of places.
    pub fn counted_places(area: Area, places: impl Iterator<Item = Pos>) -> Self {
        let mut is_one = Self::new(area, 0);
        places.for_each(|p| is_one.set(p, 1));
        Self::counted_rows(area, |p| is_one.get(p) == Some(1))
    }

    /// Of [`Raster::counted_rows`]: how many tiles there are in a circle of the coordinates.
    pub fn count_in_circle(&self, center: Pos, radius: i32) -> u32 {
        let (cx, cy) = center.xy();
        let area = self.area;
        let row = |dy: i32| {
            let y = cy + dy;
            if area.width == 0 || !(area.y..area.y + area.height).contains(&y) {
                return 0;
            }
            let half = i64::from(radius * radius - dy * dy).isqrt() as i32;
            let up_to = |x: i32| match x - area.x {
                ..0 => 0,
                x => self.get(at(area.x + x.min(area.width - 1), y)).unwrap_or(0),
            };
            u32::from(up_to(cx + half).saturating_sub(up_to(cx - half - 1)))
        };
        (-radius..=radius).map(row).sum()
    }
}

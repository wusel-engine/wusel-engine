// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a point of the map appears. Everything is in land pixels: the pixels
//! of the original picture at zoom 1, x to the right, y down, the point
//! `(0, 0)` without height at the origin.
//!
//! The rows of the map run from left to right; each row starts half a point
//! farther left than the one above it, so the map is a slanted parallelogram
//! and every point has six neighbours. Height lifts a point.

use wusel_formats_s3::contents::Direction;

/// Distance of neighbours in a row.
pub const POINT_WIDTH: f32 = 16.0;
/// Distance of two rows.
pub const ROW_HEIGHT: f32 = 9.0;
/// How far one step of height lifts a point, in the units JSettlers counts in
/// (0 to 127).
pub const HEIGHT_STEP: f32 = 2.0;
/// The same for the heights in map files (0 to 225): exactly one pixel in
/// screenshots of the original.
pub const FILE_HEIGHT_STEP: f32 = 1.0;

/// The distance of two rows of a map: [`ROW_HEIGHT`], but the land of another
/// game may be seen from another angle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows(pub f32);

impl Default for Rows {
    fn default() -> Self {
        Self(ROW_HEIGHT)
    }
}

impl Rows {
    /// The place of a point (or of something between points) that is lifted by
    /// `lift` land pixels.
    pub fn to_land(self, x: f32, y: f32, lift: f32) -> [f32; 2] {
        let half = POINT_WIDTH / 2.0;
        [x * POINT_WIDTH - y * half, y * self.0 - lift]
    }

    /// The opposite of [`Self::to_land`] for ground that is lifted by a known
    /// amount.
    pub fn to_point(self, at: [f32; 2], lift: f32) -> [f32; 2] {
        let y = (at[1] + lift) / self.0;
        [at[0] / POINT_WIDTH + y / 2.0, y]
    }
}

/// [`Rows::to_land`] on the original's own land.
pub fn to_land(x: f32, y: f32, lift: f32) -> [f32; 2] {
    Rows::default().to_land(x, y, lift)
}

/// [`Rows::to_point`] on the original's own land.
pub fn to_point(at: [f32; 2], lift: f32) -> [f32; 2] {
    Rows::default().to_point(at, lift)
}

/// The step from a point to its neighbour.
pub fn step(direction: Direction) -> (i32, i32) {
    match direction {
        Direction::NorthEast => (0, -1),
        Direction::East => (1, 0),
        Direction::SouthEast => (1, 1),
        Direction::SouthWest => (0, 1),
        Direction::West => (-1, 0),
        Direction::NorthWest => (-1, -1),
    }
}

/// The neighbours of a point.
pub fn neighbours(x: i32, y: i32) -> [(i32, i32); 6] {
    std::array::from_fn(|i| {
        let (dx, dy) = step(Direction::ALL[i]);
        (x + dx, y + dy)
    })
}

/// Turned clockwise by `turns` sixths of a circle.
pub fn turn(direction: Direction, turns: i32) -> Direction {
    Direction::ALL[(direction as i32 + turns).rem_euclid(6) as usize]
}

/// The heights of a map, row after row.
#[derive(Clone, Copy)]
pub struct Heights<'a> {
    pub width: u32,
    pub height: u32,
    pub heights: &'a [u8],
    /// Land pixels per step of height.
    pub step: f32,
    pub rows: Rows,
}

impl Heights<'_> {
    /// Land pixels by which a point is lifted. Points outside the map are as
    /// high as the nearest one on it.
    pub fn lift(&self, x: i32, y: i32) -> f32 {
        let x = x.clamp(0, self.width.max(1) as i32 - 1) as usize;
        let y = y.clamp(0, self.height.max(1) as i32 - 1) as usize;
        self.heights.get(y * self.width as usize + x).copied().unwrap_or(0) as f32 * self.step
    }

    /// Where a point appears.
    pub fn place(&self, x: i32, y: i32) -> [f32; 2] {
        self.rows.to_land(x as f32, y as f32, self.lift(x, y))
    }

    /// Where something appears that is `progress` (0-1) of the way from one
    /// point to another.
    pub fn between(&self, from: (i32, i32), to: (i32, i32), progress: f32) -> [f32; 2] {
        let (a, b) = (self.place(from.0, from.1), self.place(to.0, to.1));
        [a[0] + (b[0] - a[0]) * progress, a[1] + (b[1] - a[1]) * progress]
    }

    /// The point nearest to a place on the picture. Hills hide what is behind
    /// them, so the frontmost ground at that place counts. `None` outside the
    /// map.
    pub fn pick(&self, at: [f32; 2]) -> Option<(u16, u16)> {
        let highest = self.heights.iter().copied().max().unwrap_or(0) as f32 * self.step;
        // from the row that could just reach up to here, to the one without height
        let first = (self.rows.to_point(at, highest)[1].floor() as i32 + 1).min(self.height as i32 - 2);
        let last = (self.rows.to_point(at, 0.0)[1].floor() as i32 - 1).max(0);
        for y in (last..=first).rev() {
            // all triangles of this row that the vertical line through `at` meets
            let column = (at[0] / POINT_WIDTH + y as f32 / 2.0).floor() as i32;
            for x in (column - 1..=column + 1).rev() {
                if x < 0 || x + 1 >= self.width as i32 {
                    continue;
                }
                let up = [(x, y), (x, y + 1), (x + 1, y + 1)];
                let down = [(x, y), (x + 1, y + 1), (x + 1, y)];
                for corners in [up, down] {
                    let places = corners.map(|(x, y)| self.place(x, y));
                    if inside(at, places) {
                        let distance = |p: [f32; 2]| (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2);
                        let nearest = (0..3)
                            .min_by(|&a, &b| distance(places[a]).total_cmp(&distance(places[b])))?;
                        return Some((corners[nearest].0 as u16, corners[nearest].1 as u16));
                    }
                }
            }
        }
        None
    }
}

fn inside(at: [f32; 2], corners: [[f32; 2]; 3]) -> bool {
    let side = |a: [f32; 2], b: [f32; 2]| {
        (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0])
    };
    let s = [
        side(corners[0], corners[1]),
        side(corners[1], corners[2]),
        side(corners[2], corners[0]),
    ];
    s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0)
}

/// The points that can appear in a rectangle of the picture, whatever height
/// they have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visible {
    left: f32,
    right: f32,
    first_row: i32,
    last_row: i32,
}

impl Visible {
    /// `area` is left, top, right, bottom in land pixels, `highest` the land
    /// pixels by which the highest point of the map is lifted.
    pub fn new(area: [f32; 4], highest: f32) -> Self {
        Self::with_rows(area, highest, Rows::default())
    }

    pub fn with_rows(area: [f32; 4], highest: f32, Rows(row): Rows) -> Self {
        Self {
            left: area[0],
            right: area[2],
            first_row: (area[1] / row).floor() as i32,
            last_row: ((area[3] + highest) / row).ceil() as i32,
        }
    }

    pub fn rows(&self) -> std::ops::RangeInclusive<i32> {
        self.first_row..=self.last_row
    }

    /// The columns of a row.
    pub fn columns(&self, y: i32) -> std::ops::RangeInclusive<i32> {
        let shift = y as f32 / 2.0;
        let first = (self.left / POINT_WIDTH + shift).floor() as i32;
        first..=(self.right / POINT_WIDTH + shift).ceil() as i32
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        self.rows().contains(&y) && self.columns(y).contains(&x)
    }
}

/// The points on the edge of a circle, as the original counts distance (all
/// six neighbours are equally far away).
pub fn ring(x: i32, y: i32, radius: f32) -> Vec<(i32, i32)> {
    let radius = radius.clamp(0.0, 500.0);
    let within = |dx: i32, dy: i32| (dx * dx + dy * dy - dx * dy) as f32 <= radius * radius;
    let reach = (radius * 1.2) as i32 + 1;
    let mut points = Vec::new();
    for dy in -reach..=reach {
        for dx in -reach..=reach {
            if within(dx, dy) && neighbours(dx, dy).iter().any(|&(a, b)| !within(a, b)) {
                points.push((x + dx, y + dy));
            }
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for (x, y, h) in [(0.0, 0.0, 0.0), (3.0, 7.0, 20.0), (100.0, 41.0, 3.0)] {
            let [a, b] = to_point(to_land(x, y, h), h);
            assert!((a - x).abs() < 1e-3 && (b - y).abs() < 1e-3);
        }
    }

    #[test]
    fn neighbours_are_around_the_point() {
        for (x, y) in neighbours(10, 10) {
            let ([ax, ay], [bx, by]) = (to_land(10.0, 10.0, 0.0), to_land(x as f32, y as f32, 0.0));
            let (dx, dy) = ((ax - bx).abs(), (ay - by).abs());
            assert!((dx, dy) == (16.0, 0.0) || (dx, dy) == (8.0, 9.0));
        }
        assert_eq!(turn(Direction::NorthWest, 1), Direction::NorthEast);
        assert_eq!(turn(Direction::NorthEast, -1), Direction::NorthWest);
    }

    #[test]
    fn picking_finds_every_point_on_flat_land() {
        let flat = vec![7; 20 * 20];
        let land = Heights { width: 20, height: 20, heights: &flat, step: 2.0, rows: Rows::default() };
        for y in 1..19 {
            for x in 1..19 {
                let [a, b] = land.place(x, y);
                assert_eq!(land.pick([a + 3.0, b - 2.0]), Some((x as u16, y as u16)));
            }
        }
        assert_eq!(land.pick([-500.0, 0.0]), None);
        assert_eq!(land.pick([0.0, 5000.0]), None);
    }

    #[test]
    fn a_hill_hides_what_is_behind_it() {
        let mut heights = vec![0; 30 * 30];
        // a steep hill: its top covers the ground about nine rows behind it
        for (x, y) in ring(15, 20, 1.0).into_iter().chain([(15, 20)]) {
            heights[(y * 30 + x) as usize] = 40;
        }
        let land = Heights { width: 30, height: 30, heights: &heights, step: 2.0, rows: Rows::default() };
        assert_eq!(land.pick(land.place(15, 20)), Some((15, 20)));
        let behind = to_point(land.place(15, 20), 0.0);
        assert!(behind[1] < 12.0);
    }

    #[test]
    fn visible_points() {
        // the picture shows exactly the first points of the rows 10 to 20
        let visible = Visible::new([-80.0, 90.0, 80.0, 180.0], 0.0);
        assert!(visible.contains(5, 10) && visible.contains(10, 20));
        assert!(!visible.contains(30, 15) && !visible.contains(5, 40));
        // high land far below the edge can reach into the picture
        assert!(Visible::new([-80.0, 90.0, 80.0, 180.0], 180.0).contains(20, 40));
    }

    #[test]
    fn rings() {
        assert_eq!(ring(5, 5, 0.0), [(5, 5)]);
        let mut six = ring(5, 5, 1.0);
        let mut expected = neighbours(5, 5).to_vec();
        six.sort();
        expected.sort();
        assert_eq!(six, expected);
        assert!(ring(0, 0, 10.0).len() >= 50);
    }
}

//! Which node of Settlers II lies on which cells of Settlers IV.
//!
//! A node takes 3 × 3 cells. So people of both games are about equally tall when the
//! pictures of Settlers II are drawn at 9/7 of their size, and buildings take about the same
//! room. The rows of Settlers IV lean, those of Settlers II are staggered; between them lies
//! only a shift of half a node per row.
//!
//! Maps of Settlers II have no edge, those of Settlers IV end somewhere. So the nodes get a
//! belt of nothing where the map ends, wider than anything reaches: no building's land, no
//! sight and no attack gets across it.

use serde::{Deserialize, Serialize};
use wusel_game::grid::Pos;
use wusel_s2::geometry::{Pt, Size};

/// Cells of a node across and down.
pub const CELLS: i32 = 3;
/// Nodes of nothing around the map.
const BELT: i32 = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grid {
    /// Size of the map of Settlers IV in cells.
    w: i32,
    h: i32,
    /// The nodes, with the belt.
    size: Size,
}

impl Grid {
    pub fn new(w: i32, h: i32) -> Self {
        let nodes = |cells: i32| (cells + CELLS - 1) / CELLS + BELT;
        let rows = nodes(h);
        Self { w, h, size: Size { w: nodes(w) as u16, h: (rows + rows % 2) as u16 } }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    /// The cell in the middle of a node; it can lie beyond the end of the map.
    pub fn cell(&self, p: Pt) -> Pos {
        let (x, v) = (i32::from(p.x), i32::from(p.y));
        let u = (x + (v + 1) / 2).rem_euclid(i32::from(self.size.w));
        Pos::new(CELLS * u + 1, CELLS * v + 1)
    }

    /// The node on a cell of the map.
    pub fn node(&self, c: Pos) -> Pt {
        let (u, v) = (c.x.div_euclid(CELLS), c.y.div_euclid(CELLS));
        Pt::new((u - (v + 1) / 2).rem_euclid(i32::from(self.size.w)) as u16, v as u16)
    }

    pub fn on_map(&self, c: Pos) -> bool {
        (0..self.w).contains(&c.x) && (0..self.h).contains(&c.y)
    }

    /// The up to nine cells of a node, the one in the middle first; none in the belt.
    pub fn cells(&self, p: Pt) -> impl Iterator<Item = Pos> + use<> {
        const AROUND: [(i32, i32); 9] = [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)];
        let (grid, middle) = (*self, self.cell(p));
        AROUND.into_iter().map(move |(dx, dy)| middle.offset(dx, dy)).filter(move |&c| grid.on_map(c))
    }

    /// Is any of its cells on the map?
    pub fn has_land(&self, p: Pt) -> bool {
        self.cells(p).next().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_s2::geometry::Dir;

    #[test]
    fn every_cell_has_one_node() {
        for (w, h) in [(256, 256), (100, 61), (320, 448)] {
            let grid = Grid::new(w, h);
            assert_eq!(grid.size().h % 2, 0);
            let mut seen = vec![0u8; (w * h) as usize];
            for p in grid.size().points() {
                for c in grid.cells(p) {
                    assert_eq!(grid.node(c), p);
                    seen[(c.y * w + c.x) as usize] += 1;
                }
            }
            assert!(seen.iter().all(|&n| n == 1));
        }
    }

    /// Who is next to each other in one game is so in the other.
    #[test]
    fn directions_agree() {
        let grid = Grid::new(256, 256);
        // E, SE, SW, W, NW, NE of the cells
        let steps = [(Dir::E, 1, 0), (Dir::SE, 1, 1), (Dir::SW, 0, 1), (Dir::W, -1, 0), (Dir::NW, -1, -1), (Dir::NE, 0, -1)];
        for c in [Pos::new(100, 100), Pos::new(103, 103), Pos::new(31, 226)] {
            let p = grid.node(c);
            for (dir, dx, dy) in steps {
                assert_eq!(grid.size().neighbour(p, dir), grid.node(c.offset(CELLS * dx, CELLS * dy)), "{dir:?} of {p:?}");
            }
        }
    }

    /// Nobody gets from one end of the map to the other by going around.
    #[test]
    fn the_belt_is_wide_enough() {
        let grid = Grid::new(256, 256);
        let size = grid.size();
        let edge = |v: i32| (grid.node(Pos::new(0, 3 * v)), grid.node(Pos::new(255, 3 * v)));
        for v in 0..85 {
            let (west, east) = edge(v);
            assert!(size.distance(west, east) >= BELT as u32);
        }
        let (north, south) = (grid.node(Pos::new(120, 0)), grid.node(Pos::new(120, 255)));
        assert!(size.distance(north, south) >= BELT as u32);
    }
}

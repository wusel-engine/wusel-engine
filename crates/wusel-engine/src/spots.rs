// SPDX-License-Identifier: GPL-3.0-or-later

//! Where on the land of Settlers IV something stands or moves: trees, waves, border stones.
//!
//! Far zoomed out a picture shows a million cells, and nearly all of them are bare. So nobody
//! looks at all of them for every picture: the cells with something on them are kept in lists,
//! row by row, and only what has changed since the last picture is looked at again. The land is in
//! pieces that its copies share ([`Pieces`]), which tells at once where nothing has.

use wusel_game::game::Game;
use wusel_threads::pieces::Pieces;

/// The cells for which something is true, by row and column.
pub struct Cells<T> {
    /// What they were found in.
    seen: Pieces<T>,
    rows: Vec<Vec<i32>>,
}

impl<T> Default for Cells<T> {
    fn default() -> Self {
        Self { seen: Pieces::default(), rows: Vec::new() }
    }
}

impl<T: Clone + PartialEq> Cells<T> {
    /// Bring them up to date with land that is `width` cells wide. `there`: whether a cell counts,
    /// by its place and what is in it.
    fn follow(&mut self, land: &Pieces<T>, width: i32, there: impl Fn(i32, i32, &T) -> bool) {
        let width = width.max(1) as usize;
        let place = |i: usize| ((i % width) as i32, i / width);
        if self.seen.len() != land.len() || self.rows.len() != land.len().div_ceil(width) {
            self.rows = vec![Vec::new(); land.len().div_ceil(width)];
            for (i, item) in land.iter().enumerate() {
                let (x, y) = place(i);
                if there(x, y as i32, item) {
                    self.rows[y].push(x);
                }
            }
        } else {
            for (i, before, now) in self.seen.differences(land) {
                let (x, y) = place(i);
                let is = there(x, y as i32, now);
                if is == there(x, y as i32, before) {
                    continue;
                }
                match self.rows[y].binary_search(&x) {
                    Err(at) if is => self.rows[y].insert(at, x),
                    Ok(at) if !is => _ = self.rows[y].remove(at),
                    _ => {}
                }
            }
        }
        self.seen = land.clone();
    }

    /// Those of a row from one column up to another one, from left to right.
    pub fn row(&self, y: i32, from: i32, to: i32) -> &[i32] {
        let Some(row) = usize::try_from(y).ok().and_then(|y| self.rows.get(y)) else { return &[] };
        let place = |x: i32| row.partition_point(|&at| at < x);
        row.get(place(from)..place(to)).unwrap_or_default()
    }
}

/// Everything of that kind on the land of a match.
#[derive(Default)]
pub struct Spots {
    /// Trees, stones, plants and whatever else lies about.
    pub objects: Cells<u16>,
    /// Where the water may foam.
    pub waves: Cells<u8>,
    pub border_stones: Cells<bool>,
}

impl Spots {
    /// Before every picture.
    pub fn follow(&mut self, g: &Game) {
        let w = &g.world;
        self.objects.follow(&w.deco, w.w, |_, _, &object| object != 0);
        self.waves.follow(&w.ground, w.w, |x, y, &ground| crate::objects::wave_job(x, y, [w.w, w.h], ground).is_some());
        self.border_stones.follow(&g.mil.border, w.w, |_, _, &stone| stone);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: i32 = 60;

    fn all(land: &Pieces<u16>) -> Vec<Vec<i32>> {
        let rows = land.to_vec();
        rows.chunks(WIDE as usize).map(|row| (0..).zip(row).filter(|c| *c.1 != 0).map(|c| c.0).collect()).collect()
    }

    #[test]
    fn they_follow_every_change() {
        let mut land: Pieces<u16> = (0..WIDE * 50).map(|i| u16::from(i % 7 == 0)).collect();
        let mut cells = Cells::default();
        let mut at = 1_u32;
        for round in 0..60 {
            cells.follow(&land, WIDE, |_, _, &object| object != 0);
            assert_eq!(cells.rows, all(&land), "round {round}");
            for _ in 0..round {
                at = at.wrapping_mul(214_013).wrapping_add(2_531_011);
                land.set((at >> 8) as usize % land.len(), (at >> 4) as u16 % 3);
            }
        }
        // other land
        let land: Pieces<u16> = (0..WIDE * 20).map(|i| u16::from(i % 11 == 3)).collect();
        cells.follow(&land, WIDE, |_, _, &object| object != 0);
        assert_eq!(cells.rows, all(&land));
    }

    #[test]
    fn a_part_of_a_row() {
        let land: Pieces<u16> = (0..WIDE * 2).map(|i| u16::from(i % 10 == 0)).collect();
        let mut cells = Cells::default();
        cells.follow(&land, WIDE, |_, _, &object| object != 0);
        assert_eq!(cells.row(1, 10, 40), [10, 20, 30]);
        assert_eq!(cells.row(1, -5, 11), [0, 10]);
        assert_eq!(cells.row(1, 55, 500), [0; 0]);
        assert_eq!(cells.row(-1, 0, 60), [0; 0]);
        assert_eq!(cells.row(2, 0, 60), [0; 0]);
        assert_eq!(cells.row(0, 40, 10), [0; 0]);
    }
}

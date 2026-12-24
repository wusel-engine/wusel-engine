// SPDX-License-Identifier: GPL-3.0-or-later

//! The fields of a map by number, row by row, and what lies around them.

use super::dice::Dice;
use crate::key::Mirror;

const WAYS: [(i32, i32); 6] = [(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];

/// Farther than anybody asked.
pub const FAR: u8 = 255;

#[derive(Debug, Clone, Copy)]
pub struct Grid {
    pub side: usize,
    pub mirror: Mirror,
}

impl Grid {
    pub fn fields(self) -> usize {
        self.side * self.side
    }

    pub fn place(self, i: usize) -> (i32, i32) {
        ((i % self.side) as i32, (i / self.side) as i32)
    }

    pub fn at(self, (x, y): (i32, i32)) -> Option<usize> {
        let all = 0..self.side as i32;
        (all.contains(&x) && all.contains(&y)).then_some(y as usize * self.side + x as usize)
    }

    pub fn around(self, i: usize) -> impl Iterator<Item = usize> {
        let (x, y) = self.place(i);
        WAYS.into_iter().filter_map(move |(dx, dy)| self.at((x + dx, y + dy)))
    }

    /// All fields up to `r` steps away, and the field itself.
    pub fn near(self, i: usize, r: i32) -> impl Iterator<Item = usize> {
        let (x, y) = self.place(i);
        let row = move |dy: i32| (-r..=r).filter(move |dx| (dx - dy).abs() <= r).filter_map(move |dx| self.at((x + dx, y + dy)));
        (-r..=r).flat_map(row)
    }

    /// Steps between two fields.
    pub fn apart(self, a: usize, b: usize) -> i32 {
        let ((ax, ay), (bx, by)) = (self.place(a), self.place(b));
        let (x, y) = (ax - bx, ay - by);
        x.abs().max(y.abs()).max((x - y).abs())
    }

    /// Steps to the edge of the map, along its rows and columns.
    pub fn edge(self, i: usize) -> i32 {
        let ((x, y), last) = (self.place(i), self.side as i32 - 1);
        x.min(y).min(last - x).min(last - y)
    }

    /// Whether the field belongs to the part that is made. The others are its
    /// images.
    pub fn owns(self, i: usize) -> bool {
        let (x, y) = self.place(i);
        !(self.mirror.short() && x < y || self.mirror.long() && x + y >= self.side as i32)
    }

    /// How often everything is there.
    pub fn times(self) -> usize {
        [1, 2, 2, 4][self.mirror as usize]
    }

    /// The field and its images.
    pub fn images(self, i: usize) -> impl Iterator<Item = usize> {
        let ((x, y), n) = ((i % self.side, i / self.side), self.side);
        let last = n - 1;
        let short = self.mirror.short().then_some(x * n + y);
        let long = self.mirror.long().then_some((last - x) * n + last - y);
        let both = (self.mirror == Mirror::Both).then_some((last - y) * n + last - x);
        [Some(i), short, long, both].into_iter().flatten()
    }

    /// Makes all images the same as the part that is made.
    pub fn copy(self, layer: &mut [u8]) {
        if self.mirror == Mirror::None {
            return;
        }
        for i in (0..self.fields()).filter(|i| self.owns(*i)) {
            for j in self.images(i).skip(1) {
                layer[j] = layer[i];
            }
        }
    }

    /// Steps to the nearest field that `is` one, or [`FAR`] if there is none
    /// within `most`.
    pub fn rings(self, most: u8, is: impl Fn(usize) -> bool) -> Vec<u8> {
        let mut ring = vec![FAR; self.fields()];
        let mut now: Vec<usize> = (0..self.fields()).filter(|i| is(*i)).collect();
        now.iter().for_each(|i| ring[*i] = 0);
        for d in 1..=most {
            let mut next = Vec::new();
            for j in now.iter().flat_map(|i| self.around(*i)) {
                if ring[j] == FAR {
                    ring[j] = d;
                    next.push(j);
                }
            }
            now = next;
        }
        ring
    }
}

/// Patches with ragged edges that grow over free fields.
pub struct Growth {
    grid: Grid,
    /// Number of the patch that has looked at a field last.
    seen: Vec<u32>,
    patch: u32,
}

impl Growth {
    pub fn new(grid: Grid) -> Growth {
        Growth { grid, seen: vec![0; grid.fields()], patch: 0 }
    }

    /// The fields of a new patch from the first one on: any field at its edge
    /// may be the next.
    pub fn grow(&mut self, dice: &mut Dice, from: usize, size: usize, free: impl Fn(usize) -> bool) -> Vec<usize> {
        self.patch += 1;
        self.seen[from] = self.patch;
        let (mut all, mut edge) = (vec![from], Vec::new());
        let mut last = from;
        loop {
            for j in self.grid.around(last) {
                if self.seen[j] != self.patch && free(j) {
                    self.seen[j] = self.patch;
                    edge.push(j);
                }
            }
            if all.len() >= size || edge.is_empty() {
                return all;
            }
            last = edge.swap_remove(dice.below(edge.len()));
            all.push(last);
        }
    }
}

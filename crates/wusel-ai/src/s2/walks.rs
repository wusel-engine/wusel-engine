// SPDX-License-Identifier: GPL-3.0-or-later

//! Where people can walk to from a place.
//!
//! One search answers for all animals or stones around. The path finder of the rules would
//! need one for each of them, and a long one for each that nobody can get to.

use super::View;
use wusel_s2::geometry::{Dir, Pt};

/// Keeps its memory from one search to the next.
#[derive(Default)]
pub struct Walks {
    /// Number of the search that was at a node last.
    seen: Vec<u32>,
    search: u32,
    todo: Vec<(Pt, u32)>,
    /// Nodes that were looked at since somebody has set this to zero.
    pub looked_at: usize,
}

impl Walks {
    /// Spreads out over the land, at most so many steps and nowhere farther away than
    /// `radius`. `reached` is told every node somebody could get to, the nearest first, also
    /// those where one cannot walk on (a stone, a hut). It ends the search with `true`, and
    /// then the answer is `true` too.
    pub fn spread(&mut self, view: View, from: Pt, steps: u32, radius: u32, mut reached: impl FnMut(Pt) -> bool) -> bool {
        let (state, size) = (view.state(), view.size());
        if self.seen.len() != size.count() || self.search == u32::MAX {
            self.seen = vec![0; size.count()];
            self.search = 0;
        }
        self.search += 1;
        self.todo.clear();
        self.todo.push((from, 0));
        self.seen[size.index(from)] = self.search;
        let mut next = 0;
        while let Some(&(here, way)) = self.todo.get(next) {
            next += 1;
            if way == steps {
                break;
            }
            for dir in Dir::ALL {
                let p = size.neighbour(here, dir);
                let i = size.index(p);
                if self.seen[i] == self.search || size.distance(from, p) > radius || !state.person_step(here, dir) {
                    continue;
                }
                self.seen[i] = self.search;
                self.looked_at += 1;
                if reached(p) {
                    return true;
                }
                if state.person_node(p) {
                    self.todo.push((p, way + 1));
                }
            }
        }
        false
    }
}

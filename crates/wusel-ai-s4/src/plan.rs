// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's own map: one byte for each field, and in it what that field is meant for (RobS4's idea,
//! 31 December). All departments draw what they keep free into the same map, and whoever looks for a place
//! reads it there. Distances are counted as the game does, in its own slanted rows.

use serde::{Deserialize, Serialize};
use crate::groups::Groups;
use crate::place::Shore;
use wusel_game::game::Game;
use wusel_game::grid::{Pos, Spiral};

/// The trees of a group are planted here.
pub const TREES: u8 = 1;
/// Kept for a group: around its trees, and where its houses are still to come.
pub const GROUP: u8 = 2;
/// The grain of a farm grows here.
pub const GRAIN: u8 = 4;
/// Kept for the first barracks and their store.
pub const YARD: u8 = 8;
/// The bank of the river away from the wood: for waterworks and fishers.
pub const BANK: u8 = 16;
/// The wood of the start on the right side of the river.
pub const WOOD: u8 = 32;
/// The best places at the river, for waterworks only.
pub const WELL: u8 = 64;

#[derive(Default, Serialize, Deserialize)]
pub struct Plan {
    width: i32,
    fields: Vec<u8>,
    /// What never changes: the river and the wood of the start.
    always: Vec<u8>,
}

impl Plan {
    /// Draws everything anew.
    pub fn draw(&mut self, g: &Game, shore: &Shore, groups: &Groups) {
        if self.always.len() != g.world.owner.len() {
            self.width = g.world.pos(g.world.owner.len() - 1).x + 1;
            self.always = vec![0; g.world.owner.len()];
            let keep = 50;
            for i in 0..self.always.len() {
                let p = g.world.pos(i);
                if shore.forest_at(p) >= keep && !shore.across(p) {
                    self.always[i] |= WOOD;
                }
            }
            for p in shore.bank() {
                if shore.keeps_free(p) {
                    self.add(true, p, BANK);
                }
            }
        }
        self.fields.clone_from(&self.always);
        for x in &groups.all {
            self.disc(x.ground, 8 - 1, TREES);
        }
        for x in groups.all.iter().filter(|x| !x.wild) {
            self.disc(x.ground, 10 - 1, GROUP);
            for p in x.awaits() {
                self.disc(p, 6, GROUP);
            }
        }
        for p in &groups.fields {
            self.disc(*p, crate::ground::FIELD, GRAIN);
        }
        for p in &groups.yard {
            self.add(false, *p, YARD);
        }
        for p in &groups.wells {
            self.disc(*p, 3, WELL);
        }
    }

    fn index(&self, p: Pos) -> Option<usize> {
        (p.x >= 0 && p.x < self.width && p.y >= 0).then(|| (p.y * self.width + p.x) as usize).filter(|i| *i < self.always.len())
    }

    fn add(&mut self, always: bool, p: Pos, what: u8) {
        if let Some(i) = self.index(p) {
            if always { self.always[i] |= what } else { self.fields[i] |= what }
        }
    }

    /// All fields that are at most so far away.
    fn disc(&mut self, middle: Pos, reach: i32, what: u8) {
        // (the rings of the spiral are not quite those of the distance)
        let all = Spiral::get().up_to(reach.max(0) as usize + 3).iter().map(|e| middle.offset(e.dx.into(), e.dy.into()));
        for p in all.filter(|p| p.dist(middle) <= reach) {
            self.add(false, p, what);
        }
    }

    pub fn at(&self, p: Pos) -> u8 {
        self.index(p).map_or(0, |i| self.fields[i])
    }

    /// Whether this field is kept for any of these.
    pub fn is(&self, p: Pos, any: u8) -> bool {
        self.at(p) & any != 0
    }

    /// The same for any of the fields a house at `p` takes.
    pub fn takes(&self, cells: &[(i32, i32)], p: Pos, any: u8) -> bool {
        cells.iter().any(|c| self.is(p.offset(c.0, c.1), any))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disc_reaches_as_far_as_the_distance_of_the_game() {
        let mut plan = Plan { width: 60, fields: vec![0; 3600], always: vec![0; 3600] };
        let middle = Pos::new(30, 30);
        plan.disc(middle, 8, GRAIN);
        for i in 0..3600 {
            let p = Pos::new(i % 60, i / 60);
            assert_eq!(plan.is(p, GRAIN), p.dist(middle) <= 8, "{p:?}");
        }
        assert!(plan.takes(&[(0, 0), (4, 0)], Pos::new(18, 30), GRAIN));
        assert!(!plan.takes(&[(0, 0), (3, 0)], Pos::new(18, 30), GRAIN));
        assert_eq!(plan.at(Pos::new(-1, 3)), 0);
    }
}

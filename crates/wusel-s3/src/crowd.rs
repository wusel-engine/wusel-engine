// SPDX-License-Identifier: GPL-3.0-or-later

//! Who is where, roughly: soldiers look around for enemies all the time, and mostly there is
//! nobody. This says so without a look at every tile.
//!
//! It never says "nobody" where somebody is, and only that is relied on: it saves work and
//! decides nothing. It is not saved, a loaded match counts anew.

use crate::geo::Pos;
use wusel_threads::pieces::Pieces;

/// Tiles along the side of a square.
const SIDE: i32 = 16;
/// Players who are counted by themselves in a square.
const KNOWN: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Square {
    /// Players and how many of theirs stand here; those with 0 are free places.
    of: [(u8, u16); KNOWN],
    /// Those of more players than have a place.
    others: u16,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Crowd {
    across: i32,
    down: i32,
    squares: Pieces<Square, 64>,
}

impl Crowd {
    pub fn new((width, height): (i32, i32)) -> Self {
        let (across, down) = ((width.max(1) - 1) / SIDE + 1, (height.max(1) - 1) / SIDE + 1);
        Self { across, down, squares: Pieces::of(Square::default(), (across * down) as usize) }
    }

    fn square(&mut self, p: Pos) -> Option<&mut Square> {
        let (x, y) = (i32::from(p.x).div_euclid(SIDE), i32::from(p.y).div_euclid(SIDE));
        let inside = (0..self.across).contains(&x) && (0..self.down).contains(&y);
        inside.then(|| &mut self.squares[(y * self.across + x) as usize])
    }

    /// One of the player's stands there now.
    pub fn enter(&mut self, p: Pos, player: u8) {
        let Some(square) = self.square(p) else { return };
        let of = &mut square.of;
        let place = of.iter().position(|o| o.1 > 0 && o.0 == player).or_else(|| of.iter().position(|o| o.1 == 0));
        match place {
            Some(i) => of[i] = (player, of[i].1 + 1),
            None => square.others += 1,
        }
    }

    /// One of the player's who stood there does so no more.
    pub fn leave(&mut self, p: Pos, player: u8) {
        let Some(square) = self.square(p) else { return };
        match square.of.iter_mut().find(|o| o.1 > 0 && o.0 == player) {
            Some(o) => o.1 -= 1,
            None => square.others = square.others.saturating_sub(1),
        }
    }

    /// Where up to `radius` tiles away people stand whose player `counts`; `None`: nowhere.
    pub fn around(&self, center: Pos, radius: i32, counts: impl Fn(u8) -> bool) -> Option<Near> {
        let (at_x, at_y) = (i32::from(center.x), i32::from(center.y));
        let squares = |at: i32, all: i32| ((at - radius).div_euclid(SIDE)).max(0)..((at + radius).div_euclid(SIDE) + 1).min(all);
        let (columns, rows) = (squares(at_x, self.across), squares(at_y, self.down));
        let mut near = Near { left: columns.start, top: rows.start, across: columns.end - columns.start, which: 0, from: i32::MAX };
        // tiles from there to the square, along one side
        let gap = |at: i32, square: i32| (square * SIDE - at).max(at - square * SIDE - SIDE + 1).max(0);
        for y in rows {
            for x in columns.clone() {
                let square = &self.squares[(y * self.across + x) as usize];
                if square.others > 0 || square.of.iter().any(|&(player, many)| many > 0 && counts(player)) {
                    near.which |= near.bit(x, y);
                    // (one step goes one tile along each side at most)
                    near.from = near.from.min(gap(at_x, x).max(gap(at_y, y)));
                }
            }
        }
        (near.from <= radius).then_some(near)
    }
}

/// The squares around a place where somebody may stand.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Near {
    left: i32,
    top: i32,
    across: i32,
    /// One bit for each square, line by line.
    which: u128,
    /// Nobody is nearer than this.
    pub from: i32,
}

impl Near {
    /// (Those far beyond what anybody sees share the bits of others: then this says "maybe" more
    /// often than it has to.)
    fn bit(&self, x: i32, y: i32) -> u128 {
        1 << ((y - self.top) * self.across + x - self.left).rem_euclid(128)
    }

    /// `false`: nobody of them stands at `p`.
    pub fn may_be_at(&self, p: Pos) -> bool {
        self.which & self.bit(i32::from(p.x).div_euclid(SIDE), i32::from(p.y).div_euclid(SIDE)) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::at;

    /// Many players come and go in little room: whoever is there is never overlooked.
    #[test]
    fn nobody_is_overlooked() {
        let mut rng = crate::rng::Rng::new(5);
        let mut crowd = Crowd::new((300, 290));
        let mut there: Vec<(Pos, u8)> = Vec::new();
        for round in 0..6000 {
            // (at first more and more, then fewer and fewer)
            if there.is_empty() || rng.below(100) < if round < 3000 { 55 } else { 40 } {
                let new = (at(rng.below(300) as i32, rng.below(290) as i32), rng.below(12) as u8);
                crowd.enter(new.0, new.1);
                there.push(new);
            } else {
                let (p, player) = there.swap_remove(rng.below(there.len() as u32) as usize);
                crowd.leave(p, player);
            }
            // (more squares than there are bits, too)
            let (center, radius) = (at(rng.below(300) as i32, rng.below(290) as i32), rng.below([12, 40, 200][round % 3]) as i32);
            let player = rng.below(12) as u8;
            let near = crowd.around(center, radius, |p| p != player);
            for t in there.iter().filter(|t| t.1 != player && t.0.distance(center) <= radius) {
                let near = near.expect("somebody is there");
                assert!(near.may_be_at(t.0) && near.from <= t.0.distance(center), "round {round}");
            }
        }
        there.drain(..).for_each(|(p, player)| crowd.leave(p, player));
        assert!(crowd.around(at(35, 20), 200, |_| true).is_none(), "all have gone");
    }
}

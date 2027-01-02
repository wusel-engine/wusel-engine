// SPDX-License-Identifier: GPL-3.0-or-later

//! Who has what where, written down once for all computer players that think in a tick: with many of them on a
//! very large map most of it is far away from any one of them or belongs to somebody else. Nothing of it is saved
//! or kept for the next tick, and whoever asks gets what going through everything would find.

use crate::entity::Id;
use crate::game::Game;
use crate::grid::Pos;
use std::borrow::Cow;

/// A unit on the land: where, whose, its weight and settler type.
pub(crate) type UnitThere = (Pos, u8, i32, u16);

/// Fields along a side of a piece of the map.
const PIECE: i32 = 32;

/// All units on the land, by pieces of the map: row by row, and who stands in the same piece in the order they came.
#[derive(Debug, Clone)]
pub(crate) struct UnitsThere {
    units: Vec<UnitThere>,
    /// Where the units of each piece begin, and the end.
    begins: Vec<usize>,
    /// Pieces across and down.
    size: (i32, i32),
}

/// Nobody, on a map of one piece: without any piece there would be no place to look at.
impl Default for UnitsThere {
    fn default() -> Self {
        Self::new(Vec::new(), (0, 0))
    }
}

impl UnitsThere {
    /// `size`: of the map.
    pub(super) fn new(mut units: Vec<UnitThere>, size: (i32, i32)) -> Self {
        let size = ((size.0 + PIECE - 1).max(PIECE) / PIECE, (size.1 + PIECE - 1).max(PIECE) / PIECE);
        let piece = |u: &UnitThere| {
            let (x, y) = Self::piece(size, u.0);
            (y * size.0 + x) as usize
        };
        units.sort_by_key(piece);
        let mut begins = vec![0usize; (size.0 * size.1) as usize + 1];
        units.iter().for_each(|u| begins[piece(u) + 1] += 1);
        for i in 1..begins.len() {
            begins[i] += begins[i - 1];
        }
        Self { units, begins, size }
    }

    fn piece(size: (i32, i32), at: Pos) -> (i32, i32) {
        (at.x.div_euclid(PIECE).clamp(0, size.0 - 1), at.y.div_euclid(PIECE).clamp(0, size.1 - 1))
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &UnitThere> {
        self.units.iter()
    }

    /// Everybody within `r` of a place, and some who are further away. (As far as anybody is across or down, so
    /// far away he is at least.)
    fn about(&self, at: Pos, r: i32) -> impl Iterator<Item = &UnitThere> {
        let (from, to) = (Self::piece(self.size, at.offset(-r, -r)), Self::piece(self.size, at.offset(r, r)));
        let rows = if self.units.is_empty() { 0..0 } else { from.1..to.1 + 1 };
        rows.flat_map(move |y| {
            let row = y * self.size.0;
            &self.units[self.begins[(row + from.0) as usize]..self.begins[(row + to.0) as usize + 1]]
        })
    }

    /// Everybody within `r` of a place.
    pub(super) fn near(&self, at: Pos, r: i32) -> impl Iterator<Item = &UnitThere> {
        self.about(at, r).filter(move |u| u.0.dist(at) <= r)
    }
}

impl Game {
    /// Everybody's towers, also those nobody is in, by owner and number.
    pub(super) fn ai_all_towers(&self) -> Vec<Vec<Id>> {
        let mut all: Vec<Vec<Id>> = Vec::new();
        for e in self.mil.towers.keys().filter_map(|&id| self.entities.get(id)).filter(|e| e.alive) {
            let owner = usize::from(e.owner);
            if all.len() <= owner {
                all.resize_with(owner + 1, Vec::new);
            }
            all[owner].push(e.id);
        }
        all
    }

    /// A player's towers, also those nobody is in, by number.
    pub(super) fn ai_towers(&self, player: u8) -> Cow<'_, [Id]> {
        match &self.ai.towers {
            Some(all) => Cow::Borrowed(all.get(usize::from(player)).map(Vec::as_slice).unwrap_or_default()),
            None => {
                let own = self.mil.towers.keys().filter(|id| self.entities.get(**id).is_some_and(|e| e.alive && e.owner == player));
                Cow::Owned(own.copied().collect())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rand16;

    /// Whoever asks for those around a place gets everybody who is there, also at the edge of the map and of a
    /// piece: otherwise a computer player would attack or stay at home because of soldiers it has overlooked.
    #[test]
    fn nobody_near_is_overlooked() {
        for (w, h) in [(20, 300), (256, 256), (321, 200)] {
            let mut rng = Rand16::new(7);
            let mut any = |n: i32| rng.modulo(n as u32) as i32;
            let units: Vec<UnitThere> = (0..600).map(|i| (Pos::new(any(w), any(h)), (i % 5) as u8, 1 + i % 7, i as u16)).collect();
            let there = UnitsThere::new(units.clone(), (w, h));
            assert_eq!(there.iter().count(), units.len());
            let corners = [Pos::new(0, 0), Pos::new(w - 1, 0), Pos::new(0, h - 1), Pos::new(w - 1, h - 1)];
            let places: Vec<Pos> = (0..100).map(|_| Pos::new(any(w), any(h))).chain(corners).collect();
            for at in places {
                for r in [0, 1, 31, 32, 50, 400] {
                    let mut found: Vec<u16> = there.near(at, r).map(|u| u.3).collect();
                    found.sort_unstable();
                    let all: Vec<u16> = units.iter().filter(|u| u.0.dist(at) <= r).map(|u| u.3).collect();
                    assert_eq!(found, all, "{r} around {at:?} of {w}x{h}");
                }
            }
        }
        assert_eq!(UnitsThere::new(Vec::new(), (256, 256)).near(Pos::new(9, 9), 50).count(), 0);
        assert_eq!(UnitsThere::default().near(Pos::new(9, 9), 50).count(), 0);
    }
    /// The list of a player's squares keeps up with the land: otherwise it would build on land it has lost, and
    /// never on what it has won.
    #[test]
    fn the_list_of_squares_keeps_up() {
        use crate::ai::{ResMap, SqStat};
        let of = |owners: &[(u8, u16)]| SqStat { owners: owners.to_vec(), ..SqStat::default() };
        let sq = vec![of(&[(0, 256)]), of(&[(0, 200), (2, 56)]), of(&[(2, 256)]), of(&[(2, 1), (7, 255)])];
        let mut res = ResMap { w: 2, h: 2, sq, ..ResMap::default() };
        let scan = |res: &ResMap, p: u8| -> Vec<(i32, i32)> { (0..4).map(|i| (i % 2, i / 2)).filter(|q| res.get(q.0, q.1).unwrap().owned_by(p) > 0).collect() };
        assert_eq!(res.owned(2u8), [(1, 0), (0, 1), (1, 1)]);
        for (at, now) in [(3, of(&[(7, 256)])), (0, of(&[(9, 256)])), (1, of(&[(0, 200), (2, 56)])), (2, of(&[(0, 256)]))] {
            res.set(at, now);
            for p in 0..12u8 {
                assert_eq!(res.owned(p), scan(&res, p), "player {p} after square {at}");
            }
        }
        assert!(ResMap::default().owned(1u8).is_empty());
    }
}

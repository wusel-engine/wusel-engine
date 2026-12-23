// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Bowmen in front, and the others behind them until somebody comes close (`FormationTrait`).

use super::field::{Field, Group, Post, center_of, fights, is_bowman};
use serde::{Deserialize, Serialize};
use wusel_s3::geo::{Pos, at};
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;

/// Against more bowmen than this, in percent of the enemies' strength, it does not help to wait.
const BOWS: i64 = 34;
/// The others wait so far behind the bowmen.
const PARK: i32 = 8;
/// Bowmen go back when an enemy is so close, to so far behind the others, and only once in so
/// many milliseconds.
const TOO_CLOSE: i32 = 6;
const BEHIND: i32 = 4;
const PAUSE: u32 = 4_000;
/// Then the others go in anyway.
const PATIENCE: u32 = 30_000;
/// The enemies have moved.
const MOVED: i32 = 3;
const CLOSE: i32 = 4;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Formation {
    since: u32,
    /// The others still wait.
    waits: bool,
    /// Where the enemies were when everybody was sent to their place, and where they came from.
    enemy: Option<Pos>,
    from: Pos,
    /// Where the bowmen went when somebody came close, and until when they stay there.
    back: Option<(Pos, u32)>,
}

/// The place so far from the enemy on the way back.
fn towards(enemy: Pos, from: Pos, distance: i32) -> Pos {
    let ((x, y), (fx, fy)) = (enemy.xy(), from.xy());
    let away = from.distance(enemy).max(1);
    at(x + (fx - x) * distance / away, y + (fy - y) * distance / away)
}

impl Formation {
    /// `None`: they had better all go at once.
    pub fn new(f: &Field, group: &Group, members: &[&Movable]) -> Option<Self> {
        let bowmen = members.iter().filter(|m| is_bowman(m)).count();
        let from = center_of(members);
        let is_useful = bowmen > 0
            && bowmen < members.len()
            && group.is_armed()
            && group.bows * 100 <= group.strength * BOWS
            && from.distance(group.center) >= f.bow_range();
        is_useful.then(|| Self { since: f.s.v.now(), waits: true, enemy: None, from, back: None })
    }

    /// False: whoever is left goes for the enemies as usual.
    pub(super) fn follow(&mut self, f: &Field, post: &mut Post, group: &Group, members: &[&Movable]) -> bool {
        let now = f.s.v.now();
        let (bowmen, others): (Vec<&Movable>, Vec<&Movable>) = members.iter().copied().partition(|m| is_bowman(m));
        if bowmen.is_empty() || others.is_empty() {
            return false;
        }
        let comes_close = |enemy: &&Movable| {
            !is_bowman(enemy) && bowmen.iter().any(|b| b.pos.distance(enemy.pos) <= TOO_CLOSE)
        };
        let enemies = || f.groups.iter().filter(|g| g.is_armed()).flat_map(|g| g.members.iter().copied());
        let is_close = enemies().any(|e| e.kind.is_soldier() && comes_close(&e));
        if self.waits && !is_close && !others.iter().any(|m| fights(m)) && now < self.since + PATIENCE {
            if self.enemy.is_none_or(|p| p.distance(group.center) > MOVED) {
                self.enemy = Some(group.center);
            }
            let enemy = self.enemy.unwrap_or(group.center);
            let line = f.bow_range() - 2;
            post.send_all(f, &bowmen, towards(enemy, self.from, line), Mode::Stand, CLOSE);
            post.send_all(f, &others, towards(enemy, self.from, line + PARK), Mode::Walk, CLOSE);
            return true;
        }
        self.waits = false;
        post.send_all(f, &others, group.center, Mode::Attack, CLOSE);
        if is_close && self.back.is_none_or(|b| now >= b.1) {
            let line = center_of(&others);
            let from = if line.distance(group.center) > 0 { line } else { self.from };
            let behind = towards(group.center, from, line.distance(group.center) + BEHIND);
            self.back = Some((behind, now + PAUSE));
        }
        match self.back.filter(|b| now < b.1) {
            Some((behind, _)) => post.send_all(f, &bowmen, behind, Mode::Walk, CLOSE),
            None => post.send_all(f, &bowmen, group.center, Mode::Attack, f.bow_range() - 2),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_is_between_both() {
        let (enemy, from) = (at(100, 100), at(60, 100));
        assert_eq!(towards(enemy, from, 13), at(87, 100));
        assert_eq!(towards(enemy, from, 21), at(79, 100));
        assert_eq!(towards(enemy, enemy, 5), enemy);
    }
}

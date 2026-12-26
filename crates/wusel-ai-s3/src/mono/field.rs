// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Who is where, how strong they are, and how soldiers get their orders (`AiPlayer.Military`,
//! `AiPlayer.Allies`).
//!
//! Strength is health times damage in a second, times how strong soldiers are where they fight.
//! A new swordsman at home counts about 1000.

use crate::jsettlers::Scene;
use crate::jsettlers::pioneers::is_idle;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wusel_s3::arena::MovableId;
use wusel_s3::building::{Building, Part};
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, at};
use wusel_s3::ground::Ground;
use wusel_s3::kinds::{Arm, MovableKind, People, SoldierClass};
use wusel_s3::magic::Influence;
use wusel_s3::movable::soldier::Duty;
use wusel_s3::movable::units::{Mode, Unit};
use wusel_s3::movable::{Job, Movable};
use wusel_s3::numbers::Numbers;

/// Enemies so close to each other are a group.
const GROUP: i32 = 6;
/// Whoever is so close to a way comes to it, and whoever is so close to a goal defends it.
pub(super) const CLEARANCE: i32 = 15;
pub(super) const DEFENDERS: i32 = 30;
/// Who cannot move counts so much, in percent.
const FROZEN: i64 = 25;

/// Enemies who stand together.
pub struct Group<'a> {
    pub members: Vec<&'a Movable>,
    /// Where the one in the middle is.
    pub center: Pos,
    /// Of its soldiers, and of the bowmen among them.
    pub strength: i64,
    pub bows: i64,
    /// Somebody of them is on the player's own land.
    pub invades: bool,
}

impl Group<'_> {
    pub fn is_armed(&self) -> bool {
        self.strength > 0
    }
}

/// A finished tower of an enemy the player knows.
pub struct Fort<'a> {
    pub b: &'a Building,
    /// Those who fight at the door, and those who shoot from the top.
    pub infantry: i64,
    pub bows: i64,
    /// How many of the first there are.
    pub swords: i64,
}

/// The war at one moment.
pub struct Field<'a> {
    pub s: Scene<'a>,
    pub groups: Vec<Group<'a>>,
    pub forts: Vec<Fort<'a>>,
    /// The own finished towers.
    pub towers: Vec<&'a Building>,
    /// The own soldiers who take orders, and those of them who have nothing to do, with priests
    /// and thieves.
    pub soldiers: Vec<&'a Movable>,
    pub idle: BTreeSet<MovableId>,
    /// How strong the own soldiers are abroad and at home, in thousandths.
    own: [i64; 2],
}

pub fn unit(m: &Movable) -> Option<&Unit> {
    match &m.job {
        Job::Unit(u) => Some(u),
        _ => None,
    }
}

pub fn is_bowman(m: &Movable) -> bool {
    m.kind.shoots()
}

pub fn is_infantry(m: &Movable) -> bool {
    m.kind.soldier_class() == Some(SoldierClass::Infantry)
}

pub fn fights(m: &Movable) -> bool {
    unit(m).is_some_and(|u| u.soldier.enemy.is_some())
}

/// Health times damage in a second, by the numbers of the match. Armour is as good as health.
pub fn worth(numbers: &Numbers, kind: MovableKind, health: i32) -> i64 {
    let person = numbers.person(kind);
    let endures = i64::from(health) * 100 / i64::from((100 - person.armour).max(1));
    endures * i64::from(person.damage) / i64::from(person.attack_time.max(1))
}

/// The place of the one who is closest to the middle of all.
pub fn center_of(members: &[&Movable]) -> Pos {
    let count = members.len().max(1) as i32;
    let sum = members.iter().map(|m| m.pos.xy()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    let middle = at(sum.0 / count, sum.1 / count);
    members.iter().map(|m| m.pos).min_by_key(|p| (p.distance(middle), *p)).unwrap_or(middle)
}

/// Every third place on the straight way.
fn way(from: Pos, to: Pos) -> impl Iterator<Item = Pos> {
    let ((x, y), (tx, ty)) = (from.xy(), to.xy());
    let steps = (from.distance(to) / 3).max(1);
    (0..=steps).map(move |i| at(x + (tx - x) * i / steps, y + (ty - y) * i / steps))
}

impl<'a> Field<'a> {
    pub fn new(s: Scene<'a>) -> Self {
        let (v, r) = (s.v, s.v.reader());
        let me = v.me();
        let own = [false, true].map(|home| i64::from(r.combat_strength(me, home)));
        let is_free = |m: &&Movable| {
            m.player == me && m.kind.is_soldier() && m.visible && unit(m).is_some_and(|u| u.soldier.duty == Duty::Free)
        };
        // priests and thieves get orders in the same way
        let own_units = v.state().movables.iter().filter(|m| {
            let is_other = matches!(m.kind, MovableKind::Mage | MovableKind::Thief);
            is_other && m.player == me && is_idle(m) && unit(m).is_some_and(|u| u.mage.spell.is_none())
        });
        let mut field = Self {
            s,
            groups: Vec::new(),
            forts: Vec::new(),
            towers: s.census.buildings.iter().copied().filter(|b| b.kind.is_military() && b.is_finished()).collect(),
            soldiers: v.state().movables.iter().filter(is_free).collect(),
            idle: r.idle_soldiers(me).chain(own_units).map(|m| m.id).collect(),
            own,
        };
        let is_enemy = |m: &&Movable| !r.same_team(m.player, me) && r.is_target(m) && v.sees(m.pos);
        let enemies: Vec<&Movable> = v.state().movables.iter().filter(is_enemy).collect();
        field.groups = field.group(&enemies);
        let forts = v.enemy_buildings().filter(|b| b.kind.is_military() && b.is_finished());
        field.forts = forts.map(|b| field.fort(b)).collect();
        field
    }

    fn group(&self, enemies: &[&'a Movable]) -> Vec<Group<'a>> {
        let square = |p: Pos| (i32::from(p.x) / GROUP, i32::from(p.y) / GROUP);
        let mut squares: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for (i, m) in enemies.iter().enumerate() {
            squares.entry(square(m.pos)).or_default().push(i);
        }
        let mut is_taken = vec![false; enemies.len()];
        let mut groups = Vec::new();
        for first in 0..enemies.len() {
            if is_taken[first] {
                continue;
            }
            is_taken[first] = true;
            let (mut members, mut open) = (Vec::new(), vec![first]);
            while let Some(i) = open.pop() {
                let p = enemies[i].pos;
                members.push(enemies[i]);
                let (x, y) = square(p);
                for near in (y - 1..=y + 1).flat_map(|y| (x - 1..=x + 1).map(move |x| (x, y))) {
                    for &other in squares.get(&near).into_iter().flatten() {
                        if !is_taken[other] && enemies[other].pos.distance(p) <= GROUP {
                            is_taken[other] = true;
                            open.push(other);
                        }
                    }
                }
            }
            members.sort_unstable_by_key(|m| m.id);
            let of = |fits: fn(&Movable) -> bool| -> i64 {
                members.iter().filter(|m| fits(m)).map(|m| self.strength(m, m.pos)).sum()
            };
            let (strength, bows) = (of(|_| true), of(is_bowman));
            let invades = members.iter().any(|m| self.is_home(m.pos));
            groups.push(Group { center: center_of(&members), members, strength, bows, invades });
        }
        groups
    }

    /// Whoever dies is replaced: the first weapons have become soldiers. A barrack alone makes none.
    pub fn has_recruits(&self) -> bool {
        self.s.v.own().statistics.soldiers > 0
    }

    pub fn is_home(&self, p: Pos) -> bool {
        self.s.v.reader().owner(p) == Some(self.s.v.me())
    }

    /// How strong the soldiers of a player are at a place, in thousandths.
    fn morale(&self, player: u8, p: Pos) -> i64 {
        let v = self.s.v;
        let at_home = v.reader().owner(p) == Some(player);
        if player != v.me() && v.sees_all() {
            return i64::from(v.reader().combat_strength(player, at_home));
        }
        // nobody tells how much gold others have
        self.own[usize::from(at_home)]
    }

    /// Of a soldier with so much health. In a fight of many against many twice as many are worth
    /// four times as much, but those who hit twice as hard only twice. So the root of what each of
    /// them can do is what can be added up.
    fn might(&self, kind: MovableKind, health: i32, morale: i64) -> i64 {
        let of = |kind: MovableKind, health: i32| worth(self.s.v.numbers(), kind, health);
        // as big as for a new swordsman at home, for whom it changes nothing
        let usual = MovableKind::soldier(Arm::Swordsman, 0);
        let unit = of(usual, self.s.v.numbers().health(People::Roman, usual));
        (of(kind, health) * morale / 1000 * unit).max(0).isqrt()
    }

    /// How strong somebody is at a place; 0: no soldier.
    pub fn strength(&self, m: &Movable, p: Pos) -> i64 {
        let v = self.s.v;
        let is_known = v.sees_all() || v.reader().same_team(m.player, v.me());
        let health = if is_known { m.health } else { v.state().full_health(m.player, m.kind) };
        let might = if m.kind.is_soldier() { self.might(m.kind, health, self.morale(m.player, p)) } else { 0 };
        let is_frozen = m.influences.has(Influence::Frozen, v.now());
        if is_frozen { might * FROZEN / 100 } else { might }
    }

    /// Of a new soldier of a kind abroad.
    pub fn new_soldier(&self, kind: MovableKind) -> i64 {
        self.might(kind, self.s.v.state().full_health(self.s.v.me(), kind), self.own[0])
    }

    pub fn sum(&self, members: &[&Movable], p: Pos) -> i64 {
        members.iter().map(|m| self.strength(m, p)).sum()
    }

    /// Who cannot see everything takes a tower to be full of new soldiers.
    fn fort(&self, b: &'a Building) -> Fort<'a> {
        let (v, mut fort) = (self.s.v, Fort { b, infantry: 0, bows: 0, swords: 0 });
        let mut add = |kind: MovableKind, strength: i64| {
            let is_bow = kind.shoots();
            *(if is_bow { &mut fort.bows } else { &mut fort.infantry }) += strength;
            fort.swords += i64::from(!is_bow);
        };
        if v.sees_all() {
            if let Part::Tower(tower) = &b.part {
                let inside = tower.soldiers().filter_map(|id| v.state().movables.get(id));
                inside.for_each(|m| add(m.kind, self.strength(m, b.door())));
            }
            return fort;
        }
        for place in v.numbers().garrison(b.people, b.kind) {
            let arm = if place.class == SoldierClass::Bowman { Arm::Bowman } else { Arm::Swordsman };
            let kind = MovableKind::soldier(arm, 0);
            add(kind, self.might(kind, v.state().full_health(b.player, kind), self.morale(b.player, b.door())));
        }
        fort
    }

    /// How far bowmen shoot from a tower.
    pub fn tower_range(&self) -> i32 {
        self.s.v.numbers().person(MovableKind::soldier(Arm::Bowman, 0)).range_tower
    }

    pub fn bow_range(&self) -> i32 {
        self.s.v.numbers().person(MovableKind::soldier(Arm::Bowman, 0)).range
    }

    /// Bowmen in towers who can shoot at a place.
    pub fn fire(&self, p: Pos) -> i64 {
        self.forts.iter().filter(|f| f.b.pos.distance(p) <= self.tower_range()).map(|f| f.bows).sum()
    }

    /// Everybody who will fight against those who go from one place to another. `fort`: the tower
    /// they go to, whose own people do not count.
    pub fn opposition(&self, from: Pos, to: Pos, fort: Option<&Fort>) -> i64 {
        let way: Vec<Pos> = way(from, to).collect();
        let near = |p: Pos, distance: i32| way.iter().any(|w| w.distance(p) <= distance);
        let is_other = |f: &&Fort| fort.is_none_or(|fort| fort.b.id != f.b.id);
        let groups = self.groups.iter().filter(|g| g.is_armed());
        let groups = groups.filter(|g| g.center.distance(to) <= DEFENDERS || near(g.center, CLEARANCE));
        let range = self.tower_range();
        let forts = self.forts.iter().filter(is_other).filter(|f| f.bows > 0 && near(f.b.pos, range));
        groups.map(|g| g.strength).sum::<i64>() + forts.map(|f| f.bows).sum::<i64>()
    }

    /// An armed enemy other than those at the goal is close to the way.
    pub fn is_way_free(&self, from: Pos, to: Pos) -> bool {
        let mut groups = self.groups.iter().filter(|g| g.is_armed() && g.center.distance(to) > DEFENDERS);
        let way: Vec<Pos> = way(from, to).collect();
        !groups.any(|g| way.iter().any(|w| w.distance(g.center) <= CLEARANCE))
    }

    /// Steps to the nearest own tower.
    pub fn to_tower(&self, p: Pos) -> i32 {
        self.towers.iter().map(|b| b.pos.distance(p)).min().unwrap_or(i32::MAX)
    }

    /// The door of the nearest own tower that is not closer to the enemy.
    pub fn refuge(&self, from: Pos, enemy: Pos) -> Pos {
        let doors = || self.towers.iter().map(|b| b.door());
        let away = doors().filter(|door| door.distance(enemy) >= from.distance(enemy));
        let nearest = away.min_by_key(|door| (door.distance(from), *door));
        nearest.or_else(|| doors().max_by_key(|door| (door.distance(enemy), *door))).unwrap_or(self.s.census.center)
    }

    pub fn can_go(&self, from: Pos, to: Pos) -> bool {
        self.s.v.land().connected(from, to, false)
    }

    /// The nearest of `free` who are strong enough against those they will meet there, at least
    /// `fewest`. `ratio`: so much stronger, in percent. `opposition` is asked where they come from.
    pub fn muster(
        &self,
        free: &[&'a Movable],
        to: Pos,
        ratio: u32,
        fewest: usize,
        opposition: impl Fn(Pos) -> i64,
    ) -> Option<Vec<&'a Movable>> {
        const ROUNDS: usize = 3;
        let mut near: Vec<&Movable> = free.iter().copied().filter(|m| self.can_go(m.pos, to)).collect();
        near.sort_unstable_by_key(|m| (m.pos.distance(to), m.id));
        let mut from = near.first()?.pos;
        for _ in 0..ROUNDS {
            let need = opposition(from) * i64::from(ratio) / 100;
            let mut strength = 0;
            let is_enough = |m: &&Movable| {
                strength += self.strength(m, to);
                strength >= need
            };
            let count = (near.iter().position(is_enough)? + 1).max(fewest);
            let chosen = near.get(..count)?;
            let middle = center_of(chosen);
            if middle.distance(from) <= CLEARANCE {
                return Some(chosen.to_vec());
            }
            from = middle;
        }
        None
    }
}

/// Removes some from a list.
pub fn without<'a>(free: &mut Vec<&'a Movable>, taken: &[&Movable]) {
    let ids: BTreeSet<MovableId> = taken.iter().map(|m| m.id).collect();
    free.retain(|m| !ids.contains(&m.id));
}

/// An order somebody got.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Note {
    to: Pos,
    mode: Mode,
    at: u32,
}

/// Brings orders to soldiers: each only once, together with others who go to the same place. In a
/// network orders take some time to arrive.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Post {
    notes: BTreeMap<MovableId, Note>,
    #[serde(skip)]
    letters: Vec<(Pos, Mode, Vec<MovableId>)>,
}

/// The same place as before.
const SAME: i32 = 3;
/// Whoever stands around somewhere else is told again after this time.
const AGAIN: u32 = 10_000;

impl Post {
    /// The notes about those who are gone.
    pub fn forget(&mut self, f: &Field) {
        self.notes.retain(|id, _| f.s.v.state().movables.get(*id).is_some_and(|m| m.player == f.s.v.me()));
    }

    /// Sends somebody to a place, unless they are closer to it than `close`, on the way, or in a
    /// fight they need not leave.
    pub fn send(&mut self, f: &Field, m: &Movable, to: Pos, mode: Mode, close: i32) {
        let now = f.s.v.now();
        if (m.pos.distance(to) <= close && mode != Mode::Stand) || (mode != Mode::Walk && fights(m)) {
            return;
        }
        if let Some(note) = self.notes.get(&m.id)
            && note.mode == mode
            && note.to.distance(to) <= SAME
            && (now < note.at + AGAIN || !f.idle.contains(&m.id) || mode == Mode::Stand)
        {
            return;
        }
        self.notes.insert(m.id, Note { to, mode, at: now });
        match self.letters.iter_mut().find(|l| l.0 == to && l.1 == mode) {
            Some(letter) => letter.2.push(m.id),
            None => self.letters.push((to, mode, vec![m.id])),
        }
    }

    pub fn send_all(&mut self, f: &Field, members: &[&Movable], to: Pos, mode: Mode, close: i32) {
        members.iter().for_each(|m| self.send(f, m, to, mode, close));
    }

    /// Everything that was written since the last time.
    pub fn deliver(&mut self, commands: &mut Vec<Command>) {
        for (to, mode, movables) in self.letters.drain(..) {
            commands.push(match mode {
                Mode::Attack => Command::Move { movables, to },
                _ => Command::MoveAs { movables, to, mode },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_goes_from_one_end_to_the_other() {
        let way: Vec<Pos> = way(at(10, 10), at(40, 25)).collect();
        assert_eq!((way.first(), way.last()), (Some(&at(10, 10)), Some(&at(40, 25))));
        assert!(way.windows(2).all(|w| w[0].distance(w[1]) <= 4), "{way:?}");
    }
}

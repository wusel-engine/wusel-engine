// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Where soldiers wait who have nothing to do (`GuardByThreatTrait`, `RotatingTowersTrait`,
//! `EveryOtherTowerTrait`, `FrontTowersTrait`).

use super::Mind;
use super::characters::Habit;
use super::field::Field;
use super::strikes::THREAT;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_ai::chance::Chance;
use wusel_s3::arena::MovableId;
use wusel_s3::geo::Pos;
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;

/// Whoever is so close to a post guards it.
const CLOSE: i32 = 10;
/// Farther away they walk without looking for a fight.
const FAR: i32 = 40;
/// Of the towers of [`Habit::RotatingTowers`], in percent, and for how long.
const TOWERS: usize = 30;
const TURN: u32 = 60_000;
/// The other guards look at the towers again after this time.
const LOOK: u32 = 10_000;
/// A tower so much farther away than the nearest one, in percent, is still a neighbour.
const NEIGHBOUR: i32 = 150;
/// So much farther from the enemy than the closest tower, in percent, is still the front.
const FRONT: i32 = 115;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Guards {
    posts: BTreeMap<MovableId, Pos>,
    /// The towers that are guarded now, and until when.
    towers: Vec<Pos>,
    until: u32,
}

impl Mind {
    pub(super) fn guard(&mut self, f: &Field, free: &[&Movable]) {
        let posts = self.posts(f);
        let free: Vec<&Movable> = free.iter().copied().filter(|m| f.idle.contains(&m.id)).collect();
        let mut old = std::mem::take(&mut self.guards.posts);
        if posts.is_empty() {
            for m in free {
                self.post.send(f, m, f.refuge(m.pos, m.pos), mode(m, m.pos), CLOSE);
            }
            return;
        }
        // so many for each, by its weight
        let sum: i64 = posts.iter().map(|p| p.1).sum::<i64>().max(1);
        let count = free.len() as i64;
        let mut open: Vec<(Pos, i64)> = posts.iter().map(|&(p, weight)| (p, (count * weight).div_euclid(sum) + 1)).collect();
        let mut new = Vec::new();
        for m in free {
            let post = old.remove(&m.id).and_then(|post| open.iter_mut().find(|o| o.0 == post && o.1 > 0));
            match post {
                Some(post) => {
                    post.1 -= 1;
                    self.guards.posts.insert(m.id, post.0);
                }
                None => new.push(m),
            }
        }
        for m in new {
            let can_go = |o: &&mut (Pos, i64)| o.1 > 0 && f.can_go(m.pos, o.0);
            let nearest = open.iter_mut().filter(can_go).min_by_key(|o| (o.0.distance(m.pos), o.0));
            if let Some(post) = nearest {
                post.1 -= 1;
                self.guards.posts.insert(m.id, post.0);
            }
        }
        for m in &f.soldiers {
            if let Some(&post) = self.guards.posts.get(&m.id) {
                self.post.send(f, m, post, mode(m, post), CLOSE);
            }
        }
    }

    /// Places to guard and how important each is. None: everybody goes to the nearest tower.
    fn posts(&mut self, f: &Field) -> Vec<(Pos, i64)> {
        let doors: Vec<Pos> = f.towers.iter().map(|b| b.door()).collect();
        let threats = || f.groups.iter().filter(|g| g.is_armed() && f.to_tower(g.center) <= THREAT);
        if self.has(Habit::GuardByThreat) && threats().next().is_some() {
            let weight = |p: Pos| threats().map(|g| g.strength * 100 / i64::from(1 + g.center.distance(p))).sum::<i64>();
            let mut posts: Vec<(Pos, i64)> = doors.iter().map(|&p| (p, weight(p))).collect();
            posts.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            posts.truncate(4);
            return posts;
        }
        let now = f.s.v.now();
        if now >= self.guards.until || !self.guards.towers.iter().all(|p| doors.contains(p)) {
            let (towers, time) = self.choose_towers(f, &doors);
            self.guards.towers = towers;
            self.guards.until = now + time;
        }
        self.guards.towers.iter().map(|&p| (p, 1)).collect()
    }

    fn choose_towers(&mut self, f: &Field, doors: &[Pos]) -> (Vec<Pos>, u32) {
        let enemies: Vec<Pos> = f.forts.iter().map(|fort| fort.b.pos).collect();
        let to_enemy = |p: Pos| enemies.iter().map(|e| e.distance(p)).min().unwrap_or(0);
        let mut front = doors.to_vec();
        if super::tried(256) {
            let nearest = doors.iter().map(|&p| to_enemy(p)).min().unwrap_or(0);
            front.retain(|&p| to_enemy(p) <= (nearest * 3 / 2).max(nearest + 25));
        }
        let doors = &front[..];
        if self.has(Habit::RotatingTowers) {
            let mut chance = Chance(self.chance);
            let mut towers = doors.to_vec();
            chance.shuffle(&mut towers);
            self.chance = chance.0;
            towers.truncate((doors.len() * TOWERS).div_ceil(100));
            return (towers, TURN);
        }
        let mut towers = Vec::new();
        if self.has(Habit::EveryOtherTower) {
            let mut sorted = doors.to_vec();
            sorted.sort_unstable_by_key(|&p| (to_enemy(p), p));
            for p in sorted {
                let others = doors.iter().filter(|&&q| q != p).map(|q| q.distance(p));
                let near = others.min().unwrap_or(0) * NEIGHBOUR / 100;
                if towers.iter().all(|q: &Pos| q.distance(p) > near) {
                    towers.push(p);
                }
            }
        } else if self.has(Habit::FrontTowers) || (super::tried(256) && !enemies.is_empty()) {
            for enemy in &enemies {
                let closest = doors.iter().map(|p| p.distance(*enemy)).min().unwrap_or(0);
                let front = doors.iter().filter(|p| p.distance(*enemy) * 100 <= closest * FRONT);
                towers.extend(front.copied());
            }
            towers.sort_unstable();
            towers.dedup();
            // only those who face an enemy that is close
            let near = towers.iter().map(|&p| to_enemy(p)).min().unwrap_or(0);
            towers.retain(|&p| to_enemy(p) <= 2 * near);
        }
        (towers, LOOK)
    }
}

fn mode(m: &Movable, to: Pos) -> Mode {
    if m.pos.distance(to) > FAR { Mode::Walk } else { Mode::Attack }
}

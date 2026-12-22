// Copyright (c) 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Soldiers who have nothing to do wait where enemies may come (`RegroupArmyModule`).

use super::army::Troops;
use super::{Mind, Scene};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_s3::arena::MovableId;
use wusel_s3::building::tower;
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground;
use wusel_s3::movable::units::Mode;
use wusel_s3::movable::{Job, Movable};

/// An enemy farther away is no threat.
const THREAT: i32 = tower::RADIUS * 4;
/// So many for everyone who threatens a place.
const OVERCOMMIT: i32 = 3;

/// Whoever was sent has so much time to get there.
const PATIENCE: u32 = 60_000;

/// The place a soldier guards, and when it was sent there the last time.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Guard {
    post: Pos,
    sent: Option<u32>,
}

pub type Guards = BTreeMap<MovableId, Guard>;

impl Mind {
    pub(super) fn regroup(&mut self, s: &Scene, troops: &Troops, commands: &mut Vec<Command>) {
        let mut posts = posts(s);
        // the most threatened first
        posts.sort_by_key(|&(p, threat)| (-threat, p.y, p.x));
        self.guards.retain(|id, guard| {
            posts.iter().any(|p| p.0 == guard.post) && troops.free.iter().any(|m| m.id == *id)
        });
        let is_new = |m: &&&Movable| !self.guards.contains_key(&m.id);
        let mut free: Vec<&Movable> = troops.free.iter().filter(is_new).copied().collect();
        for &(post, threat) in &posts {
            // the threat is in hundredths
            let wanted = (threat * OVERCOMMIT + 99) as usize / 100;
            let members: Vec<MovableId> = self.guards.iter().filter(|g| g.1.post == post).map(|g| *g.0).collect();
            for id in members.iter().skip(wanted) {
                self.guards.remove(id);
                free.extend(troops.free.iter().find(|m| m.id == *id).copied());
            }
            // the original takes those who are farthest away
            free.sort_by_key(|m| (m.pos.distance(post), m.id));
            if self.fixes.nearest_first {
                free.reverse();
            }
            for _ in members.len()..wanted {
                let Some(m) = free.pop() else { break };
                self.guards.insert(m.id, Guard { post, sent: None });
            }
        }
        self.send_guards(s, troops, &posts, commands);
    }

    fn send_guards(&mut self, s: &Scene, troops: &Troops, posts: &[(Pos, i32)], commands: &mut Vec<Command>) {
        for &(post, _) in posts {
            let (mut far, mut near) = (Vec::new(), Vec::new());
            for m in &troops.free {
                let Some(guard) = self.guards.get_mut(&m.id).filter(|g| g.post == post) else { continue };
                let distance = m.pos.distance(post);
                let is_on_the_way = guard.sent.is_some_and(|sent| s.v.now() < sent + PATIENCE);
                let is_near = distance < tower::RADIUS;
                // the last steps with open eyes
                let is_arriving = is_near && matches!(&m.job, Job::Unit(u) if u.soldier.enemy.is_some());
                if distance <= tower::RADIUS / 2
                    || is_on_the_way
                    || is_arriving
                    || !s.v.land().connected(m.pos, post, false)
                {
                    continue;
                }
                guard.sent = Some(s.v.now());
                if is_near { near.push(m.id) } else { far.push(m.id) }
            }
            for (movables, mode) in [(far, Mode::Walk), (near, Mode::Attack)] {
                if !movables.is_empty() {
                    commands.push(Command::MoveAs { movables, to: post, mode });
                }
            }
        }
    }
}

/// Places to guard, and how much they are threatened in hundredths: the towers and what is far
/// from all of them, but nothing close to the towers of an enemy.
fn posts(s: &Scene) -> Vec<(Pos, i32)> {
    let own = &s.census.buildings;
    let mut posts: Vec<Pos> = own.iter().filter(|b| b.kind.is_military()).map(|b| b.door()).collect();
    for b in own {
        if posts.iter().all(|p| p.distance(b.pos) >= tower::RADIUS) {
            posts.push(b.door());
        }
    }
    let towers = s.v.enemy_buildings().filter(|b| b.kind.is_military());
    let towers: Vec<Pos> = towers.map(|b| b.pos).collect();
    posts.retain(|p| towers.iter().all(|t| t.distance(*p) > 2 * tower::RADIUS));
    let enemies: Vec<Pos> = s.v.enemy_soldiers().map(|m| m.pos).collect();
    let threat = |p: Pos| -> i32 {
        let near = enemies.iter().map(|e| e.distance(p)).filter(|&d| d < THREAT);
        100 + near.map(|d| 100 - 100 * d / THREAT).sum::<i32>()
    };
    posts.into_iter().map(|p| (p, threat(p))).collect()
}

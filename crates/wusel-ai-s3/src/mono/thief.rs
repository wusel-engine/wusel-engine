// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Thieves fetch what lies at the edge of enemy land (`ThiefTrait`).

use super::Mind;
use super::characters::Habit;
use super::field::{Field, unit};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wusel_s3::arena::MovableId;
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::BuildingKind::Tower;
use wusel_s3::kinds::{Good, MovableKind};
use wusel_s3::movable::Movable;
use wusel_s3::movable::units::Mode;

const THIEVES: usize = 2;
/// Not farther from the own land, and with no soldier so close to it.
const REACH: i32 = 30;
const SOLDIERS: i32 = 12;
const PAUSE: u32 = 3_000;
/// What was guarded is tried again after this time.
const AGAIN: u32 = 60_000;
/// Those who were lost are replaced after this time.
const REPLACE: u32 = 90_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Thieves {
    /// Where each of them was sent, and when.
    sent: BTreeMap<MovableId, (Pos, u32)>,
    spared: Vec<(Pos, u32)>,
    next: u32,
    next_train: u32,
}

impl Thieves {
    /// Those who steal, and do not look for unknown land.
    pub(super) fn busy(&self) -> BTreeSet<MovableId> {
        self.sent.keys().copied().collect()
    }
}

/// The lower the better.
fn rank(good: Good) -> u8 {
    use Good::*;
    match good {
        Gold | Gems | Sword | Spear | Bow | GoldOre | IronOre | Iron | Coal => 0,
        Hammer | Axe | Pick | Saw | Blade | Scythe | FishingRod => 1,
        Bread | Fish | Meat => 2,
        _ => 3,
    }
}

impl Mind {
    pub(super) fn command_thieves(&mut self, f: &Field, commands: &mut Vec<Command>) {
        let (v, now) = (f.s.v, f.s.v.now());
        if !self.has(Habit::Thieves) || now < self.thieves.next || v.reader().peace() {
            return;
        }
        self.thieves.next = now + PAUSE;
        self.thieves.spared.retain(|s| s.1 > now);
        let is_thief = |m: &&Movable| m.player == v.me() && m.kind == MovableKind::Thief && m.visible;
        let thieves: Vec<&Movable> = v.state().movables.iter().filter(is_thief).collect();
        self.thieves.sent.retain(|id, _| thieves.iter().any(|m| m.id == *id));
        let is_guarded = |p: Pos| {
            let soldiers = f.groups.iter().filter(|g| g.is_armed()).flat_map(|g| &g.members);
            soldiers.into_iter().any(|m| m.kind.is_soldier() && m.pos.distance(p) <= SOLDIERS)
        };
        let mut free: Vec<&Movable> = Vec::new();
        for m in thieves.iter().copied() {
            let is_idle = f.idle.contains(&m.id);
            if m.carries.is_some() {
                self.thieves.sent.remove(&m.id);
                if is_idle && !f.is_home(m.pos) {
                    self.post.send(f, m, f.refuge(m.pos, m.pos), Mode::Walk, 0);
                }
                continue;
            }
            match self.thieves.sent.get(&m.id).copied() {
                Some((at, _)) if is_guarded(m.pos) || is_guarded(at) => {
                    self.thieves.sent.remove(&m.id);
                    self.thieves.spared.push((at, now + AGAIN));
                    self.post.send(f, m, f.refuge(m.pos, at), Mode::Walk, 0);
                }
                Some((_, since)) if !is_idle || now < since + PAUSE => {}
                Some(_) => {
                    self.thieves.sent.remove(&m.id);
                    free.push(m);
                }
                // whoever looks for unknown land can do that later
                None if unit(m).is_some_and(|u| u.work.now.is_none()) => free.push(m),
                None => {}
            }
        }
        let targets = self.loot(f, &is_guarded);
        for &(_, _, at) in &targets {
            let can_go = |m: &&&Movable| f.can_go(m.pos, at);
            let Some(m) = free.iter().filter(can_go).min_by_key(|m| (m.pos.distance(at), m.id)).copied() else { break };
            free.retain(|other| other.id != m.id);
            self.thieves.sent.insert(m.id, (at, now));
            commands.push(Command::Work { movables: vec![m.id], at: Some(at) });
        }
        for m in free.into_iter().filter(|m| f.idle.contains(&m.id) && f.s.v.sees_all() && !f.is_home(m.pos)) {
            self.post.send(f, m, f.refuge(m.pos, m.pos), Mode::Walk, 0);
        }
        let missing = THIEVES.saturating_sub(thieves.len());
        if missing > 0 && !targets.is_empty() && now >= self.thieves.next_train && f.s.census.idle_bearers() > 2 {
            self.thieves.next_train = now + REPLACE;
            let (from, to, count) = (MovableKind::Bearer, MovableKind::Thief, missing as u16);
            commands.push(Command::Convert { from, to, count, at: f.s.census.center });
        }
    }

    /// Products of others that lie in front of their houses, the best and nearest first.
    fn loot(&self, f: &Field, is_guarded: &dyn Fn(Pos) -> bool) -> Vec<(u8, i32, Pos)> {
        let (v, r) = (f.s.v, f.s.v.reader());
        let reach = v.numbers().house(Tower).territory + REACH;
        let mut loot = Vec::new();
        for b in v.enemy_buildings().filter(|b| b.is_finished() && f.to_tower(b.pos) <= reach) {
            for stack in &b.data().gives {
                let p = b.pos.plus(stack.at);
                let is_taken = self.thieves.sent.values().any(|s| s.0 == p) || self.thieves.spared.iter().any(|s| s.0 == p);
                if is_taken || !v.sees(p) || !r.can_steal(p, v.me()) || is_guarded(p) {
                    continue;
                }
                let best = r.stacks_at(p).filter(|s| s.1 > 0).map(|s| rank(s.0)).min();
                loot.extend(best.map(|rank| (rank, f.to_tower(p), p)));
            }
        }
        loot.sort_unstable();
        loot
    }
}

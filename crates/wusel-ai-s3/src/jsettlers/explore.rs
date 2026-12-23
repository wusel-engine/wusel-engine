// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Finding out what is there. JSettlers sends geologists once (`WhatToDoAi`), but only for show,
//! for it knows all ore. Without the cheat they have to find it, and somebody has to look for
//! the others. That part is new.

use super::pioneers::is_idle;
use super::world::Thing;
use super::Scene;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use wusel_s3::arena::MovableId;
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground;
use wusel_s3::kinds::BuildingKind::Stonecutter;
use wusel_s3::kinds::{MovableKind, People, Resource};
use wusel_s3::movable::Movable;

/// So many geologists look for ore at the same time, and so long at one place.
const GEOLOGISTS: usize = 3;
const STAY: u32 = 90_000;
/// They keep so far away from where somebody has looked before.
const APART: i32 = 14;
/// Ore for so many tiles is enough for now.
const ENOUGH: u32 = 400;
/// How far a scout goes at once.
const STRIDE: i32 = 24;
const SCOUTS: usize = 2;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Explorers {
    /// Where the geologists were sent, and when.
    sent: BTreeMap<MovableId, (Pos, u32)>,
    /// Where somebody has looked for ore.
    looked: Vec<Pos>,
    /// The next scout is sent at this time.
    next_scout: u32,
}

fn can_go(s: &Scene, m: &Movable, p: Pos) -> bool {
    s.v.land().connected(m.pos, p, false)
}

impl Explorers {
    /// `busy`: thieves who have something else to do.
    pub fn explore(&mut self, s: &Scene, busy: &BTreeSet<MovableId>, commands: &mut Vec<Command>) {
        if s.v.sees_all() {
            self.show_geologists(s, commands);
        } else {
            self.look_for_ore(s, commands);
            self.scout(s, busy, commands);
        }
    }

    fn own<'a>(s: &Scene<'a>, kind: MovableKind) -> impl Iterator<Item = &'a Movable> {
        let me = s.v.me();
        s.v.state().movables.iter().filter(move |m| m.player == me && m.kind == kind && m.visible)
    }

    /// As many carriers as specialists of a kind are missing.
    fn train(s: &Scene, to: MovableKind, count: usize, commands: &mut Vec<Command>) {
        let bearers = s.census.movables(MovableKind::Bearer);
        if count > 0 && bearers > 10 + count as u32 && s.census.idle_bearers() > 0 {
            let at = s.census.center;
            commands.push(Command::Convert { from: MovableKind::Bearer, to, count: count as u16, at });
        }
    }

    /// One for each kind of ore, once. They look where there is some.
    fn show_geologists(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let mut ores = vec![Resource::Coal, Resource::IronOre, Resource::GoldOre];
        ores.extend((s.v.people() == People::Egyptian).then_some(Resource::Gemstone));
        let geologists: Vec<&Movable> = Self::own(s, MovableKind::Geologist).collect();
        if geologists.is_empty() && s.census.finished[Stonecutter] >= 1 && self.sent.is_empty() {
            Self::train(s, MovableKind::Geologist, ores.len(), commands);
        }
        for (m, ore) in geologists.into_iter().zip(ores) {
            if !self.sent.contains_key(&m.id)
                && let Some(thing) = Thing::of(ore)
                && let Some(at) = s.world.nearest(thing, 8, m.pos, i32::MAX, |p| can_go(s, m, p))
            {
                self.sent.insert(m.id, (at, s.v.now()));
                commands.push(Command::Work { movables: vec![m.id], at: Some(at) });
            }
        }
    }

    /// Geologists look at one mountain after the other.
    fn look_for_ore(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let now = s.v.now();
        let geologists: Vec<&Movable> = Self::own(s, MovableKind::Geologist).collect();
        self.sent.retain(|id, _| geologists.iter().any(|m| m.id == *id));
        let known = |resource: Resource| {
            s.home.riches.ore[resource.index()] + s.world.riches().ore[resource.index()]
        };
        let is_enough = known(Resource::Coal) > ENOUGH && known(Resource::IronOre) > ENOUGH;
        let count = if is_enough { 1 } else { GEOLOGISTS };
        for m in &geologists {
            let is_done = is_idle(m) || self.sent.get(&m.id).is_none_or(|sent| now >= sent.1 + STAY);
            if !is_done {
                continue;
            }
            let looked = &self.looked;
            let is_new = |p: Pos| looked.iter().all(|q| q.distance(p) >= APART) && can_go(s, m, p);
            // first those close to home, where a mine can be soon
            let center = s.census.center;
            let near = s.world.nearest(Thing::Hope, 4, center, i32::MAX, is_new);
            if let Some(at) = near {
                self.looked.push(at);
                self.sent.insert(m.id, (at, now));
                commands.push(Command::Work { movables: vec![m.id], at: Some(at) });
            }
        }
        let hope = s.world.all(Thing::Hope, 4).next().is_some();
        if hope && geologists.len() < count && s.census.all.sum() >= 4 {
            Self::train(s, MovableKind::Geologist, count - geologists.len(), commands);
        }
    }

    /// Thieves walk to land nobody has seen, each in another direction. Who cannot find the enemy
    /// cannot attack, and the sooner the mountains are known, the sooner there is a mine.
    fn scout(&mut self, s: &Scene, busy: &BTreeSet<MovableId>, commands: &mut Vec<Command>) {
        let now = s.v.now();
        let thieves: Vec<&Movable> = Self::own(s, MovableKind::Thief).collect();
        for m in thieves.iter().filter(|m| is_idle(m) && !busy.contains(&m.id)) {
            let others = || thieves.iter().filter(|other| other.id != m.id);
            let find = |apart: i32| {
                let is_far = |p: Pos| {
                    p.distance(m.pos) >= STRIDE && others().all(|o| o.pos.distance(p) >= apart) && can_go(s, m, p)
                };
                s.world.nearest(Thing::Unknown, 32, m.pos, i32::MAX, is_far)
            };
            if let Some(to) = find(3 * STRIDE).or_else(|| find(0)) {
                commands.push(Command::Move { movables: vec![m.id], to });
            }
        }
        if thieves.is_empty() && now >= self.next_scout && s.census.all.sum() >= 4 {
            self.next_scout = now + 120_000;
            Self::train(s, MovableKind::Thief, SCOUTS, commands);
        }
    }
}

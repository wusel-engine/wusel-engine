// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Trees, rocks, fields, signs, fires, half-built ships: things that follow
//! a small program where they stand.

use crate::arena::Id;
use crate::ground::{Kind, Pt};
use crate::state::{Note, State, What};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::growth::{PRECISION, probability_to_grow};
use wusel_formats_wl::model::{ImmovableId, Object, TerrainAffinity, WareId, Wares};
use wusel_formats_wl::program::{AnimationId, Become, Bob, FULL, ImmovableAction, immovable_animation_time};

/// The animation of that name, or [`NO_ANIMATION`].
pub fn animation(object: &Object, name: &str) -> AnimationId {
    object.animations.binary_search_by(|a| a.name.as_str().cmp(name)).map_or(NO_ANIMATION, |i| i as u16)
}

/// Not to be seen.
pub const NO_ANIMATION: AnimationId = AnimationId::MAX;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Immovable {
    pub kind: ImmovableId,
    pub at: Pt,
    pub animation: AnimationId,
    /// When it began.
    pub since: u32,
    program: u16,
    line: u16,
    next: u32,
    /// Animals nibble at it.
    delay: u32,
    /// Players whose workers shall take it away.
    pub marked: Vec<u8>,
    /// Being built from these.
    pub delivered: Option<Wares>,
}

/// The chance in [`PRECISION`] to grow on this node.
pub fn growth(state: &State, affinity: &TerrainAffinity, p: Pt) -> u32 {
    let around = state.ground.terrains_around(p).map(|t| &state.data.terrains[t.index()]);
    probability_to_grow(affinity, around)
}

fn size(state: &State, kind: ImmovableId) -> u8 {
    state.data.immovables[kind.index()].size as u8
}

impl State {
    pub(crate) fn create_immovable(&mut self, at: Pt, kind: ImmovableId, owner: u8) -> Id {
        let size = size(self, kind);
        let idle = animation(&self.data.immovables[kind.index()].object, "idle");
        let id = self.add(
            owner,
            What::Immovable(Immovable { kind, at, animation: idle, since: self.time, program: 0, line: 0, next: 0, delay: 0, marked: Vec::new(), delivered: None }),
        );
        self.place(id, at, Kind::Nature, size, size < 3);
        self.switch_program(id, "main");
        id
    }

    /// An unknown program is `main`.
    pub(crate) fn switch_program(&mut self, id: Id, name: &str) {
        let programs = &self.data.immovables[self.immovable(id).kind.index()].programs;
        let find = |name: &str| programs.iter().position(|p| p.name == name);
        let program = find(name).or_else(|| find("main")).unwrap_or(0) as u16;
        let i = self.immovable_mut(id);
        (i.program, i.line, i.next, i.delivered) = (program, 0, 0, None);
        self.act_in(id, 1);
    }

    fn immovable_step(&mut self, id: Id, delay: u32) {
        let lines = self.program_of(id).len();
        let i = self.immovable_mut(id);
        i.line = ((usize::from(i.line) + 1) % lines) as u16;
        i.delivered = None;
        let due = self.act_in(id, delay);
        self.immovable_mut(id).next = due;
    }

    fn program_of(&self, id: Id) -> &[ImmovableAction] {
        let i = self.immovable(id);
        &self.data.immovables[i.kind.index()].programs[usize::from(i.program)].actions
    }

    /// `None`: gone without anything in its place.
    fn becomes(&mut self, id: Id, into: Option<Become>) {
        let at = self.immovable(id).at;
        let owner = self.owner(id);
        self.remove(id);
        match into {
            Some(Become::Immovable(kind)) => {
                self.create_immovable(at, kind, owner);
            }
            Some(Become::Bob(Bob::Critter(kind))) => {
                self.create_critter(at, kind);
            }
            Some(Become::Bob(Bob::Worker(kind))) => {
                self.create_worker(owner, kind, at, None);
            }
            Some(Become::Bob(Bob::Ship(kind))) if owner > 0 => {
                self.create_ship(owner, kind, at);
            }
            Some(Become::Bob(Bob::Ship(_))) | None => {}
        }
    }

    pub(crate) fn act_immovable(&mut self, id: Id) {
        let i = self.immovable(id);
        if i.next > self.time {
            return;
        }
        let (at, line, kind) = (i.at, usize::from(i.line), i.kind);
        let Some(action) = self.program_of(id).get(line).cloned() else { return };
        let happens = |state: &mut State, chance: u16| chance == 0 || state.rand(FULL.into()) < u32::from(chance);
        match action {
            ImmovableAction::Animate { animation, duration } => {
                let time = self.time;
                let i = self.immovable_mut(id);
                (i.animation, i.since) = (animation, time);
                if duration > 0 {
                    let (a, b) = (self.rand(duration), self.rand(duration));
                    self.immovable_step(id, immovable_animation_time(duration, a, b));
                } else {
                    // until somebody starts another program
                    self.immovable_mut(id).next = u32::MAX;
                }
            }
            ImmovableAction::Transform { into, chance } => match happens(self, chance) {
                true => self.becomes(id, Some(into)),
                false => self.immovable_step(id, 1),
            },
            ImmovableAction::Remove { chance } => match happens(self, chance) {
                true => self.becomes(id, None),
                false => self.immovable_step(id, 1),
            },
            ImmovableAction::Grow(into) => {
                let delay = std::mem::take(&mut self.immovable_mut(id).delay);
                if delay > 0 {
                    self.act_in(id, delay);
                    return;
                }
                let data = self.data.clone();
                if self.grows(data.immovables[kind.index()].terrain_affinity.as_ref(), at) {
                    let marked = std::mem::take(&mut self.immovable_mut(id).marked);
                    let owner = self.owner(id);
                    self.remove(id);
                    let new = self.create_immovable(at, into, owner);
                    self.immovable_mut(new).marked = marked;
                } else {
                    self.immovable_step(id, 1);
                }
            }
            ImmovableAction::Seed { object, proximity } => {
                self.seed(at, kind, object, proximity);
                self.immovable_step(id, 1);
            }
            ImmovableAction::PlaySound(sound) => {
                self.note(Note::Sound { at, sound });
                self.immovable_step(id, 1);
            }
            ImmovableAction::Construct { animation, decay_after, .. } => {
                let total: u32 = self.construction_needs(id).iter().map(|w| w.1).sum();
                let time = self.time;
                let i = self.immovable_mut(id);
                match i.delivered.as_mut() {
                    None => {
                        (i.delivered, i.animation, i.since) = (Some(Vec::new()), animation, time);
                    }
                    Some(_) if total == 0 => return self.immovable_step(id, 1),
                    Some(have) => {
                        let sum: u32 = have.iter().map(|w| w.1).sum();
                        if sum == 0 {
                            return self.becomes(id, None);
                        }
                        // something rots away
                        let mut pick = self.rng.rand(sum);
                        let have = self.immovable_mut(id).delivered.as_mut().expect("it was there");
                        for w in have.iter_mut() {
                            if pick < w.1 {
                                w.1 -= 1;
                                break;
                            }
                            pick -= w.1;
                        }
                        have.retain(|w| w.1 > 0);
                    }
                }
                let due = self.act_in(id, decay_after);
                self.immovable_mut(id).next = due;
            }
            ImmovableAction::Script(_) => self.immovable_step(id, 1),
        }
    }

    fn grows(&mut self, affinity: Option<&TerrainAffinity>, p: Pt) -> bool {
        let chance = affinity.map_or(PRECISION, |a| growth(self, a, p));
        self.rand(PRECISION) < chance
    }

    fn seed(&mut self, at: Pt, parent: ImmovableId, child: ImmovableId, proximity: u16) {
        let data = self.data.clone();
        if !self.grows(data.immovables[parent.index()].terrain_affinity.as_ref(), at) {
            return;
        }
        let most = u32::from(self.ground.size.w.min(self.ground.size.h)) / 2;
        let mut radius = 0;
        loop {
            radius += 1;
            if radius >= most || self.rand(FULL.into()) >= u32::from(proximity) {
                break;
            }
        }
        let ring: Vec<Pt> = self.ground.size.rings(at, radius).filter(|(_, r)| *r == radius).map(|(p, _)| p).collect();
        let p = ring[self.rand(ring.len() as u32) as usize];
        if self.ground[p].standing.is_none() && self.ground.walkable(p) && self.grows(data.immovables[child.index()].terrain_affinity.as_ref(), p) {
            self.create_immovable(p, child, 0);
        }
    }

    /// What is still missing for something that is being built.
    pub(crate) fn construction_needs(&self, id: Id) -> Wares {
        let i = self.immovable(id);
        let cost = self.data.immovables[i.kind.index()].buildcost.clone().unwrap_or_default();
        let have = |w: WareId| i.delivered.iter().flatten().find(|d| d.0 == w).map_or(0, |d| d.1);
        cost.into_iter().map(|(w, n)| (w, n.saturating_sub(have(w)))).filter(|w| w.1 > 0).collect()
    }

    /// A worker brings something for it.
    pub(crate) fn construct_with(&mut self, id: Id, ware: WareId) -> bool {
        let time = self.time;
        let line = usize::from(self.immovable(id).line);
        let Some(ImmovableAction::Construct { duration, decay_after, .. }) = self.program_of(id).get(line) else { return false };
        let (duration, decay) = (*duration, *decay_after);
        let i = self.immovable_mut(id);
        let Some(have) = i.delivered.as_mut() else { return false };
        match have.iter_mut().find(|w| w.0 == ware) {
            Some(w) => w.1 += 1,
            None => have.push((ware, 1)),
        }
        i.since = time;
        let wait = if self.construction_needs(id).is_empty() { duration } else { decay };
        let due = self.act_in(id, wait);
        self.immovable_mut(id).next = due;
        true
    }

    pub(crate) fn delay_growth(&mut self, id: Id, by: u32) {
        self.immovable_mut(id).delay += by;
    }
}

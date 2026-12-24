// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Things the rules put on the land: stacks of goods, geologists' signs,
//! smoke. Trees, crops and stones belong to the ground.

use crate::arena::{Key, Things};
use crate::economy::goods::OfferPriority;
use crate::geo::{Dir, Pos, rings};
use crate::kinds::{Good, Landscape, MAX_RESOURCE, Resource, STACK_SIZE};
use crate::magic::Spell;
use crate::read::Reader;
use crate::state::World;
use crate::timer::Task;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Time between two looks at what has run out.
const PERIOD: u32 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Object {
    Stack {
        good: Good,
        amount: u8,
    },
    /// What a geologist found.
    Sign {
        resource: Resource,
        /// 0 to [`MAX_RESOURCE`].
        amount: u8,
    },
    /// Something to look at that vanishes by itself.
    Effect {
        effect: Effect,
        player: u8,
        since: u32,
        until: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Effect {
    /// Dust of a building that was pulled down.
    Dust,
    /// A movable died here.
    Ghost,
    Smoke,
    SmokeWithFire,
    /// An arrow that hit nobody sticks in the ground.
    Arrow(Dir),
    /// What is seen of a spell, see [`Spell::animation`].
    Spell(Spell),
    /// The dust of a small stone.
    Puff,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Objects {
    pub things: Things<Object>,
    /// Things that vanish, by time and order.
    ends: BTreeMap<(u32, u32), Key>,
    count: u32,
}

impl Objects {
    pub fn new(tiles: usize) -> Self {
        Objects { things: Things::new(tiles), ends: BTreeMap::new(), count: 0 }
    }
}

impl<'a> Reader<'a> {
    pub fn objects_at(self, p: Pos) -> impl Iterator<Item = &'a Object> {
        self.tile(p).into_iter().flat_map(|t| self.s.objects.things.at(t))
    }

    /// Whether a geologist can put a sign here.
    pub fn can_sign(self, p: Pos) -> bool {
        p.x % 2 == 0
            && p.y % 2 == 0
            && self.g.inside(p)
            && !self.g.is_protected(p)
            && !self.g.is_marked(p)
            && self.g.landscape(p) == Landscape::Mountain
            && !self.objects_at(p).any(|o| matches!(o, Object::Sign { .. }))
    }

    fn stack(self, p: Pos, good: Good) -> Option<Key> {
        self.s.objects.things.find(self.tile(p)?, |o| matches!(o, Object::Stack { good: g, .. } if *g == good))
    }

    /// The stacks at a place: good and amount.
    pub fn stacks_at(self, p: Pos) -> impl Iterator<Item = (Good, u8)> {
        self.objects_at(p).filter_map(|o| match o {
            Object::Stack { good, amount } => Some((*good, *amount)),
            _ => None,
        })
    }

    pub fn stack_size(self, p: Pos, good: Good) -> u8 {
        self.stacks_at(p).find(|s| s.0 == good).map_or(0, |s| s.1)
    }

    pub fn has_good(self, p: Pos, good: Good) -> bool {
        self.stack_size(p, good) > 0
    }

    /// Whether there is room for one more good of any kind.
    pub fn has_room(self, p: Pos) -> bool {
        self.room(p) > 0
    }

    /// For how many more goods there is room.
    pub fn room(self, p: Pos) -> u8 {
        let there = self.stacks_at(p).map(|s| s.1 as u32).sum::<u32>();
        (STACK_SIZE as u32).saturating_sub(there) as u8
    }
}

impl World<'_> {
    /// Puts something down that vanishes after `duration` milliseconds.
    pub fn put_for(&mut self, p: Pos, object: Object, duration: u32) {
        let Some(tile) = self.tile(p) else { return };
        let o = &mut self.s.objects;
        let key = o.things.add(tile, object);
        o.count += 1;
        o.ends.insert((self.s.now + duration, o.count), key);
    }

    pub fn put_effect(&mut self, p: Pos, effect: Effect, player: u8, duration: u32) {
        let since = self.s.now;
        self.put_for(p, Object::Effect { effect, player, since, until: since + duration }, duration);
    }

    pub(crate) fn remove_effect(&mut self, p: Pos, effect: Effect) {
        let Some(tile) = self.tile(p) else { return };
        while let Some(key) =
            self.s.objects.things.find(tile, |o| matches!(o, Object::Effect { effect: e, .. } if *e == effect))
        {
            self.s.objects.things.remove(key);
        }
    }

    pub(crate) fn objects_turn(&mut self) {
        let o = &mut self.s.objects;
        while let Some(end) = o.ends.first_entry() {
            if end.key().0 >= self.s.now {
                break;
            }
            let key = end.remove();
            o.things.remove(key);
        }
        self.s.timer.add(Task::Objects, PERIOD);
    }

    // --- signs ---

    pub fn put_sign(&mut self, p: Pos) {
        let (resource, amount) = self.g.resource(p);
        let amount = amount.min(MAX_RESOURCE);
        let sign = Object::Sign { resource, amount };
        if self.s.options.signs_stay {
            if let Some(tile) = self.tile(p) {
                self.s.objects.things.add(tile, sign);
            }
            return;
        }
        // four to nine minutes
        let duration = 240_000 + self.s.rng.below(300_000);
        self.put_for(p, sign, duration);
    }

    pub fn remove_signs(&mut self, p: Pos) {
        let Some(tile) = self.tile(p) else { return };
        while let Some(key) = self.s.objects.things.find(tile, |o| matches!(o, Object::Sign { .. })) {
            self.s.objects.things.remove(key);
        }
    }

    // --- stacks ---

    /// Puts a good on its stack at `p`; false when the stack is full.
    pub(crate) fn put_good(&mut self, p: Pos, good: Good) -> bool {
        let Some(tile) = self.tile(p) else { return false };
        match self.read().stack(p, good).and_then(|k| self.s.objects.things.get_mut(k)) {
            Some(Object::Stack { amount, .. }) => {
                if *amount >= STACK_SIZE {
                    return false;
                }
                *amount += 1;
            }
            _ => {
                self.s.objects.things.add(tile, Object::Stack { good, amount: 1 });
                self.g.set_protected(p, true);
            }
        }
        true
    }

    /// Takes a good away, without a word to those who counted on it.
    pub(crate) fn take_good(&mut self, p: Pos, good: Good) -> bool {
        let Some(key) = self.read().stack(p, good) else { return false };
        let Some(Object::Stack { amount, .. }) = self.s.objects.things.get_mut(key) else { return false };
        *amount -= 1;
        if *amount == 0 {
            self.s.objects.things.remove(key);
            // (what is in the way here keeps the place)
            if self.building_at(p).is_none() && self.stacks_at(p).next().is_none() && !self.g.is_blocked(p) {
                self.g.set_protected(p, false);
            }
        }
        true
    }

    /// Drops a good at `p` for everyone to fetch.
    pub(crate) fn drop_good(&mut self, p: Pos, good: Good) -> bool {
        let done = self.put_good(p, good);
        if done {
            self.offer(p, good, OfferPriority::Normal);
        }
        done
    }

    /// Drops a good at `p` or as near as possible; returns where.
    pub(crate) fn drop_good_near(&mut self, p: Pos, good: Good) -> Option<Pos> {
        let place = rings(p, 0, 200).find(|&q| self.is_free_for(q, good))?;
        self.drop_good(place, good).then_some(place)
    }

    fn is_free_for(&self, p: Pos, good: Good) -> bool {
        // a building would use up what lies on its stacks
        if !self.g.inside(p) || self.g.is_blocked(p) || self.building_at(p).is_some() {
            return false;
        }
        let mut size = 0;
        for (other, amount) in self.stacks_at(p) {
            if other != good {
                return false;
            }
            size += amount;
        }
        if size == 0 { !self.g.is_protected(p) } else { size < STACK_SIZE }
    }
}

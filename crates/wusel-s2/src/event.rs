// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The event queue. Everything that takes time is an event for a later game frame.
//! Events of one frame run in the order in which they were added.

use crate::arena::ObjId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// What an object remembers of its event: enough to cancel it, and enough for a renderer
/// to know how far it has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timer {
    number: u32,
    pub start: u32,
    pub length: u32,
}

impl Timer {
    pub fn target(self) -> u32 {
        self.start.wrapping_add(self.length)
    }

    /// Frames since the start.
    pub fn elapsed(self, now: u32) -> u32 {
        now.saturating_sub(self.start).min(self.length)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Event {
    pub obj: ObjId,
    /// What the object uses to tell its events apart.
    pub id: u32,
    pub timer: Timer,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Events {
    now: u32,
    last: u32,
    later: BTreeMap<u32, VecDeque<Event>>,
    /// The frame being worked on; empty between two frames.
    current: VecDeque<Event>,
    /// Objects to destroy at the end of the frame.
    pub(crate) kill: VecDeque<ObjId>,
}

impl Events {
    /// The current game frame.
    pub fn now(&self) -> u32 {
        self.now
    }

    pub fn add(&mut self, obj: ObjId, length: u32, id: u32) -> Timer {
        self.add_running(obj, length, id, 0)
    }

    /// An event of which `elapsed` frames are already over (a walk that goes on).
    pub fn add_running(&mut self, obj: ObjId, length: u32, id: u32, elapsed: u32) -> Timer {
        debug_assert!(length > elapsed, "an event must lie in the future");
        // An event for the current frame would never be run.
        let length = length.max(elapsed + 1);
        self.last = self.last.wrapping_add(1);
        let timer = Timer { number: self.last, start: self.now.wrapping_sub(elapsed), length };
        self.later.entry(timer.target()).or_default().push_back(Event { obj, id, timer });
        timer
    }

    pub fn remove(&mut self, timer: &mut Option<Timer>) {
        let Some(timer) = timer.take() else { return };
        let same = |e: &Event| e.timer.number == timer.number;
        if timer.target() == self.now {
            self.current.retain(|e| !same(e));
        } else if let Some(list) = self.later.get_mut(&timer.target()) {
            list.retain(|e| !same(e));
            if list.is_empty() {
                self.later.remove(&timer.target());
            }
        }
    }

    pub(crate) fn begin_frame(&mut self) {
        self.now += 1;
        self.current = self.later.remove(&self.now).unwrap_or_default();
    }

    pub(crate) fn next(&mut self) -> Option<Event> {
        self.current.pop_front()
    }

    pub fn len(&self) -> usize {
        self.later.values().map(VecDeque::len).sum::<usize>() + self.current.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = &Event> {
        self.current.iter().chain(self.later.values().flatten())
    }
}

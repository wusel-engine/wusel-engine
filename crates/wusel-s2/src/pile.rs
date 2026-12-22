// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The charburner's pile (add-on): built from wood and grain, smoulders for a while, then he
//! takes off the cover and carries the coal home.

use crate::State;
use crate::arena::ObjId;
use crate::data::Good;
use crate::event::Timer;
use crate::nature::Trace;
use crate::object::Kind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PileState {
    /// Being built: `step` 0 the wood, 1 the cover, each in [`BUILDING_STEPS`].
    Wood,
    Smoldering,
    /// `step` 0 to 5.
    RemoveCover,
    /// `step` 0 to 5: each time some coal is taken away.
    Harvest,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pile {
    pub state: PileState,
    pub step: u8,
    pub sub_step: u8,
    timer: Option<Timer>,
}

/// Visits it takes to build the wood, and again the cover.
pub const BUILDING_STEPS: u8 = 6;
const STEPS: u8 = 6;
const SMOLDERING: u32 = 3000;
/// A pile nobody works on catches fire after this time.
const FORGOTTEN: u32 = 12_000;

impl State {
    pub(crate) fn new_pile(&mut self, p: crate::geometry::Pt) -> ObjId {
        self.place(p, Kind::Pile(Pile { state: PileState::Wood, step: 0, sub_step: 1, timer: None }))
    }

    #[track_caller]
    fn pile_mut(&mut self, id: ObjId) -> &mut Pile {
        match &mut self.get_mut(id).kind {
            Kind::Pile(pile) => pile,
            _ => panic!("{id:?} is not a pile"),
        }
    }

    pub(crate) fn pile_event(&mut self, id: ObjId) {
        let pile = self.pile_mut(id);
        pile.timer = None;
        if pile.state == PileState::Smoldering {
            pile.state = PileState::RemoveCover;
            self.set_pile_timer(id, FORGOTTEN);
        } else {
            let p = self.pos(id);
            self.unplace(id);
            self.start_fire(p, false);
            self.update_quality_near(p);
            self.events.kill.push_back(id);
        }
    }

    fn set_pile_timer(&mut self, id: ObjId, wait: u32) {
        let mut timer = self.pile_mut(id).timer.take();
        self.events.remove(&mut timer);
        self.pile_mut(id).timer = Some(self.events.add(id, wait, 0));
    }

    /// The charburner has worked on it once.
    pub(crate) fn work_on_pile(&mut self, id: ObjId) {
        self.set_pile_timer(id, FORGOTTEN);
        let pile = self.pile_mut(id);
        match pile.state {
            PileState::Wood => {
                pile.sub_step += 1;
                if pile.sub_step < BUILDING_STEPS {
                    return;
                }
                pile.sub_step = 0;
                pile.step += 1;
                if pile.step == 2 {
                    pile.step = 0;
                    pile.state = PileState::Smoldering;
                    self.set_pile_timer(id, SMOLDERING);
                }
            }
            PileState::Smoldering => {}
            PileState::RemoveCover => {
                pile.step += 1;
                if pile.step == STEPS {
                    pile.step = 0;
                    pile.state = PileState::Harvest;
                }
            }
            PileState::Harvest => {
                pile.step += 1;
                if pile.step == STEPS {
                    let p = self.pos(id);
                    self.unplace(id);
                    self.leave_trace(p, Trace::Ashes);
                    self.events.kill.push_back(id);
                    self.update_quality_near(p);
                }
            }
        }
    }

    /// What he brings next while it is being built. Only for the looks: one wood and one grain
    /// are used up each time.
    pub(crate) fn pile_needs(&self, id: ObjId) -> Good {
        match &self.get(id).kind {
            Kind::Pile(pile) if pile.sub_step % 2 == 1 => Good::Grain,
            _ => Good::Wood,
        }
    }

    /// Called by [`State::destroy`].
    pub(crate) fn end_pile(&mut self, id: ObjId) {
        let mut timer = self.pile_mut(id).timer.take();
        self.events.remove(&mut timer);
        self.unplace(id);
        self.update_quality_around(self.pos(id));
    }
}

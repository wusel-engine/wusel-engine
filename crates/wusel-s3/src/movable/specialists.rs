// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What geologists, pioneers and thieves do when they are sent to work
//! ([`crate::command::Command::Work`]). With any other order they only go
//! somewhere, which also ends their work.

use super::common::*;
use super::tree::*;
use super::units::{state, state_mut};
use super::{Job, me, me_mut};
use crate::arena::MovableId;
use crate::geo::{Dir, Pos, rings, search_ring};
use crate::kinds::Action::{Action1, Action2};
use crate::kinds::MovableKind;
use crate::search::Goal;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Pioneers look so far for the next place before they search for a way.
const NEARBY: i32 = 6;
/// Geologists put their signs so far from each other.
const SIGN_DISTANCE: i32 = 2;
/// So often a thief tries again when somebody else was faster.
const THEFTS: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "SpecialistTask")]
pub struct Task {
    /// The place where they were sent.
    pub around: Pos,
    /// Where they were at that time; thieves bring their loot there.
    pub from: Pos,
}

/// The work of a specialist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Work {
    /// Belongs to an order that was not taken up yet.
    pub(super) next: Option<Task>,
    pub now: Option<Task>,
}

impl Work {
    pub(super) fn has_order(&self) -> bool {
        self.next.is_some() || self.now.is_some()
    }
}

impl MovableKind {
    /// Can be sent to work somewhere.
    pub fn is_specialist(self) -> bool {
        matches!(self, Self::Geologist | Self::Pioneer | Self::Thief)
    }
}

/// Sends a specialist to work.
pub(crate) fn send_to_work(w: &mut World<'_>, id: MovableId, to: Pos) {
    super::units::send(w, id, to);
    let Some(m) = w.s.movables.get_mut(id) else { return };
    // whoever carries something only goes there
    if let (Job::Unit(unit), None, true) = (&mut m.job, m.carries, m.kind.is_specialist()) {
        unit.work.next = Some(Task { around: to, from: m.pos });
    }
}

/// Called when a new order is taken up.
pub(super) fn take_order(w: &mut World<'_>, id: MovableId) {
    let is_thief = me(w, id).kind == MovableKind::Thief;
    let unit = state_mut(w, id);
    unit.work.now = unit.work.next.take();
    if is_thief && unit.work.now.is_some() {
        // goes straight to the goods and not to the place first
        unit.goes_to = None;
    }
}

/// What a kind does between its orders.
pub(super) fn work_of(kind: MovableKind) -> Vec<Guard> {
    match kind {
        MovableKind::Geologist => vec![work(geologist())],
        MovableKind::Pioneer => vec![work(pioneer())],
        MovableKind::Thief => vec![put_down_loot(), work(thief())],
        _ => Vec::new(),
    }
}

fn work(work: Node) -> Guard {
    guard(
        |w, id| state(w, id).work.now.is_some(),
        after(
            |w, id| {
                if let Some(Job::Unit(unit)) = w.s.movables.get_mut(id).map(|m| &mut m.job) {
                    unit.work.now = None;
                }
            },
            anyway(work),
        ),
    )
}

/// Tries it; if that fails, waits a moment, so that nobody who cannot do
/// anything keeps the game busy.
fn attempt(work: Vec<Node>) -> Node {
    select(vec![seq(work), sleep(500)])
}

// --- geologists ---

fn geologist() -> Node {
    // most of the time he looks at what he found
    let digging = |w: &mut World<'_>, _| w.s.numbers.geologist_time * 14 / 29;
    let looking = |w: &mut World<'_>, _| w.s.numbers.geologist_time - w.s.numbers.geologist_time * 14 / 29;
    forever(seq(vec![
        test(plan_next_sign),
        attempt(vec![
            mark_target(seq(vec![follow_path(), play_for(Action1, digging), play_for(Action2, looking)])),
            test(|w, id| {
                let m = me(w, id);
                let (pos, who) = (m.pos, m.walker());
                tell_find(w, who.player, pos);
                w.fulfil(Goal::Sign, pos, who)
            }),
        ]),
    ]))
}

/// A sign of something that no sign around here shows yet.
fn tell_find(w: &mut World<'_>, player: u8, at: Pos) {
    let (what, amount) = w.g.resource(at);
    let same = |o: &crate::objects::Object| matches!(o, crate::objects::Object::Sign { resource, amount } if *resource == what && *amount > 0);
    if what != crate::kinds::Resource::Nothing && amount > 0 && !crate::geo::rings(at, 1, 8).any(|p| w.objects_at(p).any(same)) {
        w.notify(crate::notify::Notice::Found { player, what, at });
    }
}

/// The next sign comes two steps from here, as close as possible to where the
/// work began, or at the nearest place that has none.
fn plan_next_sign(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(task) = state(w, id).work.now else { return false };
    let (pos, who) = (me(w, id).pos, me(w, id).walker());
    let near = search_ring(pos, SIGN_DISTANCE)
        .filter(|&p| w.fits(Goal::Sign, p, who) && !who.is_blocked(&*w.g, p))
        .min_by_key(|p| p.distance(task.around));
    if let Some(path) = near.and_then(|p| w.find_path(who, pos, p)) {
        me_mut(w, id).path = Some(path);
        return true;
    }
    w.plan_near(id, pos, w.s.numbers.geologist_radius, Goal::Sign)
}

// --- pioneers ---

fn pioneer() -> Node {
    forever(seq(vec![
        select(vec![
            seq(vec![test(look_at_free_land), step_if_open(|w, id| me(w, id).dir)]),
            seq(vec![
                test(|w, id| {
                    let pos = me(w, id).pos;
                    w.plan_near(id, pos, w.s.numbers.pioneer_radius, Goal::ForeignLand)
                }),
                follow_path(),
            ]),
        ]),
        anyway(seq(vec![
            test(|w, id| {
                let m = me(w, id);
                w.fits(Goal::ForeignLand, m.pos, m.walker())
            }),
            play_for(Action1, |w, _| w.s.numbers.pioneer_time),
            act(|w, id| {
                let (pos, player) = (me(w, id).pos, me(w, id).player);
                w.claim(pos, player);
            }),
        ])),
    ]))
}

/// Turns to the land nearby that can be claimed and is the closest to where
/// the work began.
fn look_at_free_land(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(task) = state(w, id).work.now else { return false };
    let (pos, who) = (me(w, id).pos, me(w, id).walker());
    let best = rings(pos, 1, NEARBY)
        .filter(|&p| w.fits(Goal::ForeignLand, p, who) && !who.is_blocked(&*w.g, p))
        .min_by_key(|p| p.distance(task.around));
    if let Some(p) = best {
        me_mut(w, id).dir = Dir::towards(pos, p);
    }
    best.is_some()
}

// --- thieves ---

fn thief() -> Node {
    seq(vec![
        times(
            THEFTS,
            select(vec![
                test(|w, id| me(w, id).carries.is_some()),
                attempt(vec![
                    test(|w, id| {
                        let around = state(w, id).work.now.map(|t| t.around);
                        around.is_some_and(|p| w.plan_near(id, p, w.s.numbers.thief_radius, Goal::ForeignGood))
                    }),
                    follow_path(),
                    play_for(Action1, |w, _| w.s.numbers.thief_time),
                    test(|w, id| {
                        let (pos, player) = (me(w, id).pos, me(w, id).player);
                        let loot = w.steal_good(pos, player);
                        me_mut(w, id).carries = loot;
                        loot.is_some()
                    }),
                ]),
            ]),
        ),
        // home with the loot, or to the place where there was nothing to steal
        act(|w, id| {
            let has_loot = me(w, id).carries.is_some();
            let unit = state_mut(w, id);
            unit.goes_to = unit.work.now.map(|t| if has_loot { t.from } else { t.around });
        }),
    ])
}

/// On the own land the loot is for everybody.
fn put_down_loot() -> Guard {
    guard(
        |w, id| {
            let m = me(w, id);
            m.carries.is_some() && w.g.owner(m.pos) == Some(m.player)
        },
        act(let_go),
    )
}

/// Somebody dies or takes up another profession.
pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    if w.s.movables.get(id).is_some_and(|m| m.kind == MovableKind::Thief) {
        let_go(w, id);
    }
}

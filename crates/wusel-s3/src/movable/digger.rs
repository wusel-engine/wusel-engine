// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Diggers level the ground for new buildings.

use super::common::*;
use super::tree::*;
use super::{Job, me, me_mut};
use crate::arena::{BuildingId, MovableId};
use crate::building::Phase;
use crate::geo::Pos;
use crate::kinds::Action;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digger {
    pub site: Option<BuildingId>,
    waits: bool,
    /// The tile that is next.
    target: Option<Pos>,
}

fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Digger {
    match &me(w, id).job {
        Job::Digger(d) => d,
        _ => unreachable!("only diggers run this tree"),
    }
}

fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Digger {
    match &mut me_mut(w, id).job {
        Job::Digger(d) => d,
        _ => unreachable!("only diggers run this tree"),
    }
}

pub(super) fn tree() -> Node {
    guards(vec![
        flee(give_up),
        guard(
            |w, id| {
                let site = state(w, id).site.and_then(|b| w.s.buildings.get(b));
                site.is_some_and(|b| b.phase == Phase::Levelling)
            },
            select(vec![
                repeat(
                    |w, id| tiles(w, id).next().is_some(),
                    seq(vec![
                        test(choose_tile),
                        mark(
                            |w, id| state(w, id).target,
                            seq(vec![
                                select(vec![
                                    test(|w, id| state(w, id).target == Some(me(w, id).pos)),
                                    go_to(|w, id| state(w, id).target),
                                ]),
                                play_for(Action::Action1, |w, _| w.s.numbers.digger_time),
                                act(level),
                            ]),
                        ),
                    ]),
                ),
                act(give_up),
            ]),
        ),
        guard(
            |w, id| !state(w, id).waits,
            act(|w, id| {
                *state_mut(w, id) = Digger { waits: true, ..Default::default() };
                w.wait_for_work(id);
            }),
        ),
        nothing_to_do(),
    ])
}

/// The tiles of the site that are not level yet.
fn tiles<'a>(w: &'a World<'_>, id: MovableId) -> impl Iterator<Item = Pos> + 'a {
    let site = state(w, id).site.and_then(|b| w.s.buildings.get(b));
    site.into_iter().flat_map(move |b| b.data().area_at(b.pos).filter(move |&p| w.read().needs_levelling(p, b.height)))
}

/// The nearest of them that nobody else has taken. (JSettlers draws one; with that a site
/// that is level after 50 seconds in the original took 93.)
fn choose_tile(w: &mut World<'_>, id: MovableId) -> bool {
    let from = me(w, id).pos;
    let target = tiles(w, id).filter(|&p| !w.g.is_marked(p)).min_by_key(|p| p.distance(from));
    state_mut(w, id).target = target;
    target.is_some()
}

fn level(w: &mut World<'_>, id: MovableId) {
    let site = state(w, id).site.and_then(|b| w.s.buildings.get(b));
    let (Some(height), Some(p)) = (site.map(|b| b.height), state(w, id).target) else { return };
    w.g.level(p, height);
    w.g.clear(p);
}

fn give_up(w: &mut World<'_>, id: MovableId) {
    if let Some(site) = state_mut(w, id).site.take() {
        w.digger_failed(site);
    }
}

pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    give_up(w, id);
    w.wait_no_more(id);
}

/// The partition sends the digger to a site.
pub(crate) fn dig(w: &mut World<'_>, id: MovableId, site: BuildingId) -> bool {
    let Some(Job::Digger(d)) = w.s.movables.get_mut(id).map(|m| &mut m.job) else { return false };
    let free = d.site.is_none();
    if free {
        d.site = Some(site);
        d.waits = false;
    }
    free
}

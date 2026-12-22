// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Bricklayers turn planks and stones into buildings.

use super::common::*;
use super::tree::*;
use super::{Job, me, me_mut};
use crate::arena::{BuildingId, MovableId};
use crate::building::Phase;
use crate::geo::{Dir, Pos};
use crate::kinds::Action;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bricklayer {
    pub site: Option<Site>,
    waits: bool,
}

/// Where a bricklayer works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Site {
    pub building: BuildingId,
    stand: Pos,
    dir: Dir,
}

fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Bricklayer {
    match &me(w, id).job {
        Job::Bricklayer(b) => b,
        _ => unreachable!("only bricklayers run this tree"),
    }
}

fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Bricklayer {
    match &mut me_mut(w, id).job {
        Job::Bricklayer(b) => b,
        _ => unreachable!("only bricklayers run this tree"),
    }
}

pub(super) fn tree() -> Node {
    guards(vec![
        flee(give_up),
        guard(
            |w, id| {
                let site = state(w, id).site.and_then(|s| w.s.buildings.get(s.building));
                site.is_some_and(|b| b.phase == Phase::Bricklaying)
            },
            seq(vec![
                select(vec![
                    go_to(|w, id| Some(state(w, id).site?.stand)),
                    seq(vec![act(give_up), fail()]),
                ]),
                look_to(|w, id| Some(state(w, id).site?.dir)),
                // until there is nothing left to do or to work with
                forever(seq(vec![
                    test(|w, id| state(w, id).site.is_some_and(|s| w.lay_brick(s.building))),
                    play_for(Action::Action1, |w, _| w.s.numbers.builder_stroke()),
                ])),
            ]),
        ),
        guard(
            |w, id| !state(w, id).waits,
            act(|w, id| {
                *state_mut(w, id) = Bricklayer { site: None, waits: true };
                w.wait_for_work(id);
            }),
        ),
        nothing_to_do(),
    ])
}

fn give_up(w: &mut World<'_>, id: MovableId) {
    if let Some(site) = state_mut(w, id).site.take() {
        w.bricklayer_failed(site.building, site.stand, site.dir);
    }
}

pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    give_up(w, id);
    w.wait_no_more(id);
}

/// The partition sends the bricklayer to a site.
pub(crate) fn build(w: &mut World<'_>, id: MovableId, building: BuildingId, stand: Pos, dir: Dir) -> bool {
    let Some(Job::Bricklayer(b)) = w.s.movables.get_mut(id).map(|m| &mut m.job) else { return false };
    let free = b.site.is_none();
    if free {
        *b = Bricklayer { site: Some(Site { building, stand, dir }), waits: false };
    }
    free
}

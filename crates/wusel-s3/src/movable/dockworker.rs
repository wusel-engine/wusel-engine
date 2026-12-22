// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Dockworkers build the ships of a dockyard: they fetch the goods one by one
//! and work them into the ship at the dock.

use super::common::*;
use super::me;
use super::tree::*;
use super::worker::*;
use crate::arena::MovableId;
use crate::building::dockyard;
use crate::kinds::{Action, Good};
use crate::state::World;

const REST: u32 = 3000;
const STROKE_TIME: u32 = 750;

pub(super) fn work() -> Node {
    let something_to_do = seq(vec![may_work(), select(vec![is_ready(Good::Plank), is_ready(Good::Iron)])]);
    seq(vec![
        sleep(REST),
        wait_for(something_to_do),
        show(),
        anyway(seq(vec![
            select(vec![fetch(Good::Plank), fetch(Good::Iron)]),
            go_to(|w, id| home(w, id)?.dock().map(|d| d.at)),
            look_to(|w, id| home(w, id)?.dock().map(|d| d.dir)),
            times_by(strokes_left, seq(vec![play(Action::Action1, STROKE_TIME), test(strike)])),
            hold(None),
        ])),
        // whatever could not be used is put down
        act(let_go),
        enter_home(),
    ])
}

/// The ship needs the good, and one is here.
fn is_ready(good: Good) -> Node {
    seq(vec![test(move |w, id| home(w, id).is_some_and(|b| b.ship_needs(good) > 0)), has(good)])
}

fn fetch(good: Good) -> Node {
    seq(vec![is_ready(good), get(good, None)])
}

fn strokes_left(w: &mut World<'_>, id: MovableId) -> u32 {
    match home(w, id).map(|b| &b.part) {
        Some(crate::building::Part::Dockyard(d)) => d.strokes_left(),
        _ => 0,
    }
}

fn strike(w: &mut World<'_>, id: MovableId) -> bool {
    let (Some(building), Some(good)) = (state(w, id).building, me(w, id).carries) else { return false };
    dockyard::strike(w, building, good)
}

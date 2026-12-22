// SPDX-License-Identifier: GPL-3.0-or-later

//! Whoever works in a hall for machines of war: waits inside until everything
//! is there that the next machine or load of ammunition needs, and makes it.
//! See [`crate::building::machine_hall`].

use super::tree::*;
use super::worker::*;
use crate::arena::{BuildingId, MovableId};
use crate::building::machine_hall;
use crate::state::World;

fn hall(w: &World<'_>, id: MovableId) -> Option<BuildingId> {
    state(w, id).building
}

pub(super) fn work() -> Node {
    seq(vec![
        rest(),
        wait_until(vec![may_work(), test(|w, id| hall(w, id).is_some_and(|b| machine_hall::begin(w, b)))]),
        busy(true),
        sleep_for(|w, id| hall(w, id).map_or(0, |b| machine_hall::work_time(w, b))),
        busy(false),
        act(|w, id| {
            if let Some(b) = hall(w, id) {
                machine_hall::finish(w, b);
            }
        }),
    ])
}

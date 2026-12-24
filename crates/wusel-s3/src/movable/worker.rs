// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What all workers of buildings have in common: they get a building from the
//! partition, live in it and repeat their work. The work itself is in
//! [`super::trades`] and [`super::crafts`].

use super::common::*;
use super::crafts::{self, Craft};
use super::tree::*;
use super::{Job, me, me_mut};
use crate::arena::{BuildingId, MovableId};
use crate::building::Building;
use crate::data::Stand;
use crate::geo::{Dir, Pos};
use crate::kinds::{Good, Priority};
use crate::notify::Notice;
use crate::numbers::House;
use crate::search::Goal;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// After more vain searches in a row than this a building counts as one that
/// cannot work.
const VAIN_SEARCHES: u8 = 10;
/// After so many of them it reports that there is no work: in the original 50
/// seconds after the start for a woodcutter without a tree.
const REPORT: u8 = 100;
/// Rest after a vain search. JSettlers searches again at once.
const SEARCH_PAUSE: u32 = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Worker {
    pub building: Option<BuildingId>,
    pub(super) waits: bool,
    vain_searches: u8,
    /// Sits inside and waits until there is something to do. See
    /// `World::why_idle` for the reason.
    pub idle: bool,
    pub(super) craft: Craft,
}

pub(super) fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Worker {
    match &me(w, id).job {
        Job::Worker(b) => b,
        _ => unreachable!("only workers run this tree"),
    }
}

pub(super) fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Worker {
    match &mut me_mut(w, id).job {
        Job::Worker(b) => b,
        _ => unreachable!("only workers run this tree"),
    }
}

/// The building somebody works in, as long as it stands.
pub(super) fn home<'a>(w: &'a World<'_>, id: MovableId) -> Option<&'a Building> {
    w.s.buildings.get(state(w, id).building?)
}

/// The tree of a worker who does `work` again and again. It begins and ends
/// inside of the building.
pub(super) fn tree(work: Node) -> Node {
    guards(vec![
        flee(give_up),
        guard(
            |w, id| state(w, id).building.is_some() && home(w, id).is_none(),
            act(|w, id| {
                w.set_visible(id, true);
                empty_hands(w, id);
                state_mut(w, id).building = None;
            }),
        ),
        guard(|w, id| state(w, id).building.is_some(), seq(vec![enter_home(), forever(work)])),
        guard(
            |w, id| !state(w, id).waits,
            act(|w, id| {
                give_up(w, id);
                state_mut(w, id).waits = true;
                w.wait_for_work(id);
            }),
        ),
        nothing_to_do(),
    ])
}

fn give_up(w: &mut World<'_>, id: MovableId) {
    w.set_visible(id, true);
    if let Some(building) = state_mut(w, id).building.take() {
        w.worker_leaves(building, id);
    }
    empty_hands(w, id);
}

/// Puts down everything that belongs to the work, seen in the hands or not.
fn empty_hands(w: &mut World<'_>, id: MovableId) {
    crafts::give_up(w, id);
    let_go(w, id);
}

pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    // whoever leaves does not appear at the door once more
    if let Some(building) = state_mut(w, id).building.take() {
        w.worker_leaves(building, id);
    }
    empty_hands(w, id);
    w.wait_no_more(id);
}

/// The partition gives the worker a building.
pub(crate) fn employ(w: &mut World<'_>, id: MovableId, building: BuildingId) {
    let Some(Job::Worker(worker)) = w.s.movables.get_mut(id).map(|m| &mut m.job) else { return };
    *worker = Worker { building: Some(building), ..Default::default() };
    w.worker_comes(building, id);
}

// --- the numbers of the building ---

/// A time of the building somebody works in.
pub(super) fn time_of(time: fn(&House) -> u32) -> impl Fn(&mut World<'_>, MovableId) -> u32 + Copy + Send + Sync {
    move |w, id| home(w, id).map_or(0, |b| time(w.s.numbers.house_of(b.people, b.kind)))
}

/// Pieces of a good somebody takes from a stack at once.
pub(super) fn pieces_in(w: &World<'_>, id: MovableId, good: Good) -> u8 {
    let Job::Worker(worker) = &me(w, id).job else { return 1 };
    worker.building.and_then(|b| w.s.buildings.get(b)).map_or(1, |b| w.s.numbers.input(b.kind, good))
}

/// Pieces a worker puts down at once.
pub(super) fn pieces_out(w: &World<'_>, id: MovableId) -> u8 {
    let Job::Worker(worker) = &me(w, id).job else { return 1 };
    worker.building.and_then(|b| w.s.buildings.get(b)).map_or(1, |b| w.s.numbers.house(b.kind).output.max(1))
}

// --- pieces of work ---

/// The rest before or after a piece of work.
pub(super) fn rest() -> Node {
    sleep_for(time_of(|h| h.pause))
}

pub(super) fn may_work() -> Node {
    test(|w, id| home(w, id).is_some_and(|b| b.priority != Priority::Stopped))
}

/// Waits inside until all conditions hold.
pub(super) fn wait_until(conditions: Vec<Node>) -> Node {
    let idle = |idle| act(move |w, id| state_mut(w, id).idle = idle);
    wait_for(select(vec![seq(vec![seq(conditions), idle(false)]), seq(vec![idle(true), fail()])]))
}

pub(super) fn enter_home() -> Node {
    let door = |w: &World<'_>, id| home(w, id).map(|b| b.door());
    seq(vec![
        repeat(move |w, id| door(w, id) != Some(me(w, id).pos), select(vec![go_to(door), sleep(1000)])),
        hide(),
    ])
}

/// Where the building gives `good`.
pub(super) fn output(w: &World<'_>, id: MovableId, good: Good) -> Option<Pos> {
    let b = home(w, id)?;
    b.data().gives.iter().find(|s| s.good == Some(good)).map(|s| b.pos.plus(s.at))
}

/// Where the building gets `good`.
pub(super) fn input(w: &World<'_>, id: MovableId, good: Good) -> Option<Pos> {
    let b = home(w, id)?;
    b.data().wants.iter().find(|s| s.good == Some(good)).map(|s| b.pos.plus(s.at))
}

pub(super) fn is_open(w: &World<'_>, id: MovableId, p: Pos) -> bool {
    w.read().room(p) >= pieces_out(w, id)
}

pub(super) fn is_supplied(w: &World<'_>, id: MovableId, good: Good) -> bool {
    input(w, id, good).is_some_and(|p| w.stack_size(p, good) >= pieces_in(w, id, good))
}

/// There is room for what the worker will bring, and not enough of it yet.
pub(super) fn has_room(good: Good) -> Node {
    test(move |w, id| output(w, id, good).is_some_and(|p| is_open(w, id, p)) && !has_enough(w, id, good))
}

/// There is a place to put it down, whether it is wanted or not.
pub(super) fn has_place(good: Good) -> Node {
    test(move |w, id| output(w, id, good).is_some_and(|p| is_open(w, id, p)))
}

/// The player does not want more of the good for now.
pub(super) fn has_enough(w: &mut World<'_>, id: MovableId, good: Good) -> bool {
    home(w, id).map(|b| b.door()).is_some_and(|door| w.has_enough(door, good))
}

/// There is enough for a piece of work.
pub(super) fn has(good: Good) -> Node {
    test(move |w, id| is_supplied(w, id, good))
}

pub(super) fn go_to_output(good: Good) -> Node {
    go_to(move |w, id| output(w, id, good))
}

pub(super) fn go_to_input(good: Good) -> Node {
    go_to(move |w, id| input(w, id, good))
}

/// Fetches a good from the building's stack.
pub(super) fn get(good: Good, dir: Option<Dir>) -> Node {
    seq(vec![go_to_input(good), look_to(move |_, _| dir), take(good, true)])
}

/// Brings a finished product to its stack.
pub(super) fn bring_out(good: Good, dir: Option<Dir>) -> Node {
    seq(vec![go_to_output(good), look_to(move |_, _| dir), product_done(good), put_down(good)])
}

pub(super) fn product_done(good: Good) -> Node {
    act(move |w, id| {
        let (player, pieces) = (me(w, id).player as usize, pieces_out(w, id));
        w.s.players[player].statistics.produced[good.index()] += pieces as u32;
    })
}

pub(super) fn go_to_stand(stand: impl Fn(&Building) -> Stand + Send + Sync + Copy + 'static) -> Node {
    go_to_stand_if(move |b| Some(stand(b)))
}

/// The same for a stand not every building has; fails without it.
pub(super) fn go_to_stand_if(stand: impl Fn(&Building) -> Option<Stand> + Send + Sync + Copy + 'static) -> Node {
    seq(vec![
        go_to(move |w, id| home(w, id).and_then(|b| Some(b.pos.plus(stand(b)?.at)))),
        look_to(move |w, id| home(w, id).and_then(stand).map(|s| s.dir)),
    ])
}

/// Fetches a good and puts it into the oven.
pub(super) fn put_into_oven(good: Good, dir: Dir) -> Node {
    seq(vec![get(good, Some(dir)), go_to_stand(|b| b.data().oven), crouch(hold(None))])
}

/// Smoke rises for this time.
pub(super) fn smoke(time: impl Fn(&mut World<'_>, MovableId) -> u32 + Send + Sync + 'static) -> Node {
    act(move |w, id| {
        let time = time(w, id);
        if let Some(building) = state(w, id).building {
            w.smoke(building, time);
        }
    })
}

pub(super) fn no_smoke() -> Node {
    smoke(|_, _| 0)
}

/// Shows whether something turns or burns in the building.
pub(super) fn busy(busy: bool) -> Node {
    act(move |w, id| {
        if let Some(b) = state(w, id).building.and_then(|b| w.s.buildings.get_mut(b)) {
            b.busy = busy;
        }
    })
}

// --- searching for work ---

/// How to choose among the places in the work area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    /// The closest to the centre.
    Nearest,
    /// Any, more likely one close to the centre.
    Any,
}

/// Looks for a place to work and plans the way there.
pub(super) fn search_quietly(choice: Choice, goal: Goal) -> Node {
    test(move |w, id| {
        let Some(b) = home(w, id) else { return false };
        let (center, radius) = (b.work_center, w.s.numbers.house_of(b.people, b.kind).radius);
        let found = match choice {
            Choice::Nearest => w.plan_near(id, center, radius, goal),
            Choice::Any => w.plan_around(id, center, radius, goal),
        };
        if found {
            state_mut(w, id).vain_searches = 0;
            if let Some(b) = state(w, id).building.and_then(|b| w.s.buildings.get_mut(b)) {
                b.cannot_work = false;
            }
        }
        found
    })
}

/// The same; when there is nothing for some time, the player is told.
pub(super) fn search(choice: Choice, goal: Goal) -> Node {
    select(vec![search_quietly(choice, goal), nothing_found(SEARCH_PAUSE)])
}

/// Counts a vain search, rests and fails. As long as there is nothing to do, the
/// report comes again and again; whoever shows it to a player decides how often.
pub(super) fn nothing_found(pause: u32) -> Node {
    seq(vec![
        act(|w, id| {
            let state = state_mut(w, id);
            let count = state.vain_searches.saturating_add(1);
            state.vain_searches = if count < REPORT { count } else { VAIN_SEARCHES };
            let Some(building) = state.building.filter(|_| count > VAIN_SEARCHES) else { return };
            let Some(b) = w.s.buildings.get_mut(building) else { return };
            b.cannot_work = true;
            if count >= REPORT {
                let (player, at) = (b.player, b.pos);
                w.notify(Notice::NoWork { player, building, at });
            }
        }),
        sleep(pause),
        fail(),
    ])
}

/// The worker got another area: it counts from the start again.
pub(crate) fn forget_vain_searches(w: &mut World<'_>, id: MovableId) {
    if let Some(m) = w.s.movables.get_mut(id)
        && let Job::Worker(state) = &mut m.job
    {
        state.vain_searches = 0;
    }
}

/// Does what the worker came for: plants, cuts.
pub(super) fn fulfil(goal: Goal) -> Node {
    test(move |w, id| {
        let m = me(w, id);
        let (pos, who) = (m.pos, m.walker());
        w.fulfil(goal, pos, who)
    })
}

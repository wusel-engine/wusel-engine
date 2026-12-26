// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Carriers. They bring goods from an offer to a request, and everybody else
//! begins as one of them: a carrier who fetches the tool takes up the
//! profession.

use super::common::*;
use super::tree::*;
use super::{Job, Movable, me, me_mut, units};
use crate::arena::{BuildingId, Key, MovableId};
use crate::building::barrack;
use crate::economy::Opening;
use crate::economy::goods::OfferPriority;
use crate::geo::{Dir, Pos};
use crate::kinds::{Action, MovableKind, People};
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bearer {
    /// Without a bed they sit around and do nothing.
    pub has_bed: bool,
    /// Is in the partition's list of those without work.
    waits: bool,
    pub errand: Errand,
}

/// What a carrier was told to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Errand {
    #[default]
    Nothing,
    /// Bring one good. The offer is there until the good is in the hands.
    Carry { offer: Option<Key>, request: Key },
    /// Fetch the tool, if one is needed, and take up a profession.
    Learn { offer: Option<Key>, opening: Opening },
    /// Fetch a weapon and become a soldier.
    Enlist { barrack: BuildingId },
}

impl Errand {
    /// The good that is fetched first.
    pub fn offer(&self) -> Option<Key> {
        match self {
            Errand::Carry { offer, .. } | Errand::Learn { offer, .. } => *offer,
            _ => None,
        }
    }

    /// Where the good goes.
    pub fn request(&self) -> Option<Key> {
        match self {
            Errand::Carry { request, .. } => Some(*request),
            _ => None,
        }
    }
}

fn state<'a>(w: &'a World<'_>, id: MovableId) -> &'a Bearer {
    match &me(w, id).job {
        Job::Bearer(b) => b,
        _ => unreachable!("only carriers run this tree"),
    }
}

fn state_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Bearer {
    match &mut me_mut(w, id).job {
        Job::Bearer(b) => b,
        _ => unreachable!("only carriers run this tree"),
    }
}

pub(super) fn tree() -> Node {
    guards(vec![
        flee(give_up),
        guard(is_homeless, idle_with(homeless())),
        guard(
            |w, id| matches!(state(w, id).errand, Errand::Enlist { .. }),
            select(vec![
                seq(vec![
                    go_to(|w, id| match state(w, id).errand {
                        Errand::Enlist { barrack } => w.s.buildings.get(barrack).map(|b| b.door()),
                        _ => None,
                    }),
                    test(enlist),
                ]),
                act(give_up),
            ]),
        ),
        guard(
            |w, id| matches!(state(w, id).errand, Errand::Learn { .. }),
            select(vec![
                seq(vec![
                    select(vec![test(|w, id| state(w, id).errand.offer().is_none()), fetch()]),
                    act(change_profession),
                ]),
                act(give_up),
            ]),
        ),
        guard(
            |w, id| matches!(state(w, id).errand, Errand::Carry { .. }),
            after(
                let_go,
                select(vec![
                    seq(vec![
                        fetch(),
                        be_at(
                            |w, id| Some(w.s.economy.requests.get(state(w, id).errand.request()?)?.at),
                            |w, id| state(w, id).errand.request().is_some_and(|r| w.is_request_active(r)),
                        ),
                        crouch(act(deliver)),
                    ]),
                    act(give_up),
                ]),
            ),
        ),
        guard(
            |w, id| !state(w, id).waits,
            act(|w, id| {
                let b = state_mut(w, id);
                b.waits = true;
                b.errand = Errand::Nothing;
                w.wait_for_work(id);
            }),
        ),
        nothing_to_do(),
    ])
}

/// Like [`go_to_while`], but whoever stands there already is there. In
/// JSettlers they give up, are the closest once more and get the same errand
/// again; when others who want to go there stand around them, for ever.
fn be_at(
    to: impl Fn(&World, MovableId) -> Option<Pos> + Copy + Send + Sync + 'static,
    go_on: impl Fn(&mut World<'_>, MovableId) -> bool + Send + Sync + 'static,
) -> Node {
    select(vec![test(move |w, id| to(w, id) == Some(me(w, id).pos)), go_to_while(to, go_on)])
}

/// Goes to the offer and takes the good.
fn fetch() -> Node {
    seq(vec![
        be_at(
            |w, id| Some(w.s.economy.offers.get(state(w, id).errand.offer()?)?.at),
            |w, id| {
                let errand = state(w, id).errand;
                let least = errand.request().map_or(OfferPriority::Low, |r| w.least_offer(r));
                errand.offer().is_some_and(|o| w.is_offer_valid(o, least))
            },
        ),
        crouch(test(|w, id| {
            let Some(key) = state(w, id).errand.offer() else { return false };
            let Some(good) = w.s.economy.offers.get(key).map(|o| o.good) else { return false };
            let pos = me(w, id).pos;
            // somebody else may have taken it
            let taken = w.take_good(pos, good);
            w.offer_taken(key);
            if let Errand::Carry { offer, .. } | Errand::Learn { offer, .. } = &mut state_mut(w, id).errand {
                *offer = None;
            }
            me_mut(w, id).carries = taken.then_some(good);
            taken
        })),
    ])
}

fn deliver(w: &mut World<'_>, id: MovableId) {
    let m = me_mut(w, id);
    let (pos, good) = (m.pos, m.carries.take());
    let Errand::Carry { request, .. } = std::mem::take(&mut state_mut(w, id).errand) else { return };
    let Some(good) = good else { return w.delivery_failed(request) };
    if w.put_good(pos, good) {
        w.delivered(request);
    } else {
        w.delivery_failed(request);
        w.drop_good_near(pos, good);
    }
}

/// What a carrier is on the way to become.
pub(crate) fn learns(m: &Movable) -> Option<Opening> {
    match &m.job {
        Job::Bearer(Bearer { errand: Errand::Learn { opening, .. }, .. }) => Some(*opening),
        _ => None,
    }
}

/// The barrack a carrier is on the way to.
pub(crate) fn enlists(m: &Movable) -> Option<BuildingId> {
    match m.job {
        Job::Bearer(Bearer { errand: Errand::Enlist { barrack }, .. }) => Some(barrack),
        _ => None,
    }
}

fn change_profession(w: &mut World<'_>, id: MovableId) {
    let Errand::Learn { opening, .. } = std::mem::take(&mut state_mut(w, id).errand) else { return };
    w.profession_taken(opening);
    me_mut(w, id).carries = None;
    w.change_kind(id, opening.kind);
    w.made(id);
}

fn enlist(w: &mut World<'_>, id: MovableId) -> bool {
    let Errand::Enlist { barrack } = state(w, id).errand else { return false };
    let Some(kind) = barrack::take_weapon(w, barrack) else { return false };
    let to = barrack::meeting_place(w, barrack);
    state_mut(w, id).errand = Errand::Nothing;
    w.change_kind(id, kind);
    w.made(id);
    if let Some(to) = to {
        units::send(w, id, to);
    }
    true
}

/// Lets go of everything and tells those who count on it.
fn give_up(w: &mut World<'_>, id: MovableId) {
    let_go(w, id);
    let errand = std::mem::take(&mut state_mut(w, id).errand);
    if let Some(offer) = errand.offer() {
        w.release_offer(offer);
    }
    match errand {
        Errand::Nothing => {}
        Errand::Carry { request, .. } => w.delivery_failed(request),
        Errand::Learn { opening, .. } => w.profession_failed(opening),
        Errand::Enlist { barrack } => barrack::recruit_failed(w, barrack),
    }
}

pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    give_up(w, id);
    if state(w, id).has_bed {
        let player = me(w, id).player;
        w.s.players[player as usize].beds.leave();
    }
    w.wait_no_more(id);
}

// --- beds ---

fn is_homeless(w: &mut World<'_>, id: MovableId) -> bool {
    let player = me(w, id).player as usize;
    if state(w, id).has_bed && w.s.players[player].beds.is_lost() {
        state_mut(w, id).has_bed = false;
        give_up(w, id);
    }
    if !state(w, id).has_bed && w.s.players[player].beds.take_free() {
        state_mut(w, id).has_bed = true;
    }
    !state(w, id).has_bed
}

fn homeless() -> Node {
    let between =
        |min: i32, max: i32| move |w: &mut World<'_>, _: MovableId| w.s.rng.range(min, max) as u32;
    let sits_down = seq(vec![
        test(|w, id| w.s.players[me(w, id).player as usize].people != People::Amazon),
        play(Action::Homeless1, 1500),
        anyway(times_by(
            between(2, 6),
            select(vec![
                sometimes(1, 8, look_to(|w, _| Some(Dir::ALL[w.s.rng.below(6) as usize]))),
                sometimes(7, 8, play_for(Action::HomelessIdle, between(1000, 3000))),
                sometimes(1, 2, play_for(Action::Homeless2, between(1300, 1700))),
                play_for(Action::Homeless3, between(1300, 1600)),
            ]),
        )),
        play_for(Action::Homeless4, between(1100, 1600)),
    ]);
    let amazon = seq(vec![
        play(Action::Homeless1, 2000),
        play_for(Action::HomelessIdle, between(1000, 3000)),
        play(Action::Homeless2, 2000),
    ]);
    select(vec![sometimes(3, 4, select(vec![sits_down, amazon])), sleep(3000)])
}

// --- orders of the partition ---

/// Who is called was waiting; everything else would be a mistake in the lists.
fn send(w: &mut World<'_>, id: MovableId, errand: Errand) -> bool {
    let Some(Job::Bearer(b)) = w.s.movables.get_mut(id).map(|m| &mut m.job) else { return false };
    if !b.waits {
        return false;
    }
    b.waits = false;
    b.errand = errand;
    if let Some(offer) = errand.offer() {
        w.promise_offer(offer);
    }
    true
}

pub(crate) fn carry(w: &mut World<'_>, id: MovableId, offer: Key, request: Key) {
    if send(w, id, Errand::Carry { offer: Some(offer), request }) {
        w.promise_delivery(request);
    }
}

pub(crate) fn take_profession(w: &mut World<'_>, id: MovableId, opening: Opening, offer: Option<Key>) -> bool {
    send(w, id, Errand::Learn { offer, opening })
}

pub(crate) fn take_weapon(w: &mut World<'_>, id: MovableId, barrack: BuildingId) -> bool {
    send(w, id, Errand::Enlist { barrack })
}

/// A digger or bricklayer puts the tool down and is a carrier again.
pub(crate) fn give_up_profession(w: &mut World<'_>, id: MovableId) {
    let Some(m) = w.s.movables.get(id) else { return };
    if let Some(tool) = m.kind.tool() {
        w.drop_good_near(m.pos, tool);
    }
    w.change_kind(id, MovableKind::Bearer);
}

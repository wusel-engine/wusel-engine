// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Healers call wounded soldiers and specialists to their house, one after the
//! other, and heal everyone who stands in front of it.

use super::common::*;
use super::crafts::Craft;
use super::tree::*;
use super::worker::*;
use super::{Job, Movable, me, units};
use crate::arena::MovableId;
use crate::geo::{Circle, Dir, Pos};
use crate::kinds::Action::Action1;
use crate::numbers::Numbers;
use crate::state::World;

/// How often a healer looks for wounded; JSettlers does it in every turn.
const LOOK_PERIOD: u32 = 500;
/// So close to the place in front of the house a called patient is there.
const NEAR: i32 = 5;

pub(super) fn healer() -> Node {
    seq(vec![
        wait_until(vec![
            may_work(),
            select(vec![
                test(|w, id| {
                    call_wounded(w, id);
                    find_patient(w, id)
                }),
                seq(vec![sleep(LOOK_PERIOD), fail()]),
            ]),
        ]),
        show(),
        anyway(seq(vec![
            test(heal),
            look_to(|w, id| {
                let patient = w.s.movables.get(patients(w, id).1?)?;
                Some(Dir::towards(me(w, id).pos, patient.pos))
            }),
            play_for(Action1, time_of(|h| h.time)),
        ])),
        hide(),
        rest(),
    ])
}

/// Who was called, and who is treated.
fn patients(w: &World<'_>, id: MovableId) -> (Option<MovableId>, Option<MovableId>) {
    match state(w, id).craft {
        Craft::Patients { called, treated } => (called, treated),
        _ => (None, None),
    }
}

fn heal_spot(w: &World<'_>, id: MovableId) -> Option<Pos> {
    home(w, id).map(|b| b.pos.plus(b.data().heal))
}

fn needs_treatment(m: &Movable, numbers: &Numbers) -> bool {
    matches!(m.job, Job::Unit(_)) && m.is_wounded(numbers) && units::obeys(m)
}

/// Calls the weakest of the wounded in the work area, unless somebody is on
/// the way already. Whoever has an order of the player carries it out first.
fn call_wounded(w: &mut World<'_>, id: MovableId) {
    let Some(spot) = heal_spot(w, id) else { return };
    let (called, treated) = patients(w, id);
    let comes = |m: &Movable| needs_treatment(m, &w.s.numbers) && (units::seeks_healer(m) || m.pos.distance(spot) <= NEAR);
    if called.and_then(|c| w.s.movables.get(c)).is_some_and(comes) {
        return;
    }
    let Some(b) = home(w, id) else { return };
    let (area, player) = (Circle::new(b.work_center, w.s.numbers.house(b.kind).radius), b.player);
    let wounded = area
        .places()
        .filter_map(|p| w.movable_at(p))
        .filter(|m| m.player == player && needs_treatment(m, &w.s.numbers) && !units::has_order(m))
        .filter(|m| w.g.connected(m.pos, spot, false))
        .min_by_key(|m| m.health)
        .map(|m| m.id);
    if let Some(patient) = wounded {
        units::send_to_healer(w, patient, spot);
    }
    state_mut(w, id).craft = Craft::Patients { called: wounded, treated };
}

/// Whether there is somebody to heal: the one who was called, or anybody of
/// the team in front of the house.
fn find_patient(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(spot) = heal_spot(w, id) else { return false };
    let called = patients(w, id).0;
    let team = me(w, id).player;
    let fits = |m: &&Movable| needs_treatment(m, &w.s.numbers) && w.same_team(m.player, team);
    let at_the_door = std::iter::once(spot).chain(spot.neighbours());
    let guest = called
        .and_then(|c| w.s.movables.get(c))
        .filter(|m| m.visible && m.pos.distance(spot) <= NEAR)
        .into_iter()
        .chain(at_the_door.filter_map(|p| w.movable_at(p)))
        .find(fits)
        .map(|m| m.id);
    if guest.is_none()
        && let Some(other) = w.movable_at(spot).map(|m| m.id)
    {
        // whoever is well takes the place away from others
        w.ask_to_leave(other);
    }
    state_mut(w, id).craft = Craft::Patients { called, treated: guest };
    guest.is_some()
}

fn heal(w: &mut World<'_>, id: MovableId) -> bool {
    let (called, treated) = patients(w, id);
    let Some(patient) = treated else { return false };
    w.heal(patient);
    let called = called.filter(|_| called != treated);
    state_mut(w, id).craft = Craft::Patients { called, treated };
    true
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Machines of war: catapults, ballistas, cannons and gongs. They go where they
//! are sent, but not over mountains nor right beside trees, stones and houses
//! ([`crate::path::Walker::large`]). There they shoot at buildings of enemies,
//! the nearest first, and at people if there are none, as long as they have
//! ammunition. Halls give it to machines that stand close to them.
//!
//! On the way to a place they stop and shoot when a building beside that place
//! is in reach, so that one can send them to a building. Whoever is told to
//! walk ([`Mode::Walk`]) shoots only when they are there.

use super::common::*;
use super::route::go_far;
use super::tree::*;
use super::units::{self, Mode, state, state_mut, unit};
use super::{Job, Movable, me};
use crate::arena::{BuildingId, MovableId};
use crate::building::{Building, machine_hall};
use crate::fog::View;
use crate::geo::{Dir, Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Action, BuildingKind, MovableKind};
use crate::state::World;
use crate::war::{Look, Target};
use serde::{Deserialize, Serialize};

/// A building so close to where the machine is sent is what it is sent to.
const BESIDE_GOAL: i32 = 10;
/// Time between two looks for something to shoot at.
const LOOK_PERIOD: u32 = 1000;
/// Halls give ammunition up to so far from their door.
pub(crate) const SUPPLY_RADIUS: i32 = 12;

/// What it shoots at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Aim {
    Building(BuildingId),
    Person(MovableId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    /// Shots left.
    pub ammo: u8,
    pub aim: Option<Aim>,
    /// Goes to this place beside a hall for ammunition.
    pub(super) collects: Option<Pos>,
    looks_at: u32,
}

impl Movable {
    /// The shots a machine of war has left; `None` for everybody else, and for
    /// those that take mana.
    pub fn ammo(&self) -> Option<u8> {
        match &self.job {
            Job::Unit(u) if self.kind.is_machine() && !self.kind.takes_mana() => Some(u.machine.ammo),
            _ => None,
        }
    }
}

fn machine<'a>(w: &'a World<'_>, id: MovableId) -> &'a Machine {
    &state(w, id).machine
}

fn machine_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Machine {
    &mut state_mut(w, id).machine
}

pub(super) fn tree() -> Node {
    guards(vec![
        units::take_order(),
        shoot(),
        guard(
            |w, id| machine(w, id).collects.is_some(),
            after(
                |w, id| {
                    if let Some(unit) = unit(w, id) {
                        unit.machine.collects = None;
                    }
                },
                seq(vec![go_far(|w, id| machine(w, id).collects), act(take_supplies)]),
            ),
        ),
        units::carry_out_order(),
        nothing_to_do(),
    ])
}

// --- shooting ---

/// What a blow takes of the player's mana, if it does.
fn mana(w: &World, id: MovableId) -> Option<u32> {
    let kind = me(w, id).kind;
    w.s.numbers.machine_kind(kind).filter(|_| kind.takes_mana()).map(|n| n.mana)
}

/// Ammunition, if it needs any, or the mana for a blow.
fn can_shoot(w: &World, id: MovableId) -> bool {
    match mana(w, id) {
        Some(mana) => w.s.players.get(me(w, id).player as usize).is_some_and(|p| p.mana.amount >= mana),
        None => machine(w, id).ammo > 0 || w.s.numbers.machine_kind(me(w, id).kind).is_some_and(|m| m.load == 0),
    }
}

fn use_shot(w: &mut World, id: MovableId) {
    let player = me(w, id).player as usize;
    if let Some(mana) = mana(w, id) {
        if let Some(p) = w.s.players.get_mut(player) {
            p.mana.amount = p.mana.amount.saturating_sub(mana);
        }
    } else {
        let machine = machine_mut(w, id);
        machine.ammo = machine.ammo.saturating_sub(1);
    }
}

fn shoot() -> Guard {
    guard(
        has_target,
        anyway(seq(vec![
            look_to(|w, id| target_place(w, id).map(|p| Dir::towards(me(w, id).pos, p))),
            play_and(Action::Action1, |w, id| w.s.numbers.person(me(w, id).kind).attack_time, release, |w, id| {
                if let Some(at) = target_place(w, id) {
                    use_shot(w, id);
                    w.launch(id, at);
                }
            }),
        ])),
    )
}

/// When the shot leaves the machine, in hundredths of the time for it; the
/// rest is spent on loading the next one. This is how the pictures show it.
fn release(kind: MovableKind) -> u32 {
    match kind {
        MovableKind::Catapult | MovableKind::StoneThrower => 6,
        MovableKind::Ballista | MovableKind::ArrowThrower => 10,
        MovableKind::Cannon | MovableKind::PowderThrower => 40,
        _ => 25,
    }
}

/// Where the target is, if it is still there, an enemy's and in reach.
fn target_place(w: &World, id: MovableId) -> Option<Pos> {
    let m = me(w, id);
    let place = match machine(w, id).aim.filter(|_| can_shoot(w, id))? {
        Aim::Building(b) => w.s.buildings.get(b).filter(|b| !w.same_team(b.player, m.player)).map(|b| b.pos),
        Aim::Person(p) => w.place_of(Target::Movable(p), m.player),
    }?;
    is_in_reach(w, m, place).then_some(place)
}

fn is_in_reach(w: &World, m: &Movable, p: Pos) -> bool {
    let person = w.s.numbers.person(m.kind);
    (person.range_min..=person.range).contains(&m.pos.distance(p))
}

fn has_target(w: &mut World, id: MovableId) -> bool {
    let unit = state(w, id);
    let is_on_the_way = unit.goes_to.is_some() || unit.machine.collects.is_some();
    let must_go = is_on_the_way && (unit.mode != Mode::Attack || unit.machine.collects.is_some());
    if must_go || !can_shoot(w, id) {
        return false;
    }
    if target_place(w, id).is_some() {
        return true;
    }
    let now = w.s.now;
    if now < machine(w, id).looks_at {
        return false;
    }
    let aim = find_target(w, id);
    let machine = machine_mut(w, id);
    (machine.aim, machine.looks_at) = (aim, now + LOOK_PERIOD);
    aim.is_some()
}

fn find_target(w: &World, id: MovableId) -> Option<Aim> {
    let m = me(w, id);
    let goal = state(w, id).goes_to;
    let from = goal.unwrap_or(m.pos);
    let fits = |b: &&Building| {
        !w.same_team(b.player, m.player)
            && is_in_reach(w, m, b.pos)
            && goal.is_none_or(|p| p.distance(b.pos) <= BESIDE_GOAL)
            && w.view(m.player, b.pos) != View::Unknown
    };
    let building = w.s.buildings.iter().filter(fits).min_by_key(|b| (b.pos.distance(from), b.id));
    if let Some(b) = building {
        return Some(Aim::Building(b.id));
    }
    if w.s.numbers.machine_kind(m.kind).is_none_or(|m| m.damage_people == 0) {
        return None;
    }
    let person = w.s.numbers.person(m.kind);
    let max = person.range.min(w.s.numbers.soldier_sight);
    let look = Look { player: m.player, from: m.pos, min: person.range_min, max, bowman: true, towers: false, guests: true };
    match goal.map_or_else(|| w.nearest_enemy(look), |_| None)? {
        Target::Movable(id) => Some(Aim::Person(id)),
        Target::Tower(_) => None,
    }
}

// --- ammunition ---

fn is_own_hall(b: &Building, player: u8) -> bool {
    b.player == player && b.kind == BuildingKind::MachineHall && b.is_finished()
}

/// Takes what the halls around have.
fn take_supplies(w: &mut World<'_>, id: MovableId) {
    let (pos, player) = (me(w, id).pos, me(w, id).player);
    let near = |b: &&Building| is_own_hall(b, player) && b.door().distance(pos) <= SUPPLY_RADIUS;
    let halls: Vec<BuildingId> = w.s.buildings.iter().filter(near).map(|b| b.id).collect();
    for hall in halls {
        supply(w, id, hall);
    }
}

/// A hall gives a machine as much as it needs and the hall has.
pub(crate) fn supply(w: &mut World<'_>, id: MovableId, hall: BuildingId) {
    let Some(m) = w.s.movables.get(id) else { return };
    let (Some(ammo), Some(numbers)) = (m.ammo(), w.s.numbers.machine_kind(m.kind)) else { return };
    let missing = numbers.load.saturating_sub(ammo);
    let kind = m.kind;
    let taken = machine_hall::take_ammo(w, hall, kind, missing);
    if let Some(unit) = unit(w, id) {
        unit.machine.ammo += taken;
    }
}

/// The machines of a player that stand close enough to the door of a hall.
pub(crate) fn machines_at(w: &World<'_>, player: u8, door: Pos) -> Vec<MovableId> {
    let near = |m: &&Movable| m.player == player && m.kind.is_machine() && m.visible && m.pos.distance(door) <= SUPPLY_RADIUS;
    w.s.movables.iter().filter(near).map(|m| m.id).collect()
}

/// The player sends a machine for ammunition: to the nearest hall, if possible
/// one that has some. False if there is none it can go to.
pub(crate) fn send_for_ammo(w: &mut World<'_>, id: MovableId) -> bool {
    let Some(m) = w.s.movables.get(id).filter(|m| m.ammo().is_some() && m.visible) else { return false };
    let (pos, who) = (m.pos, m.walker());
    let is_free = |p: Pos| p == pos || w.g.standing(p) == Standing::Nobody;
    let place = |b: &Building| {
        let mut around = rings(b.door(), 1, SUPPLY_RADIUS);
        around.find(|&p| w.g.inside(p) && !who.is_blocked(&*w.g, p) && is_free(p) && w.g.connected(pos, p, false))
    };
    let halls = w.s.buildings.iter().filter(|b| is_own_hall(b, m.player) && b.people_builds(m.kind));
    let halls = halls.filter_map(|b| Some((b.ammo_left() == 0, b.door().distance(pos), b.id, place(b)?)));
    let Some((_, _, _, at)) = halls.min_by_key(|h| (h.0, h.1, h.2)) else { return false };
    units::forget_orders(w, id);
    machine_mut(w, id).collects = Some(at);
    true
}

/// The machines of maps have all the ammunition they can carry.
pub(crate) fn fill(w: &mut World<'_>, id: MovableId) {
    let load = w.s.movables.get(id).and_then(|m| w.s.numbers.machine_kind(m.kind)).map(|n| n.load);
    if let (Some(load), Some(unit)) = (load, unit(w, id)) {
        unit.machine.ammo = load;
    }
}

#[cfg(test)]
pub(crate) fn empty(w: &mut World<'_>, id: MovableId) {
    if let Some(unit) = unit(w, id) {
        unit.machine.ammo = 0;
    }
}

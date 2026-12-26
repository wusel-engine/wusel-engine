// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Towers and castles. A tower with a soldier inside holds the land around it.
//!
//! Every place for a soldier ([`crate::data::BuildingData::garrison`]) is in
//! one of the states of [`Place`]. The player says how many are wanted; the
//! tower calls the nearest free soldiers by itself. Enemies break the door,
//! then fight with the soldiers one after the other, and whoever finds nobody
//! left takes the tower.

use super::{Building, Part};
use crate::arena::{BuildingId, MovableId};
use crate::data::GarrisonPlace;
use crate::geo::{Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Arm, MovableKind, People, SoldierClass};
use crate::movable::soldier;
use crate::notify::Notice;
use crate::objects::Effect;
use crate::read::Reader;
use crate::state::{State, World};
use crate::war::{Hit, Target};
use serde::{Deserialize, Serialize};

/// How far the land of a small tower reaches, and from where it calls soldiers.
/// These are the usual numbers; a game has its own ones in
/// [`crate::state::State::numbers`].
pub const RADIUS: i32 = 31;
pub const CALL_RADIUS: i32 = 100;
const FREE_PLACE_RADIUS: i32 = 40;
const PERIOD: u32 = 500;
/// A new door is strong. One that was broken is mended to the second number and
/// grows by the third with every turn, up to the first. They are parts of the
/// health of a new door.
const WHOLE: i32 = 50;
const MENDED: i32 = 500;
const GROWS: i32 = 5000;
/// A tower waits so long when a soldier it called did not come.
const PAUSE: u32 = 3000;
const GHOST_TIME: u32 = 1000;

/// Whom a tower wants.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Wish {
    /// Anybody who fits the place.
    Class(SoldierClass),
    /// Only one of these.
    Arm(Arm),
}

/// A place for one soldier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// Nobody is wanted here.
    Empty,
    Wanted(Wish),
    /// Called and on the way.
    Coming(Wish, MovableId),
    Inside(MovableId),
    /// Fights at the door and comes back afterwards.
    AtDoor(MovableId),
}

impl Place {
    /// Who is here or on the way.
    pub fn soldier(self) -> Option<MovableId> {
        match self {
            Place::Empty | Place::Wanted(_) => None,
            Place::Coming(_, id) | Place::Inside(id) | Place::AtDoor(id) => Some(id),
        }
    }

    /// Somebody is in the tower.
    pub fn is_taken(self) -> bool {
        matches!(self, Place::Inside(_) | Place::AtDoor(_))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tower {
    /// Somebody was inside, so the land belongs to the owner.
    pub holds_land: bool,
    /// In the order of [`crate::numbers::Numbers::garrison`]; none before the
    /// tower is finished.
    pub places: Vec<Place>,
    /// Health of the door in [`crate::kinds::HEALTH_UNIT`]s; 0: broken.
    pub door: i32,
    /// Those who shall leave, the first one next.
    leaving: Vec<MovableId>,
    /// No soldier is called before this time.
    pause: u32,
}

impl Tower {
    /// Somebody is inside.
    pub fn is_manned(&self) -> bool {
        self.places.iter().any(|p| p.is_taken())
    }

    /// Everybody inside, the one at the door too.
    pub fn soldiers(&self) -> impl Iterator<Item = MovableId> {
        self.places.iter().filter_map(|p| match p {
            Place::Inside(id) | Place::AtDoor(id) => Some(*id),
            _ => None,
        })
    }

    /// Who fights at the door.
    pub fn defender(&self) -> Option<MovableId> {
        self.places.iter().find_map(|p| if let Place::AtDoor(id) = p { Some(*id) } else { None })
    }

    pub(super) fn is_sound(&self, places: usize) -> bool {
        self.places.len() == places || self.places.is_empty()
    }

    fn place_of(&self, id: MovableId) -> Option<usize> {
        self.places.iter().position(|p| p.soldier() == Some(id))
    }

    /// Asks for one more soldier of a class; false when there is no place.
    fn want(&mut self, garrison: &[GarrisonPlace], class: SoldierClass, wish: Wish) -> bool {
        let mut places = self.places.iter_mut().zip(garrison);
        let place = places.find(|(p, g)| **p == Place::Empty && g.class == class);
        place.map(|(p, _)| *p = Place::Wanted(wish)).is_some()
    }
}

/// How many soldiers of a class are in a tower, for showing it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Garrison {
    pub inside: u8,
    pub coming: u8,
    pub wanted: u8,
    /// Places in all.
    pub places: u8,
}

fn garrison<'a>(s: &'a State, b: &Building) -> &'a [GarrisonPlace] {
    s.numbers.garrison(b.people, b.kind)
}

/// A tower together with its places, to change it.
fn with_garrison<'a>(s: &'a mut State, id: BuildingId) -> Option<(&'a mut Tower, &'a [GarrisonPlace])> {
    let b = s.buildings.get_mut(id)?;
    let garrison = s.numbers.garrison(b.people, b.kind);
    match &mut b.part {
        Part::Tower(t) => Some((t, garrison)),
        _ => None,
    }
}

/// A part of the health of a new door.
fn part_of_door(s: &State, id: BuildingId, part: i32) -> i32 {
    s.buildings.get(id).map_or(0, |b| (s.numbers.house(b.kind).door / part).max(1))
}

fn tower_mut<'a>(w: &'a mut World<'_>, id: BuildingId) -> Option<&'a mut Tower> {
    match &mut w.s.buildings.get_mut(id)?.part {
        Part::Tower(t) => Some(t),
        _ => None,
    }
}

fn tower<'a>(s: &'a State, id: BuildingId) -> Option<(&'a Building, &'a Tower)> {
    let b = s.buildings.get(id)?;
    match &b.part {
        Part::Tower(t) => Some((b, t)),
        _ => None,
    }
}

pub(super) fn finished(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let b = w.s.buildings.get(id)?;
    let (door, health) = (b.door(), w.s.numbers.house(b.kind).door);
    let is_guest = w.s.is_guest(b.player);
    let (t, garrison) = with_garrison(w.s, id)?;
    t.places = vec![Place::Empty; garrison.len()];
    t.door = health;
    if !is_guest {
        t.want(garrison, SoldierClass::Infantry, Wish::Class(SoldierClass::Infantry));
    }
    w.s.war.towers.push((door, id));
    // not all towers of a map at the same time
    Some(PERIOD + w.s.rng.below(200))
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    let (whole, grows) = (part_of_door(w.s, id, WHOLE), part_of_door(w.s, id, GROWS));
    let t = tower_mut(w, id)?;
    if t.door > 0 && t.door < whole {
        t.door = (t.door + grows).min(whole);
    }
    mend_door(w, id);
    let_out(w, id);
    call_soldier(w, id);
    Some(PERIOD)
}

/// A damaged door becomes whole again when nobody has hit it for some time, if the
/// numbers say so.
fn mend_door(w: &mut World<'_>, id: BuildingId) {
    let (calm, time) = (w.s.numbers.door_calm, w.s.numbers.door_mend);
    let is_calm = |&last: &u32| w.s.now.saturating_sub(last) >= calm;
    if time == 0 || !w.s.hits.get(&id).is_some_and(is_calm) {
        return;
    }
    let whole = part_of_door(w.s, id, 1);
    let grows = (whole as i64 * PERIOD as i64 / time as i64).clamp(1, whole as i64) as i32;
    let Some(t) = tower_mut(w, id).filter(|t| t.door > 0) else { return };
    t.door = (t.door + grows).min(whole);
    if t.door == whole {
        w.s.hits.remove(&id);
    }
}

/// The tower takes the land around it. (Guests have theirs from the other game.)
pub(crate) fn take_land(w: &mut World<'_>, id: BuildingId) {
    if w.s.is_guest_tower(id) {
        return;
    }
    let Some(b) = w.s.buildings.get_mut(id) else { return };
    let (player, at, ground) = (b.player, b.pos, b.data().area_at(b.pos).collect());
    let radius = w.s.numbers.house(b.kind).territory;
    if let Part::Tower(tower) = &mut b.part
        && !std::mem::replace(&mut tower.holds_land, true)
    {
        w.add_tower(player, at, radius, ground);
    }
}

pub(super) fn removed(w: &mut World<'_>, b: &Building, tower: &Tower) {
    if tower.holds_land {
        w.remove_tower(b.pos);
    }
    w.s.war.towers.retain(|t| t.1 != b.id);
    w.s.hits.remove(&b.id);
    for place in &tower.places {
        match *place {
            Place::Coming(_, id) => soldier::dismiss(w, id),
            Place::Inside(id) | Place::AtDoor(id) => {
                w.s.war.lookouts.retain(|l| l.1 != id);
                match free_place(w, b.door()) {
                    Some(p) => soldier::go_outside(w, id, p),
                    None => {
                        soldier::dismiss(w, id);
                        w.kill(id);
                    }
                }
            }
            Place::Empty | Place::Wanted(_) => {}
        }
    }
}

fn free_place(w: &World<'_>, p: Pos) -> Option<Pos> {
    rings(p, 0, FREE_PLACE_RADIUS).find(|&q| !w.g.is_blocked(q) && w.g.standing(q) == Standing::Nobody)
}

// --- soldiers come and go ---

/// Calls the nearest soldier who is wanted.
fn call_soldier(w: &mut World<'_>, id: BuildingId) {
    let Some((b, t)) = tower(w.s, id) else { return };
    let places = t.places.iter().zip(garrison(w.s, b));
    let wishes: Vec<(Wish, SoldierClass)> =
        places.filter_map(|(p, g)| if let Place::Wanted(wish) = p { Some((*wish, g.class)) } else { None }).collect();
    if wishes.is_empty() || w.s.now < t.pause {
        return;
    }
    let (door, player) = (b.door(), b.player);
    let fits = |kind: MovableKind| {
        // the place for exactly this arm first; whoever changed sides may stand elsewhere than
        // the others of the arm
        let (arm, class) = (kind.arm()?, kind.soldier_class()?);
        [Wish::Arm(arm), Wish::Class(class)].into_iter().find(|&wish| wishes.contains(&(wish, class)))
    };
    let candidates = w.s.movables.iter().filter(|m| m.player == player).filter_map(|m| {
        let wish = fits(m.kind)?;
        let distance = m.pos.distance(door);
        (distance <= w.s.numbers.call_radius && soldier::is_free(w.s, m.id) && w.g.connected(m.pos, door, false))
            .then_some((distance, m.id, wish))
    });
    let Some((_, soldier, wish)) = candidates.min_by_key(|c| (c.0, c.1)) else { return };
    if soldier::call(w, soldier, id)
        && let Some(t) = tower_mut(w, id)
        && let Some(place) = t.places.iter_mut().find(|p| **p == Place::Wanted(wish))
    {
        *place = Place::Coming(wish, soldier);
    }
}

/// The soldier will not come after all.
pub(crate) fn soldier_failed(w: &mut World<'_>, id: BuildingId, soldier: MovableId) {
    let now = w.s.now;
    let Some(t) = tower_mut(w, id) else { return };
    for place in &mut t.places {
        if let Place::Coming(wish, who) = *place
            && who == soldier
        {
            *place = Place::Wanted(wish);
            t.pause = now + PAUSE;
        }
    }
}

/// Where a bowman on the tower looks out.
pub(crate) fn lookout(w: &World<'_>, id: BuildingId, soldier: MovableId) -> Option<Pos> {
    let (b, t) = tower(w.s, id)?;
    let place = garrison(w.s, b).get(t.place_of(soldier)?)?;
    // his place is high up; this is where he seems to be on the ground
    Some(b.pos.plus(place.at).plus((3, 6)))
}

/// A soldier goes into the tower; false if there is no place.
pub(crate) fn enter(w: &mut World<'_>, id: BuildingId, soldier: MovableId) -> bool {
    let Some(t) = tower_mut(w, id) else { return false };
    let Some(place) = t.place_of(soldier) else { return false };
    t.places[place] = Place::Inside(soldier);
    settle_in(w, id, soldier);
    take_land(w, id);
    true
}

/// Puts a soldier on the place the tower has for it.
fn settle_in(w: &mut World<'_>, id: BuildingId, soldier: MovableId) {
    let Some((b, t)) = tower(w.s, id) else { return };
    let Some(&place) = t.place_of(soldier).and_then(|p| garrison(w.s, b).get(p)) else { return };
    let at = b.pos.plus(place.at);
    soldier::go_inside(w, soldier, id, at);
    if place.class == SoldierClass::Bowman
        && let Some(p) = lookout(w, id, soldier)
    {
        w.s.war.lookouts.push((p, soldier));
    }
}

/// Where soldiers of an arm of the owner stand.
fn class_of(s: &State, id: BuildingId, arm: Arm) -> SoldierClass {
    let owner = s.buildings.get(id).and_then(|b| s.players.get(b.player as usize));
    owner.map_or(People::Roman, |p| p.people).soldier_class(arm)
}

/// Puts a new soldier into a tower, as on the maps; `None` if there is no
/// place.
pub(crate) fn station(w: &mut World<'_>, id: BuildingId, kind: MovableKind) -> Option<MovableId> {
    let class = kind.soldier_class()?;
    let (b, t) = tower(w.s, id)?;
    let (player, at) = (b.player, b.door());
    let is_open = |p: &Place| matches!(p, Place::Empty | Place::Wanted(_));
    // a wanted place first
    let mut open: Vec<usize> =
        (0..t.places.len()).filter(|&i| is_open(&t.places[i]) && garrison(w.s, b)[i].class == class).collect();
    open.sort_by_key(|&i| t.places[i] == Place::Empty);
    let place = *open.first()?;
    let at = free_place(w, at)?;
    let soldier = w.add_movable(kind, player, at);
    tower_mut(w, id)?.places[place] = Place::Inside(soldier);
    settle_in(w, id, soldier);
    take_land(w, id);
    Some(soldier)
}

/// One of those who shall leave goes out as soon as the door is free.
fn let_out(w: &mut World<'_>, id: BuildingId) {
    let Some(t) = tower_mut(w, id) else { return };
    let Some(&soldier) = t.leaving.first() else { return };
    let place = t.place_of(soldier).map(|i| (i, t.places[i]));
    let Some((place, Place::Inside(_))) = place else {
        // it is dead, or fights at the door and comes back
        if place.is_none() {
            t.leaving.remove(0);
        }
        return;
    };
    let Some(door) = w.s.buildings.get(id).map(|b| b.door()) else { return };
    match w.g.standing(door) {
        Standing::Nobody => {
            if let Some(t) = tower_mut(w, id) {
                t.leaving.remove(0);
                t.places[place] = Place::Empty;
            }
            w.s.war.lookouts.retain(|l| l.1 != soldier);
            soldier::go_outside(w, soldier, door);
        }
        Standing::Own(other) => w.ask_to_leave(other),
        Standing::Other(_) => {}
    }
}

/// A soldier of the tower is dead or no soldier any more. Another one is
/// wanted.
pub(crate) fn soldier_gone(w: &mut World<'_>, id: BuildingId, soldier: MovableId) {
    w.s.war.lookouts.retain(|l| l.1 != soldier);
    let is_guest = w.s.is_guest_tower(id);
    let Some((t, garrison)) = with_garrison(w.s, id) else { return };
    if let Some(i) = t.place_of(soldier) {
        t.places[i] = if is_guest { Place::Empty } else { Place::Wanted(Wish::Class(garrison[i].class)) };
    }
}

// --- orders of the player ---

/// All places are to be filled.
pub(crate) fn fill(w: &mut World<'_>, id: BuildingId) {
    let Some((t, garrison)) = with_garrison(w.s, id) else { return };
    t.leaving.clear();
    for (place, data) in t.places.iter_mut().zip(garrison) {
        if *place == Place::Empty {
            *place = Place::Wanted(Wish::Class(data.class));
        }
    }
}

/// One more soldier is wanted.
pub(crate) fn want(w: &mut World<'_>, id: BuildingId, arm: Arm) -> bool {
    let class = class_of(w.s, id, arm);
    let Some((t, garrison)) = with_garrison(w.s, id) else { return false };
    t.want(garrison, class, Wish::Arm(arm))
}

/// Everyone but one goes out.
pub(crate) fn empty(w: &mut World<'_>, id: BuildingId) {
    let Some(t) = tower_mut(w, id) else { return };
    let keeps = [
        t.places.iter().position(|p| p.is_taken()),
        t.places.iter().position(|p| matches!(p, Place::Coming(..))),
        t.places.iter().position(|p| matches!(p, Place::Wanted(_))),
    ];
    let keep = keeps.into_iter().flatten().next();
    let mut dismissed = Vec::new();
    t.leaving.clear();
    for (_, place) in t.places.iter_mut().enumerate().filter(|(i, _)| Some(*i) != keep) {
        match *place {
            Place::Inside(id) | Place::AtDoor(id) => t.leaving.push(id),
            Place::Coming(_, id) => {
                dismissed.push(id);
                *place = Place::Empty;
            }
            Place::Wanted(_) => *place = Place::Empty,
            Place::Empty => {}
        }
    }
    dismissed.into_iter().for_each(|id| soldier::dismiss(w, id));
}

/// One soldier less; false when there is none of this arm or it would be the
/// last one.
pub(crate) fn send_out(w: &mut World<'_>, id: BuildingId, arm: Arm) -> bool {
    let arm_of = |w: &World<'_>, id: MovableId| w.s.movables.get(id).and_then(|m| m.kind.arm());
    let Some((_, t)) = tower(w.s, id) else { return false };
    let stays = |p: &&Place| **p != Place::Empty && !p.soldier().is_some_and(|s| t.leaving.contains(&s));
    if t.places.iter().filter(stays).count() <= 1 {
        return false;
    }
    let class = class_of(w.s, id, arm);
    let find = |wish: Wish| t.places.iter().position(|p| *p == Place::Wanted(wish));
    if let Some(i) = find(Wish::Arm(arm)).or(find(Wish::Class(class))) {
        if let Some(t) = tower_mut(w, id) {
            t.places[i] = Place::Empty;
        }
        return true;
    }
    let is_coming = |p: &Place| matches!(p, Place::Coming(_, s) if arm_of(w, *s) == Some(arm));
    if let Some(i) = t.places.iter().position(is_coming) {
        let soldier = t.places[i].soldier();
        if let Some(t) = tower_mut(w, id) {
            t.places[i] = Place::Empty;
        }
        soldier.into_iter().for_each(|s| soldier::dismiss(w, s));
        return true;
    }
    let taken = t.places.iter().filter(|p| p.is_taken()).filter_map(|p| p.soldier());
    let staying: Vec<MovableId> = taken.filter(|s| !t.leaving.contains(s)).collect();
    let goes = staying.iter().copied().find(|&s| arm_of(w, s) == Some(arm)).filter(|_| staying.len() > 1);
    let Some((goes, t)) = goes.zip(tower_mut(w, id)) else { return false };
    t.leaving.push(goes);
    true
}

// --- the fight at the door ---

pub(crate) fn can_be_hit(b: &Building) -> bool {
    b.is_finished() && matches!(&b.part, Part::Tower(t) if t.door > 0 || t.defender().is_some())
}

/// A door holds longer: for so many percent of a new one more.
pub(crate) fn fortify(w: &mut World<'_>, id: BuildingId, percent: i32) {
    let Some(whole) = w.s.buildings.get(id).map(|b| w.s.numbers.house(b.kind).door) else { return };
    if let Some(t) = tower_mut(w, id)
        && t.door > 0
    {
        t.door = t.door.max(whole / 100 * (100 + percent));
    }
}

/// Somebody hits the door or its defender.
pub(crate) fn hit(w: &mut World<'_>, id: BuildingId, hit: Hit) {
    let Some((b, t)) = tower(w.s, id) else { return };
    let (player, door) = (b.player, b.door());
    if !w.at_war(player, hit.player) {
        return; // the tower was conquered while the arm came down, or there is peace
    }
    let (is_closed, defender) = (t.door > 0, t.defender());
    if w.s.numbers.door_mend > 0 {
        let now = w.s.now;
        w.s.hits.insert(id, now);
    }
    if is_closed {
        let by = hit.by.and_then(|id| w.s.movables.get(id)).map_or(100, |m| w.s.numbers.person(m.kind).door);
        let Some(t) = tower_mut(w, id) else { return };
        t.door = (t.door as i64 - hit.strength as i64 * hit.magic as i64 * by as i64 / 20_000).max(0) as i32;
        if t.door == 0 {
            w.put_effect(door, Effect::Ghost, player, GHOST_TIME);
            next_defender(w, id, hit);
        }
        w.notify_hit(player, hit.player, hit.from);
    } else if let Some(defender) = defender {
        // the same as for everybody else, with the message
        w.hit(Target::Movable(defender), hit);
        if w.s.movables.get(defender).is_none() {
            next_defender(w, id, hit);
        }
    } else {
        next_defender(w, id, hit);
    }
}

/// The next soldier comes to the door, foot soldiers first. If there is none,
/// the tower is lost.
fn next_defender(w: &mut World<'_>, id: BuildingId, hit: Hit) {
    let Some((b, t)) = tower(w.s, id) else { return };
    let door = b.door();
    let inside = |(i, p): (usize, &Place)| match p {
        Place::Inside(soldier) => Some((garrison(w.s, b)[i].class == SoldierClass::Bowman, i, *soldier)),
        _ => None,
    };
    let Some((_, place, soldier)) = t.places.iter().enumerate().filter_map(inside).min_by_key(|x| (x.0, x.1)) else {
        return conquer(w, id, hit);
    };
    if let Some(t) = tower_mut(w, id) {
        t.places[place] = Place::AtDoor(soldier);
    }
    w.s.war.lookouts.retain(|l| l.1 != soldier);
    soldier::go_to_door(w, soldier, id, door);
}

/// Nobody attacks any more: the defender goes back, and the door is mended.
pub(crate) fn defended(w: &mut World<'_>, id: BuildingId, soldier: MovableId) {
    let mended = part_of_door(w.s, id, MENDED);
    let Some(t) = tower_mut(w, id) else { return };
    t.door = mended;
    if let Some(place) = t.place_of(soldier) {
        t.places[place] = Place::Inside(soldier);
        settle_in(w, id, soldier);
    }
}

/// The tower belongs to whoever broke the last resistance, and with it the
/// land. The conqueror goes inside.
fn conquer(w: &mut World<'_>, id: BuildingId, hit: Hit) {
    let Some(b) = w.s.buildings.get_mut(id) else { return };
    let (at, loser) = (b.pos, b.player);
    // before the land changes hands: buildings of the loser are destroyed
    b.player = hit.player;
    let mended = part_of_door(w.s, id, MENDED);
    let Some((t, garrison)) = with_garrison(w.s, id) else { return };
    let coming: Vec<MovableId> = t.places.iter().filter_map(|p| p.soldier()).collect();
    t.places.fill(Place::Empty);
    t.leaving.clear();
    t.door = mended;
    let wish = Wish::Class(SoldierClass::Infantry);
    t.want(garrison, SoldierClass::Infantry, wish);
    let holds_land = t.holds_land;
    coming.into_iter().for_each(|s| soldier::dismiss(w, s));
    w.notify(Notice::TowerConquered { building: id, player: loser, by: hit.player, at });
    if let Some(soldier) = hit.by
        && soldier::call(w, soldier, id)
        && let Some(t) = tower_mut(w, id)
        && let Some(place) = t.places.iter_mut().find(|p| **p == Place::Wanted(wish))
    {
        *place = Place::Coming(wish, soldier);
    }
    if holds_land {
        w.hand_over_tower(at, hit.player);
    } else {
        take_land(w, id);
    }
}

/// The owner has given up: an ally has the tower with everybody inside, and the land around it.
pub(crate) fn pass_on(w: &mut World<'_>, id: BuildingId, heir: u8) {
    let Some((b, t)) = tower(w.s, id).filter(|(b, _)| b.is_finished()) else { return };
    let (at, holds_land, player, inside) = (b.pos, t.holds_land, b.player, t.soldiers().collect::<Vec<_>>());
    for soldier in inside {
        if let Some(m) = w.s.movables.get_mut(soldier) {
            m.player = heir;
        }
    }
    if let Some(b) = w.s.buildings.get_mut(id) {
        b.player = heir;
    }
    if let Some(t) = tower_mut(w, id) {
        // nobody is on the way any more
        t.places.iter_mut().filter(|p| !p.is_taken()).for_each(|p| *p = Place::Empty);
    }
    w.notify(Notice::TowerGiven { building: id, player, to: heir, at });
    if holds_land {
        w.hand_over_tower(at, heir);
    }
}

/// A guest has taken the tower in the other game. Nobody is inside, and what land it holds is not
/// known here.
pub(crate) fn guest_takes(w: &mut World<'_>, id: BuildingId, player: u8) {
    let Some(b) = w.s.buildings.get_mut(id) else { return };
    let (at, loser, kind) = (b.pos, b.player, b.kind);
    // before the land changes hands, or it is destroyed
    b.player = player;
    let health = w.s.numbers.house(kind).door;
    let Some(t) = tower_mut(w, id) else { return };
    let coming: Vec<MovableId> = t.places.iter().filter_map(|p| p.soldier()).collect();
    t.places.fill(Place::Empty);
    t.leaving.clear();
    t.door = health;
    let held_land = std::mem::take(&mut t.holds_land);
    coming.into_iter().for_each(|s| soldier::dismiss(w, s));
    w.notify(Notice::TowerConquered { building: id, player: loser, by: player, at });
    if held_land {
        w.remove_tower(at);
    }
}

// --- for showing it ---

impl<'a> Reader<'a> {
    /// The soldiers of a class in a tower and those it wants.
    pub fn garrison(self, id: BuildingId, class: SoldierClass) -> Garrison {
        let mut result = Garrison::default();
        let Some((b, t)) = tower(self.s, id) else { return result };
        for (place, _) in t.places.iter().zip(garrison(self.s, b)).filter(|(_, g)| g.class == class) {
            result.places += 1;
            match place {
                Place::Empty => {}
                Place::Wanted(_) => result.wanted += 1,
                Place::Coming(..) => result.coming += 1,
                Place::Inside(_) | Place::AtDoor(_) => result.inside += 1,
            }
        }
        result
    }

    /// Soldiers of an arm who could come to a tower.
    pub fn soldiers_near(self, id: BuildingId, arm: Arm) -> usize {
        let Some((b, _)) = tower(self.s, id) else { return 0 };
        let door = b.door();
        let is_near = |m: &&crate::movable::Movable| {
            m.player == b.player && m.kind.arm() == Some(arm) && m.pos.distance(door) <= self.s.numbers.call_radius
        };
        self.s.movables.iter().filter(is_near).filter(|m| soldier::is_free(self.s, m.id)).count()
    }
}

// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Soldiers: orders, looking for enemies, following and hitting them, and
//! the service in towers.

use super::common::*;
use super::route::go_far;
use super::tree::*;
use super::units::{self, Mode, state, state_mut};
use super::{Job, Movable, me, me_mut};
use crate::arena::{BuildingId, MovableId};
use crate::building::tower;
use crate::geo::{Dir, Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Action, MovableKind};
use crate::magic::{Influence, Spell};
use crate::numbers::Person;
use crate::path::Path;
use crate::state::{State, World};
use crate::war::{Hit, Look, Target};
use serde::{Deserialize, Serialize};

/// Foot soldiers at the door of their tower hit at least so far.
const REACH_AT_DOOR: i32 = 2;
/// Who follows an enemy looks around again after so many steps.
const FOLLOW: i32 = 2;
/// An enemy is followed on a way for which so many tiles have to be looked at: that is a detour of
/// about a hundred steps. Behind longer ones, or behind a wall, the enemy is out of reach.
const FOLLOW_TILES: u32 = 10_000;
/// Milliseconds until a soldier looks for a way to an enemy again who was out of reach.
const GIVES_UP_FOR: u32 = 1000;
/// From whom somebody afraid runs away.
const FEAR_SIGHT: i32 = 12;
/// Medics heal up to so far, and look for the next one so often.
const MEDIC_REACH: i32 = 3;
const MEDIC_PERIOD: u32 = 500;

/// What binds a soldier to a tower. Bound soldiers take no orders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Duty {
    #[default]
    Free,
    /// On the way to a tower.
    Called(BuildingId),
    Inside(BuildingId),
    /// Fights at the door for the tower.
    AtDoor(BuildingId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Soldier {
    /// There may be enemies around.
    pub alert: bool,
    pub duty: Duty,
    pub enemy: Option<Target>,
    /// Goes there without looking at enemies.
    pub(super) forced: Option<Pos>,
    /// Goes back and forth between these two; the flag tells where to.
    patrol: Option<(Pos, Pos, bool)>,
    /// Stays in place and fights only whom it can reach from there.
    pub stands: bool,
    /// Where it began to follow an enemy.
    follows_from: Option<Pos>,
    /// There was no way to the enemy: it does not look for one before this time.
    gave_up_until: u32,
    /// Whom a medic heals, and when they look for the next one.
    patient: Option<MovableId>,
    looks_at: u32,
}

impl Default for Soldier {
    fn default() -> Self {
        Soldier {
            alert: true,
            duty: Duty::Free,
            enemy: None,
            forced: None,
            patrol: None,
            stands: false,
            follows_from: None,
            gave_up_until: 0,
            patient: None,
            looks_at: 0,
        }
    }
}

impl Soldier {
    pub(super) fn has_order(&self) -> bool {
        self.forced.is_some() || self.patrol.is_some()
    }

    /// The two ends of its patrol.
    pub(super) fn rounds(&self) -> Option<(Pos, Pos)> {
        self.patrol.map(|(a, b, _)| (a, b))
    }

    /// Forgets all orders.
    pub(super) fn clear(&mut self) {
        (self.forced, self.patrol, self.stands) = (None, None, false);
    }

    /// Whoever gets an order leaves the fight at once, as in the original, and
    /// begins another one when it is hit, when more enemies come into view or
    /// when it has arrived.
    // After a change to JSettlers by TheRealDrNick (commit 83c8c3408 of their fork).
    pub(super) fn break_off(&mut self) {
        (self.alert, self.enemy, self.follows_from) = (false, None, None);
    }

    /// A new order. Returns where to go with open eyes.
    pub(super) fn order(&mut self, from: Pos, to: Pos, mode: Mode) -> Option<Pos> {
        self.clear();
        match mode {
            Mode::Attack => return Some(to),
            Mode::Walk => self.forced = Some(to),
            Mode::Patrol => self.patrol = Some((from, to, true)),
            Mode::Stand => (self.forced, self.stands) = (Some(to), true),
        }
        None
    }
}

fn soldier<'a>(w: &'a World<'_>, id: MovableId) -> &'a Soldier {
    &state(w, id).soldier
}

fn soldier_mut<'a>(w: &'a mut World<'_>, id: MovableId) -> &'a mut Soldier {
    &mut state_mut(w, id).soldier
}

/// The same for somebody who may be gone or no soldier.
fn find<'a>(w: &'a mut World<'_>, id: MovableId) -> Option<&'a mut Soldier> {
    match &mut w.s.movables.get_mut(id)?.job {
        Job::Unit(u) => Some(&mut u.soldier),
        _ => None,
    }
}

pub(super) fn tree(kind: MovableKind) -> Node {
    let mut all = vec![
        units::frozen(),
        go_into_tower(),
        afraid(),
        units::take_order(),
        walk_by_force(),
        defend(),
        shoot_from_tower(),
    ];
    if kind.is_medic() {
        all.push(heal_others());
    }
    all.extend([
        fight(),
        units::carry_out_order(),
        patrol(),
        guard(|w, id| matches!(soldier(w, id).duty, Duty::Inside(_)), sleep(100)),
        nothing_to_do(),
    ]);
    guards(all)
}

/// Runs away from enemies and does nothing else.
fn afraid() -> Guard {
    let away = |turn: i32| {
        step_if_open(move |w, id| {
            let m = me(w, id);
            let look = Look { player: m.player, from: m.pos, min: 0, max: FEAR_SIGHT, bowman: false, towers: false, guests: true };
            let enemy = w.nearest_enemy(look).and_then(|e| w.place_of(e, m.player));
            enemy.map_or(m.dir, |p| Dir::towards(p, m.pos)).turned(turn)
        })
    };
    guard(
        |w, id| soldier(w, id).duty == Duty::Free && me(w, id).influences.has(Influence::Afraid, w.s.now),
        select(vec![away(0), away(1), away(-1), sleep(200)]),
    )
}

// --- medics ---

/// Whether a medic of `player` at `from` can do something for somebody. Gives
/// what is left of their health, in thousandths.
fn needs_medic(w: &World, player: u8, from: Pos, m: &Movable) -> Option<i32> {
    let whole = w.s.full_health(m.player, m.kind).max(1);
    let is_near = m.pos != from && m.pos.distance(from) <= MEDIC_REACH;
    let is_hurt = is_near && m.visible && m.kind.is_soldier() && m.health > 0 && m.health < whole;
    (is_hurt && w.same_team(m.player, player)).then(|| (m.health as i64 * 1000 / whole as i64) as i32)
}

fn has_patient(w: &mut World, id: MovableId) -> bool {
    let (now, pos, player) = (w.s.now, me(w, id).pos, me(w, id).player);
    if soldier(w, id).duty != Duty::Free {
        return false;
    }
    let patient = soldier(w, id).patient.and_then(|p| w.s.movables.get(p));
    if patient.is_some_and(|m| needs_medic(w, player, pos, m).is_some()) {
        return true;
    }
    if now < soldier(w, id).looks_at {
        return false;
    }
    // the one who is hurt most, and the nearest of these
    let near = rings(pos, 1, MEDIC_REACH).filter_map(|p| w.movable_at(p));
    let worst = near.filter_map(|m| Some((needs_medic(w, player, pos, m)?, m.id))).min_by_key(|m| m.0);
    let me = soldier_mut(w, id);
    (me.patient, me.looks_at) = (worst.map(|m| m.1), now + MEDIC_PERIOD);
    worst.is_some()
}

fn heal_others() -> Guard {
    let patient = |w: &World, id: MovableId| soldier(w, id).patient.and_then(|p| w.s.movables.get(p)).map(|m| m.pos);
    guard(
        has_patient,
        seq(vec![
            look_to(move |w, id| patient(w, id).map(|p| Dir::towards(me(w, id).pos, p))),
            play_for(Action::Action2, |w, id| numbers(w, id).attack_time),
            act(|w, id| {
                let points = numbers(w, id).heal;
                if let Some(patient) = soldier(w, id).patient {
                    w.treat(patient, points);
                }
            }),
        ]),
    )
}

// --- orders ---

fn walk_by_force() -> Guard {
    guard(
        |w, id| soldier(w, id).forced.is_some(),
        seq(vec![
            anyway(go_far(|w, id| soldier(w, id).forced)),
            act(|w, id| {
                soldier_mut(w, id).forced = None;
                units::next_waypoint(w, id);
            }),
        ]),
    )
}

fn patrol() -> Guard {
    guard(
        |w, id| soldier(w, id).patrol.is_some(),
        seq(vec![
            anyway(go_far(|w, id| soldier(w, id).patrol.map(|(from, to, there)| if there { to } else { from }))),
            act(|w, id| {
                if let Some((_, _, there)) = &mut soldier_mut(w, id).patrol {
                    *there = !*there;
                }
            }),
            sleep(100),
        ]),
    )
}

// --- service in a tower ---

fn called_to(w: &World, id: MovableId) -> Option<BuildingId> {
    match soldier(w, id).duty {
        Duty::Called(tower) => Some(tower),
        _ => None,
    }
}

fn is_door_reached(w: &World, id: MovableId) -> bool {
    let door = called_to(w, id).and_then(|t| w.s.buildings.get(t)).map(|b| b.door());
    door == Some(me(w, id).pos)
}

fn go_into_tower() -> Guard {
    guard(
        |w, id| called_to(w, id).is_some(),
        after(
            |w, id| {
                let Some(Duty::Called(tower)) = find(w, id).map(|s| s.duty) else { return };
                dismiss(w, id);
                tower::soldier_failed(w, tower, id);
            },
            seq(vec![
                select(vec![
                    test(|w, id| is_door_reached(w, id)),
                    go_to_while(
                        |w, id| Some(w.s.buildings.get(called_to(w, id)?)?.door()),
                        |w, id| {
                            let player = me(w, id).player;
                            let tower = called_to(w, id).and_then(|t| w.s.buildings.get(t));
                            tower.is_some_and(|b| b.player == player)
                        },
                    ),
                ]),
                test(|w, id| is_door_reached(w, id)),
                test(|w, id| called_to(w, id).is_some_and(|t| tower::enter(w, t, id))),
            ]),
        ),
    )
}

/// Asks a soldier to come into a tower; false if it cannot.
pub(crate) fn call(w: &mut World<'_>, id: MovableId, tower: BuildingId) -> bool {
    if !is_free(w.s, id) {
        return false;
    }
    units::forget_orders(w, id);
    let Some(s) = find(w, id) else { return false };
    s.duty = Duty::Called(tower);
    true
}

/// Whether towers may call this soldier.
pub(crate) fn is_free(s: &State, id: MovableId) -> bool {
    s.movables.get(id).is_some_and(|m| {
        let is_free = matches!(&m.job, Job::Unit(u) if u.soldier.duty == Duty::Free);
        let is_bound = [Influence::Frozen, Influence::Afraid].iter().any(|&i| m.influences.has(i, s.now));
        is_free && m.kind.is_soldier() && m.visible && !is_bound
    })
}

/// The tower does not need the soldier any more.
pub(crate) fn dismiss(w: &mut World<'_>, id: MovableId) {
    if let Some(s) = find(w, id) {
        s.duty = Duty::Free;
    }
}

/// The soldier is inside, at one of the tower's places.
pub(crate) fn go_inside(w: &mut World<'_>, id: MovableId, tower: BuildingId, place: Pos) {
    w.set_visible(id, false);
    if let Some(m) = w.s.movables.get_mut(id) {
        m.pos = place;
    }
    if let Some(s) = find(w, id) {
        s.duty = Duty::Inside(tower);
    }
}

/// The door is broken: the soldier fights there.
pub(crate) fn go_to_door(w: &mut World<'_>, id: MovableId, tower: BuildingId, door: Pos) {
    if let Some(m) = w.s.movables.get_mut(id) {
        m.pos = door;
    }
    if let Some(s) = find(w, id) {
        (s.duty, s.alert) = (Duty::AtDoor(tower), true);
    }
}

/// The soldier leaves the tower. Nobody may stand at `place`.
pub(crate) fn go_outside(w: &mut World<'_>, id: MovableId, place: Pos) {
    dismiss(w, id);
    if let Some(m) = w.s.movables.get_mut(id) {
        m.pos = place;
    }
    w.set_visible(id, true);
}

pub(super) fn leave(w: &mut World<'_>, id: MovableId) {
    match soldier(w, id).duty {
        Duty::Free => {}
        Duty::Called(tower) => tower::soldier_failed(w, tower, id),
        Duty::Inside(tower) | Duty::AtDoor(tower) => tower::soldier_gone(w, tower, id),
    }
}

fn is_inside(w: &World, id: MovableId) -> bool {
    matches!(soldier(w, id).duty, Duty::Inside(_))
}

fn is_at_door(w: &World, id: MovableId) -> bool {
    matches!(soldier(w, id).duty, Duty::AtDoor(_))
}

fn defend() -> Guard {
    guard(
        |w, id| is_at_door(w, id),
        select(vec![
            seq(vec![test(find_enemy), anyway(attack())]),
            // a bowman can do nothing against them
            seq(vec![test(|w, id| too_close(w, id).is_some()), sleep(100)]),
            act(|w, id| {
                if let Duty::AtDoor(tower) = soldier(w, id).duty {
                    tower::defended(w, tower, id);
                }
            }),
        ]),
    )
}

fn shoot_from_tower() -> Guard {
    guard(
        |w, id| is_bowman(w, id) && is_inside(w, id) && soldier(w, id).alert,
        seq(vec![
            select(vec![
                test(find_enemy),
                seq(vec![
                    act(|w, id| {
                        // somebody may still come closer
                        let look = Look { min: 0, max: w.s.numbers.tower_sight, ..look(w, id) };
                        let alert = w.nearest_enemy(look).is_some();
                        soldier_mut(w, id).alert = alert;
                    }),
                    sleep(100),
                    fail(),
                ]),
            ]),
            attack(),
        ]),
    )
}

// --- fighting ---

fn is_bowman(w: &World, id: MovableId) -> bool {
    me(w, id).kind.shoots()
}

/// The numbers of a soldier's kind.
fn numbers<'a>(w: &'a World<'_>, id: MovableId) -> &'a Person {
    w.s.numbers.person(me(w, id).kind)
}

/// Tells a soldier to look around for enemies.
pub(crate) fn alert(w: &mut World<'_>, id: MovableId) {
    if let Some(s) = find(w, id) {
        s.alert = true;
    }
}

/// Where the soldier is looking for enemies now.
fn look(w: &World, id: MovableId) -> Look {
    let m = me(w, id);
    let s = soldier(w, id);
    let bowman = is_bowman(w, id);
    let from = match s.duty {
        Duty::Inside(tower) if bowman => tower::lookout(w, tower, id).unwrap_or(m.pos),
        _ => m.pos,
    };
    let at_door = is_at_door(w, id);
    let max = match (bowman, at_door || s.stands) {
        (true, true) => numbers(w, id).range,
        (true, false) if is_inside(w, id) => numbers(w, id).range_tower,
        (true, false) => w.s.numbers.soldier_sight,
        (false, true) => reach(w, id, false),
        (false, false) => w.s.numbers.tower_sight,
    };
    let min = if bowman { numbers(w, id).range_min } else { 0 };
    Look { player: m.player, from, min, max, bowman, towers: !at_door, guests: !at_door && !is_inside(w, id) }
}

fn find_enemy(w: &mut World, id: MovableId) -> bool {
    let enemy = w.nearest_enemy(look(w, id));
    soldier_mut(w, id).enemy = enemy;
    enemy.is_some()
}

/// An enemy a bowman cannot shoot at.
fn too_close(w: &mut World, id: MovableId) -> Option<Pos> {
    if !is_bowman(w, id) {
        return None;
    }
    let look = Look { min: 0, max: numbers(w, id).range_min, ..look(w, id) };
    let enemy = w.nearest_enemy(look)?;
    w.place_of(enemy, look.player)
}

/// How far a foot soldier can hit.
fn reach(w: &World, id: MovableId, is_tower: bool) -> i32 {
    match numbers(w, id).range {
        range if is_at_door(w, id) => range.max(REACH_AT_DOOR),
        range if !is_tower => range,
        _ => 1,
    }
}

/// Where the enemy is, if there still is one.
fn enemy_place(w: &World, id: MovableId) -> Option<Pos> {
    w.place_of(soldier(w, id).enemy?, me(w, id).player)
}

fn can_hit(w: &World, id: MovableId) -> bool {
    let Some(place) = enemy_place(w, id) else { return false };
    let distance = me(w, id).pos.distance(place);
    if is_bowman(w, id) {
        let numbers = numbers(w, id);
        let farthest = if is_inside(w, id) { numbers.range_tower } else { numbers.range };
        return (numbers.range_min..=farthest).contains(&distance);
    }
    distance <= reach(w, id, matches!(soldier(w, id).enemy, Some(Target::Tower(_))))
}

fn hit_of(w: &World, id: MovableId) -> Hit {
    let m = me(w, id);
    let (strength, magic) = w.blow(m);
    Hit { strength, magic, player: m.player, from: m.pos, by: Some(id) }
}

fn attack() -> Node {
    let strike_time = |w: &mut World, id: MovableId| {
        let time = numbers(w, id).attack_time;
        if !is_bowman(w, id) && me(w, id).influences.has(Influence::Motivated, w.s.now) {
            return time * w.s.numbers.spell(Spell::MotivateSwordsman).attack_time / 100;
        }
        time
    };
    seq(vec![
        test(|w, id| can_hit(w, id)),
        look_to(|w, id| enemy_place(w, id).map(|p| Dir::towards(me(w, id).pos, p))),
        act(|w, id| {
            // whoever fights is seen
            if me(w, id).influences.has(Influence::Invisible, w.s.now) {
                me_mut(w, id).influences.end(Influence::Invisible);
                w.seen(id, true);
            }
            if is_bowman(w, id)
                && let Some(to) = enemy_place(w, id)
            {
                let (hit, kind) = (hit_of(w, id), me(w, id).kind);
                w.shoot(to, hit, kind);
            }
        }),
        play_for(Action::Action1, strike_time),
        test(|w, id| enemy_place(w, id).is_some()),
        act(|w, id| {
            if !is_bowman(w, id)
                && let Some(enemy) = soldier(w, id).enemy
            {
                let hit = hit_of(w, id);
                w.hit(enemy, hit);
            }
        }),
    ])
}

fn fight() -> Guard {
    guard(
        |w, id| soldier(w, id).alert && soldier(w, id).duty == Duty::Free,
        select(vec![
            seq(vec![
                test(find_enemy),
                anyway(select(vec![
                    attack(),
                    // it may have died meanwhile
                    test(|w, id| enemy_place(w, id).is_none()),
                    seq(vec![test(|w, id| !soldier(w, id).stands), follow()]),
                ])),
            ]),
            seq(vec![
                test(|w, id| !soldier(w, id).stands && too_close(w, id).is_some()),
                anyway(step_if_open(|w, id| {
                    let look = Look { min: 0, max: numbers(w, id).range_min, ..look(w, id) };
                    let enemy = w.nearest_enemy(look).and_then(|e| w.place_of(e, look.player));
                    let pos = me(w, id).pos;
                    enemy.map_or(me(w, id).dir, |p| Dir::towards(p, pos))
                })),
            ]),
            // whoever stands waits until they come closer
            seq(vec![
                test(|w, id| {
                    let look = Look { min: 0, max: w.s.numbers.soldier_sight, towers: false, ..look(w, id) };
                    soldier(w, id).stands && w.nearest_enemy(look).is_some()
                }),
                sleep(200),
            ]),
            act(|w, id| soldier_mut(w, id).alert = false),
        ]),
    )
}

fn follow() -> Node {
    select(vec![
        step_if_open(|w, id| {
            let m = me(w, id);
            enemy_place(w, id).map_or(m.dir, |p| Dir::towards(m.pos, p))
        }),
        after(
            |w, id| {
                if let Some(s) = find(w, id) {
                    s.follows_from = None;
                }
            },
            seq(vec![
                act(|w, id| {
                    let pos = me(w, id).pos;
                    soldier_mut(w, id).follows_from = Some(pos);
                }),
                go_a_way_while(way_to_enemy, |w, id| {
                    let from = soldier(w, id).follows_from;
                    let pos = me(w, id).pos;
                    !can_hit(w, id) && from.is_some_and(|p| p.distance(pos) <= FOLLOW)
                }),
            ]),
        ),
    ])
}

/// The way to the enemy, if it is not too long. Looking for one takes long where there is none, so
/// that is not done again at once.
fn way_to_enemy(w: &mut World<'_>, id: MovableId) -> Option<Path> {
    let to = enemy_place(w, id)?;
    let now = w.s.now;
    if now < soldier(w, id).gave_up_until {
        return None;
    }
    let (who, pos) = (me(w, id).walker(), me(w, id).pos);
    if pos == to {
        return Some(Path::new(Vec::new()));
    }
    let path = w.find_path_within(who, pos, to, FOLLOW_TILES);
    if path.is_none() {
        soldier_mut(w, id).gave_up_until = now + GIVES_UP_FOR;
    }
    path
}

/// Whoever follows an enemy goes around others in a way of its own: one step
/// to any free side. Returns whether that is how it goes.
pub(super) fn dodge(w: &mut World<'_>, id: MovableId) -> bool {
    let m = me(w, id);
    if !matches!(&m.job, Job::Unit(u) if u.soldier.follows_from.is_some()) {
        return false;
    }
    let (pos, next) = (m.pos, m.path.as_ref().and_then(|p| p.next()));
    let Some(ahead) = next.map(|p| Dir::towards(pos, p)) else { return true };
    let is_free = |w: &World, p: Pos| !w.g.is_blocked(p) && w.g.standing(p) == Standing::Nobody;
    for turn in [1, 2] {
        let sides = [ahead.turned(-turn), ahead.turned(turn)].map(|d| pos.step(d));
        let free: Vec<Pos> = sides.into_iter().filter(|&p| is_free(w, p)).collect();
        let side = match free[..] {
            [a, b] => Some(if w.s.rng.chance(1, 2) { a } else { b }),
            [a] => Some(a),
            _ => None,
        };
        if let Some(side) = side {
            me_mut(w, id).path = Some(Path::to(side));
            break;
        }
    }
    true
}

// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The pieces behaviour trees are made of: walking, carrying, idling, fleeing
//! from foreign land.

use super::tree::*;
use super::worker::{pieces_in, pieces_out};
use super::{Movable, me, me_mut};
use crate::arena::MovableId;
use crate::geo::{Dir, Pos, grid_distance};
use crate::ground::Standing;
use crate::kinds::{Action, Good, Landscape, MovableKind};
use crate::path::{NEAR, Path};
use crate::search::Goal;
use crate::state::World;
use crate::timer::SLICE;
use serde::{Deserialize, Serialize};

type W<'a, 'b> = &'a mut World<'b>;

// --- looks ---

pub fn look(dir: Dir) -> Node {
    look_to(move |_, _| Some(dir))
}

pub fn look_to(dir: impl Fn(W, MovableId) -> Option<Dir> + Send + Sync + 'static) -> Node {
    act(move |w, id| {
        if let Some(dir) = dir(w, id) {
            me_mut(w, id).dir = dir;
        }
    })
}

pub fn hold(good: Option<Good>) -> Node {
    act(move |w, id| me_mut(w, id).carries = good)
}

pub fn hide() -> Node {
    act(|w, id| w.set_visible(id, false))
}

pub fn show() -> Node {
    act(|w, id| w.set_visible(id, true))
}

fn start_action(w: W, id: MovableId, action: Action, time: u32) {
    let now = w.s.now;
    let m = me_mut(w, id);
    (m.action, m.action_since, m.action_time) = (action, now, time);
}

/// Plays an animation and waits until it is over.
pub fn play(action: Action, time: u32) -> Node {
    play_for(action, move |_, _| time)
}

pub fn play_for(action: Action, time: impl Fn(W, MovableId) -> u32 + Send + Sync + 'static) -> Node {
    playing(action, time, vec![sleep_for(|w, id| me(w, id).action_time)])
}

/// Does something in the middle of an action, when a `part` of it is over, in
/// hundredths.
pub fn play_and(
    action: Action,
    time: impl Fn(W, MovableId) -> u32 + Send + Sync + 'static,
    part: impl Fn(MovableKind) -> u32 + Copy + Send + Sync + 'static,
    what: impl Fn(&mut World<'_>, MovableId) + Send + Sync + 'static,
) -> Node {
    let first = move |m: &Movable| m.action_time * part(m.kind).min(100) / 100;
    let until = sleep_for(move |w, id| first(me(w, id)));
    let rest = sleep_for(move |w, id| me(w, id).action_time - first(me(w, id)));
    playing(action, time, vec![until, act(what), rest])
}

fn playing(
    action: Action,
    time: impl Fn(W, MovableId) -> u32 + Send + Sync + 'static,
    mut meanwhile: Vec<Node>,
) -> Node {
    let begin = act(move |w, id| {
        let time = time(w, id);
        start_action(w, id, action, time);
    });
    meanwhile.insert(0, begin);
    after(
        |w, id| {
            if let Some(m) = w.s.movables.get_mut(id) {
                m.action = Action::None;
            }
        },
        seq(meanwhile),
    )
}

// --- goods ---

/// Bends down to do something on the ground.
pub fn crouch(child: Node) -> Node {
    let time = |w: W, _: MovableId| w.s.numbers.lift_time;
    seq(vec![play_for(Action::BendDown, time), child, play_for(Action::RaiseUp, time)])
}

/// Takes a good into the hands. `from_stack`: there must be one lying here,
/// and it is taken away.
pub fn take(good: Good, from_stack: bool) -> Node {
    take_what(move |_, _| Some(good), from_stack)
}

pub fn take_what(
    good: impl Fn(&World, MovableId) -> Option<Good> + Send + Sync + Copy + 'static,
    from_stack: bool,
) -> Node {
    seq(vec![
        test(move |w, id| {
            let pos = me(w, id).pos;
            good(w, id).is_some_and(|g| !from_stack || w.has_good(pos, g))
        }),
        crouch(act(move |w, id| {
            let pos = me(w, id).pos;
            let good = good(w, id);
            if from_stack && let Some(good) = good {
                for _ in 0..pieces_in(w, id, good) {
                    w.take_good(pos, good);
                }
            }
            me_mut(w, id).carries = good;
        })),
    ])
}

/// Puts a good down here for everybody.
pub fn put_down(good: Good) -> Node {
    crouch(act(move |w, id| {
        let m = me_mut(w, id);
        m.carries = None;
        let pos = m.pos;
        w.drop_good(pos, good);
        for _ in 1..pieces_out(w, id) {
            if !w.drop_good(pos, good) {
                w.drop_good_near(pos, good);
            }
        }
    }))
}

/// Lets go of whatever is in the hands. A tool or a bucket is just gone.
pub(super) fn let_go(w: W, id: MovableId) {
    let Some(m) = w.s.movables.get_mut(id) else { return };
    let (pos, kind) = (m.pos, m.kind);
    if let Some(good) = m.carries.take().filter(|&g| g.is_droppable() && !kind.works_with(g)) {
        w.drop_good_near(pos, good);
    }
}

// --- walking ---

/// Whether the way can go on as planned.
fn is_way_open(w: &World, m: &Movable, next: Pos, target: Pos) -> bool {
    let who = m.walker();
    !who.is_blocked(&*w.g, next)
        && !who.is_blocked(&*w.g, target)
        && (!who.own_ground || w.partition_at(m.pos) == w.partition_at(target))
}

fn next_step(w: &World, id: MovableId) -> Option<Pos> {
    me(w, id).path.as_ref()?.next()
}

fn plan_to(w: W, id: MovableId, from: Pos, to: Pos) -> Option<Path> {
    let who = me(w, id).walker();
    w.find_path(who, from, to)
}

/// Prepares the next step of the path. Running means that somebody stands in
/// the way.
fn prepare_step(w: W, id: MovableId) -> Status {
    let status = clear_way(w, id);
    if status != Status::Running || w.s.movables.get(id).is_none() {
        return status;
    }
    let (pos, pushed_from) = (me(w, id).pos, me(w, id).pushed_from);
    let Some((next, target)) = me(w, id).path.as_ref().and_then(|p| Some((p.next()?, p.target()?))) else {
        return Status::Failed;
    };
    let Some(from) = pushed_from else {
        me_mut(w, id).dir = Dir::towards(pos, next);
        return Status::Running;
    };
    if from != next {
        // change places with whoever pushes, and go on from there
        let mut steps = vec![from];
        if from != target
            && let Some(rest) = plan_to(w, id, from, target)
        {
            steps.extend_from_slice(rest.rest());
        }
        me_mut(w, id).path = Some(Path::new(steps));
    }
    Status::Done
}

/// Sees to it that nobody stands on the next step: looks for a way around,
/// then for another way, then pushes.
fn clear_way(w: W, id: MovableId) -> Status {
    let Some((next, target)) = me(w, id).path.as_ref().and_then(|p| Some((p.next()?, p.target()?))) else {
        return Status::Failed;
    };
    let pos = me(w, id).pos;
    if !is_way_open(w, me(w, id), next, target) {
        let path = plan_to(w, id, pos, target);
        let found = path.is_some();
        me_mut(w, id).path = path;
        if !found {
            return Status::Failed;
        }
    }
    for attempt in 0..4 {
        let Some(next) = next_step(w, id) else { return Status::Failed };
        let standing = w.g.standing(next);
        if standing == Standing::Nobody {
            return Status::Done;
        }
        match attempt {
            0 => walk_around(w, id),
            1 => {
                let near = NEAR as usize;
                let Some(path) = me(w, id).path.clone() else { return Status::Failed };
                if path.remaining() > near {
                    let prefix = path.ahead(near - 1).and_then(|to| plan_to(w, id, pos, to));
                    if let (Some(prefix), Some(path)) = (prefix, &mut me_mut(w, id).path) {
                        path.detour(near, prefix.rest());
                    }
                } else {
                    let path = plan_to(w, id, pos, target);
                    let found = path.is_some();
                    me_mut(w, id).path = path;
                    if !found {
                        return Status::Failed;
                    }
                }
            }
            2 => {
                if let Standing::Own(other) = standing {
                    w.push(other, id, pos);
                    // it may have been an enemy who struck in this moment
                    if w.s.movables.get(id).is_none() {
                        return Status::Failed;
                    }
                }
            }
            _ => {}
        }
    }
    Status::Running
}

/// Goes one step to the side if the way can go on from there.
fn walk_around(w: W, id: MovableId) {
    if super::soldier::dodge(w, id) {
        return;
    }
    let m = me(w, id);
    let Some(after_next) = m.path.as_ref().and_then(|p| p.ahead(1)) else { return };
    let who = m.walker();
    let open = |p: Pos| !who.is_blocked(&*w.g, p);
    let free = |p: Pos| w.g.standing(p) == Standing::Nobody;
    let ahead = Dir::towards(m.pos, after_next);
    let (right, left) = (m.pos.step(ahead.turned(1)), m.pos.step(ahead.turned(-1)));
    let straight = m.pos.step(ahead);
    let mut detours: Vec<Vec<Pos>> = Vec::new();
    if m.pos.steps(ahead, 2) == after_next {
        for side in [right, left] {
            if open(side) && open(side.step(ahead)) {
                detours.push(vec![side, side.step(ahead)]);
                break;
            }
        }
    }
    for side in [right, left] {
        if side.step(ahead) == after_next && open(side) {
            detours.push(vec![side]);
        }
    }
    let beyond = [straight.step(ahead.turned(1)), straight.step(ahead.turned(-1))];
    if beyond.contains(&after_next) && open(straight) {
        detours.push(vec![straight]);
    }
    let detour = detours.into_iter().rev().find(|d| free(d[0]));
    if let (Some(detour), Some(path)) = (detour, &mut me_mut(w, id).path) {
        path.detour(1, &detour);
    }
}

/// One step, wherever `to` says.
fn single_step(to: impl Fn(&World, MovableId) -> Option<Pos> + Send + Sync + 'static) -> Node {
    seq(vec![
        test(move |w, id| {
            let Some(to) = to(w, id).filter(|&p| w.g.inside(p)) else { return false };
            let m = me_mut(w, id);
            let from = m.pos;
            m.dir = Dir::towards(from, to);
            m.pos = to;
            m.right_step = !m.right_step;
            w.unstand(id, from);
            w.stand(id, to, false);
            true
        }),
        play_for(Action::Walking, step_time),
    ])
}

/// How long somebody needs for the step to where they are now.
fn step_time(w: W, id: MovableId) -> u32 {
    let (m, numbers) = (me(w, id), &w.s.numbers);
    let usual = numbers.person(m.kind).step;
    let mut time = usual;
    if (numbers.mountain_step, numbers.trail_step) != (100, 100) {
        let percent = match w.g.landscape(m.pos) {
            Landscape::Mountain | Landscape::MountainBorder => numbers.mountain_step,
            Landscape::Flattened | Landscape::FlattenedDesert => numbers.trail_step,
            _ => 100,
        };
        time = time * percent / 100;
    }
    if m.kind == MovableKind::Thief && m.carries.is_some() {
        time = time * numbers.thief_loaded / 100;
    }
    // a part of a slice would last a whole one or two
    if time == usual { time } else { ((time + SLICE / 2) / SLICE).max(1) * SLICE }
}

/// Follows the planned path as long as `go_on` holds.
pub fn follow_path_while(go_on: impl Fn(W, MovableId) -> bool + Send + Sync + 'static) -> Node {
    after(
        |w, id| {
            if let Some(m) = w.s.movables.get_mut(id) {
                m.path = None;
            }
        },
        seq(vec![
            test(|w, id| me(w, id).path.is_some()),
            repeat(
                |w, id| next_step(w, id).is_some(),
                // the condition is asked while the step is made, too
                guards(vec![guard(
                    go_on,
                    seq(vec![
                        step(prepare_step),
                        single_step(next_step),
                        act(|w, id| {
                            if let Some(path) = &mut me_mut(w, id).path {
                                path.advance();
                            }
                        }),
                    ]),
                )]),
            ),
        ]),
    )
}

pub fn follow_path() -> Node {
    follow_path_while(|_, _| true)
}

pub fn go_to(to: impl Fn(&World, MovableId) -> Option<Pos> + Send + Sync + 'static) -> Node {
    go_to_while(to, |_, _| true)
}

pub fn go_to_while(
    to: impl Fn(&World, MovableId) -> Option<Pos> + Send + Sync + 'static,
    go_on: impl Fn(W, MovableId) -> bool + Send + Sync + 'static,
) -> Node {
    let way = move |w: W, id| {
        let to = to(w, id)?;
        let pos = me(w, id).pos;
        // whoever is there already has no step to go
        if pos == to { Some(Path::new(Vec::new())) } else { plan_to(w, id, pos, to) }
    };
    go_a_way_while(way, go_on)
}

pub(super) fn go_a_way_while(
    way: impl Fn(W, MovableId) -> Option<Path> + Send + Sync + 'static,
    go_on: impl Fn(W, MovableId) -> bool + Send + Sync + 'static,
) -> Node {
    seq(vec![
        test(move |w, id| {
            let path = way(w, id);
            let found = path.is_some();
            me_mut(w, id).path = path;
            found
        }),
        follow_path_while(go_on),
    ])
}

/// One step in a direction, as soon as the place is free.
pub fn step_to(dir: Dir) -> Node {
    seq(vec![
        act(move |w, id| {
            let m = me_mut(w, id);
            m.dir = dir;
            m.path = Some(Path::to(m.pos.step(dir)));
        }),
        follow_path(),
    ])
}

/// One step in a direction if the walker may go there and nobody is there.
pub(super) fn step_if_open(dir: impl Fn(&World, MovableId) -> Dir + Send + Sync + 'static) -> Node {
    seq(vec![
        test(move |w, id| {
            let to = me(w, id).pos.step(dir(w, id));
            let open = !me(w, id).walker().is_blocked(&*w.g, to) && w.g.standing(to) == Standing::Nobody;
            if open {
                me_mut(w, id).path = Some(Path::to(to));
            }
            open
        }),
        follow_path(),
    ])
}

/// While the child runs, the place where the planned path ends is marked, so
/// that nobody else goes there to work.
pub fn mark_target(child: Node) -> Node {
    mark(|w, id| me(w, id).target(), child)
}

pub fn mark(place: impl Fn(&World, MovableId) -> Option<Pos> + Send + Sync + 'static, child: Node) -> Node {
    after(
        |w, id| {
            if let Some(p) = w.s.movables.get_mut(id).and_then(|m| m.marked.take()) {
                w.g.set_marked(p, false);
            }
        },
        seq(vec![
            act(move |w, id| {
                let place = place(w, id);
                me_mut(w, id).marked = place;
                if let Some(p) = place {
                    w.g.set_marked(p, true);
                }
            }),
            child,
        ]),
    )
}

// --- nothing to do ---

fn is_free(w: &World, id: MovableId, p: Pos) -> bool {
    // on foreign land everybody may look for the way home
    let blocked = if me(w, id).kind.is_ship() { me(w, id).walker().is_blocked(&*w.g, p) } else { w.g.is_blocked(p) };
    w.g.inside(p) && !blocked && w.g.standing(p) == Standing::Nobody
}

fn turn_to_free_place(w: W, id: MovableId) -> bool {
    let start = w.s.rng.below(8) as i32;
    let pos = me(w, id).pos;
    let dir = (0..6).map(|i| Dir::NorthEast.turned(start + i)).find(|&d| is_free(w, id, pos.step(d)));
    if let Some(dir) = dir {
        me_mut(w, id).dir = dir;
    }
    dir.is_some()
}

/// Makes room for somebody who pushes: goes to a free place, or changes places
/// with them.
fn step_aside() -> Node {
    after(
        |w, id| {
            if let Some(m) = w.s.movables.get_mut(id) {
                m.steps_aside = false;
            }
        },
        seq(vec![
            act(|w, id| me_mut(w, id).steps_aside = true),
            select(vec![
                seq(vec![test(turn_to_free_place), step_if_open(|w, id| me(w, id).dir)]),
                single_step(|w, id| me(w, id).pushed_from),
            ]),
        ]),
    )
}

/// What idle movables do besides `rest`: they make room, leave places where
/// they are in the way and spread out.
pub fn idle_with(rest: Node) -> Node {
    guards(vec![
        guard(
            |w, id| {
                let m = me(w, id);
                m.steps_aside || (m.pushed_from.is_some() && m.action != Action::Walking)
            },
            step_aside(),
        ),
        guard(
            |_, _| true,
            select(vec![
                seq(vec![
                    test(|w, id| me(w, id).must_leave),
                    select(Dir::ALL.into_iter().map(|d| step_if_open(move |_, _| d)).collect()),
                ]),
                seq(vec![test(|w, id| me(w, id).kind.is_ship()), sleep_for(|w, id| me(w, id).idle_time)]),
                seq(vec![
                    test(|w, id| {
                        let p = me(w, id).pos;
                        w.g.is_blocked(p) || w.g.is_protected(p)
                    }),
                    select(vec![
                        seq(vec![
                            test(|w, id| {
                                let p = me(w, id).pos;
                                w.plan_near(id, p, 50, Goal::OpenPlace)
                            }),
                            follow_path(),
                        ]),
                        act(|w, id| w.kill(id)),
                    ]),
                ]),
                seq(vec![
                    test(drift),
                    select(vec![
                        step_if_open(|w, id| me(w, id).drifts_to),
                        seq(vec![test(turn_to_free_place), step_if_open(|w, id| me(w, id).dir)]),
                    ]),
                ]),
                rest,
            ]),
        ),
    ])
}

/// Whether it is too crowded here, and where to go then.
fn drift(w: W, id: MovableId) -> bool {
    if super::units::stands(me(w, id)) {
        return false;
    }
    let away = w.away_from_crowd(me(w, id).pos);
    let turn = w.s.rng.range(-2, 2);
    let m = me_mut(w, id);
    let (rx, ry) = m.dir.turned(turn).delta();
    let (dx, dy) = away.map_or((0, 0), |(dx, dy)| (dx + rx, dy + ry));
    let crowded = grid_distance(dx, dy) >= 2;
    if crowded {
        m.idle_time = m.idle_time.saturating_sub(100).max(500);
        m.drifts_to = Dir::of(dx, dy);
    } else {
        m.idle_time = (m.idle_time + 100).min(1000);
    }
    crowded
}

/// The last guard of every tree: there is nothing to do.
pub fn nothing_to_do() -> Guard {
    guard(
        |_, _| true,
        idle_with(seq(vec![
            act(|w, id| {
                let turn = w.s.rng.range(-8, 8);
                if turn.abs() <= 1 {
                    let m = me_mut(w, id);
                    m.dir = m.dir.turned(turn);
                }
            }),
            sleep_for(|w, id| me(w, id).idle_time),
        ])),
    )
}

// --- on foreign land ---

/// State of somebody who lost the ground under their feet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flight {
    searches: u32,
    turns: bool,
    /// Last place, and how often it was seen in a row.
    last: Option<Pos>,
    times: u8,
}

/// The first guard of everyone who may only live on the land of their player:
/// gives up the work and looks for the way home, and dies in the end.
pub fn flee(give_up: impl Fn(W, MovableId) + Send + Sync + 'static) -> Guard {
    /// Searches before all hope is lost.
    const SEARCHES: u32 = 120;
    const NEAR_HOME: i32 = 9;
    const FAR_HOME: i32 = 40;
    guard(
        |w, id| {
            let m = me(w, id);
            w.g.owner(m.pos) != Some(m.player)
        },
        after(
            |w, id| {
                if let Some(m) = w.s.movables.get_mut(id) {
                    m.flight.searches = 0;
                }
            },
            seq(vec![
                act(give_up),
                repeat(
                    |w, id| me(w, id).flight.searches <= SEARCHES,
                    seq(vec![
                        act(|w, id| me_mut(w, id).flight.searches += 1),
                        anyway(select(vec![
                            seq(vec![
                                test(|w, id| {
                                    let p = me(w, id).pos;
                                    w.plan_near(id, p, NEAR_HOME, Goal::FreePlace)
                                        || w.plan_around(id, p, FAR_HOME, Goal::FreePlace)
                                }),
                                act(|w, id| me_mut(w, id).flight.last = None),
                                follow_path_while(still_abroad),
                            ]),
                            wander(),
                        ])),
                    ]),
                ),
                act(|w, id| w.kill(id)),
            ]),
        ),
    )
}

fn still_abroad(w: W, id: MovableId) -> bool {
    let m = me_mut(w, id);
    let pos = m.pos;
    if m.flight.last == Some(pos) {
        m.flight.times = m.flight.times.saturating_add(1);
        m.flight.searches += 1;
    } else {
        m.flight.times = 0;
        m.flight.last = Some(pos);
    }
    let lost = m.flight.times < 5;
    me(w, id).walker().is_blocked(&*w.g, pos) && lost
}

/// Goes anywhere.
fn wander() -> Node {
    seq(vec![
        act(|w, id| {
            if me(w, id).flight.turns || w.s.rng.chance(1, 10) {
                let turn = w.s.rng.range(-1, 1);
                let m = me_mut(w, id);
                m.flight.turns = false;
                m.dir = m.dir.turned(turn);
            }
        }),
        select(vec![
            seq(vec![
                test(|w, id| {
                    let m = me(w, id);
                    is_free(w, id, m.pos.step(m.dir))
                }),
                single_step(|w, id| {
                    let m = me(w, id);
                    Some(m.pos.step(m.dir))
                }),
                act(|w, id| me_mut(w, id).flight.turns = w.s.rng.chance(1, 8)),
            ]),
            // a little pause, so that nobody uses up all tries at once
            seq(vec![act(|w, id| me_mut(w, id).flight.turns = true), sleep(1)]),
        ]),
    ])
}

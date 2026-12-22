// SPDX-License-Identifier: GPL-3.0-or-later

//! Long ways. In JSettlers everyone in an army looks for the whole way alone,
//! which takes seconds for a thousand soldiers on a large map. Here the first
//! one does and leaves marks along the way; the others go from mark to mark,
//! side by side as they will stand in the end. The marks are part of the
//! state, so a loaded game goes on in the same way.

use super::common::{go_to, go_to_while};
use super::tree::*;
use super::units::{state, state_mut, unit};
use super::{Job, me};
use crate::arena::{Key, MovableId};
use crate::geo::{Dir, Pos};
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Ways up to this distance are found directly.
const SHORT: i32 = 48;
/// Steps from one mark to the next.
const MARKS: usize = 16;
/// A mark is reached when it is so close.
const REACHED: i32 = 3;
/// Others use a way that begins and ends as close to theirs as this.
const SAME_START: i32 = 24;
const SAME_END: i32 = 40;
/// They use it if it was found less than so many milliseconds ago.
const FRESH: u32 = 5000;
/// People go this far beside the marks.
const BESIDE: i32 = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Route {
    marks: Vec<Pos>,
    to: Pos,
    since: u32,
}

/// The route somebody uses and the mark they go to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follow {
    route: Key,
    mark: u16,
}

/// As `go_to`, for places that may be far away. Only for units.
pub(super) fn go_far(to: impl Fn(&World, MovableId) -> Option<Pos> + Send + Sync + Copy + 'static) -> Node {
    after(
        |w, id| {
            if let Some(unit) = unit(w, id) {
                unit.follow = None;
            }
        },
        seq(vec![
            repeat(
                move |w, id| {
                    let is_far = to(w, id).is_some_and(|to| to.distance(me(w, id).pos) > SHORT);
                    is_far && (state(w, id).follow.is_none() || mark(w, id, to(w, id)).is_some())
                },
                seq(vec![
                    test(move |w, id| state(w, id).follow.is_some() || find_route(w, id, to(w, id))),
                    // somebody may have built on the mark meanwhile
                    anyway(go_to_while(
                        move |w, id| mark(w, id, to(w, id)),
                        move |w, id| {
                            let pos = me(w, id).pos;
                            mark(w, id, to(w, id)).is_some_and(|p| p.distance(pos) > REACHED)
                        },
                    )),
                    act(|w, id| {
                        if let Some(follow) = &mut state_mut(w, id).follow {
                            follow.mark = follow.mark.saturating_add(1);
                        }
                    }),
                ]),
            ),
            go_to(to),
        ]),
    )
}

/// Where to go next: beside the mark, in the same direction as the own
/// target lies from the end of the route, as far as nothing is in the way.
fn mark(w: &World, id: MovableId, to: Option<Pos>) -> Option<Pos> {
    let follow = state(w, id).follow?;
    let route = w.s.war.routes.get(follow.route)?;
    let mut place = *route.marks.get(follow.mark as usize)?;
    let who = me(w, id).walker();
    let (dx, dy) = (to?.x as i32 - route.to.x as i32, to?.y as i32 - route.to.y as i32);
    let beside = place.plus((dx, dy));
    for _ in 0..BESIDE {
        let next = place.step(Dir::towards(place, beside));
        if place == beside || who.is_blocked(&*w.g, next) {
            break;
        }
        place = next;
    }
    Some(place)
}

/// Uses a route somebody found just now, or finds one.
fn find_route(w: &mut World, id: MovableId, to: Option<Pos>) -> bool {
    let Some(to) = to else { return false };
    let who = me(w, id).walker();
    let from = who.pos;
    let now = w.s.now;
    let mut found: Option<(i32, Key, usize)> = None;
    for (key, route) in w.s.war.routes.iter() {
        if now - route.since > FRESH || route.to.distance(to) > SAME_END {
            continue;
        }
        let near = (0..).zip(&route.marks).map(|(i, p)| (p.distance(from), i)).min();
        if let Some((distance, i)) = near
            && distance <= SAME_START
            && found.is_none_or(|f| distance < f.0)
        {
            found = Some((distance, key, i));
        }
    }
    if let Some((distance, key, i)) = found {
        // a wall may be between them and the mark
        let start = w.s.war.routes.get(key).map(|r| r.marks[i]);
        let is_near = |w: &mut World, p: Pos| {
            p == from || w.find_path(who, from, p).is_some_and(|path| path.remaining() as i32 <= 2 * distance + 8)
        };
        if start.is_some_and(|p| is_near(w, p)) {
            state_mut(w, id).follow = Some(Follow { route: key, mark: i as u16 + 1 });
            return true;
        }
    }
    let Some(path) = w.find_path(who, from, to) else { return false };
    let marks = std::iter::once(from).chain(path.rest().iter().copied().skip(MARKS - 1).step_by(MARKS)).collect();
    forget_old_routes(w);
    let route = w.s.war.routes.add(Route { marks, to, since: now });
    state_mut(w, id).follow = Some(Follow { route, mark: 1 });
    true
}

fn forget_old_routes(w: &mut World) {
    let follows = |m: &super::Movable| match &m.job {
        Job::Unit(u) => u.follow.map(|f| f.route),
        _ => None,
    };
    let used: std::collections::BTreeSet<Key> = w.s.movables.iter().filter_map(follows).collect();
    let now = w.s.now;
    let old = w.s.war.routes.iter().filter(|(key, r)| now - r.since > FRESH && !used.contains(key));
    for key in old.map(|r| r.0).collect::<Vec<_>>() {
        w.s.war.routes.remove(key);
    }
}

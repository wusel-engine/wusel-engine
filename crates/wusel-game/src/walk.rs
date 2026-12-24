//! Walk controller: plans coarse and fine paths, hands out one step
//! direction at a time and handles blocking.

use crate::grid::Pos;
use crate::path::{Occupancy, WalkerKind, coarse_path, fine_path, long_path};
use crate::tiling::Tiling;
use crate::world::World;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub mod wflag {
    /// Go as near as possible if unreachable.
    pub const NEAREST: u32 = 0x40;
    /// Target is an object: adjacency counts as arrival.
    pub const TARGET_OBJECT: u32 = 0x1000;
    /// Accept arrival when blocked within distance 3 of the target.
    pub const CLOSE_ENOUGH: u32 = 0x2000;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    Idle,
    Failed,
    Arrived,
    Stepping,
    GoalCheck,
    PlanCoarse,
    PlanFine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WalkResult {
    Step(u8),
    /// No step this tick.
    Wait,
    /// Nobody makes room: a step apart from the others, as idle people do, then a new way.
    Aside,
    Arrived,
    Failed,
    Idle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Walker {
    pub target: Pos,
    /// Cell the paths are planned to (a neighbour of `target` for objects
    /// standing on cells outside our sector).
    #[serde(default)]
    pub aim: Pos,
    pub flags: u32,
    pub state: State,
    coarse: VecDeque<Pos>,
    fine: VecDeque<u8>,
    /// Cell the walker is heading for with the current fine step.
    pub next: Option<Pos>,
    retry: u8,
    fine_failures: u8,
}

impl Default for Walker {
    fn default() -> Self {
        Self {
            target: Pos::default(),
            aim: Pos::default(),
            flags: 0,
            state: State::Idle,
            coarse: VecDeque::new(),
            fine: VecDeque::new(),
            next: None,
            retry: 0,
            fine_failures: 0,
        }
    }
}

pub struct Ctx<'a> {
    pub world: &'a World,
    pub tiling: &'a Tiling,
    pub kind: WalkerKind,
    pub occ: &'a dyn Occupancy,
    /// Next fine cell of the walker standing on a cell (head-on detection).
    pub next_of: &'a dyn Fn(Pos) -> Option<Pos>,
    /// Two who walk towards each other may change places, and nobody gives up before he has looked
    /// at the whole land for a way.
    pub swap: bool,
}

impl Walker {
    pub fn go(&mut self, target: Pos, flags: u32) {
        *self = Walker {
            target,
            flags,
            state: State::GoalCheck,
            // (kept by `again`, else nothing)
            retry: if self.state == State::Idle { self.retry } else { 0 },
            ..Default::default()
        };
    }

    pub fn stop(&mut self) {
        *self = Walker::default();
    }

    /// He is sent somewhere else, standing at `pos`. Whoever could not get on there does not
    /// begin to wait anew: sent on again and again he would never look for a way round the others.
    pub fn again(&mut self, pos: Pos) {
        let retry = if self.next == Some(pos) { 0 } else { self.retry };
        *self = Walker { retry, ..Walker::default() };
    }

    /// Whoever is in the way is about to go: this attempt does not count.
    pub fn not_in_vain(&mut self) {
        self.retry = self.retry.saturating_sub(1);
    }

    fn arrived_at(&self, pos: Pos) -> bool {
        if self.flags & wflag::TARGET_OBJECT != 0 {
            pos.dist(self.target) <= 1
        } else {
            pos == self.target
        }
    }

    /// One walk call for a walker standing at `pos`.
    pub fn walk(&mut self, pos: Pos, ctx: &Ctx) -> WalkResult {
        let w = ctx.world;
        let mut blocked_once = false;
        // in this call he got on / planned anew because of somebody walking towards him /
        // because of people standing there
        let (mut onward, mut met, mut planned) = (false, false, false);
        for _ in 0..32 {
            match self.state {
                State::Idle => return WalkResult::Idle,
                State::Failed => return WalkResult::Failed,
                State::Arrived => return WalkResult::Arrived,
                State::GoalCheck => {
                    if self.arrived_at(pos) {
                        self.state = State::Arrived;
                        continue;
                    }
                    let my_sector = ctx.tiling.sector(w, pos);
                    if my_sector == 0 {
                        self.state = State::Failed;
                        continue;
                    }
                    self.aim = self.target;
                    if ctx.tiling.sector(w, self.target) != my_sector {
                        if self.flags & wflag::TARGET_OBJECT != 0 {
                            // aim at a neighbour of the object that is in our sector
                            match crate::grid::DIRS
                                .iter()
                                .map(|&(dx, dy)| self.target.offset(dx, dy))
                                .find(|&c| w.inside(c) && ctx.tiling.sector(w, c) == my_sector)
                            {
                                Some(c) => self.aim = c,
                                None => {
                                    self.state = State::Failed;
                                    continue;
                                }
                            }
                        } else if self.flags & wflag::NEAREST == 0 {
                            self.state = State::Failed;
                            continue;
                        }
                    }
                    self.state = State::PlanCoarse;
                }
                State::PlanCoarse => {
                    let nearest = self.flags & wflag::NEAREST != 0;
                    match coarse_path(w, ctx.tiling, ctx.kind, pos, self.aim, nearest) {
                        Some(wp) => {
                            if let Some(&last) = wp.last() {
                                if nearest
                                    && wp.len() < crate::path::COARSE_WAYPOINTS
                                    && last != self.aim
                                {
                                    self.target = last;
                                    self.aim = last;
                                }
                            }
                            self.coarse = wp.into();
                            // (fine_failures is reset only by a found fine path:
                            // resetting it here made an unreachable goal loop
                            // through coarse + fine plans forever)
                            self.state = State::PlanFine;
                        }
                        None => self.state = State::Failed,
                    }
                }
                State::PlanFine => {
                    // skip waypoints that are already close
                    let my_tile = ctx.tiling.tile_of[w.idx(pos)];
                    while self.coarse.len() > 1 {
                        let wp = self.coarse[0];
                        let t = ctx.tiling.tile_of[w.idx(wp)];
                        let linked =
                            t == my_tile || ctx.tiling.tiles[my_tile as usize].links.contains(&t);
                        if linked || pos.dist(wp) < 8 {
                            self.coarse.pop_front();
                        } else {
                            break;
                        }
                    }
                    let Some(&goal) = self.coarse.front() else {
                        self.state = State::GoalCheck;
                        continue;
                    };
                    match fine_path(w, ctx.tiling, ctx.kind, ctx.occ, pos, goal) {
                        Some(steps) if !steps.is_empty() => {
                            self.fine_failures = 0;
                            self.fine = steps.into();
                            self.next = None;
                            self.state = State::Stepping;
                        }
                        Some(_) => {
                            self.coarse.pop_front();
                            if self.coarse.is_empty() {
                                self.state = State::GoalCheck;
                            }
                        }
                        None => {
                            self.fine_failures += 1;
                            // whoever makes way does not give up while there is one, however long
                            let long = (ctx.swap && self.fine_failures >= 2).then(|| long_path(w, ctx.tiling, ctx.kind, pos, self.aim)).flatten();
                            if let Some(steps) = long {
                                self.fine_failures = 0;
                                self.coarse = [self.aim].into();
                                self.fine = steps.into();
                                self.next = None;
                                self.state = State::Stepping;
                            } else if self.fine_failures >= 2 {
                                self.state = State::Failed;
                            } else {
                                self.state = State::PlanCoarse;
                            }
                        }
                    }
                }
                State::Stepping => {
                    if self.next == Some(pos) {
                        self.retry = 0;
                        self.next = None;
                        onward = true;
                        if self.arrived_at(pos) {
                            self.state = State::Arrived;
                            continue;
                        }
                    }
                    let next = match self.next {
                        Some(next) => next,
                        None => match self.fine.pop_front() {
                            Some(d) => *self.next.insert(pos.step(d)),
                            None => {
                                if let Some(&g) = self.coarse.front() {
                                    if pos == g || pos.dist(g) <= 1 {
                                        self.coarse.pop_front();
                                    }
                                }
                                self.state = if self.coarse.is_empty() {
                                    State::GoalCheck
                                } else {
                                    State::PlanFine
                                };
                                continue;
                            }
                        },
                    };
                    if pos.dist(next) != 1 {
                        // pushed off the path: re-plan
                        self.next = None;
                        self.state = State::PlanFine;
                        continue;
                    }
                    if !onward {
                        // the last call did not get him any further, or the way is a new one
                        self.retry += 1;
                        if self.retry > 2 {
                            if self.flags & wflag::CLOSE_ENOUGH != 0 && pos.dist(self.target) <= 3 {
                                self.state = State::Arrived;
                                continue;
                            }
                            self.next = None;
                            if self.retry > 16 || planned {
                                // the new way leads into them as well (looking again would find
                                // the same): apart from the others, one tick later after a
                                // head-on meeting (the original's limit of plans in one call)
                                let later = met && self.retry <= 16;
                                self.retry = if later { 16 } else { 0 };
                                self.state = State::GoalCheck;
                                return if later { WalkResult::Wait } else { WalkResult::Aside };
                            }
                            planned = true;
                            self.state = State::PlanFine;
                            continue;
                        }
                        if (self.retry == 1 || !ctx.swap)
                            && w.map_obj[w.idx(next)] != 0
                            && (ctx.next_of)(next) == Some(pos)
                        {
                            // head-on: re-plan at once
                            met |= self.retry == 1;
                            self.next = None;
                            self.state = State::PlanFine;
                            continue;
                        }
                        onward = true;
                    }
                    if w.blocked(next) {
                        self.next = None;
                        if blocked_once {
                            self.state = State::GoalCheck;
                            return WalkResult::Wait;
                        }
                        blocked_once = true;
                        self.state = State::PlanFine;
                        continue;
                    }
                    let d = crate::grid::direction_of(next.x - pos.x, next.y - pos.y);
                    return WalkResult::Step(d);
                }
            }
        }
        self.state = State::GoalCheck;
        WalkResult::Wait
    }
}

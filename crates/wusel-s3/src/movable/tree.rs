// Copyright (c) 2017 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Behaviour trees: how a movable goes through its work. A tree is fixed for
//! each kind of movable and shared by all of them; what a single movable is in
//! the middle of is in its [`Memory`].
//!
//! Every node is run again and again until it is done or has failed. Leaves
//! ([`act`], [`test()`], [`sleep`]) do something; the others decide what comes
//! next:
//!
//! | node | runs |
//! |---|---|
//! | [`seq`] | all children; fails with the first that fails |
//! | [`select`] | the children until one is done |
//! | [`guards`] | the first child whose condition holds. The conditions are asked every time, so an urgent child interrupts the others |
//! | [`repeat`], [`times`] | the child again and again |
//! | [`wait_for`] | the child until it succeeds |
//! | [`after`] | the child, then the clean-up, even if the child was interrupted |

use crate::arena::MovableId;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Done,
    Failed,
    /// Goes on in the next turn.
    Running,
    /// The movable died or has another profession now: nothing of this tree
    /// goes on.
    Gone,
}

type Act = Box<dyn Fn(&mut World<'_>, MovableId) -> Status + Send + Sync>;
type Test = Box<dyn Fn(&mut World<'_>, MovableId) -> bool + Send + Sync>;
type Number = Box<dyn Fn(&mut World<'_>, MovableId) -> u32 + Send + Sync>;
type Cleanup = Box<dyn Fn(&mut World<'_>, MovableId) + Send + Sync>;

enum Kind {
    Act(Act),
    Sleep(Number),
    Seq(Vec<Node>),
    Select(Vec<Node>),
    Guards(Vec<(Test, Node)>),
    Repeat(Test, Box<Node>),
    Times(Number, Box<Node>),
    Wait(Box<Node>),
    After(Cleanup, Box<Node>),
}

pub struct Node {
    /// Number in the tree, from the root on.
    id: u16,
    kind: Kind,
}

/// What a movable is in the middle of: the nodes that are not finished, each
/// with a number (the child that runs, the time to wake up, rounds left).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Memory {
    open: Vec<(u16, u32)>,
    /// Milliseconds until the next turn makes sense.
    #[serde(skip)]
    pub delay: u32,
}

impl Memory {
    fn is_open(&self, id: u16) -> bool {
        self.open.iter().any(|o| o.0 == id)
    }

    fn get(&self, id: u16) -> u32 {
        self.open.iter().find(|o| o.0 == id).map_or(0, |o| o.1)
    }

    fn set(&mut self, id: u16, value: u32) {
        match self.open.iter_mut().find(|o| o.0 == id) {
            Some(o) => o.1 = value,
            None => self.open.push((id, value)),
        }
    }

    fn close(&mut self, id: u16) -> Option<u32> {
        let at = self.open.iter().position(|o| o.0 == id)?;
        Some(self.open.remove(at).1)
    }
}

/// Rounds of a [`repeat`] in one turn. No sensible tree gets there; one that
/// never waits must not stop the game.
const MANY: u32 = 1000;

/// No child runs yet.
const NONE: u32 = u32::MAX;

/// Who runs the tree. `serial` tells whether the movable is still the same.
#[derive(Clone, Copy)]
struct Actor {
    id: MovableId,
    serial: u32,
}

impl Actor {
    fn is_gone(self, w: &World<'_>) -> bool {
        w.s.movables.get(self.id).is_none_or(|m| m.serial != self.serial)
    }
}

/// Runs the tree of a movable once. The memory must be taken out of the
/// movable before.
pub fn run(tree: &Node, w: &mut World<'_>, id: MovableId, memory: &mut Memory) -> Status {
    let Some(serial) = w.s.movables.get(id).map(|m| m.serial) else { return Status::Gone };
    tree.run(w, Actor { id, serial }, memory)
}

/// Gives up everything the movable is in the middle of, with all clean-ups.
pub fn interrupt(tree: &Node, w: &mut World<'_>, id: MovableId, memory: &mut Memory) {
    tree.close(w, id, memory);
    memory.open.clear();
}

impl Node {
    fn run(&self, w: &mut World<'_>, who: Actor, m: &mut Memory) -> Status {
        if !m.is_open(self.id) {
            let start = match &self.kind {
                Kind::Sleep(time) => {
                    let time = time(w, who.id);
                    w.s.now + time
                }
                Kind::Times(count, _) => count(w, who.id),
                Kind::Guards(_) => NONE,
                _ => 0,
            };
            m.set(self.id, start);
        }
        let status = self.tick(w, who, m);
        if matches!(status, Status::Done | Status::Failed) {
            self.close(w, who.id, m);
        }
        status
    }

    fn tick(&self, w: &mut World<'_>, who: Actor, m: &mut Memory) -> Status {
        match &self.kind {
            Kind::Act(act) => {
                let status = act(w, who.id);
                if who.is_gone(w) { Status::Gone } else { status }
            }
            Kind::Sleep(_) => {
                let end = m.get(self.id);
                if end <= w.s.now {
                    return Status::Done;
                }
                m.delay = end - w.s.now;
                Status::Running
            }
            Kind::Seq(children) => self.go_through(children, Status::Done, w, who, m),
            Kind::Select(children) => self.go_through(children, Status::Failed, w, who, m),
            Kind::Guards(children) => {
                let running = m.get(self.id);
                for (i, (condition, child)) in children.iter().enumerate() {
                    if !condition(w, who.id) {
                        continue;
                    }
                    if running != NONE && running != i as u32 {
                        children[running as usize].1.close(w, who.id, m);
                    }
                    match child.run(w, who, m) {
                        Status::Failed => {}
                        status => {
                            if status == Status::Running {
                                m.set(self.id, i as u32);
                            }
                            return status;
                        }
                    }
                }
                Status::Failed
            }
            Kind::Repeat(condition, child) => {
                for _ in 0..MANY {
                    if !m.is_open(child.id) && !condition(w, who.id) {
                        return Status::Done;
                    }
                    match child.run(w, who, m) {
                        Status::Done => {}
                        status => return status,
                    }
                }
                Status::Running
            }
            Kind::Times(_, child) => {
                for left in (1..=m.get(self.id)).rev() {
                    match child.run(w, who, m) {
                        Status::Done => {}
                        status => {
                            m.set(self.id, left);
                            return status;
                        }
                    }
                }
                Status::Done
            }
            Kind::Wait(child) => match child.run(w, who, m) {
                Status::Failed => Status::Running,
                status => status,
            },
            Kind::After(_, child) => child.run(w, who, m),
        }
    }

    /// Runs the children one after the other as long as they end with `go_on`.
    fn go_through(&self, children: &[Node], go_on: Status, w: &mut World<'_>, who: Actor, m: &mut Memory) -> Status {
        let first = m.get(self.id);
        for (i, child) in children.iter().enumerate().skip(first as usize) {
            m.set(self.id, i as u32);
            let status = child.run(w, who, m);
            if status != go_on {
                return status;
            }
        }
        go_on
    }

    fn close(&self, w: &mut World<'_>, id: MovableId, m: &mut Memory) {
        let Some(value) = m.close(self.id) else { return };
        match &self.kind {
            Kind::Act(_) | Kind::Sleep(_) => {}
            Kind::Seq(children) | Kind::Select(children) => {
                if let Some(child) = children.get(value as usize) {
                    child.close(w, id, m);
                }
            }
            Kind::Guards(children) => {
                if let Some((_, child)) = children.get(value as usize) {
                    child.close(w, id, m);
                }
            }
            Kind::Repeat(_, child) | Kind::Times(_, child) | Kind::Wait(child) => child.close(w, id, m),
            Kind::After(cleanup, child) => {
                child.close(w, id, m);
                cleanup(w, id);
            }
        }
    }

    /// Numbers the nodes and returns the number after the last one.
    fn number(&mut self, next: u16) -> u16 {
        self.id = next;
        let next = next + 1;
        match &mut self.kind {
            Kind::Act(_) | Kind::Sleep(_) => next,
            Kind::Seq(children) | Kind::Select(children) => children.iter_mut().fold(next, |n, c| c.number(n)),
            Kind::Guards(children) => children.iter_mut().fold(next, |n, (_, c)| c.number(n)),
            Kind::Repeat(_, c) | Kind::Times(_, c) | Kind::Wait(c) | Kind::After(_, c) => c.number(next),
        }
    }

    /// Makes the finished tree out of its root node.
    pub fn root(mut self) -> Node {
        self.number(0);
        self
    }

    /// Describes the shape of the tree. Memories of a tree with another shape
    /// (from an older version) make no sense and must be forgotten.
    pub fn shape(&self) -> u64 {
        let (kind, children): (u64, Vec<&Node>) = match &self.kind {
            Kind::Act(_) => (1, vec![]),
            Kind::Sleep(_) => (2, vec![]),
            Kind::Seq(c) => (3, c.iter().collect()),
            Kind::Select(c) => (4, c.iter().collect()),
            Kind::Guards(c) => (5, c.iter().map(|c| &c.1).collect()),
            Kind::Repeat(_, c) => (6, vec![c]),
            Kind::Times(_, c) => (7, vec![c]),
            Kind::Wait(c) => (8, vec![c]),
            Kind::After(_, c) => (9, vec![c]),
        };
        let mix = |hash: u64, value: u64| (hash ^ value).wrapping_mul(0x0100_0000_01b3).rotate_left(5);
        let start = mix(kind, children.len() as u64);
        children.iter().fold(start, |hash, c| mix(hash, c.shape()))
    }
}

fn node(kind: Kind) -> Node {
    Node { id: 0, kind }
}

/// Does something and is done.
pub fn act(f: impl Fn(&mut World<'_>, MovableId) + Send + Sync + 'static) -> Node {
    step(move |w, id| {
        f(w, id);
        Status::Done
    })
}

/// Does something and says how it went.
pub fn step(f: impl Fn(&mut World<'_>, MovableId) -> Status + Send + Sync + 'static) -> Node {
    node(Kind::Act(Box::new(f)))
}

/// Fails when the condition does not hold.
pub fn test(f: impl Fn(&mut World<'_>, MovableId) -> bool + Send + Sync + 'static) -> Node {
    step(move |w, id| if f(w, id) { Status::Done } else { Status::Failed })
}

/// Waits for a time in milliseconds.
pub fn sleep(time: u32) -> Node {
    sleep_for(move |_, _| time)
}

pub fn sleep_for(time: impl Fn(&mut World<'_>, MovableId) -> u32 + Send + Sync + 'static) -> Node {
    node(Kind::Sleep(Box::new(time)))
}

pub fn seq(children: Vec<Node>) -> Node {
    node(Kind::Seq(children))
}

pub fn select(children: Vec<Node>) -> Node {
    node(Kind::Select(children))
}

/// A child of [`guards`].
pub type Guard = (Test, Node);

pub fn guard(condition: impl Fn(&mut World<'_>, MovableId) -> bool + Send + Sync + 'static, child: Node) -> Guard {
    (Box::new(condition), child)
}

pub fn guards(children: Vec<Guard>) -> Node {
    node(Kind::Guards(children))
}

/// Runs the child as long as the condition holds. The condition is asked
/// between two rounds only. Fails when the child fails.
pub fn repeat(condition: impl Fn(&mut World<'_>, MovableId) -> bool + Send + Sync + 'static, child: Node) -> Node {
    node(Kind::Repeat(Box::new(condition), Box::new(child)))
}

/// Runs the child until it fails.
pub fn forever(child: Node) -> Node {
    repeat(|_, _| true, child)
}

pub fn times(count: u32, child: Node) -> Node {
    times_by(move |_, _| count, child)
}

pub fn times_by(count: impl Fn(&mut World<'_>, MovableId) -> u32 + Send + Sync + 'static, child: Node) -> Node {
    node(Kind::Times(Box::new(count), Box::new(child)))
}

pub fn wait_for(child: Node) -> Node {
    node(Kind::Wait(Box::new(child)))
}

pub fn after(cleanup: impl Fn(&mut World<'_>, MovableId) + Send + Sync + 'static, child: Node) -> Node {
    node(Kind::After(Box::new(cleanup), Box::new(child)))
}

pub fn fail() -> Node {
    step(|_, _| Status::Failed)
}

/// Goes on even if the child fails.
pub fn anyway(child: Node) -> Node {
    select(vec![child, act(|_, _| ())])
}

/// Runs the child in `part` of `whole` cases, and fails otherwise.
pub fn sometimes(part: u32, whole: u32, child: Node) -> Node {
    seq(vec![test(move |w, _| w.s.rng.chance(part, whole)), child])
}

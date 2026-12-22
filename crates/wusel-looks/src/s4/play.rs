// SPDX-License-Identifier: GPL-3.0-or-later

//! The lists after which workers of Settlers IV move at their houses, played
//! over the working time of Settlers II.
//!
//! A list is a row of steps: walk to a cell, work there, wait inside, fetch or
//! put down a good. Steps can start smoke or a moving part of the house. They
//! were written for a clock of 14 ticks per second.

use super::files::{Files, Trigger, set};
use super::place::cell;
use wusel_formats::gamedata::JobNode;

/// Milliseconds per tick.
pub const TICK: f32 = 1000.0 / 14.0;
/// Ticks in which a settler walks from one cell to the next.
const CELL_TICKS: u32 = 9;

/// Kinds of steps in the lists.
mod task {
    pub const GO: i32 = 0;
    pub const WORK: i32 = 1;
    pub const WAIT: i32 = 2;
    pub const PUT_GOOD: i32 = 4;
    pub const GET_GOOD: i32 = 5;
    pub const LONG_WAIT: i32 = 17;
}

#[derive(Debug, Clone, PartialEq)]
struct Step {
    start: u32,
    end: u32,
    /// In picture pixels from the building's point.
    from: [f32; 2],
    to: [f32; 2],
    walk: bool,
    /// Animation and direction in the tribe's settlers.
    job: u32,
    direction: u32,
    frames: u32,
    backwards: bool,
    visible: bool,
    trigger: Option<Trigger>,
}

/// One worker's list at one kind of building.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Play {
    steps: Vec<Step>,
    /// Length in ticks.
    pub length: u32,
}

/// The worker at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Actor {
    pub at: [f32; 2],
    pub job: u32,
    pub direction: u32,
    pub frame: u32,
}

/// What an overlay of the building does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// Runs since this many ticks.
    Runs(u32),
    Rests,
    Hidden,
}

/// Smoke that rises since `age` ticks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Smoke {
    pub job: u32,
    pub age: u32,
    /// How long new smoke comes out.
    pub ticks: u32,
    pub at: [f32; 2],
    pub chimney: bool,
}

/// Direction of a way in pixels: 0 is east, then clockwise.
pub fn direction(dx: f32, dy: f32) -> Option<u32> {
    if dx == 0.0 && dy == 0.0 {
        return None;
    }
    // Rows are half as high as they are apart.
    let steep = dy.abs() * 2.0 > dx.abs() * 0.9;
    Some(match (steep, dx >= 0.0, dy >= 0.0) {
        (false, true, _) => 0,
        (true, true, true) => 1,
        (true, false, true) => 2,
        (false, false, _) => 3,
        (true, false, false) => 4,
        (true, true, false) => 5,
    })
}

impl Play {
    /// `door` in cells. `None` for lists that lead away from the house.
    pub fn new(files: &Files, tribe: u8, list: i32, door: (i32, i32)) -> Option<Self> {
        let nodes = files.data.job(tribe as usize, list)?;
        let people = files.set(set::SETTLERS + tribe)?;
        let frames = |job: u32, dir: u32| people.frames(job, dir).map_or(1, |f| f.count);
        Self::from_nodes(nodes, door, frames, |n| files.trigger(tribe as usize, list, n))
    }

    fn from_nodes(
        nodes: &[JobNode],
        door: (i32, i32),
        frames: impl Fn(u32, u32) -> u32,
        trigger: impl Fn(usize) -> Option<Trigger>,
    ) -> Option<Self> {
        let mut steps = Vec::new();
        let (mut time, mut at) = (0, door);
        for (i, n) in nodes.iter().enumerate() {
            let job = u32::try_from(n.job_part).unwrap_or(0);
            let to = if n.task == task::GO { (n.x, n.y) } else { at };
            let pixel = |c: (i32, i32)| cell(c.0 as f32, c.1 as f32);
            let (a, b) = (pixel(at), pixel(to));
            let given = n.dir.clamp(0, 5) as u32;
            let dir = match n.task {
                task::GO => direction(b[0] - a[0], b[1] - a[1]).unwrap_or(given),
                _ => given,
            };
            let f = frames(job, dir).max(1);
            let ticks = match n.task {
                task::GO => {
                    let (dx, dy) = (to.0 - at.0, to.1 - at.1);
                    CELL_TICKS * dy.unsigned_abs().max((dx - dy).unsigned_abs())
                }
                task::WAIT | task::LONG_WAIT => n.duration.clamp(1, 2000) as u32,
                task::GET_GOOD | task::PUT_GOOD => f,
                task::WORK => {
                    let wanted = n.duration.clamp(0, 2000) as u32;
                    wanted.max(1).div_ceil(f) * f
                }
                _ if i + 1 == nodes.len() => break,
                _ => return None,
            };
            // Miners push their cart out of a picture that has its own place.
            steps.push(Step {
                start: time,
                end: time + ticks,
                from: a,
                to: b,
                walk: n.task == task::GO,
                job,
                direction: dir,
                frames: f,
                backwards: !n.forward,
                visible: n.visible,
                trigger: trigger(i),
            });
            time += ticks;
            at = to;
        }
        (time > 0).then_some(Self { steps, length: time })
    }

    /// The tick of the list after `done` of `length` milliseconds. It is never
    /// played more than a little slower than it was meant; the worker stays
    /// inside before it begins.
    pub fn tick(&self, done: u32, length: u32) -> Option<u32> {
        const SLOWEST: f32 = 0.7;
        let real = self.length as f32 * TICK;
        let shown = (length as f32).min(real / SLOWEST).max(1.0);
        let since = done as f32 - (length as f32 - shown);
        (since >= 0.0).then(|| ((since / shown * self.length as f32) as u32).min(self.length - 1))
    }

    pub fn actor(&self, tick: u32) -> Option<Actor> {
        let step = self.steps.iter().find(|s| tick < s.end)?;
        if !step.visible {
            return None;
        }
        let since = tick - step.start;
        let part = if step.walk { since as f32 / (step.end - step.start) as f32 } else { 0.0 };
        let at = [0, 1].map(|i| step.from[i] + (step.to[i] - step.from[i]) * part);
        let frame = if step.walk {
            walk_frame(since as f32 / 12.0, step.frames)
        } else if step.backwards {
            step.frames - 1 - since % step.frames
        } else {
            since % step.frames
        };
        Some(Actor { at, job: step.job, direction: step.direction, frame })
    }

    /// The state of the overlay in this slot; `None` if the list has not
    /// touched it yet.
    pub fn overlay(&self, slot: i32, tick: u32) -> Option<Overlay> {
        let past = self.steps.iter().take_while(|s| s.start <= tick);
        past.filter_map(|s| match s.trigger? {
            Trigger::Start(n) if n == slot => Some(Overlay::Runs(tick - s.start)),
            Trigger::Stop(n) if n == slot => Some(Overlay::Rests),
            Trigger::Clear(n) if n == slot => Some(Overlay::Hidden),
            _ => None,
        })
        .last()
    }

    /// Smoke and steam that can be seen. It needs `rise` ticks to vanish.
    pub fn smoke(&self, tick: u32, rise: u32) -> impl Iterator<Item = Smoke> + '_ {
        self.steps.iter().filter_map(move |s| {
            let Some(Trigger::Effect { job, ticks, delay, x, y, smoke }) = s.trigger else {
                return None;
            };
            let age = tick.checked_sub(s.start + delay)?;
            let at = [x as f32, y as f32];
            (age < ticks + rise).then_some(Smoke { job, age, ticks, at, chimney: smoke })
        })
    }
}

/// The first frame of a walk stands, the others are one walking cycle.
pub fn walk_frame(cycle: f32, frames: u32) -> u32 {
    if frames < 3 {
        return 0;
    }
    let steps = frames - 1;
    1 + ((cycle.rem_euclid(1.0) * steps as f32) as u32).min(steps - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(task: i32, x: i32, y: i32, duration: i32, dir: i32) -> JobNode {
        JobNode {
            task,
            job_part: 7,
            x,
            y,
            dir,
            duration,
            forward: true,
            visible: task != task::WAIT,
            entity: 0,
            trigger: -1,
        }
    }

    fn play() -> Play {
        let nodes = [
            node(task::GO, 2, 2, -1, 0),
            node(task::WORK, 2, 2, 0, 4),
            node(task::WAIT, 0, 0, 20, 0),
            node(24, 0, 0, 0, 0),
        ];
        let effect = Trigger::Effect { job: 74, ticks: 10, delay: 2, x: 5, y: -9, smoke: true };
        let triggers = [Some(Trigger::Start(5)), Some(effect), Some(Trigger::Clear(5)), None];
        Play::from_nodes(&nodes, (0, 0), |_, _| 13, |n| triggers[n]).unwrap()
    }

    #[test]
    fn plays_a_list() {
        let p = play();
        assert_eq!(p.length, 18 + 13 + 20);
        let half = p.actor(9).unwrap();
        assert_eq!((half.at, half.direction), ([12.0, 12.0], 1));
        let work = p.actor(20).unwrap();
        assert_eq!((work.at, work.direction, work.frame), ([24.0, 24.0], 4, 2));
        assert_eq!(p.actor(40), None);
        assert_eq!(p.overlay(5, 4), Some(Overlay::Runs(4)));
        assert_eq!(p.overlay(5, 45), Some(Overlay::Hidden));
        assert_eq!(p.overlay(1, 45), None);
        assert_eq!(p.smoke(19, 5).count(), 0);
        assert_eq!(p.smoke(20, 5).next().unwrap().age, 0);
        assert_eq!(p.smoke(35, 5).count(), 0);
    }

    #[test]
    fn fits_the_working_time() {
        let p = play();
        let real = (p.length as f32 * TICK) as u32;
        // Much time: inside first, then nearly as fast as in its own game.
        assert_eq!(p.tick(0, real * 4), None);
        assert_eq!(p.tick(real * 4, real * 4), Some(p.length - 1));
        // Little time: the whole list, faster.
        assert_eq!(p.tick(0, real / 2), Some(0));
        assert_eq!(p.tick(real / 4, real / 2), Some(p.length / 2));
    }

    #[test]
    fn directions() {
        let all = [(24., 0.), (12., 12.), (-12., 12.), (-24., 0.), (-12., -12.), (12., -12.)];
        for (i, (x, y)) in all.into_iter().enumerate() {
            assert_eq!(direction(x, y), Some(i as u32));
        }
        assert_eq!(direction(0.0, 0.0), None);
    }

    #[test]
    fn lists_that_lead_away_are_refused() {
        let nodes = [node(10, 0, 0, 0, 0), node(24, 0, 0, 0, 0)];
        assert_eq!(Play::from_nodes(&nodes, (0, 0), |_, _| 13, |_| None), None);
    }

    #[test]
    fn walking() {
        assert_eq!(walk_frame(0.0, 13), 1);
        assert_eq!(walk_frame(0.999, 13), 12);
        assert_eq!(walk_frame(1.0, 13), 1);
        assert_eq!(walk_frame(0.5, 1), 0);
    }
}

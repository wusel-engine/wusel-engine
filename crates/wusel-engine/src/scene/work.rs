// SPDX-License-Identifier: GPL-3.0-or-later

//! People of The Settlers IV at work: which picture of a movement somebody shows in a step of
//! his list, and where he stands on the screen.

use crate::landscape::point_pos;
use std::sync::OnceLock;
use wusel_formats::defines::SETTLER_JOB_PARTS_ANIMATIONS as MOVEMENTS;
use wusel_game::entity::{Activity, Entity, Settler};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::task;

/// The step of his list somebody is at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Step {
    task: i32,
    forward: bool,
    /// The tick its movement began at.
    pub since: u32,
}

impl Step {
    pub fn of(g: &Game, tribe: u8, s: &Settler) -> Option<Step> {
        let Activity::Job(run) = &s.activity else { return None };
        let rules = g.rules();
        let node = rules.data.job(tribe.into(), run.list)?.get(run.node)?;
        // (a way over the land has no time of its own)
        let since = if run.until > 0 { run.started } else { s.anim_start };
        Some(Step { task: node.task, forward: node.forward, since })
    }

    /// He puts something down: the pictures of taking it, from the last to the first.
    pub fn puts_down(self) -> bool {
        !self.forward || matches!(self.task, task::PUT_GOOD | task::PUT_GOOD_VIRTUAL)
    }

    /// He does something. Whoever waits stands still, also if his step has the pictures of
    /// walking, and so does somebody whose way is not free yet.
    pub fn works(self) -> bool {
        matches!(
            self.task,
            task::WORK
                | task::WORK_VIRTUAL
                | task::PRODUCE_VIRTUAL
                | task::PLANT
                | task::WORK_ON_ENTITY
                | task::WORK_ON_ENTITY_VIRTUAL
                | task::RESOURCE_GATHERING
                | task::RESOURCE_GATHERING_VIRTUAL
        ) || self.handles()
    }

    /// He takes something or puts it down, once.
    fn handles(self) -> bool {
        matches!(self.task, task::GET_GOOD | task::GET_GOOD_VIRTUAL | task::PUT_GOOD | task::PUT_GOOD_VIRTUAL)
    }

    /// Which of the pictures he shows after `age` ticks when he does not walk.
    pub fn picture(self, age: usize, pictures: usize) -> usize {
        let last = pictures.max(1) - 1;
        let done = match (self.works(), self.handles()) {
            (false, _) => 0,
            (_, true) => age.min(last),
            _ => age % (last + 1),
        };
        if self.puts_down() { last - done } else { done }
    }
}

/// Is this movement a way of walking? Nobody does it on the spot.
pub(crate) fn walks(movement: u16) -> bool {
    static WALKS: OnceLock<Vec<bool>> = OnceLock::new();
    let walks = WALKS.get_or_init(|| {
        let mut walks = Vec::new();
        for (at, name) in MOVEMENTS.iter().filter_map(|(at, name)| Some((usize::try_from(*at).ok()?, name))) {
            walks.resize(walks.len().max(at + 1), false);
            walks[at] |= name.contains("_WALK");
        }
        walks
    });
    walks.get(usize::from(movement)).is_some_and(|w| *w)
}

/// Where somebody is on the way from `s.from` to where he goes, as a point of the land's
/// picture.
///
/// Who works at a house belongs to its picture: he stands at the same point of it whatever the
/// land under his feet is like, or he would be beside his anvil on a slope. Who works out on the
/// land is moved from the cell he stands on in the same way.
pub(crate) fn place(g: &Game, e: &Entity, s: &Settler, tick_f: f32) -> [f32; 2] {
    let w = &g.world;
    let height = |p: Pos| w.height[w.idx(p)];
    let point = |p: Pos, height: u8| point_pos(p.x as u32, p.y as u32, height);
    let (a, b) = match s.vpos {
        Some(to) => {
            let house = super::worker_patch(g, e.id, s).and_then(|house| g.entities.get(house));
            let foot = height(house.map_or(e.pos, |house| house.pos));
            (point(s.from, foot), point(to, foot))
        }
        None => (point(s.from, height(s.from)), point(e.pos, height(e.pos))),
    };
    let t = match s.step_ticks {
        0 => 1.0,
        n => ((tick_f - s.step_start as f32) / f32::from(n)).clamp(0.0, 1.0),
    };
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn step(task: i32, forward: bool) -> Step {
        Step { task, forward, since: 0 }
    }

    fn pictures(step: Step, ages: std::ops::Range<usize>) -> Vec<usize> {
        ages.map(|age| step.picture(age, 4)).collect()
    }

    #[test]
    fn each_step_has_its_way_to_play() {
        assert_eq!(pictures(step(task::WORK_VIRTUAL, true), 0..6), [0, 1, 2, 3, 0, 1]);
        assert_eq!(pictures(step(task::WORK_VIRTUAL, false), 0..6), [3, 2, 1, 0, 3, 2]);
        assert_eq!(pictures(step(task::GET_GOOD_VIRTUAL, true), 0..6), [0, 1, 2, 3, 3, 3]);
        for forward in [false, true] {
            assert_eq!(pictures(step(task::PUT_GOOD_VIRTUAL, forward), 0..6), [3, 2, 1, 0, 0, 0]);
        }
        // whoever waits, or waits for his way, stands
        for task in [task::WAIT_VIRTUAL, task::WAIT, task::GO_TO_TARGET, task::GO_HOME] {
            assert_eq!(pictures(step(task, true), 0..6), [0; 6]);
        }
        assert_eq!(step(task::WORK, true).picture(5, 0), 0);
    }

    #[test]
    fn walking_is_known_by_its_name() {
        let named = |n: &str| MOVEMENTS.iter().find(|m| m.1 == n).unwrap().0 as u16;
        for n in ["S_WALK", "S_WALK_GLOWSTEEL", "C_WALK", "SME_WALK_GOLDORE"] {
            assert!(walks(named(n)), "{n}");
        }
        for n in ["S_WORK", "S_COOL_STEEL", "S_PICKUP_COAL", "C_IDLE1"] {
            assert!(!walks(named(n)), "{n}");
        }
        assert!(!walks(0) && !walks(u16::MAX));
    }
}

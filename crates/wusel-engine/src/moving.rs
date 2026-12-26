// SPDX-License-Identifier: GPL-3.0-or-later

//! What moves at the houses of The Settlers IV: wheels, doors, fires, the animals of a ranch, and
//! the smoke over the chimneys. Much of it waits until whoever works in the house comes to the
//! step of his list that starts it. It is only looked at and heard: the game knows nothing of it,
//! so after loading it is taken from what everybody is at.

use std::collections::HashMap;
use wusel_formats::gamedata::{BuildingInfo, GameData, Patch, Smoke, trigger};
use wusel_game::entity::{Activity, Building, Entity, Id, Kind};
use wusel_game::game::Game;
use wusel_game::ids::{HERD, building, house};

/// Kinds of parts.
const ALWAYS: i32 = 0;
const NOW_AND_THEN: i32 = 1;
const WHEN_STARTED: i32 = 2;

/// What has happened to a part of a house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct State {
    seen: bool,
    /// Pictures it has moved on, up to `since` if it runs: the last tick before it began, as the
    /// next picture is seen at once.
    done: u32,
    since: Option<u32>,
}

impl State {
    fn at_first(p: &Patch) -> Self {
        let runs = p.kind == ALWAYS && p.ticks != 0;
        Self { seen: p.kind != WHEN_STARTED, done: 0, since: runs.then_some(0) }
    }

    fn steps(&self, tick: u32, pace: u32) -> u32 {
        // (all that runs from the beginning moves in step)
        let since = |t: u32| if t == 0 { tick / pace } else { tick.saturating_sub(t) / pace };
        self.done + self.since.map_or(0, since)
    }

    /// `before`: the last tick before that.
    fn after(self, what: trigger::Slot, before: u32, pace: u32) -> Self {
        match what {
            trigger::Slot::Start => Self { seen: true, since: self.since.or(Some(before)), ..self },
            trigger::Slot::Stop => Self { done: self.steps(before, pace), since: None, ..self },
            trigger::Slot::Clear => Self { seen: false, done: 0, since: None },
        }
    }
}

#[derive(Debug, Default)]
struct House {
    uid: u32,
    /// The parts that steps have started or stopped, by slot.
    parts: HashMap<i32, State>,
    /// A part that the house does not have by itself, and the last tick before it.
    extra: Option<(Patch, u32)>,
    smoke: Option<(Smoke, u32)>,
    /// When its last animal came.
    herd: Option<u32>,
}

/// A part of a house that is seen now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub slot: i32,
    /// Its animation in the set of the house.
    pub job: i32,
    pub frame: usize,
    /// It is heard at this tick: which sound, and how often of a hundred times.
    pub sound: Option<(i32, i32)>,
}

/// How many ticks a part shows each of its pictures: those of Romans and Vikings move slower.
fn pace(tribe: u8) -> u32 {
    if tribe <= 1 { 3 } else { 1 }
}

#[derive(Default)]
pub struct Moving {
    houses: HashMap<Id, House>,
}

impl Moving {
    /// After loading: what everybody at work has started at his house until now.
    pub fn of(g: &Game) -> Self {
        let (mut new, rules) = (Self::default(), g.rules());
        for e in g.entities.iter().filter(|e| e.alive) {
            let Kind::Settler(s) = &e.kind else { continue };
            let Activity::Job(run) = &s.activity else { continue };
            let Some(nodes) = rules.data.job(e.tribe.into(), run.list).filter(|_| run.building != 0) else { continue };
            let begun = if run.started > 0 { run.started } else { g.tick };
            for n in nodes.iter().take(run.node + 1).filter(|n| n.trigger > 0) {
                new.stir(g, run.building, n.trigger, begun);
            }
        }
        new
    }

    /// After every tick of the game.
    pub fn on_tick(&mut self, g: &Game) {
        for &(house, what) in &g.stirs {
            self.stir(g, house, what, g.tick);
        }
        if g.tick % 256 == 0 {
            self.houses.retain(|&id, h| g.entities.get(id).is_some_and(|e| e.alive && e.uid == h.uid));
        }
    }

    fn stir(&mut self, g: &Game, id: Id, what: i32, tick: u32) {
        let Some(e) = g.entities.get(id).filter(|e| e.alive) else { return };
        let Kind::Building(b) = &e.kind else { return };
        let rules = g.rules();
        let Some(info) = rules.data.buildings.get(usize::from(e.tribe)).and_then(|m| m.get(&b.btype.into())) else { return };
        let tribe = wusel_game::folk::plan(e.tribe, b.btype).0;
        let h = self.houses.entry(id).or_default();
        if h.uid != e.uid {
            *h = House { uid: e.uid, ..House::default() };
        }
        h.stir(&rules.data, info, tribe, what, tick.saturating_sub(1));
    }

    /// The parts of a house that are seen now, in the order of its files; `frames` counts the
    /// pictures of an animation.
    pub fn parts(&self, e: &Entity, b: &Building, info: &BuildingInfo, tribe: u8, tick: u32, frames: &mut dyn FnMut(i32) -> usize) -> Vec<Part> {
        let empty = House::default();
        let h = self.houses.get(&e.id).filter(|h| h.uid == e.uid).unwrap_or(&empty);
        if info.house_kind == house::ANIMALRANCH {
            return h.pen(b, info, tribe, tick, frames).into_iter().collect();
        }
        let mut parts: Vec<Part> = (info.patches.iter())
            .filter(|p| p.job > 0)
            .filter_map(|p| {
                let state = h.parts.get(&p.slot).copied().unwrap_or_else(|| State::at_first(p));
                state.seen.then(|| part(p, state, e.uid, pace(tribe), tick, frames(p.job)))
            })
            .collect();
        if let Some((p, since)) = &h.extra {
            parts.retain(|q| q.slot != p.slot);
            parts.push(part(p, State { seen: true, done: 0, since: Some(*since) }, e.uid, pace(tribe), tick, frames(p.job)));
        }
        parts
    }

    /// Smoke or steam over a house: animation and picture in the set of effects, and where, in
    /// pixels from the house's point.
    pub fn smoke(&self, e: &Entity, tick: u32, mut frames: impl FnMut(usize) -> usize) -> Option<(usize, usize, (i32, i32))> {
        let (smoke, since) = self.houses.get(&e.id).filter(|h| h.uid == e.uid)?.smoke?;
        let (job, frame) = puff(smoke, tick.saturating_sub(since) as usize, &mut frames)?;
        Some((job, frame, smoke.at))
    }
}

impl House {
    fn stir(&mut self, data: &GameData, info: &BuildingInfo, tribe: u8, what: i32, before: u32) {
        if what == HERD {
            self.herd = Some(before);
        } else if let Some((what, slot)) = trigger::slot(what) {
            if let Some(p) = info.patches.iter().find(|p| p.slot == slot) {
                let state = self.parts.entry(slot).or_insert_with(|| State::at_first(p));
                *state = state.after(what, before, pace(tribe));
            }
        } else if let Some(t) = data.triggers.get(usize::from(tribe)).and_then(|t| t.get(&what)) {
            if let Some(smoke) = t.smoke {
                self.smoke = Some((smoke, before));
            }
            if let Some(p) = &t.patch {
                self.extra = Some((p.clone(), before));
            }
        }
    }

    /// The animals of a ranch, which are one picture: the first of its parts has one of them, the
    /// second two, and so on. Donkeys never rest, the others do some time after a new one came.
    fn pen(&self, b: &Building, info: &BuildingInfo, tribe: u8, tick: u32, frames: &mut dyn FnMut(i32) -> usize) -> Option<Part> {
        let there = (b.counter as usize).checked_sub(1)?;
        let animals = info.patches.get(there.min(info.patches.len().checked_sub(1)?))?;
        let donkeys = b.btype == building::DONKEYRANCH;
        let p = Patch {
            job: animals.job,
            kind: if donkeys { ALWAYS } else { WHEN_STARTED },
            // (the donkeys' own sounds belong to slots that nobody starts)
            sound: if donkeys { 0 } else { info.patches[0].sound },
            slot: 0,
            ..info.patches[0].clone()
        };
        let since = self.herd.or(donkeys.then_some(0));
        let state = State { seen: true, done: if since.is_some() { 0 } else { u32::from(u8::MAX) }, since };
        Some(part(&p, state, 0, pace(tribe), tick, frames(p.job)))
    }
}

/// How a part looks and sounds at a tick.
fn part(p: &Patch, state: State, uid: u32, pace: u32, tick: u32, frames: usize) -> Part {
    let count = frames.max(1) as u32;
    // (a byte in the files: -1 is 255)
    let ticks = u32::from(p.ticks as u8);
    let at = |steps: u32| match p.kind {
        WHEN_STARTED => {
            let last = if ticks == 0 { count } else { ticks } - 1;
            Some(steps).filter(|s| *s <= last).ok_or(last % count).map(|s| s % count)
        }
        NOW_AND_THEN if ticks > 0 => now_and_then(uid, p.slot, ticks, count, steps).ok_or(0),
        _ => Ok(steps % count),
    };
    // (these take care of themselves)
    let state = if p.kind == NOW_AND_THEN { State { since: Some(0), ..state } } else { state };
    let steps = state.steps(tick, pace);
    let shown = at(steps);
    let new = state.since.is_some() && (tick == 0 || steps != state.steps(tick - 1, pace));
    let heard = new && p.sound > 0 && shown == Ok(p.sound_frame.max(0) as u32);
    let (Ok(frame) | Err(frame)) = shown;
    Part { slot: p.slot, job: p.job, frame: frame as usize, sound: heard.then_some((p.sound, p.sound_random)) }
}

/// The picture of a part that moves once in a while, or `None` while it rests: the breaks are
/// `ticks` long and up to half as much again, and every house has its own.
fn now_and_then(uid: u32, slot: i32, ticks: u32, count: u32, steps: u32) -> Option<u32> {
    let late = (ticks.div_ceil(2) - 1) / 2;
    let round = count + 1 + ticks + late;
    let mixed = |n: u32| {
        let x = (uid ^ ((slot as u32) << 24)).wrapping_mul(0x9e37_79b9) ^ n.wrapping_mul(0x85eb_ca6b);
        (x ^ (x >> 15)).wrapping_mul(0xc2b2_ae35) >> 7
    };
    let steps = steps + mixed(0) % round;
    let (turn, now) = (steps / round, steps % round);
    now.checked_sub(mixed(turn + 1) % (late + 1)).filter(|f| *f < count)
}

/// Which animation and picture smoke shows `age` ticks after it began. Smoke that rises has two
/// more animations: it begins with the one before its own and ends with the one after it.
fn puff(s: Smoke, age: usize, frames: &mut impl FnMut(usize) -> usize) -> Option<(usize, usize)> {
    let (job, ticks) = (usize::try_from(s.job).ok()?, usize::from(s.ticks as u8));
    let mut count = |job: usize| frames(job).max(1);
    if !s.rises {
        return (age < ticks).then(|| (job, age % count(job)));
    }
    let mut left = age;
    let (first, last) = (count(job - 1), count(job + 1));
    for (job, long, count) in [(job - 1, first, first), (job, ticks, count(job)), (job + 1, last, last)] {
        match left.checked_sub(long) {
            Some(more) => left = more,
            None => return Some((job, left % count)),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use trigger::Slot::{Clear, Start, Stop};

    fn patch(kind: i32, ticks: i32) -> Patch {
        Patch { job: 9, kind, ticks, slot: 5, sound: 7, sound_frame: 1, sound_random: 100 }
    }

    fn frames(p: &Patch, state: State, pace: u32, ticks: std::ops::Range<u32>) -> Vec<usize> {
        ticks.map(|t| part(p, state, 1, pace, t, 4).frame).collect()
    }

    #[test]
    fn a_wheel_turns_while_somebody_works() {
        let p = patch(ALWAYS, 0);
        let rests = State::at_first(&p);
        assert!(rests.seen);
        assert_eq!(frames(&p, rests, 1, 100..104), [0; 4]);
        let turns = rests.after(Start, 100, 1);
        assert_eq!(frames(&p, turns, 1, 100..106), [0, 1, 2, 3, 0, 1]);
        assert_eq!(turns.after(Start, 103, 1), turns, "it turns already");
        let stopped = turns.after(Stop, 106, 1);
        assert_eq!(frames(&p, stopped, 1, 106..110), [2; 4], "and stays as it is");
        assert_eq!(frames(&p, stopped.after(Start, 200, 1), 1, 200..204), [2, 3, 0, 1]);
        // those of Romans and Vikings are slower
        assert_eq!(frames(&p, rests.after(Start, 100, 3), 3, 100..107), [0, 0, 0, 1, 1, 1, 2]);
    }

    #[test]
    fn a_fire_is_there_from_its_start_until_it_is_cleared() {
        let p = patch(WHEN_STARTED, 0);
        let out = State::at_first(&p);
        assert!(!out.seen);
        let burns = out.after(Start, 10, 1);
        assert!(burns.seen);
        assert_eq!(frames(&p, burns, 1, 10..17), [0, 1, 2, 3, 3, 3, 3], "one round, then the last picture");
        assert_eq!(frames(&patch(WHEN_STARTED, 6), burns, 1, 10..18), [0, 1, 2, 3, 0, 1, 1, 1]);
        assert_eq!(burns.after(Clear, 20, 1), out);
        let long = patch(WHEN_STARTED, -1);
        assert_eq!(frames(&long, burns, 1, 263..267), [1, 2, 2, 2]);
    }

    #[test]
    fn each_round_is_heard_once() {
        let heard = |p: &Patch, state: State, pace: u32| (100..124).filter(|&t| part(p, state, 1, pace, t, 4).sound.is_some()).collect::<Vec<_>>();
        let wheel = patch(ALWAYS, 0);
        assert!(heard(&wheel, State::at_first(&wheel), 1).is_empty(), "it stands still");
        assert_eq!(heard(&wheel, State::at_first(&wheel).after(Start, 100, 1), 1), [101, 105, 109, 113, 117, 121]);
        assert_eq!(heard(&wheel, State::at_first(&wheel).after(Start, 100, 3), 3), [103, 115]);
        let once = patch(WHEN_STARTED, 0);
        assert_eq!(heard(&once, State::at_first(&once).after(Start, 100, 1), 1), [101]);
    }

    /// The Trojans' gold smelter has four parts with a sound: they are only heard at work.
    #[test]
    fn a_smelter_without_ore_is_silent() {
        let Some(root) = wusel_formats::install::find() else {
            eprintln!("game data not found; skipping");
            return;
        };
        let rules = wusel_game::rules::Rules::load(&root, false).unwrap();
        let smelter = i32::from(building::SMELTGOLD);
        let parts: Vec<Patch> = rules.data.buildings[4][&smelter].patches.iter().filter(|p| p.sound > 0).cloned().collect();
        assert_eq!(parts.len(), 4);
        let rounds = |p: &Patch, state: State| (0..1000).filter(|&t| part(p, state, 1, 1, t, 20).sound.is_some()).count();
        for p in &parts {
            let rests = State::at_first(p);
            assert_eq!(rounds(p, rests), 0, "{p:?}");
            assert_eq!(rounds(p, rests.after(Start, 100, 1).after(Stop, 200, 1)), 0, "{p:?}");
            assert_eq!(rounds(p, rests.after(Start, 100, 1)), 45, "{p:?}");
        }
    }

    #[test]
    fn some_parts_move_now_and_then() {
        for (uid, ticks) in [(1, 30), (77, 20), (4000, 255), (5, 1)] {
            let moves: Vec<bool> = (0..20_000).map(|s| now_and_then(uid, 5, ticks, 4, s).is_some()).collect();
            let mut breaks = Vec::new();
            let mut rest = 0;
            for m in moves.iter().skip_while(|m| !**m) {
                match (m, rest) {
                    (false, _) => rest += 1,
                    (true, 0) => {}
                    (true, _) => breaks.push(std::mem::take(&mut rest)),
                }
            }
            let (least, most) = (*breaks.iter().min().unwrap(), *breaks.iter().max().unwrap());
            assert!(least >= ticks && most <= ticks + ticks.div_ceil(2) + 1, "{ticks}: {least} to {most}");
            assert!(ticks < 9 || least < most, "{ticks}: always {least}");
        }
        let first = |uid| (0..999).find(|&s| now_and_then(uid, 5, 50, 4, s) == Some(0));
        assert!((1..9).any(|uid| first(uid) != first(9)), "each house for itself");
    }

    #[test]
    fn smoke_rises_and_fades() {
        let s = Smoke { job: 74, ticks: 5, frame: 6, at: (61, -57), rises: true };
        let seen = |s: Smoke, ages: std::ops::Range<usize>| ages.map(|a| puff(s, a, &mut |job| if job == 74 { 2 } else { 3 })).collect::<Vec<_>>();
        let expected = [(73, 0), (73, 1), (73, 2), (74, 0), (74, 1), (74, 0), (74, 1), (74, 0), (75, 0), (75, 1), (75, 2)];
        assert_eq!(seen(s, 0..11), expected.map(Some));
        assert_eq!(seen(s, 11..13), [None; 2]);
        let steam = Smoke { rises: false, ticks: 3, ..s };
        assert_eq!(seen(steam, 0..4), [Some((74, 0)), Some((74, 1)), Some((74, 0)), None]);
    }
}

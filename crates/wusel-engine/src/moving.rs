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

/// The animations of a mill's wheels: its sails, and the wheel at the back of the Trojans' mill.
const SAILS: i32 = 26;
const WHEELS: [i32; 2] = [SAILS, 28];
/// How many ticks the first pictures of a wheel are seen that begins to turn evenly, and backwards
/// the last ones before it rests.
const GENTLY: [u32; 3] = [4, 3, 2];

/// What has happened to a part of a house.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct State {
    seen: bool,
    /// Ticks it has run, up to `since` if it runs: the last tick before it began, as the next
    /// picture is seen at once.
    done: u32,
    since: Option<u32>,
    /// From when until when it ran the last time.
    ran: Option<(u32, u32)>,
}

impl State {
    fn at_first(p: &Patch) -> Self {
        let runs = p.kind == ALWAYS && p.ticks != 0;
        Self { seen: p.kind != WHEN_STARTED, done: 0, since: runs.then_some(0), ran: None }
    }

    fn steps(&self, tick: u32, pace: u32) -> u32 {
        self.ticks(tick) / pace
    }

    /// (All that runs from the beginning moves in step.)
    fn ticks(&self, tick: u32) -> u32 {
        self.done + self.since.map_or(0, |t| tick.saturating_sub(t))
    }

    /// The picture of a wheel that turns evenly, one picture at every tick: it begins gently, and
    /// when the work is done it turns on to the picture it began with and comes to rest there. So
    /// it always begins with the first one. (The next sack comes long after it rests.)
    fn turns(&self, tick: u32, count: u32) -> u32 {
        let begun = |age: u32| slowly(age, GENTLY);
        let steps = match (self.since, self.ran) {
            (Some(from), _) => begun(tick.saturating_sub(from)),
            // (after loading nobody knows how long it ran)
            (None, Some((from, to))) if to > from => {
                let [a, b, c] = GENTLY;
                let there = begun(to - from);
                let slow = GENTLY.len() as u32;
                let even = (count - (there + slow) % count) % count;
                let after = tick.saturating_sub(to);
                // (the last pictures: each is seen longer than the one before)
                there + after.min(even) + moved(after.saturating_sub(even), [c, b, a])
            }
            _ => 0,
        };
        steps % count
    }

    /// `before`: the last tick before that.
    fn after(self, what: trigger::Slot, before: u32) -> Self {
        match what {
            trigger::Slot::Start => Self { seen: true, since: self.since.or(Some(before)), ..self },
            trigger::Slot::Stop => {
                let ran = self.since.map(|from| (from, before)).or(self.ran);
                Self { done: self.ticks(before), since: None, ran, ..self }
            }
            trigger::Slot::Clear => Self { seen: false, done: 0, since: None, ran: None },
        }
    }
}

/// How many pictures a wheel has moved on that begins to turn: the first ones take so many ticks,
/// all others one.
fn slowly(age: u32, first: [u32; 3]) -> u32 {
    let all: u32 = first.iter().sum();
    moved(age, first) + age.saturating_sub(all)
}

/// The same for a wheel that has only these pictures before it.
fn moved(age: u32, pictures: [u32; 3]) -> u32 {
    let mut end = 0;
    pictures.iter().filter(|&&ticks| { end += ticks; end <= age }).count() as u32
}

#[derive(Debug, Default)]
struct House {
    uid: u32,
    /// The parts that steps have started or stopped, by slot.
    parts: HashMap<i32, State>,
    /// A part that the house does not have by itself, and the last tick before it.
    extra: Option<(Patch, u32)>,
    smoke: Option<(Smoke, u32)>,
    /// What let it out, or would have done so at another tribe's house.
    puffed: Option<(i32, u32)>,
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
    /// pictures of an animation. Everything as in the original; see [`Moving::evenly`].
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
            parts.push(part(p, State { seen: true, done: 0, since: Some(*since), ran: None }, e.uid, pace(tribe), tick, frames(p.job)));
        }
        parts
    }

    /// The same with the wheels of mills that turn evenly: one picture at every
    /// tick for all tribes, with a gentle beginning and end. In the original those of Romans and
    /// Vikings show each for three ticks and all are cut off where they are. What is heard stays.
    pub fn evenly(&self, e: &Entity, b: &Building, info: &BuildingInfo, tribe: u8, tick: u32, frames: &mut dyn FnMut(i32) -> usize) -> Vec<Part> {
        let mut parts = self.parts(e, b, info, tribe, tick, frames);
        let house = self.houses.get(&e.id).filter(|h| h.uid == e.uid);
        for part in parts.iter_mut().filter(|p| WHEELS.contains(&p.job)) {
            let state = house.and_then(|h| h.parts.get(&part.slot)).copied();
            part.frame = state.map_or(0, |s| s.turns(tick, round(tribe, part.job, frames(part.job)))) as usize;
        }
        parts
    }

    /// The parts of a house in the look of another tribe's (`info` and `tribe`; `own`: how it is
    /// built itself). What it has, too, moves as it does, a wheel for a wheel, all else as where
    /// nobody is at work.
    #[allow(clippy::too_many_arguments)]
    pub fn alike(&self, e: &Entity, b: &Building, own: &BuildingInfo, info: &BuildingInfo, tribe: u8, tick: u32, frames: &mut dyn FnMut(i32) -> usize) -> Vec<Part> {
        let empty = House::default();
        let h = self.houses.get(&e.id).filter(|h| h.uid == e.uid).unwrap_or(&empty);
        if info.house_kind == house::ANIMALRANCH {
            return h.pen(b, info, tribe, tick, frames).into_iter().collect();
        }
        let parts = info.patches.iter().filter(|p| p.job > 0);
        let parts = parts.filter_map(|p| {
            let state = h.state_like(own, p);
            let mut seen = state.seen.then(|| part(p, state, e.uid, pace(tribe), tick, frames(p.job)))?;
            if WHEELS.contains(&p.job) {
                seen.frame = state.turns(tick, round(tribe, p.job, frames(p.job))) as usize;
            }
            Some(seen)
        });
        parts.collect()
    }

    /// The smoke of a house in the look of this tribe's, like [`Moving::smoke`].
    pub fn smoke_alike(&self, data: &GameData, e: &Entity, tribe: u8, tick: u32, mut frames: impl FnMut(usize) -> usize) -> Option<(usize, usize, (i32, i32))> {
        let (what, since) = self.houses.get(&e.id).filter(|h| h.uid == e.uid)?.puffed?;
        let smoke = data.triggers.get(usize::from(tribe))?.get(&what)?.smoke?;
        let (job, frame) = puff(smoke, tick.saturating_sub(since) as usize, &mut frames)?;
        Some((job, frame, smoke.at))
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
            return;
        }
        if let Some((what, slot)) = trigger::slot(what) {
            if let Some(p) = info.patches.iter().find(|p| p.slot == slot) {
                let state = self.parts.entry(slot).or_insert_with(|| State::at_first(p));
                *state = state.after(what, before);
            }
            return;
        }
        if data.triggers.iter().any(|t| t.get(&what).is_some_and(|t| t.smoke.is_some())) {
            self.puffed = Some((what, before));
        }
        if let Some(t) = data.triggers.get(usize::from(tribe)).and_then(|t| t.get(&what)) {
            if let Some(smoke) = t.smoke {
                self.smoke = Some((smoke, before));
            }
            if let Some(p) = &t.patch {
                self.extra = Some((p.clone(), before));
            }
        }
    }

    /// What has happened to the part of this house that is the same as `p` of another tribe's.
    fn state_like(&self, own: &BuildingInfo, p: &Patch) -> State {
        let wheel = |q: &&Patch| WHEELS.contains(&q.job) && WHEELS.contains(&p.job);
        let same = own.patches.iter().find(|q| q.job == p.job).or_else(|| own.patches.iter().find(wheel));
        same.and_then(|q| self.parts.get(&q.slot)).copied().unwrap_or_else(|| State::at_first(p))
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
        let state = State { seen: true, done: if since.is_some() { 0 } else { u32::from(u8::MAX) * pace(tribe) }, since, ran: None };
        Some(part(&p, state, 0, pace(tribe), tick, frames(p.job)))
    }
}

/// How many pictures of a mill's wheel are one round. The last one of the Vikings' sails is the
/// first one again, where they would stand still for a moment.
fn round(tribe: u8, job: i32, frames: usize) -> u32 {
    let twice = tribe == 1 && job == SAILS && frames > 1;
    (frames.max(1) - usize::from(twice)) as u32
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
        let turns = rests.after(Start, 100);
        assert_eq!(frames(&p, turns, 1, 100..106), [0, 1, 2, 3, 0, 1]);
        assert_eq!(turns.after(Start, 103), turns, "it turns already");
        let stopped = turns.after(Stop, 106);
        assert_eq!(frames(&p, stopped, 1, 106..110), [2; 4], "and stays as it is");
        assert_eq!(frames(&p, stopped.after(Start, 200), 1, 200..204), [2, 3, 0, 1]);
        // those of Romans and Vikings are slower
        assert_eq!(frames(&p, rests.after(Start, 100), 3, 100..107), [0, 0, 0, 1, 1, 1, 2]);
        // and go on in the middle of a picture
        let stopped = rests.after(Start, 100).after(Stop, 105);
        assert_eq!(frames(&p, stopped.after(Start, 200), 3, 200..205), [1, 2, 2, 2, 3]);
    }

    #[test]
    fn sails_turn_evenly_and_come_to_rest() {
        let rests = State::at_first(&patch(ALWAYS, 0));
        assert_eq!(rests.turns(100, 5), 0);
        for count in [1, 5, 8, 9, 17] {
            for long in 1..80 {
                let runs = rests.after(Start, 100);
                let stopped = runs.after(Stop, 100 + long);
                let seen: Vec<u32> = (100..300).map(|t| if t <= 100 + long { runs.turns(t, count) } else { stopped.turns(t, count) }).collect();
                assert_eq!(stopped.turns(100 + long, count), runs.turns(100 + long, count), "nothing jumps when he stops");
                assert!(seen.windows(2).all(|w| w[1] == w[0] || w[1] == (w[0] + 1) % count), "{count}, {long}: {seen:?}");
                assert_eq!(seen[(long + count + 10) as usize..].iter().max(), Some(&0), "{count}, {long}: at rest where it began");
                assert_eq!(stopped.after(Start, 400).turns(400, count), 0);
            }
        }
        // at a sack's length: slower at both ends, and one picture at every tick between them
        let stopped = rests.after(Start, 0).after(Stop, 20);
        let seen: Vec<u32> = (0..32).map(|t| if t <= 20 { rests.after(Start, 0).turns(t, 5) } else { stopped.turns(t, 5) }).collect();
        assert_eq!(seen, [0, 0, 0, 0, 1, 1, 1, 2, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 3, 4, 0, 1, 2, 2, 3, 3, 3, 4, 4, 4, 4]);
        assert_eq!(stopped.turns(32, 5), 0);
        // loaded while he carries the flour
        assert_eq!(rests.after(Start, 50).after(Stop, 50).turns(52, 5), 0);
    }

    /// Mills of all tribes at work: which picture is seen at every tick.
    #[test]
    fn mills_at_work() {
        use wusel_game::{entity::PileRole, grid::Spiral};
        let Some(root) = wusel_formats::install::find() else {
            eprintln!("game data not found; skipping");
            return;
        };
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&root, false).unwrap());
        let map = wusel_formats::map::MapFile::open(&root.join("Map/Campaign/roman01.map")).unwrap();
        for tribe in [0, 1, 2, 4] {
            let mut g = Game::from_map(&map, rules.clone()).unwrap();
            g.players[0].tribe = tribe;
            for id in g.entities.iter().filter(|e| e.alive && e.owner == 1).map(|e| e.id).collect::<Vec<_>>() {
                g.entities.get_mut(id).unwrap().tribe = tribe;
            }
            let start = g.players[0].start;
            let around: Vec<_> = Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx as i32, e.dy as i32)).collect();
            let site = around.iter().copied().find(|&p| g.check_build(1, building::MILL, p).is_some()).unwrap();
            let mill = g.place_finished_building(1, building::MILL, site).unwrap();
            let mut sacks = 0;
            for &p in around.iter().skip(100) {
                let i = g.world.idx(p);
                let free = g.world.free(p) && g.world.pile[i] == 0 && g.world.deco[i] == 0 && g.world.flags[i] & 0x7F == 0;
                if sacks < 4 && free && g.world.owner[i] == 1 && g.eco_of(p) != 0 {
                    g.create_pile(p, rules.names().g("GOOD_GRAIN") as u8, 8, PileRole::Storage, 0);
                    sacks += 1;
                }
            }
            let gfx = wusel_formats::gfx::GfxFile::open(&root.join("Gfx"), 10 + u32::from(tribe)).unwrap();
            let count = gfx.layer_frames(SAILS as usize).unwrap().1;
            let info = g.building_info(tribe, building::MILL).unwrap().clone();
            let mut moving = Moving::of(&g);
            let mut seen = [Vec::new(), Vec::new()];
            let mut heard = Vec::new();
            for _ in 0..4000 {
                g.step(&[]);
                moving.on_tick(&g);
                let e = g.entities.get(mill).unwrap();
                let Kind::Building(b) = &e.kind else { unreachable!() };
                let mut frames = |job: i32| gfx.layer_frames(job as usize).map_or(1, |l| l.1);
                let both = [moving.parts(e, b, &info, tribe, g.tick, &mut frames), moving.evenly(e, b, &info, tribe, g.tick, &mut frames)];
                heard.push(both.each_ref().map(|p| p.iter().map(|p| p.sound).collect::<Vec<_>>()));
                for (seen, parts) in seen.iter_mut().zip(&both) {
                    seen.push(parts.iter().find(|p| p.job == SAILS).unwrap().frame);
                }
            }
            assert!(heard.iter().all(|[a, b]| a == b), "what is heard stays");
            // how long each picture was seen, and which came after it
            let runs = seen.each_ref().map(|s| s.chunk_by(|a, b| a == b).map(|c| (c[0], c.len())).collect::<Vec<_>>());
            for (how, runs) in ["original", "evenly"].iter().zip(&runs) {
                eprintln!("tribe {tribe}, {count} pictures, {how}: {} pictures seen\n  {:?}", runs.len(), &runs[..runs.len().min(75)]);
            }
            let rounds = [count, round(tribe, SAILS, count) as usize];
            for (runs, round) in runs.iter().zip(rounds) {
                assert!(runs.len() > 100, "it works");
                assert!(runs.windows(2).all(|w| w[1].0 == (w[0].0 + 1) % round), "tribe {tribe}: no picture is left out");
            }
            let long = runs[1].iter().filter(|r| r.1 > 4).collect::<Vec<_>>();
            assert!(long.iter().all(|r| r.0 == 0), "tribe {tribe}: it only rests where it began: {long:?}");
            let even = runs[1].iter().filter(|r| r.1 == 1).count();
            assert!(even * 10 > runs[1].len() * 7, "tribe {tribe}: {even} of {}", runs[1].len());
        }
    }

    #[test]
    fn a_fire_is_there_from_its_start_until_it_is_cleared() {
        let p = patch(WHEN_STARTED, 0);
        let out = State::at_first(&p);
        assert!(!out.seen);
        let burns = out.after(Start, 10);
        assert!(burns.seen);
        assert_eq!(frames(&p, burns, 1, 10..17), [0, 1, 2, 3, 3, 3, 3], "one round, then the last picture");
        assert_eq!(frames(&patch(WHEN_STARTED, 6), burns, 1, 10..18), [0, 1, 2, 3, 0, 1, 1, 1]);
        assert_eq!(burns.after(Clear, 20), out);
        let long = patch(WHEN_STARTED, -1);
        assert_eq!(frames(&long, burns, 1, 263..267), [1, 2, 2, 2]);
    }

    #[test]
    fn each_round_is_heard_once() {
        let heard = |p: &Patch, state: State, pace: u32| (100..124).filter(|&t| part(p, state, 1, pace, t, 4).sound.is_some()).collect::<Vec<_>>();
        let wheel = patch(ALWAYS, 0);
        assert!(heard(&wheel, State::at_first(&wheel), 1).is_empty(), "it stands still");
        assert_eq!(heard(&wheel, State::at_first(&wheel).after(Start, 100), 1), [101, 105, 109, 113, 117, 121]);
        assert_eq!(heard(&wheel, State::at_first(&wheel).after(Start, 100), 3), [103, 115]);
        let once = patch(WHEN_STARTED, 0);
        assert_eq!(heard(&once, State::at_first(&once).after(Start, 100), 1), [101]);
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
            assert_eq!(rounds(p, rests.after(Start, 100).after(Stop, 200)), 0, "{p:?}");
            assert_eq!(rounds(p, rests.after(Start, 100)), 45, "{p:?}");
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

    /// A house in the look of another tribe's: the same part moves with its own, a wheel with a
    /// wheel, and what it does not have is as at the beginning.
    #[test]
    fn the_same_part_of_another_tribe() {
        let of = |job: i32, slot: i32| Patch { job, slot, ..patch(WHEN_STARTED, 0) };
        let own = BuildingInfo { patches: vec![of(SAILS, 2), of(300, 5)], ..Default::default() };
        let mut h = House::default();
        let begun = State::at_first(&own.patches[0]).after(Start, 10);
        h.parts.insert(2, begun);
        let there = [of(WHEELS[1], 7), of(300, 2), of(301, 5)].map(|p| h.state_like(&own, &p));
        let rests = State::at_first(&own.patches[1]);
        assert_eq!(there, [begun, rests, rests]);
        assert!(h.state_like(&own, &of(SAILS, 1)) == begun && !rests.seen);
    }

    /// What lets out smoke at one tribe's house only is remembered for its look, and nothing of it
    /// is seen at the real one.
    #[test]
    fn smoke_of_another_tribe() {
        let Some(root) = wusel_formats::install::find() else {
            eprintln!("game data not found; skipping");
            return;
        };
        let data = wusel_game::rules::Rules::load(&root, false).unwrap().data;
        let smokes = |tribe: usize, what: i32| data.triggers[tribe].get(&what).is_some_and(|t| t.smoke.is_some());
        for (tribe, other) in [(0, 1), (1, 0), (2, 4), (4, 2)] {
            for &what in data.triggers[other].keys().filter(|w| smokes(other, **w) && trigger::slot(**w).is_none()) {
                let mut h = House::default();
                h.stir(&data, &BuildingInfo::default(), tribe as u8, what, 9);
                assert_eq!((h.puffed, h.smoke.is_some()), (Some((what, 9)), smokes(tribe, what)), "{tribe}: {what}");
            }
        }
    }
}

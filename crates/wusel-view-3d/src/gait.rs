// SPDX-License-Identifier: GPL-3.0-or-later

//! How somebody gets from what a game says in one moment to what it says in the next. Games know nodes and
//! what is done there. They don't turn around slowly, walk the last step to a tree, or bring one movement
//! into the next; and many don't tell who of all these carriers is the same as before.

use std::f32::consts::{PI, TAU};
use std::hash::{Hash, Hasher};

use wusel_gpu3d::Step;
pub use wusel_gpu3d::quick::{Quick, Table};
use wusel_land::chance;

use crate::cast::Motion;
use crate::terms::{Doing, Ware, Who};

/// Seconds from one movement to the next.
pub const BLEND: f32 = 0.2;
/// So far somebody turns in a second.
const TURNS: f32 = 6.0;
/// Units in a second of somebody who goes to where he should be.
const CATCHES: f32 = 3.5;
/// Units in a second that nobody goes: he is just somewhere else.
const JUMPS: f32 = 16.0;
/// And so far away it is somebody else.
const OTHER: f32 = 4.0;
/// Rounds of a walk in a second at most: whoever is faster takes longer steps.
const HURRY: f32 = 1.9;
/// How much slower or faster a movement is done to fill its time.
const PACE: [f32; 2] = [0.6, 1.6];
/// Longer than that nothing was shown: all begins anew.
const GAP: f32 = 1.0;
/// Squares of the world in which somebody is looked for.
const CELL: f32 = 4.0;

/// One number for whatever makes a difference.
pub fn digest(of: impl Hash) -> u64 {
    let mut quick = Quick::default();
    of.hash(&mut quick);
    quick.finish()
}

/// Which way to turn to look there.
pub fn towards([x, z]: [f32; 2]) -> f32 {
    (-x).atan2(z)
}

/// Somebody, an animal, a ship, and what a game says of them.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub who: Who,
    /// The same one has the same number in each picture, if the game knows. If not, it is whoever was nearest
    pub id: Option<u64>,
    pub at: [f32; 2],
    /// Clockwise from the south
    pub turn: f32,
    pub doing: Doing,
    /// Seconds since that began, and how long it takes all in all
    pub since: f32,
    pub long: Option<f32>,
    pub holds: Option<Ware>,
    /// What he works with, if it is another thing than what others of his trade have
    pub tool: Option<Ware>,
    pub owner: [u8; 3],
    pub size: f32,
    /// Units above the ground
    pub up: f32,
}

impl Actor {
    /// Who just stands there.
    pub fn new(who: Who, at: [f32; 2], turn: f32, owner: [u8; 3]) -> Actor {
        Actor { who, id: None, at, turn, doing: Doing::Stand, since: 0.0, long: None, holds: None, tool: None, owner, size: 1.0, up: 0.0 }
    }

    pub fn doing(self, doing: Doing, since: f32, long: Option<f32>) -> Actor {
        Actor { doing, since, long, ..self }
    }

    pub fn holds(self, holds: Option<Ware>) -> Actor {
        Actor { holds, ..self }
    }

    pub fn tool(self, tool: Option<Ware>) -> Actor {
        Actor { tool, ..self }
    }
}

/// The same one as he is shown.
#[derive(Clone, Copy, Debug)]
pub struct Gait {
    /// Whom that is about
    body: (usize, [u8; 3]),
    id: Option<u64>,
    /// Another one in the same square
    next: Option<usize>,
    found: bool,
    /// Where the game has him, and where he is
    told: [f32; 2],
    pub at: [f32; 2],
    pub turn: f32,
    /// Rounds of walking so far
    walked: f32,
    /// Always the same for the same one
    pub dice: u32,
    /// It may be another thing than the game says, as long as he is on his way there
    pub doing: Doing,
    pub step: Step,
    /// What he did before, and when he stopped
    was: Option<(Step, f32)>,
    /// How fast the movement is done, 0 if it doesn't go on
    pub pace: f32,
    /// The moment of the movement in the last picture; -1 if it has begun since then
    pub from: f32,
    /// Units he has come since the last picture, each way
    moved: [f32; 2],
    /// Since when he has been on his way without a stop, until when, and so many units in a second each way
    pub went: Option<([f32; 2], [f32; 2])>,
}

impl Gait {
    /// As the card wants it.
    pub fn before(&self, time: f32) -> Option<(Step, f32)> {
        let (step, ended) = self.was?;
        let left = 1.0 - (time - ended) / BLEND;
        (left > 0.0).then_some((step, left.min(1.0)))
    }
}

/// Everybody who was there in the last picture, and who is in this one.
#[derive(Default)]
pub struct Gaits {
    pub time: f32,
    /// Seconds since the last picture
    pub passed: f32,
    last: Vec<Gait>,
    now: Vec<Gait>,
    /// The first one in each square, of the last picture
    near: Table<(usize, u32, [i32; 2]), usize>,
    ids: Table<u64, usize>,
    dice: u32,
}

fn colour([r, g, b]: [u8; 3]) -> u32 {
    u32::from_le_bytes([r, g, b, 0])
}

/// How many times a movement of so many seconds is done in `long`, and how much faster than it is meant.
pub fn rounds(seconds: f32, doing: Doing, long: f32) -> (f32, f32) {
    let fights = matches!(doing, Doing::Attack | Doing::Parry | Doing::Struck | Doing::Die);
    // Whoever passes the time does something once and waits
    let times = if fights || matches!(doing, Doing::Idle(_)) { 1.0 } else { (long / seconds).round().max(1.0) };
    let most = match doing {
        _ if fights => 4.0,
        // (the longest of these go on for twice as long as a house works)
        Doing::Craft => 2.0,
        _ => PACE[1],
    };
    (times, (times * seconds / long).clamp(PACE[0], most))
}

/// The moment of a movement that began `since` seconds ago and is done for `long`, in whole rounds; how
/// fast it is done, 0 if it is over; and how many times it was done before.
pub fn moment(motion: Motion, doing: Doing, since: f32, long: Option<f32>) -> (f32, f32, u32) {
    let clip = motion.seconds.max(0.01);
    let since = since.max(0.0);
    let Some(long) = long.filter(|l| *l > 0.0) else {
        let rounds = (since / clip).floor();
        return (since - rounds * clip, 1.0, rounds as u32);
    };
    let (times, pace) = rounds(clip, doing, long);
    let on = since * pace;
    if on >= times * clip {
        return (clip, 0.0, times as u32 - 1);
    }
    let rounds = (on / clip).floor();
    (on - rounds * clip, pace, rounds as u32)
}

impl Gaits {
    /// A new picture. Whoever isn't told of again until the next one is gone.
    pub fn begin(&mut self, time: f32) {
        let passed = time - self.time;
        std::mem::swap(&mut self.last, &mut self.now);
        self.now.clear();
        self.near.clear();
        self.ids.clear();
        (self.time, self.passed) = (time, passed);
        if !(0.0..GAP).contains(&passed) {
            self.last.clear();
            self.passed = 0.0;
        }
        for (i, one) in self.last.iter_mut().enumerate() {
            one.found = false;
            one.next = match one.id {
                Some(id) => self.ids.insert(id, i),
                None => self.near.insert((one.body.0, colour(one.body.1), one.told.map(|p| (p / CELL).floor() as i32)), i),
            };
        }
    }

    /// Who that was in the last picture.
    fn find(&mut self, body: usize, actor: &Actor) -> Option<Gait> {
        let i = if let Some(id) = actor.id {
            self.ids.get(&id).copied().filter(|i| self.last[*i].body.0 == body)?
        } else {
            let reach = (1.0 + JUMPS * self.passed).min(OTHER);
            let [from, to] = [-reach, reach].map(|by| actor.at.map(|p| ((p + by) / CELL).floor() as i32));
            let mut best = (reach, None);
            for (x, z) in (from[0]..=to[0]).flat_map(|x| (from[1]..=to[1]).map(move |z| (x, z))) {
                let mut next = self.near.get(&(body, colour(actor.owner), [x, z])).copied();
                while let Some(i) = next {
                    let one = &self.last[i];
                    let far = (one.told[0] - actor.at[0]).hypot(one.told[1] - actor.at[1]);
                    if !one.found && far < best.0 {
                        best = (far, Some(i));
                    }
                    next = one.next;
                }
            }
            best.1?
        };
        let one = &mut self.last[i];
        (!std::mem::replace(&mut one.found, true)).then_some(*one)
    }

    /// What somebody does in this picture. `motion`: how that body does something.
    pub fn step(&mut self, body: usize, actor: &Actor, motion: impl Fn(Doing) -> Motion) -> Gait {
        let (time, passed) = (self.time, self.passed);
        let was = self.find(body, actor);
        let mut gait = was.unwrap_or_else(|| {
            self.dice = self.dice.wrapping_add(1);
            let dice = actor.id.map_or(self.dice, |id| digest(id) as u32 >> 8);
            Gait {
                body: (body, actor.owner), id: actor.id, next: None, found: false, told: actor.at, at: actor.at, turn: actor.turn,
                walked: chance(dice), dice, doing: actor.doing, step: Step::default(), was: None, pace: 1.0, from: -1.0, moved: [0.0; 2],
                went: None,
            }
        });
        // How far he is from where he should be
        let came = [0, 1].map(|i| actor.at[i] - gait.told[i]);
        let mut off = [0, 1].map(|i| gait.at[i] - gait.told[i]);
        if came[0].hypot(came[1]) > JUMPS * passed + 0.02 {
            off = [0, 1].map(|i| off[i] - came[i]);
        }
        let far = off[0].hypot(off[1]);
        let left = if far > OTHER { 0.0 } else { (far - CATCHES * passed).max(0.0) };
        off = off.map(|o| if far > 0.0 { o * left / far } else { 0.0 });
        let at = [0, 1].map(|i| actor.at[i] + off[i]);
        gait.moved = [0, 1].map(|i| at[i] - gait.at[i]);
        (gait.told, gait.at) = (actor.at, at);
        if gait.moved[0].hypot(gait.moved[1]) > 0.1 * passed && passed > 0.0 {
            // (a picture or two without a move are no stop)
            let since = gait.went.filter(|([_, until], _)| time - until < 0.15).map_or(time - passed, |([since, _], _)| since);
            gait.went = Some(([since, time], gait.moved.map(|m| m / passed)));
        }

        // Whoever isn't there yet goes there first
        let coming = left > 0.05 && matches!(actor.who, Who::Person(..) | Who::Donkey) && !matches!(actor.doing, Doing::Float | Doing::Row);
        let mut doing = if coming { Doing::Walk } else { actor.doing };
        let turn = if coming && actor.doing != Doing::Walk { towards(off.map(|o| -o)) } else { actor.turn };
        let by = (turn - gait.turn + PI).rem_euclid(TAU) - PI;
        let most = TURNS * passed;
        gait.turn = if by.abs() <= most || was.is_none() { turn } else { gait.turn + most.copysign(by) };

        let mut does = motion(doing);
        let now = match doing {
            Doing::Walk => {
                let [x, z] = gait.moved;
                let round = if does.stride > 0.01 { x.hypot(z) / does.stride } else { passed / does.seconds.max(0.01) };
                gait.walked = (gait.walked + round.min(HURRY * passed / does.seconds.max(0.01))).fract();
                gait.pace = 1.0;
                gait.walked * does.seconds
            }
            // The game only says that it is dead: it falls if somebody saw it alive just now, or else lies there
            Doing::Die if actor.long.is_none() => {
                let now = match was {
                    Some(was) if was.doing == Doing::Die => was.step.time + passed,
                    Some(_) => 0.0,
                    None => does.seconds,
                };
                gait.pace = if now < does.seconds { 1.0 } else { 0.0 };
                now.min(does.seconds)
            }
            _ => {
                let round = doing.round();
                let (mut now, pace, times) = moment(does, doing, actor.since, actor.long.filter(|_| !round));
                if pace == 0.0 && matches!(doing, Doing::Idle(_)) {
                    (doing, does) = (Doing::Stand, motion(Doing::Stand));
                    now = actor.since;
                }
                if matches!(doing, Doing::Stand | Doing::Float | Doing::Row) {
                    // (not all of them breathe at once)
                    now = (time + chance(gait.dice) * does.seconds) % does.seconds.max(0.01);
                }
                gait.pace = if doing.round() { 1.0 } else { pace };
                if times > 0 && now < BLEND * pace {
                    // Once more from the beginning
                    gait.was = Some((Step { clip: does.clip, time: does.seconds }, time - now / pace));
                }
                now
            }
        };
        let step = Step { clip: does.clip, time: now };
        if was.is_some() && step.clip != gait.step.clip {
            gait.was = Some((gait.step, time - passed));
        }
        gait.from = if was.is_some() && step.clip == gait.step.clip && step.time >= gait.step.time { gait.step.time } else { -1.0 };
        (gait.doing, gait.step) = (doing, step);
        self.now.push(gait);
        gait
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terms::{Folk, Trade};

    const RED: [u8; 3] = [200, 0, 0];

    fn motion(doing: Doing) -> Motion {
        match doing {
            Doing::Walk => Motion { clip: 1, seconds: 1.0, stride: 2.0 },
            Doing::Chop => Motion { clip: 2, seconds: 3.0, stride: 0.0 },
            Doing::Idle(_) => Motion { clip: 3, seconds: 2.0, stride: 0.0 },
            _ => Motion { clip: 4, seconds: 1.5, stride: 0.0 },
        }
    }

    fn carrier(at: [f32; 2]) -> Actor {
        Actor::new(Who::Person(Folk::Roman, Trade::Carrier), at, 0.0, RED)
    }

    #[test]
    fn what_is_shot_falls_and_stays_there() {
        let mut gaits = Gaits::default();
        let mut picture = |time: f32, doing| {
            gaits.begin(time);
            gaits.step(0, &carrier([3.0, 3.0]).doing(doing, 0.0, None), motion).step.time
        };
        picture(1.0, Doing::Stand);
        let times: Vec<f32> = (1..=30).map(|i| picture(1.0 + i as f32 * 0.1, Doing::Die)).collect();
        assert!(times[0] < 0.11 && times[..14].is_sorted_by(|a, b| a < b), "{times:?}");
        assert!(times[17..].iter().all(|t| *t == 1.5), "{times:?}");
        // Nobody saw this one fall
        gaits.begin(100.0);
        assert_eq!(gaits.step(0, &carrier([3.0, 3.0]).doing(Doing::Die, 0.0, None), motion).step.time, 1.5);
    }

    #[test]
    fn everybody_stays_who_he_is() {
        let mut gaits = Gaits::default();
        let mut dice = [0; 3];
        for picture in 0..60 {
            let time = picture as f32 / 30.0;
            gaits.begin(time);
            // Two walk towards each other and past each other, one stands
            let x = time * 6.0;
            let all = [[x, 0.0], [12.0 - x, 0.7], [6.0, 3.0]];
            let order = if picture % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] };
            for i in order {
                let doing = if i < 2 { Doing::Walk } else { Doing::Stand };
                let gait = gaits.step(0, &carrier(all[i]).doing(doing, 0.0, None), motion);
                assert_eq!(gait.at, all[i]);
                if picture == 0 {
                    dice[i] = gait.dice;
                }
                assert_eq!(gait.dice, dice[i], "{i} in picture {picture}");
            }
        }
        // Another colour is somebody else, and so is whoever comes after a while
        gaits.begin(2.01);
        assert!(gaits.find(0, &Actor { owner: [0, 0, 200], ..carrier([6.0, 3.0]) }).is_none());
        gaits.begin(9.0);
        assert!(gaits.find(0, &carrier([6.0, 3.0])).is_none());
    }

    #[test]
    fn feet_go_as_far_as_the_ground() {
        let mut gaits = Gaits::default();
        let mut rounds = 0.0;
        let mut last = None;
        for picture in 0..=100 {
            let time = picture as f32 / 50.0;
            gaits.begin(time);
            let gait = gaits.step(0, &carrier([time * 2.5, 0.0]).doing(Doing::Walk, 0.0, None), motion);
            if let Some(last) = last.replace(gait.step.time) {
                rounds += (gait.step.time - last as f32).rem_euclid(1.0);
            }
        }
        assert!((rounds - 2.5).abs() < 0.01, "{rounds} rounds of 2 units for 5");
    }

    #[test]
    fn who_begins_to_work_walks_there_first() {
        let mut gaits = Gaits::default();
        gaits.begin(0.0);
        gaits.step(0, &carrier([0.0; 2]).doing(Doing::Walk, 0.0, None), motion);
        let tree = Actor { turn: PI / 2.0, ..carrier([1.0, 0.0]) };
        let (mut there, mut last) = (None, 0.0);
        for picture in 1..60 {
            let time = picture as f32 / 50.0;
            gaits.begin(time);
            let gait = gaits.step(0, &tree.doing(Doing::Chop, time, Some(12.0)), motion);
            assert!(gait.at[0] >= last && gait.at[0] - last < CATCHES / 50.0 + 0.001, "no jump");
            last = gait.at[0];
            if gait.doing == Doing::Chop {
                there.get_or_insert(time);
                if there == Some(time) {
                    assert_eq!(gait.before(time).unwrap().0.clip, 1, "it comes from walking");
                }
            } else {
                assert!(there.is_none() && gait.doing == Doing::Walk);
            }
        }
        assert!((there.unwrap() - 1.0 / CATCHES).abs() < 0.04, "{there:?}");
        assert_eq!(last, 1.0);
    }

    #[test]
    fn work_fills_its_time_with_whole_rounds() {
        let chop = |since| moment(motion(Doing::Chop), Doing::Chop, since, Some(11.0));
        // 3 seconds each: four times, a little faster
        let pace = 12.0 / 11.0;
        assert!((chop(0.0).1 - pace).abs() < 1e-4);
        let (now, _, times) = chop(11.0 / 4.0 + 0.5);
        assert!((now - 0.5 * pace).abs() < 1e-3 && times == 1, "{now} {times}");
        assert_eq!(chop(11.5), (3.0, 0.0, 3));
        // Nobody passes the time in the same way twice
        let mut gaits = Gaits::default();
        gaits.begin(0.0);
        let bored = |since| carrier([0.0; 2]).doing(Doing::Idle(3), since, Some(9.0));
        assert_eq!(gaits.step(0, &bored(1.0), motion).step.clip, 3);
        gaits.begin(0.5);
        assert_eq!(gaits.step(0, &bored(5.0), motion).step.clip, 4);
    }

    #[test]
    fn nobody_spins_around() {
        let between = |a: f32, b: f32| ((a - b + PI).rem_euclid(TAU) - PI).abs();
        let mut gaits = Gaits::default();
        gaits.begin(0.0);
        gaits.step(0, &Actor { turn: 3.0, ..carrier([0.0; 2]) }, motion);
        let mut last = 3.0;
        for picture in 1..30 {
            gaits.begin(picture as f32 / 60.0);
            let turn = gaits.step(0, &Actor { turn: -3.0, ..carrier([0.0; 2]) }, motion).turn;
            assert!(between(turn, last) <= TURNS / 60.0 + 1e-3, "{last} to {turn}");
            last = turn;
        }
        assert!(between(last, -3.0) < 1e-3);
    }
}

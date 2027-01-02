// SPDX-License-Identifier: GPL-3.0-or-later

//! A world in motion. For every picture somebody tells the stage who is where and does what, and what stands
//! where, in the words of [`crate::terms`]; it doesn't matter which game that comes from. The stage knows how
//! all of that looks, and remembers from picture to picture what it takes to get from one thing to the next:
//! doors that swing, smoke that lives on, people who turn around.
//!
//! All times are seconds of the game. When it stands still, so does everything here.

use std::f32::consts::{FRAC_PI_2, TAU};

use wusel_gpu::gpu::Gpu;
use wusel_gpu3d::crowd::Crowd;
use wusel_gpu3d::moving::Cut;
use wusel_gpu3d::{Cloud, Mover, Moving, Place, Smoke, Step, Suns, View};
use wusel_land::{Shape, chance};

use crate::Ground;
use crate::air::Air;
use crate::cast::{Cast, Room, Works, beside};
use crate::gait::{Actor, Gaits, Table, digest, moment, rounds};
use crate::set::On;
use crate::stock::{Put, Stock};
use crate::terms::{Doing, Puff, Ware, Who};

/// Seconds after which nothing is left of any cloud.
const GONE: f32 = 40.0;
/// How much of its height a house that falls in loses: the square of that part of the seconds.
pub(crate) const SINKS: f32 = 0.35;
/// Seconds a tree takes to fall, if it has the time.
const FALLS: f32 = 2.4;
/// Seconds a ship takes to go up and down once.
const WAVES: f32 = 4.0;

/// How far a house is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    /// Being built: how much of the frame around it and of itself is there, from 0 to 1
    Rising { frame: f32, walls: f32 },
    Done,
    /// Falling in, for so many seconds
    Sinking(f32),
}

/// A house, and what a game says of it.
#[derive(Clone, Copy, Debug)]
pub struct Building {
    /// Always the same for the same house
    pub spot: u64,
    /// Number in [`Stock::homes`]
    pub home: usize,
    pub place: Place,
    pub owner: [u8; 3],
    pub state: State,
    /// Is the door open?
    pub open: bool,
    /// Seconds since it began to work, and how long that takes
    pub work: Option<(f32, f32)>,
    /// Who goes about there while it works
    pub worker: Option<Who>,
    /// How well it does, from 0 to 1
    pub lively: f32,
    /// How many soldiers are in there, and how near a strange country is (2 next to it)
    pub soldiers: Option<(u8, Option<u8>)>,
    /// What it wants to tell
    pub tells: Option<Puff>,
    /// The player has stopped its work: a board says so
    pub stopped: bool,
    /// What lies in front of it, and how much
    pub goods: [Option<(Ware, u8)>; 4],
}

impl Building {
    pub fn new(spot: u64, home: usize, place: Place, owner: [u8; 3]) -> Building {
        Building {
            spot, home, place, owner, state: State::Done, open: false, work: None, worker: None, lively: 0.0, soldiers: None, tells: None, stopped: false, goods: [None; 4],
        }
    }
}

/// Work that began at a time and takes so long.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Work {
    began: f32,
    long: f32,
}

/// What was with a house in the last picture.
#[derive(Clone, Copy, Debug, Default)]
struct Kept {
    stamp: u32,
    open: bool,
    /// When its door began to swing
    swung: Option<f32>,
    work: Option<Work>,
    /// What it did before, and when it stopped
    last: Option<(Work, f32)>,
    sinks: bool,
}

/// A cloud with a source that goes on for as long as somebody says so.
#[derive(Clone, Copy, Debug)]
struct Lasting {
    stamp: u32,
    born: f32,
    ended: Option<f32>,
    cloud: Cloud,
}

struct Spot {
    stamp: u32,
    key: u64,
    puts: Vec<Put>,
}

pub struct Stage {
    pub stock: Stock,
    pub cast: Cast,
    pub air: Option<Air>,
    /// For whom it is told, if that is known, and how large somebody has to be to be seen, for each unit they are away
    pub eye: Option<(View, f32)>,
    gaits: Gaits,
    /// Counts the pictures
    stamp: u32,
    movers: Vec<Mover>,
    clouds: Vec<Cloud>,
    /// Those that nobody has to care for any longer, and when they began
    adrift: Vec<(f32, Cloud)>,
    lasting: Table<u64, Lasting>,
    houses: Table<u64, Kept>,
    spots: Table<u64, Spot>,
    /// What stood there, and what does now
    changes: Vec<[Vec<Put>; 2]>,
}

/// How far a ship leans over to its own east and south, and how much higher it is, at a time.
fn waves(time: f32, sails: bool) -> ([f32; 2], f32) {
    let phase = time / WAVES * TAU;
    let [(f1, a1), (f2, a2)] = if sails { [(2.5, 0.04), (1.7, 0.08)] } else { [(0.66, 0.01), (0.4, 0.02)] };
    ([-((f2 * phase + 0.4).sin() + 1.0) * a2, ((f1 * phase + 0.2).sin() + 1.0) * a1], (phase.sin() + 1.0) * 0.06)
}

/// How far a tree has fallen over, as an angle: slowly at first.
pub fn falls(since: f32, long: f32) -> f32 {
    // (a tenth of a second each, in each of which it falls a fifth faster than before)
    let steps = since * 10.0 * (FALLS / long.max(0.1)).max(1.0);
    (0.004_363_3 * (1.2f32.powf(steps.min(30.0)) - 1.0) / 0.2).min(FRAC_PI_2 * 0.97)
}

/// The moment of a door or of machines.
fn step(works: &Works, which: usize, since: f32) -> Step {
    match works.motions.get(which).or(works.motions.last()) {
        Some(motion) => Step { clip: motion.clip, time: since.clamp(0.0, motion.seconds) },
        None => Step { clip: works.still, time: 0.0 },
    }
}

/// Smoke, fire and dust of a house that works, or did until it `stopped`.
fn bursts(clouds: &mut Vec<Cloud>, room: &Room, house: (u64, &Place), seconds: f32, work: Work, stopped: Option<f32>, time: f32) {
    let (times, pace) = rounds(seconds, Doing::Craft, work.long);
    let over = stopped.unwrap_or(f32::MAX).min(work.began + work.long);
    let now = ((time - work.began) * pace / seconds).floor().clamp(0.0, times - 1.0);
    // (what it did the last time may still be in the air)
    for round in [now, now - 1.0].into_iter().filter(|r| *r >= 0.0) {
        let from = work.began + round * seconds / pace;
        for (i, (effect, at, [begins, ends])) in room.bursts.iter().enumerate() {
            let (begins, ends) = (from + begins / pace, (from + ends / pace).min(over));
            if begins >= ends || time <= begins {
                continue;
            }
            let dice = digest((house.0, work.began.to_bits(), round as u32, i)) as u32;
            let cloud = Cloud::new(*effect, house.1.on(*at), time - begins, dice);
            clouds.push(Cloud { ended: Some(ends - begins), turn: house.1.turn, size: house.1.size, ..cloud });
        }
    }
}

impl Stage {
    pub fn new(stock: Stock, cast: Cast, air: Option<Air>) -> Stage {
        Stage {
            stock, cast, air, eye: None, gaits: Gaits::default(), stamp: 0, movers: Vec::new(), clouds: Vec::new(), adrift: Vec::new(), lasting: Table::default(),
            houses: Table::default(), spots: Table::default(), changes: Vec::new(),
        }
    }

    /// The time of the picture that is being told of.
    pub fn time(&self) -> f32 {
        self.gaits.time
    }

    /// From here on everything is told anew.
    pub fn begin(&mut self, time: f32) {
        self.gaits.begin(time);
        self.stamp = self.stamp.wrapping_add(1);
        self.movers.clear();
        self.clouds.clear();
        if self.gaits.passed <= 0.0 && self.lasting.values().any(|l| l.born > time) {
            // (back to an earlier time)
            self.lasting.clear();
            self.adrift.clear();
            self.houses.clear();
        }
    }

    /// Somebody, an animal, a ship: whoever isn't told of any more is gone.
    pub fn person(&mut self, actor: &Actor, ground: Ground) {
        let Some(body) = self.cast.body(actor.who) else { return };
        if self.too_small(self.cast.somebody(body).figure, actor, ground) {
            return;
        }
        let gait = self.gaits.step(body, actor, |doing| self.cast.act(body, doing, actor.holds).motion);
        let time = self.gaits.time;
        let act = self.cast.act(body, gait.doing, actor.holds);
        let [x, z] = gait.at;
        let place = Place::new([x, ground.height(x, z) + actor.up, z], gait.turn, actor.size).owned(actor.owner);
        let somebody = self.cast.somebody(body);
        let mut mover = Mover::new(somebody.figure, place, gait.step);
        mover.before = gait.before(time);
        mover.suit = somebody.suits.start + gait.dice as usize % somebody.suits.len().max(1);
        // (it is out of the hand when the hand is down)
        let half = gait.step.time > 0.5 * act.motion.seconds;
        mover.holds = self.cast.holds(body, gait.doing, actor.holds, actor.tool).filter(|_| gait.doing != Doing::PutDown || !half);
        if gait.doing == Doing::Pickup && !half {
            mover.holds = None;
        }
        for (at, puff) in act.puffs.iter().filter(|(at, _)| *at > gait.from && *at <= gait.step.time) {
            let born = time - (gait.step.time - at) / gait.pace.max(0.1);
            self.adrift.push((born, Cloud { turn: place.turn, ..Cloud::new(*puff, place.at, 0.0, digest((gait.dice, born.to_bits())) as u32) }));
        }

        let (ship, boat) = (matches!(actor.who, Who::Ship(_)), matches!(gait.doing, Doing::Float | Doing::Row));
        if ship || boat {
            let sails = gait.went.is_some_and(|([_, until], _)| time - until < 0.3);
            let (lean, up) = waves(time + chance(gait.dice) * WAVES * 5.0, sails);
            mover.lean = lean;
            mover.place.at[1] += if ship { up } else { up * 0.5 };
            let with = |figure| Mover { figure, holds: None, before: None, suit: 0, step: Step::default(), ..mover };
            if boat {
                // Who rows sits in it, what they bring lies before them
                let boat = self.cast.body(Who::Boat).map(|b| self.cast.somebody(b).figure);
                let load = actor.holds.and_then(|ware| self.cast.load(On::Boat, ware));
                self.movers.extend(boat.into_iter().chain(load).map(with));
                mover.holds = None;
            } else {
                let load = actor.holds.and_then(|ware| self.cast.load(On::Deck, ware));
                self.movers.extend(load.map(with));
            }
            let wake = if ship { Puff::ShipWake } else { Puff::BoatWake };
            if let (true, Some((_, [vx, vz])), Some(effect)) = (sails, gait.went, self.puff(wake)) {
                let cloud = Cloud { turn: place.turn, way: [vx, 0.0, vz], ..Cloud::new(effect, place.at, 0.0, gait.dice) };
                self.blows(digest((effect, gait.dice)), cloud);
            }
        }
        self.movers.push(mover);
    }

    /// Would nobody see them in this picture? In a large settlement that is most of those who are there, seen from
    /// far away.
    fn too_small(&self, figure: usize, actor: &Actor, ground: Ground) -> bool {
        let Some((view, least)) = &self.eye else { return false };
        let ([x, _, z, _], [px, pz]) = (view.eye, actor.at);
        // (where the map goes round, the closest of all the places they are at)
        let [dx, dz] = ground.0.shape.way([x, z], [px, pz]);
        let there = [x + dx, ground.about(px, pz) + actor.up, z + dz];
        self.cast.moving.radius(figure) * actor.size < least * view.distance(there, 0.0)
    }

    fn puff(&self, puff: Puff) -> Option<usize> {
        self.air.as_ref()?.puff(puff)
    }

    /// Something in the air whose source is still there: it has to be told every time, always with the same key.
    /// Its age counts when it is told for the first time.
    pub fn blows(&mut self, key: u64, cloud: Cloud) {
        let (time, stamp) = (self.gaits.time, self.stamp);
        let new = Lasting { stamp, born: time - cloud.age, ended: None, cloud };
        match self.lasting.get_mut(&key) {
            Some(old) if old.ended.is_none() => *old = Lasting { born: old.born, ..new },
            // What is left of the last one goes on by itself
            Some(old) => {
                let old = std::mem::replace(old, new);
                self.adrift.push((old.born, Cloud { ended: old.ended.map(|e| e - old.born), ..old.cloud }));
            }
            None => drop(self.lasting.insert(key, new)),
        }
    }

    /// Something in the air that comes once, `since` seconds ago; it isn't told again.
    pub fn blew(&mut self, puff: Puff, at: [f32; 3], since: f32, dice: u32) {
        if let Some(effect) = self.puff(puff) {
            self.adrift.push((self.gaits.time - since, Cloud::new(effect, at, 0.0, dice)));
        }
    }

    pub fn house(&mut self, building: &Building) {
        let Building { spot, home, place, owner, state, .. } = *building;
        let (time, stamp) = (self.gaits.time, self.stamp);
        let new = !self.houses.contains_key(&spot);
        let mut kept = self.houses.get(&spot).copied().unwrap_or(Kept { open: building.open, ..Kept::default() });
        kept.stamp = stamp;
        let ends = self.stock.homes[home].home.ends;
        let high = (ends[1][1] - ends[0][1].min(0.0)) * place.size;

        let whole = |cut| Mover { cut, ..Mover::new(self.cast.rooms[home].whole, place, Step::default()) };
        let mut sunk = place;
        match state {
            State::Rising { frame, walls } => {
                let site = self.cast.rooms[home].site.as_ref();
                self.movers.extend(site.filter(|_| frame > 0.0).map(|site| {
                    let (clip, time) = site.at(frame);
                    Mover::new(site.figure, place, Step { clip, time })
                }));
                // (what has no frame rises all the time)
                let walls = if site.is_some() { walls } else { (frame + walls) / 2.0 };
                if walls > 0.0 {
                    let top = place.at[1] + (high - 0.1) * walls / 0.9;
                    self.movers.push(whole((walls < 0.9).then_some(Cut::Above(top))));
                }
            }
            State::Done => {}
            State::Sinking(since) => {
                let by = (SINKS * since).min(1.0);
                sunk.at[1] -= high * by * by;
                if !std::mem::replace(&mut kept.sinks, true) {
                    self.blew(Puff::Collapse, place.at, since, spot as u32);
                }
            }
        }
        let there = state == State::Done || matches!(state, State::Sinking(since) if since * SINKS < 1.0);

        // A door that was swinging swings back from there
        if kept.open != building.open && !new {
            let door = self.cast.rooms[home].door.as_ref().filter(|d| !d.motions.is_empty());
            let left = door.map_or(0.0, |door| {
                let long = |open: bool| door.motions[usize::from(!open).min(door.motions.len() - 1)].seconds;
                let swung = kept.swung.map_or(1.0, |from| ((time - from) / long(kept.open).max(0.01)).min(1.0));
                (1.0 - swung) * long(building.open)
            });
            (kept.open, kept.swung) = (building.open, Some(time - left));
        }
        // The same work goes on, or something new has begun
        let work = building.work.filter(|(_, long)| *long > 0.0).map(|(since, long)| Work { began: time - since, long });
        let same = |a: Work, b: Work| (a.began - b.began).abs() < 0.3 && (a.long - b.long).abs() < 0.1;
        match (kept.work, work) {
            (Some(old), Some(new)) if same(old, new) => {}
            (old, new) => {
                kept.last = old.map(|old| (old, time.min(old.began + old.long))).or(kept.last);
                kept.work = new;
            }
        }

        if there {
            let room = &self.cast.rooms[home];
            let worker = building.worker.and_then(|who| Some((self.cast.body(who)?, who)));
            let craft = worker.map(|(body, _)| self.cast.act(body, Doing::Craft, None));
            let still = worker.map_or(0, |(body, _)| self.cast.act(body, Doing::Stand, None).motion.clip);
            let craft = craft.filter(|c| c.motion.clip != still && c.motion.clip != 0);
            let machines = room.work.as_ref().and_then(|w| w.motions.first());
            let seconds = machines.or(craft.map(|c| &c.motion)).map(|m| m.seconds).filter(|s| *s > 0.0);
            if let Some(door) = &room.door {
                let step = match kept.swung {
                    Some(from) => step(door, usize::from(!kept.open), time - from),
                    None if kept.open => step(door, 0, f32::MAX),
                    None => Step { clip: door.still, time: 0.0 },
                };
                self.movers.push(Mover::new(door.figure, sunk, step));
            }
            if let Some(works) = &room.work {
                let now = kept.work.zip(machines).map(|(work, motion)| moment(*motion, Doing::Craft, time - work.began, Some(work.long)).0);
                self.movers.push(Mover::new(works.figure, sunk, now.map_or(Step { clip: works.still, time: 0.0 }, |now| step(works, 0, now))));
            }
            if let (Some(work), Some(craft), Some((body, _))) = (kept.work, craft, worker) {
                let (now, pace, _) = moment(craft.motion, Doing::Craft, time - work.began, Some(work.long));
                if pace > 0.0 {
                    let somebody = self.cast.somebody(body);
                    let mut mover = Mover::new(somebody.figure, place.owned(owner), Step { clip: craft.motion.clip, time: now });
                    mover.suit = somebody.suits.start + digest(spot) as usize % somebody.suits.len().max(1);
                    mover.holds = craft.holds;
                    self.movers.push(mover);
                }
            }
            if let Some(seconds) = seconds {
                for (work, stopped) in kept.last.map(|(w, e)| (w, Some(e))).into_iter().chain(kept.work.map(|w| (w, None))) {
                    bursts(&mut self.clouds, room, (spot, &sunk), seconds, work, stopped, time);
                }
            }
            if let Some((figure, motion, stands)) = &room.yard {
                let many = (building.lively * stands.len() as f32).round() as usize;
                // (not all of them breathe at once)
                let late = |i: usize| chance(digest((spot, i)) as u32) * motion.seconds;
                let animal = |(i, stand): (usize, &([f32; 3], f32))| Mover::new(*figure, beside(&place, *stand), Step { clip: motion.clip, time: time + late(i) });
                self.movers.extend(stands.iter().enumerate().take(many).map(animal));
            }
        }
        if matches!(state, State::Sinking(_)) && there {
            self.movers.push(Mover::new(self.cast.rooms[home].walls, sunk, Step::default()));
        }
        if state == State::Done
            && let Some(effect) = building.tells.and_then(|t| self.puff(t))
        {
            let middle = place.on([0, 1, 2].map(|i| (ends[0][i] + ends[1][i]) / 2.0));
            self.blows(digest((spot, effect)), Cloud::new(effect, middle, 0.0, spot as u32));
        }
        self.houses.insert(spot, kept);

        // What doesn't move
        let done = state == State::Done;
        let height = place.at.map(f32::to_bits);
        let owned = building.soldiers.is_some() || !self.stock.homes[home].home.flags.is_empty();
        let key = digest((done, home, height, building.soldiers, owned.then_some(owner), building.stopped, building.goods));
        let goods = building.goods;
        self.stand(spot, key, |stock, puts| {
            if done {
                puts.push((stock.homes[home].kind, place));
                puts.extend(stock.flies(home, &place, owner));
                if let Some((many, near)) = building.soldiers {
                    puts.extend(stock.soldiers(&place, ends, many.into(), near.map(usize::from), owner));
                }
                puts.extend(stock.stopped(home, &place).filter(|_| building.stopped));
            }
            // In front of it, on the other side of the door
            let door = stock.homes[home].home.entry[0];
            let side = if door > (ends[0][0] + ends[1][0]) / 2.0 { 0.25 } else { 0.75 };
            let from = place.on([ends[0][0] + side * (ends[1][0] - ends[0][0]), 0.0, ends[1][2] + 1.0 / place.size]);
            for (heap, (ware, many)) in goods.iter().enumerate().filter_map(|(i, good)| Some((i, (*good)?))) {
                puts.extend((0..usize::from(many)).filter_map(|i| stock.ware(ware, (i, heap), [from[0], from[2]], |_, _| from[1])));
            }
        });
    }

    /// Something that grows and falls over: which kind in the crowd it is, and how far it leans to its own east
    /// and south.
    pub fn leans(&mut self, (kind, place): Put, lean: [f32; 2]) {
        self.movers.extend(self.cast.grown(kind).map(|figure| Mover { lean, ..Mover::new(figure, place, Step::default()) }));
    }

    /// The same for something that is not all there yet: only what is lower than `top` in the world.
    pub fn rises(&mut self, (kind, place): Put, top: f32) {
        let cut = Some(Cut::Above(top));
        self.movers.extend(self.cast.grown(kind).map(|figure| Mover { cut, ..Mover::new(figure, place, Step::default()) }));
    }

    /// A ship that is being built, from 0 to 1.
    pub fn dock(&mut self, who: Who, place: Place, done: f32) {
        let Who::Ship(folk) = who else { return };
        // (it takes four boards to make its frame, and eight more for the rest)
        let [frame, hull] = [done * 3.0, done * 1.5 - 0.5].map(|part| part.clamp(0.0, 1.0));
        let site = self.cast.ship_site(folk);
        self.movers.extend(site.map(|site| {
            let (clip, time) = site.at(frame);
            Mover::new(site.figure, place, Step { clip, time })
        }));
        // (what has no frame grows all the time)
        let hull = if site.is_some() { hull } else { done };
        if let (true, Some(body)) = (hull > 0.0, self.cast.body(who)) {
            let ship = self.cast.somebody(body);
            let cut = (hull < 1.0).then_some(Cut::Above(place.at[1] + ship.top * place.size * hull));
            let clip = self.cast.act(body, Doing::Stand, None).motion.clip;
            self.movers.push(Mover { cut, ..Mover::new(ship.figure, place, Step { clip, time: 0.0 }) });
        }
    }

    /// Whatever else moves.
    pub fn moves(&mut self, mover: Mover) {
        self.movers.push(mover);
    }

    /// What stands at a spot. It has to be told every time, or it is gone; `puts` is only asked when the `key` is
    /// another one than the last time.
    pub fn stand(&mut self, spot: u64, key: u64, puts: impl FnOnce(&Stock, &mut Vec<Put>)) {
        let there = self.spots.entry(spot).or_insert_with(|| Spot { stamp: 0, key: !key, puts: Vec::new() });
        there.stamp = self.stamp;
        if there.key != key {
            there.key = key;
            let mut new = Vec::new();
            puts(&self.stock, &mut new);
            if new != there.puts {
                self.changes.push([std::mem::replace(&mut there.puts, new.clone()), new]);
            }
        }
    }

    /// Something that somebody else keeps in mind stands there now instead of something else.
    pub fn instead(&mut self, old: Vec<Put>, new: Vec<Put>) {
        self.changes.push([old, new]);
    }

    /// All has been told. What stands somewhere goes to the crowd.
    pub fn end(&mut self, crowd: &mut Crowd) {
        let (stamp, time) = (self.stamp, self.gaits.time);
        self.houses.retain(|_, kept| kept.stamp == stamp);
        let changes = &mut self.changes;
        self.spots.retain(|_, spot| {
            let there = spot.stamp == stamp;
            if !there && !spot.puts.is_empty() {
                changes.push([std::mem::take(&mut spot.puts), Vec::new()]);
            }
            there
        });
        for [old, new] in changes.drain(..) {
            crowd.instead(&old, &new);
        }
        let clouds = &mut self.clouds;
        // Whatever has come out of something that moved stays where it was
        let left = |born: f32, cloud: Cloud| {
            let age = time - born;
            let on = cloud.ended.map_or(0.0, |ended| (age - ended).max(0.0));
            Cloud { age, at: [0, 1, 2].map(|i| cloud.at[i] + cloud.way[i] * on), ..cloud }
        };
        self.lasting.retain(|_, lasting| {
            if lasting.stamp != stamp {
                lasting.ended.get_or_insert(time);
            }
            clouds.push(left(lasting.born, Cloud { ended: lasting.ended.map(|e| e - lasting.born), ..lasting.cloud }));
            lasting.ended.is_none_or(|ended| time - ended < GONE)
        });
        self.adrift.retain(|(born, cloud)| {
            clouds.push(left(*born, *cloud));
            time - born - cloud.ended.unwrap_or(0.0) < GONE
        });
    }

    /// Finds out what of it is in a picture, `high` pixels high, at most `far` away.
    pub fn look(&mut self, gpu: &Gpu, (shape, view, suns): (&Shape, &View, &Suns), far: f32, high: f32) {
        self.cast.moving.look(gpu, &self.movers, (shape, view, suns), far, high);
        if let Some(air) = &mut self.air {
            air.smoke.look(gpu, &self.clouds, (shape, view), far, high);
        }
    }

    /// Everything that moves, as it was told last.
    pub fn movers(&self) -> &[Mover] {
        &self.movers
    }

    /// And what is in the air.
    pub fn clouds(&self) -> &[Cloud] {
        &self.clouds
    }

    pub fn moving(&self) -> &Moving {
        &self.cast.moving
    }

    pub fn smoke(&self) -> Option<&Smoke> {
        Some(&self.air.as_ref()?.smoke)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trees_fall_faster_and_faster() {
        assert_eq!(falls(0.0, 3.0), 0.0);
        assert!(falls(1.0, 3.0) < 0.2);
        assert!(falls(2.0, 3.0) > 0.5);
        assert_eq!(falls(FALLS, 3.0), FRAC_PI_2 * 0.97);
        // In less time, too
        assert_eq!(falls(1.0, 1.0), FRAC_PI_2 * 0.97);
    }

    #[test]
    fn ships_only_lean_a_little() {
        for i in 0..200 {
            let (lean, up) = waves(i as f32 * 0.21, i % 2 == 0);
            assert!(lean.iter().all(|l| l.abs() < 0.2) && (0.0..0.13).contains(&up));
        }
    }
}

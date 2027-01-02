// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers with their goods, donkeys, boats and ships.
//!
//! Settlers II and IV number the six directions of their pictures alike: east
//! first, then clockwise.
//!
//! **Steps.** A settler of Settlers IV gets 32 picture pixels ahead in one
//! walking cycle, 16 land pixels here. On a flat way of 56 land pixels it
//! would need 3.5 cycles for its feet not to slide; Settlers II has two. We
//! play [`CYCLES`] times as many as Settlers II, so three: the feet slide a
//! sixth, the legs do not whirl, and a whole number keeps the gait unbroken
//! from node to node.

use super::figure::{Figure, Strip};
use super::files::{Frames, set};
use super::goods::Ware;
use super::pictures::{self, Paint, Picture};
use super::place::{Place, SCALE};
use super::play::walk_frame;
use super::{S4Look, number, on_node, put};
use crate::equals::{Equal, Tribe, good_s4, job_s4, load};
use crate::look::*;
use wusel_drawings::people::{self, Move};
use wusel_formats::defines::{self, SETTLER_JOB_PARTS_ANIMATIONS as ANIMATIONS};
use wusel_formats_s2::content::{Good, Job};

const CYCLES: f32 = 1.5;

/// What somebody does in one picture.
struct Act {
    frames: Frames,
    frame: u32,
    /// Land pixels from the settler's point.
    at: [f32; 2],
}

impl S4Look {
    /// What somebody has with him.
    fn burden(&self, what: &SettlerInfo, tribe: Tribe) -> Option<Ware> {
        what.carrying.and_then(|good| self.ware(good, tribe)).or_else(|| self.foreign_ware(what.load?))
    }

    fn animation(&self, tribe: Tribe, name: &str, direction: u32) -> Option<Frames> {
        let job = number(ANIMATIONS, name)?;
        let set = self.files().set(set::SETTLERS + tribe as u8)?;
        // Some actions exist only in one or a few directions: take the nearest.
        [0, 1, 5, 2, 4, 3].iter().find_map(|turn| set.frames(job, (direction + turn) % 6))
    }

    fn strip(&self, tribe: Tribe, name: &str, direction: u32) -> Option<Strip> {
        let frames = self.animation(tribe, name, direction)?;
        let first = Picture::new(set::SETTLERS + tribe as u8, frames.first);
        Some(Strip { first, count: frames.count })
    }

    pub(super) fn draw_settler(
        &self,
        what: &SettlerInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let tribe = self.tribe(what.nation);
        let direction = what.direction as u32;
        let job = match what.person {
            Person::Worker(job) => job,
            Person::Carrier { .. } => Job::Helper,
            Person::Donkey => return self.donkey(what, tribe, out),
            Person::Boat => return self.boat(what, tribe, at, out),
        };
        // The Dark Tribe borrows workers from the Romans.
        let (who, tribe) = match job_s4(job, tribe) {
            Equal::None(_) => (job_s4(job, Tribe::Roman), Tribe::Roman),
            theirs => (theirs, tribe),
        };
        if let Some(job) = who.figure() {
            own_figure(Figure::of(job, tribe)?, what, out)?;
            if let Some(ware) = what.load.and_then(|w| self.foreign_ware(w)) {
                self.hold(ware, direction, out.list.len() - 1, out);
            }
            return Some(());
        }
        // The beginning of the job's animations, like "WC".
        let name = who.thing()?.strip_suffix("_WALK")?;
        let act = match what.pose {
            Pose::Stand | Pose::Walk { .. } => {
                let cycle = if let Pose::Walk { cycle } = what.pose { Some(cycle) } else { None };
                return self.walk(name, tribe, what, cycle, out);
            }
            Pose::Idle { number, progress } => {
                // Reads, yawns, stretches; else stands.
                let all = ["C_IDLE1", "C_IDLE2", "C_IDLE3", "C_STRIKE1", "C_STRIKE2"];
                let frames = (0..5)
                    .find_map(|n| self.animation(tribe, all[((number + n) % 5) as usize], direction))?;
                Act { frames, frame: progress.step(frames.count), at: [0.0; 2] }
            }
            Pose::Work(work, progress) => self.work(name, tribe, work, progress, direction)?,
            Pose::Fight { left, act, progress } => {
                let strip = |what| self.strip(tribe, &format!("{name}_{what}"), facing(left));
                fight(strip("WALK")?, strip("FIGHT")?, left, act, progress, out);
                return Some(());
            }
        };
        let place = Place { origin: act.at, ..on_node() };
        let frame = act.frames.first + act.frame.min(act.frames.count - 1);
        put(out, &place, Picture::new(set::SETTLERS + tribe as u8, frame), [0.0; 2]);
        Some(())
    }

    fn walk(
        &self,
        name: &str,
        tribe: Tribe,
        what: &SettlerInfo,
        cycle: Option<f32>,
        out: &mut Parts,
    ) -> Option<()> {
        let (carrying, direction) = (what.carrying, what.direction as u32);
        // With the good, if this settler has such pictures.
        let loaded = carrying.and_then(|good| {
            let good = good_s4(good, tribe).thing()?.strip_prefix("GOOD_")?;
            // Smiths carry steel, foresters trees.
            let good = match (name, good) {
                ("S", "IRONBAR") => "STEEL",
                ("W", "WATER") => "FULL_WATER",
                _ => good,
            };
            let job = number(ANIMATIONS, &format!("{name}_WALK_{good}"))?;
            self.files().set(set::SETTLERS + tribe as u8)?.frames(job, direction)
        });
        let bucket = carrying == Some(Good::WaterEmpty);
        let paint = if loaded.is_some() && bucket { Paint::EmptyBucket } else { Paint::None };
        let frames = match loaded {
            Some(f) => f,
            None => self.animation(tribe, &format!("{name}_WALK"), direction)?,
        };
        let frame = cycle.map_or(0, |c| walk_frame(c * CYCLES, frames.count));
        let body = Picture::new(set::SETTLERS + tribe as u8, frames.first + frame).paint(paint);
        put(out, &on_node(), body, [0.0; 2]);
        // Otherwise the good is laid into its hands.
        if let Some(ware) = loaded.is_none().then(|| self.burden(what, tribe)).flatten() {
            self.hold(ware, direction, out.list.len() - 1, out);
        }
        Some(())
    }

    /// Lays a ware into the hands of who was just drawn: behind the `body` (its place in the list) if
    /// the settler shows us its back.
    fn hold(&self, ware: Ware, direction: u32, body: usize, out: &mut Parts) {
        let hands = HANDS[direction as usize];
        let place = on_node();
        // Small, or it would hide the settler.
        let held = Place { scale: place.scale * 0.72, origin: place.at(hands[0], hands[1]) };
        let from = out.list.len();
        self.put_ware(ware, &held, [0.0; 2], out);
        out.list.remove(from); // its shadow
        if matches!(direction, 4 | 5) {
            out.list[body..].rotate_right(1);
        }
    }

    fn work(
        &self,
        name: &str,
        tribe: Tribe,
        work: Work,
        progress: Progress,
        direction: u32,
    ) -> Option<Act> {
        let part = progress.fraction();
        let anim = |suffix: &str, dir: u32| self.animation(tribe, &format!("{name}_{suffix}"), dir);
        // An animation as often as it fits, at about its own speed.
        let again = |frames: Frames, from: f32, to: f32| {
            let share = ((part - from) / (to - from)).clamp(0.0, 0.9999);
            let ticks = progress.length as f32 * (to - from) / super::play::TICK;
            let rounds = (ticks / frames.count as f32).round().max(1.0);
            (share * rounds * frames.count as f32) as u32 % frames.count
        };
        let act = |frames, frame, at| Some(Act { frames, frame, at });
        match work {
            Work::Chop => {
                const BESIDE: [f32; 2] = [-13.0, 3.0];
                let there = BESIDE.map(|v| v * (part / 0.08).min((1.0 - part) / 0.08).min(1.0));
                if !(0.08..=0.92).contains(&part) {
                    let walk = anim("WALK", if part < 0.5 { 3 } else { 0 })?;
                    return act(walk, walk_frame(part * 12.0, walk.count), there);
                }
                let cut = anim("CUT_TREE", 0)?;
                // Watches the tree fall.
                let frame = if part < 0.72 { again(cut, 0.08, 0.72) } else { 0 };
                act(cut, frame, there)
            }
            Work::Quarry => {
                let hack = anim("HACK", 5)?;
                act(hack, again(hack, 0.0, 1.0), [-14.0, 11.0])
            }
            Work::Plant => {
                let plant = anim("PLANT_SMALLTREE", direction)?;
                act(plant, again(plant, 0.0, 1.0), [0.0; 2])
            }
            Work::Sow => {
                let sow = anim("SEED_PLANTS", direction).or_else(|| anim("WALK", direction))?;
                act(sow, again(sow, 0.0, 1.0), [0.0; 2])
            }
            Work::Harvest => {
                let cut = anim("CUT_GRAIN", direction).or_else(|| anim("WALK", direction))?;
                act(cut, again(cut, 0.0, 1.0), [0.0; 2])
            }
            Work::Fish { caught } => {
                let throw = anim("THROW_ROD", direction)?;
                let (wait, end) = (anim("WORK", direction)?, anim("CATCH_FISH", direction)?);
                if part < 0.15 {
                    act(throw, (part / 0.15 * throw.count as f32) as u32, [0.0; 2])
                } else if part < 0.8 {
                    act(wait, again(wait, 0.15, 0.8), [0.0; 2])
                } else if caught {
                    act(end, ((part - 0.8) / 0.2 * end.count as f32) as u32, [0.0; 2])
                } else {
                    let back = 1.0 - (part - 0.8) / 0.2;
                    act(throw, (back * (throw.count - 1) as f32) as u32, [0.0; 2])
                }
            }
            Work::Shoot => {
                let shoot = anim("SHOOT", direction)?;
                act(shoot, progress.step(shoot.count), [0.0; 2])
            }
            Work::Gut => {
                let bend = anim("PICKUP_ANIMAL", direction).or(anim("PICKUP_MEAT", direction))?;
                act(bend, again(bend, 0.0, 1.0), [-6.0, 2.0])
            }
            Work::Dig | Work::Level | Work::BuildShip => {
                let dig = anim("WORK", if work == Work::BuildShip { 5 } else { direction })?;
                act(dig, again(dig, 0.0, 1.0), [0.0; 2])
            }
            Work::Cheer => {
                let search = anim("SEARCH", direction)?;
                act(search, again(search, 0.0, 1.0), [0.0; 2])
            }
            Work::Build { side } => {
                // Looking at the wall. The view leads him from place to place.
                let hammer = anim("WORK", if side < 0 { 5 } else { 4 })?;
                act(hammer, again(hammer, 0.0, 1.0), [0.0; 2])
            }
        }
    }

    fn donkey(&self, what: &SettlerInfo, tribe: Tribe, out: &mut Parts) -> Option<()> {
        if let Some(Clothes::Beast(beast)) = what.clothes {
            let step = if let Pose::Walk { cycle } = what.pose { ((cycle * CYCLES).rem_euclid(1.0) * 8.0) as u32 } else { 0 };
            let (picture, [x, y]) = pictures::beast(beast, what.direction as u32, step);
            put(out, &on_node(), picture, [0.0; 2]);
            if let Some(ware) = self.burden(what, tribe) {
                let from = out.list.len();
                let on_back = Place { scale: SCALE * 0.72, origin: on_node().at(x, y) };
                self.put_ware(ware, &on_back, [0.0; 2], out);
                out.list.remove(from); // its shadow
            }
            return Some(());
        }
        let tribe = if tribe == Tribe::Dark { Tribe::Roman } else { tribe };
        let full = what.carrying.is_some() || what.load.is_some();
        let name = if full { "DONKEY_WALK_FULLBASKET" } else { "DONKEY_WALK_EMPTYBASKET" };
        let frames = self.animation(tribe, name, what.direction as u32)?;
        let frame = match what.pose {
            Pose::Walk { cycle } => walk_frame(cycle * CYCLES, frames.count),
            _ => 0,
        };
        let picture = Picture::new(set::SETTLERS + tribe as u8, frames.first + frame);
        put(out, &on_node(), picture, [0.0; 2]);
        Some(())
    }

    /// Settlers IV has no small boats: our own, with the one who rows.
    fn boat(&self, what: &SettlerInfo, tribe: Tribe, at: Moment, out: &mut Parts) -> Option<()> {
        let sea = seafaring(tribe);
        let direction = what.direction as u32;
        let rower = Figure::of(people::Job::Rower, sea)?;
        let boat = rower.strip(Move::Walk, direction)?;
        let frame = match what.pose {
            Pose::Walk { cycle } => walk_frame(cycle, boat.count),
            _ => 0,
        };
        let rock = (at.time as f32 / 420.0 + at.x as f32).sin() * 0.7;
        let place = Place { origin: [0.0, rock], ..on_node() };
        put(out, &place, boat.frame(frame), [0.0; 2]);
        let Some(ware) = self.burden(what, tribe) else {
            return Some(());
        };
        let ([ahead, high], [right, down]) = (LOAD[sea as usize], AHEAD[direction as usize]);
        let held =
            Place { scale: place.scale * 0.72, origin: place.at(ahead * right, ahead * down - high) };
        let from = out.list.len();
        self.put_ware(ware, &held, [0.0; 2], out);
        out.list.remove(from);
        // Whoever rows away from the viewer sits before the load.
        if matches!(direction, 4 | 5) {
            let person = rower.strip(Move::Over, direction)?.frame(frame);
            out.scale = place.scale;
            out.push(person.id()).at = place.origin;
        }
        Some(())
    }

    fn vehicle(&self, tribe: Tribe, name: &str, direction: u32, at: Moment) -> Option<Picture> {
        let number_of_set = set::VEHICLES + tribe as u8;
        let job = number(defines::VEHICLE_GFX_JOBS, name)?;
        let f = self.files().set(number_of_set)?.frames(job, direction)?;
        let frame = at.frame(f.count, f.count * 90, at.x as u32);
        Some(Picture::new(number_of_set, f.first + frame))
    }

    pub(super) fn draw_ship(&self, what: &ShipInfo, at: Moment, out: &mut Parts) -> Option<()> {
        let tribe = seafaring(self.tribe(what.nation));
        let place = Place { scale: SHIP, origin: [0.0; 2] };
        let direction = what.direction as u32;
        if what.sailing
            && let Some(wave) = self.vehicle(tribe, "VEHICLE_TRANSPORTSHIP_BOWWAVE", direction, at)
        {
            put(out, &place, wave, [0.0; 2]);
        }
        let ship = self.vehicle(tribe, "VEHICLE_TRANSPORTSHIP_MOVE", direction, at)?;
        put(out, &place, ship, [0.0; 2]);
        if what.loaded {
            let deck = Place { scale: 0.3, origin: [0.0, -10.0] };
            put(out, &deck, self.pile("GOOD_BOARD", 4)?, [-10.0, 0.0]);
        }
        if what.expedition {
            let f = self.object("OBJECT_FLAG01_OBJECT")?;
            let flag = Picture::new(set::OBJECTS, f.first + at.frame(f.count, f.count * 90, 0));
            let mast = Place { scale: 0.5, origin: [0.0, -58.0] };
            put(out, &mast, flag.paint(Paint::PlayerFlag), [0.0; 2]);
            if let Some(p) = out.list.last_mut() {
                p.player_color([255; 3]);
            }
        }
        Some(())
    }

    pub(super) fn draw_ship_site(&self, percent: u8, out: &mut Parts) -> Option<()> {
        // The keel is there from the beginning.
        let visible = 0.15 + percent.min(100) as f32 / 100.0 * 0.85;
        let place = Place { scale: SHIP, origin: [0.0; 2] };
        let tribe = seafaring(self.tribes[0]);
        let ship = self.vehicle(tribe, "VEHICLE_TRANSPORTSHIP_MOVE", 1, Moment::default())?;
        self.grow(&place, ship, visible, out);
        Some(())
    }
}

/// Scouts and officers, whom Settlers IV does not have. They walk, stand and fight.
fn own_figure(who: Figure, what: &SettlerInfo, out: &mut Parts) -> Option<()> {
    let direction = what.direction as u32;
    let loaded = what.carrying.and_then(load).and_then(|good| who.strip(Move::Carry(good), direction));
    let walk = loaded.or_else(|| who.strip(Move::Walk, direction))?;
    let frame = match what.pose {
        Pose::Walk { cycle } => walk_frame(cycle * CYCLES, walk.count),
        Pose::Fight { left, act, progress } => {
            let strip = |what| who.strip(what, facing(left));
            fight(strip(Move::Walk)?, strip(Move::Fight)?, left, act, progress, out);
            return Some(());
        }
        _ => 0,
    };
    put(out, &on_node(), walk.frame(frame), [0.0; 2]);
    Some(())
}

/// Where a fighter looks: the one on the left to the east.
fn facing(left: bool) -> u32 {
    if left { 0 } else { 3 }
}

fn fight(stand: Strip, strike: Strip, left: bool, act: Fight, progress: Progress, out: &mut Parts) {
    // Half the distance between the two.
    const APART: f32 = 10.0;
    let side = if left { -1.0 } else { 1.0 };
    let part = progress.fraction();
    let bump = 1.0 - (part * 2.0 - 1.0).abs();
    let (picture, x, y, alpha) = match act {
        Fight::StepApart => (stand.frame(walk_frame(part, stand.count)), APART * part, 0.0, 1.0),
        Fight::Attack => (strike.part(part), APART - bump * 3.0, 0.0, 1.0),
        // The sword goes up, back or down.
        Fight::Parry(way) => {
            (strike.part(0.15 + 0.1 * (way % 3) as f32 + bump * 0.15), APART + bump * 2.0, 0.0, 1.0)
        }
        Fight::Hit { .. } => (stand.first, APART + bump * 5.0, -bump * 2.0, 1.0),
        // Sinks down and is gone: Settlers IV has no pictures of dying.
        Fight::Die => (stand.first, APART + part * 4.0, part * 3.0, 1.0 - part * part),
    };
    let place = Place { origin: [side * x, y], ..on_node() };
    let from = out.list.len();
    put(out, &place, picture, [0.0; 2]);
    for p in &mut out.list[from..] {
        p.alpha(alpha);
        if act == Fight::Die {
            p.visible(1.0 - part * 0.5);
        }
    }
}

/// The Dark Tribe has no ships.
fn seafaring(tribe: Tribe) -> Tribe {
    if tribe == Tribe::Dark { Tribe::Roman } else { tribe }
}

/// Where hands are, by direction, in picture pixels.
const HANDS: [[f32; 2]; 6] =
    [[9.0, -13.0], [7.0, -10.0], [-7.0, -10.0], [-9.0, -13.0], [-6.0, -16.0], [6.0, -16.0]];
/// Where a load lies in a boat, by tribe: how far towards the bow and how high, in picture pixels.
const LOAD: [[f32; 2]; 5] = [[18.7, 3.2], [18.7, 3.2], [11.5, 2.8], [0.0; 2], [7.2, 3.2]];
/// One pixel towards the bow, by direction.
const AHEAD: [[f32; 2]; 6] =
    [[1.0, 0.0], [0.71, 0.47], [-0.71, 0.47], [-1.0, 0.0], [-0.71, -0.47], [0.71, -0.47]];
/// Ships are drawn to their own scale; this one fits waterways and harbours.
const SHIP: f32 = 0.42;

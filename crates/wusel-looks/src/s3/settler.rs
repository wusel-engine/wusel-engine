// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers with their goods, donkeys, boats and ships.
//!
//! **Steps.** A settler of Settlers III gets 32 pixels ahead in one walking cycle, 22 land pixels
//! here; for the 56 of a flat way it would need two and a half. We play the two of Settlers II:
//! the feet slide a little, and a whole number keeps the gait unbroken from node to node.

use super::building::standing;
use super::{OURS, Paint, S3Look, SCALE, fade, lay, on_node, put_own};
use crate::equals::{good_s3, job_s3};
use crate::look::*;
use crate::s3_for_s4::{self, drink, figures};
use crate::s4::figure::Figure as Rower;
use crate::s4::pictures::own_figure;
use crate::s4::place::{self, Place};
use crate::s4::play::walk_frame;
use wusel_drawings::people::{self as ours, Act, Good as Ware, Job as Trade, Move, Person as Figure};
use wusel_formats_s2::content::{Good, Job};
use wusel_formats_s3::contents::{self as s3, Action, Direction as To, People, Settler};
use wusel_view_s3::look::{self as three, EffectInfo, Look as _, ShipLayer};

/// From the numbers of Settlers II, clockwise from the east.
pub(super) fn direction(number: u32) -> To {
    s3_for_s4::direction(number as u8)
}

/// Some work can only be seen from four sides.
fn aslant(to: To) -> To {
    match to {
        To::East => To::SouthEast,
        To::West => To::SouthWest,
        _ => to,
    }
}

/// Who shows a job, for a people of Settlers III.
fn settler(job: Job, people: People) -> Option<Settler> {
    Some(match job {
        Job::Brewer | Job::Vintner => drink(people).1,
        _ => job_s3(job).thing()?,
    })
}

/// Whom the people does not have, but we have drawn: his number, and the figure.
fn figure(job: Job, people: People) -> Option<(u32, &'static Figure)> {
    let trade = match job {
        Job::CharBurner if people != People::Roman => Trade::Charburner,
        _ => job_s3(job).figure()?,
    };
    let tribe = figures::tribe(people);
    (0..).zip(ours::all()).find(|(_, p)| p.job == trade && p.tribe == tribe)
}

/// The number of a move and its pictures.
fn act(who: &'static Figure, what: Move) -> Option<(usize, &'static Act)> {
    who.acts.iter().enumerate().find(|(_, a)| a.what == what)
}

/// How somebody works: the action, its good, and the milliseconds that one round of it takes.
struct Task {
    action: Action,
    good: s3::Good,
    round: u32,
    direction: To,
    /// Land pixels from the settler's point.
    at: [f32; 2],
}

/// How far a round of `round` milliseconds is; a whole number of them fits into the work.
fn again(progress: Progress, from: f32, to: f32, round: u32) -> f32 {
    let share = ((progress.fraction() - from) / (to - from)).clamp(0.0, 0.9999);
    let rounds = (progress.length as f32 * (to - from) / round as f32).round().max(1.0);
    (share * rounds).fract()
}

impl S3Look {
    pub(super) fn draw_settler(
        &self,
        what: &SettlerInfo,
        at: Moment,
        out: &mut Parts,
    ) -> Option<()> {
        let people = self.people(what.nation);
        let to = direction(what.direction as u32);
        let job = match what.person {
            Person::Worker(job) => job,
            Person::Carrier { .. } => Job::Helper,
            Person::Donkey => return self.donkey(what, people, to, out),
            Person::Boat => return self.boat(what, people, at, out),
        };
        if let Some(who) = figure(job, people) {
            return self.figure(what, who, out);
        }
        let kind = settler(job, people)?;
        let still = standing(kind, people, to);
        let info = match what.pose {
            Pose::Stand => still,
            Pose::Walk { cycle } => {
                three::SettlerInfo { action: Action::Walking, progress: cycle.fract(), ..still }
            }
            Pose::Idle { number, progress } => {
                // Looks around, sighs, kicks a stone.
                let all = [Action::Homeless1, Action::Homeless2, Action::Homeless3, Action::Action1];
                let action = all[number as usize % all.len()];
                three::SettlerInfo { action, progress: progress.fraction(), ..still }
            }
            Pose::Work(work, progress) => return self.work(&still, work, progress, out),
            Pose::Fight { left, act, progress } => return self.fight(&still, left, act, progress, out),
        };
        self.with_good(&info, what.carrying, what.direction as u32, out)
    }

    /// Somebody with a good: in the picture, or laid into the hands.
    fn with_good(
        &self,
        info: &three::SettlerInfo,
        carrying: Option<Good>,
        direction: u32,
        out: &mut Parts,
    ) -> Option<()> {
        let place = on_node();
        let Some(good) = carrying else {
            return self.ask(&place, out, |l, o| l.settler(info, o));
        };
        let ask = |info: &three::SettlerInfo| {
            let mut parts = three::Parts::default();
            self.source.original.settler(info, &mut parts).then_some(parts)
        };
        let named = match good {
            Good::Beer => Some(drink(info.people).2),
            _ => good_s3(good).thing(),
        };
        let mut empty = ask(info)?;
        let loaded = named.and_then(|good| ask(&three::SettlerInfo { good, ..*info }));
        if let Some(mut loaded) = loaded.filter(|l| l.list != empty.list) {
            lay(&mut loaded, &place, Paint::None, out);
            return Some(());
        }
        self.in_hands(good, direction, out, |out| lay(&mut empty, &place, Paint::None, out));
        Some(())
    }

    /// Draws somebody, and a good behind him if he shows us his back, else before him.
    fn in_hands(&self, good: Good, direction: u32, out: &mut Parts, body: impl FnOnce(&mut Parts)) {
        let hands = HANDS[direction as usize % 6].map(|v| v * place::SCALE);
        // Small, or it would hide the settler.
        let held = Place { scale: SCALE * 0.6, origin: hands };
        let behind = matches!(direction, 4 | 5);
        let mut ware = Parts::default();
        self.put_ware(good, &held, &mut ware);
        ware.list.retain(|p| !p.shadow);
        if behind {
            out.list.append(&mut ware.list);
        }
        body(out);
        out.list.append(&mut ware.list);
    }

    fn work(
        &self,
        still: &three::SettlerInfo,
        work: Work,
        progress: Progress,
        out: &mut Parts,
    ) -> Option<()> {
        let to = still.direction;
        let part = progress.fraction();
        let none = s3::Good::NoMaterial;
        let task = |action, round, direction, at| Task { action, good: none, round, direction, at };
        let here = [0.0; 2];
        let task = match work {
            Work::Chop => {
                const BESIDE: [f32; 2] = [-12.0, 3.0];
                let at = BESIDE.map(|v| v * (part / 0.08).min((1.0 - part) / 0.08).min(1.0));
                if !(0.08..=0.92).contains(&part) {
                    let direction = if part < 0.5 { To::West } else { To::East };
                    let progress = (part * 12.0).fract();
                    let walk = three::SettlerInfo { action: Action::Walking, direction, progress, ..*still };
                    return self.ask(&Place { origin: at, ..on_node() }, out, |l, o| l.settler(&walk, o));
                }
                if part >= 0.72 {
                    // Watches the tree fall.
                    let watch = three::SettlerInfo { direction: To::East, ..*still };
                    return self.ask(&Place { origin: at, ..on_node() }, out, |l, o| l.settler(&watch, o));
                }
                task(Action::Action1, 1000, To::East, at)
            }
            Work::Quarry => task(Action::Action1, 1000, To::NorthEast, [-13.0, 10.0]),
            Work::Plant => task(Action::Action1, 2700, to, here),
            Work::Sow => task(Action::Action2, 1200, aslant(to), here),
            Work::Harvest => task(Action::Action1, 1200, aslant(to), here),
            Work::Fish { caught } => {
                // Throws the line, waits, and draws it in.
                let (action, progress) = match part {
                    p if p < 0.15 => (Action::Action1, p / 0.15),
                    p if p < 0.8 => (Action::Action1, 1.0),
                    p => (if caught { Action::Action3 } else { Action::Action2 }, (p - 0.8) / 0.2),
                };
                let info = three::SettlerInfo { action, progress: progress.min(0.999), ..*still };
                return self.ask(&on_node(), out, |l, o| l.settler(&info, o));
            }
            Work::Dig => task(Action::Action1, 2400, to, here),
            Work::Cheer => task(Action::Action2, 1600, to, here),
            Work::Level => task(Action::Action1, 1200, to, here),
            Work::BuildShip => task(Action::Action1, 1000, To::NorthEast, here),
            Work::Build { side } => {
                // In front of the wall, looking at it.
                let (to, at) = match side {
                    ..0 => (To::NorthEast, [-24.0, 13.0]),
                    0 => (To::NorthWest, [2.0, 19.0]),
                    _ => (To::NorthWest, [24.0, 11.0]),
                };
                task(Action::Action1, 1000, to, at)
            }
            // Only hunters do this.
            Work::Shoot | Work::Gut => return None,
        };
        let info = three::SettlerInfo {
            action: task.action,
            direction: task.direction,
            good: task.good,
            progress: again(progress, 0.0, 1.0, task.round),
            ..*still
        };
        self.ask(&Place { origin: task.at, ..on_node() }, out, |l, o| l.settler(&info, o))
    }

    fn fight(
        &self,
        still: &three::SettlerInfo,
        left: bool,
        act: Fight,
        progress: Progress,
        out: &mut Parts,
    ) -> Option<()> {
        let part = progress.fraction();
        let (at, alpha, swing) = bout(left, act, part);
        let place = Place { origin: at, ..on_node() };
        let direction = if left { To::East } else { To::West };
        let info = three::SettlerInfo { direction, ..*still };
        let info = match swing {
            Some(progress) => three::SettlerInfo { action: Action::Action1, progress, ..info },
            None if act == Fight::StepApart => {
                three::SettlerInfo { action: Action::Walking, progress: part * 0.5, ..info }
            }
            None => info,
        };
        self.ask(&place, out, |l, o| l.settler(&info, o))?;
        fade(out, 0, alpha);
        if act == Fight::Die {
            // The soul rises.
            self.ask(&place, out, |l, o| l.effect(EffectInfo::Ghost, part, o));
        }
        Some(())
    }

    /// One of our own figures: hunters, officers, leaders, scouts, charburners.
    fn figure(
        &self,
        what: &SettlerInfo,
        (number, who): (u32, &'static Figure),
        out: &mut Parts,
    ) -> Option<()> {
        let mut row = what.direction as u32;
        let good = what.carrying.and_then(|good| {
            Some(match good {
                Good::Meat | Good::Ham => Ware::Meat,
                Good::Wood => Ware::Log,
                Good::Boards => Ware::Board,
                Good::Coal => Ware::Coal,
                Good::Stones => Ware::Stone,
                Good::Grain => Ware::Crop,
                _ => return None,
            })
        });
        let carried = good.and_then(|g| act(who, Move::Carry(g)));
        let walk = carried.or_else(|| act(who, Move::Walk))?;
        let through = |(_, act): (usize, &'static Act), part: f32| {
            (part.clamp(0.0, 0.9999) * act.frames() as f32) as u32
        };
        let (mut at, mut alpha) = ([0.0; 2], 1.0);
        let (shown, frame) = match what.pose {
            Pose::Walk { cycle } => (walk, walk_frame(cycle, walk.1.frames() as u32)),
            Pose::Work(work, progress) => {
                let does = match work {
                    Work::Shoot => act(who, Move::Fight).or_else(|| act(who, Move::Work)),
                    Work::Gut => act(who, Move::Skin).or_else(|| act(who, Move::Stoop)),
                    _ => act(who, Move::Work),
                };
                match does {
                    Some(does) if work == Work::Shoot => (does, through(does, progress.fraction())),
                    Some(does) => (does, through(does, again(progress, 0.0, 1.0, 1400))),
                    None => (walk, 0),
                }
            }
            Pose::Fight { left, act: does, progress } => {
                row = if left { 0 } else { 3 };
                let swing;
                (at, alpha, swing) = bout(left, does, progress.fraction());
                match swing.zip(act(who, Move::Fight)) {
                    Some((part, fight)) => (fight, through(fight, part)),
                    None => (walk, 0),
                }
            }
            Pose::Stand | Pose::Idle { .. } => (walk, 0),
        };
        let frame = frame.min(shown.1.frames() as u32 - 1);
        let picture = own_figure(number, shown.0, row, frame);
        // Drawn as large as the people of the game.
        let place = Place { origin: at, ..on_node() };
        match what.carrying.filter(|_| carried.is_none() && shown.0 == walk.0) {
            Some(good) => self.in_hands(good, row, out, |out| put_own(picture, &place, out)),
            None => put_own(picture, &place, out),
        }
        fade(out, 0, alpha);
        Some(())
    }

    fn donkey(&self, what: &SettlerInfo, people: People, to: To, out: &mut Parts) -> Option<()> {
        // Its baskets are the same for every good.
        let good = what.carrying.map_or(s3::Good::NoMaterial, |_| s3::Good::Stone);
        let still = three::SettlerInfo { good, ..standing(Settler::Donkey, people, to) };
        let info = match what.pose {
            Pose::Walk { cycle } => {
                three::SettlerInfo { action: Action::Walking, progress: cycle.fract(), ..still }
            }
            _ => still,
        };
        self.ask(&on_node(), out, |l, o| l.settler(&info, o))
    }

    fn sail(
        &self,
        info: &three::ShipInfo,
        layers: &[ShipLayer],
        place: &Place,
        out: &mut Parts,
    ) -> Option<()> {
        for &layer in layers {
            self.ask(place, out, |l, o| l.ship(info, layer, o))?;
        }
        Some(())
    }

    /// Settlers III has no small boats: our own, with the one who rows.
    fn boat(&self, what: &SettlerInfo, people: People, at: Moment, out: &mut Parts) -> Option<()> {
        let direction = what.direction as u32;
        let rower = Rower::among(figures::tribe(people), Trade::Rower)?;
        let boat = rower.strip(Move::Walk, direction)?;
        let frame = match what.pose {
            Pose::Walk { cycle } => walk_frame(cycle, boat.count),
            _ => 0,
        };
        let rock = (at.time as f32 / 420.0 + at.x as f32).sin() * 0.7;
        let place = Place { origin: [0.0, rock], ..on_node() };
        put_own(boat.frame(frame), &place, out);
        let Some(good) = what.carrying else { return Some(()) };
        let ([ahead, high], [right, down]) = (LOAD[people as usize], AHEAD[direction as usize]);
        let held =
            Place { scale: place.scale * 0.72, origin: place.at(ahead * right, ahead * down - high) };
        let mut ware = Parts::default();
        self.put_ware(good, &held, &mut ware)?;
        out.list.extend(ware.list.into_iter().filter(|p| !p.shadow));
        // Whoever rows away from the viewer sits before the load.
        if matches!(direction, 4 | 5) {
            let person = rower.strip(Move::Over, direction)?.frame(frame);
            out.scale = place.scale;
            out.push(PictureId(person.id().0 | OURS)).at = place.origin;
        }
        Some(())
    }

    pub(super) fn draw_ship(&self, what: &ShipInfo, at: Moment, out: &mut Parts) -> Option<()> {
        let people = self.people(what.nation);
        let place = Place { scale: SHIP, origin: [0.0; 2] };
        let ship = three::ShipInfo {
            kind: Settler::CargoShip,
            people,
            direction: direction(what.direction as u32),
            sailing: what.sailing,
        };
        self.sail(&ship, &[ShipLayer::Hull], &place, out)?;
        if what.loaded {
            let deck = Place { scale: 0.42, origin: [-3.0, -7.0] };
            self.ask(&deck, out, |l, o| l.stack(s3::Good::Plank, 4, o));
        }
        self.sail(&ship, &[ShipLayer::Sail, ShipLayer::Front], &place, out)?;
        if what.expedition {
            let from = out.list.len();
            let mast = Place { scale: 0.8, origin: [0.0, -58.0] };
            let now = three::Moment { time: at.time as u64, x: at.x, y: at.y };
            self.ask(&mast, out, |l, o| l.flag(three::FlagKind::Roof, people, now, o));
            out.list[from..].iter_mut().for_each(|p| p.player_color = Some([255; 3]));
        }
        Some(())
    }

    pub(super) fn draw_ship_site(&self, percent: u8, out: &mut Parts) -> Option<()> {
        // The keel is there from the beginning.
        let progress = 0.15 + percent.min(100) as f32 / 100.0 * 0.85;
        let place = Place { scale: SHIP, origin: [0.0; 2] };
        let people = self.peoples[0];
        let ship =
            three::ShipInfo { kind: Settler::CargoShip, people, direction: To::SouthEast, sailing: false };
        self.ask(&place, out, |l, o| l.ship_site(&ship, progress, o))
    }
}

/// Where somebody stands in a fight, how much of him is to be seen, and how far his sword is.
fn bout(left: bool, act: Fight, part: f32) -> ([f32; 2], f32, Option<f32>) {
    // Half the distance between the two.
    const APART: f32 = 9.0;
    let bump = 1.0 - (part * 2.0 - 1.0).abs();
    let (x, y, alpha, swing) = match act {
        Fight::StepApart => (APART * part, 0.0, 1.0, None),
        Fight::Attack => (APART - bump * 3.0, 0.0, 1.0, Some(part)),
        // The sword goes up, back or down.
        Fight::Parry(way) => {
            (APART + bump * 2.0, 0.0, 1.0, Some(0.15 + 0.1 * (way % 3) as f32 + bump * 0.15))
        }
        Fight::Hit { .. } => (APART + bump * 5.0, -bump * 2.0, 1.0, None),
        Fight::Die => (APART + part * 4.0, part * 3.0, 1.0 - part * part, None),
    };
    ([if left { -x } else { x }, y], alpha, swing.map(|s| s.min(0.999)))
}

/// Where hands are, by direction, in pixels of Settlers IV: its people are as large.
const HANDS: [[f32; 2]; 6] =
    [[9.0, -13.0], [7.0, -10.0], [-7.0, -10.0], [-9.0, -13.0], [-6.0, -16.0], [6.0, -16.0]];
/// Where the load of a rowing boat lies, by people: pixels of its picture ahead of the boat's point, and above it.
const LOAD: [[f32; 2]; 4] = [[13.0, 2.2], [5.0, 2.2], [6.0, 2.2], [5.0, 1.9]];
/// One pixel towards the bow, by direction.
const AHEAD: [[f32; 2]; 6] =
    [[1.0, 0.0], [0.71, 0.47], [-0.71, 0.47], [-1.0, 0.0], [-0.71, -0.47], [0.71, -0.47]];
/// Ships are drawn to their own scale; this one fits waterways and harbours.
const SHIP: f32 = 0.42;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_is_somebody() {
        for &people in People::ALL {
            for job in Job::ALL {
                let who = figure(job, people);
                assert!(who.is_some() || settler(job, people).is_some(), "{people:?} {job:?}");
                if let Some((_, who)) = who {
                    assert!(act(who, Move::Walk).is_some(), "{people:?} {job:?}");
                }
            }
            // Five ranks, five pictures.
            let ranks = [Job::Private, Job::PrivateFirstClass, Job::Sergeant];
            let mut kinds: Vec<_> = ranks.iter().filter_map(|&j| settler(j, people)).collect();
            kinds.dedup();
            assert_eq!(kinds.len(), 3);
            let ours = [Job::Officer, Job::General].map(|j| figure(j, people).expect("drawn"));
            assert!(ours[0].0 != ours[1].0 && ours.iter().all(|f| act(f.1, Move::Fight).is_some()));
            let rower = Rower::among(figures::tribe(people), Trade::Rower).expect("drawn");
            for direction in 0..6 {
                let [boat, over] = [Move::Walk, Move::Over].map(|m| rower.strip(m, direction).unwrap());
                assert_eq!(boat.count, over.count);
            }
        }
    }

    #[test]
    fn work_is_done_in_whole_rounds() {
        let at = |done| again(Progress::new(done, 5000), 0.0, 1.0, 1000);
        assert_eq!((at(0), at(500)), (0.0, 0.5));
        assert!(at(1000) < 0.01 && at(4990) > 0.97);
        assert!(again(Progress::new(200, 300), 0.0, 1.0, 1000) < 1.0);
    }
}

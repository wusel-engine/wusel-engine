// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody who watches a replay together with others: what those do, who comes and goes, and to
//! look where one of them looks.

use crate::replay::{Viewer, clock};
use crate::rooms::Room;
use crate::signals;
use std::collections::BTreeMap;
use std::time::Instant;
use wusel_gpu::Camera;
use wusel_match::signals::Signal;
use wusel_net::lobby::HOST;
use wusel_net::show::{Did, Eye, Other, Point, Who, times};

/// Milliseconds a line about the others is to be read.
const LINE_MS: f32 = 5000.0;
/// So much of the way to somebody else's place is left after a second.
const GLIDE: f32 = 0.002;
/// Whoever is further away than this many screens is there at once.
const FAR: f32 = 2.5;

/// What a [`Viewer`] knows of the others.
#[derive(Default)]
pub struct Along {
    /// The list of the people is open.
    pub open: bool,
    /// Who of the people here has the bar in hand.
    pub at: usize,
    /// With whom the people at this screen look along.
    with: Vec<Option<Who>>,
    /// Where the camera of each was put last.
    put: Vec<Option<Camera>>,
    /// What was pointed at, for each of the people here.
    points: Vec<Vec<Point>>,
    /// From which machines, and when: no more of one than in a match.
    lately: Vec<(u32, Instant)>,
    /// The number of the last thing somebody did.
    serial: Option<u32>,
    /// Everybody in the room.
    names: BTreeMap<Who, String>,
    line: Option<(String, f32)>,
}

impl Along {
    fn say(&mut self, line: String) {
        self.line = Some((line, LINE_MS));
    }

    /// Whether this machine has pointed at so much that more would only disturb.
    fn is_enough(&self, machine: u32, now: Instant) -> bool {
        let (most, seconds) = signals::MOST;
        let lately = |at: Instant| now.duration_since(at).as_secs_f64() < seconds;
        self.lately.iter().filter(|l| l.0 == machine && lately(l.1)).count() >= most
    }

    /// Something that somebody has pointed at has come: whether it is to be seen. Every machine counts for
    /// itself, whatever the others let through.
    fn takes(&mut self, machine: u32, now: Instant) -> bool {
        if self.is_enough(machine, now) {
            return false;
        }
        self.lately.retain(|l| now.duration_since(l.1).as_secs_f64() < signals::MOST.1);
        self.lately.push((machine, now));
        true
    }

    /// How many people are in the room.
    pub fn names(&self) -> usize {
        self.names.len()
    }

    pub fn line(&self) -> Option<&str> {
        self.line.as_ref().map(|l| l.0.as_str())
    }
}

/// The name of somebody who is in `a` and not in `b`. (When another machine becomes the host, all
/// their numbers are new.)
fn only_in(a: &BTreeMap<Who, String>, b: &BTreeMap<Who, String>) -> Option<String> {
    let count = |all: &BTreeMap<Who, String>, name: &String| all.values().filter(|n| *n == name).count();
    a.values().find(|n| count(a, n) > count(b, n)).cloned()
}

/// How much of the land is in a view of this many pixels: the side of a square as large, in pixels
/// of the land.
fn wide(area: [u32; 4], zoom: f32) -> f32 {
    (area[2] as f32 * area[3] as f32).sqrt() / zoom.max(0.001)
}

impl Viewer {
    /// Others are in the room, or may come.
    pub fn is_shared(&self) -> bool {
        self.room.is_some()
    }

    fn own(&self) -> u32 {
        self.room.as_ref().map_or(0, Room::machine)
    }

    /// The first person at this screen.
    fn first(&self) -> Who {
        Who { machine: self.own(), local: 0 }
    }

    /// The people of other machines, in the order they came.
    pub fn company(&self) -> Vec<Who> {
        let own = self.own();
        self.along.names.keys().copied().filter(|w| w.machine != own).collect()
    }

    pub fn name_of(&self, who: Who) -> &str {
        self.along.names.get(&who).map_or("?", |n| n.as_str())
    }

    /// Whose replay it is.
    pub fn host(&self) -> &str {
        self.name_of(Who { machine: HOST, local: 0 })
    }

    fn other(&self, who: Who) -> Option<&Other> {
        self.room.as_ref()?.others().iter().find(|o| o.who == who)
    }

    /// How somebody is doing, for the list.
    pub fn about(&self, who: Who) -> String {
        let behind = match self.other(who).map(|o| o.behind) {
            Some(Some(ticks)) => self.game().beat().seconds(ticks),
            _ => return tr!("show-is-loading"),
        };
        let mut all = Vec::new();
        if self.with(self.along.at) == Some(who) {
            all.push(tr!("show-looks-along"));
        }
        if behind >= 5 {
            all.push(tr!("show-is-behind", time = clock(behind).as_str()));
        }
        all.join(" · ")
    }

    /// Everything the others did since the last look.
    pub(crate) fn hear(&mut self, ms: f32) {
        let along = &mut self.along;
        along.line = along.line.take().map(|(l, left)| (l, left - ms)).filter(|l| l.1 > 0.0);
        let Some(room) = &self.room else { return along.names.clear() };
        let own = room.machine();
        let Some(setup) = room.setup() else { return };
        let same = setup.people.len() == along.names.len()
            && setup.people.iter().all(|p| along.names.get(&Who { machine: p.machine, local: p.local }) == Some(&p.name));
        if !same {
            let now: BTreeMap<Who, String> = setup.people.iter().map(|p| (Who { machine: p.machine, local: p.local }, p.name.clone())).collect();
            let old = std::mem::replace(&mut along.names, now);
            // (whoever comes in themselves sees them all in the list)
            if let Some(name) = only_in(&along.names, &old).filter(|_| !old.is_empty()) {
                along.say(tr!("show-came", name = name.as_str()));
            } else if let Some(name) = only_in(&old, &along.names) {
                along.say(tr!("show-went", name = name.as_str()));
            }
            let names = &along.names;
            for with in &mut along.with {
                let name = with.and_then(|w| old.get(&w));
                let there = |w: &Who| names.get(w) == name;
                *with = if name.is_none() { None } else { with.filter(there).or_else(|| names.keys().copied().find(there)) };
            }
        }
        let Some(now) = room.now() else { return };
        let news = along.serial.replace(now.serial).is_some_and(|s| s != now.serial);
        // (what people do themselves they know)
        if !news || now.by.machine == own {
            return;
        }
        let name = along.names.get(&now.by).cloned().unwrap_or_default();
        let name = name.as_str();
        let line = match now.did {
            Did::Nothing => return,
            Did::Play => tr!("show-play-by", name = name),
            Did::Pause => tr!("show-pause-by", name = name),
            Did::Take => tr!("again-by", name = name),
            Did::Speed => {
                let speed = times(now.speed).to_string();
                tr!("show-speed-by", name = name, speed = speed.as_str())
            }
            Did::Jump => {
                let begin = room.clock().map_or(0, |c| c.start());
                let seconds = self.game().beat().seconds(now.tick.saturating_sub(begin));
                tr!("show-jump-by", name = name, time = clock(seconds).as_str())
            }
        };
        self.along.say(line);
    }

    // ---- to look where somebody else looks ----

    /// With whom somebody at this screen looks along.
    pub fn with(&self, i: usize) -> Option<Who> {
        self.along.with.get(i).copied().flatten()
    }

    pub fn look_along(&mut self, i: usize, who: Option<Who>) {
        let n = self.views.len().max(i + 1);
        self.along.with.resize(n, None);
        self.along.put.resize(n, None);
        (self.along.with[i], self.along.put[i]) = (who, None);
    }

    /// Every frame, for each view: where that one looks now goes to the others.
    pub fn show_eye(&mut self, i: usize, at: Option<[u16; 2]>, area: [u32; 4], zoom: f32) {
        let view = self.views.get(i).copied().unwrap_or(0);
        if let (Some(room), Some(at)) = (&mut self.room, at) {
            room.look(i as u8, Eye { view, at, wide: wide(area, zoom).min(f32::from(u16::MAX)) as u16 });
        }
    }

    /// Where the one looks that somebody looks along with. Their view counts from now on.
    pub fn goal(&mut self, i: usize) -> Option<Eye> {
        let eye = self.other(self.with(i)?)?.eye?;
        if let Some(view) = self.views.get_mut(i) {
            *view = eye.view;
        }
        Some(eye)
    }

    /// The next picture on the way there: `now` is the camera, `at` the goal in pixels of the land.
    /// `None`: they looked elsewhere themselves, and go their own way again.
    pub fn glide(&mut self, i: usize, now: Camera, at: [f32; 2], eye: Eye, area: [u32; 4], dt: f32) -> Option<Camera> {
        let zoom = (area[2] as f32 * area[3] as f32).sqrt() / f32::from(eye.wide.max(1));
        let screen = wide(area, now.zoom);
        let away = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        if let Some(put) = self.along.put.get(i).copied().flatten() {
            let moved = away(put.center, now.center) > screen * 0.01 || (put.zoom / now.zoom).ln().abs() > 0.02;
            if moved {
                self.look_along(i, None);
                return None;
            }
        }
        let far = away(at, now.center) > screen * FAR;
        let part = if far { 1.0 } else { 1.0 - GLIDE.powf(dt.clamp(0.0, 1.0)) };
        let between = |a: f32, b: f32| a + (b - a) * part;
        Some(Camera { center: [between(now.center[0], at[0]), between(now.center[1], at[1])], zoom: now.zoom * (zoom / now.zoom).powf(part) })
    }

    /// The view shows another player's land: where it looks now is not what somebody wanted.
    pub fn forget(&mut self, i: usize) {
        if let Some(put) = self.along.put.get_mut(i) {
            *put = None;
        }
    }

    /// The camera was put there (as far as the land goes).
    pub fn put(&mut self, i: usize, camera: Camera) {
        if let Some(put) = self.along.put.get_mut(i) {
            *put = Some(camera);
        }
    }

    // ---- to point at something ----

    /// Somebody at this screen points at a place of the land. False: there is nobody to see it, or it would be
    /// too much.
    pub fn point(&mut self, i: usize, signal: Signal, at: [u16; 2]) -> bool {
        let who = Who { local: i as u8, ..self.first() };
        if self.along.is_enough(who.machine, Instant::now()) {
            return false;
        }
        self.room.as_mut().map(|r| r.point(Point { who, signal, at })).is_some()
    }

    /// One of the people at this screen.
    pub fn is_here(&self, who: Who) -> bool {
        who.machine == self.own()
    }

    /// What was pointed at since one of the views asked last.
    pub fn points(&mut self, i: usize) -> Vec<Point> {
        let now = Instant::now();
        let mut new = self.room.as_mut().map(Room::points).unwrap_or_default();
        new.retain(|p| self.along.takes(p.who.machine, now));
        self.along.points.resize_with(self.views.len().max(i + 1), Vec::new);
        self.along.points.iter_mut().for_each(|p| p.extend(&new));
        std::mem::take(&mut self.along.points[i])
    }
}

/// Everybody who watches has a colour of their own among those of the settlements.
pub fn color(who: Who) -> [u8; 3] {
    const COLORS: [[u8; 3]; 6] = [[255, 255, 255], [255, 236, 160], [190, 240, 255], [255, 205, 235], [205, 255, 205], [225, 210, 255]];
    COLORS[(who.machine as usize + usize::from(who.local)) % COLORS.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten in ten seconds, whatever a machine sends, and the others may still point.
    #[test]
    fn nobody_points_at_too_much() {
        let (mut along, now) = (Along::default(), Instant::now());
        let after = |seconds: f32| now + std::time::Duration::from_secs_f32(seconds);
        assert_eq!((0..30).filter(|_| along.takes(1, now)).count(), 10);
        assert!(along.is_enough(1, after(9.0)) && !along.takes(1, after(9.0)));
        assert!(!along.is_enough(2, now) && along.takes(2, after(9.0)));
        assert!(along.takes(1, after(10.5)) && !along.is_enough(1, after(10.5)));
        assert_eq!(along.lately.len(), 2, "the old ones are forgotten");
    }

    #[test]
    fn a_view_shows_as_much_on_every_screen() {
        // the same land on a small screen and on one four times as large
        let small = wide([0, 0, 800, 400], 1.0);
        let large = wide([0, 0, 1600, 800], 2.0);
        assert!((small - large).abs() < 0.01);
        assert_ne!(color(Who { machine: 0, local: 0 }), color(Who { machine: 1, local: 0 }));
    }
}

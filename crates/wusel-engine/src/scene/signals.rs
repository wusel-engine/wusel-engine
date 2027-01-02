//! Signals between allies ([`crate::signals`]) in the view of Settlers IV: the keys and the
//! button that give them, the lines among the messages, the pictures on the land and on the
//! small map. Also the other buttons for fingers.

use std::collections::BTreeMap;
use std::time::Instant;

use wusel_game::grid::Pos;
use wusel_match::signals::Signal;
use winit::event::{Touch, TouchPhase};
use wusel_players::marks::ATTACK;

use super::eye::Eye;
use super::{Gpu, Scene};
use crate::fingers::{Key, Stroke, There};
use crate::pencil::Lines;
use crate::session::Session;
use crate::signals::{self, By, Pictures, Signals, Wheel};

#[derive(Default)]
pub struct Signs {
    all: Signals,
    lines: Lines,
    /// The key for drawing is held.
    draws: bool,
    /// The wheel with all of them, open or about to be.
    wheel: Option<Wheel>,
    pictures: Option<Pictures>,
    /// The last frame.
    last: Option<Instant>,
}

impl Scene {
    /// Whose eyes the map is seen with: their signals, and whom they are deceived by. `None`:
    /// the whole map is shown, with everybody as they are.
    pub(crate) fn viewer(&self) -> Option<u8> {
        (!self.outside).then_some(self.player)
    }

    /// The part of the view where the land is not under the panel.
    pub(crate) fn open_land(&self, (w, h): (u32, u32)) -> [f32; 4] {
        if let Some(phone) = &self.phone {
            let k = w as f32 / phone.glass().w;
            let [left, right] = phone.edges().map(|v| v * k);
            return [left, 0.0, w as f32 - left - right, h as f32];
        }
        let left = (self.ui.map_shape().w as f32).min(w as f32 / 2.0);
        [left, 0.0, w as f32 - left, h as f32]
    }

    /// The cell under a point of the view, also on the small map; none under the interface.
    fn shown_cell(&self, x: f32, y: f32) -> Option<Pos> {
        if let Some(p) = self.cell_on_map(x, y) {
            return Some(p);
        }
        let (w, h) = self.ui.screen;
        self.pick(x, y, w, h).filter(|_| !self.ui.covers(x, y))
    }

    /// Shows the allies a point of the view. False if there is nothing to show, or it would be
    /// too much.
    pub(crate) fn give_signal(&mut self, signal: Signal, (x, y): (f32, f32)) -> bool {
        if self.looked.is_some() {
            return false;
        }
        let at = self.shown_cell(x, y).and_then(|p| Some([u16::try_from(p.x).ok()?, u16::try_from(p.y).ok()?]));
        if let Session::Replay(v) = &mut self.session {
            let on = crate::options::on("signals");
            return at.filter(|_| on).is_some_and(|at| v.point(self.place, signal, at));
        }
        let Some(orders) = at.and_then(|at| self.signs.all.give(self.player, signal, at)) else { return false };
        self.session.signal(self.player, orders);
        true
    }

    /// What shows a place goes down, or up: a short press gives the plain signal, a long one what was
    /// chosen in the wheel meanwhile.
    pub(crate) fn signal_key(&mut self, down: bool, by: By) {
        if self.session.is_replay() {
            // (whoever watches with others can only show them the plain ones: there is nothing to choose)
            if down {
                self.give_signal(Signal::Look, self.cursor);
            }
        } else if down {
            self.open_wheel(self.cursor, by, Signal::Look);
        } else {
            self.close_wheel();
        }
    }

    fn open_wheel(&mut self, at: (f32, f32), by: By, plain: Signal) {
        let (w, h) = self.ui.screen;
        let size = match by {
            By::Finger => {
                let density = crate::home::folders::density() / self.stretched.max(0.1);
                wusel_players::fingers::side(density, (w as f32, h as f32), crate::ui::fingers::LEAST) as f32
            }
            By::Key | By::Pad => 46.0 * signals::scale(h as f32),
        };
        // (on the small map, too: there it stands beside the place)
        self.signs.wheel = self.shown_cell(at.0, at.1).map(|_| Wheel::new(at, self.open_land((w, h)), size, by, plain));
    }

    /// Gives what is chosen in the wheel. False: there is none.
    pub(crate) fn close_wheel(&mut self) -> bool {
        let Some(wheel) = self.signs.wheel.take() else { return false };
        if wheel.by == By::Finger {
            self.fingers.disarm();
        }
        self.give_signal(wheel.chosen(), wheel.at);
        true
    }

    /// The same when a finger lifts, and only for that.
    pub(crate) fn close_wheel_of_finger(&mut self) -> bool {
        self.signs.wheel.as_ref().is_some_and(|w| w.by == By::Finger) && self.close_wheel()
    }

    /// Nothing is given.
    pub(crate) fn drop_wheel(&mut self) {
        self.signs.wheel = None;
    }

    /// Whether a finger that rests there opens the wheel: it has taken a signal into its hand before.
    pub(crate) fn may_wheel(&self, x: f32, y: f32) -> bool {
        !self.session.is_replay() && self.fingers.armed().is_some() && self.shown_cell(x, y).is_some()
    }

    /// Before every picture, as [`Self::turn_ring`]. True: there is a wheel.
    pub(super) fn turn_wheel(&mut self, held: Option<(f32, f32)>, now: (f32, f32)) -> bool {
        if self.signs.wheel.is_none()
            && let (Some(at), Some(signal)) = (held, self.fingers.armed())
            && self.may_wheel(at.0, at.1)
        {
            self.open_wheel(at, By::Finger, signal);
        }
        let Some(wheel) = &mut self.signs.wheel else { return false };
        match (wheel.by, held) {
            // a second finger came
            (By::Finger, None) => self.signs.wheel = None,
            (By::Finger, Some(_)) => wheel.point(now),
            (By::Key, _) => wheel.point(self.cursor),
            (By::Pad, _) => {}
        }
        self.signs.wheel.is_some()
    }

    /// The stick of a controller points into the wheel. False: it has none open.
    pub(super) fn point_wheel(&mut self, x: f32, y: f32) -> bool {
        let Some(wheel) = self.signs.wheel.as_mut().filter(|w| w.by == By::Pad) else { return false };
        wheel.turn(x, y);
        true
    }

    /// The same, as long as it is to be seen.
    pub(super) fn wheels_with_pad(&self) -> bool {
        self.signs.wheel.as_ref().is_some_and(|w| w.by == By::Pad && w.is_shown())
    }

    /// Over everything else, with the name of what is chosen.
    pub(super) fn draw_wheel(&mut self, gpu: &Gpu, w: u32) {
        let Some(wheel) = self.signs.wheel.as_ref().filter(|w| w.is_shown()) else { return };
        let pictures = self.signs.pictures.get_or_insert_with(|| Pictures::new(gpu, &mut self.sprites.atlas));
        pictures.draw_wheel(&mut self.ui_batch, wheel);
        let (name, [x, top, bottom]) = wheel.name();
        let [wide, high] = self.ui.name_size(&name);
        let y = if top - high >= 0.0 { top - high } else { bottom };
        let left = (x - wide / 2.0).min(w as f32 - wide).max(0.0);
        self.ui.draw_name((&gpu.device, &gpu.queue), &mut self.sprites, &mut self.ui_batch, &name, [left.round(), y.round()]);
    }

    /// The key for drawing on the map goes down, or up.
    pub fn draw_key(&mut self, on: bool) {
        if on {
            self.signs.draws = true;
            self.draw_to(self.cursor);
        } else if std::mem::take(&mut self.signs.draws) {
            self.lift_pencil(true);
        }
    }

    /// The same with one press for each.
    pub(super) fn turn_draw_key(&mut self) {
        self.draw_key(!self.signs.draws);
    }

    fn draw_to(&mut self, (x, y): (f32, f32)) {
        // (every other place is enough for a line)
        const STEP: u16 = 2;
        if self.looked.is_some() || matches!(self.session, Session::Replay(_)) {
            return;
        }
        let at = self.shown_cell(x, y).and_then(|p| Some([u16::try_from(p.x).ok()?, u16::try_from(p.y).ok()?]));
        let Some(at) = at else { return };
        let color = crate::table::color(self.session.running(), self.player);
        for order in self.signs.lines.draw(self.player, color, at, STEP) {
            self.session.command(self.player, order);
        }
    }

    fn lift_pencil(&mut self, may_clear: bool) {
        for order in self.signs.lines.lift(self.player, may_clear) {
            self.session.command(self.player, order);
        }
    }

    /// Once per frame: what the key and the fingers draw.
    fn draw_on(&mut self) {
        for stroke in self.fingers.strokes() {
            match stroke {
                Stroke::To([x, y]) => self.draw_to((x, y)),
                Stroke::Up => self.lift_pencil(true),
                Stroke::Away => self.lift_pencil(false),
            }
        }
        if self.signs.draws {
            self.draw_to(self.cursor);
        }
    }

    /// What somebody has in hand who tries things ([`crate::lab`]) goes to a point of the view.
    /// False: they have nothing, or there is no land.
    pub fn put_here(&mut self, x: f32, y: f32) -> bool {
        if !self.session.is_armed() || self.cell_on_map(x, y).is_some() {
            return false;
        }
        let Some(p) = self.shown_cell(x, y) else { return false };
        let (Ok(x), Ok(y)) = (u16::try_from(p.x), u16::try_from(p.y)) else { return false };
        if let Some(mut time) = self.session.timeline(&mut self.net.local_paused) {
            time.put([x, y]);
        }
        true
    }

    /// They have nothing in hand any more. False: they had nothing.
    pub fn put_away(&mut self) -> bool {
        let armed = self.session.is_armed();
        if let Some(mut time) = self.session.timeline(&mut self.net.local_paused).filter(|_| armed) {
            time.put_away();
        }
        armed
    }

    /// One step back in the panel for trying things. False: it is not open.
    pub fn leave_things(&mut self) -> bool {
        let there = self.session.is_trying();
        there && self.session.timeline(&mut self.net.local_paused).is_some_and(|mut time| time.step_back())
    }

    /// The buttons for fingers, as they are now.
    pub fn lay_fingers(&mut self) {
        let has = self.touch_ui && !self.ui.on_phone && crate::options::on("touch_buttons");
        let there = There { minute: has && self.may_skip(), view: has.then_some(self.select_mode), signals: self.has_signal_button("signals"), pencil: self.has_signal_button("map_drawing"), question: self.touch_ui && !self.ui.on_phone && !crate::flat::is_ours(), chat: None };
        let density = crate::home::folders::density() / self.stretched.max(0.1);
        let [x, y, w, h] = self.open_land(self.ui.screen);
        // (below the bar of a replay, if that reaches so far to the right)
        let [right, below] = self.reach;
        for top in [0.0, below] {
            self.ui.fingers = self.fingers.lay(there, [x, y + top, w, h - top], density, crate::ui::fingers::LEAST).to_vec();
            if !self.ui.fingers.iter().any(|b| (b.at[0] as f32) < right && (b.at[1] as f32) < below) {
                break;
            }
        }
        self.ui.help_at = self.fingers.question();
        let (w, h) = self.ui.screen;
        // (also for whoever wants no buttons)
        self.ui.script.finger = match self.touch_ui {
            true => wusel_players::fingers::side(density, (w as f32, h as f32), 0.0) as f32,
            false => 0.0,
        };
    }

    /// A finger on the view, in the game's pixels: whether it is on one of the buttons, and which
    /// one it has pressed. (While one finger draws, [`Self::press_pencil`] comes next.)
    pub fn press_button(&mut self, t: &Touch) -> Option<Option<Key>> {
        let (x, y) = (t.location.x as f32, t.location.y as f32);
        // (windows are above them)
        if t.phase == TouchPhase::Started && self.ui.covers(x, y) {
            return None;
        }
        let pressed = self.fingers.press(t);
        match pressed {
            Some(Some(Key::Zoom)) => self.look_from(1.0),
            Some(Some(Key::Drag)) => self.select_mode = !self.select_mode,
            _ => {}
        }
        pressed
    }

    /// While one finger draws: `None` if this one does not, or what is to be done with it instead
    /// ([`crate::fingers::Fingers::draw`]).
    pub fn press_pencil(&mut self, t: &Touch) -> Option<Vec<Touch>> {
        let (x, y) = (t.location.x as f32, t.location.y as f32);
        // (the small map moves the view as ever)
        if t.phase == TouchPhase::Started && (self.ui.covers(x, y) || self.cell_on_map(x, y).is_some()) {
            return None;
        }
        self.fingers.draw(t)
    }

    /// The land was tapped or clicked after a signal was chosen with the button.
    pub fn signal_chosen(&mut self, x: f32, y: f32) -> bool {
        let Some(signal) = self.fingers.armed() else { return false };
        if self.shown_cell(x, y).is_none() {
            return false;
        }
        self.fingers.disarm();
        self.give_signal(signal, (x, y));
        true
    }

    /// The allies whose signals can be switched off.
    pub fn mates(&self) -> Vec<String> {
        let here: Vec<u8> = self.company.iter().map(|c| c.0).chain([self.player]).collect();
        signals::mates(self.session.running(), self.session.player_names(), &here)
    }

    /// Fingers were used here, and there is somebody who could see a signal, or a line.
    fn has_signal_button(&self, option: &str) -> bool {
        if !self.touch_ui || self.ui.on_phone || !crate::options::on(option) {
            return false;
        }
        if let Session::Replay(v) = &self.session {
            return option == "signals" && !v.company().is_empty();
        }
        let m = self.session.running();
        let mut others = self.session.player_names().into_keys().chain(self.company.iter().map(|c| c.0));
        others.any(|p| p != self.player && m.are_allies(self.player, p))
    }

    /// Once per frame: what has come.
    pub(super) fn look_for_signals(&mut self) {
        self.draw_on();
        let dt = self.signs.last.replace(Instant::now()).map_or(0.0, |t| t.elapsed().as_secs_f32());
        if let Session::Replay(v) = &mut self.session {
            // (each view of this screen gets them all)
            for p in v.points(self.place) {
                self.signs.all.show(p.signal, p.at, crate::along::color(p.who));
                if self.audio.is_heard() && signals::may_sound() {
                    self.audio.signal(signals::sound_of(p.signal));
                }
                if !v.is_here(p.who) {
                    let at = Pos::new(p.at[0].into(), p.at[1].into());
                    self.ui.push_signal(signals::line(p.signal, v.name_of(p.who)), at, 0);
                }
            }
        }
        let viewer = self.viewer();
        let m = self.session.running();
        let names = || {
            let mut names: BTreeMap<u8, String> = self.session.player_names().into_iter().collect();
            names.extend(self.company.iter().cloned());
            names
        };
        self.signs.lines.look(m, dt.min(1.0), names);
        let new = self.signs.all.look(m, dt.min(1.0), names);
        if new.is_empty() {
            return;
        }
        let names = names();
        let shown = |from: u8| viewer.is_none_or(|v| m.is_shown(from, v));
        let mut lines = Vec::new();
        for n in new {
            let (s, seen) = (n.shown, shown(n.shown.player));
            // (the first view makes the sounds for the others at this screen)
            let heard = seen || self.company.iter().any(|c| m.is_shown(s.player, c.0));
            if heard && self.audio.is_heard() && signals::may_sound() {
                self.audio.signal(signals::sound_of(s.signal));
            }
            if seen && !n.own {
                let who = names.get(&s.player).cloned().unwrap_or_else(|| tr!("player-number", n = s.player.to_string().as_str()));
                lines.push((signals::line(s.signal, &who), Pos::new(s.at[0].into(), s.at[1].into()), s.player));
            }
        }
        for (text, at, from) in lines {
            self.ui.push_signal(text, at, from);
        }
    }

    /// What the scripts of the map and of modes have said.
    pub(super) fn listen_to_scripts(&mut self) {
        for text in crate::told::faults(&mut self.session) {
            self.ui.push_message(text, None, true);
        }
        let viewer = [self.viewer()];
        let names = || {
            let mut names: BTreeMap<u8, String> = self.session.player_names().into_iter().collect();
            names.extend(self.company.iter().cloned());
            names
        };
        let place = |at: [u16; 2]| Pos::new(at[0].into(), at[1].into());
        for (_, told) in self.ear.listen(self.session.running(), &viewer, names) {
            match told {
                crate::told::Told::Line { text, at, is_error } => self.ui.push_message(text, at.map(place), is_error),
                crate::told::Told::Look(at) => self.center_on(place(at)),
                crate::told::Told::Point(at) => self.point_out(place(at), signals::STAY),
            }
        }
    }

    /// A script shows a place to whoever looks here, for so many seconds.
    pub(crate) fn point_out(&mut self, at: Pos, stay: f32) {
        let viewer = self.viewer();
        self.signs.all.point(viewer, [at.x as u16, at.y as u16], stay);
        if self.audio.is_heard() && signals::may_sound() {
            self.audio.signal(signals::sound_of(Signal::Look));
        }
    }

    /// On the land, under the interface.
    pub(super) fn draw_signals(&mut self, gpu: &Gpu, (w, h): (u32, u32)) {
        if self.signs.all.is_empty() && self.signs.lines.is_empty() {
            return;
        }
        let (viewer, land) = (self.viewer(), self.open_land((w, h)));
        let mut open = land;
        // (the arrows at the edge stay above the messages)
        open[3] = self.ui.messages_top().map_or(open[3], |y| y.clamp(open[3] / 2.0, open[3]));
        let eye = Eye::new(&self.solid, self.over_land(w, h), (w, h));
        let pictures = self.signs.pictures.get_or_insert_with(|| Pictures::new(gpu, &mut self.sprites.atlas));
        let m = self.session.running();
        let world = &self.session.game().world;
        let spot = |at: [u16; 2]| {
            eye.place(world, Some(Pos::new(at[0].into(), at[1].into())).filter(|p| world.inside(*p))?, 0.0)
        };
        let zoom = self.camera.zoom;
        let lines: Vec<_> = self.signs.lines.of(m, viewer).flat_map(|l| l.ink(zoom, spot)).collect();
        pictures.draw_lines(&mut self.ui_batch, &lines, land, signals::scale(h as f32));
        let all = self.signs.all.of(m, viewer).map(|s| (s, spot(s.shown.at)));
        pictures.draw(&mut self.ui_batch, all, open, signals::scale(h as f32), 0.0);
    }

    /// On the small map, under its frame: also where the player is attacked.
    pub(super) fn mark_signals(&mut self, gpu: &Gpu) {
        let g = self.session.game();
        let m = self.session.running();
        let shows = crate::options::on("attack_marks") && self.viewer() == Some(self.player);
        let attacks: Vec<(Pos, f32)> = if shows { self.mil.attacks(g.tick).collect() } else { Vec::new() };
        if !attacks.is_empty() || !self.signs.lines.is_empty() {
            self.signs.pictures.get_or_insert_with(|| Pictures::new(gpu, &mut self.sprites.atlas));
        }
        let Some(pictures) = &self.signs.pictures else { return };
        // (closer than the points of the map's picture they need not be)
        let step = u16::try_from(g.world.w / 200).unwrap_or(1).max(1);
        for line in self.signs.lines.of(m, self.viewer()) {
            for at in line.places(step) {
                for spot in self.spots_on_maps(Pos::new(at[0].into(), at[1].into())) {
                    pictures.draw_dot(&mut self.ui_batch, line.color, spot);
                }
            }
        }
        for (at, age) in attacks {
            for spot in self.spots_on_maps(at) {
                pictures.draw_mark(&mut self.ui_batch, ATTACK, age, spot);
            }
        }
        for s in self.signs.all.of(m, self.viewer()) {
            for spot in self.spots_on_maps(Pos::new(s.shown.at[0].into(), s.shown.at[1].into())) {
                pictures.draw_mark(&mut self.ui_batch, s.color, s.age, spot);
            }
        }
    }

    /// The same on the small map of a phone, which is drawn with the rest of its interface: where, how large, which colour.
    pub(super) fn marks_on_map(&self) -> Vec<([f32; 2], f32, [u8; 4])> {
        let (g, m, map) = (self.session.game(), self.session.running(), self.ui.map_shape());
        let spot = |[x, y]: [u16; 2]| map.spot(self.land_size(), Pos::new(x.into(), y.into()));
        let solid = |[r, g, b]: [u8; 3]| [r, g, b, 255];
        let step = u16::try_from(g.world.w / 200).unwrap_or(1).max(1);
        let mut all = Vec::new();
        for line in self.signs.lines.of(m, self.viewer()) {
            all.extend(line.places(step).into_iter().map(|at| (spot(at), 4.0, solid(line.color))));
        }
        // (they beat, or nobody sees them among all the others)
        let beat = |age: f32| 12.0 + 12.0 * (1.0 - (age / 1.2).fract());
        if crate::options::on("attack_marks") && self.viewer() == Some(self.player) {
            all.extend(self.mil.attacks(g.tick).map(|(p, age)| (map.spot(self.land_size(), p), beat(age), solid(ATTACK))));
        }
        all.extend(self.signs.all.of(m, self.viewer()).map(|s| (spot(s.shown.at), beat(s.age), solid(s.color))));
        all
    }

    /// For pictures without a window: the signals are so many seconds old.
    pub fn age_signals(&mut self, seconds: f32) {
        self.signs.all.grow(seconds);
        self.signs.last = None;
    }
}

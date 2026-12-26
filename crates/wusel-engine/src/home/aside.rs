// SPDX-License-Identifier: GPL-3.0-or-later

//! The small window beside a building's panel that tells what is needed and made there. The match
//! goes on below it: only what somebody does on the window is for it, everything else is for the
//! match, and it tells of whatever building they choose next. In a split screen each person has
//! their own. (The large pages over a match, which have all events, are those of [`super::over`].)

use super::over::{self, Goal};
use super::{Home, Prepared};
use crate::gpu::Gpu;
use crate::scene::Scene;
use crate::table::Play;
use crate::{Running, upscale};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use wusel_gpu::kept::Kept;
use wusel_input::cover::Done;
use wusel_match::GameId;
use wusel_menu::world::Chains;
use wusel_ui::geom::Rect;

/// Seconds between two looks at what somebody has open now, and at what has come from elsewhere.
const LOOK: f32 = 1.0 / 15.0;

/// Whose it is: a person at this screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    /// A view of Settlers IV.
    View(usize),
    /// A seat of the table that has the window to itself.
    Table(usize),
    /// A seat of the table beside the scene.
    Beside(usize),
}

/// What they have before them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Theirs {
    /// Their part of the window: x, y, width and height in pixels.
    pub part: [u32; 4],
    /// The building whose window or panel is open: the name of its kind in the rules, and where that
    /// is in the window.
    pub house: Option<(String, [f32; 4])>,
}

struct Aside {
    who: Who,
    part: [u32; 4],
    /// What it tells of, and the panel it stands beside, in pixels of their part.
    house: String,
    panel: Rect,
    /// What they had open the last time.
    seen: Option<(String, [f32; 4])>,
    /// Read in a thread.
    coming: Option<(Receiver<Prepared>, Box<Chains>, Option<GameId>)>,
    home: Option<Box<Home>>,
    /// Where it is, in pixels of the window.
    at: Option<Rect>,
    /// The mouse is on it, and the controller of the person whose it is.
    on: [bool; 2],
    /// Went down on it.
    held: Vec<MouseButton>,
    fingers: Vec<u64>,
    /// Somebody has done something with it since its last step.
    stirred: bool,
    /// Seconds since that step.
    since: f32,
    /// Its picture is out of date.
    stale: bool,
}

/// All of them at this screen.
#[derive(Default)]
pub(crate) struct Asides {
    all: Vec<Aside>,
    /// Seconds until somebody looks again at what is open.
    wait: f32,
    /// What they look like; it is drawn again only if something on them changes.
    picture: Option<Kept>,
    /// How often that was.
    pub drawn: u32,
    size: (u32, u32),
    /// The tables know where they are.
    laid: bool,
}

fn within(part: [u32; 4], [x, y, w, h]: [f32; 4]) -> Rect {
    Rect::new(x - part[0] as f32, y - part[1] as f32, w, h)
}

impl Aside {
    fn show(&mut self, house: Option<String>) {
        if let Some(house) = &house {
            self.house.clone_from(house);
        }
        if let Some(home) = &mut self.home {
            home.menu.follow_house(&mut home.ui, house.as_deref(), self.panel);
            self.stirred = true;
        }
    }

    /// Another building, or its panel is elsewhere.
    fn follow(&mut self, now: Theirs) {
        if now.part != self.part {
            self.part = now.part;
            (self.stirred, self.stale) = (true, true);
        }
        let before = std::mem::replace(&mut self.seen, now.house);
        let Some((house, at)) = self.seen.clone().filter(|h| before.as_ref() != Some(h)) else { return };
        self.panel = within(self.part, at);
        let other = before.is_none_or(|b| b.0 != house);
        self.show(other.then_some(house));
    }

    /// What was read may be there now. False: nothing comes any more.
    fn look(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) -> bool {
        let ready = match self.coming.as_ref().map(|c| c.0.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return true,
            Some(Err(TryRecvError::Disconnected)) => return false,
            Some(Ok(ready)) => ready,
        };
        let Some((_, all, game)) = self.coming.take() else { return false };
        match Home::with(gpu, format, (self.part[2], self.part[3]), false, ready) {
            Ok(mut home) => {
                let Rect { x, y, w, h } = self.panel;
                home.over_match(Goal::Chains { all, house: Some(self.house.clone()), part: over::WHOLE, beside: [x, y, w, h] }, game);
                // (they are the match's as long as it goes on)
                home.input.devices.set_pads(false);
                (self.home, self.stirred, self.stale) = (Some(Box::new(home)), true, true);
                true
            }
            Err(e) => {
                log::warn!("no window about a building: {e:#}");
                false
            }
        }
    }

    fn tell(&mut self, event: &WindowEvent) {
        if let Some(home) = &mut self.home {
            home.window_event(&over::moved(event, self.part));
            self.stirred = true;
        }
    }

    fn contains(&self, at: PhysicalPosition<f64>) -> bool {
        self.at.is_some_and(|r| r.contains(at.x as f32, at.y as f32))
    }
}

/// What becomes of one.
enum Next {
    Stays,
    Goes,
    /// Somebody wants to see all chains.
    Grows,
}

impl Asides {
    pub fn clear(&mut self) {
        self.all.clear();
    }

    /// There is nothing to be done for them.
    pub fn is_idle(&self) -> bool {
        self.all.is_empty() && !self.laid
    }

    /// All that were asked for are to be seen.
    pub fn is_ready(&self) -> bool {
        self.all.iter().all(|a| a.at.is_some())
    }

    pub fn is_open(&self, who: Who) -> bool {
        self.all.iter().any(|a| a.who == who)
    }

    /// Somebody asks about a building whose panel is there; if they do it again, the window goes.
    /// `all`: the chains of goods of their match, their own first.
    pub fn ask(&mut self, who: Who, now: Theirs, (house, at): (String, [f32; 4]), all: Chains, game: Option<GameId>) {
        let panel = within(now.part, at);
        if let Some(n) = self.all.iter().position(|a| a.who == who) {
            if self.all[n].house == house {
                self.all.remove(n);
            } else {
                self.all[n].panel = panel;
                self.all[n].show(Some(house));
            }
            return;
        }
        let part = now.part;
        let goal = Goal::Chains { all: all.into(), house: Some(house.clone()), part: over::WHOLE, beside: at };
        let under = goal.under(game);
        let Goal::Chains { all, .. } = goal else { return };
        let (to, from) = channel();
        std::thread::spawn(move || to.send(Home::prepare_settings((part[2], part[3]), under)));
        self.all.push(Aside {
            who,
            part,
            house,
            panel,
            seen: now.house,
            coming: Some((from, all, game)),
            home: None,
            at: None,
            on: [false; 2],
            held: Vec::new(),
            fingers: Vec::new(),
            stirred: false,
            since: 0.0,
            stale: true,
        });
    }

    /// Before a picture of the match. `look`: what somebody has before them now; nothing, if they are
    /// gone. What comes back needs all the room of its person from now on.
    pub fn step(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, size: (u32, u32), dt: f32, mut look: impl FnMut(Who) -> Option<Theirs>) -> Option<(Box<Home>, [u32; 4])> {
        self.wait -= dt;
        let looks = self.wait <= 0.0 || self.size != size;
        (self.wait, self.size) = (if looks { LOOK } else { self.wait }, size);
        let mut large = None;
        self.all.retain_mut(|a| {
            if looks {
                let Some(now) = look(a.who) else { return false };
                a.follow(now);
            }
            if !a.look(gpu, format) {
                return false;
            }
            match a.step(dt) {
                Next::Stays => true,
                Next::Goes => false,
                Next::Grows => {
                    large = a.home.take().map(|h| (h, a.part));
                    false
                }
            }
        });
        large
    }

    /// Over the picture of the match.
    pub fn draw(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32)) {
        let there = |a: &&mut Aside| a.at.is_some();
        if !self.all.iter_mut().any(|a| there(&a)) {
            self.picture = None;
            return;
        }
        let kept = self.picture.get_or_insert_with(|| Kept::new(gpu, format));
        if !kept.fits(size) || self.all.iter().any(|a| a.stale) {
            let view = kept.begin(gpu, size);
            for a in self.all.iter_mut().filter(there) {
                a.stale = false;
                if let Some(home) = &mut a.home {
                    home.render_in(gpu, &view, a.part);
                }
            }
            self.drawn += 1;
        }
        // (what is said about a button may stand beside the window)
        let parts = self.all.iter().filter(|a| a.at.is_some()).map(|a| {
            let [x, y, w, h] = a.part;
            let r = a.home.as_ref().map_or(Rect::default(), |h| h.painted).shift(x as f32, y as f32);
            let r = r.cut(&Rect::new(x as f32, y as f32, w as f32, h as f32));
            let (left, top) = (r.x.floor(), r.y.floor());
            [left as u32, top as u32, (r.right().ceil() - left) as u32, (r.bottom().ceil() - top) as u32]
        });
        kept.lay(gpu, target, &parts.collect::<Vec<_>>());
    }

    /// Where theirs is, in pixels of the window.
    pub fn place(&self, who: Who) -> Option<[f32; 4]> {
        self.all.iter().find(|a| a.who == who)?.at.map(|r| [r.x, r.y, r.w, r.h])
    }

    /// The one that the mouse, or somebody's controller, points at in the scene.
    fn pointed(&self) -> Option<&Home> {
        self.all.iter().find(|a| a.on.contains(&true)).and_then(|a| a.home.as_deref())
    }

    /// An event of the window; `of`: it is one of this person's controller. True: it was for one of
    /// them alone. (A table looks itself at what is done with a mouse, see [`Self::done`].)
    pub fn event(&mut self, event: &WindowEvent, of: Option<Who>) -> bool {
        let hand = usize::from(of.is_some());
        let mouse = |a: &&mut Aside| matches!(a.who, Who::View(_)) && of.is_none_or(|w| w == a.who);
        match event {
            WindowEvent::Touch(t) => {
                for a in &mut self.all {
                    let held = a.fingers.iter().position(|id| *id == t.id);
                    match (t.phase, held) {
                        (TouchPhase::Started, _) if a.contains(t.location) => a.fingers.push(t.id),
                        (TouchPhase::Moved, Some(_)) => {}
                        (TouchPhase::Ended | TouchPhase::Cancelled, Some(n)) => drop(a.fingers.remove(n)),
                        _ => continue,
                    }
                    a.tell(event);
                    return true;
                }
                false
            }
            WindowEvent::CursorMoved { position, .. } => {
                for a in self.all.iter_mut().filter(mouse) {
                    let on = a.contains(*position);
                    if std::mem::replace(&mut a.on[hand], on) || on || !a.held.is_empty() {
                        a.tell(event);
                    }
                }
                false
            }
            WindowEvent::CursorLeft { .. } => {
                for a in self.all.iter_mut().filter(|a| a.on[0]) {
                    a.on[0] = false;
                    a.tell(event);
                }
                false
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed;
                let its = |a: &Aside| if down { a.on[hand] } else { a.held.contains(button) };
                let Some(a) = self.all.iter_mut().filter(mouse).find(|a| its(a)) else { return false };
                a.held.retain(|b| b != button);
                if down {
                    a.held.push(*button);
                }
                if *button == MouseButton::Left {
                    a.tell(event);
                }
                true
            }
            WindowEvent::MouseWheel { .. } => {
                let Some(a) = self.all.iter_mut().filter(mouse).find(|a| a.on[hand]) else { return false };
                a.tell(event);
                true
            }
            _ => false,
        }
    }

    /// Somebody at a table did something on theirs.
    pub fn done(&mut self, who: Who, done: Done) {
        let device_id = DeviceId::dummy();
        let event = match done {
            Done::Back => return self.back(Some(who), None).then_some(()).unwrap_or_default(),
            Done::Moved(x, y) => WindowEvent::CursorMoved { device_id, position: PhysicalPosition::new(x.into(), y.into()) },
            Done::Click { down } => {
                let state = if down { ElementState::Pressed } else { ElementState::Released };
                WindowEvent::MouseInput { device_id, state, button: MouseButton::Left }
            }
            Done::Wheel(steps) => WindowEvent::MouseWheel { device_id, delta: MouseScrollDelta::LineDelta(0.0, steps), phase: TouchPhase::Moved },
        };
        if let Some(a) = self.all.iter_mut().find(|a| a.who == who) {
            a.tell(&event);
        }
    }

    /// The key that leads back everywhere closes one: that of this person. Whose key it is may not be
    /// known: then the one in the part of the window where the `mouse` is, or the last one.
    pub fn back(&mut self, who: Option<Who>, mouse: Option<(f64, f64)>) -> bool {
        let of_mouse = |a: &Aside| {
            let [x, y, w, h] = a.part.map(f64::from);
            mouse.is_some_and(|m| m.0 >= x && m.1 >= y && m.0 < x + w && m.1 < y + h)
        };
        let n = match who {
            Some(who) => self.all.iter().position(|a| a.who == who),
            None => self.all.iter().position(of_mouse).or(self.all.len().checked_sub(1)),
        };
        n.map(|n| self.all.remove(n)).is_some()
    }

    /// The tables have to know where theirs are.
    pub fn lay_over(&mut self, seats: impl Iterator<Item = Who>, mut tell: impl FnMut(Who, Option<[f32; 4]>)) {
        seats.for_each(|who| tell(who, self.place(who)));
        self.laid = !self.all.is_empty();
    }
}

impl Aside {
    fn step(&mut self, dt: f32) -> Next {
        self.since += dt;
        let Some(home) = &mut self.home else { return Next::Stays };
        // (what comes from elsewhere can wait a moment)
        if !self.stirred && f64::from(self.since) < home.due().min(LOOK.into()) {
            return Next::Stays;
        }
        // (it has nothing to do that a match does not have already)
        home.frame(self.since.min(1.0), (self.part[2], self.part[3]));
        (self.since, self.stirred) = (0.0, false);
        if home.is_done() {
            return Next::Goes;
        }
        let Some(at) = home.menu.house_window(&home.ui) else { return Next::Grows };
        let at = Some(at.shift(self.part[0] as f32, self.part[1] as f32));
        self.stale |= at != self.at || home.due() <= 0.0;
        self.at = at;
        Next::Stays
    }
}

/// What somebody at a table has open.
pub(crate) fn at_table(t: &Play, seat: usize) -> Option<Theirs> {
    t.open_house(seat).map(|(part, house)| Theirs { part, house })
}

/// The same in a view of Settlers IV, which is this part of the window.
pub(crate) fn at_scene(sc: &Scene, part: [u32; 4]) -> Theirs {
    let k = upscale::factor(part[3]);
    let house = sc.ui.house().and_then(|(kind, [x, y, w, h])| {
        let at = [part[0] as f32 + x * k, part[1] as f32 + y * k, w * k, h * k];
        Some((crate::ui::rule_name(kind)?, at))
    });
    Theirs { part, house }
}

/// What they have before them; nothing: nobody is there any more.
fn theirs(r: &mut Running, who: Who) -> Option<Theirs> {
    match who {
        Who::Table(seat) => at_table(r.table.as_ref()?, seat),
        Who::Beside(seat) => {
            let (b, sc) = (r.beside.as_mut()?, r.scene.as_mut()?);
            b.with(sc, |play, _| at_table(play, seat))
        }
        Who::View(n) => {
            let part = *r.layout().views.get(n)?;
            let sc = if n == 0 { r.scene.as_ref() } else { r.views.get(n - 1).map(|v| &v.scene) };
            sc.map(|sc| at_scene(sc, part))
        }
    }
}

/// Somebody (`who`, for `player`, counted from 1) asks about a building; `at`: where its panel is in the
/// window. False: no panel tells of it, so all chains are what they want to see.
pub(crate) fn ask(r: &mut Running, who: Who, player: u8, house: Option<&str>, at: [f32; 4]) -> bool {
    let Some(house) = house.filter(|_| at[2] > 0.0) else { return false };
    let Some(now) = theirs(r, who) else { return false };
    let Some(m) = over::session(r).map(|s| s.running()) else { return false };
    let game = m.games().first().copied();
    // (whoever has it open knows all this)
    let all = if r.asides.is_open(who) { Chains::default() } else { super::chains::of_match(m, player) };
    r.asides.ask(who, now, (house.to_owned(), at), all, game);
    r.window.request_redraw();
    true
}

/// Before each picture of the match, `dt` seconds after the last one.
pub(crate) fn frame(r: &mut Running, dt: f32) {
    if r.asides.is_idle() {
        return;
    }
    let mut all = std::mem::take(&mut r.asides);
    let (gpu, format, size) = (r.gpu.clone(), r.format, (r.config.width, r.config.height));
    let large = all.step(&gpu, format, size, dt, |who| theirs(r, who));
    let seats = |t: Option<&Play>| 0..t.map_or(0, |t| t.seats.len());
    let of_table = seats(r.table.as_ref()).map(Who::Table);
    let beside = seats(r.beside.as_ref().map(|b| &b.play)).map(Who::Beside);
    all.lay_over(of_table.chain(beside), |who, at| match who {
        Who::Table(seat) => r.table.iter_mut().for_each(|t| t.lay_over(seat, at)),
        Who::Beside(seat) => r.beside.iter_mut().for_each(|b| b.play.lay_over(seat, at)),
        Who::View(_) => {}
    });
    r.asides = all;
    if let Some((home, part)) = large {
        over::take_up(r, home, part);
    }
}

/// Over the picture of the match.
pub(crate) fn draw(r: &mut Running, view: &wgpu::TextureView) {
    let size = (r.config.width, r.config.height);
    r.asides.draw(&r.gpu, r.format, view, size);
}

/// The one that the pointer of the scene is on.
pub(crate) fn pointed(r: &Running) -> Option<&Home> {
    r.scene.as_ref().and_then(|_| r.asides.pointed())
}

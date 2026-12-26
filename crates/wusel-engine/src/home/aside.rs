// SPDX-License-Identifier: GPL-3.0-or-later

//! The small window beside a building's panel that tells what is needed and made there. The match
//! goes on below it: only what somebody does on the window is for it, everything else is for the
//! match, and it tells of whatever building they choose next. In a split screen each person has
//! their own. (The large pages over a match, which have all events, are those of [`super::over`].)

use super::chains::{Nameless, nameless};
use super::over::{self, Goal};
use super::{Home, Prepared};
use crate::gpu::Gpu;
use crate::scene::Scene;
use crate::split::{Beside, Layout, View};
use crate::table::Play;
use crate::{Running, panel_size, split};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use wusel_gpu::kept::Kept;
use wusel_input::cover::{Done, What};
use wusel_match::{GameId, Match};
use wusel_menu::BESIDE;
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

/// The match and who is at this screen, in a window or for a picture.
pub(crate) struct Place<'a> {
    pub table: Option<&'a mut Play>,
    pub scene: Option<&'a mut Scene>,
    pub views: &'a [View],
    pub beside: Option<&'a mut Beside>,
    /// Of the window.
    pub size: (u32, u32),
}

/// What somebody has before them.
#[derive(Clone, Debug, PartialEq)]
struct Theirs {
    /// Their part of the window: x, y, width and height in pixels.
    part: [u32; 4],
    /// The building whose window or panel is open: the name of its kind in the rules, and where that
    /// is in the window.
    house: Option<(String, [f32; 4])>,
}

impl Place<'_> {
    fn running(&self) -> Option<&Match> {
        // (beside a scene the table has no match of its own)
        let session = self.table.as_ref().map(|t| &t.session).or(self.scene.as_ref().map(|s| &s.session));
        session.map(|s| s.running())
    }

    /// The building whose panel somebody has open.
    pub fn house(&mut self, who: Who) -> Option<String> {
        self.theirs(who)?.house.map(|h| h.0)
    }

    /// Nothing: nobody is there any more.
    fn theirs(&mut self, who: Who) -> Option<Theirs> {
        let at = |t: &Play, seat: usize| t.open_house(seat).map(|(part, house)| Theirs { part, house });
        match who {
            Who::Table(seat) => at(self.table.as_deref()?, seat),
            Who::Beside(seat) => {
                let (b, sc) = (self.beside.as_deref_mut()?, self.scene.as_deref_mut()?);
                b.with(sc, |play, _| at(play, seat))
            }
            Who::View(n) => {
                let first = self.scene.as_deref()?;
                let Layout { views, .. } = split::layout(self.views.len() + 1, self.beside.as_deref(), self.size.0, self.size.1);
                let part = *views.get(n)?;
                let sc = if n == 0 { first } else { &self.views.get(n - 1)?.scene };
                let k = panel_size::scale_of((part[2], part[3]));
                let house = sc.ui.house().and_then(|(kind, [x, y, w, h])| {
                    let at = [part[0] as f32 + x * k, part[1] as f32 + y * k, w * k, h * k];
                    Some((crate::ui::rule_name(kind)?, at))
                });
                Some(Theirs { part, house })
            }
        }
    }
}

/// Somebody asks about the building that is open before them.
struct Wanted {
    who: Who,
    /// Their player, counted from 1.
    player: u8,
    house: String,
}

/// What takes too long for a frame of the match, made in a thread.
struct Ready {
    pages: Prepared,
    all: Box<Chains>,
    /// For [`Asides::picture`], if that is not there yet.
    kept: Option<Kept>,
}

struct Aside {
    who: Who,
    part: [u32; 4],
    /// What it tells of, and the panel it stands beside, in pixels of their part.
    house: String,
    panel: Rect,
    /// What they had open the last time.
    seen: Option<(String, [f32; 4])>,
    coming: Option<(Receiver<Ready>, Option<GameId>)>,
    /// See [`Ready`].
    kept: Option<Kept>,
    home: Option<Box<Home>>,
    /// Where it is, in pixels of the window.
    at: Option<Rect>,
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

/// What becomes of one.
enum Next {
    Stays,
    Goes,
    /// Somebody wants to see all chains.
    Grows,
}

fn within(part: [u32; 4], [x, y, w, h]: [f32; 4]) -> Rect {
    Rect::new(x - part[0] as f32, y - part[1] as f32, w, h)
}

impl Aside {
    /// `all`: the chains of goods of their match, their own first. `first`: nothing is there yet that
    /// lays all of them over it.
    fn new(w: Wanted, now: Theirs, all: Nameless, game: Option<GameId>, first: bool, gpu: Gpu, format: wgpu::TextureFormat) -> Self {
        let part = now.part;
        // (as if they asked at the left edge, should the panel have closed meanwhile)
        let panel = now.house.as_ref().map_or(Rect::new(0.0, part[3] as f32 * 0.25, 0.0, 0.0), |h| within(part, h.1));
        let (to, from) = channel();
        std::thread::spawn(move || {
            let all = Box::new(all.named());
            let pages = Home::prepare_settings((part[2], part[3]), over::under(&all, game)).with_paint(&gpu, format).small();
            to.send(Ready { pages, all, kept: first.then(|| Kept::new(&gpu, format)) })
        });
        Self {
            who: w.who,
            part,
            house: w.house,
            panel,
            seen: now.house,
            coming: Some((from, game)),
            kept: None,
            home: None,
            at: None,
            held: Vec::new(),
            fingers: Vec::new(),
            stirred: false,
            since: 0.0,
            stale: true,
        }
    }

    /// `house`: another one than before.
    fn show(&mut self, house: Option<String>) {
        if let Some(house) = &house {
            self.house.clone_from(house);
        }
        if let Some(home) = &mut self.home {
            home.menu.follow_house(&mut home.ui, house.as_deref(), self.panel);
            self.stirred = true;
        }
    }

    /// What they have before them now.
    fn follow(&mut self, now: Theirs) {
        if now.part != self.part {
            self.part = now.part;
            (self.stirred, self.stale) = (true, true);
        }
        let before = std::mem::replace(&mut self.seen, now.house);
        // (it stays when they close the panel)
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
        let game = self.coming.take().and_then(|c| c.1);
        let Ready { pages, all, kept } = ready;
        self.kept = kept;
        match Home::with(gpu, format, (self.part[2], self.part[3]), false, pages) {
            Ok(mut home) => {
                let Rect { x, y, w, h } = self.panel;
                // (without a panel all chains would come)
                let beside = [x, y, w.max(1.0), h];
                home.over_match(Goal::Chains { all, house: Some(self.house.clone()), part: over::WHOLE, beside }, game);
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

    fn step(&mut self, dt: f32) -> Next {
        self.since += dt;
        let Some(home) = &mut self.home else { return Next::Stays };
        // (what comes from elsewhere can wait a moment)
        if !self.stirred && f64::from(self.since) < home.due().min(LOOK.into()) {
            return Next::Stays;
        }
        // (what its pages ask the client for is nothing that can be done here)
        home.frame(self.since.min(1.0), (self.part[2], self.part[3]));
        (self.since, self.stirred) = (0.0, false);
        if home.is_done() {
            return Next::Goes;
        }
        if home.menu.page() != BESIDE {
            return Next::Grows;
        }
        let at = home.menu.house_window(&home.ui).map(|r| r.shift(self.part[0] as f32, self.part[1] as f32));
        self.stale |= at != self.at || home.due() <= 0.0;
        self.at = at;
        Next::Stays
    }

    fn tell(&mut self, event: &WindowEvent) {
        if let Some(home) = &mut self.home {
            home.window_event(&over::moved(event, self.part));
            self.stirred = true;
        }
    }

    /// Something a mouse does, with its pointer there.
    fn tell_at(&mut self, at: PhysicalPosition<f64>, event: &WindowEvent) {
        self.tell(&WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: at });
        self.tell(event);
    }

    fn contains(&self, at: PhysicalPosition<f64>) -> bool {
        self.at.is_some_and(|r| r.contains(at.x as f32, at.y as f32))
    }

    /// The pixels of the window that it needs: what is said about a button may stand beside it.
    fn painted(&self) -> [u32; 4] {
        let [x, y, w, h] = self.part.map(|v| v as f32);
        let all = self.home.as_ref().and_then(|h| h.painted).map_or(Rect::default(), |r| r.shift(x, y));
        let r = all.cut(&Rect::new(x, y, w, h));
        let (left, top) = (r.x.floor(), r.y.floor());
        [left as u32, top as u32, (r.right().ceil() - left) as u32, (r.bottom().ceil() - top) as u32]
    }
}

/// All of them at this screen.
#[derive(Default)]
pub(crate) struct Asides {
    all: Vec<Aside>,
    wanted: Vec<Wanted>,
    /// Seconds until somebody looks again at what is open.
    wait: f32,
    size: (u32, u32),
    /// What they look like; it is drawn again only if something on them changes.
    picture: Option<Kept>,
    /// How often that was.
    pub drawn: u32,
    /// Where the mouse is, and what the controllers of the views move.
    pointers: Vec<(Option<Who>, PhysicalPosition<f64>)>,
    /// The tables know of one.
    laid: bool,
}

impl Asides {
    pub fn clear(&mut self) {
        self.all.clear();
        self.wanted.clear();
    }

    /// Nothing is to be done for them.
    fn is_idle(&self) -> bool {
        self.all.is_empty() && self.wanted.is_empty() && !self.laid
    }

    /// Whether one is there to be seen, and nothing on it moves.
    pub fn is_still(&self) -> bool {
        self.all.first().is_some_and(|a| a.at.is_some() && a.home.as_ref().is_some_and(|h| !h.is_drawing() && h.due() > 0.0))
    }

    /// Somebody (for `player`, counted from 1) asks about the building whose panel they have open. If
    /// they do it again, the window goes.
    pub fn ask(&mut self, who: Who, player: u8, house: String) {
        self.wanted.push(Wanted { who, player, house });
    }

    fn open(&mut self, w: Wanted, gpu: &Gpu, format: wgpu::TextureFormat, on: &mut Place) {
        let Some(now) = on.theirs(w.who) else { return };
        if let Some(n) = self.all.iter().position(|a| a.who == w.who) {
            self.all[n].follow(now);
            match self.all[n].house == w.house {
                true => drop(self.all.remove(n)),
                false => self.all[n].show(Some(w.house)),
            }
            return;
        }
        let Some(m) = on.running() else { return };
        let (all, game) = (nameless(m, w.player), m.games().first().copied());
        self.all.push(Aside::new(w, now, all, game, self.picture.is_none(), gpu.clone(), format));
    }

    /// Before a picture of the match, `dt` seconds after the last one. What comes back needs all the
    /// room of its person from now on, which is this part of the window.
    pub fn frame(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, dt: f32, on: &mut Place) -> Option<(Box<Home>, [u32; 4])> {
        if self.is_idle() {
            return None;
        }
        self.wait -= dt;
        let looks = self.wait <= 0.0 || self.size != on.size;
        (self.wait, self.size) = (if looks { LOOK } else { self.wait }, on.size);
        let mut large = None;
        self.all.retain_mut(|a| {
            if looks {
                let Some(now) = on.theirs(a.who) else { return false };
                a.follow(now);
            }
            let there = a.home.is_some();
            if !a.look(gpu, format) {
                return false;
            }
            if a.home.is_some() != there {
                // (its first step is for the next frame: this one has waited enough)
                return true;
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
        for w in std::mem::take(&mut self.wanted) {
            self.open(w, gpu, format, on);
        }
        // the tables have to know what is not theirs
        let place = |who| self.all.iter().find(|a| a.who == who)?.at.map(|r| [r.x, r.y, r.w, r.h]);
        if let Some(t) = on.table.as_deref_mut() {
            (0..t.seats.len()).for_each(|seat| t.lay_over(seat, place(Who::Table(seat))));
        }
        if let Some(b) = on.beside.as_deref_mut() {
            (0..b.play.seats.len()).for_each(|seat| b.play.lay_over(seat, place(Who::Beside(seat))));
        }
        self.laid = !self.all.is_empty();
        large
    }

    /// Over the picture of the match.
    pub fn draw(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32)) {
        if self.all.iter().all(|a| a.at.is_none()) {
            self.picture = None;
            return;
        }
        let all = &mut self.all;
        let kept = self.picture.get_or_insert_with(|| all.iter_mut().find_map(|a| a.kept.take()).unwrap_or_else(|| Kept::new(gpu, format)));
        if !kept.fits(size) || self.all.iter().any(|a| a.stale) {
            let view = kept.begin(gpu, size);
            for a in &mut self.all {
                a.stale = false;
                if let (Some(home), Some(_)) = (&mut a.home, a.at) {
                    home.render_in(gpu, &view, a.part);
                }
            }
            self.drawn += 1;
        }
        let parts: Vec<_> = self.all.iter().filter(|a| a.at.is_some()).map(Aside::painted).collect();
        kept.lay(gpu, target, &parts);
    }

    /// The one that the mouse is on in a view of Settlers IV.
    fn pointed(&self) -> Option<&Home> {
        let at = self.pointers.iter().find(|p| p.0.is_none())?.1;
        self.all.iter().find(|a| matches!(a.who, Who::View(_)) && a.contains(at)).and_then(|a| a.home.as_deref())
    }

    /// An event of the window; `of`: one of this person's controller instead. True: it was for one of
    /// them alone. (A table looks itself at what is done with a mouse, see [`Self::done`].)
    pub fn event(&mut self, event: &WindowEvent, of: Option<Who>) -> bool {
        let before = self.pointers.iter().find(|p| p.0 == of).map(|p| p.1);
        let here = |a: &Aside| matches!(a.who, Who::View(_)) && of.is_none_or(|w| w == a.who);
        let under = |a: &Aside| here(a) && before.is_some_and(|at| a.contains(at));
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
                self.pointers.retain(|p| p.0 != of);
                self.pointers.push((of, *position));
                for a in &mut self.all {
                    if here(a) && (under(a) || a.contains(*position) || !a.held.is_empty()) {
                        a.tell(event);
                    }
                }
                // (the match sees where it is)
                false
            }
            WindowEvent::CursorLeft { .. } => {
                self.all.iter_mut().filter(|a| under(a)).for_each(|a| a.tell(event));
                self.pointers.retain(|p| p.0 != of);
                false
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let down = *state == ElementState::Pressed;
                let its = |a: &&mut Aside| if down { under(a) } else { here(a) && a.held.contains(button) };
                let (Some(a), Some(at)) = (self.all.iter_mut().find(its), before) else { return false };
                a.held.retain(|b| b != button);
                if down {
                    a.held.push(*button);
                }
                if *button == MouseButton::Left {
                    a.tell_at(at, event);
                }
                true
            }
            WindowEvent::MouseWheel { .. } => {
                let (Some(a), Some(at)) = (self.all.iter_mut().find(|a| under(a)), before) else { return false };
                a.tell_at(at, event);
                true
            }
            _ => false,
        }
    }

    /// Somebody at a table did something on theirs.
    pub fn done(&mut self, who: Who, done: Done) {
        let device_id = DeviceId::dummy();
        let event = match done.what {
            What::Back => {
                self.back(who, None);
                return;
            }
            What::Moved => None,
            What::Click { down } => {
                let state = if down { ElementState::Pressed } else { ElementState::Released };
                Some(WindowEvent::MouseInput { device_id, state, button: MouseButton::Left })
            }
            What::Wheel(steps) => Some(WindowEvent::MouseWheel { device_id, delta: MouseScrollDelta::LineDelta(0.0, steps), phase: TouchPhase::Moved }),
        };
        let Some(a) = self.all.iter_mut().find(|a| a.who == who) else { return };
        let position = PhysicalPosition::new(done.at.0.into(), done.at.1.into());
        a.tell(&WindowEvent::CursorMoved { device_id, position });
        if let Some(event) = event {
            a.tell(&event);
        }
    }

    /// The key that leads back everywhere closes one: that of this person, or the one in the part of
    /// the window where the `mouse` is, whoever has the keyboard.
    pub fn back(&mut self, who: Who, mouse: Option<(f64, f64)>) -> bool {
        let of_mouse = |a: &Aside| {
            let [x, y, w, h] = a.part.map(f64::from);
            matches!(a.who, Who::View(_)) && mouse.is_some_and(|m| m.0 >= x && m.1 >= y && m.0 < x + w && m.1 < y + h)
        };
        let n = self.all.iter().position(|a| a.who == who).or_else(|| self.all.iter().position(of_mouse));
        n.map(|n| self.all.remove(n)).is_some()
    }
}

/// Before each picture of the match, `dt` seconds after the last one.
pub(crate) fn frame(r: &mut Running, dt: f32) {
    let Running { asides, gpu, format, table, scene, views, beside, config, .. } = r;
    let mut on = Place { table: table.as_mut(), scene: scene.as_mut(), views, beside: beside.as_mut(), size: (config.width, config.height) };
    if let Some((home, part)) = asides.frame(gpu, *format, dt, &mut on) {
        over::take_up(r, home, part);
    }
}

/// Over the picture of the match.
pub(crate) fn draw(r: &mut Running, view: &wgpu::TextureView) {
    r.asides.draw(&r.gpu, r.format, view, (r.config.width, r.config.height));
}

/// An event of the window, or (`of`) of the controller of a view, in its pixels. True: it was for one of
/// them, and the match does not hear of it.
pub(crate) fn event(r: &mut Running, event: &WindowEvent, of: Option<usize>) -> bool {
    // (a table has only fingers from here)
    if r.scene.is_none() && !(r.table.is_some() && matches!(event, WindowEvent::Touch(_))) {
        return false;
    }
    match of.map(|n| (n, r.layout().views.get(n).copied())) {
        None => r.asides.event(event, None),
        Some((_, None)) => false,
        Some((n, Some([x, y, ..]))) => {
            let mut event = event.clone();
            if let WindowEvent::CursorMoved { position: at, .. } = &mut event {
                (at.x, at.y) = (at.x + f64::from(x), at.y + f64::from(y));
            }
            r.asides.event(&event, Some(Who::View(n)))
        }
    }
}

/// Somebody in Settlers IV pressed what leads back: theirs closes first. False: they have none.
pub(crate) fn back(r: &mut Running) -> bool {
    let mouse = (r.mode.mode() != crate::input::InputMode::Controller).then_some(r.mouse);
    let there = r.asides.back(Who::View(r.view), mouse);
    if there {
        r.window.request_redraw();
    }
    there
}

/// The one that the mouse is on in the scene.
pub(crate) fn pointed(r: &Running) -> Option<&Home> {
    r.scene.as_ref().and_then(|_| r.asides.pointed())
}

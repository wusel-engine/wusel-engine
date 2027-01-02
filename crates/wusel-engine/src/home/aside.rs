// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows over a match that goes on below them: only what somebody does on the window is for it,
//! everything else is for the match. One stands beside a building's panel and tells what is needed and
//! made there, of whatever building they choose next. The other one is larger and tells how everybody
//! does, or how the match has ended; it can be moved. In a split screen each person has their own, one
//! at a time. (The pages over a match that have all events are those of [`super::over`].)

use super::chains::{Nameless, nameless};
use super::over::{self, Goal};
use super::playback::Playback;
use super::{Act, Home, Prepared, after};
use crate::gpu::Gpu;
use crate::scene::Scene;
use crate::session::Session;
use crate::split::{Beside, Layout, View};
use crate::table::Play;
use crate::{Running, panel_size, split};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::{Duration, Instant};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use wusel_gpu::kept::Kept;
use wusel_input::cover::{Done, What};
use wusel_match::{GameId, Match};
use wusel_menu::BESIDE;
use wusel_menu::world::{Chains, Ended, Outcome, Window};
use wusel_ui::geom::Rect;

/// Two presses are one after the other within this time and this near to each other (in pixels).
const TWICE: Duration = Duration::from_millis(450);
const NEAR: f32 = 12.0;
/// The least width that is left beside a panel, in pixels.
const LEAST: u32 = 560;

/// Seconds between two looks at what somebody has open now, and at what has come from elsewhere.
const LOOK: f32 = 1.0 / 15.0;

/// So long the numbers of a match that goes on stay as they are.
const COUNTED: Duration = Duration::from_secs(2);

/// How the match stands, or has ended.
pub(crate) type Stand = (Option<Ended>, Outcome);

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
    pub views: &'a mut [View],
    pub beside: Option<&'a mut Beside>,
    /// Of the window.
    pub size: (u32, u32),
    /// So far down a bar over the match reaches into the window with the statistics, see [`bar_of`].
    pub bar: u32,
}

/// Over a replay, and for who has gone back in a match, the bar is needed beside the numbers. (The window leaves
/// some room for the clock by itself.)
pub(crate) fn bar_of(session: &Session, bar: Option<&Playback>) -> u32 {
    bar.filter(|_| session.is_replay() || session.is_back()).map_or(0, |b| b.takes(36.0))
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
    fn scene_of(&mut self, n: usize) -> Option<&mut Scene> {
        if n == 0 { self.scene.as_deref_mut() } else { self.views.get_mut(n - 1).map(|v| &mut v.scene) }
    }

    fn running(&self) -> Option<&Match> {
        // (beside a scene the table has no match of its own)
        let session = self.table.as_ref().map(|t| &t.session).or(self.scene.as_ref().map(|s| &s.session));
        session.map(|s| s.running())
    }

    /// The building whose panel somebody has open.
    pub fn house(&mut self, who: Who) -> Option<String> {
        self.theirs(who)?.house.map(|h| h.0)
    }

    /// What is left of their part beside the panel of the game, which stays free.
    fn beside_panel(&self, who: Who, part: [u32; 4]) -> [u32; 4] {
        let [x, y, w, h] = part;
        let below = self.bar.saturating_sub(y).min(h / 3);
        let (y, h) = (y + below, h - below);
        let end = match who {
            Who::View(n) => {
                let sc = if n == 0 { self.scene.as_deref() } else { self.views.get(n - 1).map(|v| &v.scene) };
                let taken = |sc: &Scene| if sc.ui.touch || crate::touch::is_phone() { 0.0 } else { sc.ui.panel_end() * panel_size::scale_of((w, h)) };
                sc.map_or(0.0, taken)
            }
            Who::Table(seat) => self.table.as_ref().map_or(0.0, |t| t.panel_end(seat) as f32),
            Who::Beside(seat) => self.beside.as_ref().map_or(0.0, |b| b.play.panel_end(seat) as f32),
        };
        let end = (end.ceil() as u32).min(w);
        // (a narrow view of a split screen has no room for both)
        if w - end < LEAST { [x, y, w, h] } else { [x + end, y, w - end, h] }
    }

    /// Nothing: nobody is there any more.
    /// The view with this number in the window, and its part of it.
    fn view(&mut self, n: usize) -> Option<(&mut Scene, [u32; 4])> {
        let Layout { views, .. } = split::layout(self.views.len() + 1, self.beside.as_deref(), self.size.0, self.size.1);
        let sc = if n == 0 { self.scene.as_deref_mut()? } else { &mut self.views.get_mut(n - 1)?.scene };
        Some((sc, *views.get(n)?))
    }

    /// How much of the height of a part of the window belongs to the chat at its lower edge.
    fn talk(&mut self, who: Who, part: [u32; 4]) -> f32 {
        let Who::View(n) = who else { return 0.0 };
        let Some((sc, [_, y, w, h])) = self.view(n) else { return 0.0 };
        let Some(top) = sc.ui.news_begin() else { return 0.0 };
        let below = (y + h) as f32 - y as f32 - top * panel_size::scale_of((w, h));
        (below / part[3].max(1) as f32).clamp(0.0, 1.0)
    }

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

/// Somebody wants a window.
struct Wanted {
    who: Who,
    about: About,
}

enum About {
    /// The building that is open before them; their player, counted from 1.
    House { player: u8, house: String },
    /// `None`: it is not known yet, or no more. With the number somebody asked for, by its key.
    Standing(Option<Box<Stand>>, Option<&'static str>),
}

/// What takes too long for a frame of the match, made in a thread.
struct Ready {
    pages: Prepared,
    /// Only for a building.
    all: Option<Box<Chains>>,
    /// For [`Asides::picture`], if that is not there yet.
    kept: Option<Kept>,
}

struct Aside {
    who: Who,
    part: [u32; 4],
    /// It tells how the match stands: until that is there for the first time, and when it was counted.
    standing: Option<(Option<Box<Stand>>, Instant)>,
    /// The number they asked for, until that is shown.
    figure: Option<&'static str>,
    /// They move it: where in the window it was taken.
    moved: Option<(f32, f32)>,
    /// When and where somebody pressed that line last: twice, and the window goes back to its usual place.
    pressed: Option<(Instant, (f32, f32))>,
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
    /// How much of the height of its part the chat has, see [`Aside::stay_above`].
    clear: f32,
    /// Went down on it.
    held: Vec<MouseButton>,
    fingers: Vec<u64>,
    /// Where the mouse was last, in pixels of their part.
    pointer: (f32, f32),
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

/// The window with the statistics goes back to its usual place, now and in the next match.
fn put_back(home: &mut Home) {
    home.menu.put_statistics_back(&mut home.ui);
    let w = home.menu.world.window;
    crate::settings::update(|s| (s.statistics_spot, s.statistics_small_spot) = (w.spot, w.small_spot));
}

/// What a window leaves to the client.
pub(crate) enum Wish {
    /// These pages need all the room of their person from now on, which is this part of the window.
    Large(Box<Home>, [u32; 4]),
    Act(Act),
}

fn within(part: [u32; 4], [x, y, w, h]: [f32; 4]) -> Rect {
    Rect::new(x - part[0] as f32, y - part[1] as f32, w, h)
}

impl Aside {
    /// `all`: the chains of goods of their match, their own first. `first`: nothing is there yet that
    /// lays all of them over it.
    fn new(w: Wanted, now: Theirs, all: Option<Nameless>, game: Option<GameId>, first: bool, gpu: Gpu, format: wgpu::TextureFormat) -> Self {
        let part = now.part;
        let (house, standing, figure) = match w.about {
            About::House { house, .. } => (house, None, None),
            About::Standing(now, figure) => (String::new(), Some((now, Instant::now())), figure),
        };
        // (as if they asked at the left edge, should the panel have closed meanwhile)
        let panel = now.house.as_ref().map_or(Rect::new(0.0, part[3] as f32 * 0.25, 0.0, 0.0), |h| within(part, h.1));
        let (to, from) = channel();
        std::thread::spawn(move || {
            let all = all.map(|a| Box::new(a.named()));
            let under = all.as_ref().map_or_else(|| Goal::Statistics.under(game), |all| over::under(all, game));
            let pages = Home::prepare_settings((part[2], part[3]), under).with_paint(&gpu, format).small();
            to.send(Ready { pages, all, kept: first.then(|| Kept::new(&gpu, format)) })
        });
        Self {
            who: w.who,
            clear: 0.0,
            part,
            standing,
            figure,
            moved: None,
            pressed: None,
            house,
            panel,
            seen: now.house,
            coming: Some((from, game)),
            kept: None,
            home: None,
            at: None,
            held: Vec::new(),
            fingers: Vec::new(),
            pointer: (0.0, 0.0),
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
        if self.standing.is_some() {
            return;
        }
        let before = std::mem::replace(&mut self.seen, now.house);
        // (it stays when they close the panel)
        let Some((house, at)) = self.seen.clone().filter(|h| before.as_ref() != Some(h)) else { return };
        self.panel = within(self.part, at);
        let other = before.is_none_or(|b| b.0 != house);
        self.show(other.then_some(house));
    }

    /// So much of the height below is the chat's: the small one with the statistics stands above that.
    fn stay_above(&mut self, clear: f32) {
        self.clear = clear;
        if let Some(home) = self.home.as_mut().filter(|h| self.standing.is_some() && h.menu.world.window.clear != clear) {
            home.menu.world.window.clear = clear;
            home.menu.refresh(&mut home.ui);
            self.stirred = true;
        }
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
                if let Some(all) = all {
                    let Rect { x, y, w, h } = self.panel;
                    // (without a panel all chains would come)
                    let beside = [x, y, w.max(1.0), h];
                    home.over_match(Goal::Chains { all, house: Some(self.house.clone()), part: over::WHOLE, beside }, game);
                } else if let Some((stand, _)) = &mut self.standing {
                    let Some(stand) = stand.take() else { return false };
                    (home.menu.world.ended, home.menu.world.result) = (stand.0, Some(stand.1));
                    home.menu.world.window = Window { clear: self.clear, ..window_now(game) };
                    home.over_match(Goal::Statistics, game);
                    if let Some(key) = self.figure.take() {
                        home.menu.show_figure(&mut home.ui, key);
                    }
                }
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

    /// `out`: what has to be done in the match.
    fn step(&mut self, dt: f32, out: &mut Vec<Wish>) -> Next {
        self.since += dt;
        let Some(home) = &mut self.home else { return Next::Stays };
        // (what comes from elsewhere can wait a moment)
        if !self.stirred && f64::from(self.since) < home.due().min(LOOK.into()) {
            return Next::Stays;
        }
        let acts = home.frame(self.since.min(1.0), (self.part[2], self.part[3]));
        (self.since, self.stirred) = (0.0, false);
        let shift = |r: Rect| r.shift(self.part[0] as f32, self.part[1] as f32);
        let at = if self.standing.is_some() {
            let mut goes = false;
            for a in acts {
                match a {
                    Act::WindowSmall(on) => {
                        crate::settings::update(|s| s.statistics_small = on);
                        home.menu.world.window.small = on;
                        home.menu.refresh(&mut home.ui);
                        self.stirred = true;
                    }
                    Act::WindowBack => {
                        put_back(home);
                        self.stirred = true;
                    }
                    Act::WindowAlways(on) => {
                        crate::settings::update(|s| s.statistics_large = on);
                        home.menu.world.window.always = Some(on);
                        home.menu.refresh(&mut home.ui);
                        self.stirred = true;
                    }
                    Act::Ended { .. } | Act::Again | Act::Rewatch(_) | Act::ToReplay => {
                        goes = true;
                        out.push(Wish::Act(a));
                    }
                    // (what else pages ask the client for is nothing that can be done here)
                    _ => {}
                }
            }
            if goes || home.is_done() {
                return Next::Goes;
            }
            home.menu.statistics_window(&home.ui).map(|r| shift(r.0))
        } else {
            if home.is_done() {
                return Next::Goes;
            }
            if home.menu.page() != BESIDE {
                return Next::Grows;
            }
            home.menu.house_window(&home.ui).map(shift)
        };
        self.stale |= at != self.at || home.due() <= 0.0;
        self.at = at;
        Next::Stays
    }

    /// The statistics are moved by the line with their name. True: that is what the event did.
    fn moves(&mut self, event: &WindowEvent) -> bool {
        let Some(home) = self.home.as_mut().filter(|_| self.standing.is_some()) else { return false };
        let (left, top) = (self.part[0] as f32, self.part[1] as f32);
        let within = |p: PhysicalPosition<f64>| (p.x as f32 - left, p.y as f32 - top);
        let (at, down) = match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = within(*position);
                (self.pointer, None)
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => (self.pointer, Some(*state == ElementState::Pressed)),
            WindowEvent::Touch(t) => match t.phase {
                TouchPhase::Started => (within(t.location), Some(true)),
                TouchPhase::Moved => (within(t.location), None),
                TouchPhase::Ended | TouchPhase::Cancelled => (within(t.location), Some(false)),
            },
            _ => return false,
        };
        let Some((window, handle)) = home.menu.statistics_window(&home.ui) else { return false };
        match down {
            Some(true) if handle.contains(at.0, at.1) && !home.ui.places().iter().any(|p| p.1.contains(at.0, at.1)) => {
                let twice = self.pressed.take().is_some_and(|(when, p)| when.elapsed() < TWICE && (at.0 - p.0).hypot(at.1 - p.1) < NEAR);
                if twice {
                    put_back(home);
                    (self.stirred, self.stale) = (true, true);
                } else {
                    self.pressed = Some((Instant::now(), at));
                    self.moved = Some((at.0 - window.x, at.1 - window.y));
                }
                true
            }
            Some(false) if self.moved.take().is_some() => {
                let w = home.menu.world.window;
                crate::settings::update(|s| (s.statistics_spot, s.statistics_small_spot) = (w.spot, w.small_spot));
                true
            }
            None if self.moved.is_some() => {
                let by = self.moved.unwrap_or_default();
                home.menu.move_statistics(&mut home.ui, (at.0 - by.0, at.1 - by.1));
                (self.stirred, self.stale) = (true, true);
                true
            }
            _ => false,
        }
    }

    fn tells_the_end(&self) -> bool {
        let comes = self.standing.as_ref().and_then(|s| s.0.as_ref()).is_some_and(|s| s.0.is_some());
        comes || self.standing.is_some() && self.home.as_ref().is_some_and(|h| h.menu.world.ended.is_some())
    }

    /// How the match stands now.
    fn count(&mut self, now: Option<Stand>) {
        let Some((stand, when)) = &mut self.standing else { return };
        *when = Instant::now();
        match (&mut self.home, now) {
            (Some(home), Some(now)) => {
                (home.menu.world.ended, home.menu.world.result) = (now.0, Some(now.1));
                home.menu.refresh(&mut home.ui);
                self.stirred = true;
            }
            (None, Some(now)) => *stand = Some(now.into()),
            _ => {}
        }
    }

    fn tell(&mut self, event: &WindowEvent) {
        if self.moves(event) {
            return;
        }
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
        self.wanted.push(Wanted { who, about: About::House { player, house } });
    }

    /// The same for how the match stands: if it is open already, it goes.
    /// With a number (by its key) it stays, and shows that one.
    pub fn ask_standing(&mut self, who: Who, now: Stand, figure: Option<&'static str>) {
        self.wanted.push(Wanted { who, about: About::Standing(Some(now.into()), figure) });
    }

    /// Whether one says how the match has ended, or will in a moment.
    pub fn has_ended(&self) -> bool {
        self.all.iter().any(Aside::tells_the_end)
    }

    /// Whether one that tells how the match stands is there, or comes.
    pub fn has_standing(&self) -> bool {
        self.all.iter().any(|a| a.standing.is_some())
    }

    /// The large one with the statistics takes the place of the bar over a match that goes on. (Whoever looks at
    /// what was needs both: there it stands below the bar, see [`bar_of`].)
    pub fn fills(&self, session: &Session) -> bool {
        let large = |a: &Aside| a.standing.is_some() && a.home.as_ref().is_some_and(|h| !h.menu.world.window.small);
        !session.is_replay() && !session.is_back() && self.all.iter().any(large)
    }

    /// It is time to count again for one.
    pub fn wants_count(&self) -> bool {
        self.all.iter().any(|a| a.home.is_some() && a.moved.is_none() && a.standing.as_ref().is_some_and(|s| s.1.elapsed() > COUNTED))
    }

    pub fn count(&mut self, now: Option<Stand>) {
        self.all.iter_mut().for_each(|a| a.count(now.clone()));
    }

    fn open(&mut self, w: Wanted, gpu: &Gpu, format: wgpu::TextureFormat, on: &mut Place) {
        let Some(mut now) = on.theirs(w.who) else { return };
        if matches!(w.about, About::Standing(..)) {
            now.part = on.beside_panel(w.who, now.part);
        }
        if let Some(n) = self.all.iter().position(|a| a.who == w.who) {
            match &w.about {
                About::House { house, .. } if self.all[n].standing.is_none() => {
                    self.all[n].follow(now);
                    match self.all[n].house == *house {
                        true => drop(self.all.remove(n)),
                        false => self.all[n].show(Some(house.clone())),
                    }
                    return;
                }
                // (how it has ended takes the place of how it stood)
                About::Standing(_, Some(key)) if self.all[n].standing.is_some() => {
                    let a = &mut self.all[n];
                    match &mut a.home {
                        Some(home) => home.menu.show_figure(&mut home.ui, key),
                        None => a.figure = Some(key),
                    }
                    a.stirred = true;
                    return;
                }
                About::Standing(s, _) if self.all[n].standing.is_some() => {
                    let ended = s.as_ref().is_some_and(|s| s.0.is_some());
                    if !ended || self.all.remove(n).tells_the_end() {
                        self.all.retain(|a| a.who != w.who);
                        return;
                    }
                }
                _ => drop(self.all.remove(n)),
            }
        }
        let Some(m) = on.running() else { return };
        let all = if let About::House { player, .. } = w.about { Some(nameless(m, player)) } else { None };
        let game = m.games().first().copied();
        let clear = on.talk(w.who, now.part);
        self.all.push(Aside { clear, ..Aside::new(w, now, all, game, self.picture.is_none(), gpu.clone(), format) });
    }

    /// The statistics and the chat do not cover each other: whichever somebody has wanted last is there.
    fn beside_chat(&mut self, on: &mut Place) {
        for n in 0..=on.views.len() {
            let of = self.all.iter().position(|a| a.standing.is_some() && a.who == Who::View(n));
            let at = of.and_then(|of| self.all[of].at);
            // (nobody has to know where the view is as long as there are none)
            let view = if at.is_some() { on.view(n) } else { on.scene_of(n).map(|sc| (sc, [0, 0, 1, 1])) };
            let Some((sc, [x, y, w, h])) = view else { continue };
            let k = panel_size::scale_of((w, h));
            let over = at.map(|r| [(r.x - x as f32) / k, (r.y - y as f32) / k, r.w / k, r.h / k]);
            // (what says how it has ended stays until somebody has read it)
            if sc.ui.news_below(over)
                && let Some(of) = of.filter(|of| !self.all[*of].tells_the_end())
            {
                self.all.remove(of);
            }
        }
    }

    /// Before a picture of the match, `dt` seconds after the last one.
    pub fn frame(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, dt: f32, on: &mut Place) -> Vec<Wish> {
        self.beside_chat(on);
        if self.is_idle() {
            return Vec::new();
        }
        self.wait -= dt;
        let looks = self.wait <= 0.0 || self.size != on.size;
        (self.wait, self.size) = (if looks { LOOK } else { self.wait }, on.size);
        let mut wishes = Vec::new();
        self.all.retain_mut(|a| {
            if looks {
                let Some(mut now) = on.theirs(a.who) else { return false };
                if a.standing.is_some() {
                    now.part = on.beside_panel(a.who, now.part);
                    a.stay_above(on.talk(a.who, now.part));
                }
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
            match a.step(dt, &mut wishes) {
                Next::Stays => true,
                Next::Goes => false,
                Next::Grows => {
                    wishes.extend(a.home.take().map(|h| Wish::Large(h, a.part)));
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
        wishes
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

/// Where the player has left the window with the statistics. Only Settlers IV has a small one of its own.
fn window_now(game: Option<GameId>) -> Window {
    let s = crate::settings::get();
    Window { spot: s.statistics_spot, small: s.statistics_small, small_spot: s.statistics_small_spot, clear: 0.0, always: (game == Some(GameId::S4)).then_some(s.statistics_large) }
}

/// Somebody wants to see how the match stands; when it has ended for the people here, how it went.
pub(crate) fn stand(r: &mut Running, who: Who) {
    stand_at(r, who, None);
}

/// The same with a number they ask for, by its key.
fn stand_at(r: &mut Running, who: Who, figure: Option<&'static str>) {
    if let Some(now) = after::now(r) {
        r.asides.ask_standing(who, now, figure);
        r.window.request_redraw();
    }
}

/// What somebody has chosen in one of them, for the match below it. False: the match is gone.
pub(crate) fn serve(r: &mut Running, args: &crate::Args, el: &winit::event_loop::ActiveEventLoop) -> bool {
    for a in std::mem::take(&mut r.of_asides) {
        match a {
            Act::Ended { leave: true } => after::leave(r),
            Act::Ended { leave: false } => after::stay(r),
            Act::Again => after::again(r),
            Act::ToReplay => crate::again::back(r, el),
            Act::Rewatch(second) => {
                if let Err(e) = super::window::rewatch(r, args, second) {
                    log::warn!("{e:#}");
                    say(r, &format!("{e:#}"));
                }
            }
            _ => continue,
        }
        r.window.request_redraw();
        return r.table.is_some() || r.scene.is_some();
    }
    true
}

/// A line for the people over the match.
fn say(r: &mut Running, text: &str) {
    match (&mut r.table, &mut r.scene) {
        (Some(t), _) => t.message(text),
        (None, Some(sc)) => sc.ui.push_message(text.into(), None, true),
        _ => {}
    }
}

/// The first person at this screen.
pub(crate) fn first(r: &Running) -> Who {
    if r.scene.is_some() { Who::View(0) } else { Who::Table(0) }
}

/// Before each picture of the match, `dt` seconds after the last one.
pub(crate) fn frame(r: &mut Running, dt: f32) {
    let scenes = r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)).enumerate();
    let asks: Vec<_> = scenes.filter_map(|(n, s)| s.ui.take_standing().then(|| (n, s.ui.take_asked_good()))).collect();
    asks.into_iter().for_each(|(n, good)| stand_at(r, Who::View(n), good.map(crate::ui::goods::key)));
    if r.asides.wants_count() {
        let now = after::now(r);
        r.asides.count(now);
    }
    let Running { asides, gpu, format, table, scene, views, beside, config, bar, .. } = r;
    let over = table.as_mut().map(|t| t.bar()).map(|(s, b, _)| bar_of(s, b.as_deref()));
    let bar = over.or(scene.as_ref().map(|s| bar_of(&s.session, bar.as_ref()))).unwrap_or(0);
    let mut on = Place { table: table.as_mut(), scene: scene.as_mut(), views, beside: beside.as_mut(), size: (config.width, config.height), bar };
    for wish in asides.frame(gpu, *format, dt, &mut on) {
        match wish {
            Wish::Large(home, part) => over::take_up(r, home, part),
            Wish::Act(a) => r.of_asides.push(a),
        }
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

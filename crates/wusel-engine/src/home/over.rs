// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages over a match that runs, the settings, the chains of goods or all help: whoever changes a
//! setting sees it at once behind them, and on closing them is back where they were. A match alone waits
//! meanwhile; one with others in the network goes on. (The windows below which every match goes on are no
//! such pages: [`super::aside`].)

use super::look::Under;
use super::lookup::{self, Question};
use super::{Act, Home, Prepared, after, cheating, drawings, into_3d, reporting, saving, window};
use crate::report::Parts;
use crate::table::Seat;
use crate::{Args, Running, options, session::Session, shot, signals};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Instant;
use winit::event::{ElementState, Touch, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::keyboard::{KeyCode, PhysicalKey};
use wusel_input::draw::Image;
use wusel_input::lookup::Asked;
use wusel_match::{GameId, Match};
use wusel_menu::world::{Away, Chains, Somebody};

/// What somebody in the match wants to see.
pub enum Goal {
    Settings,
    /// What the tribes of the match make of what, and the house they asked about. `part`: of a
    /// split screen, theirs who asked. `beside`: where in the window (in pixels) the panel is that
    /// tells of this house; then only a small window beside it does.
    Chains { all: Box<Chains>, house: Option<String>, part: Share, beside: [f32; 4] },
    Help(Box<Help>),
    /// How everybody does, or how it has ended for the people here ([`super::aside`]).
    Statistics,
    /// Do they really want to cheat in it?
    Cheats,
    /// What can be typed into the chat.
    Commands(Vec<wusel_menu::world::Command>),
    /// Somebody else wants cheats: do they, too?
    Vote(wusel_menu::world::Vote),
    /// Somebody else in a secret match wants something of them.
    Secret(wusel_menu::world::SecretAsk),
    /// Do they really want to give up for good, or (`all`) have nothing left?
    Falls { all: bool },
    /// They look at a moment that is over and have given an order: does the match go on from there?
    PlayOn,
    /// Do they want its land in 3D?
    Solid(into_3d::Needs),
    /// Its savegames. `load`: whoever asked wants another match.
    Saves { load: bool },
    /// Somebody leaves it, or closes the window: `note` says since when nothing is saved.
    Leave { closing: bool, note: String, save: bool },
    /// Something for the makers of the program, with what is just being made ready; in the part of
    /// whoever pressed.
    Report { coming: Receiver<Parts>, part: Share },
}

impl Goal {
    /// `game`: that of the match.
    pub(super) fn under(&self, game: Option<GameId>) -> Under {
        match self {
            Goal::Settings | Goal::Cheats | Goal::Secret(_) | Goal::PlayOn | Goal::Falls { .. } | Goal::Solid(_) | Goal::Report { .. } => Under { game, ..Under::default() },
            // (how it went belongs to the match, not to the menu)
            Goal::Statistics | Goal::Commands(_) | Goal::Vote(_) => Under { game, part: true, ..Under::default() },
            // (IV has them like its statistics, beside its panel)
            Goal::Saves { .. } if game == Some(GameId::S4) => Under { game, part: true, ..Under::default() },
            // (… and with our interface all its windows look like our menus)
            Goal::Leave { .. } if crate::flat::of(game).ours => Under { game, part: true, ..Under::default() },
            Goal::Saves { .. } | Goal::Leave { .. } => Under { game, dressed: true, ..Under::default() },
            Goal::Chains { all, .. } => under(all, game),
            Goal::Help(h) => under(&h.all, game),
        }
    }
}

/// Pages about these chains, over a match of this game.
pub(super) fn under(all: &Chains, game: Option<GameId>) -> Under {
    Under { game: all.tribes.first().map(|t| t.game).or(game), part: true, ..Under::default() }
}

/// Everything one can look up.
pub struct Help {
    /// Until it is being read.
    pub question: Option<Question>,
    pub all: Chains,
    pub part: Share,
    /// Where in their part of the window something was that has a name, in pixels: x, y, width
    /// and height.
    pub seen: Vec<[f32; 4]>,
    /// And how it looked.
    pub pictures: Vec<Option<Image>>,
    /// The whole window then, for a report that somebody writes from here.
    pub window: Option<Image>,
}

/// A part of the window: x, y, width and height, each as a share of the window's.
pub type Share = [f32; 4];

pub const WHOLE: Share = [0.0, 0.0, 1.0, 1.0];

/// The smallest part of a window that a page fits in, in pixels.
const LEAST: (u32, u32) = (640, 360);

/// `area` in pixels of a window of this size.
pub fn share(area: [u32; 4], (w, h): (u32, u32)) -> Share {
    let of = |n: u32, all: u32| n as f32 / all.max(1) as f32;
    [of(area[0], w), of(area[1], h), of(area[2], w), of(area[3], h)]
}

/// What is beside IV's panel, for a window of this size with one view: there the panel stays seen.
/// On a phone pages need all of it.
pub(super) fn beside_panel(ui: &crate::ui::Ui, size: (u32, u32)) -> Share {
    if ui.touch || crate::touch::is_phone() {
        return WHOLE;
    }
    let end = ((ui.panel_end() * crate::panel_size::scale_of(size)).ceil() as u32).min(size.0);
    share([end, 0, size.0 - end, size.1], size)
}

/// Where a page over this match goes that is a window: in IV beside the panel.
pub(super) fn window_of(r: &Running) -> Share {
    match &r.scene {
        Some(sc) if r.views.is_empty() && r.beside.is_none() => beside_panel(&sc.ui, (r.config.width, r.config.height)),
        _ => WHOLE,
    }
}

/// A part of the window in pixels. Where a page would not fit, it takes the whole window.
pub(super) fn area([x, y, w, h]: Share, size: (u32, u32)) -> [u32; 4] {
    let of = |share: f32, all: u32| (share * all as f32).round() as u32;
    let (left, top) = (of(x, size.0), of(y, size.1));
    let (right, bottom) = (of(x + w, size.0).min(size.0), of(y + h, size.1).min(size.1));
    let fits = |from: u32, to: u32, least: u32| to >= from + least;
    match fits(left, right, LEAST.0) && fits(top, bottom, LEAST.1) {
        true => [left, top, right - left, bottom - top],
        false => [0, 0, size.0, size.1],
    }
}

pub struct Over {
    /// Until they are there.
    goal: Option<Goal>,
    /// The buttons of the match have been drawn for it.
    drawn: bool,
    /// Read in a thread: until it is there the match goes on.
    coming: Option<Receiver<Prepared>>,
    home: Option<Box<Home>>,
    part: Share,
    /// The last movement of the mouse over them.
    mouse: Option<WindowEvent>,
    /// The keys like Shift that are held, if that changed.
    held: Option<WindowEvent>,
    /// They only ask whether this player gives up.
    asks: Option<u8>,
    /// They ask whoever closes the window.
    closing: bool,
    /// They ask whether to leave the match.
    leaves: bool,
    /// Somebody wants to report something as soon as they are there.
    reports: bool,
}

impl Over {
    pub(super) fn is_closing(&self) -> bool {
        self.closing
    }
}

/// What closes the pages about cheats.
enum Cheat {
    /// Whether they want the first one.
    Asked(bool),
    Trick(u8, String),
}

/// What closes those about savegames.
enum Kept {
    Save(String),
    Load(PathBuf),
    Away(Away),
}

/// Player `player` wants to give up: are they sure?
pub(crate) fn ask_give_up(r: &mut Running, player: u8) {
    open(r, Goal::Settings);
    if let Some(o) = r.over.as_mut().filter(|o| o.home.is_none()) {
        o.asks = Some(player);
    }
}

pub(crate) fn session(r: &mut Running) -> Option<&mut Session> {
    // (beside a scene the table has none of its own)
    match r.table.as_mut() {
        Some(t) => Some(&mut t.session),
        None => r.scene.as_mut().map(|sc| &mut sc.session),
    }
}

/// Who at this screen can give up, by name.
fn may_give_up(r: &mut Running) -> Vec<(u8, String)> {
    let tables = [r.table.as_ref(), r.beside.as_ref().map(|b| &b.play)];
    let seats: Vec<_> = tables.into_iter().flatten().flat_map(|t| t.seats.clone()).collect();
    session(r).map_or(Vec::new(), |s| givers(s, &seats))
}

/// Who at this screen can give up in this match, by name.
pub(super) fn givers(session: &Session, seats: &[Seat]) -> Vec<(u8, String)> {
    // (without a connection the order reaches nobody)
    if session.is_replay() || session.is_cut_off() || options::campaign() {
        return Vec::new();
    }
    let mut names = crate::table::names(session, seats);
    let players = session.local_players();
    let able = players.into_iter().filter(|p| session.running().giving_up(*p).is_some());
    able.map(|p| (p, names.remove(&p).unwrap_or_else(|| tr!("player-number", n = u32::from(p))))).collect()
}

/// Everybody in the match, for the page with the cheats.
fn players(r: &mut Running) -> Vec<Somebody> {
    let looks = crate::looks(r).may;
    let seats = r.table.as_ref().map(|t| t.seats.clone());
    match session(r) {
        // (a mission of a campaign as well: the originals allow it)
        Some(s) => {
            let seats = seats.unwrap_or_else(|| crate::table::people(s));
            cheating::players(s, &seats, looks)
        }
        None => Vec::new(),
    }
}

fn give_up(r: &mut Running, player: u8) {
    let Some(session) = session(r) else { return };
    if let Some(order) = session.running().giving_up(player) {
        session.command(player, order);
    }
}

/// Somebody in the match asked for them.
pub(crate) fn open(r: &mut Running, goal: Goal) {
    if !ask(r, goal) {
        return;
    }
    let text = tr!("settings-coming");
    if let Some(t) = r.table.as_mut() {
        t.message(&text);
    } else if let Some(sc) = r.scene.as_mut() {
        sc.ui.push_state(text);
    }
}

/// They no longer come.
fn unsay(r: &mut Running) {
    let text = tr!("settings-coming");
    for t in [r.table.as_mut(), r.beside.as_mut().map(|b| &mut b.play)].into_iter().flatten() {
        t.take_back(&text);
    }
    for sc in r.scene.iter_mut().chain(r.views.iter_mut().map(|v| &mut v.scene)) {
        sc.ui.take_state(&text);
    }
}

/// The game that is played, the first person's if there are several.
pub(super) fn game_of(r: &Running) -> Option<GameId> {
    r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session)).and_then(first_game)
}

pub(super) fn first_game(s: &Session) -> Option<GameId> {
    s.running().games().first().copied()
}

/// The chains of goods, for this player (counted from 1) and from this house, in this part of
/// the window.
pub(crate) fn chains(m: &Match, player: u8, house: Option<String>, part: Share, beside: [f32; 4]) -> Goal {
    Goal::Chains { all: super::chains::of_match(m, player).into(), house, part, beside }
}

/// All help for whoever asked, in this part of the window. `map`: what it is called, or the mission;
/// `words`: what it says of itself, if the view has not told that.
pub(crate) fn help(session: &Session, asked: Asked, map: &str, words: &str, part: Share) -> Goal {
    let (left, top) = (asked.area[0] as f32, asked.area[1] as f32);
    Goal::Help(Box::new(Help {
        all: super::chains::of_match(session.running(), asked.player.unwrap_or(0)),
        part,
        seen: asked.seen.iter().map(|s| [s.at[0] - left, s.at[1] - top, s.at[2], s.at[3]]).collect(),
        pictures: Vec::new(),
        window: None,
        question: Some(Question::of(session, asked, map, words)),
    }))
}

/// The same for whoever says it themselves. False: they are open or will be soon.
pub(crate) fn ask(r: &mut Running, mut goal: Goal) -> bool {
    if r.over.is_some() {
        return false;
    }
    signals::set_people(r.table.as_ref().map(|t| t.mates()).or(r.scene.as_ref().map(|s| s.mates())).unwrap_or_default());
    let (to, from) = channel();
    let part = match &goal {
        Goal::Settings | Goal::Statistics | Goal::Cheats | Goal::Commands(_) | Goal::Vote(_) | Goal::Secret(_) | Goal::PlayOn | Goal::Falls { .. } | Goal::Solid(_) | Goal::Leave { .. } => WHOLE,
        Goal::Saves { .. } => window_of(r),
        Goal::Chains { part, .. } | Goal::Report { part, .. } => *part,
        // (whoever has the whole window sees the panel beside it)
        Goal::Help(h) if h.part == WHOLE => window_of(r),
        Goal::Help(h) => h.part,
    };
    let question = if let Goal::Help(h) = &mut goal { h.question.take() } else { None };
    // (while a view of a split screen has an event, the window counts as large as the view)
    let size = (r.config.width, r.config.height);
    let under = goal.under(game_of(r));
    let (gpu, format) = (r.gpu.clone(), r.format);
    let closing = matches!(goal, Goal::Leave { closing: true, .. });
    let leaves = !closing && matches!(goal, Goal::Leave { .. });
    let with_saves = matches!(goal, Goal::Saves { .. });
    std::thread::spawn(move || {
        let ready = std::thread::scope(|s| {
            let lookup = question.map(|q| s.spawn(move || q.read()));
            let ready = if with_saves { Home::prepare_saves(size, under) } else { Home::prepare_settings(size, under) };
            let mut ready = ready.with_paint(&gpu, format);
            ready.world.lookup = lookup.and_then(|l| l.join().ok()).map(Box::new);
            ready
        });
        to.send(ready)
    });
    r.over = Some(Over { goal: Some(goal), drawn: false, coming: Some(from), home: None, part, mouse: None, held: None, asks: None, closing, leaves, reports: false });
    true
}

/// Somebody wants to see more than a small window has room for ([`super::aside`]): its pages have all
/// events from now on, in this part of the window.
pub(super) fn take_up(r: &mut Running, mut home: Box<Home>, part: [u32; 4]) {
    if r.over.is_some() {
        return;
    }
    home.input.devices.set_pads(crate::settings::get().controller);
    let part = share(part, (r.config.width, r.config.height));
    r.over = Some(Over { goal: None, drawn: true, coming: None, home: Some(home), part, mouse: None, held: None, asks: None, closing: false, leaves: false, reports: false });
    let_go(r);
}

/// They close, whatever somebody was doing there.
pub(super) fn shut(r: &mut Running) {
    unsay(r);
    close(r);
}

/// The question whether to leave the match is there to be read.
pub(super) fn asks_to_leave(r: &Running) -> bool {
    r.over.as_ref().is_some_and(|o| o.leaves && o.home.is_some())
}

/// They are there, and all events are theirs.
pub(crate) fn is_open(r: &Running) -> bool {
    (r.table.is_some() || r.scene.is_some()) && pages(r).is_some()
}

/// Somebody has pressed the key for a report, over a match with pages or before they are there.
/// False: it is for somebody else.
pub(super) fn report(r: &mut Running, again: bool) -> bool {
    match r.over.as_mut() {
        Some(Over { home: Some(home), .. }) => home.hears_report(again),
        Some(o) => {
            o.reports |= !matches!(o.goal, Some(Goal::Report { .. }));
            true
        }
        None => false,
    }
}

pub(crate) fn pages(r: &Running) -> Option<&Home> {
    r.over.as_ref()?.home.as_deref()
}

pub(crate) fn pages_mut(r: &mut Running) -> Option<&mut Home> {
    r.over.as_mut()?.home.as_deref_mut()
}

/// Before each frame of a match: what was read may be there now.
pub(crate) fn look(r: &mut Running) {
    if r.table.is_some() || r.scene.is_some() {
        after::look(r);
        saving::look(r);
        cheating::look(r);
        crate::voting::look(r);
        crate::hosting::look(r);
        crate::typing::look(r);
        reporting::tell_match(r);
    }
    into_3d::look(r);
    drawings::look(r);
    if r.table.is_none() && r.scene.is_none() {
        r.over = None;
        r.asides.clear();
        return;
    }
    draw_buttons(r);
    let Some(o) = r.over.as_mut() else { return };
    let ready = match o.coming.as_ref().map(Receiver::try_recv) {
        Some(Ok(ready)) => ready,
        Some(Err(TryRecvError::Disconnected)) => {
            r.over = None;
            return unsay(r);
        }
        _ => return,
    };
    o.coming = None;
    let mut goal = o.goal.take().unwrap_or(Goal::Settings);
    unsay(r);
    let [left, top, w, h] = theirs(r);
    if let Goal::Chains { beside, .. } = &mut goal {
        (beside[0], beside[1]) = (beside[0] - left as f32, beside[1] - top as f32);
    }
    let size = (w, h);
    let givers = may_give_up(r);
    let players = players(r);
    let no_debug = !r.debug.is_there();
    let saving = if matches!(goal, Goal::Saves { .. }) { saving::of_match(r) } else { None };
    match Home::with(&r.gpu, r.format, size, false, ready) {
        Ok(mut home) => {
            (home.menu.world.may_give_up, home.menu.world.players, home.menu.world.saving) = (givers, players, saving);
            home.menu.world.no_debug = no_debug;
            let session = r.table.as_ref().map(|t| &t.session).or(r.scene.as_ref().map(|s| &s.session));
            home.menu.world.start_now = session.and_then(crate::my_start::of_match);
            home.menu.world.hosting = session.and_then(crate::hosting::now);
            home.menu.world.to_replay = session.is_some_and(|s| crate::again::can_go_back(s, r.behind.as_deref()));
            home.over_match(goal, game_of(r));
            if let Some(o) = r.over.as_mut() {
                if let Some(player) = o.asks {
                    home.ask_give_up(player);
                }
                if o.reports {
                    home.ask_report();
                }
                o.home = Some(Box::new(home));
            }
            let_go(r);
        }
        Err(e) => {
            log::warn!("no settings: {e:#}");
            r.over = None;
        }
    }
}

/// What the buttons look like that somebody asked about: as they were when they did.
fn draw_buttons(r: &mut Running) {
    let Some(o) = r.over.as_mut().filter(|o| !o.drawn) else { return };
    o.drawn = true;
    if !matches!(&o.goal, Some(Goal::Help(_))) {
        return;
    }
    let size = (r.config.width, r.config.height);
    let sheet = shot::Sheet::new(&r.gpu, r.format, size);
    // (a small window may lie over one of them)
    crate::draw_whole_match(r, &sheet.view());
    let rgba = match sheet.read(&r.gpu) {
        Ok(rgba) => rgba,
        Err(e) => return log::warn!("no pictures of the buttons: {e:#}"),
    };
    if let Some(Over { goal: Some(Goal::Help(h)), .. }) = r.over.as_mut() {
        h.look_at(rgba, size);
    }
}

impl Help {
    /// `rgba`: the picture of the whole window.
    pub fn look_at(&mut self, rgba: Vec<u8>, (w, h): (u32, u32)) {
        let (left, top) = (self.part[0] * w as f32, self.part[1] * h as f32);
        let places: Vec<[f32; 4]> = self.seen.iter().map(|s| [s[0] + left, s[1] + top, s[2], s[3]]).collect();
        self.pictures = lookup::cut(&rgba, (w, h), &places);
        self.window = Some(Image { w, h, rgba });
    }
}

/// The pixels of the window that are theirs who opened them.
fn theirs(r: &Running) -> [u32; 4] {
    area(r.over.as_ref().map_or(WHOLE, |o| o.part), (r.config.width, r.config.height))
}

/// The same event for pages that begin there.
pub(super) fn moved(event: &WindowEvent, [x, y, ..]: [u32; 4]) -> WindowEvent {
    let mut event = event.clone();
    if let WindowEvent::CursorMoved { position: at, .. } | WindowEvent::Touch(Touch { location: at, .. }) = &mut event {
        (at.x, at.y) = (at.x - f64::from(x), at.y - f64::from(y));
    }
    event
}

/// Nothing in the match stays pressed, and it hears nothing until they close.
fn let_go(r: &mut Running) {
    let away = WindowEvent::Focused(false);
    if let Some(t) = r.table.as_mut() {
        t.window_event(&away);
    }
    if let Some(b) = r.beside.as_mut() {
        b.play.window_event(&away);
    }
    (r.drag, r.press, r.right) = (None, None, None);
    r.begun.clear();
    r.touch.let_go();
    if let Some(sc) = r.scene.as_mut() {
        sc.mil.drag_box = None;
    }
    for v in &mut r.views {
        (v.input.drag, v.input.press, v.input.right) = (None, None, None);
        v.input.begun.clear();
        v.scene.mil.drag_box = None;
    }
}

/// What the controllers did in the match until now was not for it.
fn drop_input(r: &mut Running) {
    let tables = [r.table.as_mut(), r.beside.as_mut().map(|b| &mut b.play)];
    for devices in tables.into_iter().flatten().filter_map(crate::table::Play::devices) {
        devices.poll();
    }
    #[cfg(not(target_os = "android"))]
    if r.scene.is_some() {
        r.pad.drop_input();
    }
}

/// Another screen shows the match from now on ([`crate::screens`]): what was pressed or turned until
/// then was not for it.
pub(crate) fn change_hands(r: &mut Running) {
    let_go(r);
    drop_input(r);
    listen(r);
}

/// The volumes of Settlers IV; a table reads them itself.
fn listen(r: &mut Running) {
    let Some(sc) = r.scene.as_mut() else { return };
    let levels = crate::settings::get().audio(sc.audio.settings);
    if levels != sc.audio.settings {
        sc.audio.set_settings(levels);
    }
}

/// What the match has to know of the time they were open.
fn close(r: &mut Running) -> Vec<WindowEvent> {
    drop_input(r);
    listen(r);
    let Some(over) = r.over.take() else { return Vec::new() };
    let back = WindowEvent::Focused(true);
    if let Some(t) = r.table.as_mut() {
        t.window_event(&back);
    }
    if let Some(b) = r.beside.as_mut() {
        b.play.window_event(&back);
    }
    // (the next click is where the mouse is now, not where it was before)
    over.held.into_iter().chain(over.mouse).collect()
}

/// What comes back is for the match: they are closed now.
pub(crate) fn event(r: &mut Running, args: &Args, el: &ActiveEventLoop, event: WindowEvent) -> Vec<WindowEvent> {
    match (&event, r.over.as_mut()) {
        (WindowEvent::CursorMoved { .. }, Some(o)) => o.mouse = Some(event.clone()),
        (WindowEvent::ModifiersChanged(_), Some(o)) => o.held = Some(event.clone()),
        _ => {}
    }
    let from = theirs(r);
    let Some(home) = pages_mut(r) else { return Vec::new() };
    home.window_event(&moved(&event, from));
    match event {
        WindowEvent::CloseRequested => crate::request_exit(r, el),
        WindowEvent::Focused(true) => home.returned(),
        WindowEvent::ScaleFactorChanged { .. } => window::measure(&r.window),
        WindowEvent::Resized(s) => {
            if let Some(t) = r.table.as_mut() {
                t.window_event(&event);
            }
            crate::resized(r, s);
        }
        WindowEvent::KeyboardInput { event, .. }
            if event.physical_key == PhysicalKey::Code(KeyCode::F11)
                && event.state == ElementState::Pressed
                && !event.repeat
                && options::on("fullscreen_key") =>
        {
            crate::toggle_fullscreen(r);
        }
        WindowEvent::RedrawRequested => {
            let Some(frame) = crate::next_frame(r) else { return Vec::new() };
            let missed = step(r, args, el);
            r.window.request_redraw();
            if r.table.is_none() && r.scene.is_none() {
                return Vec::new(); // the match ended meanwhile
            }
            let part = theirs(r);
            let view = frame.view.clone();
            crate::draw_match(r, &view);
            if let Some(home) = r.over.as_mut().and_then(|o| o.home.as_deref_mut()) {
                home.render_in(&r.gpu, &view, part);
            }
            crate::show(r, frame);
            return missed;
        }
        _ => r.window.request_redraw(),
    }
    Vec::new()
}

/// Without a picture nothing asks for the next step. What comes back: see [`event`].
pub(crate) fn step(r: &mut Running, args: &Args, el: &ActiveEventLoop) -> Vec<WindowEvent> {
    let now = Instant::now();
    let dt = (now - r.last_frame).as_secs_f32();
    r.last_frame = now;
    let [.., w, h] = theirs(r);
    if let Some(t) = r.table.as_mut().filter(|t| t.session.is_shared()) {
        t.advance(dt * 1000.0);
    }
    if r.table.is_some() && crate::again::follow(r, el) {
        return Vec::new();
    }
    if r.scene.as_ref().is_some_and(|sc| sc.session.is_shared()) {
        crate::advance_scene(r, dt * 1000.0);
        if crate::game_housekeeping(r, el) {
            r.over = None;
            return Vec::new();
        }
    }
    drop_input(r);
    window::follow(r);
    let page = r.over.as_ref().and_then(|o| o.home.as_deref()).map_or("", |h| h.menu.page());
    let vote = if page == "vote" { session(r).map(|s| crate::voting::now(s)) } else { None };
    if let Some(None) = vote {
        // (it is decided)
        return close(r);
    }
    let hosting = if page == "hosting" { session(r).map(|s| crate::hosting::now(s)) } else { None };
    if let Some(None) = hosting {
        return close(r);
    }
    if pages(r).is_some_and(|h| h.menu.world.bare) && crate::hosting::is_moot(r) {
        return close(r);
    }
    let Some(mut home) = r.over.as_mut().and_then(|o| o.home.take()) else { return Vec::new() };
    if let Some(vote) = vote.filter(|v| *v != home.menu.world.vote) {
        home.menu.world.vote = vote;
        home.menu.refresh(&mut home.ui);
    }
    if let Some(hosting) = hosting.filter(|h| *h != home.menu.world.hosting) {
        home.menu.world.hosting = hosting;
        home.menu.refresh(&mut home.ui);
    }
    let acts = home.frame(dt.min(1.0), (w, h));
    // whoever came for the question has his answer
    let answered = r.over.as_ref().is_some_and(|o| o.asks.is_some()) && home.menu.asking().is_none();
    let cheats = acts.iter().find_map(|a| match a {
        Act::Cheats(yes) => Some(Cheat::Asked(*yes)),
        Act::Trick { player, trick } => Some(Cheat::Trick(*player, trick.clone())),
        _ => None,
    });
    let kept = acts.iter().find_map(|a| match a {
        Act::SaveMatch(name) => Some(Kept::Save(name.clone())),
        Act::Load(path) => Some(Kept::Load(path.clone())),
        Act::Away(away) => Some(Kept::Away(*away)),
        _ => None,
    });
    let voted = acts.iter().find_map(|a| if let Act::Vote(yes) = a { Some(*yes) } else { None });
    let typed = acts.iter().find_map(|a| if let Act::Type(line) = a { Some(line.clone()) } else { None });
    let solid = acts.iter().find_map(|a| if let Act::Solid(yes) = a { Some(*yes) } else { None });
    // (on the page about a secret match they may do more than one thing)
    let decided = home.menu.world.bare && acts.iter().any(|a| matches!(a, Act::Secret(_)));
    let done = home.is_done() || answered || decided || cheats.is_some() || solid.is_some() || typed.is_some() || voted.is_some() || kept.is_some() || acts.iter().any(|a| matches!(a, Act::GiveUp(_)));
    // the client does what they ask for in the place where it knows them
    let menu = r.home.replace(*home);
    for a in acts {
        match a {
            Act::ToReplay => {
                r.home = menu;
                crate::again::back(r, el);
                return Vec::new();
            }
            Act::Display | Act::Fullscreen | Act::Choose(_) | Act::Screenshot | Act::Pointer(..) | Act::Quit => window::act(r, args, el, a),
            Act::GiveUp(player) => give_up(r, player),
            Act::Secret(what) => crate::hosting::answered(r, what),
            Act::Help => reporting::help(r, true),
            Act::Report { before } => reporting::from_pages(r, true, before),
            // (into another match only from the menu)
            _ => {}
        }
    }
    let home = std::mem::replace(&mut r.home, menu);
    // (whoever closes the window from here is asked in new ones)
    if r.over.as_ref().is_some_and(|o| o.coming.is_some()) {
        return Vec::new();
    }
    if let Some(cheat) = cheats {
        let missed = close(r);
        match cheat {
            Cheat::Asked(yes) => cheating::answered(r, yes),
            Cheat::Trick(player, trick) => cheating::act(r, player, &trick),
        }
        return missed;
    }
    if let Some(yes) = voted {
        let missed = close(r);
        crate::voting::answered(r, yes);
        return missed;
    }
    if let Some(line) = typed {
        let missed = close(r);
        crate::typing::write(r, &line);
        return missed;
    }
    if let Some(yes) = solid {
        let missed = close(r);
        into_3d::answered(r, yes);
        return missed;
    }
    if let Some(kept) = kept {
        let closing = r.over.as_ref().is_some_and(Over::is_closing);
        let missed = close(r);
        match kept {
            Kept::Save(name) => _ = saving::save(r, &name),
            Kept::Load(path) => saving::load(r, &path),
            Kept::Away(away) => saving::answered(r, el, away, closing),
        }
        return missed;
    }
    match (&mut r.over, home) {
        (Some(o), Some(home)) if !done => {
            o.home = Some(Box::new(home));
            listen(r);
            Vec::new()
        }
        _ => close(r),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::split::rects;

    #[test]
    fn a_page_stays_in_the_part_of_whoever_asked() {
        for size in [(1920, 1080), (1281, 721)] {
            for part in rects(4, size.0, size.1).into_iter().chain(rects(2, size.0, size.1)) {
                assert_eq!(area(share(part, size), size), part);
            }
        }
        // the window became larger meanwhile
        assert_eq!(area(share([960, 0, 960, 1080], (1920, 1080)), (3840, 2160)), [1920, 0, 1920, 2160]);
        // and here it would be too small
        assert_eq!(area(share([500, 0, 500, 700], (1000, 700)), (1000, 700)), [0, 0, 1000, 700]);
        assert_eq!(area(WHOLE, (640, 360)), [0, 0, 640, 360]);
    }
}

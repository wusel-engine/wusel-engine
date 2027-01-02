// Copyright (C) 2005 - 2026 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! One player's interface: the open windows, the bar at the bottom, the
//! choice made with keys or a controller, and the road being built.

use crate::{
    fingers,
    first::{self, panel::{self, Panel}},
    frame::{self, Frame, Handle},
    game::{Action, Asked, BuildOrder, Cargo, Click, Game, Point, Road, Setting, Sought},
    geom::{Rect, rect},
    input::{Button, Event, Key, Way},
    item::{self, Act, Face, Item, Kind, Show, SliderPart, State, Touch},
    layout::{self, Placed},
    look::{Font, Look, Part, Pic},
    options::Options,
    paint::{Align, Draw, Painter, WHITE, YELLOW, ink},
    window::{self, Ctx, Window},
    windows::node::{self, NEW_WORLD},
    words::Word,
};
use std::{collections::HashMap, sync::Arc};
use wusel_gpu::rests::Rests;
use wusel_formats_s2::content::io::{self, ButtonColor};

/// Views smaller than this get the layout for small views.
pub const LARGE: (u32, u32) = (640, 480);
/// The smallest view everything fits into.
pub const SMALLEST: (u32, u32) = (480, 270);
/// How long a value the player set is shown before the game has it.
const PENDING_MS: u64 = 3000;
const DOUBLE_CLICK_MS: u64 = 400;
/// A question is not answered sooner: the click was meant for something else.
const ANSWER_MS: u64 = 500;
/// Windows this close to another one or the edge join it.
const SNAP: i32 = 8;
const NAME_LENGTH: usize = 40;
/// Which button of the bar opens the letters.
const POST: usize = 3;
/// How much darker the land is in a pause, of 255.
const PAUSE: u8 = 125;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Seat {
    /// One player in front of the screen: windows as in the original.
    #[default]
    Desk,
    /// Several players on one screen, or one far away: one window at a time,
    /// with everything as large as the view allows.
    Couch,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reply {
    pub actions: Vec<Action>,
    /// The interface used the event; otherwise it is meant for the world.
    pub taken: bool,
}

struct Open {
    id: u32,
    window: Window,
    state: State,
    at: (i32, i32),
    folded: bool,
    pinned: bool,
    /// Item chosen with keys: its place in the window.
    chosen: Option<Rect>,
    /// The keys change the chosen slider, list or map.
    adjust: bool,
}

/// In place of a window: a button of the bar.
const ON_BAR: u32 = u32::MAX;

/// What a pointer button is held on.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Held {
    Item { window: u32, at: Rect },
    Handle { window: u32, handle: Handle, grab: (i32, i32), moved: bool },
    World { window: u32, number: u32, last: (i32, i32) },
    Map { window: u32 },
    Bar(usize),
}

pub struct Ui {
    pub look: Arc<Look>,
    pub options: Options,
    /// Paints the stone border around large views.
    pub border: bool,
    /// Paints the pointer; off where the system's own is shown.
    pub show_pointer: bool,
    /// The map is being dragged.
    pub scrolls: bool,
    /// A finger is the pointer: it is over something only while it is down.
    pub touch: bool,
    /// The system has a keyboard on the screen: fingers and a mouse write with that one.
    pub system_keyboard: bool,
    /// The window somebody writes in with it, and how often that has begun.
    writes: Option<u32>,
    turns: u32,
    /// Whether the places for buildings are shown. If this is set, the first game's panel has a
    /// button for them; there the original only knows a click with both mouse buttons.
    pub aid: Option<bool>,
    /// So far down numbers of the client reach in the upper right corner (0: there are none).
    pub corner: i32,
    /// Buttons for fingers over the land, with their places in the interface's own pixels.
    pub fingers: Vec<wusel_players::fingers::Button>,
    /// Where the "?" is for them, over the land, too; none: at the panel, as large as its buttons.
    pub question: Option<Rect>,
    scale: u32,
    size: (i32, i32),
    small: bool,
    windows: Vec<Open>,
    /// Where windows of a kind were closed.
    places: HashMap<u8, (i32, i32)>,
    pointer: Option<(i32, i32)>,
    /// The button that it rests on: its window, and where it is in that.
    rests: Rests<(u32, Rect)>,
    held: Option<Held>,
    last_title: Option<(u32, u64)>,
    road: Option<Road>,
    pending: Vec<(Setting, u8, u64)>,
    pending_order: Option<(Vec<Cargo>, u64)>,
    pending_sites: Option<(BuildOrder, u64)>,
    now: u64,
    newest: Option<u32>,
    /// The question that is open, and since when; and the one that was answered last.
    asked: Option<(u64, u64)>,
    answered: Option<u64>,
    /// What was to be read last in a lesson.
    lesson: Option<u64>,
    /// Keys or a controller were used last.
    keys: bool,
    bar: Option<usize>,
    next_id: u32,
    next_world: u32,
    /// With the first game's interface: the place the player has pointed at.
    mark: Option<Point>,
    /// What the first game's map shows alone; it stays when the map is closed.
    sought: Option<Sought>,
    /// The view was moved to the place of a message.
    away: bool,
    /// The match is paused.
    pub paused: bool,
    /// What the help for the keyboard says, if the keys are not those of the original.
    pub key_help: Option<Arc<str>>,
    /// The land was clicked last: no window's title is coloured.
    on_land: bool,
    /// Where the pointer should go now.
    jump: Option<(i32, i32)>,
    /// The window the pointer has jumped into, and where it was before.
    jumped: Option<(u32, (i32, i32))>,
}

/// The field somebody writes in with the keyboard of the system.
pub struct Writing {
    /// Another one every time.
    pub turn: u32,
    pub text: String,
    pub most: usize,
    /// In the interface's pixels, with the button that takes the text.
    pub at: Rect,
}

/// A window as it is on the screen.
pub struct Shown {
    pub window: Window,
    pub at: Rect,
    pub placed: Placed,
}

impl Ui {
    /// `width` and `height`: the player's view in pixels of the screen.
    pub fn new(look: Arc<Look>, options: Options, width: u32, height: u32, seat: Seat) -> Self {
        let mut ui = Self {
            look,
            options,
            border: true,
            show_pointer: true,
            scrolls: false,
            touch: false,
            system_keyboard: false,
            writes: None,
            turns: 0,
            aid: None,
            corner: 0,
            fingers: Vec::new(),
            question: None,
            scale: 1,
            size: (0, 0),
            small: false,
            windows: Vec::new(),
            places: HashMap::new(),
            pointer: None,
            rests: Rests::default(),
            held: None,
            last_title: None,
            road: None,
            pending: Vec::new(),
            pending_order: None,
            pending_sites: None,
            now: 0,
            newest: None,
            asked: None,
            answered: None,
            lesson: None,
            keys: false,
            bar: None,
            next_id: 0,
            next_world: 0,
            mark: None,
            sought: None,
            away: false,
            paused: false,
            key_help: None,
            on_land: false,
            jump: None,
            jumped: None,
        };
        ui.resize(width, height, seat, None);
        ui
    }

    /// Pixels of the screen for one of the interface's. Only whole numbers:
    /// the original's letters look bad otherwise.
    pub fn best_scale(width: u32, height: u32, seat: Seat) -> u32 {
        let fits = |w: u32, h: u32| (width / w).min(height / h);
        match seat {
            Seat::Desk if width >= LARGE.0 && height >= LARGE.1 => fits(800, 520).max(1),
            _ => fits(SMALLEST.0, SMALLEST.1).max(1),
        }
    }

    /// [`Self::best_scale`] for this interface: the first game's windows are small.
    pub fn fitting_scale(&self, width: u32, height: u32, seat: Seat) -> u32 {
        match seat {
            Seat::Desk if self.is_first() => (width / 480).min(height / 300).max(1),
            _ => Self::best_scale(width, height, seat),
        }
    }

    /// A scale of `percent` of the `usual` one: the next whole number, as far as the smallest view
    /// has room. The usual one is always possible.
    pub fn sized(usual: u32, percent: u32, width: u32, height: u32) -> u32 {
        let most = (width / SMALLEST.0).min(height / SMALLEST.1).max(usual);
        // (what lies in the middle of two goes the way that was asked for)
        let half = if percent < 100 { 49 } else { 50 };
        ((usual * percent + half) / 100).clamp(1, most)
    }

    pub fn resize(&mut self, width: u32, height: u32, seat: Seat, scale: Option<u32>) {
        self.scale = scale.unwrap_or_else(|| self.fitting_scale(width, height, seat)).max(1);
        self.size = ((width / self.scale) as i32, (height / self.scale) as i32);
        self.small = seat == Seat::Couch
            || self.size.0 < LARGE.0 as i32
            || self.size.1 < LARGE.1 as i32;
        self.held = None;
    }

    /// Whether this is the first game's interface.
    pub(crate) fn is_first(&self) -> bool {
        self.look.first.is_some()
    }

    /// One window at a time.
    fn single(&self) -> bool {
        self.small || self.is_first()
    }

    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// Size of the view in the interface's own pixels.
    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    pub fn is_small(&self) -> bool {
        self.small
    }

    /// The road being built, to be shown on the map.
    pub fn road(&self) -> Option<&Road> {
        self.road.as_ref()
    }

    pub fn windows(&self) -> Vec<Window> {
        self.windows.iter().map(|w| w.window).collect()
    }

    /// While this is true, arrow keys and a controller's stick belong to the
    /// interface and not to the map.
    pub fn wants_keys(&self) -> bool {
        // (the window of a lesson stands beside the match all the time)
        self.bar.is_some() || self.windows.iter().any(|w| w.window != Window::Lesson || w.chosen.is_some())
    }

    /// The point whose window is open, to be marked on the map.
    pub fn chosen_point(&self) -> Option<Point> {
        self.windows.iter().rev().find_map(|w| match w.window {
            Window::Node(p) => Some(p),
            _ => None,
        })
        .or(self.mark)
    }

    fn view(&self) -> Rect {
        rect(0, 0, self.size.0, self.size.1)
    }

    pub(crate) fn ctx<'a>(&'a self, game: &'a dyn Game) -> Ctx<'a> {
        Ctx {
            look: &self.look,
            game,
            opt: &self.options,
            touch: self.touch,
            small: self.small.then_some(self.size),
            road: self.road.as_ref(),
            pending: &self.pending,
            pending_order: self.pending_order.as_ref().map(|o| o.0.as_slice()),
            pending_sites: self.pending_sites.as_ref().map(|o| &o.0),
            sought: self.sought,
            key_help: self.key_help.as_deref().unwrap_or(&self.look.texts.keys),
        }
    }

    fn place(&self, game: &dyn Game, w: &Open) -> Placed {
        let cx = self.ctx(game);
        let layout = window::build(w.window, &cx, &w.state);
        layout::place(&self.look, layout, cx.small, w.state.fold)
    }

    /// Where a window of this size is.
    fn area(&self, w: &Open, size: (i32, i32)) -> Rect {
        let h = if w.folded { frame::FOLDED } else { size.1 };
        if self.single() {
            let (x, y) = match self.is_first() {
                // Always at the same place, just above the panel.
                true if size.0 == first::WINDOW.0 => (self.panel().x + 96, self.panel().y - 19 - h),
                true => ((self.size.0 - size.0) / 2, self.panel().y - 19 - h),
                false => ((self.size.0 - size.0) / 2, (self.size.1 - h) / 2),
            };
            return rect(x.max(0), y.max(0), size.0, h);
        }
        rect(w.at.0, w.at.1, size.0, h).kept_in(self.view())
    }

    /// The windows that are seen, lowest first.
    pub fn shown(&self, game: &dyn Game) -> Vec<Shown> {
        let first = if self.single() { self.windows.len().saturating_sub(1) } else { 0 };
        self.windows[first..]
            .iter()
            .map(|w| {
                let placed = self.place(game, w);
                Shown { window: w.window, at: self.area(w, placed.size), placed }
            })
            .collect()
    }

    // --- Opening and closing ---

    /// Opens a window, or closes it when it is open already.
    pub fn toggle(&mut self, game: &dyn Game, window: Window) {
        if let Some(i) = self.windows.iter().position(|w| w.window == window) {
            if self.single() && i + 1 < self.windows.len() {
                let w = self.windows.remove(i);
                self.windows.push(w);
            } else {
                self.close(i);
            }
            return;
        }
        self.open(game, window);
    }

    pub fn open(&mut self, game: &dyn Game, window: Window) {
        let window = match window {
            Window::World(NEW_WORLD) => {
                self.next_world += 1;
                Window::World(self.next_world)
            }
            w => w,
        };
        if !window.many()
            && let Some(i) = self.windows.iter().position(|w| w.window.kind() == window.kind())
        {
            self.close(i);
        }
        // The first game's windows take each other's place; only a question or the keys on the
        // screen come on top.
        if self.is_first() && !matches!(window, Window::Letters | Window::EndGame | Window::Asked) {
            self.close_all();
        }
        let state = window.first_state(&self.ctx(game));
        self.next_id += 1;
        let mut open = Open {
            id: self.next_id,
            window,
            state,
            at: (0, 0),
            folded: false,
            pinned: false,
            chosen: None,
            adjust: false,
        };
        let size = self.place(game, &open).size;
        let middle = (self.size.0 / 2 - size.0 / 2, self.size.1 / 2 - size.1 / 2);
        open.at = match (self.places.get(&window.kind()), self.pointer) {
            // The first button comes to lie below the pointer.
            (_, Some((x, y))) if window.at_pointer() && self.is_first() => (x - size.0 / 4, y - 84),
            // Beside the place, which stays to be seen.
            (_, Some((x, y))) if window.at_pointer() => {
                let right = x + 40 + size.0 <= self.size.0;
                let up = if matches!(window, Window::House(_)) { size.1 / 2 + 10 } else { 49 };
                (if right { x + 40 } else { x - 40 - size.0 }, y - up)
            }
            (Some(at), _) => *at,
            // At the side: one plays on beside it.
            _ if window == Window::Lesson => (self.size.0 - size.0 - 24, self.corner.max(24) + 6),
            _ => middle,
        };
        // A second one does not cover the first.
        while self.windows.iter().any(|w| w.at == open.at) {
            open.at = (open.at.0 + 16, open.at.1 + 20);
        }
        let area = rect(open.at.0, open.at.1, size.0, size.1).kept_in(self.view());
        open.at = (area.x, area.y);
        self.bar = None;
        self.on_land = false;
        if matches!(window, Window::Node(_) | Window::Road)
            && !self.options.still_pointer
            && !self.is_first()
            && let Some(from) = self.pointer
        {
            let to = node::first_button(&self.place(game, &open).items).map(|b| b.moved(open.at.0, open.at.1).center());
            self.jump = to.or(self.jump);
            self.jumped = to.map(|_| (open.id, from));
        }
        self.windows.push(open);
    }

    /// Where the pointer should go now, in the interface's pixels: into a window that was opened,
    /// or back.
    pub fn take_jump(&mut self) -> Option<(i32, i32)> {
        self.jump.take()
    }

    fn close(&mut self, i: usize) {
        let w = self.windows.remove(i);
        self.on_land = false;
        if let Some((_, back)) = self.jumped.take_if(|j| j.0 == w.id) {
            self.jump = Some(back);
        }
        if !w.window.at_pointer() {
            self.places.insert(w.window.kind(), w.at);
        }
        if let Some(Held::Item { window, .. } | Held::Handle { window, .. } | Held::World { window, .. }) = self.held
            && window == w.id
        {
            self.held = None;
        }
    }

    /// Closes this one if it is open.
    pub fn shut(&mut self, window: Window) {
        if let Some(i) = self.windows.iter().position(|w| w.window == window) {
            self.close(i);
        }
    }

    pub fn close_all(&mut self) {
        while !self.windows.is_empty() {
            self.close(self.windows.len() - 1);
        }
    }

    fn index(&self, id: u32) -> Option<usize> {
        self.windows.iter().position(|w| w.id == id)
    }

    fn is_modal(&self, game: &dyn Game) -> bool {
        self.windows.last().is_some_and(|w| self.place(game, w).modal)
    }

    // --- The bar at the bottom ---

    fn bar_shown(&self) -> bool {
        !self.small || self.is_first() || self.windows.is_empty()
    }

    /// Where the first game's panel is.
    fn panel(&self) -> Rect {
        rect((self.size.0 - panel::SIZE.0) / 2, self.size.1 - panel::SIZE.1, panel::SIZE.0, panel::SIZE.1)
    }

    /// The buttons that are always there, if they are.
    pub fn bar(&self, game: &dyn Game) -> Vec<Item> {
        if self.bar_shown() { self.bar_items(game) } else { Vec::new() }
    }

    fn bar_items(&self, game: &dyn Game) -> Vec<Item> {
        if self.is_first() {
            let state = Panel {
                game,
                mark: self.mark,
                open: self.windows.last().map(|w| w.window),
                road: self.road.is_some(),
                away: self.away,
                lit: self.now / 600 % 2 == 0,
                aid: self.aid,
                help: self.options.help,
                question: self.question,
            };
            let mut all = state.items(self.panel());
            all.extend(self.reminder(game));
            all.extend(self.task(game));
            return all;
        }
        let s = self.look.size(Pic::Part(Part::Bar));
        let (x, y) = ((self.size.0 - s.w) / 2 + 44, self.size.1 - s.h + 4);
        let post = if game.messages().is_empty() { io::NO_MESSAGE } else { io::NEW_MESSAGE };
        let t = |n| self.look.texts.game(n);
        let help = self.options.help.then(|| {
            // beside the bar, in a narrow view above its end
            let right = (self.size.0 + s.w) / 2;
            let beside = if right + 36 <= self.size.0 { rect(right + 2, self.size.1 - 34, 32, 32) } else { rect(right - 34, self.size.1 - s.h - 34, 32, 32) };
            let at = self.question.unwrap_or(beside);
            item::icon(at, ButtonColor::Grey, io::HELP, Word::Help.get(self.look.language), Act::Game(Action::Help))
        });
        [
            (io::MAP, t(238), Act::Open(Window::Map)),
            (io::MAIN_MENU, t(175), Act::Open(Window::MainMenu)),
            (io::BUILDING_HELP, t(253), Act::Game(Action::ToggleAid)),
            (post, t(179), Act::Open(Window::Post)),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (pic, tip, act))| {
            let at = rect(x + 37 * i as i32, y, 37, 32);
            item::icon(at, ButtonColor::Green, pic, tip, act).face(Face::Flat(ButtonColor::Green))
        })
        .chain(self.reminder(game))
        .chain(self.task(game))
        .chain(help)
        .collect()
    }

    /// What the player is asked and has not answered yet.
    fn question(&self, game: &dyn Game) -> Option<Asked> {
        game.asked().filter(|a| self.answered != Some(a.id))
    }

    /// Leads to the question while its window is closed: a button above the bar.
    fn reminder(&self, game: &dyn Game) -> Option<Item> {
        let a = self.question(game).filter(|_| self.windows.iter().all(|w| w.window != Window::Asked))?;
        let (font, high) = if self.is_first() { (Font::Small, 16) } else { (Font::Medium, layout::SMALL_BUTTON) };
        let text = self.look.shorten(font, a.text.lines().next().unwrap_or_default(), (self.size.0 - 60).min(320));
        let width = self.look.width(font, &text) + 20;
        let bar = if self.is_first() { panel::SIZE.1 } else { self.look.size(Pic::Part(Part::Bar)).h };
        let at = rect((self.size.0 - width) / 2, self.size.1 - bar - high - 6, width, high);
        Some(item::words(at, ButtonColor::Grey, &text, font, Act::Open(Window::Asked)).tip(a.text))
    }

    /// The same for the window of a lesson, above it: what to do now.
    fn task(&self, game: &dyn Game) -> Option<Item> {
        let l = game.lesson().filter(|_| self.windows.iter().all(|w| w.window != Window::Lesson))?;
        let (words, color) = match l.tasks.get(l.done) {
            Some(task) => (task, ButtonColor::Grey),
            None => (&l.title, ButtonColor::Green),
        };
        let (font, high) = (Font::Medium, layout::SMALL_BUTTON);
        let text = self.look.shorten(font, words, (self.size.0 - 60).min(420));
        let width = self.look.width(font, &text) + 20;
        let bar = if self.is_first() { panel::SIZE.1 } else { self.look.size(Pic::Part(Part::Bar)).h };
        let below = self.reminder(game).map_or(self.size.1 - bar - 6, |i| i.at.y - 4);
        let at = rect((self.size.0 - width) / 2, below - high, width, high);
        Some(item::words(at, color, &text, font, Act::Open(Window::Lesson)).tip(words.as_str()))
    }

    /// Something new is to be read in a lesson. Its window opens by itself at the beginning and at the
    /// end; whoever closes it finds each task above the bar.
    fn learn(&mut self, game: &dyn Game) -> bool {
        let lesson = game.lesson();
        let id = lesson.as_ref().map(|l| l.id);
        let before = std::mem::replace(&mut self.lesson, id);
        if id == before {
            return false;
        }
        let Some(lesson) = lesson else {
            self.shut(Window::Lesson);
            return false;
        };
        let is_open = self.windows.iter().any(|w| w.window == Window::Lesson);
        let free = self.road.is_none() && self.held.is_none() && !self.is_modal(game);
        if !is_open && free && (before.is_none() || lesson.is_over()) {
            self.open(game, Window::Lesson);
        }
        true
    }

    /// The lines about the goal of the match, with their places in the upper right corner.
    pub fn goal_lines(&self, game: &dyn Game) -> Vec<(Rect, String)> {
        let font = self.goal_font();
        let line = self.look.height(font) + 3;
        // (beside the figure in the corner)
        let (right, top) = if self.border && !self.small { (self.size.0 - 40, 20) } else { (self.size.0 - 8, 6) };
        let top = if self.corner > 0 { top.max(self.corner + 4) } else { top };
        let one = |(n, text): (i32, String)| {
            let text = self.look.shorten(font, &text, right - 8);
            let width = self.look.width(font, &text);
            (rect(right - width, top + n * line, width, line), text)
        };
        (0..).zip(game.goal()).map(one).collect()
    }

    fn goal_font(&self) -> Font {
        if self.is_first() { Font::Small } else { Font::Medium }
    }

    // --- Input ---

    /// Time passes: `now` in milliseconds from any beginning. Closes windows
    /// of what no longer exists.
    pub fn tick(&mut self, game: &dyn Game, now: u64) -> Vec<Action> {
        self.now = now;
        let on = self.pointed(game).filter(|_| !self.keys && self.held.is_none());
        let at = self.pointer.map_or((0.0, 0.0), |(x, y)| (x as f32, y as f32));
        self.rests.look(on, at, now as f64 / 1000.0);
        let settings = game.settings();
        self.pending.retain(|(s, v, end)| *end > now && ctx_value(&settings, game, *s) != Some(*v));
        if self.pending_order.as_ref().is_some_and(|(o, end)| *end <= now || *o == settings.transport) {
            self.pending_order = None;
        }
        if self.pending_sites.as_ref().is_some_and(|(o, end)| *end <= now || *o == game.build_order()) {
            self.pending_sites = None;
        }
        let gone = |w: &Open| match w.window {
            Window::House(p) | Window::Demolish(p) => game.house(p).is_none(),
            Window::Trade(p) => game.trade(p).is_none(),
            Window::Extra(e) => e.is_question() && game.extra(e).is_none(),
            _ => false,
        };
        while let Some(i) = self.windows.iter().position(gone) {
            self.close(i);
        }
        let asked = self.question(game).map(|a| a.id);
        let is_new = asked.is_some() && asked != self.asked.map(|a| a.0);
        if asked != self.asked.map(|a| a.0) {
            self.asked = asked.map(|id| (id, now));
            if asked.is_none() {
                self.shut(Window::Asked);
            }
            // (somebody who builds a road, holds something or has to answer another question finds
            // it above the bar)
            let is_open = self.windows.iter().any(|w| w.window == Window::Asked);
            if is_new && !is_open && self.road.is_none() && self.held.is_none() && !self.is_modal(game) {
                self.open(game, Window::Asked);
            }
        }
        let newest = game.messages().last().map(|m| m.id);
        let came = self.learn(game) || newest > self.newest || is_new;
        self.newest = newest.max(self.newest);
        if came { vec![Action::Play(Click::Pigeon)] } else { Vec::new() }
    }

    pub fn event(&mut self, game: &dyn Game, event: Event) -> Reply {
        let mut out = Vec::new();
        let taken = match event {
            Event::Moved { x, y } => self.moved(game, x, y, &mut out),
            Event::Pressed(b) => {
                self.keys = false;
                self.bar = None;
                match b {
                    Button::Left => self.pressed(game, &mut out),
                    Button::Right => self.pressed_right(game, &mut out),
                    Button::Middle => self.over_window(game).is_some(),
                }
            }
            Event::Released(b) => self.released(game, b, &mut out),
            Event::Wheel(by) => self.wheel(game, by, &mut out),
            Event::Letter(c) => self.letter(game, c, &mut out),
            Event::Key(k) => self.key(game, k, &mut out),
            Event::Focus(w) => self.focus(game, w, &mut out),
        };
        Reply { actions: out, taken }
    }

    /// Topmost window below the pointer.
    fn over_window(&self, game: &dyn Game) -> Option<usize> {
        let (x, y) = self.pointer?;
        let low = if self.single() { self.windows.len().saturating_sub(1) } else { 0 };
        (low..self.windows.len()).rev().find(|i| {
            let w = &self.windows[*i];
            self.area(w, self.place(game, w).size).inset(-1).contains(x, y)
        })
    }

    /// The item below the pointer, in a window or on the bar.
    fn pointed(&self, game: &dyn Game) -> Option<(u32, Rect)> {
        let Some(window) = self.over_window(game) else {
            return self.over_bar(game).map(|i| (ON_BAR, self.bar_items(game)[i].at));
        };
        let w = self.windows.get(window).filter(|w| !w.folded)?;
        let placed = self.place(game, w);
        let item = Self::item_at(w, &placed, self.area(w, placed.size), self.pointer?)?;
        Some((w.id, placed.items[item].at))
    }

    fn moved(&mut self, game: &dyn Game, x: f32, y: f32, out: &mut Vec<Action>) -> bool {
        let scale = self.scale as f32;
        let (x, y) = ((x / scale).floor() as i32, (y / scale).floor() as i32);
        self.pointer = Some((x, y));
        self.keys = false;
        match self.held {
            Some(Held::Handle { window, handle: Handle::Title, grab, moved }) => {
                let Some(i) = self.index(window) else { return true };
                let to = (x - grab.0, y - grab.1);
                let far = |a: i32, b: i32| (a - b).abs() > 2;
                if moved || far(to.0, self.windows[i].at.0) || far(to.1, self.windows[i].at.1) {
                    self.held = Some(Held::Handle { window, handle: Handle::Title, grab, moved: true });
                    self.windows[i].at = to;
                    let area = self.area(&self.windows[i], self.place(game, &self.windows[i]).size);
                    let area = if self.options.snap_windows { self.snapped(game, i, area) } else { area };
                    self.windows[i].at = (area.x, area.y);
                }
                true
            }
            Some(Held::World { window, number, last }) => {
                self.held = Some(Held::World { window, number, last: (x, y) });
                let s = self.scale as i32;
                let (dx, dy) = ((last.0 - x) * s, (last.1 - y) * s);
                if (dx, dy) != (0, 0) {
                    out.push(Action::MoveWorld { window: number, dx, dy });
                }
                true
            }
            Some(Held::Map { window }) => {
                self.press_map(game, window, out);
                true
            }
            Some(Held::Item { window, at }) if self.options.quick_sliders => {
                // A slider follows the pointer.
                if let Some(i) = self.index(window) {
                    let w = &self.windows[i];
                    let p = self.place(game, w);
                    let a = self.area(w, p.size);
                    let found = p.items.iter().find(|i| i.at == at);
                    if let Some(Item { kind: Kind::Slider { max, value, setting, .. }, .. }) = found {
                        let y = a.y + at.y + 1;
                        let part = item::slider_part(at.moved(a.x, a.y), *max, x, y);
                        if let Some(SliderPart::Value(v)) = part
                            && v != *value
                        {
                            self.set(*setting, v, out);
                        }
                    }
                }
                true
            }
            Some(_) => true,
            None => self.over_window(game).is_some() || self.over_bar(game).is_some(),
        }
    }

    /// Joins a moved window to the nearest edges.
    fn snapped(&self, game: &dyn Game, moving: usize, a: Rect) -> Rect {
        let others = self.windows.iter().enumerate().filter(|(i, _)| *i != moving);
        let others: Vec<Rect> = others.map(|(_, w)| self.area(w, self.place(game, w).size)).collect();
        let view = self.view();
        let mut to = a;
        let (mut dx, mut dy) = (SNAP, SNAP);
        for o in &others {
            // One pixel between them for the black line.
            if a.y < o.bottom() + SNAP && o.y < a.bottom() + SNAP {
                for x in [o.right() + 2, o.x - a.w - 2, o.x, o.right() - a.w] {
                    if (x - a.x).abs() < dx {
                        (dx, to.x) = ((x - a.x).abs(), x);
                    }
                }
            }
            if a.x < o.right() + SNAP && o.x < a.right() + SNAP {
                for y in [o.bottom() + 2, o.y - a.h - 2, o.y, o.bottom() - a.h] {
                    if (y - a.y).abs() < dy {
                        (dy, to.y) = ((y - a.y).abs(), y);
                    }
                }
            }
        }
        for x in [0, view.w - a.w] {
            if (x - a.x).abs() < dx {
                (dx, to.x) = ((x - a.x).abs(), x);
            }
        }
        for y in [0, view.h - a.h] {
            if (y - a.y).abs() < dy {
                (dy, to.y) = ((y - a.y).abs(), y);
            }
        }
        to.kept_in(view)
    }

    fn over_bar(&self, game: &dyn Game) -> Option<usize> {
        let (x, y) = self.pointer.filter(|_| self.bar_shown())?;
        self.bar_items(game).iter().position(|i| i.at.contains(x, y))
    }

    fn frame(&self, w: &Open, p: &Placed, active: bool) -> Frame {
        let at = self.area(w, p.size);
        let at = rect(at.x, at.y, p.size.0, p.size.1);
        let mut f = Frame {
            at,
            active,
            folded: w.folded,
            pinned: w.pinned,
            modal: p.modal || self.small,
            answer: (w.window == Window::EndGame || w.window == Window::Mission && p.modal) && !self.small,
            first: p.first,
            can_pin: self.options.pin_windows && (w.pinned || self.pointer.is_some_and(|(x, y)| at.contains(x, y))),
            over: None,
            down: false,
        };
        match self.held {
            Some(Held::Handle { window, handle, .. }) if window == w.id => {
                let here = self.pointer.and_then(|(x, y)| f.handle(x, y)) == Some(handle);
                f.over = (here || handle == Handle::Title).then_some(handle);
                f.down = true;
            }
            None if !self.keys && !self.touch => {
                f.over = self.pointer.and_then(|(x, y)| f.handle(x, y)).filter(|h| *h != Handle::Title);
            }
            _ => {}
        }
        f
    }

    /// The item at the pointer, relative to its window.
    fn item_at(w: &Open, p: &Placed, area: Rect, pointer: (i32, i32)) -> Option<usize> {
        if w.folded {
            return None;
        }
        let (x, y) = (pointer.0 - area.x, pointer.1 - area.y);
        let at = |i: &Item| i.at.contains(x, y);
        let live = p.items.iter().rposition(|i| at(i) && (i.is_live() || i.off));
        live.or_else(|| p.items.iter().rposition(|i| at(i) && !i.tip.is_empty()))
    }

    fn pressed(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        let Some(pointer) = self.pointer else { return false };
        let Some(i) = self.over_window(game) else {
            if self.is_modal(game) {
                return true;
            }
            if let Some(b) = self.over_bar(game) {
                self.held = Some(Held::Bar(b));
                return true;
            }
            self.on_land = true;
            return false;
        };
        self.on_land = false;
        if i + 1 < self.windows.len() {
            if self.is_modal(game) {
                return true;
            }
            let w = self.windows.remove(i);
            self.windows.push(w);
        }
        let i = self.windows.len() - 1;
        let w = &self.windows[i];
        let (id, p) = (w.id, self.place(game, w));
        let area = self.area(w, p.size);
        if let Some(handle) = self.frame(w, &p, true).handle(pointer.0, pointer.1) {
            let grab = (pointer.0 - area.x, pointer.1 - area.y);
            // From here on the window moves from where it is seen.
            self.windows[i].at = (area.x, area.y);
            self.held = Some(Held::Handle { window: id, handle, grab, moved: false });
            return true;
        }
        let Some(n) = Self::item_at(w, &p, area, pointer) else { return true };
        let item = &p.items[n];
        if !item.is_live() {
            return true;
        }
        self.held = Some(Held::Item { window: id, at: item.at });
        let (x, y) = (pointer.0 - area.x, pointer.1 - area.y);
        match &item.kind {
            Kind::Slider { max, setting, .. } => {
                if let Some(SliderPart::Value(v)) = item::slider_part(item.at, *max, x, y) {
                    self.set(*setting, v, out);
                }
            }
            Kind::Map { .. } | Kind::Around { .. } => {
                self.held = Some(Held::Map { window: id });
                self.press_map(game, id, out);
            }
            Kind::World { window } => {
                let s = self.scale as i32;
                let (x, y) = ((x - item.at.x) * s, (y - item.at.y) * s);
                out.push(Action::PressWorld { window: *window, x, y });
            }
            kind @ (Kind::List { .. } | Kind::Page { .. }) => {
                let end = item::scroll_end(&self.look, item.at, kind);
                let count = item::visible(&self.look, item.at, kind) as i32;
                let by = if end > 0 && x >= item.at.right() - item::SCROLL_BAR {
                    // The arrows, or a page above or below.
                    if item::scroll_up(item.at).contains(x, y) {
                        -1
                    } else if item::scroll_down(item.at).contains(x, y) {
                        1
                    } else if y < item.at.y + item.at.h / 2 {
                        -count
                    } else {
                        count
                    }
                } else {
                    0
                };
                let state = &mut self.windows[i].state;
                state.scroll = (state.scroll.clamp(0, end) + by).clamp(0, end);
                if let (Kind::List { head, rows, .. }, 0) = (kind, by) {
                    let top = item.at.y + 2;
                    let row = (y - top) / item::row_height(&self.look) - !head.is_empty() as i32;
                    let n = (row + state.scroll) as usize;
                    if row >= 0 && row < count && n < rows.len() {
                        self.pick(game, i, n);
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// Chooses a row of a list. The name of a saved game goes into the field.
    fn pick(&mut self, game: &dyn Game, i: usize, n: usize) {
        let w = &mut self.windows[i];
        w.state.pick = Some(n);
        if w.window == Window::Save
            && let Some(s) = game.saves().get(n)
        {
            w.state.text = s.name.clone();
        }
    }

    fn press_map(&mut self, game: &dyn Game, id: u32, out: &mut Vec<Action>) {
        let (Some(i), Some((x, y))) = (self.index(id), self.pointer) else { return };
        let w = &self.windows[i];
        let p = self.place(game, w);
        let area = self.area(w, p.size);
        for item in &p.items {
            if let Kind::Around { outline, look } = &item.kind {
                let a = item.at.moved(area.x, area.y);
                let (dx, dy) = (x - a.x - a.w / 2, y - a.y - a.h / 2);
                let to = if look.large { outline.around(dx, dy.div_euclid(2)) } else { outline.around(2 * dx, dy) };
                out.extend(to.map(Action::GoTo));
                // The original's map has done its duty then.
                if !self.options.direct_windows {
                    self.held = None;
                    self.close(i);
                }
                return;
            }
            if let Kind::Map { outline, .. } = &item.kind {
                let a = item.at.moved(area.x, area.y);
                let (x, y) = ((x - a.x).clamp(0, a.w - 1), (y - a.y).clamp(0, a.h - 1));
                let (column, row) = (x * outline.columns() / a.w.max(1), y * outline.height as i32 / a.h.max(1));
                out.push(Action::GoTo(outline.node(column, row)));
            }
        }
    }

    fn pressed_right(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        let (Some(i), Some(pointer)) = (self.over_window(game), self.pointer) else {
            let modal = self.is_modal(game);
            if modal || !self.is_first() {
                return modal;
            }
            let Some(button) = self.over_bar(game) else { return false };
            self.special_bar(game, button, out);
            return true;
        };
        let w = &self.windows[i];
        let p = self.place(game, w);
        let area = self.area(w, p.size);
        let world = Self::item_at(w, &p, area, pointer).and_then(|n| match p.items[n].kind {
            Kind::World { window } => Some(window),
            _ => None,
        });
        let special = Self::item_at(w, &p, area, pointer).filter(|n| !p.items[*n].off).map(|n| p.items[n].special.clone());
        let id = w.id;
        if let Some(act) = special.filter(|act| *act != Act::Nothing) {
            // (with both buttons the left one is held)
            self.held = None;
            out.push(Action::Play(Click::Button));
            self.run(game, id, act, out);
            return true;
        }
        if let Some(number) = world {
            self.held = Some(Held::World { window: w.id, number, last: pointer });
        } else if !p.modal && !w.pinned && (i + 1 == self.windows.len() || !self.is_modal(game)) {
            self.close(i);
            out.push(Action::Play(Click::Button));
        }
        true
    }

    /// The first game's special click on a button of the panel: the first one shows places for buildings, that of the map
    /// goes to the castle. The one that pulls down asks here too.
    fn special_bar(&mut self, game: &dyn Game, button: usize, out: &mut Vec<Action>) {
        self.held = None;
        match button {
            0 => out.extend([Action::Play(Click::Button), Action::ToggleAid]),
            1 if self.mark.is_some() => self.press_bar(game, 1, out),
            2 => {
                let castle = game.headquarters().map(Action::GoTo);
                out.extend(castle.into_iter().flat_map(|go| [Action::Play(Click::Button), go]));
            }
            _ => {}
        }
    }

    /// The first game's special click on a place: what is there tells about itself, an enemy's house can be attacked,
    /// a road that is being built comes to its end here. `None`: nothing of that.
    pub fn press_special(&mut self, game: &dyn Game, at: Point) -> Option<Vec<Action>> {
        if !self.is_first() || game.first().is_some_and(|f| f.wants_castle) {
            return None;
        }
        self.held = None;
        if self.road.is_some() {
            return Some(self.end_road(game, at));
        }
        self.mark = Some(at);
        let node = game.node(at);
        let window = match () {
            _ if game.house(at).is_some() => Window::House(at),
            _ if node.flag.is_some() || node.attack.is_some() => Window::Node(at),
            _ => return None,
        };
        if self.windows().last() != Some(&window) {
            self.open(game, window);
        }
        Some(Vec::new())
    }

    /// Continues the road to a place and finishes it there, with a flag if one fits.
    fn end_road(&mut self, game: &dyn Game, at: Point) -> Vec<Action> {
        let mut out = Vec::new();
        let there = |road: &Road| road.points.last() == Some(&at);
        if !self.road.as_ref().is_some_and(there) {
            out = self.press_point(game, at);
        }
        let node = game.node(at);
        if self.road.as_ref().is_some_and(|road| there(road) && !road.route.is_empty())
            && (node.flag.is_some() || node.free_for_flag)
        {
            self.finish_road(&mut out);
        }
        out
    }

    fn released(&mut self, game: &dyn Game, button: Button, out: &mut Vec<Action>) -> bool {
        let held = match (self.held, button) {
            (Some(h @ Held::World { .. }), Button::Right) => h,
            (Some(h), Button::Left) if !matches!(h, Held::World { .. }) => h,
            _ => return false,
        };
        self.held = None;
        let Some(pointer) = self.pointer else { return true };
        match held {
            Held::World { .. } | Held::Map { .. } => {}
            Held::Bar(b) => {
                if self.over_bar(game) == Some(b) {
                    self.press_bar(game, b, out);
                }
            }
            Held::Handle { window, handle, moved, .. } => {
                let Some(i) = self.index(window) else { return true };
                let p = self.place(game, &self.windows[i]);
                let frame = self.frame(&self.windows[i], &p, true);
                if frame.handle(pointer.0, pointer.1) != Some(handle) {
                    return true;
                }
                match handle {
                    Handle::Close => {
                        self.close(i);
                        out.push(Action::Play(Click::Button));
                    }
                    Handle::Fold => self.fold(i, out),
                    Handle::Pin => {
                        self.windows[i].pinned ^= true;
                        out.push(Action::Play(Click::Pin));
                    }
                    Handle::Title if !moved => {
                        let twice = self
                            .last_title
                            .is_some_and(|(id, t)| id == window && self.now - t < DOUBLE_CLICK_MS);
                        self.last_title = Some((window, self.now));
                        if twice && self.options.pin_windows && !p.modal {
                            self.fold(i, out);
                            self.last_title = None;
                        }
                    }
                    Handle::Title => {}
                }
            }
            Held::Item { window, at } => {
                let Some(i) = self.index(window) else { return true };
                let w = &self.windows[i];
                let p = self.place(game, w);
                let area = self.area(w, p.size);
                let Some(n) = Self::item_at(w, &p, area, pointer) else { return true };
                let item = p.items[n].clone();
                if item.at != at || !item.is_live() {
                    return true;
                }
                match &item.kind {
                    Kind::Slider { max, value, setting, .. } => {
                        let (x, y) = (pointer.0 - area.x, pointer.1 - area.y);
                        match item::slider_part(at, *max, x, y) {
                            Some(SliderPart::Less) => self.step(*setting, *value, *max, -1, out),
                            Some(SliderPart::More) => self.step(*setting, *value, *max, 1, out),
                            _ => {}
                        }
                    }
                    Kind::Button { .. } => {
                        out.push(Action::Play(Click::Button));
                        self.run(game, window, item.act, out);
                    }
                    Kind::Edit { .. } if self.system_keyboard => {
                        out.push(Action::Play(Click::Button));
                        self.turns += 1;
                        self.writes = Some(window);
                    }
                    Kind::Edit { text } if self.touch => {
                        out.push(Action::Play(Click::Button));
                        self.open_letters(game, text);
                    }
                    _ => {}
                }
            }
        }
        true
    }

    /// The keyboard of the system is there for the topmost window.
    pub fn is_writing(&self) -> bool {
        self.writes.is_some() && self.windows.last().map(|w| w.id) == self.writes
    }

    /// Somebody put it away. The window stays, and what is in its field.
    pub fn stop_writing(&mut self) {
        self.writes = None;
    }

    pub fn writing(&self, game: &dyn Game) -> Option<Writing> {
        let w = self.windows.last().filter(|_| self.is_writing())?;
        let p = self.place(game, w);
        let a = self.area(w, p.size);
        let (field, text) = p.items.iter().find_map(|i| match &i.kind {
            Kind::Edit { text } => Some((i.at, text.clone())),
            _ => None,
        })?;
        let button = p.items.iter().find(|i| matches!(i.act, Act::All(_) | Act::Done)).map_or(field, |i| i.at);
        let (top, bottom) = (field.y.min(button.y), (field.y + field.h).max(button.y + button.h));
        let at = rect(a.x + field.x, a.y + top, field.w, bottom - top);
        Some(Writing { turn: self.turns, text, most: NAME_LENGTH, at })
    }

    /// Letters on the screen for the field with this text.
    fn open_letters(&mut self, game: &dyn Game, text: &str) {
        if self.windows.last().is_none_or(|w| w.window == Window::Letters) {
            return;
        }
        self.open(game, Window::Letters);
        if let Some(w) = self.windows.last_mut()
            && text != game.save_name()
        {
            // (a name that was only suggested makes room for the player's own)
            w.state.text = text.to_string();
        }
    }

    fn fold(&mut self, i: usize, out: &mut Vec<Action>) {
        self.windows[i].folded ^= true;
        out.push(Action::Play(Click::Fold));
    }

    fn press_bar(&mut self, game: &dyn Game, b: usize, out: &mut Vec<Action>) {
        out.push(Action::Play(Click::Button));
        match self.bar_items(game).swap_remove(b).act {
            Act::Open(w) => {
                self.toggle(game, w);
                // A message of the first game shows its place at once.
                let news = game.messages().into_iter().next().filter(|_| w == Window::Post && self.is_first());
                if let Some(at) = news.and_then(|m| m.at) {
                    out.push(Action::GoTo(at));
                    self.away = true;
                }
            }
            Act::Game(a) => {
                self.away &= a != Action::GoBack;
                out.push(a);
            }
            Act::StartRoad { at, water } => out.extend(self.start_road(at, water)),
            Act::StopRoad => {
                self.road = None;
                out.push(Action::RoadChanged);
            }
            _ => {}
        }
    }

    fn wheel(&mut self, game: &dyn Game, by: i32, out: &mut Vec<Action>) -> bool {
        let (Some(i), Some(pointer)) = (self.over_window(game), self.pointer) else {
            return false;
        };
        let w = &self.windows[i];
        let p = self.place(game, w);
        let area = self.area(w, p.size);
        let Some(n) = Self::item_at(w, &p, area, pointer) else { return true };
        let item = &p.items[n];
        match &item.kind {
            Kind::Slider { max, value, setting, .. } if self.options.quick_sliders && !item.off => {
                self.step(*setting, *value, *max, by.signum(), out);
            }
            kind @ (Kind::List { .. } | Kind::Page { .. }) => {
                let end = item::scroll_end(&self.look, item.at, kind);
                let state = &mut self.windows[i].state;
                state.scroll = (state.scroll.clamp(0, end) - 3 * by).clamp(0, end);
            }
            _ => {}
        }
        true
    }

    fn step(&mut self, s: Setting, value: u8, max: u8, by: i32, out: &mut Vec<Action>) {
        // Volumes have a hundred steps.
        let by = if max > 20 { by * 5 } else { by };
        let new = (value as i32 + by).clamp(0, max as i32) as u8;
        if new != value {
            self.set(s, new, out);
        }
    }

    fn set(&mut self, s: Setting, value: u8, out: &mut Vec<Action>) {
        self.pending.retain(|p| p.0 != s);
        self.pending.push((s, value, self.now + PENDING_MS));
        out.push(Action::Set(s, value));
    }

    /// What the client shows instead of this window.
    fn elsewhere(&self, w: Window) -> Option<Action> {
        match w {
            Window::Save | Window::Load if self.options.client_saves => Some(Action::Saves { load: w == Window::Load }),
            Window::EndGame if self.options.client_asks => Some(Action::AskToLeave),
            _ => None,
        }
    }

    /// Does what a control of the window `id` stands for.
    fn run(&mut self, game: &dyn Game, id: u32, act: Act, out: &mut Vec<Action>) {
        let Some(i) = self.index(id) else {
            // The window closed itself with the first of several acts.
            match act {
                Act::Game(a) => out.push(a),
                Act::Open(w) => match self.elsewhere(w) {
                    Some(a) => out.push(a),
                    None => self.open(game, w),
                },
                _ => {}
            }
            return;
        };
        let w = &mut self.windows[i];
        let s = &mut w.state;
        match act {
            Act::Nothing => {}
            Act::Game(Action::Set(s, v)) => self.set(s, v, out),
            Act::Game(Action::SetTransport(order)) => {
                self.pending_order = Some((order.clone(), self.now + PENDING_MS));
                out.push(Action::SetTransport(order));
            }
            Act::Game(Action::SetBuildOrder { custom, order }) => {
                let new = BuildOrder { custom, order: order.clone(), usual: game.build_order().usual };
                self.pending_sites = Some((new, self.now + PENDING_MS));
                out.push(Action::SetBuildOrder { custom, order });
            }
            Act::Game(Action::Answer { question, choice }) => {
                // (nobody means what lies there since a moment ago)
                if self.now >= self.asked.map_or(0, |a| a.1) + ANSWER_MS {
                    out.push(Action::Answer { question, choice });
                    self.answered = Some(question);
                    self.close(i);
                }
            }
            Act::Game(a) => out.push(a),
            Act::All(all) => {
                for a in all {
                    self.run(game, id, a, out);
                }
            }
            Act::Open(w) => match self.elsewhere(w) {
                Some(a) => out.push(a),
                None => self.toggle(game, w),
            },
            Act::Close => self.close(i),
            Act::Tab(n) => {
                (s.tab, s.fold, s.scroll) = (n, 0, 0);
                if w.window == Window::Post {
                    s.page = usize::MAX;
                }
            }
            Act::Sub(n) => (s.sub, s.fold) = (n, 0),
            Act::Page(n) => s.page = n,
            Act::Fold(n) => s.fold = n,
            Act::Pick(n) => s.pick = Some(n),
            Act::Count(n) => s.count = n,
            Act::Flip(bit) => s.flags ^= 1 << bit,
            Act::Hide(player) => s.hidden.toggle(player),
            Act::Scroll(by) => {
                let p = self.place(game, &self.windows[i]);
                let page = p.items.iter().find(|i| matches!(i.kind, Kind::Page { .. }));
                let end = page.map_or(0, |i| item::scroll_end(&self.look, i.at, &i.kind));
                let s = &mut self.windows[i].state;
                s.scroll = (s.scroll.clamp(0, end) + by).clamp(0, end);
            }
            Act::Seek(what) => {
                self.sought = what;
                if self.windows[i].window != Window::Map {
                    self.toggle(game, Window::Map);
                }
            }
            Act::Letter(c) => type_letter(&mut s.text, c),
            Act::Erase => _ = s.text.pop(),
            Act::Done => {
                let text = std::mem::take(&mut s.text);
                self.close(i);
                if let Some(below) = self.windows.last_mut().filter(|_| !text.trim().is_empty()) {
                    below.state.text = text;
                }
            }
            Act::StartRoad { at, water } => {
                self.close(i);
                out.extend(self.start_road(at, water));
            }
            Act::FinishRoad => {
                self.close(i);
                self.finish_road(out);
            }
            Act::StopRoad => {
                self.close(i);
                self.road = None;
                out.push(Action::RoadChanged);
            }
        }
    }

    /// The next clicks on the map build a road from the flag at `at`.
    pub fn start_road(&mut self, at: Point, water: bool) -> Vec<Action> {
        self.road = Some(Road { start: at, points: vec![at], route: Vec::new(), water });
        vec![Action::RoadChanged]
    }

    fn letter(&mut self, game: &dyn Game, c: char, out: &mut Vec<Action>) -> bool {
        if let Some(i) = self.windows.len().checked_sub(1) {
            let p = self.place(game, &self.windows[i]);
            if p.items.iter().any(|i| matches!(i.kind, Kind::Edit { .. })) {
                type_letter(&mut self.windows[i].state.text, c);
                return true;
            }
        }
        // In the post office: next and previous letter.
        let post = self.windows.last().is_some_and(|w| w.window == Window::Post);
        match c {
            '+' if post => self.turn(game, true, out),
            '-' if post => self.turn(game, false, out),
            'g' | 'G' if post => self.press_where(game, out, |a| matches!(a, Act::Game(Action::GoTo(_)))),
            _ => Key::for_letter(c).is_some_and(|k| self.key(game, k, out)),
        }
    }

    /// Presses the first control with such an act in the topmost window.
    fn press_where(&mut self, game: &dyn Game, out: &mut Vec<Action>, which: impl Fn(&Act) -> bool) -> bool {
        let Some(w) = self.windows.last() else { return false };
        let (id, p) = (w.id, self.place(game, w));
        let found = p.items.into_iter().find(|i| i.is_live() && which(&i.act));
        if let Some(i) = found {
            out.push(Action::Play(Click::Button));
            self.run(game, id, i.act, out);
            return true;
        }
        false
    }

    /// The next or previous page or tab of the topmost window.
    fn turn(&mut self, game: &dyn Game, next: bool, out: &mut Vec<Action>) -> bool {
        let Some(w) = self.windows.last() else { return false };
        let (id, p) = (w.id, self.place(game, w));
        let arrow = Show::Pic(Pic::io(if next { io::NEXT } else { io::PREVIOUS }));
        let is_arrow = |i: &&Item| {
            matches!(&i.kind, Kind::Button { show, .. } if *show == arrow)
                && matches!(i.act, Act::Page(_) | Act::Fold(_))
        };
        let mut act = p.items.iter().find(is_arrow).filter(|i| i.is_live()).map(|i| i.act.clone());
        if act.is_none() {
            // Tabs go round; a window with tabs in tabs turns the inner ones.
            type Tabs = Vec<(usize, bool, Act)>;
            let tabs = |inner: bool| -> Tabs {
                let all = p.items.iter().filter(|i| i.is_live());
                let mut tabs: Tabs = all
                    .filter_map(|i| match (&i.act, &i.kind) {
                        (Act::Tab(n), Kind::Button { face, on, .. }) if !inner => {
                            Some((*n, *on || *face == Face::Raised(ButtonColor::Green), i.act.clone()))
                        }
                        (Act::Sub(n), Kind::Button { face, on, .. }) if inner => {
                            Some((*n, *on || *face == Face::Raised(ButtonColor::Green), i.act.clone()))
                        }
                        _ => None,
                    })
                    .collect();
                tabs.sort_by_key(|t| t.0);
                tabs
            };
            for list in [tabs(false), tabs(true)] {
                let n = list.len();
                if n == 0 {
                    continue;
                }
                let at = list.iter().position(|t| t.1);
                let to = match at {
                    Some(at) => (at + if next { 1 } else { n - 1 }) % n,
                    None => 0,
                };
                act = Some(list[to].2.clone());
                break;
            }
        }
        match act {
            Some(act) => {
                out.push(Action::Play(Click::Button));
                self.run(game, id, act, out);
                self.choose_again(game);
            }
            None => return true,
        }
        true
    }

    fn key(&mut self, game: &dyn Game, key: Key, out: &mut Vec<Action>) -> bool {
        let open = |ui: &mut Self, w| {
            if !ui.is_modal(game) {
                ui.toggle(game, w);
            }
            true
        };
        match key {
            Key::Confirm => return self.confirm(game, out),
            Key::Special => return self.confirm_special(game, out),
            Key::Back => return self.back(game, out),
            Key::Next | Key::Previous => return self.turn(game, key == Key::Next, out),
            Key::Bar => {
                self.keys = true;
                if self.bar.is_none() && self.into_lesson(game) {
                    return true;
                }
                self.bar = match self.bar {
                    Some(_) => None,
                    None if self.bar_shown() => Some(1),
                    None => return open(self, Window::MainMenu),
                };
            }
            Key::Erase => {
                let Some(w) = self.windows.last_mut() else { return false };
                w.state.text.pop();
            }
            Key::Delete => {
                return self.windows.last().is_some_and(|w| w.window == Window::Post)
                    && self.press_where(game, out, |a| matches!(a, Act::Game(Action::DeleteMessage(_))));
            }
            Key::Map => return open(self, Window::Map),
            Key::MainMenu => return open(self, Window::MainMenu),
            Key::Messages => return open(self, Window::Post),
            Key::Stock => return open(self, Window::Stock),
            Key::Keyboard => return open(self, Window::Keyboard),
            Key::ReadMe => return open(self, Window::ReadMe),
            // (other rules' matches have no music of this game)
            Key::Music if game.kinds().is_some() => return true,
            Key::Music => return open(self, Window::Music),
            Key::GameMenu => return open(self, Window::GameMenu),
            Key::Load | Key::Save | Key::Quit => {
                let w = match key {
                    Key::Load => Window::Load,
                    Key::Save => Window::Save,
                    _ => Window::EndGame,
                };
                match self.elsewhere(w) {
                    Some(a) if !self.is_modal(game) => out.push(a),
                    Some(_) => {}
                    None => return open(self, w),
                }
            }
            Key::Productivity => out.push(Action::ToggleProductivity),
            Key::Headquarters => out.extend(game.headquarters().map(Action::GoTo)),
            Key::LastPlace => out.push(Action::GoBack),
            Key::Aid => out.push(Action::ToggleAid),
            Key::Names => out.push(Action::ToggleNames),
            Key::Zoom => out.push(Action::ToggleZoom),
            Key::Pause => out.push(Action::TogglePause),
            Key::Speed => out.push(Action::ToggleSpeed),
        }
        true
    }

    fn back(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        if self.bar.take().is_some() {
            return true;
        }
        if let Some(w) = self.windows.last_mut()
            && std::mem::take(&mut w.adjust)
        {
            return true;
        }
        let top = self.windows.iter().rposition(|w| !w.pinned || self.small);
        if let Some(i) = top {
            self.close(i);
            out.push(Action::Play(Click::Button));
            self.choose_again(game);
            return true;
        }
        if self.road.take().is_some() {
            out.push(Action::RoadChanged);
            return true;
        }
        false
    }

    // --- Choosing with keys ---

    /// Places of the controls that can be chosen in the topmost window.
    fn choices(p: &Placed) -> Vec<usize> {
        (0..p.items.len()).filter(|i| p.items[*i].is_choice()).collect()
    }

    /// The control the choice begins with: the first one that does something
    /// in the game, not a tab.
    fn first_choice(p: &Placed) -> Option<usize> {
        let all = Self::choices(p);
        all.into_iter().min_by_key(|i| {
            let i = &p.items[*i];
            let tab = matches!(i.act, Act::Tab(_) | Act::Sub(_));
            (!i.is_live(), tab, i.at.y / 16, i.at.x)
        })
    }

    /// The chosen item. Its window may have changed since: then the nearest.
    fn choice(w: &Open, p: &Placed) -> Option<usize> {
        let Some(at) = w.chosen else { return Self::first_choice(p) };
        let all = Self::choices(p);
        if let Some(i) = all.iter().find(|i| p.items[**i].at == at) {
            return Some(*i);
        }
        let (x, y) = at.center();
        all.into_iter().min_by_key(|i| {
            let (a, b) = p.items[*i].at.center();
            (a - x).pow(2) + (b - y).pow(2)
        })
    }

    fn choose_again(&mut self, game: &dyn Game) {
        // (the window of a lesson takes the keys only from whoever goes there)
        let Some(w) = self.windows.last().filter(|w| w.window != Window::Lesson || w.chosen.is_some()) else { return };
        let p = self.place(game, w);
        let at = Self::choice(w, &p).map(|i| p.items[i].at);
        if let Some(w) = self.windows.last_mut() {
            w.chosen = at;
        }
    }

    /// The keys go into the window of a lesson, which else leaves them to the match. The next time
    /// they leave it. `true`: they are in it now.
    fn into_lesson(&mut self, game: &dyn Game) -> bool {
        let Some(w) = self.windows.last().filter(|w| w.window == Window::Lesson) else { return false };
        let p = self.place(game, w);
        let to = if w.chosen.is_some() { None } else { Self::first_choice(&p).map(|i| p.items[i].at) };
        if let Some(w) = self.windows.last_mut() {
            w.chosen = to;
        }
        to.is_some()
    }

    fn focus(&mut self, game: &dyn Game, way: Way, out: &mut Vec<Action>) -> bool {
        let first = !self.keys;
        self.keys = true;
        if let Some(b) = self.bar {
            self.bar = match way {
                Way::Left => Some(b.saturating_sub(1)),
                Way::Right => Some((b + 1).min(self.bar_items(game).len().saturating_sub(1))),
                _ => Some(b),
            };
            return true;
        }
        let Some(i) = self.windows.len().checked_sub(1) else { return false };
        self.windows[i].folded = false;
        let w = &self.windows[i];
        let p = self.place(game, w);
        let Some(n) = Self::choice(w, &p) else { return true };
        let item = &p.items[n];
        // The first press after the mouse only shows where the choice is.
        if first && w.chosen.is_none() {
            self.windows[i].chosen = Some(item.at);
            return true;
        }
        let up_down = match way {
            Way::Up => -1,
            Way::Down => 1,
            _ => 0,
        };
        if w.adjust {
            let left_right = match way {
                Way::Left => -1,
                Way::Right => 1,
                _ => 0,
            };
            match &item.kind {
                Kind::Slider { value, max, setting, .. } => {
                    self.step(*setting, *value, *max, left_right - up_down, out);
                }
                Kind::Map { outline, .. } => {
                    let step = (outline.width / 16).max(1) as i32;
                    let (column, row) = outline.place(outline.center);
                    out.push(Action::GoTo(outline.node(column + left_right * step, row + up_down * step)));
                }
                Kind::Around { outline, .. } => {
                    out.extend(outline.around(8 * left_right, 4 * up_down).map(Action::GoTo));
                }
                Kind::World { window } => {
                    let step = 40 * self.scale as i32;
                    let (dx, dy) = (left_right * step, up_down * step);
                    out.push(Action::MoveWorld { window: *window, dx, dy });
                }
                _ => {}
            }
            return true;
        }
        // Lists and long texts take up and down until their end.
        match &item.kind {
            Kind::List { rows, .. } if up_down != 0 => {
                let to = match w.state.pick {
                    None => Some(0),
                    Some(at) => at.checked_add_signed(up_down as isize).filter(|n| *n < rows.len()),
                };
                if let Some(to) = to {
                    let count = item::visible(&self.look, item.at, &item.kind) as i32;
                    let to_i = to as i32;
                    self.windows[i].chosen = Some(item.at);
                    self.pick(game, i, to);
                    let s = &mut self.windows[i].state;
                    s.scroll = s.scroll.clamp((to_i - count + 1).max(0), to_i);
                    return true;
                }
            }
            kind @ Kind::Page { .. } if up_down != 0 => {
                let end = item::scroll_end(&self.look, item.at, kind);
                let s = self.windows[i].state.scroll.clamp(0, end);
                let to = (s + 3 * up_down).clamp(0, end);
                if to != s {
                    self.windows[i].state.scroll = to;
                    return true;
                }
            }
            _ => {}
        }
        if let Some(to) = neighbour(&p.items, &Self::choices(&p), n, way) {
            self.windows[i].chosen = Some(p.items[to].at);
        }
        true
    }

    fn confirm(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        if let Some(b) = self.bar {
            self.bar = None;
            self.press_bar(game, b, out);
            if self.windows.last().is_some_and(|w| w.chosen.is_none()) {
                self.into_lesson(game);
            }
            return true;
        }
        let Some(i) = self.windows.len().checked_sub(1) else { return false };
        let w = &self.windows[i];
        let (id, p) = (w.id, self.place(game, w));
        if !self.keys {
            // Return on a keyboard: what the window is for.
            let field = p.items.iter().any(|i| matches!(i.kind, Kind::Edit { .. }));
            let main = |a: &Act| match a {
                Act::All(all) => matches!(all[..], [Act::Close, Act::Game(_)]),
                Act::Close | Act::Done => true,
                _ => false,
            };
            return (field || p.modal) && self.press_where(game, out, main);
        }
        let Some(n) = Self::choice(w, &p) else { return true };
        let item = p.items[n].clone();
        self.windows[i].chosen = Some(item.at);
        match item.kind {
            Kind::Slider { .. } | Kind::Map { .. } | Kind::Around { .. } | Kind::World { .. } => self.windows[i].adjust ^= true,
            Kind::Edit { text } => self.open_letters(game, &text),
            Kind::Button { .. } => {
                out.push(Action::Play(Click::Button));
                self.run(game, id, item.act, out);
                self.choose_again(game);
            }
            _ => {}
        }
        true
    }

    /// The special click on the chosen control.
    fn confirm_special(&mut self, game: &dyn Game, out: &mut Vec<Action>) -> bool {
        if !self.is_first() {
            return false;
        }
        if let Some(b) = self.bar.take() {
            self.special_bar(game, b, out);
            return true;
        }
        let Some(i) = self.windows.len().checked_sub(1) else { return false };
        let w = &self.windows[i];
        let (id, p) = (w.id, self.place(game, w));
        let Some(item) = Self::choice(w, &p).map(|n| p.items[n].clone()) else { return false };
        if item.special == Act::Nothing || item.off {
            return false;
        }
        self.windows[i].chosen = Some(item.at);
        out.push(Action::Play(Click::Button));
        self.run(game, id, item.special, out);
        self.choose_again(game);
        true
    }

    // --- The world ---

    /// The player pressed a point of the map, with the pointer or the
    /// controller's cursor.
    pub fn press_point(&mut self, game: &dyn Game, at: Point) -> Vec<Action> {
        let mut out = Vec::new();
        if self.road.is_none() && self.is_first() {
            return self.press_place(game, at);
        }
        if self.road.is_none() {
            if self.press_ship(game, at) {
                return out;
            }
            let window = match () {
                _ if game.house(at).is_some() => Window::House(at),
                _ if game.trade(at).is_some() => Window::Trade(at),
                _ => Window::Node(at),
            };
            self.toggle(game, window);
            return out;
        }
        if let Some(i) = self.windows.iter().position(|w| w.window == Window::Road) {
            self.close(i);
        }
        let first = self.is_first();
        let Some(road) = &mut self.road else { return out };
        if road.points.last() == Some(&at) {
            if !first {
                self.open(game, Window::Road);
            }
        } else if let Some(n) = road.points.iter().position(|p| *p == at) {
            // Back to this point.
            road.points.truncate(n + 1);
            road.route.truncate(n);
            out.push(Action::RoadChanged);
        } else if let Some(way) = way_on(game, road, at, first) {
            for (d, p) in way {
                road.route.push(d);
                road.points.push(p);
            }
            out.push(Action::RoadChanged);
            if game.node(at).flag.is_some() {
                self.finish_road(&mut out);
            }
        } else if !first {
            self.open(game, Window::Road);
        }
        out
    }

    /// Shows a ship in the register, or closes it when it shows that one. Return to the Roots has a
    /// window for a clicked ship, too.
    fn press_ship(&mut self, game: &dyn Game, at: Point) -> bool {
        if !self.options.find_ships || game.house(at).is_some() || game.trade(at).is_some() {
            return false;
        }
        let Some(ship) = game.ship_at(at) else { return false };
        let ships = game.ships();
        let Some(there) = ships.get(ship) else { return false };
        // One that waits for orders often lies in front of a harbour's road or its flag, and is meant all
        // the same. Any other leaves the shore to whoever wants to build there; sails are only in front of it.
        let node = game.node(at);
        let hull = there.at == at;
        let taken = node.flag.is_some() || node.road || node.attack.is_some() || node.site.is_some();
        let free = match (there.expedition.is_some(), hull) {
            (true, true) => true,
            (true, false) => node.flag.is_none(),
            (false, true) => !taken,
            (false, false) => !taken && !node.free_for_flag,
        };
        if !free {
            return false;
        }
        let shown = |w: &Open| matches!(w.window, Window::Ships(_)) && w.state.page == ship;
        match self.windows.iter().position(shown) {
            Some(i) => self.close(i),
            None => self.open(game, Window::Ships(ship)),
        }
        true
    }

    /// In the first game a click puts the pointer on a place; the next one there, or already
    /// this one, opens its window.
    fn press_place(&mut self, game: &dyn Game, at: Point) -> Vec<Action> {
        let known = self.mark.replace(at) == Some(at);
        if !known && !self.options.direct_windows {
            self.close_all();
            return Vec::new();
        }
        if game.first().is_some_and(|f| f.wants_castle) {
            self.close_all();
            return if known && game.castle_fits(at) { vec![Action::PlaceCastle(at)] } else { Vec::new() };
        }
        let node = game.node(at);
        if game.house(at).is_some() {
            self.toggle(game, Window::House(at));
        } else if node.site.is_some() || node.flag.is_some() || node.attack.is_some() {
            self.toggle(game, Window::Node(at));
        } else {
            self.close_all();
        }
        Vec::new()
    }

    fn finish_road(&mut self, out: &mut Vec<Action>) {
        if let Some(r) = self.road.take().filter(|r| !r.route.is_empty()) {
            out.push(Action::BuildRoad(r));
        }
        out.push(Action::RoadChanged);
    }

    // --- Painting ---

    /// Which pointer belongs on the screen now.
    /// The place and range of a building the player is about to choose in a menu.
    pub fn range(&self, game: &dyn Game) -> Option<(Point, u16)> {
        if !self.options.ranges {
            return None;
        }
        let i = if self.keys { self.windows.len().checked_sub(1) } else { self.over_window(game) }?;
        let w = self.windows.get(i).filter(|w| matches!(w.window, Window::Node(_)) && !w.folded)?;
        let p = self.place(game, w);
        let item = if self.keys {
            Self::choice(w, &p)
        } else {
            Self::item_at(w, &p, self.area(w, p.size), self.pointer?)
        };
        fn build(act: &Act) -> Option<(Point, crate::game::Building)> {
            match act {
                Act::Game(Action::Build(at, b)) => Some((*at, *b)),
                Act::All(all) => all.iter().find_map(build),
                _ => None,
            }
        }
        let (at, b) = build(&p.items.get(item?)?.act)?;
        Some((at, game.range(b))).filter(|r| r.1 > 0)
    }

    /// Somebody's pointer is to be seen, and what clicks is not chosen with keys.
    pub fn has_pointer(&self) -> bool {
        self.show_pointer && !self.keys && self.pointer.is_some()
    }

    pub fn cursor(&self) -> Part {
        match self.held {
            _ if self.scrolls => Part::HandScroll,
            Some(Held::World { .. }) => Part::HandScroll,
            Some(_) => Part::HandDown,
            None if self.road.is_some() => Part::HandRoad,
            None => Part::Hand,
        }
    }

    /// So many pixels at the left and right, and at the top, are under the frame of the view.
    pub fn margin(&self) -> (i32, i32) {
        let part = |p| self.look.size(Pic::Part(p));
        match () {
            _ if !self.border => (0, 0),
            _ if self.is_first() => first::FRAME,
            _ if self.small => (0, 0),
            _ => (part(Part::ScreenSide).w, part(Part::ScreenTop).h),
        }
    }

    pub fn paint(&self, game: &dyn Game) -> Vec<Draw> {
        let mut p = Painter::new(&self.look);
        let view = self.view();
        if self.border && self.is_first() {
            first::border(&mut p, view.w, view.h, self.panel());
        } else if self.border && !self.small {
            frame::border(&mut p, view.w, view.h);
        }
        let mut hint: Option<(String, Rect)> = None;
        for (n, (at, text)) in self.goal_lines(game).into_iter().enumerate() {
            p.fill(rect(at.x - 3, at.y - 2, at.w + 6, at.h), [0, 0, 0, 110]);
            p.text(self.goal_font(), &text, at.x, at.y, Align::Left, ink(if n == 0 { YELLOW } else { WHITE }));
        }
        if self.bar_shown() {
            self.paint_bar(game, &mut p, &mut hint);
        }
        if self.paused && !self.options.busy_pause {
            p.shade(view, PAUSE);
        }
        for b in &self.fingers {
            fingers::draw(&mut p, b);
            if b.held {
                hint = Some((b.name.clone(), fingers::area(b)));
            }
        }
        let first = if self.single() { self.windows.len().saturating_sub(1) } else { 0 };
        let over = if self.keys { None } else { self.over_window(game) };
        let beside = self.options.names_at_pointer || self.small || self.is_first();
        let name = if beside { None } else { self.name(game) };
        for (i, w) in self.windows.iter().enumerate().skip(first) {
            let placed = self.place(game, w);
            let top = i + 1 == self.windows.len();
            let frame = self.frame(w, &placed, top && !self.on_land);
            frame.draw(&mut p, &placed.title, placed.background);
            if w.folded {
                continue;
            }
            let area = self.area(w, placed.size);
            let chosen = if top && self.keys && self.bar.is_none() && self.wants_keys() { Self::choice(w, &placed) } else { None };
            let pointed = match (over, self.pointer) {
                (Some(o), Some(at)) if o == i => Self::item_at(w, &placed, area, at),
                _ => None,
            };
            for (n, item) in placed.items.iter().enumerate() {
                let pointer = self.pointer.filter(|_| pointed == Some(n));
                self.paint_item(&mut p, w, item, area, pointer, chosen == Some(n));
            }
            if let Some(n) = chosen {
                let item = &placed.items[n];
                item::draw_ring(&mut p, item.at.moved(area.x, area.y), w.adjust);
                if !item.tip.is_empty() {
                    frame::key_hint(&mut p, &item.tip, area, view);
                }
            } else if let Some((n, (x, y))) = pointed.zip(self.pointer) {
                let item = &placed.items[n];
                let text = told(item, area, x, y);
                // A finger that rests on a button sees its name; what is no button is named after a tap.
                let asked = match self.held {
                    Some(Held::Item { window, at }) => self.touch && window == w.id && at == item.at,
                    Some(_) => false,
                    None if self.touch => !item.is_live(),
                    None => !self.options.tips_rest || self.rests.shows(&(w.id, item.at)),
                };
                if beside && !text.is_empty() && asked {
                    hint = Some((text.to_string(), rect(x, y, 32, 24)));
                }
            }
            // Every window with a line for it has the name, also of what is in another window.
            if let Some((name, at)) = name.as_ref().zip(placed.names_at) {
                let line = p.look.shorten(Font::Medium, name, area.w - 24);
                let middle = (area.x + area.w / 2, area.y + at - p.look.height(Font::Medium) / 2);
                p.text(Font::Medium, &line, middle.0, middle.1, Align::Center, ink(YELLOW));
            }
        }
        if let Some((text, near)) = hint {
            frame::hint(&mut p, &text, near, view.inset(2));
        }
        if let Some(at) = self.pointer.filter(|_| self.has_pointer() && self.options.pointer_size > 0) {
            let (pic, tip) = match self.is_first() {
                // Its middle points.
                true => (first::entry(wusel_formats_s1::content::CURSOR), (8, 8)),
                false => (Pic::Part(self.cursor()), (0, 0)),
            };
            p.pointer(pic, tip, at, self.options.pointer_size);
        }
        p.out
    }

    /// The name of what the pointer is on in a window.
    fn name(&self, game: &dyn Game) -> Option<String> {
        let (x, y) = self.pointer.filter(|_| !self.keys && self.held.is_none())?;
        let w = &self.windows[self.over_window(game)?];
        let placed = self.place(game, w);
        let area = self.area(w, placed.size);
        let text = told(&placed.items[Self::item_at(w, &placed, area, (x, y))?], area, x, y);
        (!text.is_empty()).then(|| text.replace('\n', " "))
    }

    fn paint_item(&self, p: &mut Painter, w: &Open, item: &Item, area: Rect, pointer: Option<(i32, i32)>, chosen: bool) {
        let down = matches!(self.held, Some(Held::Item { window, at }) if window == w.id && at == item.at);
        // While a button is held, others do not light up.
        let over = pointer.filter(|_| if self.touch { down } else { self.held.is_none() || down });
        let touch = Touch { over, down, chosen };
        let item = Item { at: item.at.moved(area.x, area.y), ..item.clone() };
        item::draw(p, &item, &w.state, touch);
    }

    fn paint_bar(&self, game: &dyn Game, p: &mut Painter, hint: &mut Option<(String, Rect)>) {
        if self.is_first() {
            panel::draw(p, self.panel());
        } else {
            let s = self.look.size(Pic::Part(Part::Bar));
            p.pic(Pic::Part(Part::Bar), (self.size.0 - s.w) / 2, self.size.1 - s.h);
        }
        let free = self.over_window(game).is_none() && !self.keys;
        let items = self.bar_items(game);
        for (i, b) in items.iter().enumerate() {
            let over = self.pointer.filter(|(x, y)| free && b.at.contains(*x, *y));
            let chosen = self.keys && self.bar == Some(i);
            let down = self.held == Some(Held::Bar(i));
            let over = over.filter(|_| if self.touch { down } else { self.held.is_none() || down });
            item::draw(p, b, &State::default(), Touch { over, down, chosen });
            if chosen {
                item::draw_ring(p, b.at, false);
            }
            // (the first game's signs have no names)
            if b.tip.is_empty() {
                continue;
            }
            if let (Some((x, y)), None) = (over, self.held) {
                if self.options.tips_rest && !self.touch && !self.rests.shows(&(ON_BAR, b.at)) {
                    continue;
                }
                *hint = Some((b.tip.clone(), rect(x, y, 32, 24)));
            } else if chosen {
                *hint = Some((b.tip.clone(), b.at));
            }
        }
        let count = game.messages().len();
        if count > 0
            && !self.is_first()
            && let Some(b) = items.get(POST)
        {
            let y = b.at.y + 21;
            p.text(Font::Small, &count.to_string(), b.at.x + 18, y, Align::Center, ink(YELLOW));
        }
    }
}

/// The name of the item of a window at `area`, with the pointer at (x, y).
fn told(item: &Item, area: Rect, x: i32, y: i32) -> &str {
    match &item.kind {
        Kind::Slider { max, more_tip, .. } => match item::slider_part(item.at.moved(area.x, area.y), *max, x, y) {
            Some(SliderPart::Less) => &item.tip,
            Some(SliderPart::More) => more_tip,
            _ => "",
        },
        _ => &item.tip,
    }
}

/// How a road goes on to `at`. The first game has one button for all roads: one that begins
/// on the water stays there.
fn way_on(game: &dyn Game, road: &mut Road, at: Point, first: bool) -> Option<Vec<(crate::game::Direction, Point)>> {
    let way = |road: &Road| game.road(road, at).filter(|w| !w.is_empty());
    if let Some(found) = way(road) {
        return Some(found);
    }
    if !first || !road.route.is_empty() || !game.node(road.start).water {
        return None;
    }
    road.water ^= true;
    let found = way(road);
    if found.is_none() {
        road.water ^= true;
    }
    found
}

/// What the game has for a setting at the moment.
fn ctx_value(s: &crate::game::Settings, game: &dyn Game, of: Setting) -> Option<u8> {
    use crate::game::Inside;
    match of {
        Setting::Share(good, to) => {
            s.distribution.iter().find(|x| x.good == good && x.to == to).map(|x| x.value)
        }
        Setting::Tool(n) => s.tools.get(n as usize).copied(),
        Setting::ToolOrder(n) => s.tool_orders.get(n as usize).copied(),
        Setting::Military(m) => s.military.get(m as usize).copied(),
        Setting::Reserve(at, rank) => match game.house(at)?.inside {
            Inside::Store(store) => store.reserve?.get(rank as usize).map(|r| r.0),
            _ => None,
        },
        Setting::Troops(at, rank) => match game.house(at)?.inside {
            Inside::Soldiers(garrison) => garrison.limits.get(rank as usize).copied(),
            _ => None,
        },
        Setting::EffectVolume => Some(game.sound().effect_volume),
        Setting::MusicVolume => Some(game.sound().music_volume),
    }
}

fn type_letter(text: &mut String, c: char) {
    // Names become file names.
    let good = !c.is_control() && !r#"/\:*?"<>|"#.contains(c);
    if good && text.chars().count() < NAME_LENGTH {
        text.push(c);
    }
}

/// The control the choice goes to from `from`. If there is none in this
/// direction, left and right go on in the order of reading.
pub fn neighbour(items: &[Item], live: &[usize], from: usize, way: Way) -> Option<usize> {
    let a = items[from].at;
    let (ax, ay) = a.center();
    // Distance of two spans; 0 when they overlap.
    let apart = |a0: i32, a1: i32, b0: i32, b1: i32| (b0 - a1).max(a0 - b1).max(0);
    let best = live
        .iter()
        .filter(|i| **i != from)
        .filter_map(|i| {
            let b = items[*i].at;
            let (bx, by) = b.center();
            let (ahead, aside, off) = match way {
                Way::Right => (b.x - a.x, apart(a.y, a.bottom(), b.y, b.bottom()), (by - ay).abs()),
                Way::Left => (a.right() - b.right(), apart(a.y, a.bottom(), b.y, b.bottom()), (by - ay).abs()),
                Way::Down => (b.y - a.y, apart(a.x, a.right(), b.x, b.right()), (bx - ax).abs()),
                Way::Up => (a.bottom() - b.bottom(), apart(a.x, a.right(), b.x, b.right()), (bx - ax).abs()),
            };
            let side = matches!(way, Way::Left | Way::Right);
            // Left and right stay in the row.
            (ahead > 0 && (!side || aside == 0)).then_some((ahead * 4 + aside * 8 + off, *i))
        })
        .min();
    if let Some((_, i)) = best {
        return Some(i);
    }
    let key = |i: usize| (items[i].at.y, items[i].at.x, i);
    match way {
        Way::Right => live.iter().copied().filter(|i| key(*i) > key(from)).min_by_key(|i| key(*i)),
        Way::Left => live.iter().copied().filter(|i| key(*i) < key(from)).max_by_key(|i| key(*i)),
        _ => None,
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;

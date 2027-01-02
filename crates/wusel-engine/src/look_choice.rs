// SPDX-License-Identifier: GPL-3.0-or-later

//! The choice of graphics over a match, and that of the size of the interface, in all games. One key opens and closes the
//! one of the graphics. A click marks others, and below them stand the parts of which they are made: a click on one goes on to the
//! next it can be, so that they can be mixed. Only a button or Enter switches to all that, softly
//! ([`crate::fade`]). The first time two buttons then stand in the place of that one, which ask for how long it counts
//! ([`options::keeps_look`]). Escape, the key, the cross, a press beside it or time leave everything as it was.
//! Another key opens and closes the one of the sizes, and two more go on to the next size and to the one before without
//! it. On a controller the arrows or the left stick mark another one (up and down go to the parts and back, left and right
//! change them), one button takes it and another closes: whose
//! device that is hands it over ([`takes_pads`], [`pad`]). A click takes one of those, and the match goes on below; a cross in the corner closes it. Only what is possible here stands in it
//! ([`crate::pictures`], [`crate::panel_size`]). It looks like all else over a match ([`crate::flat`]).

use crate::camera::Camera;
use crate::fade::{Asked, Who};
use crate::flat::{self, Boxes};
use crate::gpu::Gpu;
use crate::pictures::{self, Look, Part};
use crate::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use crate::text::TextRenderer;
use crate::{Running, home, options, panel_size, signals};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use wusel_input::action::{Action, Context};
use wusel_input::bindings::Slot;
use wusel_input::chord::Chord;
use wusel_input::icon;
use wusel_input::input::MenuSigns;
use wusel_input::key::Labels;
use wusel_input::kind::PadKind;
use wusel_input::mapper::{Act, Phase};
use wusel_match::GameId;
use winit::event::{ElementState, KeyEvent, MouseButton, TouchPhase, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

type Rect = [f32; 4];

/// So long the graphics stand there after the key or the pointer, and so long they take to go.
const STAYS: Duration = Duration::from_secs(20);
const GOES: Duration = Duration::from_millis(300);
/// The letters: of the title and of a name.
const HEAD: f32 = 19.0;
const LETTERS: f32 = 18.0;
/// Around everything, between two names, and around the letters of one.
const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
const INNER: [f32; 2] = [14.0, 7.0];
/// A line of letters, and the title with what is free below it.
const LINE: f32 = 20.0;
const TITLE: f32 = 28.0;
/// The cross in the upper right corner, and how far it is from the edges.
const CROSS: f32 = 26.0;
const CORNER: f32 = 6.0;
/// How high the picture of a controller's button is.
const SIGN: f32 = 22.0;
/// So far from the upper edge it begins at least: the peace and up to two lines for the people there stand above it.
const TOP: f32 = 66.0;
/// In Widelands there is nothing above, and its messages begin a little below.
const TOP_OF_WL: f32 = 4.0;

/// What is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Looks,
    Sizes,
}

/// One of the names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Look(Look),
    /// In percent.
    Size(u32),
    /// One of the parts, to the next it can be.
    Part(usize),
}

/// What stands in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct List {
    title: String,
    all: Vec<(Pick, String)>,
    now: usize,
    /// If there is only one: what is said instead.
    alone: Option<String>,
    /// On the button that takes what is marked; `None`: a click on a name takes it at once.
    take: Option<String>,
    /// Nobody has said yet whether what is taken counts for this match or for always.
    asks: bool,
    /// What can be mixed.
    parts: Vec<Part>,
}

impl List {
    pub fn of_looks(looks: pictures::Looks) -> List {
        List { title: tr!("look-choice"), all: looks.all.into_iter().map(|(l, name)| (Pick::Look(l), name)).collect(), now: looks.now, alone: looks.alone, take: Some(tr!("look-take")), asks: options::keeps_look().is_none(), parts: looks.parts }
    }

    /// `at`: see [`panel_size::sizes`].
    pub fn of_sizes(at: impl Fn(u32) -> u32) -> List {
        let (all, now) = panel_size::sizes(at);
        let alone = (all.len() < 2).then(|| tr!("size-alone"));
        List { title: tr!("size-choice"), all: all.into_iter().map(|p| (Pick::Size(p), format!("{p} %"))).collect(), now, alone, take: None, ..List::default() }
    }
}

/// What there is to choose among for them; `None`: nothing at all.
fn list(r: &Running, who: Who, kind: Kind) -> Option<List> {
    if kind == Kind::Looks {
        return pictures::of(r, who).map(List::of_looks);
    }
    let view = (r.config.width, r.config.height);
    match who {
        Who::Table => r.table.as_ref().map(|t| List::of_sizes(|p| t.size_at(p))),
        // (one size for everybody who shares the window)
        Who::Beside | Who::Scene => r.scene.as_ref().map(|_| List::of_sizes(|p| panel_size::of_four(view, p))),
    }
}

#[derive(Default)]
pub(crate) struct Choice {
    /// Whose, and of what; closed: nobody's.
    open: Option<(Who, Kind)>,
    list: List,
    /// Which of them is marked: it comes only when that is confirmed.
    marked: usize,
    /// What each of the parts is to be, by its place. They follow what is marked until one of them is changed.
    at: Vec<usize>,
    /// Where somebody with a controller is: 0: at the whole ones, then the parts.
    row: usize,
    /// They are asked for how long it counts. The marked answer: for always.
    asked: Option<bool>,
    /// That was the answer to what is just taken.
    answer: Option<bool>,
    /// How large the window was.
    size: (u32, u32),
    /// The options when that was asked ([`options::version`]).
    of: u32,
    laid: Laid,
    pointer: (f32, f32),
    /// It goes by itself then.
    until: Option<Instant>,
    /// The button or finger that is still down began on it.
    pressed: bool,
    finger: Option<u64>,
    /// What somebody who uses a controller presses for it.
    signs: Option<MenuSigns>,
    pane: Option<Pane>,
}

/// Where everything is, in pixels of the window.
#[derive(Clone, Debug, Default, PartialEq)]
struct Laid {
    all: Rect,
    names: Vec<Rect>,
    /// The buttons below them, if there are any.
    take: Vec<Rect>,
    cross: Rect,
}

/// Names that are so wide, in as many rows as they need, below a title: in the middle of a window that is so wide, from
/// `top` on. From the one at `parts` on they begin a row of their own, a little below. `take`: how wide the letters on
/// the buttons below them are, which stand side by side or, without the room for that, below each other. `k`: how large everything is.
fn laid(wide: &[f32], parts: usize, title: f32, take: &[f32], window: f32, top: f32, k: f32) -> Laid {
    let room = (window / k - 2.0 * PAD - 8.0).max(1.0);
    let high = LINE + 2.0 * INNER[1];
    let mut rows: Vec<Vec<f32>> = vec![Vec::new()];
    let width = |row: &[f32]| row.iter().sum::<f32>() + GAP * row.len().saturating_sub(1) as f32;
    let mut whole = usize::MAX;
    for (n, w) in wide.iter().map(|w| (w + 2.0 * INNER[0]).min(room)).enumerate() {
        if n == parts && n > 0 {
            whole = rows.len();
            rows.push(Vec::new());
        } else if rows.last().is_some_and(|r| !r.is_empty() && width(r) + GAP + w > room) {
            rows.push(Vec::new());
        }
        rows.last_mut().unwrap().push(w);
    }
    // (the title is in the middle, with the cross beside it)
    let headed = title + 2.0 * (CORNER + CROSS + GAP - PAD);
    let take: Vec<f32> = take.iter().map(|w| (w + 4.0 * INNER[0]).min(room)).collect();
    let buttons: Vec<&[f32]> = if width(&take) > room { take.chunks(1).collect() } else { take.chunks(take.len().max(1)).collect() };
    let inner = rows.iter().map(|r| width(r)).chain(buttons.iter().map(|r| width(r))).fold(headed.min(room), f32::max);
    let down = |n: usize| PAD + TITLE + n as f32 * (high + GAP) + if n >= whole { GAP } else { 0.0 };
    let below = down(rows.len());
    let high_all = below + buttons.len() as f32 * (high + GAP) - GAP + PAD;
    let all = [((window - (inner + 2.0 * PAD) * k) / 2.0).round(), top, (inner + 2.0 * PAD) * k, high_all * k];
    let places = |row: &[f32], y: f32| -> Vec<Rect> {
        let mut x = PAD + (inner - width(row)) / 2.0;
        let place = |w: &f32| {
            let at = [all[0] + x * k, top + y * k, w * k, high * k];
            x += w + GAP;
            at
        };
        row.iter().map(place).collect()
    };
    let names = rows.iter().enumerate().flat_map(|(n, row)| places(row, down(n))).collect();
    let take = buttons.iter().enumerate().flat_map(|(n, row)| places(row, below + n as f32 * (high + GAP))).collect();
    let cross = [all[0] + all[2] - (CORNER + CROSS) * k, top + CORNER * k, CROSS * k, CROSS * k];
    Laid { all, names, take, cross }
}

fn on([x, y, w, h]: Rect, (px, py): (f32, f32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

impl Choice {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn close(&mut self) {
        (self.open, self.pressed, self.finger, self.laid, self.until) = (None, false, None, Laid::default(), None);
        (self.asked, self.answer) = (None, None);
    }

    /// What there is to choose among has changed: the same one stays marked.
    fn renew(&mut self, list: List) {
        let marked = self.list.all.get(self.marked).filter(|_| self.marked != self.list.now).map(|l| l.0);
        let mixed = self.mixes() && list.parts.len() == self.at.len();
        self.marked = marked.and_then(|m| list.all.iter().position(|l| l.0 == m)).unwrap_or(list.now);
        self.list = list;
        if !mixed {
            self.follow();
        }
        let parts = &self.list.parts;
        self.at.iter_mut().zip(parts).for_each(|(at, part)| *at = (*at).min(part.values.len().saturating_sub(1)));
        self.row = self.row.min(parts.len());
        self.asked = self.asked.filter(|_| self.list.asks);
    }

    /// What the parts are in what is marked.
    fn within(&self) -> Vec<usize> {
        let Some((Pick::Look(look), _)) = self.list.all.get(self.marked) else { return Vec::new() };
        self.list.parts.iter().map(|p| p.within(*look)).collect()
    }

    fn follow(&mut self) {
        self.at = self.within();
    }

    /// A part is something else than in what is marked.
    fn mixes(&self) -> bool {
        self.at != self.within()
    }

    /// A part goes on to the next it can be, or to the one before.
    fn change(&mut self, part: usize, back: bool) {
        let n = self.list.parts.get(part).map_or(1, |p| p.values.len().max(1));
        if let Some(at) = self.at.get_mut(part) {
            *at = (*at + if back { n - 1 } else { 1 }) % n;
        }
    }

    /// One of the names was pressed: it is marked, or taken at once if nobody has to confirm it.
    fn chosen(&mut self, pick: Pick) -> Option<Pick> {
        if self.list.take.is_none() {
            return Some(pick);
        }
        // (whoever is asked and changes something has not decided yet)
        (self.row, self.asked) = (0, None);
        if let Pick::Part(part) = pick {
            self.change(part, false);
            return None;
        }
        self.marked = self.list.all.iter().position(|l| l.0 == pick).unwrap_or(self.marked);
        self.follow();
        None
    }

    /// The next one is marked, or the one before; after the last comes the first.
    fn step(&mut self, back: bool) {
        let n = self.list.all.len().max(1);
        self.marked = (self.marked + if back { n - 1 } else { 1 }) % n;
        self.follow();
    }

    /// With a controller: to the one beside it, or what this part can be next.
    fn aside(&mut self, back: bool) {
        match self.row {
            0 => self.step(back),
            part => self.change(part - 1, back),
        }
    }

    /// With a controller: to the parts and back. Without any the whole ones go on.
    fn along(&mut self, back: bool) {
        let n = self.list.parts.len() + 1;
        if n == 1 {
            return self.step(back);
        }
        self.row = (self.row + if back { n - 1 } else { 1 }) % n;
    }

    /// What somebody does with a controller: what is to be taken then, if anything.
    fn steer(&mut self, act: &Act) -> Option<Pick> {
        if !matches!(act.phase, Phase::Down | Phase::Repeat) {
            return None;
        }
        self.stay();
        if self.asked.is_some() && matches!(act.action, Action::Left | Action::Right | Action::Up | Action::Down) {
            self.asked = Some(matches!(act.action, Action::Right | Action::Down));
            return None;
        }
        match act.action {
            Action::Left => self.aside(true),
            Action::Right => self.aside(false),
            Action::Up => self.along(true),
            Action::Down => self.along(false),
            // (that of the sizes stays open, as after a click)
            Action::Confirm if self.list.take.is_none() => return self.list.all.get(self.marked).map(|l| l.0),
            Action::Confirm => return self.confirm(),
            Action::Back => self.close(),
            _ => {}
        }
        None
    }

    /// The marked one is taken, and the choice closes. `None`: it is what there is already, or they are asked first for
    /// how long it counts.
    fn confirm(&mut self) -> Option<Pick> {
        let pick = match self.mixes() {
            true => Some(Pick::Look(pictures::mix(&self.list.parts, &self.at))),
            false => self.list.all.get(self.marked).filter(|_| self.marked != self.list.now).map(|l| l.0),
        };
        if pick.is_some() && self.list.asks && self.asked.is_none() {
            self.asked = Some(false);
            self.stay();
            return None;
        }
        let answer = self.asked.filter(|_| pick.is_some());
        self.close();
        self.answer = answer;
        pick
    }

    /// The button there, or one of the two that ask; is there any?
    fn button(&mut self, at: (f32, f32)) -> bool {
        let n = self.laid.take.iter().position(|r| on(*r, at));
        self.asked = self.asked.map(|always| n.map_or(always, |n| n == 1));
        n.is_some()
    }

    /// What stands on the buttons, and whether one is marked.
    fn buttons(&self) -> Vec<(String, bool)> {
        match (&self.list.take, self.asked) {
            (Some(_), Some(always)) => vec![(tr!("opt-keep-look-match"), !always), (tr!("opt-keep-look-always"), always)],
            (Some(words), None) => vec![(words.clone(), false)],
            (None, _) => Vec::new(),
        }
    }

    /// Somebody still looks at it.
    fn stay(&mut self) {
        self.until = self.until.map(|_| Instant::now() + STAYS);
    }

    /// How much of it is seen: less and less when its time is over, and in the end nothing.
    fn share(&self, now: Instant) -> f32 {
        let over = self.until.map_or(Duration::ZERO, |until| now.saturating_duration_since(until));
        1.0 - (over.as_secs_f32() / GOES.as_secs_f32()).min(1.0)
    }

    /// What a press there does; `None`: it is for the match. An empty one: it is on the ground of the choice.
    fn press(&self, at: (f32, f32)) -> Option<Option<Pick>> {
        if !on(self.laid.all, at) {
            return None;
        }
        let n = self.laid.names.iter().position(|r| on(*r, at));
        let whole = self.list.all.len();
        Some(n.and_then(|n| if n < whole { self.list.all.get(n).map(|l| l.0) } else { Some(Pick::Part(n - whole)) }))
    }

    /// Whether a press there is for the cross: the whole corner counts, for fingers.
    fn on_cross(&self, at: (f32, f32)) -> bool {
        let [x, y, _, h] = self.laid.cross;
        on(self.laid.all, at) && at.0 >= x && at.1 < y + h
    }
}

/// The key for the graphics or for the sizes: the choice opens, or closes again, and nothing has changed. The key of the other choice changes over to that one. Where
/// there is only one thing that is said instead.
pub(crate) fn turn(r: &mut Running, who: Who, kind: Kind) {
    if r.choice.open.is_some_and(|o| o.1 == kind) {
        return r.choice.close();
    }
    let Some(list) = list(r, who, kind) else { return };
    match &list.alone {
        Some(why) if list.all.len() < 2 => crate::fade::say(r, who, &why.clone()),
        _ => {
            r.choice.close();
            (r.choice.marked, r.choice.list, r.choice.row) = (list.now, list, 0);
            r.choice.follow();
            r.choice.until = (kind == Kind::Looks).then(|| Instant::now() + STAYS);
            (r.choice.open, r.choice.of) = (Some((who, kind)), options::version());
            r.choice.size = (r.config.width, r.config.height);
        }
    }
}

/// One of the keys beside it.
pub(crate) fn act(r: &mut Running, who: Who, action: Action) {
    let back = action == Action::PreviousSize;
    match action {
        Action::ChooseSize => turn(r, who, Kind::Sizes),
        Action::NextSize | Action::PreviousSize => {
            let Some(list) = list(r, who, Kind::Sizes) else { return };
            let n = list.all.len();
            if let (true, Some(why)) = (n < 2, &list.alone) {
                return crate::fade::say(r, who, why);
            }
            let (pick, name) = &list.all[(list.now + if back { n - 1 } else { 1 }) % n];
            if !r.choice.is_open() {
                crate::fade::say(r, who, &tr!("size-now", size = name.as_str()));
            }
            take(r, who, *pick);
        }
        _ => {}
    }
}

/// An event of the window, before the match gets it. True: it was for the choice.
pub(crate) fn event(r: &mut Running, event: &WindowEvent) -> bool {
    if let WindowEvent::CursorMoved { position, .. } = event {
        r.choice.pointer = (position.x as f32, position.y as f32);
        if on(r.choice.laid.all, r.choice.pointer) {
            r.choice.stay();
        }
    }
    // (what began on it ends there, also when the cross has closed it meanwhile)
    match event {
        // (the end of the last press may have gone to pages that opened over the match)
        WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => r.choice.pressed = false,
        WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => return std::mem::take(&mut r.choice.pressed),
        WindowEvent::Touch(t) if r.choice.finger == Some(t.id) => {
            if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                r.choice.finger = None;
            }
            return true;
        }
        _ => {}
    }
    let Some((who, _)) = r.choice.open else { return false };
    let at = match event {
        // (the arrows are for the question while it stands there, also when they stay down)
        WindowEvent::KeyboardInput { event: KeyEvent { state: ElementState::Pressed, physical_key: PhysicalKey::Code(key), .. }, .. }
            if r.choice.asked.is_some() && matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowUp | KeyCode::ArrowRight | KeyCode::ArrowDown) && crate::entering::field(r).is_none() =>
        {
            r.choice.asked = Some(matches!(key, KeyCode::ArrowRight | KeyCode::ArrowDown));
            r.choice.stay();
            r.window.request_redraw();
            return true;
        }
        WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => {
            let takes = matches!(event.physical_key, PhysicalKey::Code(KeyCode::Enter | KeyCode::NumpadEnter));
            // (who writes a line of chat or a name sends it with Enter)
            if takes && r.choice.list.take.is_some() && crate::entering::field(r).is_none() {
                confirm(r, who);
                return true;
            }
            let leaves = matches!(event.physical_key, PhysicalKey::Code(KeyCode::Escape | KeyCode::BrowserBack));
            if leaves {
                r.choice.close();
            }
            return leaves;
        }
        WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => r.choice.pointer,
        WindowEvent::Touch(t) if t.phase == TouchPhase::Started => (t.location.x as f32, t.location.y as f32),
        _ => return false,
    };
    // (a press beside it is for the match, and closes it)
    let Some(pick) = r.choice.press(at) else {
        r.choice.close();
        r.window.request_redraw();
        return false;
    };
    if r.choice.on_cross(at) {
        r.choice.close();
        r.window.request_redraw();
    }
    match event {
        WindowEvent::Touch(t) => r.choice.finger = Some(t.id),
        _ => r.choice.pressed = true,
    }
    r.choice.stay();
    if let Some(pick) = pick.and_then(|pick| r.choice.chosen(pick)) {
        take(r, who, pick);
    } else if r.choice.button(at) {
        confirm(r, who);
        // (what began on the button ends there, too)
        match event {
            WindowEvent::Touch(t) => r.choice.finger = Some(t.id),
            _ => r.choice.pressed = true,
        }
    }
    true
}

/// Whether the controllers of these people are for the choice now.
pub(crate) fn takes_pads(r: &Running, who: Who) -> bool {
    r.choice.open.is_some_and(|o| o.0 == who) && !home::over::is_open(r)
}

/// In Settlers IV, before its controllers are read: what they mean in so many views.
#[cfg(not(target_os = "android"))]
pub(crate) fn lend_pads(r: &mut Running, views: usize) {
    // (whoever writes needs the buttons for that)
    if takes_pads(r, Who::Scene) && crate::entering::field(r).is_none() {
        let menu: &'static [Context] = &[Context::Menu];
        r.pad.before = vec![menu; views];
    }
}

/// Somebody does this with a controller while the choice is open.
pub(crate) fn pad(r: &mut Running, act: &Act) {
    let Some((who, _)) = r.choice.open else { return };
    if let Some(pick) = r.choice.steer(act) {
        take(r, who, pick);
    }
    r.window.request_redraw();
}

/// The buttons whoever chooses there presses on a controller.
fn signs(r: &Running, who: Who) -> Option<MenuSigns> {
    match who {
        Who::Table => r.table.as_ref()?.menu_signs(),
        Who::Beside => r.beside.as_ref()?.play.menu_signs(),
        Who::Scene => {
            let crate::input::Hints::Pad(family) = r.mode.hints() else { return None };
            let of = |a| r.known.keys().and_then(|k| k.bindings.hint(Context::Menu, a, Slot::Pad));
            Some(MenuSigns { kind: family.into(), take: of(Action::Confirm), back: of(Action::Back) })
        }
    }
}

fn confirm(r: &mut Running, who: Who) {
    if let Some(pick) = r.choice.confirm() {
        take(r, who, pick);
    }
    r.window.request_redraw();
}

/// Somebody has chosen this one. The land in 3D may still need something: then they are asked.
fn take(r: &mut Running, who: Who, pick: Pick) {
    if let Some(always) = r.choice.answer.take() {
        options::choose([("keep_look", if always { 2 } else { 1 })]);
    }
    let asks = |games: &[GameId]| !home::into_3d::is_ready(games) && !home::into_3d::is_known(games);
    match pick {
        Pick::Size(percent) => panel_size::choose(percent),
        Pick::Look(Look::Solid) if asks(&home::into_3d::games(r)) => home::into_3d::ask(r),
        Pick::Look(look) => r.fade.ask(Asked { who, look }),
        // (they are only marked)
        Pick::Part(_) => {}
    }
}

/// Over the match, as long as it is open and nothing else lies there. `top`: what is at the upper edge already.
pub(crate) fn draw(r: &mut Running, view: &wgpu::TextureView, top: f32) {
    let Some((who, kind)) = r.choice.open else { return };
    if r.choice.share(Instant::now()) <= 0.0 {
        return r.choice.close();
    }
    let size = (r.config.width, r.config.height);
    if r.choice.of != options::version() || r.choice.size != size {
        match list(r, who, kind) {
            Some(list) => {
                r.choice.renew(list);
                (r.choice.of, r.choice.size) = (options::version(), size);
            }
            None => return r.choice.close(),
        }
    }
    r.choice.signs = signs(r, who);
    let game = match who {
        Who::Scene => Some(GameId::S4),
        Who::Table | Who::Beside => r.table.as_ref().and_then(|t| t.session.running().games().first().copied()),
    };
    let wl = game == Some(GameId::Wl);
    paint(&mut r.choice, &r.gpu, r.format, view, size, (top, if wl { TOP_OF_WL } else { TOP }), game);
}

/// For a picture without a window. `asks`: another one is marked, and they are asked for how long it counts.
pub(crate) fn picture(gpu: &Gpu, format: wgpu::TextureFormat, view: &wgpu::TextureView, size: (u32, u32), list: List, asks: bool, game: Option<GameId>) {
    let mut c = Choice { open: Some((Who::Scene, Kind::Looks)), marked: list.now, list, ..Choice::default() };
    c.follow();
    if asks {
        c.step(false);
        c.asked = Some(false);
    }
    paint(&mut c, gpu, format, view, size, (0.0, TOP), game);
}

fn paint(c: &mut Choice, gpu: &Gpu, format: wgpu::TextureFormat, view: &wgpu::TextureView, size: (u32, u32), (top, least): (f32, f32), game: Option<GameId>) {
    if c.pane.is_none() {
        match Pane::new(gpu, format) {
            Ok(pane) => c.pane = Some(pane),
            Err(e) => {
                log::error!("the choice of graphics cannot be drawn: {e:#}");
                return c.close();
            }
        }
    }
    let (share, usual, buttons) = (c.share(Instant::now()), c.within(), c.buttons());
    let Some(pane) = &mut c.pane else { return };
    let k = signals::scale(size.1 as f32).max(1.0);
    let heading = if c.asked.is_some() { tr!("look-keep") } else { c.list.title.clone() };
    let title = pane.text.wide(&heading, (HEAD * k).round(), true) / k;
    let mut wide: Vec<f32> = c.list.all.iter().map(|l| pane.text.wide(&l.1, (LETTERS * k).round(), true) / k).collect();
    let whole = wide.len();
    // (as wide as the widest it can be: nothing moves while somebody goes through them)
    wide.extend(c.list.parts.iter().map(|p| (0..p.values.len()).map(|at| pane.text.wide(&called(p, at), (LETTERS * k).round(), true) / k).fold(0.0, f32::max)));
    let drawn = c.signs.map(|s| [s.take, s.back].map(|chord| chord.map(|chord| pane.button(gpu, chord, s.kind, (SIGN * k).round() as u32))));
    let [sign, back] = drawn.unwrap_or_default();
    // (each has room for the sign: nothing moves while somebody goes from one to the other)
    let sign_wide = sign.map_or(0.0, |s| s.size[0] / k + INNER[1]);
    let take: Vec<f32> = buttons.iter().map(|b| pane.text.wide(&b.0, (LETTERS * k).round(), true) / k + sign_wide).collect();
    c.laid = laid(&wide, whole, title, &take, size.0 as f32, top.max(least * k), k);
    // (whoever mixes has none of the whole ones)
    let marked = if c.at == usual { c.marked } else { usize::MAX };
    let mut names: Vec<Name> = c.list.all.iter().enumerate().map(|(n, l)| Name { words: l.1.clone(), marked: n == marked, now: n == c.list.now, on: false }).collect();
    names.extend(c.list.parts.iter().enumerate().map(|(n, p)| {
        let at = c.at.get(n).copied().unwrap_or(0);
        Name { words: called(p, at), marked: usual.get(n) != Some(&at), now: false, on: c.signs.is_some() && c.row == n + 1 }
    }));
    pane.draw(gpu, view, size, k, &c.laid, (&heading, &names, &buttons), c.pointer, [sign, back], share, flat::of(game));
}

/// A part and what it is.
fn called(part: &Part, at: usize) -> String {
    tr!("look-part", part = part.title.as_str(), what = part.values.get(at).map_or("", |v| v.1.as_str()))
}

/// What stands on one of the places.
struct Name {
    words: String,
    /// It is to be like this.
    marked: bool,
    /// The match is shown with this.
    now: bool,
    /// Somebody with a controller is there.
    on: bool,
}

/// What it is drawn with.
struct Pane {
    atlas: Atlas,
    pipe: SpritePipeline,
    batch: Batch,
    text: TextRenderer,
    boxes: Boxes,
    /// Pictures of a controller's buttons, by how high they are.
    buttons: HashMap<(Chord, PadKind, u32), SpriteRef>,
}

impl Pane {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> anyhow::Result<Self> {
        let atlas = Atlas::new(&gpu.device);
        let pipe = SpritePipeline::new(&gpu.device, format, &atlas);
        Ok(Pane { atlas, pipe, batch: Batch::default(), text: TextRenderer::new()?, boxes: Boxes::default(), buttons: HashMap::new() })
    }

    /// What is pressed on a controller, as a picture.
    fn button(&mut self, gpu: &Gpu, chord: Chord, kind: PadKind, high: u32) -> SpriteRef {
        let atlas = &mut self.atlas;
        *self.buttons.entry((chord, kind, high)).or_insert_with(|| {
            let image = icon::render_row(&icon::icons(&chord, &Labels::default(), &|_| None), kind, high, icon::Theme::Dark);
            atlas.add(&gpu.device, &gpu.queue, image.w, image.h, &image.rgba, [0.0; 2])
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, (w, h): (u32, u32), k: f32, laid: &Laid, (title, names, buttons): (&str, &[Name], &[(String, bool)]), pointer: (f32, f32), [sign, back]: [Option<SpriteRef>; 2], share: f32, coat: &flat::Coat) {
        let (dev, q) = (&gpu.device, &gpu.queue);
        let [x, y, wide, _] = laid.all;
        self.batch.clear();
        self.boxes.draw((dev, q), &mut self.atlas, &mut self.batch, flat::larger(coat.sign, k), laid.all, flat::ALL);
        let told: Vec<f32> = buttons.iter().map(|b| self.text.wide(&b.0, (LETTERS * k).round(), true)).collect();
        let mut say = |words: &str, px: f32, colour: [u8; 3], [x, y, w, h]: Rect, batch: &mut Batch, atlas: &mut Atlas| {
            let px = (px * k).round();
            let at = [x + (w - self.text.wide(words, px, true)) / 2.0, y + ((h - px) / 2.0).round()];
            self.text.write(dev, q, atlas, batch, words, px, true, colour, at);
        };
        say(title, HEAD, coat.ink, [x, y + PAD * 0.75 * k, wide, LINE * k], &mut self.batch, &mut self.atlas);
        for (r, name) in laid.names.iter().zip(names) {
            let over = name.on || on(*r, pointer);
            let (look, ink) = match () {
                _ if name.marked && name.on => (coat.chosen, coat.ink),
                _ if name.marked => (coat.chosen, coat.name),
                // (what the match is shown with now keeps the colour of its name)
                _ if name.now => (if over { coat.over } else { coat.button }, coat.mark),
                _ if over => (coat.over, coat.ink),
                _ => (coat.button, coat.ink),
            };
            self.boxes.draw((dev, q), &mut self.atlas, &mut self.batch, flat::larger(look, k), r.map(f32::round), flat::ALL);
            say(&name.words, LETTERS, ink, *r, &mut self.batch, &mut self.atlas);
        }
        for ((at, (words, marked)), told) in laid.take.iter().zip(buttons).zip(told) {
            let (look, ink) = match () {
                _ if *marked => (coat.chosen, coat.name),
                _ if on(*at, pointer) => (coat.over, coat.ink),
                _ => (coat.button, coat.ink),
            };
            self.boxes.draw((dev, q), &mut self.atlas, &mut self.batch, flat::larger(look, k), at.map(f32::round), flat::ALL);
            // (the sign of the button stands before the words that it takes)
            let [x, y, w, h] = *at;
            let sign = sign.filter(|_| *marked || buttons.len() == 1);
            let before = sign.map_or(0.0, |s| s.size[0] + INNER[1] * k);
            say(words, LETTERS, ink, [x + before, y, w - before, h], &mut self.batch, &mut self.atlas);
            if let Some(s) = sign {
                self.batch.push(&s, [x + (w - told - before) / 2.0, y + (h - s.size[1]) / 2.0].map(f32::round), [255; 4]);
            }
        }
        if on(laid.cross, pointer) {
            self.boxes.draw((dev, q), &mut self.atlas, &mut self.batch, flat::larger(coat.over, k), laid.cross.map(f32::round), flat::ALL);
        }
        match back {
            Some(s) => {
                let [x, y, w, h] = laid.cross;
                // (a row of several buttons ends where the cross would)
                self.batch.push(&s, [x + w - (w - s.size[1]) / 2.0 - s.size[0], y + (h - s.size[1]) / 2.0].map(f32::round), [255; 4]);
            }
            None => say("×", CROSS, coat.ink, laid.cross, &mut self.batch, &mut self.atlas),
        }
        self.batch.fade(share);
        let view = Camera { center: [w as f32 / 2.0, h as f32 / 2.0], zoom: 1.0 }.matrix(w, h);
        self.pipe.prepare(dev, q, &self.batch, view);
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("choice of graphics"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.pipe.draw(&mut pass, &self.atlas, &self.batch);
        }
        q.submit([enc.finish()]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::Shown;

    fn inside(a: Rect, b: Rect) -> bool {
        a[0] >= b[0] - 0.5 && a[1] >= b[1] - 0.5 && a[0] + a[2] <= b[0] + b[2] + 0.5 && a[1] + a[3] <= b[1] + b[3] + 0.5
    }

    #[test]
    fn it_fits_into_every_window() {
        for (window, k) in [(1920.0, 1.35), (1280.0, 1.0), (360.0, 1.0), (800.0, 3.0), (3840.0, 2.7)] {
            let l = laid(&[70.0, 20.0, 74.0, 76.0], 2, 60.0, &[90.0, 130.0], window, 40.0, k);
            assert!(l.names[2][1] > l.names[1][1] + l.names[1][3], "the parts stand below: {window} {k}: {l:?}");
            assert!(l.take.iter().all(|t| inside(*t, l.all) && l.names.iter().all(|r| r[1] + r[3] <= t[1])), "{window} {k}: {l:?}");
            assert!(l.take.len() == 2 && (l.take[1][0] >= l.take[0][0] + l.take[0][2] || l.take[1][1] >= l.take[0][1] + l.take[0][3]), "{window} {k}: {l:?}");
            assert_eq!(l.names.len(), 4);
            assert!(l.all[0] >= 0.0 && l.all[0] + l.all[2] <= window, "{window} {k}: {l:?}");
            assert!(l.names.iter().chain([&l.cross]).all(|r| inside(*r, l.all)), "{window} {k}: {l:?}");
            assert!(l.names.iter().all(|r| r[1] >= l.cross[1] + l.cross[3]), "{window} {k}: {l:?}");
            // the title has its room between two corners
            assert!((l.all[2] - 60.0 * k) / 2.0 > l.all[0] + l.all[2] - l.cross[0], "{window} {k}: {l:?}");
            for (n, a) in l.names.iter().enumerate() {
                assert!(l.names[..n].iter().all(|b| a[0] >= b[0] + b[2] || a[1] >= b[1] + b[3]), "{window} {k}: {l:?}");
            }
        }
        // in one row where there is room, and in several on a phone held upright
        let rows = |window: f32| laid(&[70.0, 20.0, 74.0, 76.0], 4, 60.0, &[], window, 40.0, 1.0).names.iter().map(|r| r[1] as i32).collect::<std::collections::BTreeSet<_>>().len();
        assert_eq!((rows(1280.0), rows(300.0)), (1, 2));
    }

    /// Whoever leaves a match with it open does not find it in the next one.
    #[test]
    fn it_ends_with_the_match() {
        let mut c = Choice { open: Some((Who::Table, Kind::Looks)), pressed: true, ..Choice::default() };
        crate::home::after::forget(&mut Default::default(), &mut c);
        assert!(!c.is_open() && !c.pressed);
    }

    /// The graphics go by themselves some time after the key, not at once, and the sizes stay.
    #[test]
    fn it_goes_by_itself() {
        let now = Instant::now();
        let mut c = Choice { open: Some((Who::Table, Kind::Looks)), until: Some(now + STAYS), ..Choice::default() };
        let at = |c: &Choice, after: Duration| c.share(now + after);
        assert_eq!([at(&c, Duration::ZERO), at(&c, STAYS), at(&c, STAYS + GOES)], [1.0, 1.0, 0.0]);
        assert!((0.4..0.6).contains(&at(&c, STAYS + GOES / 2)));
        c.close();
        assert_eq!((c.until, at(&c, STAYS * 100)), (None, 1.0));
    }

    /// The key and a click only mark other graphics; they come when that is confirmed, and not if it is closed.
    #[test]
    fn graphics_change_only_when_that_is_confirmed() {
        let looks = [Look::Land(Shown::Originals), Look::Solid, Look::Land(Shown::Game(1))];
        let list = |now| List { all: looks.map(|l| (Pick::Look(l), String::new())).into(), now, take: Some("Switch".into()), ..List::default() };
        let open = || Choice { open: Some((Who::Table, Kind::Looks)), list: list(0), ..Choice::default() };
        let mut c = open();
        assert_eq!((c.chosen(Pick::Look(looks[2])), c.marked, c.list.now), (None, 2, 0));
        c.close();
        assert!(!c.is_open() && c.list.now == 0);
        // the same one stays marked if the options change meanwhile
        let mut c = open();
        c.chosen(Pick::Look(looks[1]));
        c.renew(list(2));
        assert_eq!((c.marked, c.confirm(), c.is_open()), (1, Some(Pick::Look(looks[1])), false));
        // what there is already needs no switch
        assert_eq!(open().confirm(), None);
        // sizes come at once
        let mut sizes = Choice { list: List { take: None, ..list(0) }, ..open() };
        assert_eq!(sizes.chosen(Pick::Size(75)), Some(Pick::Size(75)));
    }

    /// A controller marks with its arrows, takes with one button and leaves everything as it is with another.
    #[test]
    fn a_controller_chooses() {
        let looks = [Look::Land(Shown::Originals), Look::Solid, Look::Land(Shown::Game(1))].map(Pick::Look);
        let list = |take: Option<&str>| List { all: looks.map(|l| (l, String::new())).into(), take: take.map(Into::into), ..List::default() };
        let open = |kind, take| Choice { open: Some((Who::Table, kind)), list: list(take), ..Choice::default() };
        let act = |action, phase| Act { context: Context::Menu, action, phase, amount: 1.0 };
        let mut c = open(Kind::Looks, Some("Switch"));
        // (there is nothing to mix: up and down go through them, too)
        let mut marked = |action, phase| (c.steer(&act(action, phase)), c.marked);
        assert_eq!(marked(Action::Right, Phase::Down), (None, 1));
        assert_eq!(marked(Action::Right, Phase::Up), (None, 1));
        assert_eq!(marked(Action::Down, Phase::Repeat), (None, 2));
        assert_eq!(marked(Action::Right, Phase::Down), (None, 0));
        assert_eq!(marked(Action::Left, Phase::Down), (None, 2));
        assert_eq!((c.steer(&act(Action::Confirm, Phase::Down)), c.is_open()), (Some(looks[2]), false));
        let mut c = open(Kind::Looks, Some("Switch"));
        c.step(false);
        assert_eq!((c.steer(&act(Action::Back, Phase::Down)), c.is_open()), (None, false));
        // the sizes stay open for another one
        let mut c = open(Kind::Sizes, None);
        c.step(false);
        assert_eq!((c.steer(&act(Action::Confirm, Phase::Down)), c.is_open()), (Some(looks[1]), true));
    }

    /// Parts change one by one, and come only when that is confirmed; a whole game takes them along again.
    #[test]
    fn graphics_can_be_mixed() {
        let part = |key| Part::sample(key, &[0, 2, 1]);
        let all = [Look::Land(Shown::Originals), Look::Solid, Look::Land(Shown::Game(1))].map(|l| (Pick::Look(l), String::new()));
        let list = List { all: all.into(), take: Some("Switch".into()), parts: vec![part("look_goods"), part("look_ground")], ..List::default() };
        let open = || {
            let mut c = Choice { open: Some((Who::Table, Kind::Looks)), list: list.clone(), ..Choice::default() };
            c.follow();
            c
        };
        let mixed = |goods, ground| Some(Pick::Look(Look::Mixed([("look_goods", goods), ("look_ground", ground), ("", 0), ("", 0), ("", 0)])));
        let mut c = open();
        assert_eq!((c.chosen(Pick::Part(1)), c.at.clone(), c.mixes()), (None, vec![0, 1], true));
        assert_eq!((c.confirm(), c.is_open()), (mixed(0, 2), false));
        // from another game's on
        let mut c = open();
        c.chosen(Pick::Look(Look::Land(Shown::Game(1))));
        assert_eq!((c.at.clone(), c.mixes()), (vec![2, 2], false));
        c.chosen(Pick::Part(0));
        assert_eq!(c.confirm(), mixed(0, 1));
        // once round it is what it was
        let mut c = open();
        (0..3).for_each(|_| assert_eq!(c.chosen(Pick::Part(0)), None));
        assert_eq!((c.mixes(), c.confirm()), (false, None));
        // a controller goes down to them, and up again
        let act = |action| Act { context: Context::Menu, action, phase: Phase::Down, amount: 1.0 };
        let mut c = open();
        [Action::Down, Action::Down, Action::Left, Action::Up, Action::Up, Action::Right].map(|a| c.steer(&act(a)));
        assert_eq!((c.row, c.marked, c.at.clone()), (0, 1, vec![0, 0]), "a whole one takes its parts along");
        [Action::Down, Action::Right].map(|a| c.steer(&act(a)));
        assert_eq!(c.steer(&act(Action::Confirm)), mixed(2, 0));
    }

    /// Whoever takes other graphics for the first time is asked for how long that counts, and never again.
    #[test]
    fn they_are_asked_once_for_how_long() {
        let looks = [Look::Land(Shown::Originals), Look::Land(Shown::Game(1))].map(Pick::Look);
        let open = |asks| Choice {
            open: Some((Who::Table, Kind::Looks)),
            list: List { all: looks.map(|l| (l, String::new())).into(), take: Some("Switch".into()), asks, ..List::default() },
            laid: laid(&[70.0, 20.0], 2, 60.0, &[90.0, 90.0], 1280.0, 40.0, 1.0),
            ..Choice::default()
        };
        let other = |asks| {
            let mut c = open(asks);
            c.chosen(looks[1]);
            c
        };
        // who has answered already, and who takes what there is, is not asked
        let mut c = other(false);
        assert_eq!((c.confirm(), c.answer, c.is_open()), (Some(looks[1]), None, false));
        let mut c = open(true);
        assert_eq!((c.confirm(), c.answer, c.is_open()), (None, None, false));
        // else it stays open, and a second button or key takes it: for this match if nothing else is marked
        let mut c = other(true);
        assert_eq!((c.buttons().len(), c.confirm(), c.asked, c.is_open(), c.buttons().len()), (1, None, Some(false), true, 2));
        assert_eq!((c.confirm(), c.answer, c.is_open()), (Some(looks[1]), Some(false), false));
        // with the mouse or a finger
        let middle = |r: Rect| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        for (n, always) in [(0, false), (1, true)] {
            let mut c = other(true);
            c.confirm();
            let at = middle(c.laid.take[n]);
            assert!(c.button(at) && c.press(at) == Some(None));
            assert_eq!((c.confirm(), c.answer), (Some(looks[1]), Some(always)));
        }
        // with a controller
        let act = |action| Act { context: Context::Menu, action, phase: Phase::Down, amount: 1.0 };
        let mut c = other(true);
        assert_eq!([Action::Confirm, Action::Right].map(|a| c.steer(&act(a))), [None, None]);
        assert_eq!((c.asked, c.marked), (Some(true), 1), "the arrows are for the answer");
        assert_eq!((c.steer(&act(Action::Confirm)), c.answer), (Some(looks[1]), Some(true)));
        // whoever closes it has neither answered nor switched, and another mark takes the question back
        let mut c = other(true);
        c.confirm();
        assert_eq!((c.steer(&act(Action::Back)), c.answer, c.asked, c.is_open()), (None, None, None, false));
        let mut c = other(true);
        c.confirm();
        c.chosen(looks[0]);
        assert_eq!((c.asked, c.is_open(), c.confirm(), c.answer), (None, true, None, None));
        // somebody has answered in the settings meanwhile
        let mut c = other(true);
        c.confirm();
        c.renew(open(false).list);
        assert_eq!((c.asked, c.confirm(), c.answer), (None, Some(looks[1]), None));
    }

    #[test]
    fn a_click_takes_what_is_there() {
        let own = Pick::Look(Look::Land(Shown::Originals));
        let all = vec![(own, "II".to_string()), (Pick::Size(75), "75 %".into())];
        let mut c = Choice { list: List { all, ..List::default() }, laid: laid(&[70.0, 20.0], 2, 60.0, &[], 1280.0, 40.0, 1.0), ..Choice::default() };
        let middle = |r: Rect| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let names = c.laid.names.clone();
        assert_eq!(c.press(middle(names[0])), Some(Some(own)));
        assert_eq!(c.press(middle(names[1])), Some(Some(Pick::Size(75))));
        // beside them nothing is taken, and the match does not get it either; further away it does
        assert_eq!(c.press((c.laid.all[0] + 2.0, c.laid.all[1] + 2.0)), Some(None));
        assert_eq!(c.press((5.0, 700.0)), None);
        // the cross takes none of them, and nothing else is the cross
        let cross = middle(c.laid.cross);
        assert_eq!((c.press(cross), c.on_cross(cross)), (Some(None), true));
        assert!(names.iter().all(|r| !c.on_cross(middle(*r))) && !c.on_cross((c.laid.all[0] + 2.0, c.laid.all[1] + 2.0)) && !c.on_cross((1279.0, 0.0)));
        c.open = Some((Who::Table, Kind::Sizes));
        c.close();
        assert!(!c.is_open() && c.press(middle(names[0])).is_none());
    }
}

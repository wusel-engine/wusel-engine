// SPDX-License-Identifier: GPL-3.0-or-later

//! A page over a match of any game for whoever looks for a fault: how long ticks and pictures
//! take, how much memory the program has, where the random numbers are and whether two machines
//! still have the same state, and all the rules know about the place under the pointer. It is
//! there after a start with `--debug` alone: [`KEY`] with Ctrl shows and hides it. (Whoever cheats has
//! the bar of the time, [`crate::rewind`].) Its strip in the middle of the upper edge, and
//! [`KEY`] with Shift, lead to the other players ([`crate::look`]) and back again. Escape is the match's.
//! All the numbers are below the strip, folded away until somebody wants them. Only its buttons take
//! a click: everywhere else the match has it, also between the lines.
//!
//! With others it tells of them only after a start with `--debug`, where cheats are allowed
//! ([`look::may`]). Whoever has it there is known for it: everybody reads that before the name ([`DebugView::mark`]), and only then the view comes.

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::scene::Scene;
use crate::session::Session;
use crate::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use crate::text::{Align, TextRenderer};
use crate::home::strip::{self, Shown, Strip};
use crate::{look, memory, options, painter, remembered, signals};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use winit::event::{ElementState, MouseButton, TouchPhase, WindowEvent};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use wusel_match::spot::Spot;
use wusel_match::{GameId, Match};

pub const KEY: KeyCode = KeyCode::F3;

/// How often the numbers change.
const EVERY: Duration = Duration::from_millis(500);
/// The whole state is looked at so rarely: with many players that takes a while. The tick is the
/// same on every machine, so that people can compare what they see.
const CHECK: u32 = 500;
/// After so many ticks an order that did not arrive is given again.
const AGAIN: u32 = 100;
/// Letters: the template of the text renderer, and the height of a line at its own size.
const FONT: u8 = 9;
const LINE: f32 = 16.0;
const GROUND: [u8; 4] = [0, 0, 0, 170];
/// Whether the numbers were open, among what is remembered.
const OPEN: &str = "debug_open";

/// What the ticks of the match took, noted where they run.
#[derive(Default)]
struct Ticks {
    on: bool,
    count: u32,
    spent: Duration,
    worst: Duration,
    /// The last tick that was looked at as a whole, and its sum.
    check: Option<(u32, u64)>,
}

thread_local! {
    static TICKS: RefCell<Ticks> = RefCell::new(Ticks::default());
}

thread_local! {
    static FOLDED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The match that begins now does so with nothing but the strip, however the last one was left.
pub fn begin_folded() {
    FOLDED.set(true);
}

/// A part of the match ran: so many ticks of it, which took so long.
pub fn ran(spent: Duration, ticks: u32) {
    TICKS.with_borrow_mut(|t| {
        if t.on && ticks > 0 {
            (t.count, t.spent) = (t.count + ticks, t.spent + spent);
            t.worst = t.worst.max(spent / ticks);
        }
    });
}

/// After every tick, while the page is there.
pub fn ticked(m: &Match) {
    TICKS.with_borrow_mut(|t| {
        if t.on && m.tick() % CHECK == 0 {
            t.check = Some((m.tick(), m.state_hash()));
        }
    });
}

/// What is under the pointer.
pub struct Under {
    pub game: GameId,
    pub at: (u16, u16),
}

impl Under {
    /// In a match of Settlers IV; `cursor` in pixels of the view.
    pub fn of_scene(sc: &Scene, cursor: (f64, f64)) -> Option<Self> {
        let (x, y) = (cursor.0 as f32, cursor.1 as f32);
        let (w, h) = sc.view_size();
        let p = sc.pick(x, y, w, h).filter(|_| !sc.ui.covers(x, y))?;
        Some(Under { game: GameId::S4, at: (p.x.try_into().ok()?, p.y.try_into().ok()?) })
    }
}

/// Whom the people at this screen look at.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Looks {
    pub may: bool,
    pub at: Option<u8>,
    /// They play, so they have a view of their own to come back to.
    pub plays: bool,
    /// How fast the match is to go, if they can choose that.
    pub speed: Option<f32>,
    /// They can have the bar of the time, with all there is to try.
    pub aids: bool,
}

/// What else is on the screen, and how the game calls its buildings.
#[derive(Clone, Copy)]
pub struct Beside<'a> {
    /// In pixels: how far down the bar of the time reaches, the panel at the left, and where one at the
    /// right begins.
    pub top: f32,
    pub left: f32,
    pub right: Option<f32>,
    /// The bar of the time is there.
    pub bar: bool,
    pub names: look::Names<'a>,
}

impl Beside<'_> {
    pub const NOTHING: Beside<'static> = Beside { top: 0.0, left: 0.0, right: None, bar: false, names: &|_| None };
}

/// What somebody wants of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// Nothing more: it has hidden itself, or a finger has left it.
    Done,
    /// Look at the next player, or at the one before.
    Look { back: bool },
    /// Open the bar of the time.
    Bar,
}

pub struct DebugView {
    /// What they have pressed in this match; `None`: as usual.
    wish: Option<bool>,
    /// The match lets them have it, and without a key it is there.
    may: bool,
    usual: bool,
    /// The tick when the match was told of it last.
    told: Option<u32>,
    held: ModifiersState,
    strip: Strip,
    /// The numbers are there, too, and below them everything as the program writes it.
    open: bool,
    raw: bool,
    /// The mouse, or this finger, has come down on a button.
    pressed: bool,
    pointer: (f64, f64),
    finger: Option<u64>,
    looks: Looks,
    /// For the small sign that the match counts for nothing.
    pane: Option<Pane>,
    since: Instant,
    frames: u32,
    slowest: Duration,
    work: Duration,
    /// About the match, the player and their plans; and what only the program understands.
    lines: Lines,
}

impl Default for DebugView {
    fn default() -> Self {
        DebugView {
            wish: None,
            may: false,
            usual: false,
            told: None,
            held: ModifiersState::empty(),
            strip: Strip::default(),
            open: remembered::get(OPEN) == true,
            raw: false,
            pressed: false,
            pointer: (-1.0, -1.0),
            finger: None,
            looks: Looks::default(),
            pane: None,
            since: Instant::now(),
            frames: 0,
            slowest: Duration::ZERO,
            work: Duration::ZERO,
            lines: Lines::default(),
        }
    }
}

#[derive(Default)]
struct Lines {
    game: Vec<String>,
    player: Vec<String>,
    plans: Vec<String>,
    raw: Vec<String>,
}

/// `0:14:24`
fn clock(seconds: u64) -> String {
    format!("{}:{:02}:{:02}", seconds / 3600, seconds / 60 % 60, seconds % 60)
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().rev().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Others play along, at their own machines.
fn is_shared(session: &Session) -> bool {
    session.is_multiplayer() && !session.is_replay()
}

/// The place under the pointer, and all the rules know about it, as they have it.
fn about(m: &Match, under: &Under) -> Option<[Vec<String>; 2]> {
    let Spot { ground, height, owner, marks, things } = m.spot(under.game, under.at)?;
    let (x, y) = under.at;
    let place = format!("{x}, {y}");
    let said = tr!("debug-place", place = place.as_str(), height = i64::from(height), owner = i64::from(owner));
    let mut raw = vec![tr!("debug-ground", ground = ground.as_str()), marks];
    raw.retain(|l| !l.is_empty());
    raw.extend(things.iter().map(|l| broken(l)));
    Some([vec![said], raw])
}

impl DebugView {
    /// For a picture without a window: the ticks count from now on.
    pub fn for_picture() -> Self {
        let on = options::started_with_debug();
        TICKS.with_borrow_mut(|t| t.on = on);
        let said = std::env::var("WUSEL_DEBUG_VIEW").unwrap_or_default();
        DebugView { may: on, usual: on, open: said == "open" || said == "raw", raw: said == "raw", ..Self::default() }
    }

    /// The strip is on the screen.
    pub fn is_shown(&self) -> bool {
        self.strip.is_shown()
    }

    /// Whether they have it, now.
    pub fn is_on(&self) -> bool {
        self.may && self.wish.unwrap_or(self.usual)
    }

    /// They can have it in this match.
    pub fn is_there(&self) -> bool {
        self.may
    }

    pub fn show(&mut self, on: bool) {
        self.wish = Some(on);
    }

    /// Another match, without the keys pressed in this one.
    pub fn forget(&mut self) {
        (self.wish, self.told) = (None, None);
    }

    /// What this match lets them have.
    fn follow(&mut self) {
        // (with others that do not allow cheats it shows nothing but how the match runs)
        self.may = options::started_with_debug();
        self.usual = self.may;
    }

    /// Before every frame: these players at this screen have the view, and the match does not know
    /// it yet.
    pub fn mark(&mut self, session: &Session) -> Vec<u8> {
        self.follow();
        let m = session.running();
        let others = is_shared(session) || options::started_with_debug() && !session.is_replay();
        if !self.is_on() || !others || !look::may(session) || !m.cheats().allowed() {
            return Vec::new();
        }
        let new: Vec<u8> = session.local_players().into_iter().filter(|p| *p > 0 && m.plays(*p) && !m.cheats().has_debug_view(*p)).collect();
        // (it takes a while until an order comes back)
        let waits = self.told.is_some_and(|t| m.tick() >= t && m.tick() - t < AGAIN);
        if new.is_empty() || waits {
            return Vec::new();
        }
        self.told = Some(m.tick());
        new
    }

    /// Before anybody else gets an event of the window.
    pub fn event(&mut self, event: &WindowEvent) -> Option<Press> {
        match event {
            WindowEvent::ModifiersChanged(m) => self.held = m.state(),
            // (also that of a controller)
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x, position.y);
                self.strip.pointed(event);
            }
            _ => {}
        }
        if !self.may {
            return None;
        }
        match event {
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed && !event.repeat => match event.physical_key {
                PhysicalKey::Code(code) => self.key(code),
                PhysicalKey::Unidentified(_) => None,
            },
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                let press = self.press(self.pointer)?;
                self.pressed = true;
                Some(press)
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => std::mem::take(&mut self.pressed).then_some(Press::Done),
            WindowEvent::Touch(t) if t.phase == TouchPhase::Started => {
                let press = self.press((t.location.x, t.location.y))?;
                self.finger = Some(t.id);
                Some(press)
            }
            WindowEvent::Touch(t) if self.finger == Some(t.id) => {
                if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    self.finger = None;
                }
                Some(Press::Done)
            }
            _ => None,
        }
    }

    fn key(&mut self, code: KeyCode) -> Option<Press> {
        let (ctrl, shift) = (self.held.control_key(), self.held.shift_key());
        if code != KEY {
            None
        } else if shift {
            (self.is_on() && self.looks.may).then_some(Press::Look { back: ctrl })
        } else {
            if ctrl {
                self.wish = Some(!self.is_on());
            }
            ctrl.then_some(Press::Done)
        }
    }

    fn press(&mut self, at: (f64, f64)) -> Option<Press> {
        let id = self.strip.at((at.0 as f32, at.1 as f32)).filter(|_| self.is_on())?;
        Some(match id {
            strip::BEFORE => Press::Look { back: true },
            strip::NEXT => Press::Look { back: false },
            strip::TIME => Press::Bar,
            strip::FOLD => {
                self.open = !self.open;
                remembered::set(OPEN, self.open.into());
                Press::Done
            }
            strip::RAW => {
                self.raw = !self.raw;
                Press::Done
            }
            _ => return None,
        })
    }

    /// A picture is done: `interval` since the one before, `work` = what the program did for it.
    pub fn frame(&mut self, interval: Duration, work: Duration) {
        // (after a pause there is no interval)
        if interval < Duration::from_secs(1) {
            self.frames += 1;
            self.slowest = self.slowest.max(interval);
            self.work += work;
        }
    }

    /// Draws the page over the picture of the match.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32), session: &Session, under: impl FnOnce() -> Option<Under>, looks: Looks, beside: Beside) {
        self.follow();
        // a small sign that the match counts for nothing
        match session.running().cheats().used() {
            true => self.paint(gpu, format, target, size, &[tr!("cheats-sign")]),
            false => self.pane = None,
        }
        self.show_strip(size, session, under, looks, beside);
        self.strip.render(gpu, format, target, size);
    }

    /// Everything about the strip but its picture. `under` is only asked where it is told.
    fn show_strip(&mut self, size: (u32, u32), session: &Session, under: impl FnOnce() -> Option<Under>, looks: Looks, beside: Beside) {
        let m = session.running();
        // (first everybody knows it)
        let known = |p: &u8| *p == 0 || !m.plays(*p) || m.cheats().has_debug_view(*p);
        let secret = is_shared(session) && look::may(session) && m.cheats().allowed() && !session.local_players().iter().all(known);
        let on = self.is_on() && !secret;
        if on && FOLDED.take() {
            (self.open, self.raw) = (false, false);
        }
        // (nobody needs the numbers while they are folded away)
        let counts = on && self.open;
        TICKS.with_borrow_mut(|t| {
            if t.on != counts {
                *t = Ticks { on: counts, ..Ticks::default() };
            }
        });
        let new = std::mem::replace(&mut self.looks, looks) != looks;
        if !on {
            return self.strip.hide();
        }
        if self.open && (new || self.lines.game.is_empty() || self.since.elapsed() >= EVERY) {
            let [game, raw] = self.numbers(m, look::may(session));
            let [player, plans] = looks.at.map_or_else(Default::default, |p| look::about(session, p, beside.names));
            self.lines = Lines { game, player, plans, raw };
            (self.since, self.frames, self.slowest, self.work) = (Instant::now(), 0, Duration::ZERO, Duration::ZERO);
        }
        let mut groups = Vec::new();
        if self.open {
            // (in a match against others that would tell what the fog and disguises hide)
            let [place, things] = look::may(session).then(under).flatten().and_then(|u| about(m, &u)).unwrap_or_default();
            let raw = if self.raw { self.lines.raw.iter().cloned().chain(things).collect() } else { Vec::new() };
            let all = [
                ("debug-group-match", self.lines.game.clone()),
                ("debug-group-player", self.lines.player.clone()),
                ("debug-group-plan", self.lines.plans.clone()),
                ("debug-group-place", place),
                ("debug-raw", raw),
            ];
            groups.extend(all.into_iter().filter(|g| !g.1.is_empty()).map(|(name, lines)| (crate::tr::text(name), lines.join("\n"))));
        }
        let whom = look::whom(session, looks.at);
        let speed = looks.speed.map(|s| crate::pace::said(s, None)).unwrap_or_default();
        let shown = Shown { plate: whom.plate, name: whom.name, turns: whom.turns && looks.may, aids: looks.aids, bar: beside.bar, speed, open: self.open, raw: self.raw, groups, place: [beside.top, beside.left, beside.right.unwrap_or(size.0 as f32)] };
        let game = whom.plate.map_or_else(|| m.games().first().copied().unwrap_or(GameId::S4), |(p, _)| m.game_of(p));
        self.strip.show(game, size, shown);
    }

    fn paint(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32), lines: &[String]) {
        if self.pane.is_none() {
            self.pane = Pane::new(gpu, format).inspect_err(|e| log::warn!("no sign of cheats: {e:#}")).ok();
        }
        if let Some(p) = &mut self.pane {
            p.draw(gpu, target, size, lines);
        }
    }

    /// How the match runs; and what tells two machines apart. `looks`: they may know of others.
    fn numbers(&self, m: &Match, looks: bool) -> [Vec<String>; 2] {
        let (count, spent, worst, check) = TICKS.with_borrow_mut(|t| {
            let seen = (t.count, t.spent, t.worst, t.check);
            (t.count, t.spent, t.worst) = (0, Duration::ZERO, Duration::ZERO);
            seen
        });
        let passed = self.since.elapsed().as_secs_f64().max(0.001);
        let per = |n: u32| format!("{:.1}", f64::from(n) / passed);
        let each = |d: Duration, n: u32| ms(d / n.max(1));
        let (now, most) = memory::of_program();
        let players = (1..=m.players()).filter(|p| m.plays(*p)).count();
        let mut lines = vec![
            tr!("debug-ticks", tick = m.tick().to_string().as_str(), time = clock(m.seconds()).as_str(), rate = per(count).as_str()),
            tr!("debug-tick-time", mean = each(spent, count).as_str(), worst = ms(worst).as_str()),
        ];
        // (a picture without a window has none before it)
        if self.frames > 0 {
            lines.push(tr!("debug-frames", rate = per(self.frames).as_str(), work = each(self.work, self.frames).as_str(), worst = ms(self.slowest).as_str()));
        }
        if now > 0 {
            lines.push(tr!("debug-memory", now = now as i64, most = most as i64));
        }
        if let Some(speed) = self.looks.speed {
            // (what the machine has done of it since the page last changed)
            let real = f64::from(count) / passed / f64::from(m.beat().per_second());
            let speed = crate::pace::label(speed);
            lines.insert(1, tr!("debug-speed", speed = speed.as_str(), real = format!("{real:.1}").as_str()));
        }
        if looks {
            lines.push(tr!("debug-crowd", settlers = m.crowd() as i64, players = players as i64));
        }
        let mut raw = vec![tr!("debug-dice", dice = hex(&m.dice()).as_str())];
        if let Some((tick, sum)) = check {
            let sum = format!("{sum:016x}");
            raw.push(tr!("debug-sum", tick = tick.to_string().as_str(), sum = sum.as_str()));
        }
        [lines, raw]
    }
}

/// What it is drawn with.
struct Pane {
    atlas: Atlas,
    pipe: SpritePipeline,
    batch: Batch,
    text: TextRenderer,
    white: SpriteRef,
}

impl Pane {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> anyhow::Result<Self> {
        let mut atlas = Atlas::new(&gpu.device);
        let pipe = SpritePipeline::new(&gpu.device, format, &atlas);
        let mut white = atlas.add(&gpu.device, &gpu.queue, 3, 3, &[255; 36], [0.0, 0.0]);
        let (u, v) = ((white.uv[0] + white.uv[2]) / 2.0, (white.uv[1] + white.uv[3]) / 2.0);
        white.uv = [u, v, u, v];
        Ok(Pane { atlas, pipe, batch: Batch::default(), text: TextRenderer::new()?, white })
    }

    /// At the right edge, where no game has its panel; not wider than two fifths of the window.
    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, (w, h): (u32, u32), lines: &[String]) {
        let (dev, q) = (&gpu.device, &gpu.queue);
        let (w, h) = (w as f32, h as f32);
        let k = signals::scale(h).max(1.0);
        let room = (w * 0.4 / k).max(260.0).min(w / k - 24.0);
        let text = &mut self.text;
        let mut rows: Vec<String> = lines.iter().flat_map(|l| painter::wrap(&broken(l), room, |s| text.line_width(s, FONT))).collect();
        rows.truncate(((h * 0.8 / k) / LINE) as usize);
        let wide = rows.iter().map(|r| self.text.line_width(r, FONT)).fold(0.0, f32::max);
        let (x, y) = (w - (wide + 20.0) * k, 48.0 * k);
        self.batch.clear();
        self.batch.push_rect(&self.white, [x, y, (wide + 12.0) * k, (rows.len() as f32 * LINE + 8.0) * k], GROUND);
        for (n, row) in (0u16..).zip(&rows) {
            let at = [x + 6.0 * k, y + (4.0 + f32::from(n) * LINE) * k, (wide + 4.0) * k, LINE * k];
            self.text.draw_scaled(dev, q, &mut self.atlas, &mut self.batch, row, FONT, at, Align::Left, true, k);
        }
        let view = Camera { center: [w / 2.0, h / 2.0], zoom: 1.0 }.matrix(w as u32, h as u32);
        self.pipe.prepare(dev, q, &self.batch, view);
        let mut enc = dev.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("debug view"),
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

/// Lines may end after commas: a list of the rules has no other room.
fn broken(line: &str) -> String {
    line.replace(",(", ", (").replace("::", ":: ")
}

/// Whether the view has this key while it is there, so that the match never hears of it.
#[cfg(test)]
pub(crate) fn takes(code: KeyCode, held: ModifiersState) -> bool {
    let looks = Looks { may: true, plays: true, ..Looks::default() };
    DebugView { may: true, usual: true, looks, held, ..DebugView::default() }.key(code).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        assert_eq!(clock(864), "0:14:24");
        assert_eq!(clock(36_061), "10:01:01");
        assert_eq!(ms(Duration::from_micros(3_260)), "3.3");
        assert_eq!(hex(&[1, 2, 0xff]), "ff0201");
    }

    /// Everything there is on small lands that need no files.
    #[test]
    fn places_are_told() {
        use wusel_s2::{State, data::Nation, geometry::{Pt, Size}, ground::{Land, S2Ground, Surface}, settings::{PlayerSetup, Settings}};
        let players = [Nation::Romans].map(PlayerSetup::human);
        let mut state = State::new(Land::S2(S2Ground::flat(Size::new(64, 64), Surface::MEADOW)), &players, Settings::default()).unwrap();
        state.start(&[Some(Pt::new(16, 16))]).unwrap();
        let m: Match = state.into();
        let house = about(&m, &Under { game: GameId::S2, at: (16, 16) }).unwrap();
        assert!(house[1].iter().any(|l| l.contains("Building")) && !house[0].iter().any(|l| l.contains("Building")), "{house:?}");
        assert!(about(&m, &Under { game: GameId::S2, at: (64, 0) }).is_none());
        assert!(about(&m, &Under { game: GameId::S4, at: (1, 1) }).is_none());
        assert!(m.spot(GameId::S2, (40, 40)).unwrap().things.is_empty());
    }
}

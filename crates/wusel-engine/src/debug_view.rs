// SPDX-License-Identifier: GPL-3.0-or-later

//! A page over a match of any game for whoever looks for a fault: how long ticks and pictures
//! take, how much memory the program has, where the random numbers are and whether two machines
//! still have the same state, and all the rules know about the place under the pointer. It is
//! there while the option `debug_view` is on, after a start with `--debug`, and wherever cheats
//! are allowed: [`KEY`] with Ctrl shows and hides it. Its first line, and [`KEY`] with Shift, lead
//! to the other players ([`crate::look`]); Escape leads back from them.
//!
//! Whoever has it in a match with others where cheats are allowed is known for it: everybody reads
//! that before the name ([`DebugView::mark`]), and only then the view comes.

use crate::camera::Camera;
use crate::gpu::Gpu;
use crate::scene::Scene;
use crate::session::Session;
use crate::sprite::{Atlas, Batch, SpritePipeline, SpriteRef};
use crate::text::{Align, TextRenderer};
use crate::{look, memory, options, painter, signals};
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
}

/// What somebody wants of the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    /// Nothing more: it has hidden itself, or a finger has left it.
    Done,
    /// Look at the next player, or at the one before.
    Look { back: bool },
    /// The own view again.
    Own,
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
    /// The first line, in the window, if it leads to other players.
    title: Option<[f32; 4]>,
    /// The mouse, or this finger, has come down on it.
    pressed: bool,
    pointer: (f64, f64),
    finger: Option<u64>,
    looks: Looks,
    pane: Option<Pane>,
    since: Instant,
    frames: u32,
    slowest: Duration,
    work: Duration,
    /// The lines about the program, and those about the place.
    lines: Vec<String>,
}

impl Default for DebugView {
    fn default() -> Self {
        DebugView {
            wish: None,
            may: false,
            usual: false,
            told: None,
            held: ModifiersState::empty(),
            title: None,
            pressed: false,
            pointer: (-1.0, -1.0),
            finger: None,
            looks: Looks::default(),
            pane: None,
            since: Instant::now(),
            frames: 0,
            slowest: Duration::ZERO,
            work: Duration::ZERO,
            lines: Vec::new(),
        }
    }
}

/// The left half of the first line leads back.
fn press_on(title: [f32; 4], (x, y): (f64, f64)) -> Option<Press> {
    let [left, top, w, h] = title.map(f64::from);
    let hit = x >= left && x < left + w && y >= top && y < top + h;
    hit.then_some(Press::Look { back: x < left + w / 2.0 })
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

fn about(m: &Match, under: &Under) -> Option<Vec<String>> {
    let Spot { ground, height, owner, marks, things } = m.spot(under.game, under.at)?;
    let (x, y) = under.at;
    let place = format!("{x}, {y}");
    let mut lines = vec![
        tr!("debug-place", place = place.as_str(), height = i64::from(height), owner = i64::from(owner)),
        tr!("debug-ground", ground = ground.as_str()),
        marks,
    ];
    lines.retain(|l| !l.is_empty());
    lines.extend(things);
    Some(lines)
}

impl DebugView {
    /// For a picture without a window: the ticks count from now on.
    pub fn for_picture() -> Self {
        let on = options::on("debug_view") || options::started_with_debug();
        TICKS.with_borrow_mut(|t| t.on = on);
        DebugView { may: on, usual: on, ..Self::default() }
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

    /// What this match lets them have. With others, where cheats are allowed, everybody would see
    /// at once that the option is on: there they have to want it.
    fn follow(&mut self, session: &Session) {
        let (option, cheats) = (options::on("debug_view"), look::may(session));
        self.may = option || cheats;
        self.usual = option && !(cheats && is_shared(session)) || cheats && options::started_with_debug();
    }

    /// Before every frame: these players at this screen have the view, and the match does not know
    /// it yet.
    pub fn mark(&mut self, session: &Session) -> Vec<u8> {
        self.follow(session);
        let m = session.running();
        let others = is_shared(session) || options::started_with_debug() && !session.is_replay();
        if !self.is_on() || !others || !m.cheats().allowed() {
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
            WindowEvent::CursorMoved { position, .. } => self.pointer = (position.x, position.y),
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
        if code == KeyCode::Escape && self.looks.plays && self.looks.at.is_some() {
            Some(Press::Own)
        } else if code != KEY {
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

    fn press(&self, at: (f64, f64)) -> Option<Press> {
        press_on(self.title.filter(|_| self.is_on())?, at)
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
    pub fn draw(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32), session: &Session, under: Option<Under>, looks: Looks) {
        self.follow(session);
        let m = session.running();
        // (first everybody knows it)
        let known = |p: &u8| *p == 0 || !m.plays(*p) || m.cheats().has_debug_view(*p);
        let secret = is_shared(session) && m.cheats().allowed() && !session.local_players().iter().all(known);
        let on = self.is_on() && !secret;
        let cheated = m.cheats().used();
        TICKS.with_borrow_mut(|t| {
            if t.on != on {
                *t = Ticks { on, ..Ticks::default() };
            }
        });
        let new = std::mem::replace(&mut self.looks, looks) != looks;
        if !on {
            self.title = None;
            // a small sign that the match counts for nothing
            match cheated {
                true => _ = self.paint(gpu, format, target, size, &[tr!("cheats-sign")]),
                false => self.pane = None,
            }
            return;
        }
        if new || self.lines.is_empty() || self.since.elapsed() >= EVERY {
            self.lines = self.numbers(m);
            if let Some(player) = looks.at {
                self.lines.push(String::new());
                self.lines.extend(look::about(session, player));
            }
            (self.since, self.frames, self.slowest, self.work) = (Instant::now(), 0, Duration::ZERO, Duration::ZERO);
        }
        let title = look::title(session, looks.at).filter(|_| looks.may);
        let mut lines: Vec<String> = title.iter().chain(&self.lines).cloned().collect();
        // (in a match against others that would tell what the fog and disguises hide)
        if let Some(about) = under.filter(|_| look::may(session)).and_then(|u| about(m, &u)) {
            lines.push(String::new());
            lines.extend(about);
        }
        if cheated {
            lines.push(tr!("cheats-sign"));
        }
        let first = self.paint(gpu, format, target, size, &lines);
        self.title = first.filter(|_| title.is_some());
    }

    /// Where the first line is comes back.
    fn paint(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, target: &wgpu::TextureView, size: (u32, u32), lines: &[String]) -> Option<[f32; 4]> {
        if self.pane.is_none() {
            self.pane = Pane::new(gpu, format).inspect_err(|e| log::warn!("no debug view: {e:#}")).ok();
        }
        self.pane.as_mut()?.draw(gpu, target, size, lines)
    }

    fn numbers(&self, m: &Match) -> Vec<String> {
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
            tr!("debug-frames", rate = per(self.frames).as_str(), work = each(self.work, self.frames).as_str(), worst = ms(self.slowest).as_str()),
        ];
        if now > 0 {
            lines.push(tr!("debug-memory", now = now as i64, most = most as i64));
        }
        if let Some(speed) = self.looks.speed {
            // (what the machine has done of it since the page last changed)
            let real = f64::from(count) / passed * f64::from(m.tick_ms()) / 1000.0;
            let speed = crate::pace::label(speed);
            lines.insert(1, tr!("debug-speed", speed = speed.as_str(), real = format!("{real:.1}").as_str()));
        }
        lines.push(tr!("debug-crowd", settlers = m.crowd() as i64, players = players as i64));
        lines.push(tr!("debug-dice", dice = hex(&m.dice()).as_str()));
        if let Some((tick, sum)) = check {
            let sum = format!("{sum:016x}");
            lines.push(tr!("debug-sum", tick = tick.to_string().as_str(), sum = sum.as_str()));
        }
        lines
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
    /// Where the first line is comes back.
    fn draw(&mut self, gpu: &Gpu, target: &wgpu::TextureView, (w, h): (u32, u32), lines: &[String]) -> Option<[f32; 4]> {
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
        let of_first = lines.first().map(|l| painter::wrap(&broken(l), room, |s| self.text.line_width(s, FONT)).len())?;
        Some([x, y, (wide + 12.0) * k, (4.0 + of_first as f32 * LINE) * k])
    }
}

/// Lines may end after commas: a list of the rules has no other room.
fn broken(line: &str) -> String {
    line.replace(",(", ", (").replace("::", ":: ")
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

    #[test]
    fn the_first_line_leads_to_others() {
        let press = |x, y| press_on([100.0, 50.0, 80.0, 20.0], (x, y));
        assert_eq!(press(110.0, 55.0), Some(Press::Look { back: true }));
        assert_eq!(press(170.0, 55.0), Some(Press::Look { back: false }));
        assert_eq!(press(170.0, 75.0), None);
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
        assert!(house.iter().any(|l| l.contains("Building")), "{house:?}");
        assert!(about(&m, &Under { game: GameId::S2, at: (64, 0) }).is_none());
        assert!(about(&m, &Under { game: GameId::S4, at: (1, 1) }).is_none());
        assert!(m.spot(GameId::S2, (40, 40)).unwrap().things.is_empty());
    }
}

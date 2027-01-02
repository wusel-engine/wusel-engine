// SPDX-License-Identifier: GPL-3.0-or-later

//! People choose on the land where they begin, before the match
//! (`wusel_match::starts`). Everybody at this screen has a view with a pointer
//! of their own. The land comes from the map at the host and from the host at
//! everybody else; what people want goes the same way as in the lobby. Whoever
//! plays without others has a lobby alone, so that all of it happens once.
//!
//! The page over the land is made in `wusel_menu::choosing`.

mod ground;
mod marks;
mod stage;

use super::act::SHOWN;
use super::{Act, Home, Look, Under, fonts, screen};
use crate::gpu::Gpu;
use crate::online;
use crate::rooms::Room;
use anyhow::{Context as _, Result};
use ground::Far;
use marks::{Field, Ghost, Mark, Pencil};
use stage::{Made, Stage};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use wgpu::TextureView;
use wusel_catalog::Layout;
use wusel_formats::gfx::player_color;
use wusel_gpu::layout::{Area, views};
use wusel_input::action::{Action, Context};
use wusel_input::hints::Hints;
use wusel_input::input::{Input, Out, View};
use wusel_input::mapper::{Act as Did, Phase};
use wusel_input::seat::MAX_SEATS;
use wusel_input::touch;
use wusel_map_ui::canvas::dots::Dots;
use wusel_map_ui::eye::Eye;
use wusel_match::setup::{Person, Setup, Wish};
use wusel_match::starts::{Kind, No, Node, Spots};
use wusel_match::{GameId, Match};
use wusel_menu::choosing::{self as page, Chooser, Note};
use wusel_net::lobby::{HOST, HostLobby};
use wusel_net::transport::{DynLink, Link, NetEvent, PeerId, Transport};
use wusel_ui::draw::{Color, List, Pic, State};
use wusel_ui::geom::Rect;
use wusel_ui::node::{Field as Corners, Id, Mark as Disc, Plot, id};
use wusel_ui::files::Change;
use wusel_ui::render::Renderer;
use wusel_ui::ui::{Event, Grip, Ui, What};

/// Seconds a line stays that says why something did not work, and in which Esc
/// has to be pressed twice.
const SAID: f64 = 3.5;
/// Pixels the small map is made with.
const SMALL: u32 = 640;
const MINI: Pic = id("choosing-land");

/// Nobody is there but the people at this machine.
struct Nobody;

impl Transport for Nobody {
    fn send(&mut self, _peer: PeerId, _reliable: bool, _data: &[u8]) {}
    fn poll(&mut self) -> Vec<NetEvent> {
        Vec::new()
    }
    fn rtt_ms(&self, _peer: PeerId) -> Option<u32> {
        None
    }
}

impl Link for Nobody {
    fn peer_count(&self) -> usize {
        0
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

/// The land and its picture are being made.
pub(super) struct Preparing {
    from: Receiver<Result<(Made, Spots), String>>,
    /// The match of whoever arranges it; `None`: a guest.
    setup: Option<Box<Setup>>,
}

/// What the client has to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    Back,
    Fullscreen,
    Screenshot,
    Pointer(f32, f32),
    /// A button was pressed, or a place taken.
    Click,
}

/// What a button of the pointer has begun.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Nothing,
    Panel,
    /// The land is moved; how far already, in pixels, and whether letting go
    /// at once means something else.
    Moving { way: f32, undo: bool },
}

/// Somebody at this screen.
struct Seat {
    /// Number of the person at this machine, and of the seat of the devices.
    local: u8,
    area: Area,
    eye: Eye,
    /// The view has begun somewhere.
    begun: bool,
    ui: Ui,
    hints: Hints,
    /// In pixels of the view.
    pointer: (f32, f32),
    outside: bool,
    /// It is known where that is.
    found: bool,
    panels: Vec<Rect>,
    doing: Doing,
    /// The line for chat.
    writing: Option<String>,
    /// What was in it when the phone's keyboard was put away.
    draft: String,
    /// Why something did not work, and until when that is shown.
    wrong: Option<(Note, f64)>,
    /// Until then Esc leads back.
    leaving: f64,
    ghost: Option<Ghost>,
    /// What the ghost was made for, with the zoom.
    seen: Option<(Far, f32, Setup)>,
    shown: Option<page::Choosing>,
}

pub(super) struct Choosing {
    /// The lobby of a match without others.
    alone: Option<Room>,
    is_alone: bool,
    /// The places the host had set before, for the way back.
    before: Vec<Option<Node>>,
    stage: Stage,
    spots: Spots,
    layout: Layout,
    seats: Vec<Seat>,
    look: Look,
    paint: Renderer,
    dots: Vec<Dots>,
    format: wgpu::TextureFormat,
    /// The small map; the renderer only borrows it.
    small: Option<wgpu::Texture>,
    clock: f64,
    dt: f32,
    /// What people do who are not there (`home::script`).
    posed: Vec<(usize, Out)>,
}

/// People at a machine, those with a place first: as in the match.
fn people(setup: &Setup, machine: u32) -> Vec<&Person> {
    let mut all: Vec<&Person> = setup.people.iter().filter(|p| p.machine == machine).collect();
    if all.iter().any(|p| p.place.is_some()) {
        all.retain(|p| p.place.is_some());
    }
    all
}

fn color(setup: &Setup, player: u8) -> Color {
    let [r, g, b] = player_color(setup.place(player).map_or(0, |p| p.color).into());
    [r, g, b, 255]
}

/// Who plays at a place.
fn name(setup: &Setup, player: u8) -> String {
    let names: Vec<&str> = setup.at(player).map(|p| p.name.as_str()).collect();
    match setup.place(player).and_then(|p| p.computer.as_ref()) {
        _ if !names.is_empty() => names.join(" + "),
        Some(c) => crate::computers::name(c),
        None => tr!("player-number", n = player.to_string().as_str()),
    }
}

fn why(setup: &Setup, no: No) -> String {
    match no {
        No::Room => tr!("page-starts-no-room"),
        No::Area => tr!("page-starts-no-area"),
        No::Near(0) => tr!("page-starts-near-secret"),
        No::Near(n) => tr!("page-starts-near", name = name(setup, n).as_str()),
    }
}

/// So many steps beside the pointer still count as meant, however large they
/// are seen.
fn slip(game: GameId) -> u32 {
    match game {
        GameId::S3 | GameId::S4 => 4,
        _ => 1,
    }
}

/// And so far beside it, for land that is seen from far away. Units.
const BESIDE: f32 = 32.0;
/// Around the pointer it is shown so far where there is room, and how close
/// together. Units.
const AROUND: f32 = 170.0;
const APART: f32 = 15.0;

impl Seat {
    fn new(look: &Look, person: &Person, area: Area) -> Seat {
        let size = screen(area.size());
        let mut ui = Ui::new(look.skin.clone(), fonts(), size);
        ui.language = crate::tr::language();
        ui.done_word = tr!("page-ok");
        (ui.pointers, ui.pad_pointers) = (true, true);
        ui.pointer_size = crate::cursor::percent() as f32 / 100.0;
        let local = person.local;
        if local != 0 {
            ui.leave(0);
            ui.join(local.into());
        }
        Seat {
            local,
            area,
            eye: Eye { middle: (0.0, 0.0), zoom: 1.0, size: area.size() },
            begun: false,
            ui,
            hints: Hints::None,
            pointer: (area.w as f32 / 2.0, area.h as f32 / 2.0),
            outside: true,
            found: false,
            panels: Vec::new(),
            doing: Doing::Nothing,
            writing: None,
            draft: String::new(),
            wrong: None,
            leaving: 0.0,
            ghost: None,
            seen: None,
            shown: None,
        }
    }

    fn typing(&self) -> bool {
        self.ui.typing(self.local.into()).is_some()
    }

    fn uses_pad(&self) -> bool {
        matches!(self.hints, Hints::Pad(_))
    }

    fn on_panel(&self) -> bool {
        self.panels.iter().any(|p| p.contains(self.pointer.0, self.pointer.1))
    }

    fn view(&self) -> View {
        let (x, y) = (self.area.x as f32, self.area.y as f32);
        let contexts = if self.typing() {
            self.ui.contexts(self.local.into())
        } else {
            vec![Context::Editor, Context::Match, Context::Global]
        };
        View {
            rect: Rect::new(x, y, self.area.w as f32, self.area.h as f32).into(),
            contexts,
            targets: self.panels.iter().map(|p| p.shift(x, y).into()).collect(),
        }
    }

    fn click(&mut self, action: Action, phase: Phase, amount: f32) {
        self.ui.take(self.local.into(), &Out::Act(Did { context: Context::Menu, action, phase, amount }));
    }
}

impl Choosing {
    fn new(gpu: &Gpu, format: wgpu::TextureFormat, made: Made, spots: Spots, alone: Option<Room>, before: Vec<Option<Node>>) -> Result<Choosing> {
        Ok(Choosing {
            is_alone: alone.is_some(),
            alone,
            before,
            stage: Stage::new(made, format)?,
            layout: Layout::new(spots.game, spots.width, spots.height),
            spots,
            seats: Vec::new(),
            look: Look::new(screen((1280, 720)).unit(), Under::default()),
            paint: Renderer::new(&gpu.device, format),
            dots: Vec::new(),
            format,
            small: None,
            clock: 0.0,
            dt: 0.0,
            posed: Vec::new(),
        })
    }

    /// The field that the system's keyboard is for.
    pub fn entry(&self) -> Option<wusel_input::entry::Field> {
        self.seats.iter().find_map(|s| s.ui.wanted_entry())
    }

    /// So many pixels at the lower edge of the window are under that keyboard.
    pub fn covered(&mut self, pixels: u32, window: u32) {
        for s in &mut self.seats {
            s.ui.covered((s.area.y + s.area.h + pixels).saturating_sub(window) as f32);
        }
    }

    /// Seconds that were left when it was shown last.
    fn left(&self) -> Option<u16> {
        self.seats.first()?.shown.as_ref()?.left
    }

    /// People have their own pointers here.
    pub fn hides_pointer(&self) -> bool {
        self.seats.iter().any(|s| !s.outside)
    }

    pub fn left_window(&mut self) {
        self.seats.iter_mut().for_each(|s| s.outside = true);
    }

    // ---- views ----

    /// Everybody at this screen has a view, as large as there is room for.
    fn arrange(&mut self, setup: &Setup, machine: u32, size: (u32, u32)) {
        let people = people(setup, machine);
        // (somebody has to see it, also if only computers play)
        let nobody = Person { machine, local: 0, name: String::new(), device: Default::default(), place: None, ready: false };
        let people = if people.is_empty() { vec![&nobody] } else { people };
        let areas = views(people.len(), size);
        let unit = screen(areas[0].size()).unit();
        if let Some(which) = self.look.next(unit, Under::default()) {
            self.look = Look::of(which, unit, Under::default());
            self.seats.iter_mut().for_each(|s| s.ui.wear(self.look.skin.clone()));
        }
        if self.seats.iter().map(|s| s.local).ne(people.iter().map(|p| p.local)) {
            let mut old = std::mem::take(&mut self.seats);
            for (p, area) in people.iter().zip(&areas) {
                let kept = old.iter().position(|s| s.local == p.local).map(|n| old.swap_remove(n));
                self.seats.push(kept.unwrap_or_else(|| Seat::new(&self.look, p, *area)));
            }
        }
        for (s, area) in self.seats.iter_mut().zip(areas) {
            if screen(area.size()) != s.ui.screen() {
                s.ui.set_screen(screen(area.size()));
            }
            (s.area, s.eye.size) = (area, area.size());
        }
        for n in 0..self.seats.len() {
            if !std::mem::replace(&mut self.seats[n].begun, true) {
                self.go_home(n, setup, machine);
            }
        }
    }

    fn player(&self, seat: usize, setup: &Setup, machine: u32) -> Option<u8> {
        setup.person(machine, self.seats[seat].local)?.place
    }

    /// How near and far somebody may look.
    fn zooms(&self, eye: &Eye) -> (f32, f32) {
        let whole = self.stage.ground.whole(eye.size) * 0.95;
        (whole.max(0.04), (48.0 * 2.5 / self.stage.ground.across).max(1.0))
    }

    /// Shows somebody his place, his team's land or the middle of it all.
    fn go_home(&mut self, seat: usize, setup: &Setup, machine: u32) {
        let g = &self.stage.ground;
        let me = self.player(seat, setup, machine);
        let mut eye = self.seats[seat].eye;
        let whole = g.whole(eye.size);
        let near = (28.0 / g.across).max(whole);
        let place = |n: Node| g.place((n.0.into(), n.1.into()));
        let team = me.map(|n| setup.teams()[usize::from(n) - 1]);
        let area = setup.starts.areas.iter().filter(|_| setup.starts.kind == Kind::Areas).find(|a| Some(a.team) == team);
        if let Some(at) = me.and_then(|n| setup.place(n)?.at) {
            (eye.middle, eye.zoom) = (place(at), near);
        } else if let Some(r) = area.map(|a| a.rect) {
            let middle = (i32::from(r.left + r.width / 2), i32::from(r.top + r.height / 2));
            // (an area that leans needs more room than it is wide)
            let lean = if g.wraps { 0.0 } else { f32::from(r.height) / 2.0 };
            let zoom = (eye.size.0 as f32 / ((f32::from(r.width) + lean) * g.across)).min(eye.size.1 as f32 / (f32::from(r.height) * g.down));
            (eye.middle, eye.zoom) = (g.flat(middle.0 as f32, middle.1), (zoom * 0.85).clamp(whole, near));
        } else {
            let own = me.and_then(|n| *self.spots.own.get(usize::from(n) - 1)?);
            let [left, top, right, bottom] = g.bounds();
            eye.middle = own.map_or(((left + right) / 2.0, (top + bottom) / 2.0), place);
            eye.zoom = (whole * 3.0).clamp(whole, near);
        }
        g.keep(&mut eye);
        self.seats[seat].eye = eye;
    }

    fn zoom_by(&mut self, seat: usize, steps: f32) {
        let (least, most) = self.zooms(&self.seats[seat].eye);
        let s = &mut self.seats[seat];
        // around the pointer, or around the middle for a controller, whose pointer rests there
        let before = s.eye.to_land(s.pointer);
        s.eye.zoom = (s.eye.zoom * 1.15f32.powf(steps)).clamp(least, most);
        let after = s.eye.to_land(s.pointer);
        s.eye.middle = (s.eye.middle.0 + before.0 - after.0, s.eye.middle.1 + before.1 - after.1);
        self.stage.ground.keep(&mut s.eye);
    }

    fn glide(&mut self, seat: usize, input: &Input, dt: f32) {
        let s = &mut self.seats[seat];
        if s.typing() {
            return;
        }
        let local = usize::from(s.local);
        let (mut x, mut y) = input.scroll(local);
        let (w, h) = (s.eye.size.0 as f32, s.eye.size.1 as f32);
        // the pointer at the edge of the view, but not a finger and not on its way to a panel
        let free = !s.outside && !s.ui.screen().touch && !s.uses_pad() && input.player(local).touch.idle();
        if free && !s.on_panel() && s.doing == Doing::Nothing {
            let (px, py) = s.pointer;
            x += f32::from(u8::from(px >= w - 2.0)) - f32::from(u8::from(px <= 1.0));
            y += f32::from(u8::from(py >= h - 2.0)) - f32::from(u8::from(py <= 1.0));
        }
        if x != 0.0 || y != 0.0 {
            let speed = h.max(500.0) * 0.9 * dt / s.eye.zoom;
            s.eye.middle.0 += x.clamp(-1.0, 1.0) * speed;
            s.eye.middle.1 += y.clamp(-1.0, 1.0) * speed;
            self.stage.ground.keep(&mut s.eye);
        }
        let z = input.zoom(local);
        if z != 0.0 {
            self.zoom_by(seat, z * dt * 9.0);
        }
    }

    // ---- what people do ----

    /// One frame. `room`: where the match is arranged.
    fn frame(&mut self, input: &mut Input, room: &mut Room, dt: f32, size: (u32, u32)) -> Vec<Want> {
        self.clock += f64::from(dt);
        self.dt += dt;
        let machine = room.machine();
        // what the others keep secret is not shown to the host either
        let Some(setup) = room.setup().map(|s| s.seen_by(machine)) else { return Vec::new() };
        self.arrange(&setup, machine, size);
        for (local, no) in room.refused() {
            let text = why(&setup, no);
            self.say_why(local, Note::Why(text));
        }

        let mut views = vec![View::default(); MAX_SEATS];
        for s in &mut self.seats {
            s.panels = s.ui.panels();
            let (x, y) = (s.area.x as f32, s.area.y as f32);
            views[usize::from(s.local)] = s.view();
            let t = &mut input.player_mut(s.local.into()).touch;
            t.mode = touch::Mode::MoveMap;
            t.panels = s.panels.iter().map(|p| [p.x + x, p.y + y, p.right() + x, p.bottom() + y]).collect();
            t.sheets.clear();
        }
        let mut wants = Vec::new();
        let mut done = input.update(self.clock, &views);
        done.append(&mut self.posed);
        for s in &mut self.seats {
            s.ui.sense(input);
            if !std::mem::replace(&mut s.found, true) {
                // the pointer is where it was before, if it has been here at all
                let p = &input.player(s.local.into()).pointer;
                let at = (p.x - s.area.x as f32, p.y - s.area.y as f32);
                if at.0 > 0.0 && at.1 > 0.0 && at.0 < s.area.w as f32 && at.1 < s.area.h as f32 {
                    (s.pointer, s.outside) = (at, false);
                    s.ui.take(s.local.into(), &Out::Pointer { x: at.0, y: at.1, warp: false });
                }
            }
        }
        for (local, o) in done {
            if let Some(n) = self.seats.iter().position(|s| usize::from(s.local) == local) {
                self.take(n, &o, room, &setup, &mut wants);
            }
        }
        for n in 0..self.seats.len() {
            self.glide(n, input, dt);
            for e in self.seats[n].ui.tick(self.clock) {
                self.event(n, &e, room, &setup, &mut wants);
            }
            if !self.seats[n].ui.take_sounds().is_empty() {
                wants.push(Want::Click);
            }
        }
        // (what they did may have changed it)
        let setup = room.setup().map(|s| s.seen_by(machine)).unwrap_or(setup);
        for n in 0..self.seats.len() {
            self.point(n, input, &setup, machine);
            self.show(n, room, &setup, machine);
        }
        wants
    }

    fn say_why(&mut self, local: u8, note: Note) {
        let until = self.clock + SAID;
        if let Some(s) = self.seats.iter_mut().find(|s| s.local == local) {
            s.wrong = Some((note, until));
        }
    }

    fn take(&mut self, seat: usize, o: &Out, room: &mut Room, setup: &Setup, wants: &mut Vec<Want>) {
        let s = &mut self.seats[seat];
        let local = usize::from(s.local);
        match o {
            Out::Pointer { x, y, warp } => {
                let at = (x - s.area.x as f32, y - s.area.y as f32);
                if *warp && self.seats.len() == 1 {
                    wants.push(Want::Pointer(*x, *y));
                }
                let s = &mut self.seats[seat];
                if let Doing::Moving { way, .. } = &mut s.doing {
                    let (dx, dy) = (at.0 - s.pointer.0, at.1 - s.pointer.1);
                    *way += dx.hypot(dy);
                    s.eye.middle = (s.eye.middle.0 - dx / s.eye.zoom, s.eye.middle.1 - dy / s.eye.zoom);
                    self.stage.ground.keep(&mut s.eye);
                }
                (s.pointer, s.outside) = (at, false);
                s.ui.take(local, &Out::Pointer { x: at.0, y: at.1, warp: false });
            }
            Out::Act(a) if a.context == Context::Editor => self.act(seat, a, room, setup, wants),
            Out::Act(a) if a.context == Context::Match => match (a.action, a.phase) {
                (Action::Chat | Action::TeamChat, Phase::Down) => self.write(seat, room),
                (Action::TutorialNext, Phase::Down) => self.ready(seat, room, setup),
                _ => {}
            },
            Out::Act(a) if a.context == Context::Global => match (a.action, a.phase) {
                (Action::Fullscreen, Phase::Down) => wants.push(Want::Fullscreen),
                (Action::Screenshot, Phase::Down) => wants.push(Want::Screenshot),
                _ => {}
            },
            Out::Hints(h) => {
                s.hints = *h;
                s.ui.take(local, o);
            }
            // (who sits here has been decided)
            Out::Seat(_) => {}
            _ => s.ui.take(local, o),
        }
    }

    fn act(&mut self, seat: usize, a: &Did, room: &mut Room, setup: &Setup, wants: &mut Vec<Want>) {
        use Action as A;
        let (down, up) = (a.phase == Phase::Down, a.phase == Phase::Up);
        let on_panel = self.seats[seat].on_panel();
        let s = &mut self.seats[seat];
        match a.action {
            A::Paint if down && on_panel => {
                s.doing = Doing::Panel;
                s.click(A::Click, Phase::Down, 1.0);
            }
            A::Paint if down => {
                let at = self.stage.ground.under(s.eye.to_land(s.pointer));
                if self.choose(seat, at, room, setup) {
                    wants.push(Want::Click);
                }
            }
            A::Paint if up && s.doing == Doing::Panel => {
                s.doing = Doing::Nothing;
                s.click(A::Click, Phase::Up, 0.0);
            }
            A::Erase | A::Pick if down && on_panel => s.click(A::RightClick, Phase::Down, 1.0),
            A::Erase | A::Pick if down => s.doing = Doing::Moving { way: 0.0, undo: true },
            A::DragMap if down => s.doing = Doing::Moving { way: 0.0, undo: false },
            A::Erase | A::Pick | A::DragMap if up => {
                if let Doing::Moving { way, undo: true } = s.doing
                    && way < 8.0
                {
                    room.wish(Wish::Start { local: s.local, at: None });
                }
                if matches!(s.doing, Doing::Moving { .. }) {
                    s.doing = Doing::Nothing;
                }
            }
            A::ZoomIn | A::ZoomOut if a.phase == Phase::Step => {
                let closer = a.action == A::ZoomIn;
                if on_panel {
                    return s.click(if closer { A::ListUp } else { A::ListDown }, Phase::Step, a.amount);
                }
                self.zoom_by(seat, if closer { a.amount } else { -a.amount });
            }
            A::GameMenu if down => self.ready(seat, room, setup),
            A::Cancel if down => self.cancel(seat, wants),
            _ => {}
        }
    }

    /// Esc: what is open closes; twice leads back.
    fn cancel(&mut self, seat: usize, wants: &mut Vec<Want>) {
        let s = &mut self.seats[seat];
        if s.writing.take().is_some() {
        } else if s.leaving > self.clock {
            wants.push(Want::Back);
        } else {
            s.leaving = self.clock + SAID;
            s.wrong = Some((Note::Again, s.leaving));
        }
    }

    fn write(&mut self, seat: usize, room: &Room) {
        let s = &mut self.seats[seat];
        if !self.is_alone && room.may_chat() {
            s.writing = if s.writing.is_some() { None } else { Some(std::mem::take(&mut s.draft)) };
        }
    }

    fn ready(&mut self, seat: usize, room: &mut Room, setup: &Setup) {
        let local = self.seats[seat].local;
        if let Some(p) = setup.person(room.machine(), local).filter(|p| p.place.is_some()) {
            room.wish(Wish::Ready { local, on: !p.ready });
        }
    }

    /// So many units on the screen in steps on the land.
    fn steps(&self, seat: usize, units: f32) -> f32 {
        let s = &self.seats[seat];
        units * s.ui.measures().k / (self.stage.ground.across * s.eye.zoom)
    }

    /// May this player begin there, or else next to it?
    fn best(&self, seat: usize, setup: &Setup, player: u8, at: Far) -> Result<Node, No> {
        let (ground, s) = (&self.stage.ground, &self.seats[seat]);
        let may = |n: Node| setup.may_start(&self.spots, player, n);
        let no = match ground.wrap(at).map_or(Err(No::Room), |n| may(n).map(|()| n)) {
            Ok(n) => return Ok(n),
            Err(no) => no,
        };
        let far = (BESIDE * s.ui.measures().k).max(slip(self.spots.game) as f32 * ground.across * s.eye.zoom);
        ground.beside(&s.eye, at, far, |n| may(n).is_ok()).ok_or(no)
    }

    /// Whether that is a place for him.
    fn choose(&mut self, seat: usize, at: Far, room: &mut Room, setup: &Setup) -> bool {
        let Some(player) = self.player(seat, setup, room.machine()) else { return false };
        let local = self.seats[seat].local;
        self.seats[seat].wrong = None;
        if !setup.chooses_start(player) {
            self.say_why(local, Note::Map);
            return false;
        }
        match self.best(seat, setup, player, at) {
            Ok(n) => room.wish(Wish::Start { local, at: Some(n) }),
            Err(no) => {
                self.say_why(local, Note::Why(why(setup, no)));
                return false;
            }
        }
        true
    }

    fn event(&mut self, seat: usize, e: &Event, room: &mut Room, setup: &Setup, wants: &mut Vec<Want>) {
        let s = &mut self.seats[seat];
        match (&e.what, e.id) {
            (What::Press | What::Choose(_), page::READY) => self.ready(seat, room, setup),
            (What::Press, page::BACK) => wants.push(Want::Back),
            (What::Press, page::CHAT) => self.write(seat, room),
            (What::Press, page::HOME) => self.go_home(seat, setup, room.machine()),
            (What::Point { at, grip: Grip::Down | Grip::Move }, page::MINI) => {
                let [left, top, right, bottom] = self.stage.ground.bounds();
                s.eye.middle = (left + at.0 * (right - left), top + at.1 * (bottom - top));
                self.stage.ground.keep(&mut s.eye);
            }
            (What::Text(t), page::SAY) => s.writing = Some(t.clone()),
            (What::Undone, page::SAY) => s.writing = None,
            (What::Left, page::SAY) => s.draft = s.writing.take().unwrap_or_default(),
            (What::Done, page::SAY) => {
                let text = s.writing.take().filter(|t| !t.trim().is_empty());
                if text.as_deref().is_some_and(|t| wusel_match::typed::whispered(t).is_some()) {
                    let local = s.local;
                    self.say_why(local, Note::Why(tr!("whisper-not-here")));
                } else if let Some(text) = text {
                    // several people at one screen have one line to the others
                    let several = self.seats.len() > 1;
                    let who = setup.person(room.machine(), self.seats[seat].local).filter(|_| several);
                    room.say(&who.map_or(text.clone(), |w| format!("{}: {text}", w.name)));
                }
            }
            _ => {}
        }
    }

    // ---- what they see ----

    /// The place under the pointer, and those around it.
    fn point(&mut self, seat: usize, input: &Input, setup: &Setup, machine: u32) {
        let s = &self.seats[seat];
        let free = !s.outside && input.player(s.local.into()).touch.idle() && !matches!(s.ui.screen(), x if x.touch && !s.uses_pad());
        let me = self.player(seat, setup, machine).filter(|n| free && !s.on_panel() && setup.chooses_start(*n));
        let ground = &self.stage.ground;
        let at = ground.under(s.eye.to_land(s.pointer));
        let (Some(me), Some(_)) = (me, ground.wrap(at)) else {
            (self.seats[seat].ghost, self.seats[seat].seen) = (None, None);
            return;
        };
        if s.seen.as_ref().is_some_and(|(there, zoom, then)| *there == at && *zoom == s.eye.zoom && then.places == setup.places && then.starts.areas == setup.starts.areas) {
            return;
        }
        let ok = |n: Node| setup.may_start(&self.spots, me, n).is_ok();
        let best = self.best(seat, setup, me, at);
        let far = AROUND * s.ui.measures().k;
        let part = Eye { middle: s.eye.to_land(s.pointer), size: (far as u32 * 2, far as u32 * 2), ..s.eye };
        let mut around = Vec::new();
        ground.each(&part, self.steps(seat, APART).ceil() as i32, |there, n, p| {
            if (p.0 - far).hypot(p.1 - far) < far {
                around.push((there, ok(n)));
            }
        });
        let far = best.ok().map_or(at, |n| ground.near(n, ground.place(at)));
        let own = setup.place(me).and_then(|p| p.at);
        let s = &mut self.seats[seat];
        s.seen = Some((at, s.eye.zoom, setup.clone()));
        // (over the own place there is nothing to be seen but that)
        s.ghost = (best.ok().is_none() || best.ok() != own).then_some(Ghost { at: far, fits: best.is_ok(), around });
    }

    /// The page over the land.
    fn show(&mut self, seat: usize, room: &Room, setup: &Setup, machine: u32) {
        let me = self.player(seat, setup, machine);
        let own = me.and_then(|n| setup.place(n)?.at);
        let everybody = setup.players();
        let is_ready = |n: u8| setup.at(n).next().is_none_or(|_| setup.at(n).all(|p| p.ready));
        let people = everybody.iter().map(|&n| Chooser {
            player: n,
            name: name(setup, n),
            color: color(setup, n),
            placed: setup.place(n).is_some_and(|p| p.at.is_some()) || !setup.chooses_start(n),
            ready: is_ready(n),
        });
        let playing = || setup.people.iter().filter(|p| p.place.is_some());
        let mini = self.mini(seat, setup, me);
        let s = &mut self.seats[seat];
        if s.wrong.as_ref().is_some_and(|w| w.1 < self.clock) {
            s.wrong = None;
        }
        let note = match (&s.wrong, me, &s.ghost) {
            (Some((note, _)), ..) => note.clone(),
            (None, None, _) => Note::Nothing,
            (None, Some(n), _) if !setup.chooses_start(n) => Note::Map,
            (None, Some(_), Some(g)) if g.fits => Note::Fits,
            (None, Some(n), Some(g)) => {
                let node = self.stage.ground.wrap(g.at);
                let no = node.map_or(Err(No::Room), |at| setup.may_start(&self.spots, n, at)).err();
                no.map_or(Note::Nothing, |no| Note::Why(why(setup, no)))
            }
            (None, Some(_), None) if own.is_some() => Note::Yours,
            (None, Some(_), None) => Note::Point,
        };
        let chat = (!self.is_alone && room.may_chat()).then(|| {
            let all = room.said();
            all[all.len().saturating_sub(6)..].to_vec()
        });
        let now = page::Choosing {
            left: setup.starts.now.filter(|_| setup.starts.time > 0),
            people: people.collect(),
            me,
            ready: (playing().filter(|p| p.ready).count(), playing().count()),
            note,
            mini,
            chat,
            writing: s.writing.clone(),
            host: room.is_host(),
            pad: s.uses_pad(),
        };
        if s.shown.as_ref() == Some(&now) {
            return;
        }
        let began = now.writing.is_some() && s.shown.as_ref().is_none_or(|b| b.writing.is_none());
        let page = now.page(&super::say());
        s.shown = Some(now);
        if s.ui.page() == Id::NONE { s.ui.open(page) } else { s.ui.set(page::PAGE, page) }
        if began {
            s.ui.type_in(s.local.into(), page::SAY);
        }
    }

    /// The small map with everything on it.
    fn mini(&self, seat: usize, setup: &Setup, me: Option<u8>) -> Plot {
        let l = &self.layout;
        let mut out = Plot { pic: self.small.as_ref().map(|_| MINI), ratio: l.aspect(), ..Plot::default() };
        for f in self.fields(setup, me) {
            let r = f.rect;
            for corners in l.corners(r.left, r.top, r.width, r.height) {
                out.fields.push(Corners { corners, color: f.color, chosen: f.own, ..Corners::default() });
            }
        }
        // what is seen now, in steps so small that nobody sees them
        let g = &self.stage.ground;
        let [left, top, right, bottom] = g.bounds();
        let eye = &self.seats[seat].eye;
        let part = |v: f32, from: f32, to: f32| ((v - from) / (to - from) * 400.0).round() / 400.0;
        let at = |p: (f32, f32)| {
            let p = eye.to_land(p);
            (part(p.0, left, right), part(p.1, top, bottom))
        };
        let (a, b) = (at((0.0, 0.0)), at((eye.size.0 as f32, eye.size.1 as f32)));
        let copies = if g.wraps { -1..=1 } else { 0..=0 };
        for (i, j) in copies.clone().flat_map(|j| copies.clone().map(move |i| (i as f32, j as f32))) {
            let (l, t, r, b) = (a.0 + i, a.1 + j, b.0 + i, b.1 + j);
            if r > 0.0 && l < 1.0 && b > 0.0 && t < 1.0 {
                let corners = [(l, t), (r, t), (r, b), (l, b)];
                out.fields.push(Corners { corners, color: [255, 255, 255, 230], hollow: true, ..Corners::default() });
            }
        }
        for m in self.marks(setup, me) {
            out.discs.push(Disc { at: l.seen(m.at), color: m.color, text: m.number.to_string().into(), chosen: m.own, wrong: false });
        }
        out
    }

    fn fields(&self, setup: &Setup, me: Option<u8>) -> Vec<Field> {
        if setup.starts.kind != Kind::Areas {
            return Vec::new();
        }
        let teams = setup.teams();
        let team = me.map(|n| teams[usize::from(n) - 1]);
        let of = |a: &wusel_match::starts::Area| {
            let first = setup.players().into_iter().find(|n| teams[usize::from(*n) - 1] == a.team);
            let alone = first.filter(|n| setup.place(*n).is_some_and(|p| p.team == 0));
            let name = alone.map_or_else(|| tr!("page-team", n = a.team.to_string().as_str()), |n| name(setup, n));
            Field { rect: a.rect, color: first.map_or([150, 150, 150, 255], |n| color(setup, n)), name, own: Some(a.team) == team }
        };
        setup.starts.areas.iter().map(of).collect()
    }

    fn marks(&self, setup: &Setup, me: Option<u8>) -> Vec<Mark> {
        let one = |n: u8| {
            // (whoever cannot choose begins where the map says)
            let at = if setup.chooses_start(n) { setup.place(n)?.at? } else { (*self.spots.own.get(usize::from(n) - 1)?)? };
            let ready = setup.at(n).next().is_some() && setup.at(n).all(|p| p.ready);
            Some(Mark { at, color: color(setup, n), number: n, name: page::short(&name(setup, n)), own: Some(n) == me, ready })
        };
        setup.players().into_iter().filter_map(one).collect()
    }

    // ---- the picture ----

    fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32), setup: &Setup, machine: u32) {
        if self.seats.is_empty() {
            return;
        }
        let (d, q) = (&gpu.device, &gpu.queue);
        if self.small.is_none() {
            // (exactly the land, so that everything on it has its place)
            let [left, top, right, bottom] = self.stage.ground.bounds();
            let high = SMALL as f32 * (bottom - top) / (right - left);
            let small = (SMALL, high.round().clamp(16.0, 2.0 * SMALL as f32) as u32);
            let t = self.stage.small(gpu, self.format, self.seats.len(), small);
            self.paint.set_view(d, MINI, &t.create_view(&Default::default()), small.0, small.1);
            // (shown as wide as the map pictures of the menu, where low land is stretched)
            for s in &mut self.seats {
                s.ui.picture(MINI, small.0 as f32, small.0 as f32 / self.layout.aspect());
            }
            self.small = Some(t);
        }
        let eyes: Vec<Eye> = self.seats.iter().map(|s| s.eye).collect();
        self.stage.render(gpu, target, size, &eyes, std::mem::take(&mut self.dt), self.seats[0].ui.fonts());

        let mut all = List::default();
        let (clock, spots, ground) = (self.clock, &self.spots, &self.stage.ground);
        while self.dots.len() < self.seats.len() {
            self.dots.push(Dots::new(gpu, self.format));
        }
        let seen: Vec<_> = (0..self.seats.len()).map(|n| {
            let me = self.player(n, setup, machine);
            (self.fields(setup, me), self.marks(setup, me))
        }).collect();
        for ((s, (fields, marks)), dots) in self.seats.iter_mut().zip(&seen).zip(&mut self.dots) {
            let mut p = Pencil { ground, spots, eye: s.eye, ui: &mut s.ui, cloth: Vec::new(), dots: Vec::new(), list: List::default() };
            p.fields(fields);
            if let Some(g) = &s.ghost {
                p.ghost(g);
            }
            p.marks(marks);
            let Pencil { cloth, dots: points, list, .. } = p;
            dots.cover(gpu, &cloth, 1.0, (0.0, 0.0));
            dots.prepare(gpu, s.eye.size, &points);
            let view = Rect::new(0.0, 0.0, s.area.w as f32, s.area.h as f32);
            all.push(State { dx: s.area.x as f32, dy: s.area.y as f32, clip: Some(view), ..State::default() });
            all.append(&list);
            let mut page = s.ui.paint(clock).list.clone();
            self.look.skin.alive(&mut page, clock, s.ui.calm);
            all.append(&page);
            all.pop();
            for (pic, i) in s.ui.take_pictures() {
                self.paint.set(d, q, pic, i.w, i.h, &i.rgba);
            }
            // (what one does not need another may still show)
            for c in s.ui.take_large() {
                if let Change::Set(pic, large) = c {
                    self.paint.set_ready(d, q, pic, large);
                }
            }
            s.ui.take_wanted();
        }
        self.paint.prepare(d, q, size, &all, self.seats[0].ui.fonts());
        let mut enc = d.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("choosing"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            for (s, dots) in self.seats.iter().zip(&self.dots) {
                let Area { x, y, w, h } = s.area;
                pass.set_viewport(x as f32, y as f32, w as f32, h as f32, 0.0, 1.0);
                pass.set_scissor_rect(x, y, w, h);
                dots.draw(&mut pass);
            }
            pass.set_viewport(0.0, 0.0, size.0 as f32, size.1 as f32, 0.0, 1.0);
            pass.set_scissor_rect(0, 0, size.0, size.1);
            self.paint.draw(&mut pass);
        }
        q.submit([enc.finish()]);
    }
}

// ---- the client ----

impl Home {
    /// People choose where they begin.
    pub fn is_choosing(&self) -> bool {
        self.choosing.is_some()
    }

    /// The land and its picture are made by somebody else: that takes a moment.
    fn make_land(&mut self, setup: Option<Box<Setup>>, land: impl FnOnce() -> Result<(Match, Spots)> + Send + 'static, ground: u32) {
        let (gpu, format) = (self.gpu.clone(), self.format);
        let here = setup.as_deref().or(self.rooms.room.as_ref().and_then(Room::setup));
        let views = here.map_or(1, |s| people(s, self.rooms.room.as_ref().map_or(HOST, Room::machine)).len().max(1));
        let make = move || -> Result<(Made, Spots)> {
            let (land, spots) = land()?;
            Ok((Made::new(&gpu, format, land, ground, views)?, spots))
        };
        let (tx, rx) = channel();
        let thread = std::thread::Builder::new().name("land".into());
        match thread.spawn(move || _ = tx.send(make().map_err(|e| format!("{e:#}")))) {
            Ok(_) => self.preparing = Some(Preparing { from: rx, setup }),
            Err(e) => self.error(&e.to_string()),
        }
    }

    /// The host begins, but first everybody chooses.
    pub(super) fn prepare_land(&mut self, mut setup: Setup) -> Result<()> {
        let map = self.map.as_ref().context("no map")?;
        if setup.options.is_empty() {
            setup.options = crate::options::rules(&[setup.rules()]);
        }
        let (map, ground, arranged) = (map.clone(), map.texture_set().into(), setup.clone());
        let land = move || -> Result<(Match, Spots)> {
            let data = map.land(&arranged.repeat)?;
            let land = arranged.empty_land(&data, &online::rulebook(true)?).map_err(anyhow::Error::msg)?;
            let spots = Spots::of_land(&data, &land).map_err(anyhow::Error::msg)?;
            Ok((land, spots))
        };
        self.make_land(Some(Box::new(setup)), land, ground);
        Ok(())
    }

    /// Every frame: the land has come, or it is over.
    pub(super) fn look_choosing(&mut self) {
        if let Some(Room::Guest(g)) = &self.rooms.room {
            let on = g.lobby.as_ref().is_some_and(|l| l.starts.now.is_some());
            let here = self.choosing.is_some() || self.preparing.is_some();
            if !on && here {
                // the match comes next, or its host has gone back to the settings
                let all = g.lobby.as_ref().is_some_and(|l| l.people.iter().all(|p| p.ready || p.place.is_none()));
                let time_is_up = self.choosing.as_ref().is_some_and(|c| c.left().is_some_and(|left| left <= 1));
                (self.choosing, self.preparing) = (None, None);
                if !all && !time_is_up {
                    self.loaded();
                }
            } else if on && !here && let (Some(land), Some(spots)) = (&g.land, &g.spots) {
                let (land, spots, ground) = (land.clone(), spots.clone(), g.texture_set.into());
                let title = g.lobby.as_ref().map_or_else(String::new, |l| l.title());
                self.make_land(None, move || Ok((land, spots)), ground);
                self.loading(title, None, true);
            }
        }
        let Some(p) = &self.preparing else { return };
        let made = match p.from.try_recv() {
            Ok(made) => made,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the land could not be drawn".into()),
        };
        let setup = self.preparing.take().and_then(|p| p.setup);
        let begun = made.map_err(anyhow::Error::msg).and_then(|(made, spots)| self.begin_choosing(made, spots, setup));
        if let Err(e) = begun {
            log::warn!("{e:#}");
            if self.rooms.room.as_ref().is_some_and(|r| !r.is_host()) {
                // (else it would be tried again at once)
                self.close_room();
                self.menu.home(&mut self.ui);
            }
            self.error(&format!("{e:#}"));
        }
    }

    fn begin_choosing(&mut self, made: Made, spots: Spots, setup: Option<Box<Setup>>) -> Result<()> {
        let (gpu, format) = (self.gpu.clone(), self.format);
        let Some(setup) = setup else {
            self.choosing = Some(Box::new(Choosing::new(&gpu, format, made, spots, None, Vec::new())?));
            return Ok(());
        };
        let before = setup.places.iter().map(|p| p.at).collect();
        let mut alone = match &self.rooms.room {
            Some(_) => None,
            None => {
                let map = Some(self.map.clone().context("no map")?);
                let link: DynLink = Box::new(Nobody);
                Some(Room::Host { lobby: Box::new(HostLobby::new(link, (*setup).clone())), map, code: None })
            }
        };
        let Some(Room::Host { lobby, map, .. }) = alone.as_mut().or(self.rooms.room.as_mut()) else { anyhow::bail!("not hosting") };
        lobby.texture_set = map.as_ref().map_or(0, online::HostMap::texture_set);
        lobby.change(|s| *s = *setup);
        lobby.spots = Some(spots.clone());
        let choosing = Choosing::new(&gpu, format, made, spots, None, before)?;
        lobby.choose(choosing.stage.land(), online::seed()).map_err(anyhow::Error::msg)?;
        self.choosing = Some(Box::new(Choosing { is_alone: alone.is_some(), alone, ..choosing }));
        Ok(())
    }

    /// One frame of it.
    pub(super) fn choose(&mut self, dt: f32) {
        let Some(mut c) = self.choosing.take() else { return };
        let mut alone = c.alone.take();
        let is_alone = alone.is_some();
        let Some(room) = alone.as_mut().or(self.rooms.room.as_mut()) else {
            // the others are gone
            return self.loaded();
        };
        if let Room::Host { lobby, .. } = room
            && is_alone
        {
            lobby.poll(|_, _| None);
        }
        let wants = c.frame(&mut self.input, room, dt, self.size);
        let noise = &mut self.noise;
        for w in &wants {
            match *w {
                Want::Back => {}
                Want::Fullscreen => self.acts.push(Act::Fullscreen),
                Want::Screenshot => self.acts.push(Act::Screenshot),
                Want::Pointer(x, y) => self.acts.push(Act::Pointer(x, y)),
                Want::Click => noise.iter_mut().for_each(|n| n.click()),
            }
        }
        let back = wants.contains(&Want::Back);
        let Room::Host { lobby, .. } = room else {
            if back {
                self.close_room();
                self.loaded();
                return self.menu.home(&mut self.ui);
            }
            self.choosing = Some(c);
            return;
        };
        if back {
            lobby.stop_choosing();
            // those the host had set stay
            lobby.change(|s| s.places.iter_mut().zip(&c.before).for_each(|(p, at)| p.at = *at));
            return self.loaded();
        }
        if !lobby.chosen() {
            c.alone = alone;
            self.choosing = Some(c);
            return;
        }
        let settled = lobby.settle();
        let setup = lobby.setup.clone();
        match settled {
            Ok(()) => {
                let title = self.menu.world.loading.title.clone();
                self.loading(title, None, false);
                (self.starting, self.settled) = (Some((SHOWN, Box::new(setup))), true);
            }
            Err(why) => self.error(&why),
        }
    }

    /// Somebody does something without a device: `what` as in [`super::script`].
    pub(super) fn on_land(&mut self, local: u8, what: &str, button: Id, numbers: &[f32]) -> Option<()> {
        let c = self.choosing.as_mut()?;
        let bounds = c.stage.ground.bounds();
        let whole = c.stage.ground.whole(c.seats.first()?.eye.size);
        let s = c.seats.iter_mut().find(|s| s.local == local)?;
        let (w, h) = (s.area.w as f32, s.area.h as f32);
        if let ("look", [x, y, zoom]) = (what, numbers) {
            let [left, top, right, bottom] = bounds;
            s.eye.middle = (left + x * (right - left), top + y * (bottom - top));
            s.eye.zoom = whole * zoom;
            return Some(());
        }
        let (x, y) = match numbers {
            [x, y] => (x * w, y * h),
            _ => s.ui.rect(button)?.center(),
        };
        let (local, x, y) = (usize::from(local), s.area.x as f32 + x, s.area.y as f32 + y);
        c.posed.push((local, Out::Pointer { x, y, warp: false }));
        if what == "click" {
            let act = |phase| Out::Act(Did { context: Context::Editor, action: Action::Paint, phase, amount: 1.0 });
            c.posed.extend([(local, act(Phase::Down)), (local, act(Phase::Up))]);
        }
        Some(())
    }

    /// Where everything is on the pages, also if nobody draws them.
    pub(super) fn lay_out_choosing(&mut self) {
        if let Some(c) = &mut self.choosing {
            c.seats.iter_mut().for_each(|s| _ = s.ui.paint(c.clock));
        }
    }

    pub(super) fn render_choosing(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32)) -> bool {
        let Some(c) = &mut self.choosing else { return false };
        let alone = c.alone.take();
        if let Some(room) = alone.as_ref().or(self.rooms.room.as_ref())
            && let Some(setup) = room.setup()
        {
            let machine = room.machine();
            c.render(gpu, target, size, &setup.seen_by(machine), machine);
        }
        c.alone = alone;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_match::setup::Place;

    fn setup() -> Setup {
        let place = |n| Place { tribe: None, guise: None, fixed: false, team: 0, color: n, computer: None, closed: false, at: None, temper: Default::default(), given: false, handicap: Default::default(), plain_start: false, most_soldiers: 0, excluded: None };
        let mut s = Setup { places: (0..4).map(place).collect(), ..Setup::default() };
        for (machine, local, place) in [(0, 0, Some(1)), (0, 1, None), (1, 0, None), (1, 1, None), (0, 2, Some(3))] {
            s.people.push(Person { machine, local, name: format!("{machine}{local}"), device: Default::default(), place, ready: false });
        }
        s
    }

    #[test]
    fn whoever_plays_has_a_view() {
        let of = |s: &Setup, machine| people(s, machine).iter().map(|p| p.local).collect::<Vec<_>>();
        let s = setup();
        assert_eq!(of(&s, 0), [0, 2]);
        // all of them watch
        assert_eq!(of(&s, 1), [0, 1]);
        assert!(of(&s, 2).is_empty());
    }

    #[test]
    fn a_match_without_others() {
        let link: DynLink = Box::new(Nobody);
        let mut s = setup();
        s.add_machine(0, "here");
        let mut lobby = HostLobby::new(link, s);
        lobby.poll(|_, _| None);
        assert!(!lobby.choosing() && !lobby.transport.chat_allowed());
        lobby.wish(Wish::Ready { local: 0, on: true });
        assert!(lobby.setup.person(0, 0).unwrap().ready);
    }

    #[test]
    fn names_of_players() {
        let mut s = setup();
        assert_eq!(name(&s, 1), "00");
        s.people[1].place = Some(1);
        assert_eq!(name(&s, 1), "00 + 01");
        assert_eq!(color(&s, 1)[3], 255);
    }
}

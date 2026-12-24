// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of somebody who watches a replay or a running match, or who goes back in a match of
//! their own ([`crate::rewind`]), in all games: at the upper edge, in the look of the menu. Mouse
//! and fingers use it where it is; keys and controllers have their own for the most of it
//! ([`Timeline::contexts`]) and one to go there ([`Action::ReplayBar`]).

use super::{Look, fonts, screen};
use crate::gpu::Gpu;
use crate::replay::{Control, Step, Viewer};
use wgpu::TextureView;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use wusel_input::action::{Action, Context, Use};
use wusel_input::device::{Event, EventKind};
use wusel_input::devices::Devices;
use wusel_input::hints::Hints;
use wusel_input::input::{Input, Out};
use wusel_input::key::Mods;
use wusel_input::kind::PadKind;
use wusel_input::mapper::{Act, Phase, key_inputs};
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, Sign, id};
use wusel_ui::page::{Body, Entry, Item, Items, Page, Value};
use wusel_ui::render::Renderer;
use wusel_ui::ui::{Ui, What};

/// What the bar is about.
pub trait Timeline {
    /// Which keys and buttons count, the most important first.
    fn contexts(&self) -> &'static [Context];
    /// Whether there is something to see; its keys count without that, too.
    fn is_shown(&self) -> bool {
        true
    }
    /// The match stands still: the buttons stay.
    fn rests(&self) -> bool;
    /// Where it is and how long it is, in seconds.
    fn time(&self) -> (u64, u64);
    /// A line about it; empty: there are only buttons.
    fn status(&self) -> String;
    /// Others play it right now: nobody can go anywhere.
    fn is_live(&self) -> bool {
        false
    }
    /// Somebody else decides about the time: who, in words.
    fn bound(&self) -> Option<String> {
        None
    }
    /// What can be pressed, side by side.
    fn buttons(&self) -> Vec<Control>;
    /// And below that, for other things.
    fn more(&self) -> Vec<Control> {
        Vec::new()
    }
    /// And below each other, while a list is open; what it is for, and which of it counts now.
    fn list(&self) -> Vec<Control>;
    fn title(&self) -> String;
    fn is_chosen(&self, control: Control) -> bool;
    /// What is written on something, and beside it.
    fn label(&self, control: Control) -> String;
    fn note(&self, control: Control) -> String;
    /// A line below all.
    fn news(&self) -> String;
    /// Whether a replay is to be played on now with the chosen seats.
    fn press(&mut self, control: Control) -> bool;
    /// What a key or button of these [`Timeline::contexts`] stands for that somebody here pressed.
    fn of_action(&self, seat: usize, action: Action) -> Option<Control>;
    fn go_to(&mut self, second: u64);
    /// Somebody here takes the bar in hand, or leaves it.
    fn enter(&mut self, seat: usize);
    fn leave(&mut self);
    /// The first one here does (with the mouse or a finger).
    fn point(&mut self) {}
    /// Something is open that "back" closes, whoever has the bar in hand.
    fn is_open(&self) -> bool;
    /// It asks something that "confirm" answers.
    fn asks(&self) -> bool {
        false
    }
}

/// A replay, or a match that others play.
pub struct Watched<'a>(pub &'a mut Viewer);

impl Timeline for Watched<'_> {
    fn contexts(&self) -> &'static [Context] {
        &[Context::Past, Context::Replay]
    }

    fn rests(&self) -> bool {
        self.0.paused() || self.0.ended()
    }

    fn time(&self) -> (u64, u64) {
        self.0.time()
    }

    fn status(&self) -> String {
        self.0.status()
    }

    fn is_live(&self) -> bool {
        self.0.is_live()
    }

    fn bound(&self) -> Option<String> {
        (!self.0.may_steer()).then(|| tr!("show-only-host", name = self.0.host()))
    }

    fn buttons(&self) -> Vec<Control> {
        self.0.buttons()
    }

    fn list(&self) -> Vec<Control> {
        self.0.list()
    }

    fn title(&self) -> String {
        self.0.title()
    }

    fn is_chosen(&self, control: Control) -> bool {
        self.0.is_chosen(control)
    }

    fn label(&self, control: Control) -> String {
        self.0.label(control)
    }

    fn note(&self, control: Control) -> String {
        self.0.note(control)
    }

    fn news(&self) -> String {
        self.0.along.line().unwrap_or_default().to_owned()
    }

    fn press(&mut self, control: Control) -> bool {
        self.0.press(control)
    }

    fn of_action(&self, seat: usize, action: Action) -> Option<Control> {
        self.0.of_action(seat, action)
    }

    fn go_to(&mut self, second: u64) {
        self.0.go_to(second);
    }

    fn enter(&mut self, seat: usize) {
        self.0.along.at = seat;
        if self.0.is_shared() && !self.0.along.open {
            self.0.press(Control::People);
        }
    }

    fn leave(&mut self) {
        (self.0.along.at, self.0.along.open, self.0.seats) = (0, false, None);
    }

    fn point(&mut self) {
        self.0.along.at = 0;
    }

    fn is_open(&self) -> bool {
        self.asks() || self.0.along.open
    }

    fn asks(&self) -> bool {
        self.0.seats.is_some()
    }
}

const PAGE: Id = id("playback");
const TIME: Id = id("time");
/// Seconds a slider has to rest before the match jumps there.
const REST: f64 = 0.15;
/// Seconds the buttons stay when the pointer has left them.
const LINGER: f64 = 2.5;

pub struct Playback {
    ui: Ui,
    look: Look,
    input: Input,
    /// Tells which key it is; the pages' own would press things with it.
    keys: Devices,
    paint: Renderer,
    clock: f64,
    /// Where the bar is.
    panels: Vec<Rect>,
    pointer: (f32, f32),
    /// The mouse button went down there; it goes up there, too.
    pressed: bool,
    /// Fingers that began there.
    fingers: Vec<u64>,
    /// One of the people here steers it with keys or a controller.
    focus: Option<usize>,
    /// When somebody was there last: the buttons are only shown then, so that more of the land
    /// is seen.
    used: f64,
    /// Where the slider was pulled to, and when.
    goal: Option<(f32, f64)>,
    /// The page as it was made last.
    shown: Option<Shown>,
}

#[derive(PartialEq)]
struct Shown {
    status: String,
    at: u64,
    length: u64,
    /// The time can be changed; if not: why.
    steers: Result<(), String>,
    buttons: Vec<Row>,
    more: Vec<Row>,
    title: String,
    list: Vec<Row>,
    /// What somebody else has just done.
    news: String,
}

#[derive(PartialEq)]
struct Row {
    control: Control,
    name: String,
    note: String,
    chosen: bool,
}

fn id_of(c: Control) -> Id {
    match c {
        Control::Back => id("back-30"),
        Control::Slower => id("slower"),
        Control::Pause => id("pause"),
        Control::Faster => id("faster"),
        Control::Forward => id("forward-30"),
        Control::View(i) => id("view").at(i.into()),
        Control::PlayOn => id("play-on"),
        Control::Seat(p) => id("seat").at(p.into()),
        Control::Start => id("start"),
        Control::Cancel => id("cancel"),
        Control::People => id("people"),
        Control::With(who) => id("with").at(who.machine as usize * 16 + usize::from(who.local)),
        Control::Own => id("own"),
        Control::Steer => id("steer"),
        Control::Code => id("code"),
        Control::By(step, forth) => id(match (step, forth) {
            (Step::Tick, false) => "step-back",
            (Step::Tick, true) => "step-forward",
            (Step::Second, false) => "second-back",
            (Step::Second, true) => "second-forward",
            (Step::Ten, false) => "ten-back",
            (Step::Ten, true) => "ten-forward",
            (Step::Minute, false) => "minute-back",
            (Step::Minute, true) => "minute-forward",
        }),
        Control::Present => id("present"),
        Control::Ways => id("ways"),
        Control::Way(n) => id("way").at(n),
        Control::Open => id("open"),
        Control::Close => id("close"),
    }
}

fn sign_of(c: Control) -> Option<Sign> {
    match c {
        Control::With(_) => Some(Sign::Person),
        Control::Steer => Some(Sign::Lock),
        Control::By(Step::Tick, forth) => Some(if forth { Sign::Right } else { Sign::Left }),
        Control::Open => Some(Sign::Undo),
        _ => None,
    }
}

/// All there is to press.
fn all_of(v: &dyn Timeline) -> Vec<Control> {
    v.list().into_iter().chain(v.buttons()).chain(v.more()).collect()
}

impl Playback {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let size = screen((1280, 720));
        let look = Look::new(size.unit());
        let mut ui = Ui::new(look.skin.clone(), fonts(), size);
        ui.language = crate::tr::language();
        let bindings = super::controls::of_pages(&super::controls::Keys::new().changes);
        Self {
            ui,
            look,
            input: Input::new(Devices::simulated(), bindings, crate::touch::is_phone()),
            keys: Devices::simulated(),
            paint: Renderer::new(&gpu.device, format),
            clock: 0.0,
            panels: Vec::new(),
            pointer: (-1.0, -1.0),
            pressed: false,
            fingers: Vec::new(),
            focus: None,
            used: LINGER,
            goal: None,
            shown: None,
        }
    }

    fn is_over(&self, (x, y): (f32, f32)) -> bool {
        self.panels.iter().any(|p| x >= p.x && x < p.right() && y >= p.y && y < p.bottom())
    }

    /// The system's pointer is on the bar.
    pub fn has_pointer(&self) -> bool {
        self.pressed || self.is_over(self.pointer)
    }

    /// So far down it reaches, in pixels of the window.
    pub fn bottom(&self) -> f32 {
        self.panels.iter().map(Rect::bottom).fold(0.0, f32::max)
    }

    /// What the buttons of a controller mean before anything else, for one of the people here.
    pub fn contexts(&self, v: &dyn Timeline, seat: usize) -> &'static [Context] {
        if self.focus == Some(seat) { &[Context::Menu] } else { v.contexts() }
    }

    /// There is no match with such a bar any more.
    pub fn hide(&mut self) {
        (self.shown, self.focus, self.goal, self.pressed) = (None, None, None, false);
        self.panels.clear();
        self.fingers.clear();
    }

    /// Whether the event was for the bar alone. `typing`: letters go to somebody else now;
    /// `start`: becomes true if the match is to go on with the seats that were chosen.
    pub fn window_event(&mut self, v: &mut dyn Timeline, event: &WindowEvent, typing: bool, start: &mut bool) -> bool {
        let ours = match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = (position.x as f32, position.y as f32);
                self.pressed
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer = (-1.0, -1.0);
                false
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => {
                self.pressed = self.is_over(self.pointer);
                self.focus = None;
                v.point();
                self.pressed
            }
            WindowEvent::MouseInput { .. } => std::mem::take(&mut self.pressed),
            WindowEvent::MouseWheel { .. } if !self.is_over(self.pointer) => return false,
            WindowEvent::MouseWheel { .. } => true,
            WindowEvent::Touch(t) => {
                let at = (t.location.x as f32, t.location.y as f32);
                if t.phase == TouchPhase::Started && self.is_over(at) {
                    self.fingers.push(t.id);
                }
                let ours = self.fingers.contains(&t.id);
                if matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled) {
                    self.fingers.retain(|f| *f != t.id);
                }
                self.focus = None;
                v.point();
                if !ours {
                    return false;
                }
                true
            }
            WindowEvent::KeyboardInput { .. } if !typing => return self.key(v, event, start),
            // (which keys are held down has to be right afterwards)
            WindowEvent::KeyboardInput { .. } | WindowEvent::Focused(_) => {
                self.keys.window_event(event);
                self.keys.poll();
                false
            }
            _ => false,
        };
        if self.shown.is_some() {
            self.input.devices.window_event(event);
        }
        ours
    }

    /// A key: whether it was for the bar.
    fn key(&mut self, v: &mut dyn Timeline, event: &WindowEvent, start: &mut bool) -> bool {
        self.keys.window_event(event);
        let mut ours = false;
        for Event { kind, .. } in self.keys.poll() {
            let EventKind::Key { key, ch, down, repeat } = kind else { continue };
            let mods = Mods::ALL.into_iter().map(|(m, _)| m).filter(|m| self.keys.holds(*m)).fold(Mods::NONE, Mods::with);
            // (a replay has never asked which other keys are down)
            let find = |c: Context| {
                let mods = if c == Context::Past { mods } else { Mods::NONE };
                self.input.player(0).bindings.find(c, &key_inputs(key, ch), mods, &[])
            };
            let own = v.contexts().iter().find_map(|c| find(*c).first().map(|f| (*c, f.0, f.1)));
            // (a key held down goes on and on through the time, but does not switch things)
            let holds = own.is_some_and(|(_, _, usage)| usage == Use::Repeat);
            // (with the bar in hand the arrows and the like are for it; everything else goes on)
            let of_menu = find(Context::Menu).first().map(|f| (Context::Menu, f.0));
            let of_menu = of_menu.filter(|(_, a)| match a {
                Action::Back => self.focus.is_some() || v.is_open(),
                Action::Confirm => self.focus.is_some() || v.asks(),
                _ => self.focus.is_some(),
            });
            let Some((context, action)) = of_menu.or(own.map(|o| (o.0, o.1))) else { continue };
            ours = true;
            if self.focus.is_none() && context == Context::Menu {
                match action {
                    _ if !down || repeat => {}
                    Action::Back => self.close(v),
                    _ => *start |= v.press(Control::Start),
                }
                continue;
            }
            if down && !(repeat && context != Context::Menu && !holds) {
                let phase = if repeat { Phase::Repeat } else { Phase::Down };
                *start |= self.act(v, 0, &Act { context, action, phase, amount: 1.0 }, Hints::Keys);
            } else if !down && context == Context::Menu {
                self.act(v, 0, &Act { context, action, phase: Phase::Up, amount: 0.0 }, Hints::Keys);
            }
        }
        ours
    }

    /// What somebody does with a controller in the [`Self::contexts`]. The same answer as
    /// [`Self::frame`].
    pub fn pad(&mut self, v: &mut dyn Timeline, seat: usize, act: &Act) -> bool {
        self.act(v, seat, act, Hints::Pad(PadKind::default()))
    }

    fn act(&mut self, v: &mut dyn Timeline, seat: usize, act: &Act, hints: Hints) -> bool {
        self.used = self.clock;
        if act.context == Context::Menu {
            self.ui.take(0, &Out::Hints(hints));
            self.ui.take(0, &Out::Act(*act));
            return false;
        }
        if !matches!(act.phase, Phase::Down | Phase::Repeat) {
            return false;
        }
        if act.action == Action::ReplayBar && self.focus == Some(seat) {
            self.close(v);
            return false;
        }
        if act.action == Action::ReplayBar {
            self.focus = Some(seat);
            v.enter(seat);
            self.ui.join(0);
            self.ui.take(0, &Out::Hints(hints));
            let buttons = v.buttons();
            let first = v.list().first().or(buttons.iter().find(|c| **c == Control::Pause)).or(buttons.first()).copied();
            // (the page follows with the next frame)
            self.show(v);
            if let Some(c) = first {
                self.ui.focus(0, id_of(c), 0);
            }
            return false;
        }
        v.of_action(seat, act.action).is_some_and(|c| v.press(c))
    }

    /// For scripts: press what has this name (`way.1`: the number of one of many), shown or not.
    /// False: there is no such thing.
    pub fn press(&mut self, v: &mut dyn Timeline, name: &str) -> bool {
        let all = all_of(v);
        let wanted = match name.rsplit_once('.').and_then(|(name, n)| Some((name, n.parse().ok()?))) {
            Some((name, n)) => id(name).at(n),
            None => id(name),
        };
        let Some(c) = all.into_iter().find(|c| id_of(*c) == wanted) else { return false };
        v.press(c);
        self.used = self.clock;
        true
    }

    /// Back to the land.
    fn close(&mut self, v: &mut dyn Timeline) {
        self.focus = None;
        v.leave();
    }

    /// Before the frame of the match. Whether it is to go on with the chosen seats.
    pub fn frame(&mut self, v: &mut dyn Timeline, dt: f32, size: (u32, u32)) -> bool {
        self.clock += f64::from(dt);
        // (fingers have no key for it, and some games no button to pause either)
        if !v.is_shown() && !self.ui.screen().touch {
            self.hide();
            return false;
        }
        if screen(size) != self.ui.screen() {
            self.ui.set_screen(screen(size));
        }
        if self.look.is_old(self.ui.screen().unit()) {
            self.look = Look::new(self.ui.screen().unit());
            self.ui.wear(self.look.skin.clone());
        }
        let mut start = false;
        for e in self.ui.run(&mut self.input, self.clock) {
            match e.what {
                What::Press => {
                    if let Some(c) = all_of(v).into_iter().find(|c| id_of(*c) == e.id) {
                        start |= v.press(c);
                    }
                }
                What::Slide(to) if e.id == TIME => self.goal = Some((to, self.clock)),
                What::Back => self.close(v),
                _ => {}
            }
        }
        // (going there takes a moment: the match is computed from its last known state)
        if let Some((to, _)) = self.goal.filter(|(_, at)| self.clock - at > REST && !self.pressed) {
            self.goal = None;
            v.go_to(to as u64);
        }
        self.show(v);
        self.ui.take_sounds();
        self.panels = self.ui.panels();
        start
    }

    fn show(&mut self, v: &dyn Timeline) {
        let (at, length) = v.time();
        let at = self.goal.map_or(at, |(to, _)| to as u64);
        let list = v.list();
        let stays = v.rests() || !list.is_empty() || self.focus.is_some() || self.ui.screen().touch;
        if self.has_pointer() || stays {
            self.used = self.clock;
        }
        let open = self.clock - self.used < LINGER;
        let row = |c: Control| Row { control: c, name: v.label(c), note: v.note(c), chosen: v.is_chosen(c) };
        let now = Shown {
            status: v.status(),
            at,
            length,
            steers: v.bound().map_or(Ok(()), Err),
            buttons: v.buttons().into_iter().filter(|_| open).map(row).collect(),
            more: v.more().into_iter().filter(|_| open).map(row).collect(),
            title: if list.is_empty() { String::new() } else { v.title() },
            list: list.into_iter().map(row).collect(),
            news: v.news(),
        };
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let item = |r: &Row| Item { sign: sign_of(r.control), note: r.note.as_str().into(), ..Item::new(id_of(r.control), &r.name) };
        let value = match v.is_live() {
            true => Value::Head,
            false => Value::Slider { v: now.at as f32, from: 0.0, to: now.length.max(1) as f32, step: 1.0, unit: "".into() },
        };
        let time = Entry {
            id: TIME,
            name: now.status.as_str().into(),
            help: now.steers.as_ref().err().map_or("", |why| why).into(),
            value,
            changed: false,
            off: v.asks() || now.steers.is_err(),
        };
        let mut page = Page::new(PAGE, "land", &now.title);
        if !now.status.is_empty() {
            page = page.with("time", Body::Options([time].into()));
        }
        if !now.title.is_empty() {
            let chosen = now.list.iter().position(|r| r.chosen);
            page = page.with("seats", Body::Items(Items { chosen, ..Items::new("seats", now.list.iter().map(item).collect()) }));
        }
        if !now.buttons.is_empty() {
            page = page.with("play", Body::Items(Items::new("play", now.buttons.iter().map(item).collect())));
        }
        if !now.more.is_empty() {
            page = page.with("more", Body::Items(Items::new("more", now.more.iter().map(item).collect())));
        }
        if !now.news.is_empty() {
            page = page.with("news", Body::Story { title: "".into(), text: now.news.as_str().into(), pic: None });
        }
        self.shown = Some(now);
        if self.ui.page().is_none() { self.ui.open(page) } else { self.ui.set(PAGE, page) }
    }

    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32)) {
        if self.shown.is_none() {
            return;
        }
        let mut list = self.ui.paint(self.clock).list.clone();
        self.look.skin.alive(&mut list, self.clock, self.ui.calm);
        self.paint.take_from(&gpu.device, &gpu.queue, &mut self.ui);
        self.paint.prepare(&gpu.device, &gpu.queue, size, &list, self.ui.fonts());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("playback"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            });
            self.paint.draw(&mut pass);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

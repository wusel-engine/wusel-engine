// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of somebody who watches a replay or a running match, in all games: at the upper edge,
//! in the look of the menu. Mouse and fingers use it where it is; keys and controllers have their
//! own for the most of it ([`Context::Replay`]) and one to go there ([`Playback::has_focus`]).

use super::{Look, fonts, screen};
use crate::gpu::Gpu;
use crate::replay::{Control, Viewer};
use wgpu::TextureView;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use wusel_input::action::{Action, Context};
use wusel_input::device::{Event, EventKind};
use wusel_input::devices::Devices;
use wusel_input::hints::Hints;
use wusel_input::input::{Input, Out};
use wusel_input::key::Mods;
use wusel_input::kind::PadKind;
use wusel_input::mapper::{Act, Phase, key_inputs};
use wusel_match::setup::Keeper;
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, Sign, id};
use wusel_ui::page::{Body, Cell, Entry, Item, Items, Page, People, Person, Value};
use wusel_ui::render::Renderer;
use wusel_ui::ui::{Ui, What};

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
    /// Number and colour of a settlement.
    plate: Option<(u8, [u8; 4])>,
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
        Control::Take(_) => id("take"),
        Control::Keep(_, Keeper::Computer) => id("computer"),
        Control::Keep(_, Keeper::Open) => id("open"),
        Control::Keep(..) => id("nobody"),
        Control::Team(_) => id("team"),
        Control::Seats => id("all-seats"),
        Control::Start => id("start"),
        Control::Cancel => id("cancel"),
        Control::People => id("people"),
        Control::With(who) => id("with").at(who.machine as usize * 16 + usize::from(who.local)),
        Control::Own => id("own"),
        Control::Steer => id("steer"),
        Control::Code => id("code"),
    }
}

fn sign_of(c: Control) -> Option<Sign> {
    match c {
        Control::With(_) => Some(Sign::Person),
        Control::Steer => Some(Sign::Lock),
        Control::Take(_) => Some(Sign::Person),
        _ => None,
    }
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
    pub fn contexts(&self, v: &Viewer, seat: usize) -> &'static [Context] {
        // (while everybody chooses, there is nothing else to do)
        if self.focus == Some(seat) || v.choice().is_some() { &[Context::Menu] } else { &[Context::Replay] }
    }

    /// Whether the event was for the bar alone. `typing`: letters go to somebody else now.
    pub fn window_event(&mut self, v: &mut Viewer, event: &WindowEvent, typing: bool) -> bool {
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
                v.along.at = 0;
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
                v.along.at = 0;
                if !ours {
                    return false;
                }
                true
            }
            WindowEvent::KeyboardInput { .. } => return !typing && self.key(v, event),
            _ => false,
        };
        self.input.devices.window_event(event);
        ours
    }

    /// A key: whether it was for the bar.
    fn key(&mut self, v: &mut Viewer, event: &WindowEvent) -> bool {
        self.keys.window_event(event);
        let mut ours = false;
        for Event { kind, .. } in self.keys.poll() {
            let EventKind::Key { key, ch, down, repeat } = kind else { continue };
            let find = |c: Context| self.input.player(0).bindings.find(c, &key_inputs(key, ch), Mods::NONE, &[]);
            let of_replay = find(Context::Replay).first().map(|f| (Context::Replay, f.0));
            // (with the bar in hand the arrows and the like are for it; everything else goes on)
            let of_menu = find(Context::Menu).first().map(|f| (Context::Menu, f.0));
            let holds = self.focus.is_some() || v.choice().is_some();
            let of_menu = of_menu.filter(|(_, a)| holds || *a == Action::Back && v.along.open);
            let Some((context, action)) = of_menu.or(of_replay) else { continue };
            ours = true;
            if !holds && context == Context::Menu {
                if down && !repeat {
                    self.close(v);
                }
                continue;
            }
            if down && !(repeat && context == Context::Replay) {
                let phase = if repeat { Phase::Repeat } else { Phase::Down };
                self.act(v, 0, &Act { context, action, phase, amount: 1.0 }, Hints::Keys);
            } else if !down && context == Context::Menu {
                self.act(v, 0, &Act { context, action, phase: Phase::Up, amount: 0.0 }, Hints::Keys);
            }
        }
        ours
    }

    /// What somebody does with a controller in the [`Self::contexts`].
    pub fn pad(&mut self, v: &mut Viewer, seat: usize, act: &Act) {
        self.act(v, seat, act, Hints::Pad(PadKind::default()));
    }

    fn act(&mut self, v: &mut Viewer, seat: usize, act: &Act, hints: Hints) {
        self.used = self.clock;
        if act.context == Context::Menu {
            // (several people here choose one after the other: whoever does something has the bar)
            if self.focus != Some(seat) && act.phase == Phase::Down {
                return self.hold(v, seat, hints);
            }
            self.ui.take(0, &Out::Hints(hints));
            self.ui.take(0, &Out::Act(*act));
            return;
        }
        if act.phase != Phase::Down {
            return;
        }
        match act.action {
            Action::ReplayBar if self.focus == Some(seat) => self.close(v),
            Action::ReplayBar => {
                if v.is_shared() && !v.along.open {
                    v.press(Control::People);
                }
                self.hold(v, seat, hints);
            }
            action => {
                if let Some(c) = v.of_action(seat, action) {
                    v.press(c);
                }
            }
        }
    }

    /// One of the people here has the bar in hand now.
    fn hold(&mut self, v: &mut Viewer, seat: usize, hints: Hints) {
        self.focus = Some(seat);
        v.along.at = seat;
        self.ui.join(0);
        self.ui.take(0, &Out::Hints(hints));
        let first = v.list().first().or(v.buttons().first()).copied();
        // (the page follows with the next frame)
        self.show(v);
        if let Some(c) = first {
            self.ui.focus(0, id_of(c), 0);
        }
    }

    /// For scripts: press what has this name, shown or not. `n`: of several with the same one.
    /// False: there is no such thing.
    pub fn press(&mut self, v: &mut Viewer, name: &str, n: Option<usize>) -> bool {
        let all = v.list().into_iter().chain(v.buttons());
        let wanted = n.map_or(id(name), |n| id(name).at(n));
        let Some(c) = all.into_iter().find(|c| id_of(*c) == wanted) else { return false };
        v.press(c);
        self.used = self.clock;
        true
    }

    /// One step back: at last to the land.
    fn close(&mut self, v: &mut Viewer) {
        if !v.step_back() {
            (self.focus, v.along.at, v.along.open) = (None, 0, false);
        }
    }

    /// Before the frame of the match.
    pub fn frame(&mut self, v: &mut Viewer, dt: f32, size: (u32, u32)) {
        self.clock += f64::from(dt);
        if screen(size) != self.ui.screen() {
            self.ui.set_screen(screen(size));
        }
        if self.look.is_old(self.ui.screen().unit()) {
            self.look = Look::new(self.ui.screen().unit());
            self.ui.wear(self.look.skin.clone());
        }
        for e in self.ui.run(&mut self.input, self.clock) {
            match e.what {
                What::Press => {
                    let all = v.list().into_iter().chain(v.buttons());
                    if let Some(c) = all.into_iter().find(|c| id_of(*c) == e.id) {
                        v.press(c);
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
    }

    fn show(&mut self, v: &Viewer) {
        let (at, length) = v.time();
        let at = self.goal.map_or(at, |(to, _)| to as u64);
        let list = v.list();
        let stays = v.paused() || v.ended() || !list.is_empty() || self.focus.is_some() || self.ui.screen().touch;
        if self.has_pointer() || stays {
            self.used = self.clock;
        }
        let open = self.clock - self.used < LINGER;
        let row = |c: Control| Row { control: c, name: v.label(c), note: v.note(c), chosen: v.is_chosen(c), plate: v.plate(c) };
        let now = Shown {
            status: v.status(),
            at,
            length,
            steers: v.may_steer().then_some(()).ok_or_else(|| tr!("show-only-host", name = v.host())),
            buttons: v.buttons().into_iter().filter(|_| open).map(row).collect(),
            title: if list.is_empty() { String::new() } else { v.title() },
            list: list.into_iter().map(row).collect(),
            news: v.along.line().unwrap_or_default().to_owned(),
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
            off: v.choice().is_some() || now.steers.is_err(),
            leads: false,
        };
        let mut page = Page::new(PAGE, "land", &now.title).with("time", Body::Options([time].into()));
        if !now.title.is_empty() {
            let settlement = |r: &Row| {
                let (number, color) = r.plate?;
                let cells = vec![Cell::Place { number: number.into(), color }, Cell::Name(r.name.as_str().into()), Cell::Note(r.note.as_str().into())];
                Some(Person { id: id_of(r.control), seat: r.chosen.then_some(0), who: Default::default(), cells })
            };
            let settlements: Option<Vec<Person>> = now.list.iter().map(settlement).collect();
            let chosen = now.list.iter().position(|r| r.chosen);
            page = page.with("seats", match settlements {
                Some(rows) => Body::People(People { id: id("seats"), columns: Vec::new(), rows }),
                None => Body::Items(Items { chosen, ..Items::new("seats", now.list.iter().map(item).collect()) }),
            });
        }
        if !now.buttons.is_empty() {
            page = page.with("play", Body::Items(Items::new("play", now.buttons.iter().map(item).collect())));
        }
        if !now.news.is_empty() {
            page = page.with("news", Body::Story { title: "".into(), text: now.news.as_str().into(), pic: None });
        }
        self.shown = Some(now);
        if self.ui.page().is_none() { self.ui.open(page) } else { self.ui.set(PAGE, page) }
    }

    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32)) {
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

// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of somebody who watches a replay or a running match, in all games: at the upper edge,
//! in the look of the game below. Mouse and fingers use it where it is; keys and controllers have their
//! own for the most of it ([`Context::Replay`]) and one to go there. It goes away when nobody
//! needs it, and is back when the pointer comes to its edge, a key of it is pressed or something
//! has happened.

use super::{Look, Under, fonts, screen};
use crate::gpu::Gpu;
use crate::moments::Moment;
use crate::replay::{Control, Viewer, clock};
use std::sync::Arc;
use wgpu::TextureView;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use wusel_input::action::{Action, Context};
use wusel_input::bindings::Slot;
use wusel_input::device::{Event, EventKind};
use wusel_input::devices::Devices;
use wusel_input::hints::Hints;
use wusel_input::input::{Input, Out};
use wusel_input::key::Mods;
use wusel_input::kind::PadKind;
use wusel_input::mapper::{Act, Phase, key_inputs};
use wusel_match::GameId;
use wusel_match::setup::Keeper;
use wusel_ui::geom::Rect;
use wusel_ui::node::{Id, Sign, id};
use wusel_ui::page::{Body, Cell, Entry, Item, Items, Page, People, Person, Value};
use wusel_ui::render::Renderer;
use wusel_ui::ui::{Ui, What};

const PAGE: Id = id("playback");
const TIME: Id = id("time");
/// What is left of it for fingers.
const HANDLE: Id = id("bar");
/// Seconds a slider has to rest before the match jumps there.
const REST: f64 = 0.15;
/// Seconds the bar stays when nobody needs it any more.
const LINGER: f64 = 4.0;
/// So near to the upper edge, in units, the pointer calls it.
const EDGE: f32 = 70.0;

pub struct Playback {
    ui: Ui,
    look: Look,
    /// Whose look that is: the game of the player whose land is shown.
    game: Option<GameId>,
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
    /// When somebody was there last: it is only shown then, so that more of the land is seen.
    used: f64,
    /// The size of the window.
    size: (u32, u32),
    /// Where the slider was pulled to, and when.
    goal: Option<(f32, f64)>,
    /// The page as it was made last.
    shown: Option<Shown>,
}

#[derive(PartialEq)]
struct Shown {
    open: bool,
    /// The people may have it with their fingers.
    touch: bool,
    pace: String,
    at: u64,
    length: u64,
    /// The time can be changed; if not: why.
    steers: Result<(), String>,
    buttons: Vec<Row>,
    marks: Arc<[Moment]>,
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
    /// What it does, and its key.
    help: String,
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
        Control::Look(p) => id("look").at(p.into()),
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
        Control::Statistics => id("statistics"),
    }
}

fn sign_of(c: Control, stands: bool) -> Option<Sign> {
    Some(match c {
        Control::With(_) | Control::Take(_) | Control::People => Sign::Person,
        Control::Steer => Sign::Lock,
        Control::Back => Sign::Before,
        Control::Slower => Sign::Slower,
        Control::Pause if stands => Sign::Play,
        Control::Pause => Sign::Pause,
        Control::Faster => Sign::Faster,
        Control::Forward => Sign::After,
        Control::View(_) => Sign::Eye,
        Control::Look(0) => Sign::Globe,
        Control::PlayOn => Sign::Flag,
        Control::Statistics => Sign::Curves,
        _ => return None,
    })
}

/// The key somebody can press instead.
fn action_of(c: Control) -> Option<Action> {
    Some(match c {
        Control::Back => Action::JumpBack,
        Control::Slower => Action::Slower,
        Control::Pause => Action::Pause,
        Control::Faster => Action::Faster,
        Control::Forward => Action::JumpForward,
        Control::View(_) => Action::OtherView,
        Control::People => Action::ReplayBar,
        _ => return None,
    })
}

impl Playback {
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let size = screen((1280, 720));
        let look = Look::new(size.unit(), Under::default());
        let mut ui = Ui::new(look.skin.clone(), fonts(), size);
        ui.language = crate::tr::language();
        let bindings = super::controls::of_pages(&super::controls::Keys::new().changes);
        Self {
            ui,
            look,
            game: None,
            input: Input::new(Devices::simulated(), bindings, crate::touch::is_phone()),
            keys: Devices::simulated(),
            paint: Renderer::new(&gpu.device, format),
            clock: 0.0,
            panels: Vec::new(),
            pointer: (-1.0, -1.0),
            pressed: false,
            fingers: Vec::new(),
            focus: None,
            used: 0.0,
            size: (1280, 720),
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

    /// The pointer is where the bar would be.
    fn is_near(&self) -> bool {
        let (x, y) = self.pointer;
        let (wide, unit) = (self.size.0 as f32, self.ui.screen().unit());
        // (the corners have buttons of the games, and their small maps)
        (0.0..EDGE * unit).contains(&y) && (x - wide / 2.0).abs() < (wide * 0.3).min(620.0 * unit)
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
        self.size = size;
        if screen(size) != self.ui.screen() {
            self.ui.set_screen(screen(size));
        }
        // (the whole map keeps that of the last one)
        let game = if v.view() == 0 { self.game } else { None }.unwrap_or_else(|| v.game().game_of(v.view().max(1)));
        let unit = self.ui.screen().unit();
        if self.game != Some(game) || self.look.next(unit, Under::default()).is_some() {
            (self.game, self.look) = (Some(game), Look::over(game, unit));
            self.ui.wear(self.look.skin.clone());
        }
        for e in self.ui.run(&mut self.input, self.clock) {
            match e.what {
                What::Press if e.id == HANDLE => self.used = self.clock,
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

    /// What a button does, with the key that does the same.
    fn help(&self, c: Control, name: &str) -> String {
        let player = self.input.player(0);
        let chords = action_of(c).map_or(&[][..], |a| player.bindings.chords(Context::Replay, a));
        match chords.iter().find(|c| Slot::of(c) == Slot::KeysAndMouse) {
            Some(key) => format!("{name} ({})", key.label(self.keys.labels(), PadKind::default())),
            None => name.to_owned(),
        }
    }

    fn show(&mut self, v: &Viewer) {
        let (at, length) = v.time();
        let at = self.goal.map_or(at, |(to, _)| to as u64);
        let (list, news) = (v.list(), v.along.line().unwrap_or_default().to_owned());
        let touch = self.ui.screen().touch;
        let stays = v.paused() || v.ended() || !list.is_empty() || !news.is_empty() || self.focus.is_some() || self.goal.is_some();
        if self.has_pointer() || !self.fingers.is_empty() || self.is_near() || stays {
            self.used = self.clock;
        }
        let open = self.clock - self.used < LINGER;
        let row = |c: Control| {
            let name = v.label(c);
            Row { control: c, help: self.help(c, &name), name, note: v.note(c), chosen: v.is_chosen(c), plate: v.plate(c) }
        };
        let now = Shown {
            open,
            touch,
            pace: v.pace(),
            // (the numbers do not change where nobody sees them)
            at: if open || touch { at } else { 0 },
            length: if open { length } else { 0 },
            steers: v.may_steer().then_some(()).ok_or_else(|| tr!("show-only-host", name = v.host())),
            buttons: v.buttons().into_iter().filter(|_| open).map(row).collect(),
            marks: v.moments.list().clone(),
            title: if list.is_empty() { String::new() } else { v.title() },
            list: list.into_iter().map(row).collect(),
            news,
        };
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let page = page_of(v, &now);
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

fn item(r: &Row, stands: bool) -> Item {
    let badge = if let Control::People = r.control { r.note.as_str() } else { "" };
    let note = if badge.is_empty() { r.note.as_str() } else { "" };
    let (sign, help) = (sign_of(r.control, stands), r.help.as_str().into());
    Item { sign, help, note: note.into(), badge: badge.into(), ..Item::new(id_of(r.control), &r.name) }
}

/// A settlement: its number and colour, whose it is, and what else there is to say.
fn person(r: &Row) -> Person {
    let first = match (r.plate, sign_of(r.control, false)) {
        (Some((number, color)), _) => Cell::Place { number: number.into(), color },
        (None, Some(sign)) => Cell::Sign(sign),
        (None, None) => Cell::Empty,
    };
    let cells = vec![first, Cell::Name(r.name.as_str().into()), Cell::Note(r.note.as_str().into())];
    Person { id: id_of(r.control), seat: r.chosen.then_some(0), who: Default::default(), cells }
}

fn page_of(v: &Viewer, now: &Shown) -> Page {
    let mut page = Page::new(PAGE, "land", &now.title);
    if !now.open {
        if now.touch {
            let handle = Item { sign: Some(Sign::Down), help: tr!("replay-bar").as_str().into(), ..Item::new(HANDLE, &clock(now.at)) };
            page = page.with("fold", Body::Items(Items::new("fold", vec![handle])));
        }
        return page;
    }
    let (stands, chooses) = (v.paused() || v.ended(), v.choice().is_some());
    let people = |id_: &str, rows: Vec<Person>| Body::People(People { id: id(id_), columns: Vec::new(), rows });
    let items = |name: &str, all: Vec<&Row>| Body::Items(Items::new(name, all.into_iter().map(|r| item(r, stands)).collect()));
    let (whose, buttons): (Vec<&Row>, Vec<&Row>) = now.buttons.iter().partition(|r| matches!(r.control, Control::Look(_)));
    let (more, play): (Vec<&Row>, Vec<&Row>) = buttons.into_iter().partition(|r| matches!(r.control, Control::PlayOn | Control::People));
    for (slot, all) in [("play", play), ("more", more)] {
        if !all.is_empty() {
            page = page.with(slot, items(slot, all));
        }
    }
    if !whose.is_empty() {
        page = page.with("whose", people("whose", whose.into_iter().map(person).collect()));
    }
    let rest = if v.is_live() { now.pace.clone() } else { format!("{} · {}", clock(now.length), now.pace) };
    page = page.with("state", Body::Story { title: clock(now.at).as_str().into(), text: rest.as_str().into(), pic: None });
    if !v.is_live() {
        let time = Entry {
            id: TIME,
            name: v.map.as_str().into(),
            help: now.steers.as_ref().err().unwrap_or(&v.map).as_str().into(),
            value: Value::Slider { v: now.at as f32, from: 0.0, to: now.length.max(1) as f32, step: 1.0, unit: "".into() },
            changed: false,
            off: chooses || now.steers.is_err(),
            leads: false,
            mark: None,
        };
        let from = v.begins_at();
        let mark = |m: &Moment| Some((u64::from(m.second).checked_sub(from)? as f32, v.color(m.player)));
        page.marks.push((TIME, now.marks.iter().filter_map(mark).collect()));
        page = page.with("time", Body::Options([time].into()));
    }
    if !now.title.is_empty() {
        let settlements = now.list.iter().all(|r| r.plate.is_some());
        let chosen = now.list.iter().position(|r| r.chosen);
        page = page.with("seats", match settlements {
            true => people("seats", now.list.iter().map(person).collect()),
            false => Body::Items(Items { chosen, ..Items::new("seats", now.list.iter().map(|r| Item { help: "".into(), ..item(r, stands) }).collect()) }),
        });
    }
    if !now.news.is_empty() {
        page = page.with("news", Body::Story { title: "".into(), text: now.news.as_str().into(), pic: None });
    }
    page
}

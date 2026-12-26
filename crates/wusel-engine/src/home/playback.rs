// SPDX-License-Identifier: GPL-3.0-or-later

//! The bar of somebody who watches a replay or a running match, or who goes back in a match of
//! their own ([`crate::rewind`]), in all games: at the upper edge, in the look of the game below.
//! Mouse and fingers use it where it is; keys and controllers have their own for the most of it
//! ([`Timeline::contexts`]) and one to go there ([`Action::ReplayBar`]). It goes away when nobody
//! needs it, and is back when the pointer comes to its edge, a key of it is pressed or something
//! has happened.

use super::pictures::Pictures;
use super::{Look, Under, fonts, screen};
use crate::gpu::Gpu;
use crate::lab::{self, Sheet};
use crate::moments::Moment;
use crate::replay::{Control, Step, Viewer, clock};
use std::collections::HashMap;
use std::rc::Rc;
use wgpu::TextureView;
use winit::event::{ElementState, TouchPhase, WindowEvent};
use wusel_input::action::{Action, Context, Use};
use wusel_input::bindings::Slot;
use wusel_input::device::{Event, EventKind};
use wusel_input::devices::Devices;
use wusel_input::hints::Hints;
use wusel_input::input::{Input, Out};
use wusel_input::key::Mods;
use wusel_input::kind::PadKind;
use wusel_input::mapper::{Act, Phase, key_inputs};
use wusel_match::GameId;
use wusel_match::setup::{Keeper, Tribe};
use wusel_portraits::Thing;
use wusel_ui::draw::Pic;
use wusel_ui::geom::Rect;
use wusel_ui::node::{self, Align, Id, Len, Sign, id};
use wusel_ui::page::{Body, Cell, Entry, Item, Items, Page, Part, People, Person, Value};
use wusel_ui::render::Renderer;
use wusel_ui::screen::Room;
use wusel_ui::ui::{Ui, What};

/// What the bar is about.
pub trait Timeline {
    /// Which keys and buttons count, the most important first.
    fn contexts(&self) -> &'static [Context];
    /// The game whose land is shown; the bar looked like that of `before`.
    fn game(&self, before: Option<GameId>) -> GameId;
    /// The bar is wanted; its keys count without that, too. If not, there may be a small handle
    /// that opens it.
    fn is_open(&self) -> bool {
        true
    }
    fn open(&mut self) {}
    fn has_handle(&self) -> bool {
        false
    }
    /// It does not go away by itself now.
    fn stays(&self) -> bool;
    /// The match stands still.
    fn stands(&self) -> bool;
    /// Where it is and how long it is, in seconds.
    fn time(&self) -> (u64, u64);
    /// The same in words, for somebody who goes to `at`; and what else there is to say about it.
    fn passed(&self, at: u64) -> String {
        clock(at)
    }
    fn rest(&self) -> String;
    /// Others play it right now: nobody can go anywhere.
    fn is_live(&self) -> bool {
        false
    }
    /// Somebody else decides about the time: who, in words.
    fn bound(&self) -> Option<String> {
        None
    }
    /// What the line of time is for, and moments worth a look: how many seconds after the beginning,
    /// and whose colour they have.
    fn about(&self) -> String;
    fn marks(&self) -> Vec<(f32, [u8; 4])> {
        Vec::new()
    }
    /// What can be pressed, side by side.
    fn buttons(&self) -> Vec<Control>;
    /// And below each other, while a list is open; what it is for, and which of it counts now.
    fn list(&self) -> Vec<Control>;
    fn title(&self) -> String;
    fn is_chosen(&self, control: Control) -> bool;
    /// What is written on something, and beside it; whose number and colour it has.
    fn label(&self, control: Control) -> String;
    fn note(&self, control: Control) -> String;
    fn plate(&self, _: Control) -> Option<(u8, [u8; 4])> {
        None
    }
    /// A line below all.
    fn news(&self) -> String;
    fn press(&mut self, control: Control);
    /// What a key or button of these [`Timeline::contexts`] stands for that somebody here pressed.
    fn of_action(&self, seat: usize, action: Action) -> Option<Control>;
    fn go_to(&mut self, second: u64);
    /// Somebody here has the bar in hand now (0: with the mouse or a finger, too).
    fn hand(&mut self, _seat: usize) {}
    /// ... because they pressed the key for it.
    fn enter(&mut self) {}
    /// One step back in what is open. False: there is none, only the way to the land ([`Self::leave`]).
    fn step_back(&mut self) -> bool;
    fn leave(&mut self);
    /// Something is open that "back" closes, whoever has the bar in hand.
    fn holds(&self) -> bool;
    /// Everybody chooses something: there is nothing else to do.
    fn asks(&self) -> bool {
        false
    }
    /// A panel beside the bar ([`crate::lab`]), and what somebody does with it.
    fn sheet(&self) -> Option<Sheet> {
        None
    }
    fn on_sheet(&mut self, _id: Id, _what: &What) {}
    /// Before every frame.
    fn tend(&mut self) {}
    /// The next click on the land is for the panel; the place as orders have it. Or: not any more.
    fn is_armed(&self) -> bool {
        false
    }
    fn put(&mut self, _at: [u16; 2]) {}
    fn put_away(&mut self) {}
}

/// A replay, or a match that others play.
pub struct Watched<'a>(pub &'a mut Viewer);

impl Timeline for Watched<'_> {
    fn contexts(&self) -> &'static [Context] {
        &[Context::Past, Context::Replay]
    }

    fn game(&self, before: Option<GameId>) -> GameId {
        // (the whole map keeps that of the last one)
        let view = self.0.view();
        before.filter(|_| view == 0).unwrap_or_else(|| self.0.game().game_of(view.max(1)))
    }

    fn stays(&self) -> bool {
        self.0.paused() || self.0.ended()
    }

    fn stands(&self) -> bool {
        self.0.paused() || self.0.ended()
    }

    fn time(&self) -> (u64, u64) {
        self.0.time()
    }

    fn rest(&self) -> String {
        let pace = self.0.pace();
        if self.0.is_live() { pace } else { format!("{} · {pace}", clock(self.0.time().1)) }
    }

    fn is_live(&self) -> bool {
        self.0.is_live()
    }

    fn bound(&self) -> Option<String> {
        (!self.0.may_steer()).then(|| tr!("show-only-host", name = self.0.host()))
    }

    fn about(&self) -> String {
        self.0.map.clone()
    }

    fn marks(&self) -> Vec<(f32, [u8; 4])> {
        let from = self.0.begins_at();
        let mark = |m: &Moment| Some((u64::from(m.second).checked_sub(from)? as f32, self.0.color(m.player)));
        self.0.moments.list().iter().filter_map(mark).collect()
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

    fn plate(&self, control: Control) -> Option<(u8, [u8; 4])> {
        self.0.plate(control)
    }

    fn news(&self) -> String {
        self.0.along.line().unwrap_or_default().to_owned()
    }

    fn press(&mut self, control: Control) {
        self.0.press(control);
    }

    fn of_action(&self, seat: usize, action: Action) -> Option<Control> {
        self.0.of_action(seat, action)
    }

    fn go_to(&mut self, second: u64) {
        self.0.go_to(second);
    }

    fn hand(&mut self, seat: usize) {
        self.0.along.at = seat;
    }

    fn enter(&mut self) {
        if self.0.is_shared() && !self.0.along.open {
            self.0.press(Control::People);
        }
    }

    fn step_back(&mut self) -> bool {
        self.0.step_back()
    }

    fn leave(&mut self) {
        (self.0.along.at, self.0.along.open) = (0, false);
    }

    fn holds(&self) -> bool {
        self.asks() || self.0.along.open
    }

    fn asks(&self) -> bool {
        self.0.choice().is_some()
    }
}

const PAGE: Id = id("playback");
const TIME: Id = id("time");
/// What is left of it for fingers, or stands there before somebody opens it.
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
    /// Of the things in the panel: what the pictures show, and who makes them.
    things: HashMap<Pic, (Tribe, Thing)>,
    pictures: Option<Pictures>,
    /// Somebody wants to put something on the land with a key or a controller, where they point.
    puts: Vec<usize>,
}

#[derive(PartialEq)]
struct Shown {
    open: bool,
    /// There is a handle for it otherwise.
    handle: bool,
    live: bool,
    stands: bool,
    /// Everybody chooses.
    asks: bool,
    passed: String,
    rest: String,
    about: String,
    at: u64,
    length: u64,
    /// The time can be changed; if not: why.
    steers: Result<(), String>,
    buttons: Vec<Row>,
    marks: Vec<(f32, [u8; 4])>,
    title: String,
    list: Vec<Row>,
    /// What somebody else has just done.
    news: String,
    sheet: Option<Sheet>,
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
        Control::Lab => id("lab"),
        Control::Close => id("close"),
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
        Control::By(Step::Tick, false) => Sign::Left,
        Control::By(Step::Tick, true) => Sign::Right,
        Control::Ways => Sign::Layers,
        Control::Lab => Sign::Gear,
        Control::Close => Sign::Up,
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
        Control::By(step, forth) => match (step, forth) {
            (Step::Tick, false) => Action::StepBack,
            (Step::Tick, true) => Action::StepForward,
            (Step::Second, false) => Action::SecondBack,
            (Step::Second, true) => Action::SecondForward,
            (Step::Ten, false) => Action::TenBack,
            (Step::Ten, true) => Action::TenForward,
            (Step::Minute, false) => Action::MinuteBack,
            (Step::Minute, true) => Action::MinuteForward,
        },
        Control::Present => Action::Present,
        Control::Lab => Action::TryThings,
        _ => return None,
    })
}

/// All there is to press.
fn all_of(v: &dyn Timeline) -> Vec<Control> {
    v.list().into_iter().chain(v.buttons()).collect()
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
            things: HashMap::new(),
            pictures: None,
            puts: Vec::new(),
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

    /// For fingers it is always there, open or as a handle, and has the time on it: no other clock has
    /// to tell it. (With a mouse it comes and goes.)
    pub fn tells_time(&self) -> bool {
        self.ui.screen().touch && self.shown.is_some()
    }

    /// What the buttons of a controller mean before anything else, for one of the people here.
    pub fn contexts(&self, v: &dyn Timeline, seat: usize) -> &'static [Context] {
        // (while everybody chooses, there is nothing else to do)
        if self.focus == Some(seat) || v.asks() {
            &[Context::Menu]
        } else if v.is_armed() {
            &[Context::Lab, Context::Past]
        } else {
            v.contexts()
        }
    }

    /// There is nothing of it on the screen.
    fn hide(&mut self) {
        (self.shown, self.focus, self.goal, self.pressed) = (None, None, None, false);
        self.panels.clear();
        self.fingers.clear();
    }

    /// Whether the event was for the bar alone. `typing`: letters go to somebody else now.
    pub fn window_event(&mut self, v: &mut dyn Timeline, event: &WindowEvent, typing: bool) -> bool {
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
                v.hand(0);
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
                v.hand(0);
                if !ours {
                    return false;
                }
                true
            }
            WindowEvent::KeyboardInput { .. } if !typing => return self.key(v, event),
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
    fn key(&mut self, v: &mut dyn Timeline, event: &WindowEvent) -> bool {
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
            let armed: &[Context] = if v.is_armed() { &[Context::Lab] } else { &[] };
            let own = armed.iter().chain(v.contexts()).find_map(|c| find(*c).first().map(|f| (*c, f.0, f.1)));
            // (a key held down goes on and on through the time, but does not switch things)
            let repeats = own.is_some_and(|(_, _, usage)| usage == Use::Repeat);
            // (with the bar in hand the arrows and the like are for it; everything else goes on)
            let of_menu = find(Context::Menu).first().map(|f| (Context::Menu, f.0));
            let holds = self.focus.is_some() || v.asks();
            let of_menu = of_menu.filter(|(_, a)| holds || *a == Action::Back && v.holds());
            let Some((context, action)) = of_menu.or(own.map(|o| (o.0, o.1))) else { continue };
            ours = true;
            if !holds && context == Context::Menu {
                if down && !repeat {
                    self.close(v);
                }
                continue;
            }
            if down && !(repeat && context != Context::Menu && !repeats) {
                let phase = if repeat { Phase::Repeat } else { Phase::Down };
                self.act(v, 0, &Act { context, action, phase, amount: 1.0 }, Hints::Keys);
            } else if !down && context == Context::Menu {
                self.act(v, 0, &Act { context, action, phase: Phase::Up, amount: 0.0 }, Hints::Keys);
            }
        }
        ours
    }

    /// What somebody does with a controller in the [`Self::contexts`].
    pub fn pad(&mut self, v: &mut dyn Timeline, seat: usize, act: &Act) {
        self.act(v, seat, act, Hints::Pad(PadKind::default()));
    }

    fn act(&mut self, v: &mut dyn Timeline, seat: usize, act: &Act, hints: Hints) {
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
        if !matches!(act.phase, Phase::Down | Phase::Repeat) {
            return;
        }
        match act.action {
            Action::PutHere => self.puts.push(seat),
            Action::PutAway => v.put_away(),
            Action::ReplayBar if self.focus == Some(seat) => self.close(v),
            Action::ReplayBar => {
                v.enter();
                self.hold(v, seat, hints);
            }
            action => {
                if let Some(c) = v.of_action(seat, action) {
                    v.press(c);
                }
            }
        }
    }

    /// Who has pressed a key to put something where they point, since this was asked last.
    pub fn take_puts(&mut self) -> Vec<usize> {
        std::mem::take(&mut self.puts)
    }

    /// One of the people here has the bar in hand now.
    fn hold(&mut self, v: &mut dyn Timeline, seat: usize, hints: Hints) {
        self.focus = Some(seat);
        v.hand(seat);
        self.ui.join(0);
        self.ui.take(0, &Out::Hints(hints));
        let buttons = v.buttons();
        let first = v.list().first().or(buttons.iter().find(|c| **c == Control::Pause)).or(buttons.first()).copied();
        // (the page follows with the next frame)
        self.show(v);
        if let Some(c) = first {
            self.ui.focus(0, id_of(c), 0);
        }
    }

    /// For scripts: press what has this name, shown or not. `n`: of several with the same one.
    /// False: there is no such thing.
    pub fn press(&mut self, v: &mut dyn Timeline, name: &str, n: Option<usize>) -> bool {
        let wanted = n.map_or(id(name), |n| id(name).at(n));
        self.used = self.clock;
        if wanted == HANDLE {
            v.open();
            return true;
        }
        if let Some(c) = all_of(v).into_iter().find(|c| id_of(*c) == wanted) {
            v.press(c);
            return true;
        }
        v.on_sheet(wanted, &What::Press);
        name.starts_with("lab-")
    }

    /// One step back: at last to the land.
    fn close(&mut self, v: &mut dyn Timeline) {
        if !v.step_back() {
            self.focus = None;
            v.leave();
        }
    }

    /// Before the frame of the match.
    pub fn frame(&mut self, v: &mut dyn Timeline, dt: f32, size: (u32, u32)) {
        self.clock += f64::from(dt);
        self.size = size;
        // (fingers have no key for it, and some games no button to pause either)
        if !v.is_open() && !v.has_handle() && !self.ui.screen().touch {
            return self.hide();
        }
        if screen(size) != self.ui.screen() {
            self.ui.set_screen(screen(size));
        }
        v.tend();
        let game = v.game(self.game);
        let unit = self.ui.screen().unit();
        if self.game != Some(game) || self.look.next(unit, Under::default()).is_some() {
            (self.game, self.look) = (Some(game), Look::over(game, unit));
            self.ui.wear(self.look.skin.clone());
        }
        for e in self.ui.run(&mut self.input, self.clock) {
            match e.what {
                What::Press if e.id == HANDLE => {
                    v.open();
                    self.used = self.clock;
                }
                What::Slide(to) if e.id == TIME => self.goal = Some((to, self.clock)),
                What::Back => self.close(v),
                what => match all_of(v).into_iter().find(|c| id_of(*c) == e.id) {
                    Some(c) if what == What::Press => v.press(c),
                    Some(_) => {}
                    None => v.on_sheet(e.id, &what),
                },
            }
        }
        // (going there takes a moment: the match is computed from its last known state)
        if let Some((to, _)) = self.goal.filter(|(_, at)| self.clock - at > REST && !self.pressed) {
            self.goal = None;
            v.go_to(to as u64);
        }
        self.show(v);
        self.ui.take_sounds();
        for pic in self.ui.take_wanted() {
            if let Some((tribe, thing)) = self.things.get(&pic) {
                self.pictures.get_or_insert_default().want_thing(pic, *tribe, thing.clone());
            }
        }
        self.panels = self.ui.panels();
    }

    /// What a button does, with the key that does the same.
    fn help(&self, v: &dyn Timeline, c: Control, name: &str) -> String {
        let bindings = &self.input.player(0).bindings;
        let chords = action_of(c).into_iter().flat_map(|a| v.contexts().iter().flat_map(move |c| bindings.chords(*c, a)));
        match chords.into_iter().find(|c| Slot::of(c) == Slot::KeysAndMouse) {
            Some(key) => format!("{name} ({})", key.label(self.keys.labels(), PadKind::default())),
            None => name.to_owned(),
        }
    }

    fn show(&mut self, v: &dyn Timeline) {
        let (at, length) = v.time();
        let at = self.goal.map_or(at, |(to, _)| to as u64);
        let (list, news) = (v.list(), v.news());
        let touch = self.ui.screen().touch;
        let stays = v.stays() || !list.is_empty() || !news.is_empty() || self.focus.is_some() || self.goal.is_some();
        if self.has_pointer() || !self.fingers.is_empty() || self.is_near() || stays {
            self.used = self.clock;
        }
        let open = v.is_open() && self.clock - self.used < LINGER;
        let handle = touch || v.has_handle();
        let row = |c: Control| {
            let name = v.label(c);
            Row { control: c, help: self.help(v, c, &name), name, note: v.note(c), chosen: v.is_chosen(c), plate: v.plate(c) }
        };
        let now = Shown {
            open,
            handle,
            live: v.is_live(),
            stands: v.stands(),
            asks: v.asks(),
            // (the numbers do not change where nobody sees them)
            passed: if open || handle { v.passed(at) } else { String::new() },
            rest: if open { v.rest() } else { String::new() },
            about: v.about(),
            at: if open { at } else { 0 },
            length: if open { length } else { 0 },
            steers: v.bound().map_or(Ok(()), Err),
            buttons: v.buttons().into_iter().filter(|_| open).map(row).collect(),
            marks: if open { v.marks() } else { Vec::new() },
            title: if list.is_empty() || !open { String::new() } else { v.title() },
            list: list.into_iter().filter(|_| open).map(row).collect(),
            news,
            sheet: v.sheet().filter(|_| open),
        };
        if self.shown.as_ref() == Some(&now) {
            return;
        }
        let page = page_of(&now);
        for row in now.sheet.iter().flat_map(|s| &s.rows) {
            if let lab::Row::Things(tribe, all) = row {
                self.things.extend(all.iter().map(|(_, _, look, _)| (pic_of(*tribe, look), (*tribe, look.clone()))));
            }
        }
        self.shown = Some(now);
        if self.ui.page().is_none() { self.ui.open(page) } else { self.ui.set(PAGE, page) }
    }

    pub fn render(&mut self, gpu: &Gpu, target: &TextureView, size: (u32, u32)) {
        if self.shown.is_none() {
            return;
        }
        for (pic, i) in self.pictures.iter().flat_map(Pictures::take) {
            self.ui.picture(pic, i.w as f32, i.h as f32);
            self.paint.set(&gpu.device, &gpu.queue, pic, i.w, i.h, &i.rgba);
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

fn item(r: &Row, stands: bool) -> Item {
    let badge = if let Control::People | Control::Ways = r.control { r.note.as_str() } else { "" };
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

fn page_of(now: &Shown) -> Page {
    let mut page = Page::new(PAGE, "land", &now.title);
    if !now.open {
        if now.handle {
            let handle = Item { sign: Some(Sign::Down), help: tr!("replay-bar").as_str().into(), ..Item::new(HANDLE, &now.passed) };
            page = page.with("fold", Body::Items(Items::new("fold", vec![handle])));
        }
        return page;
    }
    let people = |id_: &str, rows: Vec<Person>| Body::People(People { id: id(id_), columns: Vec::new(), rows });
    let items = |name: &str, all: Vec<&Row>| Body::Items(Items::new(name, all.into_iter().map(|r| item(r, now.stands)).collect()));
    let is_apart = |c: Control| matches!(c, Control::PlayOn | Control::People | Control::Ways | Control::Lab | Control::Present | Control::Close);
    let (whose, buttons): (Vec<&Row>, Vec<&Row>) = now.buttons.iter().partition(|r| matches!(r.control, Control::Look(_)));
    let (more, play): (Vec<&Row>, Vec<&Row>) = buttons.into_iter().partition(|r| is_apart(r.control));
    for (slot, all) in [("play", play), ("more", more)] {
        if !all.is_empty() {
            page = page.with(slot, items(slot, all));
        }
    }
    if !whose.is_empty() {
        page = page.with("whose", people("whose", whose.into_iter().map(person).collect()));
    }
    page = page.with("state", Body::Story { title: now.passed.as_str().into(), text: now.rest.as_str().into(), pic: None });
    if !now.live {
        let time = Entry {
            id: TIME,
            name: now.about.as_str().into(),
            help: now.steers.as_ref().err().unwrap_or(&now.about).as_str().into(),
            value: Value::Slider { v: now.at as f32, from: 0.0, to: now.length.max(1) as f32, step: 1.0, unit: "".into() },
            changed: false,
            off: now.asks || now.steers.is_err(),
            leads: false,
            mark: None,
        };
        page.marks.push((TIME, now.marks.as_slice().into()));
        page = page.with("time", Body::Options([time].into()));
    }
    if !now.title.is_empty() {
        let settlements = now.list.iter().all(|r| r.plate.is_some());
        let chosen = now.list.iter().position(|r| r.chosen);
        let rows = || now.list.iter().map(|r| Item { help: "".into(), ..item(r, now.stands) }).collect();
        page = page.with("seats", match settlements {
            true => people("seats", now.list.iter().map(person).collect()),
            false => Body::Items(Items { chosen, ..Items::new("seats", rows()) }),
        });
    }
    if !now.news.is_empty() {
        page = page.with("news", Body::Story { title: "".into(), text: now.news.as_str().into(), pic: None });
    }
    for row in now.sheet.iter().flat_map(|s| &s.rows) {
        let (slot, body) = part_of(row);
        page = page.with(slot, body);
    }
    if let Some(s) = &now.sheet {
        page.parts.push(Part { slot: "beside", body: Body::Story { title: s.title.as_str().into(), text: s.note.as_str().into(), pic: None } });
    }
    page
}

fn pic_of(tribe: Tribe, look: &Thing) -> Pic {
    id(&format!("thing:{:?}:{}:{look:?}", tribe.game, tribe.number))
}

/// A line of the panel beside the bar.
fn part_of(row: &lab::Row) -> (&'static str, Body) {
    let item = |b: &lab::Button| Item { sign: b.sign, note: b.note.as_str().into(), ..Item::new(b.id, &b.name) };
    let items = |name: &str, all: &[lab::Button]| {
        let chosen = all.iter().position(|b| b.on);
        Body::Items(Items { chosen, ..Items::new(name, all.iter().map(item).collect()) })
    };
    match row {
        lab::Row::Choose(all) => ("drawer", items("lab-choose", all)),
        lab::Row::Acts(all) => ("act", items("lab-acts", all)),
        lab::Row::Players(all) => {
            let one = |(id, number, color, name, on): &(Id, u8, [u8; 4], String, bool)| {
                let cells = vec![Cell::Place { number: usize::from(*number), color: *color }, Cell::Name(name.as_str().into())];
                Person { id: *id, seat: on.then_some(0), who: Default::default(), cells }
            };
            ("owner", Body::People(People { id: id("lab-owner"), columns: Vec::new(), rows: all.iter().map(one).collect() }))
        }
        lab::Row::Things(tribe, all) => {
            let one = |(id, name, look, _): &(Id, String, Thing, bool)| Item { pic: Some(pic_of(*tribe, look)), help: name.as_str().into(), ..Item::new(*id, name) };
            let chosen = all.iter().position(|t| t.3);
            ("kind", Body::Items(Items { chosen, ..Items::new("lab-things", all.iter().map(one).collect()) }))
        }
        lab::Row::Set(id, name, value) => {
            let value = match value {
                lab::Value::Switch(on) => Value::Switch(*on),
                lab::Value::Choice(names, at) => Value::Choice { names: names.iter().map(|n| n.as_str().into()).collect(), at: *at },
                lab::Value::Slider { v, from, to, unit } => Value::Slider { v: *v, from: *from, to: *to, step: 1.0, unit: unit.as_str().into() },
            };
            let entry = Entry { id: *id, name: name.as_str().into(), help: "".into(), value, changed: false, off: false, leads: false, mark: None };
            ("set", Body::Options([entry].into()))
        }
        lab::Row::Chart(chart, who) => {
            let (chart, who) = (chart.clone(), who.clone());
            let draw = move |_: &Room| {
                let one = |(number, color, name): &(usize, [u8; 4], String)| {
                    let disc = node::disc(*color, *number).width(Len::Units(30.0)).height(Len::Units(30.0));
                    node::row(vec![disc, node::note(name).lines(2)]).gap(8.0).align(Align::Start, Align::Center)
                };
                let chart = node::chart(chart.clone()).height(Len::Units(230.0)).wide();
                node::column(std::iter::once(chart).chain(who.iter().map(one)).collect()).gap(6.0).wide()
            };
            ("chart", Body::Own(Rc::new(draw)))
        }
    }
}

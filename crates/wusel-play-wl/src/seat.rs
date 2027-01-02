// SPDX-License-Identifier: GPL-3.0-or-later

//! One person at the screen: their part of the window, their windows, what
//! their keys, controller or fingers do.

use crate::act::{Act, Subject, Topic};
use crate::asked::{self, Asking};
use crate::art::Rect;
use crate::ask::{Ask, Mode, Shown, Who};
use crate::camera::Eye;
use crate::client::Client;
use crate::guide::{self, Guide};
use crate::keys::{Keys, Own};
use crate::node::{Frame, Kind, Placed, holds, knob};
use crate::options::{Drag, Options, PadStyle, Places};
use crate::out::Out;
use crate::pages;
use crate::second::answers::Stand;
use crate::second::seat::{Here, Panel};
use crate::window::{Seen, Window};
use std::collections::{HashMap, HashSet};
use wusel_formats_wl::model::BuildingId;
use wusel_formats_wl::po::Texts;
use wusel_gpu::layout::Area;
use wusel_gpu::rests::Rests;
use wusel_drawings::pointers::Sign;
use wusel_input::action::{Action as Do, Context};
use wusel_input::entry::{Entry, Field};
use wusel_input::hints::Hints;
use wusel_input::mapper::{Act as Input, Phase};
use wusel_s2::geometry::{Dir, Pt};
use wusel_view_3d::pose::Pose;
use wusel_view_3d::view::Played;
use wusel_view_wl::scene::Land;
use wusel_view_wl::view;
use wusel_wl::ground::{Steps, Wish, caps};
use wusel_wl::state::What;
use wusel_wl::{Id, Order, State};

/// Somebody at this screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// Number in the state, from 1; two seats may have the same. Nothing:
    /// they watch and see everything.
    pub player: Option<u8>,
    pub name: String,
}

/// Messages somebody has seen, by [`crate::pages::key`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Read {
    pub read: HashSet<u32>,
    pub archived: HashSet<u32>,
}

/// A road that is being planned.
#[derive(Clone, Debug, PartialEq)]
pub struct Road {
    pub dirs: Vec<Dir>,
    /// All places on it, from its flag on.
    pub nodes: Vec<Pt>,
    /// A waterway, and the most steps that it can have.
    pub water: Option<u32>,
}

impl Road {
    pub fn new(from: Pt) -> Road {
        Road { dirs: Vec::new(), nodes: vec![from], water: None }
    }

    pub fn end(&self) -> Pt {
        self.nodes[self.nodes.len() - 1]
    }

    /// The way on to a place, if there is one. A waterway may be too long for
    /// it: then as far as it can go.
    pub fn way(&self, state: &State, player: u8, to: Pt) -> Option<Vec<Dir>> {
        let not: HashSet<Pt> = self.nodes.iter().copied().filter(|p| *p != self.end()).collect();
        let wish = Wish { both_ways: true, ..Wish::default() };
        let steps = match self.water {
            Some(_) => Steps::Waterway { player, not: &not },
            None => Steps::RoadExcept { player, caps: caps::WALK, not: &not },
        };
        let mut dirs = state.ground.path(self.end(), to, steps, wish)?.dirs;
        if let Some(most) = self.water {
            dirs.truncate((most as usize).saturating_sub(self.dirs.len()));
        }
        Some(dirs).filter(|d| !d.is_empty())
    }

    pub fn go(&mut self, state: &State, way: &[Dir]) {
        for d in way {
            self.dirs.push(*d);
            self.nodes.push(state.ground.next(self.end(), *d));
        }
    }

    /// Back to a place on it.
    pub fn cut(&mut self, p: Pt) -> bool {
        let Some(n) = self.nodes.iter().position(|q| *q == p) else { return false };
        self.nodes.truncate(n + 1);
        self.dirs.truncate(n);
        true
    }
}

/// An observation window's part of the world.
pub struct World {
    pub eye: Eye,
    pub follow: Option<Id>,
}

/// What is moved with a held button or finger.
#[derive(Clone, Debug, PartialEq)]
enum Held {
    /// The land. `origin`: where the pointer goes back to.
    Land { last: (f32, f32), origin: (f32, f32), follows: bool },
    /// The view turns around the land: only in 3D. `moved`: it has done so.
    Turn { last: (f32, f32), origin: (f32, f32), moved: bool },
    /// A window; the place in it where it was taken.
    Window { id: u32, grab: [f32; 2] },
    /// Something that is pressed, in a window or (nothing) in the toolbar.
    Button { window: Option<u32>, act: Act, rect: Rect, next: Option<f64> },
    Knob { id: u32, grab: f32 },
    /// The list of a window, by a finger.
    List { id: u32, last: f32 },
    Map { id: u32 },
    World { id: u32, last: (f32, f32) },
}

/// A line of text that goes away again.
pub struct Said {
    pub text: String,
    pub until: f64,
}

/// Seconds a line stays.
const LINE: f64 = 7.0;
const LINES: usize = 4;
/// Pixels at the edge of a view that move it.
const EDGE: f32 = 3.0;
pub(crate) const CHAT_LENGTH: usize = 160;
const NAME_LENGTH: usize = 40;
/// Seconds until a held button does its work again, and between the next times.
const REPEAT: (f64, f64) = (0.45, 0.07);

pub struct Typing {
    pub text: String,
    pub team: bool,
    /// Not for others to read: the name of this ship or warehouse, and the
    /// window it is written in.
    pub name: Option<(Id, Option<u32>)>,
}

impl Typing {
    /// So many letters have room.
    fn most(&self) -> usize {
        if self.name.is_some() { NAME_LENGTH } else { CHAT_LENGTH }
    }
}

/// What is remembered of windows that were open.
struct Habit {
    topic: Topic,
    at: [f32; 2],
    tab: usize,
}

pub struct Place {
    pub seat: Seat,
    /// Whose eyes it sees with, see [`crate::table::Table`].
    pub viewer: usize,
    pub eye: Eye,
    /// From where they look in 3D, as soon as they have.
    pub(crate) pose: Option<Pose>,
    /// Where marks were in the last picture in 3D that one gets at through a house.
    pub(crate) near_marks: HashSet<(u16, u16)>,
    pub area: Area,
    /// Pixels of the screen for one of the interface.
    pub k: f32,
    /// The same if the player wants nothing else.
    usual: f32,
    /// Pixels of the screen for one of the land at its usual size.
    pub near: f32,
    /// Pixels of the window.
    pub pointer: (f32, f32),
    /// The mouse has left the window.
    pub outside: bool,
    pub shown: Shown,
    /// The places for buildings were marked without being asked for: only once.
    marked: bool,
    /// The last one is on top.
    pub windows: Vec<Window>,
    /// As they were in the last picture, in the same order.
    pub seen: Vec<Seen>,
    pub bar: Option<Seen>,
    pub road: Option<Road>,
    pub read: Read,
    pub lines: Vec<Said>,
    pub typing: Option<Typing>,
    /// How often they have begun to write, and the line that was begun when the keyboard of the
    /// phone was put away.
    pub(crate) turns: u32,
    draft: String,
    pub guide: Guide,
    pub asking: Asking,
    /// The numbers beside the time are hidden.
    pub no_numbers: bool,
    pub worlds: HashMap<u32, World>,
    pub hints: Hints,
    /// What the pointer rests on: the window, and where the thing is in it.
    pub rests: Rests<(Option<u32>, Rect)>,
    pub touch: bool,
    /// Buttons for their fingers over the land, in pixels of the window.
    pub fingers: Vec<wusel_players::fingers::Button>,
    /// So wide is a button for them, in pixels of the window; 0: nobody uses any here.
    pub finger: f32,
    /// Has a keyboard but no mouse.
    pub alone: bool,
    /// Their controller is gone.
    pub lost: bool,
    /// Nobody has sat down here yet.
    pub waiting: bool,
    /// Which of the seats this is.
    pub number: usize,
    /// The other keys that are held.
    pub ctrl: bool,
    pub shift: bool,
    held: Option<Held>,
    habits: Vec<Habit>,
    next_id: u32,
    pub out: Vec<Out>,
    /// Where the pointer should go.
    pub warp: Option<(f32, f32)>,
    /// How large the land is, in its pixels.
    pub extent: Option<[f32; 2]>,
    /// A window was opened whose first button the pointer goes to.
    pub first: Option<u32>,
    /// The place whose window was open last, for new observation windows.
    pub(crate) chosen: Option<Pt>,
    /// The place somebody has shown last, until they went there.
    pub signal: Option<Pt>,
    /// They draw on the land for the others.
    pub(crate) draws: bool,
    /// The building that was placed last.
    pub(crate) placed: Option<BuildingId>,
    /// They have the windows of Settlers II. Those in `windows` are never there then.
    pub second: Option<Box<Panel>>,
}

/// What a seat's functions need besides the seat.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub state: &'a State,
    pub land: &'a Land,
    pub texts: &'a Texts,
    pub who: &'a [Who],
    pub mode: Mode,
    pub client: &'a Client,
    pub folder: &'a str,
    pub options: &'a Options,
    pub keys: &'a Keys,
    pub clock: f64,
    /// The land as it is shown in 3D, if it is.
    pub solid: Option<&'a Played>,
    /// The windows of Settlers II, if they are shown.
    pub second: Option<Stand<'a>>,
}

/// An interface of the size `usual` drawn `times` as large, in quarters. It gets as large as the
/// original's smallest screen fits in, and `usual` always fits.
fn sized(usual: f32, times: f32, (w, h): (u32, u32)) -> f32 {
    if times == 1.0 {
        return usual;
    }
    let room = (w as f32 / 800.0).min(h as f32 / 600.0).max(usual);
    ((usual * times).min(room) * 4.0).round().max(2.0) / 4.0
}

impl Place {
    /// How large the interface would be with this in place of what the player wants.
    pub fn size_at(&self, times: f32) -> f32 {
        if let Some(panel) = &self.second {
            return panel.sized_by(times, self.area) as f32;
        }
        sized(self.usual, times, self.area.size())
    }

    pub fn new(a: Around, seat: Seat, viewer: usize, number: usize) -> Self {
        let state = a.state;
        let start = home(state, seat.player).unwrap_or(Pt::new(state.ground.size.w / 2, state.ground.size.h / 2));
        Self {
            seat,
            viewer,
            eye: Eye::new(a.land, start),
            pose: None,
            near_marks: HashSet::new(),
            area: Area { x: 0, y: 0, w: 640, h: 480 },
            k: 1.0,
            usual: 1.0,
            near: 1.0,
            pointer: (-1.0, -1.0),
            outside: false,
            shown: Shown::default(),
            marked: false,
            windows: Vec::new(),
            seen: Vec::new(),
            bar: None,
            road: None,
            read: Read::default(),
            lines: Vec::new(),
            typing: None,
            turns: 0,
            draft: String::new(),
            guide: Guide::default(),
            asking: Asking::default(),
            no_numbers: false,
            worlds: HashMap::new(),
            hints: Hints::None,
            rests: Rests::default(),
            touch: false,
            fingers: Vec::new(),
            finger: 0.0,
            alone: false,
            lost: false,
            waiting: number > 0,
            number,
            ctrl: false,
            shift: false,
            held: None,
            habits: Vec::new(),
            next_id: number as u32 * 1_000_000 + 1,
            out: Vec::new(),
            warp: None,
            extent: Some(a.land.extent()),
            first: None,
            chosen: None,
            signal: None,
            draws: false,
            placed: None,
            second: a.second.map(|stand| Box::new(Panel::new(stand, a.options.second_windows.as_ref()))),
        }
    }

    /// Does something with the windows of Settlers II, if they have these. (They are not in `second`
    /// meanwhile.)
    pub(crate) fn with_second<'a, R>(&mut self, a: Around<'a>, does: impl FnOnce(&mut Panel, &mut Place, Here<'a>) -> R) -> Option<R> {
        let mut panel = self.second.take()?;
        let done = a.second.map(|stand| does(&mut panel, self, Here { a, stand }));
        self.second = Some(panel);
        done
    }

    /// Is a window at this point of the view?
    pub fn covers(&self, at: [f32; 2]) -> bool {
        self.second.as_ref().map_or_else(|| self.hit(at).is_some(), |panel| panel.covers(at))
    }

    pub fn place(&mut self, options: &Options, area: Area, views: usize) {
        self.area = area;
        let fitting = |rows: f32| {
            let fits = (area.h as f32 / rows).min(area.w as f32 / (rows * 1.4));
            options.ui_scale.unwrap_or_else(|| (fits * 4.0).round() / 4.0).clamp(0.5, 4.0)
        };
        // (a view shared with others is looked at from afar)
        const FAR: f32 = 620.0;
        self.near = fitting(if views > 1 { FAR } else { 900.0 });
        // fingers need more room than a pointer; the land stays as large as it is
        let usual = if self.touch { fitting(FAR) } else { self.near };
        self.usual = usual;
        let couch = views > 1 || self.touch || matches!(self.hints, Hints::Pad(_));
        self.k = match &mut self.second {
            Some(panel) => panel.place(options, area, couch),
            None => sized(usual, options.panel_size, area.size()),
        };
        if !area.contains(self.pointer.0, self.pointer.1) {
            self.pointer = (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0);
        }
    }

    /// The pointer in pixels of the view.
    pub fn local(&self) -> [f32; 2] {
        [self.pointer.0 - self.area.x as f32, self.pointer.1 - self.area.y as f32]
    }

    /// The view in pixels of the interface.
    pub fn room(&self) -> [f32; 2] {
        [self.area.w as f32 / self.k, self.area.h as f32 / self.k]
    }

    /// What this seat sees of the land, in pixels of the screen.
    pub fn camera(&self) -> wusel_gpu::Camera {
        self.eye.camera(self.near)
    }

    /// The node below the pointer; in 3D there may be only sky.
    pub fn node(&self, a: Around) -> Option<Pt> {
        self.node_of(a.land, a.solid, self.local())
    }

    /// The same at a point of the view.
    pub(crate) fn node_of(&self, land: &Land, solid: Option<&Played>, at: [f32; 2]) -> Option<Pt> {
        match solid {
            Some(played) => self.node_below(land, played, at),
            None => Some(node_at(land, &self.camera(), self.area.size(), at)),
        }
    }

    pub fn unsay(&mut self, text: &str) {
        self.lines.retain(|l| l.text != text);
    }

    pub fn say(&mut self, clock: f64, text: impl Into<String>) {
        let text = text.into();
        self.lines.retain(|l| l.text != text);
        self.lines.push(Said { text, until: clock + LINE });
        if self.lines.len() > LINES {
            self.lines.remove(0);
        }
    }

    pub fn ask<'a>(&'a self, a: Around<'a>, window: &'a Window) -> Ask<'a> {
        Ask {
            state: a.state,
            texts: a.texts,
            player: self.seat.player,
            who: a.who,
            mode: a.mode,
            client: a.client,
            folder: a.folder,
            options: a.options,
            keys: a.keys,
            shown: &self.shown,
            read: &self.read,
            typing: self.typing.as_ref(),
            window,
        }
    }

    /// The player it gives orders for.
    pub(crate) fn rules(&self, state: &State) -> Option<u8> {
        self.seat.player.filter(|p| state.players.get(usize::from(*p)).is_some_and(|x| x.plays))
    }

    pub(crate) fn order(&mut self, order: Order) {
        if let Some(player) = self.seat.player {
            self.out.push(Out::Order { player, order });
        }
    }

    // --- Windows ---

    /// Opens a window, brings it to the front if there is one, or closes it.
    pub fn toggle(&mut self, a: Around, topic: Topic) {
        if self.second.is_some() {
            return self.open_second(a, &topic, true);
        }
        if let Some(n) = self.windows.iter().position(|w| w.topic == topic) {
            // (another person's click on a button closes what it opened)
            if topic.is_menu() || n == self.windows.len() - 1 {
                self.close(self.windows[n].id);
            } else {
                let w = self.windows.remove(n);
                self.windows.push(w);
            }
            return;
        }
        self.open(a, topic);
    }

    fn open_second(&mut self, a: Around, topic: &Topic, closes: bool) {
        self.with_second(a, |panel, place, h| panel.open_topic(place, h, topic, closes));
    }

    pub fn open(&mut self, a: Around, topic: Topic) -> u32 {
        if self.second.is_some() {
            self.open_second(a, &topic, false);
            return 0;
        }
        self.windows.retain(|w| !w.topic.is_menu() && !(topic.is_place() && w.topic.is_place()));
        let id = self.next_id;
        self.next_id += 1;
        let mut w = Window::new(id, topic);
        if let Some(h) = self.habits.iter().find(|h| h.topic.is_like(&w.topic)).filter(|_| !w.topic.is_place()) {
            // several of the same kind would hide each other
            let same = self.windows.iter().filter(|o| o.topic.is_like(&w.topic)).count() as f32;
            w.at = Some(h.at.map(|v| v + same * 24.0));
            w.tab = h.tab;
        }
        let own = Window::new(id, w.topic.clone());
        let ask = self.ask(a, &own);
        match &w.topic {
            Topic::Place(p) => w.tab = pages::first_tab(&ask, *p),
            Topic::Attack(target) => {
                if let Some(b) = a.state.as_building(*target) {
                    let flag = a.state.ground.next(b.at, Dir::SE);
                    let all = a.state.attackers(self.seat.player.unwrap_or(0), flag);
                    // the strongest one goes
                    let best = all.iter().max_by_key(|s| a.state.as_soldier(**s).map_or(0, |s| s.total()));
                    w.marks.extend(best.map(|s| s.number));
                }
            }
            Topic::Encyclopedia => w.tab = 0,
            _ => {}
        }
        self.windows.push(w);
        id
    }

    /// Opens a message, see [`pages::key`].
    pub fn show_message(&mut self, a: Around, key: u32) {
        if self.second.is_some() {
            self.open_second(a, &Topic::Messages, false);
            self.read.read.insert(key);
            return;
        }
        let id = match self.windows.iter().position(|w| w.topic == Topic::Messages) {
            Some(n) => {
                let w = self.windows.remove(n);
                self.windows.push(w);
                self.windows[self.windows.len() - 1].id
            }
            None => self.open(a, Topic::Messages),
        };
        if let Some(w) = self.window(Some(id)) {
            (w.tab, w.value, w.minimal) = (0, 0, false);
            w.marks = [key].into_iter().collect();
            w.scroll.offset = 0.0;
        }
        self.read.read.insert(key);
    }

    /// Marks the places for buildings as soon as the option says so. What the player or a
    /// scenario does with them afterwards stays.
    pub fn mark_places(&mut self, when: Places) {
        let now = match when {
            Places::Off => false,
            Places::Touch => self.touch,
            Places::Always => true,
        };
        if now && !self.marked {
            (self.marked, self.shown.places) = (true, true);
        }
    }

    pub fn close(&mut self, id: u32) {
        if self.typing.as_ref().and_then(|t| t.name).is_some_and(|n| n.1 == Some(id)) {
            self.write_down();
        }
        if let Some(n) = self.windows.iter().position(|w| w.id == id) {
            let w = self.windows.remove(n);
            if let Some(at) = w.at.filter(|_| !w.topic.is_place() && !w.topic.is_menu()) {
                self.habits.retain(|h| !h.topic.is_like(&w.topic));
                self.habits.push(Habit { topic: w.topic, at, tab: w.tab });
            }
            self.worlds.remove(&id);
            self.shown.following.retain(|n| *n != id);
        }
        self.seen.retain(|s| s.id != id);
    }

    fn window(&mut self, id: Option<u32>) -> Option<&mut Window> {
        self.windows.iter_mut().find(|w| Some(w.id) == id)
    }

    /// Does what a control asks for. `from`: the window it is in.
    pub fn act(&mut self, a: Around, from: Option<u32>, act: Act) {
        match act {
            Act::Order(order) => self.order(order),
            Act::Orders(all) => all.into_iter().for_each(|o| self.order(o)),
            Act::Then(act) => {
                self.act(a, from, *act);
                from.into_iter().for_each(|id| self.close(id));
            }
            Act::Both(one, other) => {
                self.act(a, from, *one);
                self.act(a, from, *other);
            }
            Act::Draft(draft) => {
                if let Some(w) = self.window(from) {
                    w.draft = Some(draft);
                }
            }
            Act::Open(topic) => self.toggle(a, topic),
            Act::Close => from.into_iter().for_each(|id| self.close(id)),
            Act::Tab(n) => {
                if let Some(w) = self.window(from) {
                    w.tab = n;
                    w.scroll.offset = 0.0;
                    if matches!(w.topic, Topic::Encyclopedia) {
                        w.subject = None;
                    }
                }
            }
            Act::Mark(n) => {
                if let Some(w) = self.window(from)
                    && !w.marks.remove(&n)
                {
                    w.marks.insert(n);
                }
            }
            Act::MarkAll(all) => {
                if let Some(w) = self.window(from) {
                    w.marks = all.into_iter().collect();
                }
            }
            Act::Only(n) => {
                if let Some(w) = self.window(from) {
                    w.marks = [n].into_iter().collect();
                }
            }
            Act::Value(v) => {
                if let Some(w) = self.window(from) {
                    w.value = v;
                }
            }
            Act::Subject(s) => self.read_about(a, from, s),
            Act::NoSubject => {
                if let Some(w) = self.window(from) {
                    w.subject = None;
                    w.scroll.offset = 0.0;
                }
            }
            Act::GoTo(p) => self.eye.jump(a.land, p),
            Act::Step(n, p) => {
                if let Some(w) = self.window(from) {
                    w.value = n;
                }
                self.eye.jump(a.land, p);
            }
            Act::Center(id) => {
                if let Some(w) = self.worlds.get(&id) {
                    self.eye.center = w.eye.center;
                }
            }
            Act::Road(p) => self.begin_road(p),
            Act::Waterway(p) => {
                self.begin_road(p);
                self.road = Some(Road { water: Some(a.state.longest_waterway), ..Road::new(p) });
            }
            Act::EndRoad(p) => self.end_road(p),
            Act::CancelRoad => self.road = None,
            Act::Write(id) => {
                let text = a.state.as_ship(id).map_or_else(|| a.state.warehouse_name(id).to_owned(), |s| s.name.clone());
                self.turns += 1;
                self.typing = Some(Typing { text, team: false, name: Some((id, from)) });
            }
            Act::Told { tale, leave } => {
                guide::told(self, tale, leave);
                from.into_iter().for_each(|id| self.close(id));
            }
            Act::Answer { question, choice } => {
                if let Some(player) = self.seat.player.filter(|_| asked::answer(self, a, question)) {
                    self.out.push(Out::Answer { player, question, choice });
                    from.into_iter().for_each(|id| self.close(id));
                }
            }
            Act::Build(at, kind) => {
                self.placed = Some(kind);
                self.order(Order::Build { at, kind });
                let flag = a.state.ground.next(at, Dir::SE);
                self.follow_up(a, flag);
                from.into_iter().for_each(|id| self.close(id));
            }
            Act::Flag(p) => {
                self.order(Order::Flag(p));
                self.follow_up(a, p);
            }
            Act::Watch(p) => {
                self.chosen = Some(p);
                let id = self.open(a, Topic::World(0));
                let mut eye = self.eye.clone();
                eye.look_at(a.land, p);
                eye.zoom = 1.0;
                self.worlds.insert(id, World { eye, follow: None });
                if let Some(w) = self.window(Some(id)) {
                    w.topic = Topic::World(id);
                }
            }
            Act::Follow(id) => {
                if let Some(w) = self.worlds.get_mut(&id) {
                    w.follow = match w.follow {
                        Some(_) => None,
                        None => nearest_person(a, &w.eye),
                    };
                }
                self.shown.following = self.worlds.iter().filter(|w| w.1.follow.is_some()).map(|w| *w.0).collect();
            }
            Act::Area(id) => match self.shown.areas.iter().position(|x| *x == id) {
                Some(n) => _ = self.shown.areas.remove(n),
                None => self.shown.areas.push(id),
            },
            Act::ZoomBy(by) => {
                let (low, high) = self.zooms(a);
                let zoom = (self.eye.zoom * by).clamp(low, high);
                self.zoom_land(a, zoom, by, [0.0; 2]);
            }
            Act::ZoomReset => self.zoom_usual(a),
            Act::Toggle(s) => {
                let on = self.shown.switch(s);
                *on = !*on;
            }
            Act::Layer(n) => {
                let l = &mut self.shown.layers;
                let all = [&mut l.terrain, &mut l.owner, &mut l.flags, &mut l.roads, &mut l.buildings, &mut l.traffic, &mut l.attacks];
                if let Some(on) = all.into_iter().nth(n.into()) {
                    *on = !*on;
                }
            }
            Act::Read(k) => {
                self.read.read.insert(k);
                if let Some(w) = self.window(from) {
                    w.marks = [k].into_iter().collect();
                }
            }
            Act::Archive(all) => {
                let there = &mut self.read.archived;
                for k in all {
                    if !there.remove(&k) {
                        there.insert(k);
                    }
                    self.read.read.insert(k);
                }
            }
            Act::Pause => self.out.push(Out::Pause(!a.mode.paused)),
            Act::Faster => self.out.push(Out::Speed(speed(a.mode.speed, true))),
            Act::Slower => self.out.push(Out::Speed(speed(a.mode.speed, false))),
            Act::Save => self.out.push(Out::Save),
            Act::Load => self.out.push(Out::Load),
            Act::LoadNow => self.out.push(Out::LoadNow),
            Act::Saves { load } => self.out.push(Out::Saves { load }),
            Act::AskToLeave => self.out.push(Out::AskToLeave),
            Act::Settings => self.out.push(Out::Settings),
            Act::Standing => self.out.push(Out::Standing),
            Act::TryThings => self.out.push(Out::TryThings),
            Act::Chains(house) => {
                let player = self.seat.player.unwrap_or(0);
                let house = house.map(|b| a.state.data.buildings[b.index()].object.name.clone());
                let area = [self.area.x, self.area.y, self.area.w, self.area.h];
                let top = self.windows.iter().rfind(|w| !w.topic.is_menu()).map(|w| w.id);
                let beside = top.and_then(|id| self.on_screen(id)).unwrap_or_default();
                self.out.push(Out::Chains { seat: self.number, player, house, area, beside });
            }
            Act::Help => {
                let asked = crate::told::asked(self, a);
                self.out.push(Out::Help(asked.into()));
            }
            Act::Report => {
                let area = [self.area.x, self.area.y, self.area.w, self.area.h];
                self.out.push(Out::Report { player: self.seat.player, area });
            }
            Act::SwitchLook => self.out.push(Out::SwitchLook),
            Act::Leave => self.out.push(Out::Leave),
        }
    }

    /// Statistics show more of it, the encyclopedia its page; other windows open that.
    fn read_about(&mut self, a: Around, from: Option<u32>, s: Subject) {
        let keeps = |w: &&mut Window| matches!(w.topic, Topic::BuildingStatistics | Topic::Encyclopedia);
        if self.window(from).as_ref().filter(|w| keeps(w)).is_none() {
            let there = self.windows.iter().find(|w| matches!(w.topic, Topic::Encyclopedia)).map(|w| w.id);
            let id = there.unwrap_or_else(|| self.open(a, Topic::Encyclopedia));
            if let Some(w) = self.window(Some(id)) {
                (w.subject, w.scroll.offset) = (Some(s), 0.0);
            }
            return;
        }
        let w = self.window(from).expect("just found");
        if matches!(w.topic, Topic::BuildingStatistics) {
            (w.subject, w.value) = (Some(s), 0);
            return;
        }
        w.subject = Some(s);
        w.scroll.offset = 0.0;
        w.tab = match s {
            Subject::Building(_) => 0,
            Subject::Item(wusel_formats_wl::model::Item::Ware(_)) => 1,
            Subject::Item(_) => 2,
        };
    }

    /// The new name that somebody writes holds from now on.
    fn write_down(&mut self) {
        let Some(typing) = self.typing.take_if(|t| t.name.is_some()) else { return };
        let name = typing.text.trim().to_owned();
        if let Some((id, _)) = typing.name.filter(|_| !name.is_empty()) {
            self.order(Order::Rename { id, name });
        }
    }

    // --- Roads ---

    pub fn begin_road(&mut self, from: Pt) {
        self.windows.retain(|w| !w.topic.is_place() && !w.topic.is_menu());
        self.road = Some(Road::new(from));
    }

    /// The road from a flag that was just put up, unless it has one.
    fn follow_up(&mut self, a: Around, flag: Pt) {
        if a.options.road_follows && !self.ctrl && !is_joined(a.state, flag) {
            self.begin_road(flag);
        }
    }

    /// Its end becomes a flag. With the control key flags are put up all along it.
    fn end_road(&mut self, at: Pt) {
        let Some(road) = self.road.take().filter(|r| r.end() == at && !r.dirs.is_empty()) else { return };
        let from = road.nodes[0];
        self.order(Order::Road { from, dirs: road.dirs.clone(), waterway: road.water.is_some() });
        if self.ctrl || self.shift {
            let step = if self.shift { 1 } else { 2 };
            let inner = &road.nodes[1..road.nodes.len() - 1];
            for p in inner.iter().rev().skip(1).step_by(step) {
                self.order(Order::Flag(*p));
            }
        }
    }

    fn road_pressed(&mut self, a: Around, p: Pt) {
        let (Some(player), Some(mut road)) = (self.rules(a.state), self.road.take()) else { return };
        let ends = |p: Pt| a.state.ground.flag(p).is_some_and(|f| a.state.owner(f) == player);
        let flag_fits = |p: Pt| a.state.ground.caps_for(player, p) & caps::FLAG != 0;
        if p == road.end() {
            let flag = Some(p).filter(|p| !road.dirs.is_empty() && flag_fits(*p));
            let (from, water) = (road.nodes[0], road.water.is_some());
            self.road = Some(road);
            self.open(a, Topic::RoadPlace { flag, from, water });
            return;
        }
        if road.cut(p) {
            self.road = Some(road);
            return;
        }
        if let Some(way) = road.way(a.state, player, p) {
            road.go(a.state, &way);
            if road.end() != p {
                // (it cannot be that long)
                let (from, water) = (road.nodes[0], true);
                self.road = Some(road);
                self.open(a, Topic::RoadPlace { flag: None, from, water });
                return;
            }
            let on_road = matches!(a.state.thing_at(p).and_then(|t| a.state.thing(t.0)).map(|t| &t.what), Some(What::Road(_)));
            self.road = Some(road);
            if ends(p) || (on_road && flag_fits(p)) {
                self.end_road(p);
            }
            return;
        }
        self.road = Some(road);
    }

    // --- The land ---

    /// Somebody presses a place of the land.
    pub fn press_place(&mut self, a: Around, p: Pt) {
        if self.second.is_some() {
            self.with_second(a, |panel, place, h| panel.press_point(place, h, p));
            return;
        }
        self.chosen = Some(p);
        let menus = self.windows.iter().any(|w| w.topic.is_menu());
        self.windows.retain(|w| !w.topic.is_menu());
        if self.road.is_some() {
            return self.road_pressed(a, p);
        }
        let state = a.state;
        let sees = self.seat.player.is_none_or(|x| state.sees(x, p));
        if !sees {
            return;
        }
        let mine = |id: &Id| state.as_ship(*id).is_some() && self.seat.player.is_none_or(|x| x == state.owner(*id));
        if let Some(ship) = state.ground.region(p, 1).find_map(|q| state.ground[q].bobs.iter().copied().find(mine)) {
            return self.show(a, Topic::Ship(ship));
        }
        let there = state.thing_at(p).map(|t| t.0).filter(|id| state.as_building(*id).is_some());
        if let Some(id) = there {
            let owner = state.owner(id);
            if self.seat.player.is_none_or(|x| x == owner) {
                return self.show(a, Topic::Building(id));
            }
            if let Some(me) = self.rules(state)
                && state.hostile(me, owner)
                && state.attackable(id)
            {
                return self.show(a, Topic::Attack(id));
            }
        }
        // the second press at the same place closes its window
        let same = self.windows.iter().any(|w| w.topic == Topic::Place(p));
        let open = self.windows.iter().find(|w| w.topic.is_place()).map(|w| w.id);
        open.into_iter().for_each(|id| self.close(id));
        if !same && !(menus && open.is_none() && self.touch) {
            let id = self.open(a, Topic::Place(p));
            self.first = Some(id);
        }
    }

    /// Opens a window beside the pointer, or brings it to the front.
    pub fn show(&mut self, a: Around, topic: Topic) {
        if self.second.is_some() {
            return self.open_second(a, &topic, false);
        }
        self.windows.retain(|w| !w.topic.is_place());
        if let Some(n) = self.windows.iter().position(|w| w.topic == topic) {
            let mut w = self.windows.remove(n);
            w.minimal = false;
            self.windows.push(w);
            return;
        }
        self.open(a, topic);
    }

    /// Without a window: a road from an own flag, or a new flag.
    fn quick_order(&mut self, a: Around) {
        let Some(player) = self.rules(a.state) else { return };
        if self.road.take().is_some() {
            return;
        }
        let Some(p) = self.node(a) else { return };
        if a.state.ground.flag(p).is_some_and(|f| a.state.owner(f) == player) {
            self.begin_road(p);
        } else if a.state.ground.caps_for(player, p) & caps::FLAG != 0 {
            self.act(a, None, Act::Flag(p));
        } else {
            self.press_place(a, p);
        }
    }

    // --- Input ---

    /// What this seat's keys mean at the moment.
    pub fn contexts(&self, options: &Options) -> Vec<Context> {
        if let Some(panel) = &self.second {
            return panel.contexts(self, options);
        }
        if self.typing.is_some() {
            return vec![Context::Text, Context::Pointing, Context::Global];
        }
        let steps = match self.hints {
            Hints::Pad(_) => options.pad == PadStyle::Strategy,
            Hints::Keys => self.alone,
            Hints::None => false,
        };
        if steps && !self.windows.is_empty() {
            vec![Context::Menu, Context::Match, Context::Global]
        } else {
            vec![Context::Match, Context::Global]
        }
    }

    /// The window under a point of the view, and that point in its content.
    pub fn hit(&self, p: [f32; 2]) -> Option<(&Seen, [f32; 2])> {
        let ui = p.map(|v| v / self.k);
        let s = self.seen.iter().rev().find(|s| holds(s.rect, ui)).or(self.bar.as_ref().filter(|b| holds(b.rect, ui)))?;
        Some((s, Frame { at: s.inner, k: s.k }.local(ui)))
    }

    /// The control under a point of the view.
    pub fn item(&self, p: [f32; 2]) -> Option<(&Seen, &Placed)> {
        let (s, at) = self.hit(p)?;
        let live = |i: &&Placed| i.is_live() && holds(i.rect, at) && holds(i.clip, at);
        Some((s, s.items.iter().rev().find(live)?))
    }

    /// Something that tells more under a point of the view.
    pub fn told(&self, p: [f32; 2]) -> Option<&Placed> {
        let (s, at) = self.hit(p)?;
        s.items.iter().rev().filter(|i| holds(i.rect, at) && holds(i.clip, at)).find(|i| i.tip.is_some())
    }

    /// The same, as what it can be known by in the next picture.
    fn told_at(&self, p: [f32; 2]) -> Option<(Option<u32>, Rect)> {
        let window = self.hit(p)?.0.id;
        self.told(p).map(|i| (Some(window), i.rect))
    }

    /// Its name comes up: at once for whoever has a controller, where the pointer goes from button to
    /// button, and else when the pointer rests.
    pub fn names(&self, options: &Options) -> bool {
        !options.tips_rest || matches!(self.hints, Hints::Pad(_)) || self.told_at(self.local()).is_some_and(|on| self.rests.shows(&on))
    }

    pub fn is_pressed(&self, window: Option<u32>, i: &Placed) -> bool {
        matches!(&self.held, Some(Held::Button { window: w, rect, .. }) if *w == window && *rect == i.rect)
    }

    /// What a click does here, for pointers that show it.
    pub fn sign(&self) -> Sign {
        if let Some(panel) = &self.second {
            return panel.sign();
        }
        match &self.held {
            Some(Held::Land { .. } | Held::Turn { .. } | Held::Map { .. } | Held::World { .. }) => Sign::Scroll,
            Some(_) => Sign::Hand,
            _ if self.road.is_some() => Sign::Road,
            _ => Sign::Arrow,
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.held.is_some() || self.second.as_ref().is_some_and(|p| p.is_dragging())
    }

    /// All controls in pixels of the window, for a controller's pointer. (In the windows of Settlers II it
    /// walks by itself.)
    pub fn targets(&self) -> Vec<Rect> {
        let mut all = Vec::new();
        for (n, s) in self.seen.iter().enumerate().map(|(n, s)| (n, s)).chain(self.bar.iter().map(|b| (usize::MAX, b))) {
            let f = Frame { at: s.inner, k: s.k };
            for i in s.items.iter().filter(|i| i.act.is_some()) {
                let r = f.rect(meet(i.rect, i.clip));
                let middle = [r[0] + r[2] / 2.0, r[1] + r[3] / 2.0];
                // behind another window?
                let hidden = r[2] <= 0.0 || r[3] <= 0.0 || (n != usize::MAX && self.seen[n + 1..].iter().any(|o| holds(o.rect, middle)));
                if !hidden {
                    all.push([r[0] * self.k + self.area.x as f32, r[1] * self.k + self.area.y as f32, r[2] * self.k, r[3] * self.k]);
                }
            }
        }
        all
    }

    pub fn pointer_moved(&mut self, a: Around, x: f32, y: f32) {
        if self.second.is_some() {
            self.with_second(a, |panel, place, h| panel.pointer_moved(place, h, x, y));
            return;
        }
        self.pointer = (x, y);
        let ui = self.local().map(|v| v / self.k);
        match &mut self.held {
            Some(Held::Land { last, follows, .. }) => {
                let (from, follows) = (std::mem::replace(last, (x, y)), *follows);
                self.drag_land(a, from, follows, 1.0);
            }
            Some(Held::Turn { last, moved, .. }) => {
                let from = std::mem::replace(last, (x, y));
                *moved |= from != (x, y);
                self.turn(a, [x - from.0, y - from.1]);
            }
            Some(Held::Window { id, grab }) => {
                let (id, at) = (*id, [ui[0] - grab[0], ui[1] - grab[1]]);
                if let Some(w) = self.window(Some(id)) {
                    w.at = Some(at);
                }
            }
            Some(Held::Knob { id, grab }) => {
                let (id, grab) = (*id, *grab);
                self.drag_knob(id, ui[1], grab);
            }
            Some(Held::List { id, last }) => {
                let by = *last - ui[1];
                *last = ui[1];
                let id = *id;
                self.scroll(id, by);
            }
            Some(Held::Map { id }) => {
                let id = *id;
                self.look_on_map(a, id);
            }
            Some(Held::World { id, last }) => {
                let by = [last.0 - x, last.1 - y];
                *last = (x, y);
                let id = *id;
                if let Some(w) = self.worlds.get_mut(&id) {
                    w.follow = None;
                    w.eye.scroll(a.land, self.k, by);
                }
            }
            Some(Held::Button { .. }) | None => {}
        }
    }

    fn drag_knob(&mut self, id: u32, y: f32, grab: f32) {
        let Some(s) = self.seen.iter().find(|s| s.id == id) else { return };
        let area = s.scroll.area.unwrap_or_default();
        let way = area[3] - knob(&s.scroll)[3];
        let top = (y - s.inner[1]) / s.k - grab - area[1];
        let most = s.scroll.most;
        if let Some(w) = self.window(Some(id)).filter(|_| way > 0.0) {
            w.scroll.offset = (top / way * most).clamp(0.0, most);
        }
    }

    fn scroll(&mut self, id: u32, by: f32) {
        let Some(most) = self.seen.iter().find(|s| s.id == id).map(|s| s.scroll.most) else { return };
        if let Some(w) = self.window(Some(id)) {
            w.scroll.offset = (w.scroll.offset + by).clamp(0.0, most);
        }
    }

    /// Shows the place on the small map that the pointer is at.
    fn look_on_map(&mut self, a: Around, id: u32) {
        let Some(s) = self.seen.iter().find(|s| s.id == id) else { return };
        let Some(map) = s.items.iter().find(|i| matches!(i.kind, Kind::Map(_))) else { return };
        let at = Frame { at: s.inner, k: s.k }.local(self.local().map(|v| v / self.k));
        let size = a.state.ground.size;
        let part = |i: usize| ((at[i] - map.rect[i]) / map.rect[2 + i]).clamp(0.0, 0.999);
        let p = Pt::new((part(0) * f32::from(size.w)) as u16, (part(1) * f32::from(size.h)) as u16);
        self.eye.look_at(a.land, p);
    }

    pub fn input(&mut self, a: Around, input: Input) {
        if self.second.is_some() {
            self.with_second(a, |panel, place, h| panel.input(place, h, input));
            return;
        }
        // while a script shows something only the game itself can be left or stopped
        let own = |t: &Topic| matches!(t, Topic::MainMenu | Topic::Sure(_) | Topic::Story(_));
        let free = matches!(input.action, Do::Cancel | Do::GameMenu | Do::Pause) || input.context == Context::Global || input.phase == Phase::Up;
        let menus = self.windows.iter().any(|w| own(&w.topic));
        if !free && !menus && guide::is_busy(a.state, self, a.mode) {
            return;
        }
        match input.context {
            Context::Text => self.input_text(input),
            Context::Menu => self.input_menu(a, input),
            Context::Global if input.phase == Phase::Down => match input.action {
                Do::Fullscreen => self.out.push(Out::Fullscreen),
                Do::Screenshot => self.out.push(Out::Screenshot),
                Do::Report => self.act(a, None, Act::Report),
                _ => {}
            },
            _ => self.input_match(a, input),
        }
    }

    pub(crate) fn input_text(&mut self, input: Input) {
        if input.phase == Phase::Up {
            return;
        }
        match input.action {
            Do::Confirm if self.typing.as_ref().is_some_and(|t| t.name.is_some()) => self.write_down(),
            Do::Confirm => {
                if let Some(typing) = self.typing.take()
                    && !typing.text.trim().is_empty()
                {
                    let seat = self.number;
                    self.out.push(Out::Say { seat, text: typing.text.trim().to_string(), team: typing.team });
                }
            }
            Do::Cancel | Do::Back => self.typing = None,
            Do::DeleteLetter => _ = self.typing.as_mut().and_then(|t| t.text.pop()),
            _ => {}
        }
    }

    pub fn typed(&mut self, a: Around, text: &str) {
        if let Some(typing) = &mut self.typing {
            let room = typing.most().saturating_sub(typing.text.chars().count());
            typing.text.extend(text.chars().take(room));
        } else {
            self.with_second(a, |panel, place, h| panel.typed(place, h, text));
        }
    }

    /// What the keyboard of the system says besides letters. (Everything is written at the end here.)
    pub fn entered(&mut self, a: Around, what: Entry) {
        if self.second.is_some() {
            self.with_second(a, |panel, place, h| panel.entered(place, h, what));
            return;
        }
        if let Some(act) = what.act() {
            return self.input(a, act);
        }
        if what == Entry::Closed {
            // (a name that was changed holds, as if somebody had pressed something else)
            self.write_down();
            self.put_aside();
        }
    }

    /// Begins a line for the others, or goes on with the one that was put aside.
    pub fn write(&mut self, team: bool) {
        self.write_down();
        self.turns += 1;
        self.typing = Some(Typing { text: std::mem::take(&mut self.draft), team, name: None });
    }

    /// Puts the line aside that somebody writes: it waits for the next time.
    pub fn put_aside(&mut self) {
        if let Some(t) = self.typing.take_if(|t| t.name.is_none()) {
            self.draft = t.text;
        }
    }

    /// The field that the keyboard of the system is for. It is shown at the top then, where nothing
    /// covers it ([`crate::overlay`]).
    pub fn entry(&self) -> Option<Field> {
        if let Some(panel) = &self.second {
            return panel.field();
        }
        let t = self.typing.as_ref()?;
        let id = (self.number as u64) << 40 | u64::from(self.turns);
        Some(Field { id, text: t.text.clone(), most: t.most(), ..Field::default() })
    }

    /// The pointer jumps from control to control.
    fn input_menu(&mut self, a: Around, input: Input) {
        let way = match input.action {
            Do::Up => [0.0, -1.0],
            Do::Down => [0.0, 1.0],
            Do::Left => [-1.0, 0.0],
            Do::Right => [1.0, 0.0],
            Do::Confirm if input.phase == Phase::Down => return self.press(a, false),
            Do::Confirm if input.phase == Phase::Up => return self.release(a),
            Do::Extra if input.phase == Phase::Down => return self.press_other(a),
            Do::Back if input.phase == Phase::Down => return self.back(a),
            Do::PreviousTab | Do::NextTab if input.phase == Phase::Down => {
                return self.next_tab(if input.action == Do::NextTab { 1 } else { -1 });
            }
            _ => return self.input_match(a, input),
        };
        if !matches!(input.phase, Phase::Down | Phase::Repeat) {
            return;
        }
        let here = [self.pointer.0, self.pointer.1];
        let far = |r: &Rect| {
            let by = [r[0] + r[2] / 2.0 - here[0], r[1] + r[3] / 2.0 - here[1]];
            let along = by[0] * way[0] + by[1] * way[1];
            let beside = (by[0] * way[1]).abs() + (by[1] * way[0]).abs();
            (along > 2.0).then_some(along + beside * 2.0)
        };
        let all = self.targets();
        let next = all.iter().filter_map(|r| Some((far(r)?, r))).min_by(|a, b| a.0.total_cmp(&b.0));
        match next {
            Some((_, r)) => self.warp = Some((r[0] + r[2] / 2.0, r[1] + r[3] / 2.0)),
            None => {
                // the rest of a list
                let id = self.hit(self.local()).map(|h| h.0.id);
                id.into_iter().for_each(|id| self.scroll(id, way[1] * 60.0));
            }
        }
    }

    fn next_tab(&mut self, by: i32) {
        let Some(s) = self.seen.last() else { return };
        let tabs = s.items.iter().filter(|i| matches!(i.kind, Kind::Tab { .. })).count() as i32;
        let id = s.id;
        if let Some(w) = self.window(Some(id)).filter(|_| tabs > 1) {
            w.tab = (w.tab as i32 + by).rem_euclid(tabs) as usize;
            w.scroll.offset = 0.0;
        }
    }

    /// Ends a road, or closes the topmost window. `false`: there was nothing.
    fn close_one(&mut self) -> bool {
        if self.road.is_some() && !self.windows.iter().any(|w| matches!(w.topic, Topic::RoadPlace { .. })) {
            self.road = None;
            return true;
        }
        match self.windows.iter().rev().find(|w| !w.pinned && !matches!(w.topic, Topic::Story(_) | Topic::Asked)).map(|w| w.id) {
            Some(id) => {
                self.close(id);
                true
            }
            None => false,
        }
    }

    fn back(&mut self, a: Around) {
        if guide::waits(self, a.state).is_some() {
            return self.key(a, Do::Cancel);
        }
        let keys = !matches!(self.hints, Hints::Pad(_));
        if !self.close_one() && keys {
            self.toggle(a, Topic::MainMenu);
        }
    }

    /// The main button goes down. `touch`: a finger.
    fn press(&mut self, a: Around, touch: bool) {
        self.held = None;
        let local = self.local();
        let ui = local.map(|v| v / self.k);
        let writes = self.typing.as_ref().and_then(|t| t.name).map(|n| Act::Write(n.0));
        if writes.is_some() {
            if self.item(local).is_some_and(|(_, i)| i.act == writes) {
                return;
            }
            self.write_down();
        }
        // first the story, then the rest
        let story = guide::waits(self, a.state);
        if story.is_some() && self.hit(local).map(|(s, _)| s.id) != story {
            return;
        }
        let Some((s, at)) = self.hit(local) else {
            return self.node(a).into_iter().for_each(|p| self.press_place(a, p));
        };
        let (id, rect, framed) = (s.id, s.rect, s.framed);
        let is_bar = self.bar.as_ref().is_some_and(|b| std::ptr::eq(b, s));
        let title = framed && ui[1] < rect[1] + 20.0;
        let corner = ((rect[0] + rect[2] - ui[0]) / 20.0) as u32;
        let item = self.item(local).map(|(_, i)| i.clone());
        let on_knob = s.scroll.most > 0.0 && holds(knob(&s.scroll), at);
        let on_list = s.scroll.most > 0.0 && s.scroll.area.is_some_and(|r| holds(r, at));
        let grab = at[1] - knob(&s.scroll)[1];
        let bar = s.scroll.area.filter(|r| on_list && at[0] > r[0] + r[2] - crate::node::BAR);
        if !is_bar {
            if let Some(n) = self.windows.iter().position(|w| w.id == id) {
                let w = self.windows.remove(n);
                self.windows.push(w);
                let s = self.seen.iter().position(|s| s.id == id).map(|n| self.seen.remove(n));
                self.seen.extend(s);
            }
            self.windows.retain(|w| !w.topic.is_menu() || w.id == id);
        }
        if title && corner < 3 {
            let tale = self.windows.iter().find(|w| w.id == id).and_then(|w| match w.topic {
                Topic::Story(n) => Some(n),
                _ => None,
            });
            match corner {
                0 if tale.is_some() => self.act(a, Some(id), Act::Told { tale: tale.unwrap_or(0), leave: false }),
                // (a question stays; its title leads back to it)
                0 if !self.windows.iter().any(|w| w.id == id && w.topic == Topic::Asked) => self.close(id),
                0 | 1 => self.window(Some(id)).into_iter().for_each(|w| w.minimal = !w.minimal),
                _ => self.window(Some(id)).into_iter().for_each(|w| w.pinned = !w.pinned),
            }
            return;
        }
        if on_knob {
            self.held = Some(Held::Knob { id, grab });
            return;
        }
        if let Some(r) = bar {
            // a page further
            let way = if grab < 0.0 { -1.0 } else { 1.0 };
            return self.scroll(id, way * r[3] * 0.9);
        }
        match item {
            Some(i) if matches!(i.kind, Kind::Map(_)) => {
                self.held = Some(Held::Map { id });
                self.look_on_map(a, id);
            }
            Some(i) if matches!(i.kind, Kind::World(_)) => {
                if touch {
                    self.held = Some(Held::World { id, last: self.pointer });
                } else {
                    self.press_world(a, id, i.rect);
                }
            }
            Some(i) => {
                let act = if self.ctrl { i.ctrl.or(i.act) } else if self.shift { i.shift.or(i.act) } else { i.act };
                let Some(act) = act else { return };
                let window = Some(id).filter(|_| !is_bar);
                if i.repeat {
                    self.out.push(click(self.number));
                    self.act(a, window, act.clone());
                }
                let next = i.repeat.then_some(a.clock + REPEAT.0);
                self.held = Some(Held::Button { window, act, rect: i.rect, next });
            }
            None if touch && on_list => self.held = Some(Held::List { id, last: ui[1] }),
            None if framed || !is_bar => self.held = Some(Held::Window { id, grab: [ui[0] - rect[0], ui[1] - rect[1]] }),
            None => {}
        }
    }

    /// A place in an observation window.
    fn press_world(&mut self, a: Around, id: u32, rect: Rect) {
        let Some(s) = self.seen.iter().find(|s| s.id == id) else { return };
        let r = Frame { at: s.inner, k: s.k }.rect(rect).map(|v| v * self.k);
        let local = self.local();
        let Some(w) = self.worlds.get(&id) else { return };
        let p = node_at(a.land, &w.eye.camera(self.k), (r[2] as u32, r[3] as u32), [local[0] - r[0], local[1] - r[1]]);
        self.press_place(a, p);
    }

    fn release(&mut self, a: Around) {
        if let Some(Held::Button { window, act, rect, next: None }) = self.held.take() {
            let there = self.item(self.local()).filter(|(_, i)| i.rect == rect);
            if there.is_some() {
                self.out.push(click(self.number));
                self.act(a, window, act);
            }
        }
    }

    /// The other button: what a control does with the control key, or an order at once.
    fn press_other(&mut self, a: Around) {
        let local = self.local();
        if guide::waits(self, a.state).is_some() {
            return;
        }
        if self.hit(local).is_some() {
            let found = self.item(local).and_then(|(s, i)| Some((s.id, i.ctrl.clone()?)));
            if let Some((id, act)) = found {
                self.out.push(click(self.number));
                self.act(a, Some(id), act);
            }
        } else if a.options.quick_orders {
            self.quick_order(a);
        }
    }

    /// Where the hand began to drag the land, if it does.
    pub fn drags_map(&self) -> Option<(f32, f32)> {
        if let Some(panel) = &self.second {
            return panel.drags_map().filter(|_| !self.touch);
        }
        match self.held {
            Some(Held::Land { origin, .. } | Held::Turn { origin, .. }) if !self.touch => Some(origin),
            _ => None,
        }
    }

    fn begin_drag(&mut self, a: Around) {
        let local = self.local();
        let hit = self.hit(local).map(|(s, at)| (s.id, s.scroll.most > 0.0 && s.scroll.area.is_some_and(|r| holds(r, at))));
        let world = self.item(local).is_some_and(|(_, i)| matches!(i.kind, Kind::World(_)));
        self.held = match hit {
            Some((id, _)) if world => Some(Held::World { id, last: self.pointer }),
            Some((id, true)) if self.touch => Some(Held::List { id, last: local[1] / self.k }),
            Some(_) if self.touch => return self.press(a, true),
            Some(_) => None,
            None => {
                let follows = self.touch || a.options.drag == Drag::Land;
                Some(Held::Land { last: self.pointer, origin: self.pointer, follows })
            }
        };
    }

    fn input_match(&mut self, a: Around, input: Input) {
        let (down, up) = (input.phase == Phase::Down, input.phase == Phase::Up);
        match input.action {
            Do::Select | Do::Click if down => self.press(a, false),
            Do::Select | Do::Click if up => self.release(a),
            Do::Order | Do::RightClick if down => self.press_other(a),
            Do::DragMap if down => self.begin_drag(a),
            Do::DragMap if up => self.held = None,
            Do::TurnMap if down => {
                self.begin_drag(a);
                if let Some(Held::Land { last, origin, .. }) = self.held {
                    self.held = Some(Held::Turn { last, origin, moved: false });
                }
            }
            Do::TurnMap if up => {
                // (only pressed: back to how the flat picture shows it)
                if let Some(Held::Turn { moved: false, .. }) = self.held.take() {
                    self.straighten(a);
                }
            }
            Do::Walk if down => self.stand(a),
            Do::TurnLeft | Do::TurnRight | Do::TiltUp | Do::TiltDown if input.phase == Phase::Step => self.turn_step(a, input),
            Do::ZoomIn | Do::ZoomOut | Do::ListUp | Do::ListDown => {
                let more = matches!(input.action, Do::ZoomIn | Do::ListUp);
                let list = matches!(input.action, Do::ListUp | Do::ListDown);
                self.wheel(a, input, if more { 1.0 } else { -1.0 }, list);
            }
            Do::Chat | Do::TeamChat if down && a.mode.chat => self.write(input.action == Do::TeamChat),
            Do::Draw if down => self.draws = true,
            Do::Draw if up => {
                self.draw_on(a);
                self.draws = false;
                self.out.push(Out::Drawn { seat: self.number });
            }
            action if down => self.key(a, action),
            _ => {}
        }
    }

    /// For every picture: what somebody draws goes on to where the pointer is.
    pub fn draw_on(&mut self, a: Around) {
        if self.draws && !self.covers(self.local()) {
            self.signal_here(a, Do::Draw);
        }
    }

    /// The building whose window is open, and all of its kind and owner.
    fn alike(&self, state: &State) -> Option<(Id, Vec<Id>)> {
        let open = self.windows.iter().rev().find_map(|w| if let Topic::Building(id) = w.topic { Some(id) } else { None })?;
        let (kind, owner) = (state.as_building(open)?.kind, state.owner(open));
        let same = |id: &Id| state.as_building(*id).is_some_and(|b| b.kind == kind) && state.owner(*id) == owner;
        Some((open, state.things().map(|(id, _)| id).filter(same).collect()))
    }

    /// Where a window lies, in pixels of the whole one.
    pub fn on_screen(&self, window: u32) -> Option<[f32; 4]> {
        let [x, y, w, h] = self.seen.iter().find(|s| s.id == window)?.rect.map(|v| v * self.k);
        Some([self.area.x as f32 + x, self.area.y as f32 + y, w, h])
    }

    /// The kind of the building whose window is open, by its name in the data.
    pub fn open_kind(&self, state: &State) -> Option<String> {
        if let Some(panel) = &self.second {
            return panel.open_kind(state);
        }
        let (id, _) = self.alike(state)?;
        Some(state.data.buildings[state.as_building(id)?.meant().index()].object.name.clone())
    }

    /// From the open window of a building to that of another one of its kind.
    fn next_building(&mut self, a: Around, back: bool) {
        let Some((open, all)) = self.alike(a.state) else { return };
        let here = all.iter().position(|id| *id == open).unwrap_or(0);
        let next = all[(here + if back { all.len() - 1 } else { 1 }) % all.len()];
        let Some(at) = a.state.as_building(next).map(|b| b.at).filter(|_| next != open) else { return };
        let window = self.windows.iter().find(|w| w.topic == Topic::Building(open)).map(|w| w.id);
        window.into_iter().for_each(|id| self.close(id));
        self.eye.jump(a.land, at);
        self.show(a, Topic::Building(next));
    }

    /// The building whose window is open stops or goes on, or all of its kind do the same.
    fn stop_work(&mut self, a: Around, every: bool) {
        let Some((open, all)) = self.alike(a.state) else { return };
        let stopped = |id: Id| Some(a.state.as_building(id)?.production()?.stopped);
        let Some(now) = stopped(open).filter(|_| self.rules(a.state) == Some(a.state.owner(open))) else { return };
        for building in all.into_iter().filter(|id| (every || *id == open) && stopped(*id) == Some(now)) {
            self.order(Order::Stop { building, on: !now });
        }
    }

    fn key(&mut self, a: Around, action: Do) {
        if let Some(id) = guide::waits(self, a.state) {
            // (nothing else happens before it is read)
            let tale = a.state.script.as_ref().and_then(|s| s.tale.as_ref()).map_or(0, |t| t.number);
            match action {
                Do::Cancel | Do::Chat | Do::TeamChat | Do::BuildingSites => self.act(a, Some(id), Act::Told { tale, leave: false }),
                Do::GameMenu => self.toggle(a, Topic::MainMenu),
                _ => {}
            }
            return;
        }
        // (the key that has asked is a yes, too)
        let sure = |w: &Window| matches!(w.topic, Topic::Sure(crate::act::Sure::Load(_))) && !w.minimal;
        if let Some(id) = self.windows.iter().find(|w| sure(w)).map(|w| w.id)
            && matches!(action, Do::Chat | Do::TeamChat | Do::QuickLoad)
        {
            self.close(id);
            return self.out.push(Out::LoadNow);
        }
        let topic = match action {
            Do::Cancel => return self.back(a),
            Do::GameMenu => Topic::MainMenu,
            Do::Pause => return self.act(a, None, Act::Pause),
            Do::Faster if !a.mode.network => return self.act(a, None, Act::Faster),
            Do::Slower if !a.mode.network => return self.act(a, None, Act::Slower),
            Do::NormalSpeed if !a.mode.network => return self.out.push(Out::Speed(1.0)),
            Do::ZoomReset => return self.act(a, None, Act::ZoomReset),
            Do::Ping | Do::PingAttack | Do::PingDefend => {
                if self.hit(self.local()).is_none() {
                    self.signal_here(a, action);
                }
                return;
            }
            Do::NextOfKind | Do::PreviousOfKind => return self.next_building(a, action == Do::PreviousOfKind),
            Do::StopWork | Do::StopWorkOfKind => return self.stop_work(a, action == Do::StopWorkOfKind),
            Do::RepeatBuilding => {
                let kind = self.placed.filter(|_| self.hit(self.local()).is_none());
                if let Some((kind, at)) = kind.zip(self.node(a)) {
                    self.order(Order::Build { at, kind });
                }
                return;
            }
            Do::GoHome => {
                let home = home(a.state, self.seat.player);
                return home.into_iter().for_each(|p| self.eye.jump(a.land, p));
            }
            Do::BuildingSites => return self.act(a, None, Act::Toggle(crate::act::Switch::Places)),
            Do::MinimapView => Topic::SmallMap,
            Do::Numbers => {
                self.no_numbers = !self.no_numbers;
                return;
            }
            Do::Messages if self.seat.player.is_some() => Topic::Messages,
            Do::GoodsMenu => Topic::Stock,
            Do::Statistics => Topic::Statistics,
            Do::QuickSave => return self.out.push(Out::Save),
            Do::SwitchLook if !a.options.look_switch.is_empty() => return self.out.push(Out::SwitchLook),
            Do::ChooseSize | Do::NextSize | Do::PreviousSize => return self.out.push(Out::Display(action)),
            Do::RelationColours => return self.out.push(Out::RelationColours),
            Do::Chains if a.options.chains.is_some() => {
                let open = self.alike(a.state).and_then(|(id, _)| a.state.as_building(id));
                return self.act(a, None, Act::Chains(open.map(|b| b.meant())));
            }
            Do::Standing if a.options.standing.is_some() => return self.out.push(Out::Standing),
            Do::QuickLoad if !a.mode.network => return self.out.push(Out::Load),
            other => match a.keys.own(other) {
                Some(Own::LastPlace) => return self.eye.back(),
                Some(Own::MainMenu) => Topic::MainMenu,
                Some(Own::Names) => return self.act(a, None, Act::Toggle(crate::act::Switch::Names)),
                Some(Own::Status) => return self.act(a, None, Act::Toggle(crate::act::Switch::Status)),
                Some(Own::Levels) => return self.act(a, None, Act::Toggle(crate::act::Switch::Soldiers)),
                Some(Own::WareNumbers) => Topic::WareStatistics,
                Some(Own::BuildingNumbers) => Topic::BuildingStatistics,
                Some(Own::SoldierNumbers) => Topic::SoldierStatistics,
                Some(Own::Objectives) => Topic::Objectives,
                Some(Own::Players) => Topic::Players,
                Some(Own::Help) if a.options.help.is_some() => return self.act(a, None, Act::Help),
                Some(Own::Help) => Topic::Encyclopedia,
                Some(Own::SkipMinute) if !a.mode.network => return self.out.push(Out::SkipMinute),
                Some(Own::SkipMinute) => return,
                Some(Own::Quit) if a.options.client_asks => return self.out.push(Out::AskToLeave),
                Some(Own::Quit) => Topic::Sure(crate::act::Sure::Leave),
                Some(Own::NewsPlace) => {
                    let all = self.seat.player.map(|p| &a.state.players[usize::from(p)].messages);
                    let last = all.and_then(|m| m.iter().rev().find_map(|m| m.at));
                    return self.signal.take().or(last).into_iter().for_each(|p| self.eye.jump(a.land, p));
                }
                None => return,
            },
        };
        self.toggle(a, topic);
    }

    fn wheel(&mut self, a: Around, input: Input, way: f32, list: bool) {
        if input.phase != Phase::Step {
            return;
        }
        let local = self.local();
        if let Some((s, _)) = self.hit(local) {
            let id = s.id;
            let world = self.item(local).is_some_and(|(_, i)| matches!(i.kind, Kind::World(_)));
            if world && let Some(w) = self.worlds.get_mut(&id) {
                w.eye.zoom = (w.eye.zoom * 1.15f32.powf(way)).clamp(a.options.zoom.0, a.options.zoom.1);
                return;
            }
            return self.scroll(id, -way * input.amount.abs().max(1.0) * 40.0);
        }
        if !list {
            self.zoom(a, 1.15f32.powf(way * input.amount.abs()));
        }
    }

    /// The smallest and the largest size of the land.
    fn zooms(&self, a: Around) -> (f32, f32) {
        let (low, high) = a.options.zoom;
        if !a.options.free_zoom {
            return (low, high);
        }
        (wusel_gpu::farthest(low, self.near, self.area.size(), a.land.extent()), high)
    }

    pub(crate) fn zoom(&mut self, a: Around, by: f32) {
        let (low, high) = self.zooms(a);
        let zoom = (self.eye.zoom * by).clamp(low, high);
        // (as good as 1 is 1, where the pictures are sharp)
        let zoom = if (zoom - 1.0).abs() < 0.04 { 1.0 } else { zoom };
        let [x, y] = self.local();
        // (two fingers hold what is between them)
        let at = match self.touch || a.options.zoom_to_pointer {
            true => [x - self.area.w as f32 / 2.0, y - self.area.h as f32 / 2.0],
            false => [0.0; 2],
        };
        self.zoom_land(a, zoom, by, at);
    }

    /// The land as large as its pictures are.
    pub(crate) fn zoom_usual(&mut self, a: Around) {
        self.zoom_land(a, 1.0, 1.0 / self.eye.zoom, [0.0; 2]);
    }

    /// With every picture: held keys, sticks and buttons. `turn`: of those that turn the view in 3D.
    pub fn glide(&mut self, a: Around, scroll: (f32, f32), zoom: f32, turn: (f32, f32), dt: f32, only: bool) {
        let options = a.options;
        let (mut x, mut y) = scroll;
        self.swing(a, turn, dt);
        let mouse = self.hints == Hints::None && !self.touch && !self.walks(a);
        if options.edge_scroll && only && mouse && !self.outside && !self.is_dragging() && !a.mode.paused {
            let [px, py] = self.local();
            let edge = |at: f32, size: u32| (at >= size as f32 - EDGE) as i8 - (at < EDGE) as i8;
            x += edge(px, self.area.w) as f32;
            y += edge(py, self.area.h) as f32;
        }
        if (x, y) != (0.0, 0.0) {
            let way = options.scroll_speed * self.near * dt;
            self.steer(a, [x, y].map(|v| v.clamp(-1.0, 1.0)), way, dt);
        }
        if zoom != 0.0 {
            self.zoom(a, (zoom * dt * 1.5).exp());
        }
        let again = match &mut self.held {
            Some(Held::Button { window, act, rect, next: Some(next) }) if *next <= a.clock => {
                *next = a.clock + REPEAT.1;
                Some((*window, act.clone(), *rect))
            }
            _ => None,
        };
        if let Some((window, _, rect)) = again {
            // what it does now: numbers have changed since
            let now = self.item(self.local()).filter(|(_, i)| i.rect == rect).and_then(|(_, i)| i.act.clone());
            now.into_iter().for_each(|act| self.act(a, window, act));
        }
        self.lines.retain(|l| l.until > a.clock);
        let on = self.told_at(self.local()).filter(|_| self.held.is_none());
        self.rests.look(on, self.pointer, a.clock);
        self.follow(a);
    }

    /// Observation windows go after the people they follow.
    fn follow(&mut self, a: Around) {
        for w in self.worlds.values_mut() {
            let Some(id) = w.follow else { continue };
            match a.state.as_worker(id).and_then(|_| whereabouts(a, id)) {
                Some(at) => w.eye.center = at,
                None => w.follow = None,
            }
        }
        self.shown.following = self.worlds.iter().filter(|w| w.1.follow.is_some()).map(|w| *w.0).collect();
    }

    /// At the end of a frame the mouse goes back to where it began to move the view.
    pub fn end_frame(&mut self, can_warp: bool) {
        if let Some(panel) = &mut self.second
            && can_warp
            && !self.touch
            && let Some(origin) = panel.back_to_origin()
        {
            (self.pointer, self.warp) = (origin, Some(origin));
        }
        if let Some(Held::Land { last, origin, .. } | Held::Turn { last, origin, .. }) = &mut self.held
            && can_warp
            && !self.touch
            && *last != *origin
        {
            *last = *origin;
            self.pointer = *origin;
            self.warp = Some(*origin);
        }
    }
}

pub(crate) fn click(seat: usize) -> Out {
    Out::Sound(crate::out::Heard::plain("sound/click", seat))
}

pub(crate) fn meet(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a[0].max(b[0]), a[1].max(b[1]));
    let (r, u) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    [x, y, (r - x).max(0.0), (u - y).max(0.0)]
}

pub(crate) fn node_at(land: &Land, camera: &wusel_gpu::Camera, size: (u32, u32), at: [f32; 2]) -> Pt {
    let (x, y) = land.node_at(view::land_at(camera, size, at));
    land.size.wrap(x, y)
}

/// The first warehouse of a player, or of the first one who has any.
pub(crate) fn home(state: &State, player: Option<u8>) -> Option<Pt> {
    let mut all = state.things().filter_map(|(id, t)| {
        let b = state.as_building(id)?;
        b.warehouse().map(|_| (t.owner, b.at))
    });
    match player {
        Some(p) => all.find(|h| h.0 == p).map(|h| h.1),
        None => all.next().map(|h| h.1),
    }
}

/// Does a road lead to this flag or over this place?
pub(crate) fn is_joined(state: &State, flag: Pt) -> bool {
    let there = state.ground.flag(flag).and_then(|f| state.as_flag(f));
    let on_road = matches!(state.thing_at(flag).and_then(|t| state.thing(t.0)).map(|t| &t.what), Some(What::Road(_)));
    on_road || there.is_some_and(|f| f.roads.iter().any(Option::is_some))
}

/// Where somebody is, in pixels of the land.
fn whereabouts(a: Around, id: Id) -> Option<[f32; 2]> {
    let at = match &a.state.thing(id)?.what {
        What::Bob(b) => b.at,
        _ => return None,
    };
    Some(a.land.place(at.x.into(), at.y.into()))
}

/// Who walks nearest to the middle of an observation window.
pub(crate) fn nearest_person(a: Around, eye: &Eye) -> Option<Id> {
    let (x, y) = a.land.node_at(eye.center);
    let middle = a.land.size.wrap(x, y);
    let ground = &a.state.ground;
    let around = ground.region(middle, 6);
    let all = around.flat_map(|p| ground[p].bobs.iter().map(move |b| (p, *b)));
    let people = all.filter(|(_, b)| a.state.as_worker(*b).is_some());
    people.min_by_key(|(p, _)| ground.distance(middle, *p)).map(|b| b.1)
}

pub use wusel_input::speed::next as speed;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_size_of_the_interface() {
        for (usual, times, view, is) in [
            (1.25, 1.0, (1920, 1080), 1.25),
            (1.25, 0.75, (1920, 1080), 1.0),
            (1.25, 1.5, (1920, 1080), 1.75),
            (1.25, 2.0, (1920, 1080), 1.75),
            (1.0, 0.75, (1280, 720), 0.75),
            (0.5, 0.75, (640, 400), 0.5),
            (2.5, 2.0, (3840, 2160), 3.5),
        ] {
            assert_eq!(super::sized(usual, times, view), is, "{times} times {usual} in {view:?}");
        }
    }

    #[test]
    fn speeds() {
        assert_eq!(speed(1.0, true), 2.0);
        assert_eq!(speed(1.0, false), 0.5);
        assert_eq!(speed(60.0, true), 60.0);
    }

    #[test]
    fn a_road_can_be_shortened() {
        let p = |n: u16| Pt::new(n, 0);
        let mut road = Road { dirs: vec![Dir::E; 4], nodes: (0..5).map(p).collect(), water: None };
        assert!(!road.cut(p(9)));
        assert!(road.cut(p(2)));
        assert_eq!((road.end(), road.dirs.len()), (p(2), 2));
        assert!(road.cut(p(0)));
        assert_eq!((road.nodes.len(), road.dirs.len()), (1, 0));
    }
}

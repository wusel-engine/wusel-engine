// SPDX-License-Identifier: GPL-3.0-or-later

//! One person at the screen: their part of the window, their windows, what
//! their keys, controller or fingers do.

use crate::camera::Eye;
use crate::layout::Area;
use crate::names;
use crate::options::{Drag, PadStyle, Places};
use crate::out::Out;
use crate::shared::{Shared, Viewpoint};
use std::collections::{HashMap, VecDeque};
use wusel_formats_s2::content::Building;
use wusel_drawings::pointers::Sign;
use wusel_input::action::{Action as Do, Context};
use wusel_input::entry::{self, Entry, Field};
use wusel_input::hints::Hints;
use wusel_input::mapper::{Act as Input, Phase};
use wusel_input::touch;
use wusel_s2::State;
use wusel_s2::arena::ObjId;
use wusel_ui_s2::game::{Action, Game, Inside, Point, Road};
use wusel_ui_s2::geom::Rect;
use wusel_ui_s2::input::{Button, Event, Key, Way};
use wusel_ui_s2::item::{Act, Item, Kind, row_height};
use wusel_ui_s2::window::Window;
use wusel_ui_s2::{Seat as Screen, Ui};
use wusel_view_3d::pick::Sight;
use wusel_view_3d::pose::{Pose, Site};
use wusel_view_s2::scene::Land;
use wusel_view_s2::view;

/// Somebody at this screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// Number in the state, from 0; two seats may have the same. Nothing:
    /// they watch and see everything.
    pub player: Option<u8>,
    pub name: String,
}

/// An observation window's part of the world.
pub struct World {
    pub eye: Eye,
    pub follow: Option<ObjId>,
}

/// What is moved with a held button or finger.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The map. `origin`: where the pointer goes back to.
    Map { last: (f32, f32), origin: (f32, f32), land: bool },
    /// The view, which turns: only in 3D.
    Turn { last: (f32, f32), origin: (f32, f32), moved: bool },
    /// Something in a window.
    Window(Button),
    /// A list, by a finger.
    List { y: f32 },
}

/// A line of text that goes away again.
pub struct Line {
    pub text: String,
    pub until: f64,
}

/// Seconds a line stays.
const LINE: f64 = 6.0;
const LINES: usize = 4;
/// Seconds until a road that was ordered is no longer shown if the rules do
/// not answer.
const ROAD_SENT: f64 = 3.0;
/// Pixels at the edge of a view that move it.
const EDGE: f32 = 3.0;
const CHAT_LENGTH: usize = 160;
/// How far the view in 3D turns and tilts for a pixel of the mouse, and somebody's head who walks there.
const TURN: [f32; 2] = [0.005, 0.004];
const HEAD: f32 = 0.0025;
/// The same for a second of a held key.
const TURNS: [f32; 2] = [1.8, 1.0];

pub struct Typing {
    pub text: String,
    pub team: bool,
}

pub struct Place {
    pub seat: Seat,
    pub viewer: usize,
    pub ui: Ui,
    pub eye: Eye,
    /// From where they look at the land in 3D, once they have: `eye` says what is in the middle.
    pose: Option<Pose>,
    pub area: Area,
    /// Pixels of the window.
    pub pointer: (f32, f32),
    /// The mouse has left the window: nobody wants to go on to the edge.
    pub outside: bool,
    /// The player's choice whether the places for buildings are marked.
    pub aid: Option<bool>,
    pub names: bool,
    pub productivity: bool,
    /// The numbers in the corner are hidden.
    pub no_numbers: bool,
    pub lines: Vec<Line>,
    pub typing: Option<Typing>,
    /// How often they have begun to write, and what they had written when the keyboard of the phone
    /// was put away.
    turns: u32,
    draft: String,
    pub worlds: HashMap<u32, World>,
    /// Ordered, but not built yet.
    pub sent: Option<(Road, f64)>,
    pub hints: Hints,
    pub touch: bool,
    /// The system has a keyboard on the screen.
    pub system_keyboard: bool,
    /// Has a keyboard but no mouse.
    pub alone: bool,
    /// Their controller is gone.
    pub lost: bool,
    /// Nobody has sat down here yet.
    pub waiting: bool,
    /// Which of the seats this is.
    pub number: usize,
    /// What the interface was last fitted to.
    sized: Option<(Area, Screen, u32)>,
    /// Pixels of the screen for one of the land at its usual size.
    pub near: u32,
    /// Nodes with marks in 3D on which one clicks, even where a house is in front of them.
    pub(crate) marked: Vec<(u16, u16)>,
    /// What parts of the map the last picture in 3D showed.
    pub(crate) parts: Vec<view::Window>,
    held: Option<Held>,
    /// The point whose window was open last, for new observation windows.
    chosen: Option<Point>,
    /// To be done by the table, in this order.
    pub todo: Vec<Action>,
    /// The place somebody has shown last, until they went there.
    pub signal: Option<(u16, u16)>,
    /// They draw on the land for the others.
    draws: bool,
    /// The building that was placed last.
    pub placed: Option<Building>,
    pub out: Vec<Out>,
    /// Where the system's pointer should be.
    pub warp: Option<(f32, f32)>,
    /// Pages of the mission's diary they have not read yet; the first one is in
    /// the window if `reading`.
    pub pages: VecDeque<usize>,
    pub reading: bool,
    /// A window was opened with the pointer; whoever has a controller goes on
    /// with its buttons.
    focus: bool,
    /// What could be attacked.
    pub targets: crate::aid::Targets,
}

/// What a seat's functions need besides the seat.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub shared: &'a Shared,
    pub state: &'a State,
    pub can_warp: bool,
}

impl Place {
    pub fn new(shared: &Shared, state: &State, seat: Seat, viewer: usize, index: usize) -> Self {
        let land = &shared.viewers[viewer].eyes.scene.land;
        let home = |p: u8| state.players.get(p as usize).and_then(|p| p.hq);
        let size = state.world.size();
        // (who has to choose a place for the castle begins at a good one)
        let new = seat.player.filter(|&p| state.wants_castle(p)).and_then(|_| state.best_castle());
        let first = new.or_else(|| seat.player.and_then(home)).or_else(|| (0..state.players.len() as u8).find_map(home));
        let start = first.map_or((size.w / 2, size.h / 2), |p| (p.x, p.y));
        let mut ui = Ui::new(shared.look.clone(), shared.options.ui, 640, 480, Screen::Desk);
        ui.border = shared.options.border;
        ui.key_help = shared.options.key_help.clone();
        Self {
            seat,
            viewer,
            ui,
            eye: Eye::new(land, start),
            pose: None,
            area: Area { x: 0, y: 0, w: 640, h: 480 },
            // In no view, so that it begins in the middle of its own.
            pointer: (-1.0, -1.0),
            outside: false,
            aid: None,
            names: false,
            no_numbers: false,
            productivity: false,
            lines: Vec::new(),
            typing: None,
            turns: 0,
            draft: String::new(),
            worlds: HashMap::new(),
            sent: None,
            hints: Hints::None,
            touch: false,
            system_keyboard: entry::SYSTEM,
            alone: false,
            lost: false,
            waiting: index > 0,
            number: index,
            sized: None,
            near: 1,
            marked: Vec::new(),
            parts: Vec::new(),
            held: None,
            chosen: None,
            todo: Vec::new(),
            signal: None,
            draws: false,
            placed: None,
            out: Vec::new(),
            warp: None,
            pages: VecDeque::new(),
            reading: false,
            focus: false,
            targets: Default::default(),
        }
    }

    pub fn land<'a>(&self, shared: &'a Shared) -> &'a Land {
        &shared.viewers[self.viewer].eyes.scene.land
    }

    /// Whether the places for buildings are marked.
    pub fn shows_places(&self, shared: &Shared) -> bool {
        self.aid.unwrap_or(match shared.options.places {
            Places::Off => false,
            Places::Touch => self.touch,
            Places::Always => true,
        })
    }

    pub fn viewpoint(&self, shared: &Shared) -> Viewpoint {
        let ((x, y), view) = self.eye.frame(self.land(shared), self.near, self.area.size());
        Viewpoint { player: self.seat.player, viewer: self.viewer, center: Point { x, y }, view, page: self.pages.front().copied() }
    }

    /// Windows one at a time and large.
    fn is_couch(&self, shared: &Shared, views: usize) -> bool {
        let far = views > 1 || self.touch || matches!(self.hints, Hints::Pad(_));
        shared.options.couch.unwrap_or(far)
    }

    pub fn place(&mut self, shared: &Shared, area: Area, views: usize) {
        let screen = if self.is_couch(shared, views) { Screen::Couch } else { Screen::Desk };
        self.near = shared.options.ui_scale.unwrap_or_else(|| self.ui.fitting_scale(area.w, area.h, screen)).max(1);
        let scale = wusel_ui_s2::Ui::sized(self.near, shared.options.panel_size, area.w, area.h);
        if self.sized.replace((area, screen, scale)) == Some((area, screen, scale)) {
            return;
        }
        self.area = area;
        self.ui.resize(area.w, area.h, screen, Some(scale));
        if !area.contains(self.pointer.0, self.pointer.1) {
            self.pointer = (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0);
        }
    }

    /// The pointer in pixels of the view.
    pub fn local(&self) -> [f32; 2] {
        [self.pointer.0 - self.area.x as f32, self.pointer.1 - self.area.y as f32]
    }

    /// What a click does here, for pointers that show it.
    pub fn sign(&self) -> Sign {
        use wusel_ui_s2::look::Part;
        match (&self.held, self.ui.cursor()) {
            (Some(Held::Map { .. } | Held::Turn { .. }), _) | (_, Part::HandScroll) => Sign::Scroll,
            (_, Part::HandDown) => Sign::Hand,
            (_, Part::HandRoad) => Sign::Road,
            _ => Sign::Arrow,
        }
    }

    /// What this seat sees of the land, in pixels of the screen.
    pub fn camera(&self) -> wusel_gpu::Camera {
        self.eye.camera(self.near)
    }

    /// The node below the pointer, or in the middle if that is in the sky.
    pub fn node(&self, shared: &Shared) -> Point {
        self.aims(shared).unwrap_or_else(|| self.viewpoint(shared).center)
    }

    /// The node below the pointer, if there is one.
    pub(crate) fn aims(&self, shared: &Shared) -> Option<Point> {
        self.node_below(shared, self.local()).map(|(x, y)| Point { x, y })
    }

    /// The node at a point of the view: none in the sky. In 3D that of a house if one points at its roof,
    /// but not for a road, which wants the ground, nor if there is a flag or a mark behind it: as in the flat
    /// picture one gets at them through the house.
    pub(crate) fn node_below(&self, shared: &Shared, at: [f32; 2]) -> Option<(u16, u16)> {
        match self.sight(shared) {
            Some(sight) => {
                let under = sight.under(at);
                let wanted = |node: &(u16, u16)| self.ui.road().is_some() || sight.has_flag(*node) || self.marked.contains(node);
                under.node.filter(|node| under.close && wanted(node)).or(under.house).or(under.node)
            }
            None => Some(view::pick_node(self.land(shared), &self.camera(), self.area.size(), at)),
        }
    }

    // --- In 3D ---

    /// Does something with the view in 3D, if that is what they see.
    fn posed<R>(&mut self, shared: &Shared, does: impl FnOnce(&mut Pose, &Site) -> R) -> Option<R> {
        let played = shared.solid(self.viewer)?;
        let land = self.land(shared);
        let (keep, walls) = (|center| land.keep(center), |at| played.walls(at));
        let site = played.site(self.camera(), self.area.size(), &keep, &walls);
        Some(does(self.pose.get_or_insert_with(|| Pose::new(&site.flat)), &site))
    }

    /// The camera in 3D, if that is what they look through.
    pub(crate) fn view(&self, shared: &Shared) -> Option<wusel_gpu3d::View> {
        let played = shared.solid(self.viewer)?;
        let land = self.land(shared);
        let (keep, walls) = (|center| land.keep(center), |at| played.walls(at));
        let site = played.site(self.camera(), self.area.size(), &keep, &walls);
        Some(self.pose.as_ref().map_or_else(|| Pose::new(&site.flat).view(&site), |pose| pose.view(&site)))
    }

    /// Are they on their feet in the land?
    pub(crate) fn walks(&self, shared: &Shared) -> bool {
        shared.solid(self.viewer).is_some() && self.pose.as_ref().is_some_and(Pose::walks)
    }

    /// What is where in their view, if they see the land in 3D.
    pub(crate) fn sight<'a>(&self, shared: &'a Shared) -> Option<Sight<'a>> {
        let view = self.view(shared)?;
        Some(shared.solid(self.viewer)?.sight(&view, self.area.size()))
    }

    /// Moves the view by pixels of the screen.
    pub fn scroll(&mut self, shared: &Shared, by: [f32; 2]) {
        match self.posed(shared, |pose, site| pose.scroll(site, by)) {
            Some(center) => self.eye.center = center,
            None => self.eye.scroll(&shared.viewers[self.viewer].eyes.scene.land, self.near, by),
        }
    }

    /// The pointer has gone on from there while it holds the map.
    fn drag(&mut self, shared: &Shared, from: (f32, f32), land: bool) {
        let to = self.local();
        let from = [from.0 - self.area.x as f32, from.1 - self.area.y as f32];
        let by = [to[0] - from[0], to[1] - from[1]];
        let held = self.posed(shared, |pose, site| {
            if pose.walks() {
                let head = if land { -HEAD } else { HEAD };
                pose.look(by[0] * head, -by[1] * head);
                return Some(site.camera.center);
            }
            land.then(|| pose.drag(site, from, to))
        });
        match held.flatten() {
            Some(center) => self.eye.center = center,
            // The original moves the view twice as far as the mouse.
            None => self.scroll(shared, by.map(|v| if land { -v } else { v * 2.0 })),
        }
    }

    /// Turns the view to the right and looks further up, for so many pixels.
    fn turn(&mut self, shared: &Shared, [right, up]: [f32; 2]) {
        self.posed(shared, |pose, _| pose.look(right * TURN[0], up * TURN[1]));
    }

    /// On their feet or from above: only in 3D.
    fn stand(&mut self, shared: &Shared) {
        if let Some(center) = self.posed(shared, |pose, site| pose.stand(site)) {
            self.eye.center = center;
        }
    }

    pub fn unsay(&mut self, text: &str) {
        self.lines.retain(|l| l.text != text);
    }

    pub fn say(&mut self, clock: f64, text: impl Into<String>) {
        let text = text.into();
        self.lines.retain(|l| l.text != text);
        self.lines.push(Line { text, until: clock + LINE });
        if self.lines.len() > LINES {
            self.lines.remove(0);
        }
    }

    // --- Input ---

    /// What this seat's keys mean at the moment.
    pub fn contexts(&self, shared: &Shared) -> Vec<Context> {
        let pad = matches!(self.hints, Hints::Pad(_));
        // (fingers and a controller have letters on the screen, or the keyboard of the system)
        let keys = !pad && !self.touch || self.ui.is_writing();
        let naming = matches!(self.ui.windows().last(), Some(Window::Save | Window::Letters)) && keys;
        if self.typing.is_some() || naming {
            return vec![Context::Text, Context::Pointing, Context::Global];
        }
        let steps = match self.hints {
            Hints::Pad(_) => shared.options.pad == PadStyle::Strategy,
            Hints::Keys => self.alone,
            Hints::None => false,
        };
        if steps && self.ui.wants_keys() {
            vec![Context::Menu, Context::Match, Context::Global]
        } else {
            vec![Context::Match, Context::Global]
        }
    }

    /// Gives something to the interface. `true`: it was for the interface.
    pub fn feed(&mut self, a: Around, event: Event) -> bool {
        self.chosen = self.ui.chosen_point().or(self.chosen);
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let reply = self.ui.event(&game, event);
        self.todo.extend(reply.actions);
        self.jump(a);
        reply.taken
    }

    /// Where the interface wants to have a mouse's pointer.
    fn jump(&mut self, a: Around) {
        let Some((x, y)) = self.ui.take_jump() else { return };
        if !a.can_warp || self.touch || self.hints != Hints::None {
            return;
        }
        let scale = self.ui.scale() as f32;
        self.pointer = (self.area.x as f32 + (x as f32 + 0.5) * scale, self.area.y as f32 + (y as f32 + 0.5) * scale);
        self.warp = Some(self.pointer);
        self.move_pointer(a);
    }

    fn move_pointer(&mut self, a: Around) {
        let [x, y] = self.local();
        self.feed(a, Event::Moved { x, y });
    }

    pub fn pointer_moved(&mut self, a: Around, x: f32, y: f32) {
        self.pointer = (x, y);
        match &mut self.held {
            Some(Held::Map { last, land, .. }) => {
                let (from, land) = (std::mem::replace(last, (x, y)), *land);
                self.drag(a.shared, from, land);
            }
            Some(Held::Turn { last, moved, .. }) => {
                let from = std::mem::replace(last, (x, y));
                *moved |= from != (x, y);
                self.turn(a.shared, [x - from.0, from.1 - y]);
            }
            Some(Held::List { y: last }) => {
                let row = (row_height(&self.ui.look) * self.ui.scale() as i32) as f32;
                let rows = ((y - *last) / row).trunc();
                *last += rows * row;
                for _ in 0..rows.abs() as u32 / 3 + (rows != 0.0) as u32 {
                    self.feed(a, Event::Wheel(rows.signum() as i32));
                }
                return;
            }
            _ => {}
        }
        self.move_pointer(a);
    }

    /// At the end of a frame the mouse goes back to where it began to move
    /// the view.
    pub fn end_frame(&mut self, a: Around) {
        if let Some(Held::Map { last, origin, .. } | Held::Turn { last, origin, .. }) = &mut self.held
            && a.can_warp
            && !self.touch
            && *last != *origin
        {
            *last = *origin;
            self.pointer = *origin;
            self.warp = Some(*origin);
        }
    }

    pub fn act(&mut self, a: Around, input: Input) {
        match input.context {
            Context::Text => self.act_text(a, input),
            Context::Menu => self.act_menu(a, input),
            Context::Global if input.phase == Phase::Down => match input.action {
                Do::Fullscreen => self.out.push(Out::Fullscreen),
                Do::Screenshot => self.out.push(Out::Screenshot),
                Do::Report => self.todo.push(Action::Report),
                _ => {}
            },
            _ => self.act_world(a, input),
        }
    }

    fn act_text(&mut self, a: Around, input: Input) {
        if input.phase == Phase::Up {
            return;
        }
        let Some(typing) = &mut self.typing else {
            let key = match input.action {
                Do::Confirm => Key::Confirm,
                Do::Cancel | Do::Back => Key::Back,
                Do::DeleteLetter => Key::Erase,
                _ => return,
            };
            self.feed(a, Event::Key(key));
            return;
        };
        match input.action {
            Do::Confirm => {
                if let Some(typing) = self.typing.take()
                    && !typing.text.trim().is_empty()
                {
                    let seat = self.number;
                    self.out.push(Out::Say { seat, text: typing.text.trim().to_string(), team: typing.team });
                }
            }
            Do::Cancel | Do::Back => self.typing = None,
            Do::DeleteLetter => _ = typing.text.pop(),
            _ => {}
        }
    }

    pub fn typed(&mut self, a: Around, text: &str) {
        match &mut self.typing {
            Some(typing) => {
                let room = CHAT_LENGTH.saturating_sub(typing.text.chars().count());
                typing.text.extend(text.chars().take(room));
            }
            None => {
                for c in text.chars() {
                    self.feed(a, Event::Letter(c));
                }
            }
        }
    }

    /// Begins a line for the others, or goes on with the one that was put aside.
    pub fn write(&mut self, team: bool) {
        self.turns += 1;
        self.typing = Some(Typing { text: std::mem::take(&mut self.draft), team });
    }

    /// Puts the line aside that somebody writes: it waits for the next time.
    pub fn put_aside(&mut self) {
        if let Some(t) = self.typing.take() {
            self.draft = t.text;
        }
    }

    /// What the keyboard of the system says besides letters.
    pub fn entered(&mut self, a: Around, what: Entry) {
        match (what.act(), &self.typing) {
            (Some(act), _) => self.act(a, act),
            (None, Some(_)) if what == Entry::Closed => self.put_aside(),
            (None, None) if what == Entry::Closed => self.ui.stop_writing(),
            // (everything is written at the end here)
            _ => {}
        }
    }

    /// The field that the keyboard of the system is for.
    pub fn entry(&self, a: Around) -> Option<Field> {
        let of = |kind: u64, turn: u32, text: &str, most: usize, at: Rect| {
            let scale = self.ui.scale() as f32;
            let at = [at.y, at.y + at.h].map(|y| self.area.y as f32 + y as f32 * scale);
            let id = (self.number as u64) << 40 | kind << 32 | u64::from(turn);
            Some(Field { id, text: text.into(), most, at: Some(at), ..Field::default() })
        };
        if let Some(t) = &self.typing {
            return of(0, self.turns, &t.text, CHAT_LENGTH, crate::overlay::line(self));
        }
        if !self.ui.is_writing() {
            return None;
        }
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let w = self.ui.writing(&game)?;
        of(1, w.turn, &w.text, w.most, w.at)
    }

    /// Buttons walk through the windows.
    fn act_menu(&mut self, a: Around, input: Input) {
        let way = match input.action {
            Do::Click | Do::RightClick => return self.act_world(a, input),
            Do::Up => Way::Up,
            Do::Down => Way::Down,
            Do::Left => Way::Left,
            Do::Right => Way::Right,
            Do::ListUp | Do::ListDown if input.phase == Phase::Step => return self.act_world(a, input),
            Do::ListUp => Way::Up,
            Do::ListDown => Way::Down,
            _ => {
                let key = match input.action {
                    Do::Confirm => Key::Confirm,
                    Do::Back => Key::Back,
                    Do::PreviousTab => Key::Previous,
                    Do::NextTab => Key::Next,
                    Do::Extra => Key::Erase,
                    Do::Details => Key::Special,
                    _ => return,
                };
                if input.phase == Phase::Down {
                    self.feed(a, Event::Key(key));
                }
                return;
            }
        };
        if matches!(input.phase, Phase::Down | Phase::Repeat) {
            self.feed(a, Event::Focus(way));
        }
    }

    fn act_world(&mut self, a: Around, input: Input) {
        let (down, up) = (input.phase == Phase::Down, input.phase == Phase::Up);
        match input.action {
            Do::Select | Do::Click if down => {
                self.held = None;
                // A finger has not moved the pointer there before.
                self.move_pointer(a);
                let before = self.ui.windows().len();
                if !self.feed(a, Event::Pressed(Button::Left)) {
                    self.press_world(a);
                }
                self.focus |= self.ui.windows().len() != before;
            }
            Do::Select | Do::Click if up => {
                self.feed(a, Event::Released(Button::Left));
                self.focus = true;
            }
            Do::Order | Do::RightClick if down => {
                self.move_pointer(a);
                let taken = self.feed(a, Event::Pressed(Button::Right));
                self.feed(a, Event::Released(Button::Right));
                if !taken && !self.special(a) && a.shared.options.quick_orders {
                    self.quick_order(a);
                }
            }
            Do::DragMap if down => self.begin_drag(a),
            Do::DragMap if up => {
                if let Some(Held::Window(button)) = self.held.take() {
                    self.feed(a, Event::Released(button));
                }
            }
            Do::TurnMap if down => {
                self.begin_drag(a);
                if let Some(Held::Map { last, origin, .. }) = self.held {
                    self.held = Some(Held::Turn { last, origin, moved: false });
                }
            }
            Do::TurnMap if up => match self.held.take() {
                Some(Held::Window(button)) => _ = self.feed(a, Event::Released(button)),
                // (only pressed: back to how the flat picture shows it)
                Some(Held::Turn { moved: false, .. }) => _ = self.posed(a.shared, |pose, site| pose.straight(site)),
                _ => {}
            },
            Do::Walk if down => self.stand(a.shared),
            // (by two fingers or a wheel; keys and sticks do it in `glide`)
            Do::TurnLeft | Do::TurnRight if input.phase == Phase::Step => {
                let right = if input.action == Do::TurnRight { touch::TURN } else { -touch::TURN } * input.amount.abs();
                let there = self.local();
                if let Some(center) = self.posed(a.shared, |pose, site| pose.turn_at(site, right, there)) {
                    self.eye.center = center;
                }
            }
            Do::TiltUp | Do::TiltDown if input.phase == Phase::Step => {
                let up = if input.action == Do::TiltUp { touch::TILT } else { -touch::TILT } * input.amount.abs();
                self.posed(a.shared, |pose, _| pose.look(0.0, up));
            }
            Do::ZoomIn | Do::ZoomOut | Do::ListUp | Do::ListDown => {
                let more = matches!(input.action, Do::ZoomIn | Do::ListUp);
                let list = matches!(input.action, Do::ListUp | Do::ListDown);
                self.wheel(a, input, if more { 1.0 } else { -1.0 }, list);
            }
            Do::Chat | Do::TeamChat if down && a.shared.mode.chat => self.write(input.action == Do::TeamChat),
            Do::Statistics if down => self.open(a, Window::Statistics),
            Do::Numbers if down => self.no_numbers = !self.no_numbers,
            Do::Ping | Do::PingAttack | Do::PingDefend if down => {
                if let Some(Point { x, y }) = self.aims(a.shared).filter(|_| !self.over_window(a)) {
                    self.out.push(Out::Signal { seat: self.number, what: input.action, at: (x, y) });
                }
            }
            Do::Draw if down => self.draws = true,
            Do::Draw if input.phase == Phase::Up => {
                self.draw_on(a);
                self.draws = false;
                self.out.push(Out::Drawn { seat: self.number });
            }
            Do::NextOfKind | Do::PreviousOfKind if down => self.next_house(a, input.action == Do::PreviousOfKind),
            Do::StopWork | Do::StopWorkOfKind if down => self.stop_work(a, input.action == Do::StopWorkOfKind),
            Do::RepeatBuilding if down => {
                let kind = self.placed.filter(|_| self.seat.player.is_some() && !self.over_window(a));
                if let Some((at, kind)) = self.aims(a.shared).zip(kind) {
                    self.todo.push(Action::Build(at, kind));
                }
            }
            Do::LastMessage if down => {
                let last = self.seat.player.and_then(|p| a.shared.desks.get(usize::from(p))).and_then(|d| d.letters.last_place());
                if let Some(at) = self.signal.take().or(last) {
                    self.eye.jump(&a.shared.viewers[self.viewer].eyes.scene.land, at);
                }
            }
            Do::Chains if down => {
                if a.shared.options.ui.chains {
                    let game = a.shared.answers(a.state, self.viewpoint(a.shared));
                    let house = self.open_house().and_then(|at| game.house(at)).map(|h| h.kind);
                    self.todo.push(Action::Chains(house));
                }
            }
            Do::Standing if down => {
                if a.shared.options.ui.standing {
                    self.out.push(Out::Standing);
                }
            }
            Do::SwitchLook if down => {
                if a.shared.options.ui.look_switch {
                    self.out.push(Out::SwitchLook);
                }
            }
            action @ (Do::ChooseSize | Do::NextSize | Do::PreviousSize) if down => self.out.push(Out::Display(action)),
            Do::RelationColours if down => self.out.push(Out::RelationColours),
            Do::Faster | Do::Slower if down && !a.shared.mode.network => {
                self.out.push(Out::Speed(speed(a.shared.mode.speed, input.action == Do::Faster)));
            }
            action if down => {
                let own = a.shared.keys.own(action);
                if own == Some(crate::keys::Own::Settings) {
                    if a.shared.options.ui.settings {
                        self.out.push(Out::Settings);
                    }
                } else if own == Some(crate::keys::Own::SkipMinute) {
                    if !a.shared.mode.network {
                        self.out.push(Out::SkipMinute);
                    }
                } else if own == Some(crate::keys::Own::Keyboard) && a.shared.options.ui.help {
                    self.todo.push(Action::Help);
                } else if let Some(key) = a.shared.keys.ui_key(action) {
                    let taken = self.feed(a, Event::Key(key));
                    // Escape with nothing to close.
                    let keys = !matches!(self.hints, Hints::Pad(_)) && (a.shared.options.quick_orders || a.shared.keys.layout.same);
                    if key == Key::Back && !taken && keys {
                        self.open(a, Window::GameMenu);
                    }
                    self.focus = key != Key::Back;
                }
            }
            _ => {}
        }
    }

    /// Where something of the interface is, in pixels of the whole window.
    pub fn on_screen(&self, at: wusel_ui_s2::geom::Rect) -> [f32; 4] {
        let k = self.ui.scale() as f32;
        [self.area.x as f32 + at.x as f32 * k, self.area.y as f32 + at.y as f32 * k, at.w as f32 * k, at.h as f32 * k]
    }

    /// The building whose window is open.
    pub fn open_house(&self) -> Option<Point> {
        self.ui.windows().iter().rev().find_map(|w| if let Window::House(p) = w { Some(*p) } else { None })
    }

    /// All buildings of the kind of the one there, which comes first, in the order in which
    /// its window goes on to the next.
    fn alike(game: &dyn Game, at: Point) -> Vec<Point> {
        let mut all = vec![at];
        while let Some(next) = all.last().and_then(|p| game.next_house(*p)).filter(|p| !all.contains(p)) {
            all.push(next);
        }
        all
    }

    /// From the open window of a building to that of another one of its kind.
    fn next_house(&mut self, a: Around, back: bool) {
        let Some(at) = self.open_house() else { return };
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let all = Self::alike(&game, at);
        let next = if back { all.last() } else { all.get(1) };
        if let Some(&next) = next.filter(|p| **p != at) {
            self.ui.shut(Window::House(at));
            self.ui.open(&game, Window::House(next));
            self.todo.push(Action::GoTo(next));
            self.focus = true;
        }
    }

    /// The building whose window is open stops or goes on, or all of its kind do the same.
    fn stop_work(&mut self, a: Around, all: bool) {
        let Some(at) = self.open_house().filter(|_| self.seat.player.is_some()) else { return };
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let stopped = |at: Point| match game.house(at)?.inside {
            Inside::Work(w) => Some(w.stopped),
            _ => None,
        };
        let Some(now) = stopped(at) else { return };
        let all = if all { Self::alike(&game, at) } else { vec![at] };
        let all: Vec<Point> = all.into_iter().filter(|p| stopped(*p) == Some(now)).collect();
        self.todo.extend(all.into_iter().map(|at| Action::Production { at, stopped: !now }));
    }

    fn open(&mut self, a: Around, window: Window) {
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        self.ui.toggle(&game, window);
        self.focus = true;
    }

    fn wheel(&mut self, a: Around, input: Input, way: f32, list: bool) {
        match input.phase {
            Phase::Step => {
                if self.feed(a, Event::Wheel(way as i32)) || list {
                    return;
                }
                if a.shared.options.free_zoom {
                    self.zoom(a.shared, 1.15f32.powf(way * input.amount.abs()));
                }
            }
            // A button that is not the wheel; held ones zoom in `glide`.
            Phase::Down if !a.shared.options.free_zoom && self.eye.is_large() != (way > 0.0) => {
                self.eye.toggle_zoom(self.land(a.shared), self.near);
            }
            _ => {}
        }
    }

    fn zoom(&mut self, shared: &Shared, by: f32) {
        let (low, high) = shared.options.zoom;
        let scale = self.near;
        let low = wusel_gpu::farthest(low, scale as f32, self.area.size(), self.land(shared).size());
        let zoom = (self.eye.zoom * by).clamp(low, high);
        let middle = [self.area.w as f32 / 2.0, self.area.h as f32 / 2.0];
        // (two fingers hold what is between them)
        let [x, y] = if self.touch || shared.options.zoom_to_pointer { self.local() } else { middle };
        let solid = self.posed(shared, |pose, site| {
            // (whoever walks rises instead)
            let zoom = if pose.walks() { site.camera.zoom * by } else { zoom * scale as f32 };
            pose.zoom(site, zoom, [x, y])
        });
        if let Some(camera) = solid {
            (self.eye.center, self.eye.zoom) = (camera.center, camera.zoom / scale as f32);
            return;
        }
        self.eye.zoom_to(self.land(shared), scale, zoom, [x - middle[0], y - middle[1]]);
    }

    /// Moves, zooms and turns the view while keys or sticks are held.
    pub fn glide(&mut self, a: Around, scroll: (f32, f32), zoom: f32, turn: (f32, f32), dt: f32, only: bool) {
        let options = &a.shared.options;
        let (mut x, mut y) = scroll;
        let center = self.posed(a.shared, |pose, site| {
            pose.tick(dt);
            pose.settle(site, dt);
            if turn != (0.0, 0.0) {
                pose.look(turn.0 * TURNS[0] * dt, turn.1 * TURNS[1] * dt);
            }
            pose.follow(site)
        });
        self.eye.center = center.unwrap_or(self.eye.center);
        let mouse = self.hints == Hints::None && !self.touch && !self.walks(a.shared);
        if options.edge_scroll && only && mouse && !self.outside && self.held.is_none() && !a.shared.mode.paused {
            let [px, py] = self.local();
            let edge = |at: f32, size: u32| (at >= size as f32 - EDGE) as i8 - (at < EDGE) as i8;
            x += edge(px, self.area.w) as f32;
            y += edge(py, self.area.h) as f32;
        }
        let scale = self.near;
        if (x, y) != (0.0, 0.0) {
            let way = options.scroll_speed * scale as f32 * dt;
            let to = [x, y].map(|v| v.clamp(-1.0, 1.0));
            match self.posed(a.shared, |pose, site| pose.steer(site, to, way, dt)) {
                Some(center) => self.eye.center = center,
                None => self.scroll(a.shared, to.map(|v| v * way)),
            }
        }
        if zoom != 0.0 && options.free_zoom {
            self.zoom(a.shared, (zoom * dt * 1.5).exp());
        }
    }

    /// The item of the topmost window at the pointer.
    fn item(&self, a: Around) -> Option<Item> {
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let scale = self.ui.scale() as f32;
        let [x, y] = self.local().map(|v| (v / scale) as i32);
        let shown = self.ui.shown(&game);
        let window = shown.iter().rev().find(|w| w.at.contains(x, y))?;
        let (x, y) = (x - window.at.x, y - window.at.y);
        let mut items = window.placed.items.iter().rev();
        items.find(|i| i.at.contains(x, y) && (i.is_live() || is_large(&i.kind))).cloned()
    }

    /// Where the hand began to drag the map, if it does.
    pub fn drags_map(&self) -> Option<(f32, f32)> {
        match self.held {
            Some(Held::Map { origin, .. } | Held::Turn { origin, .. }) if !self.touch => Some(origin),
            _ => None,
        }
    }

    fn begin_drag(&mut self, a: Around) {
        self.move_pointer(a);
        let over = self.over_window(a);
        let world = |i: &Item| matches!(i.kind, Kind::World { .. });
        self.held = if over {
            match self.item(a) {
                Some(item) if world(&item) => {
                    self.feed(a, Event::Pressed(Button::Right));
                    Some(Held::Window(Button::Right))
                }
                Some(Item { kind: Kind::List { .. } | Kind::Page { .. }, .. }) if self.touch => {
                    Some(Held::List { y: self.pointer.1 })
                }
                _ if self.touch => {
                    self.feed(a, Event::Pressed(Button::Left));
                    Some(Held::Window(Button::Left))
                }
                _ => None,
            }
        } else {
            let land = self.touch || a.shared.options.drag == Drag::Land;
            Some(Held::Map { last: self.pointer, origin: self.pointer, land })
        };
    }

    /// Is the pointer over one of the windows?
    pub fn over_window(&self, a: Around) -> bool {
        self.has_window_at(a, self.local())
    }

    /// The same for another point of the view.
    pub fn has_window_at(&self, a: Around, at: [f32; 2]) -> bool {
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let scale = self.ui.scale() as f32;
        let [x, y] = at.map(|v| (v / scale) as i32);
        self.ui.shown(&game).iter().any(|w| w.at.contains(x, y))
    }

    fn press_world(&mut self, a: Around) {
        if self.ui.paused && !self.ui.options.busy_pause {
            return;
        }
        if let Some(at) = self.aims(a.shared) {
            self.press_point(a, at);
        }
    }

    pub fn press_point(&mut self, a: Around, at: Point) {
        self.chosen = Some(at);
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let actions = self.ui.press_point(&game, at);
        self.todo.extend(actions);
        self.jump(a);
        self.focus = true;
    }

    /// The first game's special click on the map, also a finger held there. `false`: it means nothing here, or the
    /// place has a quick order, which comes first.
    fn special(&mut self, a: Around) -> bool {
        if a.shared.look.first.is_none() || (self.ui.paused && !self.ui.options.busy_pause) {
            return false;
        }
        let Some(at) = self.aims(a.shared) else { return false };
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let builds = self.ui.road().is_some();
        if a.shared.options.quick_orders && !builds && game.node(at).flag.is_some() {
            return false;
        }
        let Some(actions) = self.ui.press_special(&game, at) else { return false };
        self.chosen = Some(at);
        self.todo.extend(actions);
        self.jump(a);
        self.focus = true;
        true
    }

    /// A road from an own flag, or a new flag, without a window.
    fn quick_order(&mut self, a: Around) {
        if self.seat.player.is_none() {
            return;
        }
        if self.ui.road().is_some() {
            self.feed(a, Event::Key(Key::Back));
            return;
        }
        let Some(at) = self.aims(a.shared) else { return };
        let node = a.shared.answers(a.state, self.viewpoint(a.shared)).node(at);
        if node.flag.is_some() {
            self.start_road(a, at);
        } else if node.free_for_flag {
            self.todo.push(Action::SetFlag(at));
        } else {
            self.press_point(a, at);
        }
    }

    /// The interface begins a road only from its window, so that is opened and
    /// its button pressed.
    pub fn start_road(&mut self, a: Around, at: Point) {
        self.ui.close_all();
        if a.shared.look.first.is_some() {
            self.todo.extend(self.ui.start_road(at, false));
            self.focus = false;
            return;
        }
        // (not a click there: a ship may lie in front of the flag)
        self.chosen = Some(at);
        self.open(a, Window::Node(at));
        self.jump(a);
        if !self.press_act(a, |act| matches!(act, Act::StartRoad { water: false, .. })) {
            self.ui.close_all();
        }
        self.focus = false;
    }

    /// Presses a control of the topmost window. `false`: there is none.
    pub fn press_act(&mut self, a: Around, wanted: impl Fn(&Act) -> bool) -> bool {
        let center = {
            let game = a.shared.answers(a.state, self.viewpoint(a.shared));
            let shown = self.ui.shown(&game);
            let find = |w: &wusel_ui_s2::Shown| {
                let item = w.placed.items.iter().find(|i| i.is_live() && wanted(&i.act))?;
                Some(item.at.moved(w.at.x, w.at.y).center())
            };
            shown.last().and_then(find)
        };
        let Some((x, y)) = center else { return false };
        let k = self.ui.scale() as f32;
        self.feed(a, Event::Moved { x: (x as f32 + 0.5) * k, y: (y as f32 + 0.5) * k });
        self.feed(a, Event::Pressed(Button::Left));
        self.feed(a, Event::Released(Button::Left));
        self.move_pointer(a);
        true
    }

    /// After all input of a frame: a controller goes on inside a window that
    /// was opened with the pointer.
    pub fn settle_focus(&mut self, a: Around) {
        let steps = self.contexts(a.shared).first() == Some(&Context::Menu);
        if std::mem::take(&mut self.focus) && steps {
            self.move_pointer(a);
            self.feed(a, Event::Focus(Way::Down));
        }
    }

    /// Observation windows that were opened or closed.
    pub fn update_worlds(&mut self, shared: &Shared) {
        let windows = self.ui.windows();
        self.worlds.retain(|n, _| windows.contains(&Window::World(*n)));
        for window in windows {
            let Window::World(n) = window else { continue };
            if self.worlds.contains_key(&n) {
                continue;
            }
            let mut eye = self.eye.clone();
            eye.zoom = 1.0;
            if let Some(at) = self.chosen {
                eye.look_at(self.land(shared), (at.x, at.y));
            }
            self.worlds.insert(n, World { eye, follow: None });
        }
    }

    /// New pages of the diary, one after the other: the window opens for the
    /// first, and closing it leads to the next.
    pub fn turn_pages(&mut self, a: Around) {
        let is_open = |ui: &Ui| ui.windows().contains(&Window::Mission);
        if self.reading && !is_open(&self.ui) {
            let read = self.pages.pop_front();
            self.reading = false;
            // (whatever closed it, perhaps too early)
            if read == Some(0) && a.shared.options.explain_refusals {
                self.say(a.shared.clock, crate::words::Word::ReadAgain.get(a.shared.options.language));
            }
        }
        if !self.reading && !self.pages.is_empty() {
            if !is_open(&self.ui) {
                self.open(a, Window::Mission);
            }
            self.reading = true;
        }
    }

    pub fn tick(&mut self, a: Around) {
        let now = (a.shared.clock * 1000.0) as u64;
        let game = a.shared.answers(a.state, self.viewpoint(a.shared));
        let actions = self.ui.tick(&game, now);
        self.todo.extend(actions);
        self.lines.retain(|l| l.until > a.shared.clock);
        if self.sent.as_ref().is_some_and(|s| s.1 <= a.shared.clock) {
            self.sent = None;
        }
    }

    /// For every picture: what somebody draws goes on to where the pointer is.
    pub fn draw_on(&mut self, a: Around) {
        if self.draws
            && !self.over_window(a)
            && let Some(Point { x, y }) = self.aims(a.shared)
        {
            self.out.push(Out::Signal { seat: self.number, what: Do::Draw, at: (x, y) });
        }
    }

    pub fn road_sent(&mut self, road: Road, clock: f64) {
        self.sent = Some((road, clock + ROAD_SENT));
    }

    /// How much of the way over this node is still free, for marks.
    pub fn next_steps(&self, a: Around, road: &Road) -> Vec<(wusel_ui_s2::game::Direction, bool)> {
        use wusel_s2::geometry::Dir;
        let (Some(player), Some(&last)) = (self.seat.player, road.points.last()) else { return Vec::new() };
        let state = a.state;
        let p = names::rules_point(last);
        let free = |d: Dir| {
            let q = state.world.next(p, d);
            if road.points.contains(&names::point(q)) || !state.world.inside_territory(q, Some(player + 1)) {
                return None;
            }
            let flag = state.flag_at(q).is_some_and(|f| state.node(f).player == player);
            (flag || state.road_possible(q, road.water)).then_some((names::direction(d), flag))
        };
        Dir::ALL.into_iter().filter_map(free).collect()
    }
}

/// Controls that a finger scrolls.
fn is_large(kind: &Kind) -> bool {
    matches!(kind, Kind::List { .. } | Kind::Page { .. } | Kind::World { .. } | Kind::Map { .. })
}

pub use wusel_input::speed::next as speed;

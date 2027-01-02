// SPDX-License-Identifier: GPL-3.0-or-later

//! One person at the screen: their part of the window, their pages, what they
//! have selected, what their keys, controller or fingers do.

use crate::answers::{Answers, Own};
use crate::camera::{Eye, land_scale};
use crate::keys::Own as Mine;
use crate::layout::Area;
use crate::marks::SiteMarks;
use crate::names;
use crate::options::{Drag, Options, PadStyle};
use crate::out::Out;
use crate::selection::{Class, GROUPS, Selection, middle, near};
use crate::shared::Shared;
use crate::solid::marks::Seen;
use crate::sounds::Listened;
use wusel_drawings::pointers::Sign;
use wusel_input::action::{Action as Do, Context};
use wusel_input::feel::Rect;
use wusel_input::entry::{self, Entry, Field};
use wusel_input::hints::Hints;
use wusel_input::mapper::{Act as Input, Phase};
use wusel_input::ring::{self, Order, Ring};
use wusel_input::touch;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::geo::{Pos, rings};
use wusel_s3::kinds::MovableKind;
use wusel_s3::movable::Movable;
use wusel_s3::state::State;
use wusel_ui_s3::game::{Action, ChatLine, Counted, Hearers, Pick, Spot, Task, Work, Words};
use wusel_ui_s3::input::{Button, Event, Key, Mods, Way};
use wusel_ui_s3::item::{Act, Item, Kind, row_height};
use wusel_ui_s3::look::Size;
use wusel_ui_s3::pages::{Mode as Aim, Page};
use wusel_ui_s3::{Seat as Screen, Ui};
use wusel_gpu::Camera;
use wusel_view_3d::pose::{Pose, Site};
use wusel_view_s3::Thing;
use wusel_view_s3::grid::POINT_WIDTH;
use wusel_view_s3::scene::{Land, VISIBLE};

/// Somebody at this screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    /// Number in the state, from 0; two seats may have the same. Nothing:
    /// they watch and see everything.
    pub player: Option<u8>,
    pub name: String,
}

/// What is moved with a held button or finger.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Held {
    /// The map. `origin`: where the pointer goes back to.
    Map { last: (f32, f32), origin: (f32, f32), land: bool },
    /// The view in 3D turns with the pointer. Not `moved`: the button was only pressed.
    Turn { last: (f32, f32), origin: (f32, f32), moved: bool },
    /// Something in a page.
    Page(Button),
    /// A list, by a finger.
    List { y: f32 },
}

/// The ring of orders around a place on the map.
pub struct Open {
    pub ring: Ring,
    /// Of a controller: since when its button is held. It is only shown after a moment.
    since: Option<f64>,
}

/// Seconds a line of text stays.
const LINE: f64 = 8.0;
const LINES: usize = 6;
/// Pixels at the edge of a view that move it.
const EDGE: f32 = 3.0;
/// Points around somebody that count as nearby.
const NEARBY: i32 = 30;
/// So near to somebody a finger or a stick has to point, in pixels of the
/// land at the original's size.
const ROUGHLY: f32 = 22.0;
/// How far the view in 3D turns and tilts for a pixel of the mouse, and somebody's head who walks there.
const TURN: [f32; 2] = [0.005, 0.004];
const HEAD: f32 = 0.0025;
/// The same for a second of a held key.
const TURNS: [f32; 2] = [1.8, 1.0];
/// Seconds the mark stays where units were sent.
pub const SENT: f64 = 1.0;

/// What the pages of a seat ask about.
pub struct Person {
    pub seat: Seat,
    pub viewer: usize,
    pub eye: Eye,
    pub selection: Selection,
    pub own: Own,
    pub chat: Vec<ChatLine>,
    /// When the lines go, in seconds of the clock.
    until: Vec<f64>,
    /// A place on the part of the own land the pages are about: the one in the
    /// middle of the view, or the last one that was.
    pub home: Pos,
}

impl Person {
    pub fn answers<'a>(&'a self, shared: &'a Shared, state: &'a State) -> Answers<'a> {
        let viewer = &shared.viewers[self.viewer];
        let player = self.player(state);
        let number = player.unwrap_or(0);
        Answers {
            state,
            player,
            who: &shared.who,
            numbers: shared.numbers(),
            lent: shared.lent_to(player),
            counts: shared.census.of(number),
            tally: shared.desks.get(number as usize).map(|d| &d.tally),
            letters: shared.letters(player),
            attacks: shared.options.attack_marks,
            chat: &self.chat,
            eyes: &viewer.eyes,
            crowd: &shared.crowd,
            minis: &viewer.minis,
            client: &shared.client,
            mode: shared.mode,
            own: self.own.clone(),
            selection: &self.selection,
            home: self.home,
            area: self.eye.area(),
        }
    }

    pub fn player(&self, state: &State) -> Option<u8> {
        self.seat.player.filter(|&p| (p as usize) < state.players.len())
    }

    fn find_home(&mut self, state: &State) {
        let (Some(reader), Some(player)) = (state.read(), self.player(state)) else { return };
        let (x, y) = self.eye.middle();
        let middle = Pos::new(x as i32, y as i32);
        if reader.owner(middle) == Some(player) {
            self.home = middle;
        }
        if reader.owner(self.home) == Some(player) {
            return;
        }
        let Some((id, part)) = reader.partitions_of(player).max_by_key(|(_, p)| p.tiles) else { return };
        let inside = rings(part.middle(), 0, 60).find(|&p| reader.partition_at(p) == id);
        self.home = inside.unwrap_or(self.home);
    }
}

pub struct Place {
    pub me: Person,
    pub ui: Ui,
    pub area: Area,
    /// Pixels of the window.
    pub pointer: (f32, f32),
    /// The mouse has left the window: nobody wants to go on to the edge.
    pub outside: bool,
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
    sized: Option<(Area, Screen, Option<u32>, u32)>,
    held: Option<Held>,
    /// How they look at the land in 3D, once they have seen it so.
    pose: Option<Pose>,
    pub ring: Option<Open>,
    /// Where the left button went down, in land pixels, and whether a frame is
    /// drawn from there. The view may move meanwhile.
    corner: ([f32; 2], bool),
    /// The same in 3D: the point of the land there, and how far beside it in pixels of the view.
    pinned: Option<((u16, u16), [f32; 2])>,
    /// The group that was chosen last with "next group".
    group: u8,
    /// Where the player began.
    start: (u16, u16),
    /// To be done by the table, in this order.
    pub todo: Vec<Action>,
    /// The place somebody has shown last, until they went there.
    pub signal: Option<(u16, u16)>,
    /// They draw on the land for the others.
    draws: bool,
    /// The building that was placed last.
    pub placed: Option<wusel_ui_s3::kinds::House>,
    /// The work areas of all buildings are shown.
    pub areas: bool,
    /// Every sign over houses, and what all towers in view can hit.
    pub all_signs: bool,
    /// What of a number of the bar somebody has gone to last.
    found: Option<(Counted, (u32, u32))>,
    pub out: Vec<Out>,
    /// Where the system's pointer should be.
    pub warp: Option<(f32, f32)>,
    /// Where units were sent, and when.
    pub sent: Vec<((u16, u16), f64)>,
    /// Places for the building that is being placed.
    pub sites: SiteMarks,
    /// What is to be heard in the view.
    pub listened: Listened,
    /// The houses in view that need the player.
    pub signs: wusel_players::signs::Watch<BuildingId>,
    /// Where the building that is about to be placed can stand, if the table marks it with
    /// dots of its own: the point, and how much there is to dig.
    pub dots: Vec<(u16, u16, f32)>,
    /// The tower that is about to be placed.
    pub planned: Option<(Pos, wusel_s3::kinds::BuildingKind)>,
    /// A page was opened with the pointer; whoever has a controller goes on
    /// with its buttons.
    focus: bool,
}

/// What a seat's functions need besides the seat.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub shared: &'a Shared,
    pub state: &'a State,
    pub can_warp: bool,
}

/// Where a player's settlement began, or what is left of it.
fn start_of(state: &State, player: u8) -> Option<Pos> {
    let own = state.buildings.iter().filter(|b| b.player == player);
    own.min_by_key(|b| (!b.kind.is_military(), b.id)).map(|b| b.pos)
}

impl Open {
    pub fn is_shown(&self, clock: f64) -> bool {
        self.since.is_none_or(|t| clock - t >= ring::HOLD)
    }
}

impl Place {
    /// The players marked as those who are to read a line.
    pub fn marked(&self) -> &wusel_s3::Players {
        &self.me.own.marked
    }

    pub fn new(shared: &Shared, state: &State, seat: Seat, viewer: usize, index: usize) -> Self {
        let (width, height) = state.size();
        let first = seat.player.and_then(|p| start_of(state, p));
        let first = first.or_else(|| (0..state.players.len() as u8).find_map(|p| start_of(state, p)));
        let home = first.unwrap_or(Pos::new(width / 2, height / 2));
        let start = names::point(home);
        let start = (start.x, start.y);
        let map = (width.max(1) as u32, height.max(1) as u32);
        let options = &shared.options;
        let own = Own {
            messages: 0,
            scroll_speed: options.scroll_speed,
            edge_scroll: options.edge_scroll,
            hears: Hearers::All,
            marked: Default::default(),
            no_numbers: false,
        };
        Self {
            me: Person {
                seat,
                viewer,
                eye: Eye::new(map, shared.terrain.rows, start),
                selection: Selection::default(),
                own,
                chat: Vec::new(),
                until: Vec::new(),
                home,
            },
            ui: Ui::new(shared.look.clone(), options.ui, 640, 480, Screen::Desk),
            area: Area { x: 0, y: 0, w: 640, h: 480 },
            // In no view, so that it begins in the middle of its own.
            pointer: (-1.0, -1.0),
            outside: false,
            hints: Hints::None,
            touch: false,
            system_keyboard: entry::SYSTEM,
            alone: false,
            lost: false,
            waiting: index > 0,
            number: index,
            sized: None,
            held: None,
            pose: None,
            ring: None,
            corner: ([0.0; 2], false),
            pinned: None,
            group: 0,
            start,
            todo: Vec::new(),
            signal: None,
            draws: false,
            placed: None,
            areas: false,
            all_signs: false,
            found: None,
            out: Vec::new(),
            warp: None,
            sent: Vec::new(),
            sites: SiteMarks::default(),
            listened: Listened::default(),
            signs: Default::default(),
            dots: Vec::new(),
            planned: None,
            focus: false,
        }
    }

    pub fn land<'a>(&self, shared: &'a Shared) -> &'a Land {
        &shared.viewers[self.me.viewer].eyes.scene.land
    }

    /// The whole view for the map, and pages one at a time and large.
    fn is_couch(&self, shared: &Shared, views: usize) -> bool {
        let far = views > 1 || self.touch || matches!(self.hints, Hints::Pad(_));
        shared.options.couch.unwrap_or(far)
    }

    pub fn place(&mut self, shared: &Shared, area: Area, views: usize) {
        let couch = self.is_couch(shared, views);
        let screen = if couch { Screen::Couch } else { Screen::Desk };
        let scale = shared.options.ui_scale;
        let now = (area, screen, scale, shared.options.panel_size);
        let is_new = self.sized.replace(now) != Some(now);
        if is_new {
            self.area = area;
            self.ui.percent = shared.options.panel_size;
            self.ui.resize(area.w, area.h, screen, scale);
        }
        // The panel has sizes of its own that the player can change.
        let (covered, scale) = match shared.bare {
            true => (0, 1),
            false => (self.ui.panel_width(), land_scale(area.size(), self.ui.is_small())),
        };
        // (in 3D the middle stays on the map in another way, see `posed`)
        self.me.eye.free = shared.bare && shared.among.is_some() || shared.solid(self.me.viewer).is_some();
        self.me.eye.fit(area, covered, scale);
        if is_new && !area.contains(self.pointer.0, self.pointer.1) {
            self.pointer = (area.x as f32 + area.w as f32 / 2.0, area.y as f32 + area.h as f32 / 2.0);
        }
    }

    /// The pointer in pixels of the view.
    pub fn local(&self) -> [f32; 2] {
        [self.pointer.0 - self.area.x as f32, self.pointer.1 - self.area.y as f32]
    }

    /// The point of the map at a place of the interface.
    pub fn point(&self, shared: &Shared, at: Spot) -> Option<(u16, u16)> {
        match at {
            Spot::Map(p) => Some((p.x, p.y)),
            Spot::View { x, y } => {
                self.node_below(shared, [x as f32 + 0.5, y as f32 + 0.5])
            }
        }
    }

    /// The point of the map at a place of the view: none in the sky.
    pub(crate) fn node_below(&self, shared: &Shared, at: [f32; 2]) -> Option<(u16, u16)> {
        if shared.solid(self.me.viewer).is_some() {
            return self.seen(shared).point(at);
        }
        shared.viewers[self.me.viewer].eyes.pick(self.me.eye.to_land(at))
    }

    // --- In 3D ---

    /// Does something with the view in 3D, if that is what they see.
    fn posed<R>(&mut self, shared: &Shared, does: impl FnOnce(&mut Pose, &Site) -> R) -> Option<R> {
        let played = shared.solid(self.me.viewer)?;
        let (keep, walls) = (self.keep(shared), |at| played.walls(at));
        let site = played.site(self.middle(), self.area.size(), &keep, &walls);
        Some(does(self.pose.get_or_insert_with(|| Pose::new(&site.flat)), &site))
    }

    /// The camera in 3D, if that is what they look through.
    pub(crate) fn view(&self, shared: &Shared) -> Option<wusel_gpu3d::View> {
        let played = shared.solid(self.me.viewer)?;
        let (keep, walls) = (self.keep(shared), |at| played.walls(at));
        let site = played.site(self.middle(), self.area.size(), &keep, &walls);
        Some(self.pose.as_ref().map_or_else(|| Pose::new(&site.flat).view(&site), |pose| pose.view(&site)))
    }

    /// What is in the middle of the picture in 3D. The panel covers a part of it as of every other.
    fn middle(&self) -> Camera {
        Camera { center: self.me.eye.center, zoom: self.me.eye.enlargement() }
    }

    /// Brings the middle of the view back to the map.
    fn keep(&self, shared: &Shared) -> impl Fn([f32; 2]) -> [f32; 2] + use<> {
        let land = self.land(shared);
        let (wide, high) = (land.width as f32 * POINT_WIDTH, land.height as f32 * land.rows.0);
        let rows = land.rows;
        move |[x, y]| {
            let y = y.clamp(0.0, high);
            let left = rows.to_land(0.0, y / rows.0, 0.0)[0];
            [x.clamp(left, left + wide), y]
        }
    }

    /// Are they on their feet in the land?
    pub(crate) fn walks(&self, shared: &Shared) -> bool {
        shared.solid(self.me.viewer).is_some() && self.pose.as_ref().is_some_and(Pose::walks)
    }

    /// What is where in their view, flat or in 3D.
    pub(crate) fn seen<'a>(&'a self, shared: &'a Shared) -> Seen<'a> {
        let solid = shared.solid(self.me.viewer).and_then(|show| Some((show, self.view(shared)?, self.walks(shared))));
        Seen::new(&self.me.eye, self.land(shared), self.area.size(), solid)
    }

    /// Moves the view by pixels of the screen.
    pub fn scroll(&mut self, shared: &Shared, by: [f32; 2]) {
        match self.posed(shared, |pose, site| pose.scroll(site, by)) {
            Some(center) => self.me.eye.center = center,
            None => self.me.eye.scroll(by),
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
        if let Some(center) = held.flatten() {
            self.me.eye.center = center;
            return;
        }
        let fast = 1.0 + self.me.own.scroll_speed as f32 / 50.0;
        self.scroll(shared, by.map(|v| if land { -v } else { v * fast }));
    }

    /// Turns the view to the right and looks further up, for so many pixels.
    fn turn(&mut self, shared: &Shared, [right, up]: [f32; 2]) {
        self.posed(shared, |pose, _| pose.look(right * TURN[0], up * TURN[1]));
    }

    /// On their feet or from above: only in 3D.
    fn stand(&mut self, shared: &Shared) {
        if let Some(center) = self.posed(shared, |pose, site| pose.stand(site)) {
            self.me.eye.center = center;
        }
    }

    /// The land `by` times as large, or so large, around what stays where it is.
    fn zoom(&mut self, shared: &Shared, by: f32) {
        let at = self.kept(&shared.options);
        let zoom = self.me.eye.allowed(&shared.options, self.me.eye.zoom * by);
        let scale = self.me.eye.enlargement() / self.me.eye.zoom;
        let solid = self.posed(shared, |pose, site| {
            // (whoever walks rises instead)
            let zoom = if pose.walks() { site.camera.zoom * by } else { zoom * scale };
            pose.zoom(site, zoom, at)
        });
        match solid {
            Some(camera) => (self.me.eye.center, self.me.eye.zoom) = (camera.center, camera.zoom / scale),
            None => self.me.eye.zoom_to(zoom, at),
        }
    }

    /// The point of the map under the pointer. Nothing hovers over it while a finger is used.
    pub fn pointed(&self, shared: &Shared) -> Option<(u16, u16)> {
        let [x, y] = self.local().map(|v| v as i32);
        let over = !self.touch && x >= self.ui.panel_width() as i32;
        self.point(shared, Spot::View { x, y }).filter(|_| over)
    }

    /// The door of an enemy's tower of another game, which that one draws: it
    /// stands on the ground below the pointer or a little before it.
    pub fn guest_tower(&self, shared: &Shared, state: &State, player: u8, at: [f32; 2]) -> Option<Pos> {
        /// Rows that a tower is high.
        const HIGH: i32 = 9;
        let (x, y) = self.node_below(shared, at)?;
        let reader = state.read()?;
        let below = (0..HIGH).map(|n| Pos::new(x as i32 + n / 2, y as i32 + n));
        let there = below.filter_map(|p| state.buildings.get(reader.building_at(p)?));
        let mut enemies = there.filter(|b| state.is_guest(b.player) && b.kind.is_military() && !reader.same_team(b.player, player));
        enemies.next().map(|b| b.door())
    }

    /// Where a point of the map is, in pixels of the view: nothing if one cannot see it in 3D.
    pub fn screen(&self, shared: &Shared, p: Pos) -> Option<[f32; 2]> {
        let (x, y) = p.xy();
        self.seen(shared).place(x, y)
    }

    fn in_view(&self, seen: &Seen, p: Pos) -> bool {
        let Some([x, y]) = seen.place(p.xy().0, p.xy().1) else { return false };
        x >= self.ui.panel_width() as f32 && x < self.area.w as f32 && y >= 0.0 && y < self.area.h as f32
    }

    /// A line of text that goes away again. `from`: who wrote it.
    pub fn unsay(&mut self, text: &Words) {
        if let Some(old) = self.me.chat.iter().position(|l| l.from.is_none() && l.text == *text) {
            self.me.chat.remove(old);
            self.me.until.remove(old);
        }
    }

    pub fn say(&mut self, clock: f64, from: Option<u8>, text: Words) {
        if from.is_none() {
            self.unsay(&text);
        }
        self.me.chat.push(ChatLine { from, text });
        self.me.until.push(clock + LINE);
        if self.me.chat.len() > LINES {
            self.me.chat.remove(0);
            self.me.until.remove(0);
        }
    }

    // --- Input ---

    /// Pages are walked through with buttons.
    fn steps(&self, shared: &Shared) -> bool {
        match self.hints {
            Hints::Pad(_) => shared.options.pad == PadStyle::Strategy,
            Hints::Keys => self.alone,
            Hints::None => false,
        }
    }

    /// Where the panel tells of a building, in pixels of the whole window: its page lies in the lower
    /// part.
    pub fn page_of_house(&self) -> [f32; 4] {
        let (wide, high) = (self.ui.panel_width() as f32, self.area.h as f32);
        [self.area.x as f32, self.area.y as f32 + high * 0.25, wide, high * 0.75]
    }

    /// What this seat's keys mean at the moment.
    pub fn contexts(&self, shared: &Shared) -> Vec<Context> {
        let steps = self.steps(shared);
        if self.ui.is_typing() && !(steps && self.ui.page() == Some(Page::Letters)) {
            return vec![Context::Text, Context::Pointing, Context::Global];
        }
        if steps && self.ui.wants_keys() {
            vec![Context::Menu, Context::Match, Context::Global]
        } else if self.ring.as_ref().is_some_and(|r| r.since.is_some() && r.is_shown(shared.clock)) {
            // its stick points into the ring now
            vec![Context::Radial, Context::Match, Context::Global]
        } else {
            vec![Context::Match, Context::Global]
        }
    }

    /// Gives something to the interface. `true`: it was for the interface.
    pub fn feed(&mut self, a: Around, event: Event) -> bool {
        let game = self.me.answers(a.shared, a.state);
        let reply = self.ui.event(&game, event);
        self.todo.extend(reply.actions);
        reply.taken
    }

    fn move_pointer(&mut self, a: Around) {
        let [x, y] = self.local();
        self.feed(a, Event::Moved { x, y });
    }

    pub fn pointer_moved(&mut self, a: Around, x: f32, y: f32) {
        if let Some(open) = self.ring.as_mut().filter(|r| r.since.is_none()) {
            return open.ring.finger(x, y, a.shared.clock);
        }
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
                let row = (row_height(&self.ui.look, Size::Small) * self.ui.scale() as i32) as f32;
                let rows = ((y - *last) / row).trunc();
                *last += rows * row;
                for _ in 0..rows.abs() as u32 {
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
            Context::Radial => self.act_ring(a, input),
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
        let key = match input.action {
            _ if input.phase == Phase::Up => return,
            Do::Confirm => Key::Confirm,
            Do::Cancel | Do::Back => Key::Back,
            Do::DeleteLetter => Key::Erase,
            _ => return,
        };
        self.feed(a, Event::Key(key));
    }

    pub fn typed(&mut self, a: Around, text: &str) {
        for c in text.chars() {
            self.feed(a, Event::Letter(c));
        }
    }

    /// What the keyboard of the system says besides letters. (Everything is written at the end here.)
    pub fn entered(&mut self, a: Around, what: Entry) {
        match what.act() {
            Some(act) => self.act(a, act),
            None if what == Entry::Closed => self.ui.stop_writing(),
            None => {}
        }
    }

    /// The field that the keyboard of the system is for.
    pub fn entry(&self) -> Option<Field> {
        let (turn, text, most, at) = self.ui.writing()?;
        let at = [at.y, at.y + at.h].map(|y| self.area.y as f32 + (y * self.ui.scale() as i32) as f32);
        Some(Field { id: (self.number as u64) << 40 | u64::from(turn), text: text.into(), most, at: Some(at), ..Field::default() })
    }

    /// Buttons walk through the pages.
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

    /// A click, with the keys that would be held for it in the original.
    fn click(&mut self, a: Around, left: bool, mods: Mods, phase: Phase) {
        let before = self.ui.page();
        match (left, phase) {
            (true, Phase::Down) => {
                self.held = None;
                // A finger has not moved the pointer there before.
                self.move_pointer(a);
                self.corner = (self.me.eye.to_land(self.local()), self.ui.mode().is_none() && !self.item(a).0);
                self.pinned = self.pin(a.shared, self.local());
                self.feed(a, Event::Held(mods));
                self.feed(a, Event::Pressed(Button::Left));
            }
            (true, Phase::Up) => {
                self.corner.1 = false;
                self.feed(a, Event::Released(Button::Left));
                self.feed(a, Event::Held(Mods::default()));
            }
            (false, Phase::Down) => {
                self.move_pointer(a);
                self.feed(a, Event::Held(mods));
                self.feed(a, Event::Pressed(Button::Right));
                self.feed(a, Event::Released(Button::Right));
                self.feed(a, Event::Held(Mods::default()));
            }
            _ => return,
        }
        self.focus |= self.ui.page() != before;
    }

    // --- The ring of orders ---

    /// The orders that the selected units can get besides the plain one.
    fn orders(&self, a: Around) -> Vec<Order> {
        use Order::*;
        let selection = &self.me.selection;
        let first = selection.movables().first().and_then(|&id| a.state.movables.get(id));
        let Some(class) = first.and_then(|m| Class::of(m.kind)) else { return Vec::new() };
        let mut all = match class {
            Class::Soldiers => vec![Then, March, Halt, Patrol],
            Class::Specialists => vec![Then, Halt, Work],
            Class::Priests | Class::Machines | Class::Ships => vec![Then, Halt],
        };
        // (with all of them wounded it would change nothing)
        let wounded = |id: &&wusel_s3::arena::MovableId| a.state.movables.get(**id).is_some_and(|m| m.is_wounded(a.state));
        let hurt = selection.movables().iter().filter(wounded).count();
        if hurt > 0 && hurt < selection.movables().len() {
            all.push(Wounded);
        }
        all
    }

    /// Whether an order at a place of the window can be one of the ring.
    fn has_ring(&self, a: Around) -> bool {
        let playing = self.me.player(a.state).is_some() && !self.waiting && !a.shared.bare;
        let ordering = self.ui.mode().is_none() && !self.me.selection.movables().is_empty();
        a.shared.options.order_ring && playing && ordering
    }

    /// Before the input of a frame: whether a held finger may open the ring.
    pub fn may_ring(&self, a: Around) -> bool {
        // (its pointer is where the finger came down)
        self.touch && self.has_ring(a) && (self.ring.is_some() || self.takes_orders(a, self.local()))
    }

    /// The map or the small one is there, no other part of the panel: that is dragged with a held
    /// finger.
    fn takes_orders(&self, a: Around, at: [f32; 2]) -> bool {
        match self.item_at(a, at) {
            (true, item) => item.is_some_and(|i| matches!(i.kind, Kind::Map)),
            (false, _) => true,
        }
    }

    fn open_ring(&mut self, a: Around, at: (f32, f32), since: Option<f64>) {
        let local = [at.0 - self.area.x as f32, at.1 - self.area.y as f32];
        if !self.takes_orders(a, local) {
            return;
        }
        let (left, view) = (self.ui.panel_width() as f32, self.area);
        let free = Rect::new(view.x as f32 + left, view.y as f32, view.w as f32 - left, view.h as f32);
        self.held = None;
        self.ring = Some(Open { ring: Ring::new(at, self.orders(a), free), since });
    }

    /// Once per frame, after the input. `finger`: where one is held; `stick`: where a
    /// controller points.
    pub fn turn_ring(&mut self, a: Around, finger: Option<(f32, f32)>, stick: (f32, f32)) {
        let clock = a.shared.clock;
        match (&mut self.ring, finger) {
            (None, Some(at)) => {
                if self.may_ring(a) {
                    self.open_ring(a, at, None);
                }
            }
            // a second finger came, or somebody took the units away
            (Some(open), None) if open.since.is_none() => self.ring = None,
            (Some(open), _) if open.is_shown(clock) && open.since.is_some() => open.ring.stick(stick.0, stick.1, clock),
            _ => {}
        }
        if self.ring.is_some() && !self.has_ring(a) {
            self.ring = None;
        }
    }

    fn act_ring(&mut self, a: Around, input: Input) {
        match (input.action, input.phase) {
            (Do::Confirm, Phase::Down) => self.close_ring(a),
            (Do::Cancel, Phase::Down) => self.ring = None,
            _ => {}
        }
    }

    /// Lets go: gives the order that is chosen.
    fn close_ring(&mut self, a: Around) {
        let Some(open) = self.ring.take() else { return };
        let none = Mods::default();
        let mods = match open.ring.chosen().filter(|_| open.is_shown(a.shared.clock)) {
            None => none,
            Some(Order::Then) => Mods { shift: true, ..none },
            Some(Order::March | Order::Walk) => Mods { ctrl: true, ..none },
            Some(Order::Patrol | Order::Work) => Mods { alt: true, ..none },
            Some(Order::Halt) => return self.todo.push(Action::Do(Task::HoldPosition)),
            Some(Order::Wounded) => return self.todo.push(Action::SelectWounded),
        };
        let now = std::mem::replace(&mut self.pointer, open.ring.at);
        self.click(a, false, mods, Phase::Down);
        if open.since.is_some() {
            self.pointer = now;
            self.move_pointer(a);
        }
    }

    fn act_world(&mut self, a: Around, input: Input) {
        if input.action == Do::Order {
            match input.phase {
                Phase::Down if self.ring.is_some() => return self.close_ring(a),
                Phase::Down if matches!(self.hints, Hints::Pad(_)) && self.has_ring(a) => {
                    self.open_ring(a, self.pointer, Some(a.shared.clock));
                    if self.ring.is_some() {
                        return;
                    }
                }
                Phase::Up if self.ring.as_ref().is_some_and(|r| r.since.is_some()) => return self.close_ring(a),
                _ => {}
            }
        }
        if let Some((left, mods)) = a.shared.keys.click(input.action) {
            return self.click(a, left, mods, input.phase);
        }
        let (down, up) = (input.phase == Phase::Down, input.phase == Phase::Up);
        match input.action {
            Do::DragMap if down => self.begin_drag(a),
            Do::DragMap if up => {
                if let Some(Held::Page(button)) = self.held.take() {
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
                Some(Held::Page(button)) => _ = self.feed(a, Event::Released(button)),
                // (only pressed: back to how the flat picture shows it)
                Some(Held::Turn { moved: false, .. }) => _ = self.posed(a.shared, |pose, site| pose.straight(site)),
                _ => {}
            },
            // (by two fingers or a wheel; keys and sticks do it in `glide`)
            Do::TurnLeft | Do::TurnRight if input.phase == Phase::Step => {
                let right = if input.action == Do::TurnRight { touch::TURN } else { -touch::TURN } * input.amount.abs();
                let there = self.local();
                if let Some(center) = self.posed(a.shared, |pose, site| pose.turn_at(site, right, there)) {
                    self.me.eye.center = center;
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
            Do::Draw if up => {
                self.draw_on(a);
                self.draws = false;
                self.out.push(Out::Drawn { seat: self.number });
            }
            _ if !down => {}
            Do::Draw => self.draws = true,
            Do::Walk => self.stand(a.shared),
            Do::ZoomReset if a.shared.options.free_zoom => match a.shared.solid(self.me.viewer) {
                Some(_) => self.zoom(a.shared, 1.0 / self.me.eye.zoom),
                // (exactly so large, however small the map is)
                None => self.me.eye.zoom_to(1.0, self.kept(&a.shared.options)),
            },
            Do::Halt => self.todo.push(Action::Do(Task::HoldPosition)),
            Do::SelectSoldiers => self.choose_soldiers(a),
            Do::NextOfKind => self.choose_next(a, false),
            Do::PreviousOfKind => self.choose_next(a, true),
            Do::NextGroup => self.next_group(a, 1),
            Do::PreviousGroup => self.next_group(a, GROUPS as u8 - 1),
            Do::MakeGroup(n) => self.todo.push(Action::SetGroup(n)),
            Do::BuildMenu => self.show(Page::Build(0)),
            Do::GameMenu => self.show(Page::System),
            Do::MinimapView if self.ui.is_small() => self.show(Page::Map),
            Do::LargeMap if self.ui.is_small() || a.shared.options.ui.large_map => {
                self.ui.enlarge_map(&self.me.answers(a.shared, a.state));
            }
            Do::Numbers => self.me.own.no_numbers = !self.me.own.no_numbers,
            Do::LastMessage => {
                if let Some(at) = self.signal.take() {
                    self.me.eye.jump(at);
                } else if let Some((id, at)) = a.shared.letters(self.me.player(a.state)).last_place() {
                    self.todo.extend([Action::GoTo(Spot::Map(at)), Action::ReadMessage(id)]);
                }
            }
            Do::Ping | Do::PingAttack | Do::PingDefend => {
                if let Some(at) = self.shown(a) {
                    self.out.push(Out::Signal { seat: self.number, what: input.action, at });
                }
            }
            Do::GoHome => self.me.eye.jump(self.start),
            Do::WorkArea => self.choose_area(a),
            Do::AllWorkAreas => self.areas = !self.areas,
            Do::AllSigns => self.all_signs = !self.all_signs,
            Do::StopWork => self.stop_work(a, false),
            Do::StopWorkOfKind => self.stop_work(a, true),
            Do::RepeatBuilding => _ = self.placed.is_some_and(|house| self.choose_house(a, house)),
            Do::Demolish if !self.me.selection.is_empty() => self.show(Page::Crush),
            Do::Faster | Do::Slower if !a.shared.mode.network => {
                self.out.push(Out::Speed(speed(a.shared.mode.speed, input.action == Do::Faster)));
            }
            Do::Statistics if a.shared.options.ui.statistics => self.show(Page::Standing),
            Do::SwitchLook if a.shared.options.ui.look_switch => self.out.push(Out::SwitchLook),
            action @ (Do::ChooseSize | Do::NextSize | Do::PreviousSize) => self.out.push(Out::Display(action)),
            Do::RelationColours => self.out.push(Out::RelationColours),
            Do::Standing if a.shared.options.ui.standing => self.out.push(Out::Standing),
            Do::Chains if a.shared.options.ui.chains => self.todo.push(Action::Chains(self.me.selection.building().map(|id| id.0 as u64))),
            Do::QuickSave if a.shared.client.can_save => self.out.push(Out::Save(None)),
            Do::Chat | Do::TeamChat if !a.shared.mode.chat => {}
            Do::Cancel if self.touch || matches!(self.hints, Hints::Pad(_)) => self.leave_one(a),
            action if let Some(house) = a.shared.keys.house(action) => {
                self.choose_house(a, house);
            }
            action => match a.shared.keys.own(action) {
                Some(Mine::Settings) if a.shared.options.ui.all_settings => self.out.push(Out::Settings),
                Some(Mine::Help) if a.shared.options.ui.help => self.todo.push(Action::Help),
                Some(Mine::LastPlace) => self.me.eye.step(true),
                Some(Mine::NextPlace) => self.me.eye.step(false),
                Some(Mine::KeepGroup) => self.keep_group(),
                Some(Mine::Page(main, tab)) => {
                    if let Some(&page) = Page::TABS.get(main as usize).and_then(|t| t.get(tab as usize)) {
                        self.show(page);
                    }
                }
                _ => {
                    if let Some(key) = a.shared.keys.ui_key(action) {
                        self.feed(a, Event::Key(key));
                        self.focus = key != Key::Back;
                    }
                }
            },
        }
    }

    pub fn show(&mut self, page: Page) {
        self.ui.show(page);
        self.focus = true;
    }

    /// A step back for somebody without a keyboard. The question whether to
    /// quit is in the menu; nobody wants it after one press too many.
    fn leave_one(&mut self, a: Around) {
        let is_open = self.ui.is_small() && self.ui.page().is_some() || self.ui.wants_keys() || self.ui.is_map_large();
        if is_open || self.ui.mode().is_some() || self.ui.is_typing() {
            self.feed(a, Event::Key(Key::Back));
        } else {
            self.me.selection.clear();
        }
    }

    /// The place of the view that stays where it is while it zooms.
    fn kept(&self, options: &Options) -> [f32; 2] {
        // (two fingers hold what is between them)
        if self.touch || options.zoom_to_pointer { self.local() } else { self.me.eye.centre() }
    }

    fn wheel(&mut self, a: Around, input: Input, way: f32, list: bool) {
        let by = way * input.amount.abs();
        if self.touch && !list && input.phase == Phase::Step && self.ui.pinch_map(&self.me.answers(a.shared, a.state), by) {
            return;
        }
        // Held keys and sticks zoom in `glide`.
        if input.phase != Phase::Step || self.feed(a, Event::Wheel(way as i32)) || list {
            return;
        }
        if a.shared.options.free_zoom {
            self.zoom(a.shared, 1.15f32.powf(by));
        }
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
        self.me.eye.center = center.unwrap_or(self.me.eye.center);
        let mouse = self.hints == Hints::None && !self.touch && !self.walks(a.shared);
        let [px, py] = self.local();
        // A frame grows beyond the view, with any device and in any view: who
        // holds a button of a controller has no thumb left for the other stick.
        let [cx, cy] = self.first_corner(a.shared);
        let framing = self.corner.1 && (px - cx).hypot(py - cy) > 4.0 * EDGE;
        if self.me.own.edge_scroll && (framing || only && mouse && !self.outside) && self.held.is_none() {
            let edge = |at: f32, size: u32| (at >= size as f32 - EDGE) as i8 - (at < EDGE) as i8;
            x += edge(px, self.area.w) as f32;
            y += edge(py, self.area.h) as f32;
        }
        if (x, y) != (0.0, 0.0) {
            let way = (300.0 + 14.0 * self.me.own.scroll_speed as f32) * self.ui.usual_scale() as f32 * dt;
            let to = [x, y].map(|v| v.clamp(-1.0, 1.0));
            match self.posed(a.shared, |pose, site| pose.steer(site, to, way, dt)) {
                Some(center) => self.me.eye.center = center,
                None => self.me.eye.scroll(to.map(|v| v * way)),
            }
            // The pointer is over another part of the land now.
            self.move_pointer(a);
        }
        if zoom != 0.0 && options.free_zoom {
            self.zoom(a.shared, (zoom * dt * 1.5).exp());
        }
        if self.corner.1 && ((x, y) != (0.0, 0.0) || zoom != 0.0) {
            self.keep_corner(a);
        }
    }

    /// The frame around units stays where it began on the land. The interface
    /// draws it on the screen, so it begins there again, at most at the edge.
    fn keep_corner(&mut self, a: Around) {
        let [x, y] = self.first_corner(a.shared);
        let left = self.ui.panel_width() as f32 + 1.0;
        let (right, bottom) = (self.area.w as f32 - 1.0, self.area.h as f32 - 1.0);
        let (x, y) = (x.clamp(left.min(right), right), y.clamp(0.0, bottom.max(0.0)));
        if self.item_at(a, [x, y]).0 {
            // Below something of the interface: it stays as it was drawn.
            return;
        }
        self.feed(a, Event::Moved { x, y });
        self.feed(a, Event::Pressed(Button::Left));
        self.move_pointer(a);
    }

    /// A place of the view in 3D by what stands still when the view moves.
    fn pin(&self, shared: &Shared, at: [f32; 2]) -> Option<((u16, u16), [f32; 2])> {
        shared.solid(self.me.viewer)?;
        let seen = self.seen(shared);
        let node = seen.point(at)?;
        let [x, y] = seen.place(node.0.into(), node.1.into())?;
        Some((node, [at[0] - x, at[1] - y]))
    }

    /// Where the frame around units began, in pixels of the view as it is now.
    pub fn first_corner(&self, shared: &Shared) -> [f32; 2] {
        if let Some(((x, y), beside)) = self.pinned.filter(|_| shared.solid(self.me.viewer).is_some())
            && let Some(at) = self.seen(shared).place(x.into(), y.into())
        {
            return [at[0] + beside[0], at[1] + beside[1]];
        }
        self.me.eye.to_view(self.corner.0)
    }

    /// What a click does here, for pointers that show it. The original's never does.
    pub fn sign(&self, a: Around) -> Sign {
        match self.held {
            Some(Held::Map { .. } | Held::Turn { .. }) => return Sign::Scroll,
            Some(Held::Page(_) | Held::List { .. }) => return Sign::Arrow,
            _ => {}
        }
        let first = self.me.selection.movables().iter().find_map(|&id| a.state.movables.get(id));
        if self.ui.mode().is_none() && first.is_none() || self.item(a).0 {
            return Sign::Arrow;
        }
        match self.ui.mode() {
            Some(Aim::Build(_)) => return Sign::Build,
            Some(Aim::WorkArea(_)) => return Sign::Area,
            Some(Aim::Miracle(_)) => return Sign::Magic,
            Some(Aim::Dock(_)) => return Sign::Ship,
            Some(Aim::TradePlace { .. }) => return Sign::Trade,
            None => {}
        }
        match first.map(|m| m.kind) {
            Some(k) if k.is_soldier() => Sign::Attack,
            Some(MovableKind::Pioneer) => Sign::Dig,
            Some(MovableKind::Geologist) => Sign::Geologist,
            Some(MovableKind::Thief) => Sign::Steal,
            Some(k) if k.is_ship() => Sign::Ship,
            _ => Sign::Move,
        }
    }

    /// The control below the pointer, and whether a page is there at all.
    fn item(&self, a: Around) -> (bool, Option<Item>) {
        self.item_at(a, self.local())
    }

    /// The same for another place of the view.
    pub fn item_at(&self, a: Around, at: [f32; 2]) -> (bool, Option<Item>) {
        let shown = self.ui.shown(&self.me.answers(a.shared, a.state));
        let scale = self.ui.scale() as f32;
        let [x, y] = at.map(|v| (v / scale) as i32);
        let item = shown.items.iter().rev().find(|i| i.at.contains(x, y) && i.is_live()).cloned();
        let page = at[0] < self.ui.panel_width() as f32 || [shown.window, shown.large].into_iter().flatten().any(|w| w.contains(x, y));
        (page || item.is_some(), item)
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
        let (over, item) = self.item(a);
        self.held = match item {
            _ if !over => {
                let land = self.touch || a.shared.options.drag == Drag::Land;
                Some(Held::Map { last: self.pointer, origin: self.pointer, land })
            }
            Some(Item { kind: Kind::List { .. }, .. }) if self.touch => Some(Held::List { y: self.pointer.1 }),
            _ if self.touch => {
                self.feed(a, Event::Pressed(Button::Left));
                Some(Held::Page(Button::Left))
            }
            _ => None,
        };
    }

    /// Presses a control of the page that is open. `false`: there is none.
    fn press_act(&mut self, a: Around, wanted: impl Fn(&Act) -> bool) -> bool {
        let shown = self.ui.shown(&self.me.answers(a.shared, a.state));
        let Some(item) = shown.items.iter().find(|i| i.is_live() && wanted(&i.act)) else { return false };
        let (x, y) = item.at.center();
        let k = self.ui.scale() as f32;
        self.feed(a, Event::Moved { x: (x as f32 + 0.5) * k, y: (y as f32 + 0.5) * k });
        self.feed(a, Event::Pressed(Button::Left));
        self.feed(a, Event::Released(Button::Left));
        self.move_pointer(a);
        true
    }

    /// Chooses a building to place, by its button in the building menus.
    /// `false`: this people does not have it.
    pub fn choose_house(&mut self, a: Around, house: wusel_ui_s3::kinds::House) -> bool {
        for menu in 0..4 {
            self.ui.show(Page::Build(menu));
            // In small views a menu may be folded into several pages.
            for _ in 0..8 {
                if self.press_act(a, |act| *act == Act::Mode(Aim::Build(house))) {
                    return true;
                }
                if !self.ui.is_small() || self.ui.page() != Some(Page::Build(menu)) {
                    break;
                }
                self.feed(a, Event::Key(Key::Next));
            }
        }
        self.ui.close_all();
        false
    }

    /// After all input of a frame: a controller goes on inside a page that was
    /// opened with the pointer.
    pub fn settle_focus(&mut self, a: Around) {
        let steps = self.contexts(a.shared).first() == Some(&Context::Menu);
        if std::mem::take(&mut self.focus) && steps {
            self.feed(a, Event::Focus(Way::Down));
        }
    }

    /// The point of the land below the pointer, if no window is there.
    fn shown(&self, a: Around) -> Option<(u16, u16)> {
        let [x, y] = self.local();
        self.point(a.shared, Spot::View { x: x as i32, y: y as i32 }).filter(|_| !self.item(a).0)
    }

    /// For every picture: what somebody draws goes on to where the pointer is.
    pub fn draw_on(&mut self, a: Around) {
        if self.draws && let Some(at) = self.shown(a) {
            self.out.push(Out::Signal { seat: self.number, what: Do::Draw, at });
        }
    }

    pub fn tick(&mut self, a: Around) {
        let clock = a.shared.clock;
        self.me.selection.refresh(a.state, self.me.seat.player);
        self.me.find_home(a.state);
        let gone = self.me.until.iter().take_while(|&&t| t <= clock).count();
        self.me.until.drain(..gone);
        self.me.chat.drain(..gone);
        self.sent.retain(|s| s.1 + SENT > clock);
        let game = self.me.answers(a.shared, a.state);
        let actions = self.ui.tick(&game, (clock * 1000.0) as u64);
        self.todo.extend(actions);
    }

    // --- Selecting ---

    /// Units the player can order about.
    fn is_own(&self, m: &Movable) -> bool {
        Some(m.player) == self.me.seat.player && Class::of(m.kind).is_some() && m.visible && m.aboard.is_none()
    }

    fn own<'a>(&'a self, state: &'a State) -> impl Iterator<Item = &'a Movable> {
        state.movables.iter().filter(|m| self.is_own(m))
    }

    /// Selects what is between two corners, or below the pointer if they are
    /// the same. The view must show the picture of this seat.
    pub fn select(&mut self, a: Around, from: [f32; 2], to: [f32; 2], how: Pick) {
        let Some(player) = self.me.player(a.state) else { return };
        if from != to {
            if a.shared.solid(self.me.viewer).is_some() {
                let seen = self.seen(a.shared);
                let all = seen.within([from, to], &a.shared.viewers[self.me.viewer].eyes.scene);
                let ids = all.into_iter().filter_map(|thing| match thing {
                    Thing::Settler(id) | Thing::Ship(id) => a.state.movables.get(MovableId(id)),
                    _ => None,
                });
                let ids = ids.filter(|m| self.is_own(m)).map(|m| m.id).collect();
                self.me.selection.choose(a.state, ids, how == Pick::Add);
                return;
            }
            let within = |i: usize, v: f32| (from[i].min(to[i])..=from[i].max(to[i])).contains(&v);
            let inside = |m: &&Movable| {
                // A little above the feet: where one expects somebody.
                let [x, y] = self.screen(a.shared, m.pos).unwrap_or([f32::NAN; 2]);
                within(0, x) && within(1, y - 8.0 * self.me.eye.enlargement())
            };
            let ids = self.own(a.state).filter(inside).map(|m| m.id).collect();
            self.me.selection.choose(a.state, ids, how == Pick::Add);
            return;
        }
        let Some(id) = self.unit_at(a, to) else {
            let building = self.house_at(a.shared, to).map(BuildingId);
            let own = building.filter(|&id| a.state.buildings.get(id).is_some_and(|b| b.player == player));
            match own {
                Some(id) => self.me.selection.choose_building(id),
                None if how == Pick::Add => {}
                None => self.me.selection.clear(),
            }
            return;
        };
        let ids = match how {
            Pick::Only => vec![id],
            Pick::Add if self.me.selection.has_movable(id) => {
                let rest = self.me.selection.movables().iter().copied().filter(|&m| m != id).collect();
                return self.me.selection.choose(a.state, rest, false);
            }
            Pick::Add => return self.me.selection.choose(a.state, vec![id], true),
            Pick::SameKind => near(a.state, player, id, NEARBY, true),
            Pick::AllNear => near(a.state, player, id, NEARBY, false),
        };
        self.me.selection.choose(a.state, ids, false);
    }

    /// The own unit below a place of the view. Fingers and sticks need not hit
    /// it exactly.
    fn unit_at(&self, a: Around, at: [f32; 2]) -> Option<MovableId> {
        let find = |id: u32| a.state.movables.get(MovableId(id)).filter(|m| self.is_own(m)).map(|m| m.id);
        let is_own = |t: &Thing| matches!(t, Thing::Settler(id) | Thing::Ship(id) if find(*id).is_some());
        if let Some(Thing::Settler(id) | Thing::Ship(id)) = self.thing_at(a.shared, at, is_own) {
            return find(id);
        }
        let reach = if self.touch || matches!(self.hints, Hints::Pad(_)) { ROUGHLY } else { ROUGHLY / 3.0 };
        let reach = reach * self.me.eye.enlargement().max(1.0);
        let seen = self.seen(a.shared);
        // (the middle of somebody is so many pixels above their feet)
        let away = |m: &Movable| {
            let (x, y) = m.pos.xy();
            let ([x, y], _) = seen.above(x, y, 9.0)?;
            Some((x - at[0]).hypot(y - at[1]))
        };
        // (in 3D it takes time to find out where somebody is)
        let solid = a.shared.solid(self.me.viewer).is_some();
        let near = self.own(a.state).filter(|m| !solid || seen.reaches(m.pos.xy().0, m.pos.xy().1, 2.0));
        let near = near.filter_map(|m| Some((away(m)?, m.id))).filter(|n| n.0 <= reach);
        let nearest = near.min_by(|a, b| a.0.total_cmp(&b.0));
        // A house that is hit is meant, not somebody beside it.
        nearest.filter(|_| self.house_at(a.shared, at).is_none()).map(|n| n.1)
    }

    /// Who or what is at a place of the view, of those that are `wanted`. The view must show the picture of this
    /// seat.
    pub(crate) fn thing_at(&self, shared: &Shared, at: [f32; 2], wanted: impl Fn(&Thing) -> bool) -> Option<Thing> {
        let viewer = &shared.viewers[self.me.viewer];
        match shared.solid(self.me.viewer) {
            Some(_) => self.seen(shared).thing(at, &viewer.eyes.scene, wanted),
            None => viewer.view.thing_at(at, wanted),
        }
    }

    /// The house there.
    pub(crate) fn house_at(&self, shared: &Shared, at: [f32; 2]) -> Option<u32> {
        let viewer = &shared.viewers[self.me.viewer];
        if shared.solid(self.me.viewer).is_none() {
            return viewer.view.building_at(at);
        }
        match self.seen(shared).thing(at, &viewer.eyes.scene, |thing| matches!(thing, Thing::Building(_)))? {
            Thing::Building(id) => Some(id),
            _ => None,
        }
    }

    /// All soldiers in the view; if these are selected already, all there are.
    fn choose_soldiers(&mut self, a: Around) {
        let soldiers = |all: bool| -> Vec<MovableId> {
            let seen = self.seen(a.shared);
            let own = self.own(a.state).filter(|m| m.kind.is_soldier());
            own.filter(|m| all || self.in_view(&seen, m.pos)).map(|m| m.id).collect()
        };
        let mut ids = soldiers(false);
        if ids.is_empty() || ids == self.me.selection.movables() {
            ids = soldiers(true);
        }
        self.me.selection.choose(a.state, ids, false);
    }

    /// The next one like the one that is selected, wherever it is, or the one before.
    fn choose_next(&mut self, a: Around, back: bool) {
        if let Some(id) = self.me.selection.building() {
            return self.next_building(a.state, id, back);
        }
        let Some(first) = self.me.selection.movables().first().and_then(|&id| a.state.movables.get(id)) else { return };
        let ids: Vec<MovableId> = self.own(a.state).filter(|m| m.kind == first.kind).map(|m| m.id).collect();
        self.choose_and_go(a, neighbour(&ids, first.id, back));
    }

    /// From a building to another one of its kind.
    pub fn next_building(&mut self, state: &State, id: BuildingId, back: bool) {
        let Some(b) = state.buildings.get(id) else { return };
        let same: Vec<BuildingId> = state.buildings.iter().filter(|o| o.player == b.player && o.kind == b.kind).map(|o| o.id).collect();
        if let Some(next) = neighbour(&same, id, back).and_then(|id| state.buildings.get(id)) {
            self.me.selection.choose_building(next.id);
            let at = names::point(next.pos);
            self.me.eye.jump((at.x, at.y));
        }
    }

    /// To the next settler or pile that a number of the bar counts.
    pub fn find(&mut self, a: Around, what: Counted) {
        let state = a.state;
        let (Some(player), Some(reader)) = (self.me.player(state), state.read()) else { return };
        let people = state.players[usize::from(player)].people;
        let ware = if let Counted::Good(good) = what { names::own_good(good, people) } else { None };
        let who = crate::census::counted(what);
        let is_it = |m: &&Movable| match what {
            Counted::Soldiers | Counted::Strength => m.kind.is_soldier(),
            _ => who.is_some() && crate::census::idle(m) == who,
        };
        let found = state.movables.iter().filter(|m| m.player == player).filter(is_it);
        let offers = state.economy.offers.iter().map(|o| o.1);
        let lies = offers.filter(|o| Some(o.good) == ware && o.amount > o.promised && reader.owner(o.at) == Some(player));
        let place = |p: Pos| (p.y as u32, p.x as u32);
        let all: Vec<_> = found.map(|m| ((m.id.0, 0), m.pos)).chain(lies.map(|o| (place(o.at), o.at))).collect();
        let last = self.found.filter(|f| f.0 == what).map(|f| f.1);
        let Some(next) = wusel_players::glance::next(all.iter().map(|x| x.0), last) else { return };
        self.found = Some((what, next));
        if let Some(at) = all.iter().find(|x| x.0 == next).map(|x| names::point(x.1)) {
            self.me.eye.jump((at.x, at.y));
        }
    }

    pub fn choose_and_go(&mut self, a: Around, id: Option<MovableId>) {
        let Some(m) = id.and_then(|id| a.state.movables.get(id)) else { return };
        self.me.selection.choose(a.state, vec![m.id], false);
        let at = names::point(m.pos);
        self.me.eye.jump((at.x, at.y));
    }

    pub fn choose_group(&mut self, a: Around, number: u8, go: bool) {
        let ids = self.me.selection.group(number).to_vec();
        if ids.is_empty() {
            return;
        }
        self.group = number;
        let there = middle(a.state, &ids).filter(|_| go).map(names::point);
        self.me.selection.choose(a.state, ids, false);
        if let Some(at) = there {
            self.me.eye.jump((at.x, at.y));
        }
    }

    /// `by`: how many further, going round.
    fn next_group(&mut self, a: Around, by: u8) {
        let mut number = self.group.max(1);
        for _ in 0..GROUPS {
            number = (number - 1 + by) % GROUPS as u8 + 1;
            if !self.me.selection.group(number).is_empty() {
                return self.choose_group(a, number, true);
            }
        }
    }

    /// The selected ones become the first group that is free.
    fn keep_group(&mut self) {
        let free = (1..=GROUPS as u8).find(|&n| self.me.selection.group(n).is_empty());
        let number = free.unwrap_or(GROUPS as u8);
        self.group = number;
        self.todo.push(Action::SetGroup(number));
    }

    /// Chooses the work area of the selected building, by the button on its
    /// page.
    fn choose_area(&mut self, a: Around) {
        if self.me.selection.building().is_none() {
            return;
        }
        if self.ui.page() != Some(Page::Selected) {
            self.ui.show(Page::Selected);
        }
        if !self.press_act(a, |act| matches!(act, Act::Mode(Aim::WorkArea(_)))) && self.ui.is_small() {
            self.ui.close();
        }
    }

    /// The selected building stops or goes on, or all of its kind do the same.
    fn stop_work(&mut self, a: Around, all: bool) {
        use wusel_s3::kinds::Priority::Stopped;
        let building = self.me.selection.building().and_then(|id| a.state.buildings.get(id));
        let Some(b) = building.filter(|b| b.priorities().contains(&Stopped)) else { return };
        let stopped = b.priority == Stopped;
        let work = if stopped { Work::Normal } else { Work::Stopped };
        let alike = |o: &&wusel_s3::building::Building| {
            all && o.player == b.player && o.kind == b.kind && o.priorities().contains(&Stopped) && (o.priority == Stopped) == stopped
        };
        let others = a.state.buildings.iter().filter(alike).map(|o| o.id).filter(|id| *id != b.id);
        let ids: Vec<BuildingId> = std::iter::once(b.id).chain(others).collect();
        self.todo.extend(ids.into_iter().map(|id| Action::SetWork { building: id.0 as u64, work }));
    }

    /// Units of a kind for the pages about specialists.
    pub fn choose_kind(&mut self, a: Around, kind: MovableKind, reach: wusel_ui_s3::game::Reach) {
        use wusel_ui_s3::game::Reach;
        let all = self.own(a.state).filter(|m| m.kind == kind || m.kind.arm().is_some() && m.kind.arm() == kind.arm());
        match reach {
            Reach::All => {
                let ids = all.map(|m| m.id).collect();
                self.me.selection.choose(a.state, ids, false);
            }
            Reach::Visible => {
                let seen = self.seen(a.shared);
                let ids = all.filter(|m| self.in_view(&seen, m.pos)).map(|m| m.id).collect();
                self.me.selection.choose(a.state, ids, false);
            }
            Reach::One => {
                let ids: Vec<MovableId> = all.map(|m| m.id).collect();
                let last = self.me.selection.movables().first().copied();
                let next = ids.iter().copied().filter(|&id| Some(id) > last).min();
                self.choose_and_go(a, next.or_else(|| ids.iter().copied().min()));
            }
        }
    }

    /// Whether the player sees a place in their view, for sounds.
    pub fn sees(&self, shared: &Shared, p: Pos) -> bool {
        let (x, y) = p.xy();
        self.land(shared).fog(x, y) >= VISIBLE
    }
}

pub use wusel_input::speed::next as speed;

/// The one after another in a list, or before it; it goes round.
fn neighbour<T: Copy + Ord>(all: &[T], of: T, back: bool) -> Option<T> {
    let mut all = all.to_vec();
    all.sort_unstable();
    let next = if back { all.iter().rev().find(|i| **i < of).or(all.last()) } else { all.iter().find(|i| **i > of).or(all.first()) };
    next.copied()
}

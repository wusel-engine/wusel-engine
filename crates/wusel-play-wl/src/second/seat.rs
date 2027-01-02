// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows of Settlers II of one person at the screen: what their keys, controller or fingers do in
//! them and on the land, and what comes of it.

use super::answers::{Answers, Minis, Own as Mine, Stand};
use super::{Memo, Windows, orders, overlay, pages, pt, questions};
use crate::act::Topic;
use crate::keys::Own;
use crate::options::{Drag, Options, PadStyle};
use crate::out::Out;
use crate::seat::{Around, Place, Road, World, is_joined, nearest_person, node_at, speed};
use std::sync::Arc;
use wusel_drawings::pointers::Sign;
use wusel_formats_wl::model::BuildingId;
use wusel_gpu::layout::Area;
use wusel_input::action::{Action as Do, Context};
use wusel_input::entry::{self, Entry, Field};
use wusel_input::hints::Hints;
use wusel_input::lookup::Asked;
use wusel_input::mapper::{Act as Input, Phase};
use wusel_s2::geometry::{Dir, Pt};
use wusel_ui_s2::game::{Action, Building, Click, Extra, Game, Inside, Point};
use wusel_ui_s2::geom::Rect;
use wusel_ui_s2::input::{Button, Event, Key, Way};
use wusel_ui_s2::item::{Item, Kind, row_height};
use wusel_ui_s2::look::Part;
use wusel_ui_s2::window::Window;
use wusel_ui_s2::{Seat as Screen, Ui, told};
use wusel_wl::{Order, State};

/// What is moved with a held button or finger.
#[derive(Clone, Copy)]
enum Held {
    /// The land. `origin`: where the pointer goes back to.
    Map { last: (f32, f32), origin: (f32, f32), land: bool },
    /// The view turns around the land: only in 3D. `moved`: it has done so.
    Turn { last: (f32, f32), origin: (f32, f32), moved: bool },
    /// Something in a window, as if with this button.
    Window(Button),
    /// A list, by a finger.
    List { y: f32 },
}

/// What the match is like now.
#[derive(Clone, Copy)]
pub struct Here<'a> {
    pub a: Around<'a>,
    pub stand: Stand<'a>,
}

/// The windows of one seat, and what belongs to them.
pub struct Panel {
    pub ui: Ui,
    /// To be done with the next picture, in this order.
    todo: Vec<Action>,
    memo: Memo,
    pub minis: Minis,
    held: Option<Held>,
    /// A window was opened with the pointer; whoever has a controller goes on with its buttons.
    focus: bool,
    /// What the interface was last fitted to.
    sized: Option<(Area, Screen, u32)>,
    /// Its size if the player wants nothing else.
    near: u32,
    can_warp: bool,
    /// The windows of the last picture, in the interface's own pixels.
    shown: Vec<(Window, Rect)>,
    /// The field that the keyboard of the system is for.
    field: Option<Field>,
}

fn answers<'a>(h: Here<'a>, place: &'a Place, memo: &'a Memo, minis: &'a Minis) -> Answers<'a> {
    let (camera, (w, high)) = (place.camera(), place.area.size());
    let (x, y) = h.a.land.node_at(place.eye.center);
    let view = ((w as f32 / camera.zoom / 64.0) as u16, (high as f32 / camera.zoom / 32.0) as u16);
    let center = h.a.land.size.wrap(x, y);
    Answers::new(h.a, h.stand, Mine { player: place.seat.player, memo, read: &place.read, shown: &place.shown, minis, center, view })
}

impl Panel {
    pub fn new(stand: Stand, windows: Option<&Windows>) -> Panel {
        let options = windows.map_or_else(wusel_ui_s2::Options::vanilla, |w| w.ui);
        let mut ui = Ui::new(stand.book.look.clone(), options, 640, 480, Screen::Desk);
        ui.key_help = windows.and_then(|w| w.key_help.clone());
        Panel {
            ui,
            todo: Vec::new(),
            memo: Memo::default(),
            minis: Minis::default(),
            held: None,
            focus: false,
            sized: None,
            near: 1,
            can_warp: false,
            shown: Vec::new(),
            field: None,
        }
    }

    /// Other options while the match goes on.
    pub fn set_options(&mut self, windows: &Windows) {
        self.ui.options = windows.ui;
        self.ui.key_help = windows.key_help.clone();
        self.sized = None;
    }

    /// Another state.
    pub fn reset(&mut self) {
        self.ui.close_all();
        self.todo.clear();
        self.memo = Memo::default();
        self.minis.forget();
    }

    /// Fits them to the view. Gives their size in pixels of the screen.
    pub fn place(&mut self, options: &Options, area: Area, couch: bool) -> f32 {
        let screen = if couch { Screen::Couch } else { Screen::Desk };
        self.near = options.ui_scale.map_or_else(|| self.ui.fitting_scale(area.w, area.h, screen), |s| s.round() as u32).max(1);
        let scale = self.sized_by(options.panel_size, area);
        if self.sized.replace((area, screen, scale)) != Some((area, screen, scale)) {
            self.ui.resize(area.w, area.h, screen, Some(scale));
        }
        scale as f32
    }

    /// How large they would be with this in place of what the player wants.
    pub fn sized_by(&self, times: f32, area: Area) -> u32 {
        Ui::sized(self.near, (times * 100.0).round() as u32, area.w, area.h)
    }

    /// With every picture.
    pub fn frame(&mut self, place: &mut Place, h: Here, can_warp: bool) {
        self.can_warp = can_warp;
        self.ui.paused = h.a.mode.paused;
        self.ui.aid = (place.touch && place.seat.player.is_some()).then_some(place.shown.places);
        self.ui.touch = place.touch;
        self.ui.system_keyboard = entry::SYSTEM && (place.touch || !matches!(place.hints, Hints::Pad(_)));
        let (corner, scale) = ([place.area.x, place.area.y], self.ui.scale());
        self.ui.fingers = place.fingers.iter().map(|b| b.clone().within(corner, scale)).collect();
        self.settle_focus(place, h);
        let actions = self.ui.tick(&answers(h, place, &self.memo, &self.minis), (h.a.clock * 1000.0) as u64);
        self.todo.extend(actions);
        // (some actions lead to others)
        for _ in 0..20 {
            let todo = std::mem::take(&mut self.todo);
            if todo.is_empty() {
                break;
            }
            todo.into_iter().for_each(|action| self.act(place, h, action));
        }
        self.update_worlds(place, h);
        place.road = self.ui.road().map(|r| Road {
            dirs: r.route.iter().map(|d| orders::dir(*d)).collect(),
            nodes: r.points.iter().map(|p| pt(*p)).collect(),
            water: r.water.then_some(h.a.state.longest_waterway),
        });
        let game = answers(h, place, &self.memo, &self.minis);
        self.shown = self.ui.shown(&game).into_iter().map(|w| (w.window, w.at)).collect();
        self.field = self.entry(place, &game);
    }

    // --- What others want to know ---

    /// Is there a window at this point of the view?
    pub fn covers(&self, at: [f32; 2]) -> bool {
        let (x, y) = self.own(at);
        self.shown.iter().any(|w| w.1.contains(x, y))
    }

    pub fn is_dragging(&self) -> bool {
        self.held.is_some()
    }

    /// Where the hand began to drag the land, if it does.
    pub fn drags_map(&self) -> Option<(f32, f32)> {
        match self.held {
            Some(Held::Map { origin, .. } | Held::Turn { origin, .. }) => Some(origin),
            _ => None,
        }
    }

    /// The mouse goes back to where it began to move the land, if it has left that.
    pub fn back_to_origin(&mut self) -> Option<(f32, f32)> {
        let Some(Held::Map { last, origin, .. } | Held::Turn { last, origin, .. }) = &mut self.held else { return None };
        (std::mem::replace(last, *origin) != *origin).then_some(*origin)
    }

    /// What a click does here, for pointers that show it.
    pub fn sign(&self) -> Sign {
        match (&self.held, self.ui.cursor()) {
            (Some(Held::Map { .. } | Held::Turn { .. }), _) | (_, Part::HandScroll) => Sign::Scroll,
            (_, Part::HandDown) => Sign::Hand,
            (_, Part::HandRoad) => Sign::Road,
            _ => Sign::Arrow,
        }
    }

    pub fn field(&self) -> Option<Field> {
        self.field.clone()
    }

    /// The building whose window is open.
    pub fn open_house(&self) -> Option<Point> {
        self.ui.windows().iter().rev().find_map(|w| if let Window::House(p) = w { Some(*p) } else { None })
    }

    /// The same by its name in the data.
    pub fn open_kind(&self, state: &State) -> Option<String> {
        let kind = state.as_building(orders::house_at(state, pt(self.open_house()?))?)?.meant();
        Some(state.data.buildings[kind.index()].object.name.clone())
    }

    /// Where its window lies in the interface.
    pub fn house(&self) -> Option<Rect> {
        let at = Window::House(self.open_house()?);
        self.shown.iter().find(|w| w.0 == at).map(|w| w.1)
    }

    /// Something of the interface in pixels of the whole window.
    pub fn on_screen(&self, place: &Place, at: Rect) -> [f32; 4] {
        let k = self.ui.scale() as f32;
        [place.area.x as f32 + at.x as f32 * k, place.area.y as f32 + at.y as f32 * k, at.w as f32 * k, at.h as f32 * k]
    }

    /// A point of the view in the interface's own pixels.
    fn own(&self, at: [f32; 2]) -> (i32, i32) {
        let k = self.ui.scale() as f32;
        ((at[0] / k) as i32, (at[1] / k) as i32)
    }

    /// What the keys mean at the moment.
    pub fn contexts(&self, place: &Place, options: &Options) -> Vec<Context> {
        let pad = matches!(place.hints, Hints::Pad(_));
        // (fingers and a controller have letters on the screen, or the keyboard of the system)
        let keys = !pad && !place.touch || self.ui.is_writing();
        let naming = match self.ui.windows().last() {
            Some(Window::Save | Window::Letters) => keys,
            Some(Window::Extra(e)) => questions::is_written(e.kind) && keys,
            _ => false,
        };
        if place.typing.is_some() || naming {
            return vec![Context::Text, Context::Pointing, Context::Global];
        }
        let steps = match place.hints {
            Hints::Pad(_) => options.pad == PadStyle::Strategy,
            Hints::Keys => place.alone,
            Hints::None => false,
        };
        if steps && self.ui.wants_keys() {
            vec![Context::Menu, Context::Match, Context::Global]
        } else {
            vec![Context::Match, Context::Global]
        }
    }

    fn entry(&self, place: &Place, game: &dyn Game) -> Option<Field> {
        let of = |kind: u64, turn: u32, text: &str, most: usize, at: Rect| {
            let scale = self.ui.scale() as f32;
            let at = [at.y, at.y + at.h].map(|y| place.area.y as f32 + y as f32 * scale);
            let id = (place.number as u64) << 40 | kind << 32 | u64::from(turn);
            Some(Field { id, text: text.into(), most, at: Some(at), ..Field::default() })
        };
        if let Some(t) = &place.typing {
            return of(0, place.turns, &t.text, crate::seat::CHAT_LENGTH, overlay::line(&self.ui));
        }
        let w = self.ui.writing(game)?;
        of(1, w.turn, &w.text, w.most, w.at)
    }

    /// What the screen shows, in words.
    fn asked(&self, place: &Place, h: Here) -> Asked {
        let game = answers(h, place, &self.memo, &self.minis);
        let area = [place.area.x, place.area.y, place.area.w, place.area.h];
        let (open, seen) = told::told(&self.ui, &game);
        let mut asked = Asked { player: place.seat.player, area, open, ..Asked::default() };
        for t in seen {
            asked.see([t.at.x, t.at.y, t.at.w, t.at.h].map(|v| v as f32), self.ui.scale() as f32, &t.name, &t.note);
        }
        asked.house = self.open_kind(h.a.state);
        if place.seat.player.is_some() {
            asked.goal = crate::pages::goals(&game.ask());
            // (how a free match is won is nothing of its own)
            let free = h.a.state.script.as_ref().is_some_and(|s| !s.win_condition.is_empty());
            asked.own_goal = !free && asked.goal.iter().any(|g| !g.0.is_empty());
        }
        asked.point(place.pointer);
        asked
    }

    // --- Input ---

    /// Gives something to the windows. `true`: it was for them.
    fn feed(&mut self, place: &mut Place, h: Here, event: Event) -> bool {
        place.chosen = self.ui.chosen_point().map(pt).or(place.chosen);
        let reply = self.ui.event(&answers(h, place, &self.memo, &self.minis), event);
        self.todo.extend(reply.actions);
        self.jump(place, h);
        reply.taken
    }

    /// Where they want to have a mouse's pointer.
    fn jump(&mut self, place: &mut Place, h: Here) {
        let Some((x, y)) = self.ui.take_jump() else { return };
        if !self.can_warp || place.touch || place.hints != Hints::None {
            return;
        }
        let k = self.ui.scale() as f32;
        place.pointer = (place.area.x as f32 + (x as f32 + 0.5) * k, place.area.y as f32 + (y as f32 + 0.5) * k);
        place.warp = Some(place.pointer);
        self.move_pointer(place, h);
    }

    fn move_pointer(&mut self, place: &mut Place, h: Here) {
        let [x, y] = place.local();
        self.feed(place, h, Event::Moved { x, y });
    }

    pub fn pointer_moved(&mut self, place: &mut Place, h: Here, x: f32, y: f32) {
        place.pointer = (x, y);
        match &mut self.held {
            Some(Held::Map { last, land, .. }) => {
                let from = std::mem::replace(last, (x, y));
                // (the original moves the view twice as far as the mouse)
                place.drag_land(h.a, from, *land, 2.0);
            }
            Some(Held::Turn { last, moved, .. }) => {
                let from = std::mem::replace(last, (x, y));
                *moved |= from != (x, y);
                place.turn(h.a, [x - from.0, y - from.1]);
            }
            Some(Held::List { y: last }) => {
                let row = (row_height(&self.ui.look) * self.ui.scale() as i32) as f32;
                let rows = ((y - *last) / row).trunc();
                *last += rows * row;
                for _ in 0..rows.abs() as u32 / 3 + u32::from(rows != 0.0) {
                    self.feed(place, h, Event::Wheel(rows.signum() as i32));
                }
                return;
            }
            _ => {}
        }
        self.move_pointer(place, h);
    }

    pub fn input(&mut self, place: &mut Place, h: Here, input: Input) {
        match input.context {
            Context::Text => self.input_text(place, h, input),
            Context::Menu => self.input_menu(place, h, input),
            Context::Global if input.phase == Phase::Down => match input.action {
                Do::Fullscreen => place.out.push(Out::Fullscreen),
                Do::Screenshot => place.out.push(Out::Screenshot),
                Do::Report => self.todo.push(Action::Report),
                _ => {}
            },
            _ => self.input_match(place, h, input),
        }
    }

    fn input_text(&mut self, place: &mut Place, h: Here, input: Input) {
        if place.typing.is_some() {
            return place.input_text(input);
        }
        let key = match input.action {
            Do::Confirm => Key::Confirm,
            Do::Cancel | Do::Back => Key::Back,
            Do::DeleteLetter => Key::Erase,
            _ => return,
        };
        if input.phase != Phase::Up {
            self.feed(place, h, Event::Key(key));
        }
    }

    /// Letters that are not for the others.
    pub fn typed(&mut self, place: &mut Place, h: Here, text: &str) {
        text.chars().for_each(|c| _ = self.feed(place, h, Event::Letter(c)));
    }

    /// What the keyboard of the system says besides letters.
    pub fn entered(&mut self, place: &mut Place, h: Here, what: Entry) {
        if let Some(act) = what.act() {
            self.input(place, h, act);
        } else if what == Entry::Closed {
            if place.typing.is_some() { place.put_aside() } else { self.ui.stop_writing() }
        }
    }

    /// Buttons walk through the windows.
    fn input_menu(&mut self, place: &mut Place, h: Here, input: Input) {
        let way = match input.action {
            Do::Click | Do::RightClick => return self.input_match(place, h, input),
            Do::Up => Way::Up,
            Do::Down => Way::Down,
            Do::Left => Way::Left,
            Do::Right => Way::Right,
            Do::ListUp | Do::ListDown if input.phase == Phase::Step => return self.input_match(place, h, input),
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
                    self.feed(place, h, Event::Key(key));
                }
                return;
            }
        };
        if matches!(input.phase, Phase::Down | Phase::Repeat) {
            self.feed(place, h, Event::Focus(way));
        }
    }

    fn input_match(&mut self, place: &mut Place, h: Here, input: Input) {
        let a = h.a;
        let (down, up) = (input.phase == Phase::Down, input.phase == Phase::Up);
        match input.action {
            Do::Select | Do::Click if down => {
                self.held = None;
                // (a finger has not moved the pointer there before)
                self.move_pointer(place, h);
                let before = self.ui.windows().len();
                if !self.feed(place, h, Event::Pressed(Button::Left))
                    && !self.is_stopped()
                    && let Some(at) = place.node(a)
                {
                    self.press_point(place, h, at);
                }
                self.focus |= self.ui.windows().len() != before;
            }
            Do::Select | Do::Click if up => {
                self.feed(place, h, Event::Released(Button::Left));
                self.focus = true;
            }
            Do::Order | Do::RightClick if down => {
                self.move_pointer(place, h);
                let taken = self.feed(place, h, Event::Pressed(Button::Right));
                self.feed(place, h, Event::Released(Button::Right));
                if !taken && a.options.quick_orders {
                    self.quick_order(place, h);
                }
            }
            Do::DragMap if down => self.begin_drag(place, h),
            Do::DragMap if up => {
                if let Some(Held::Window(button)) = self.held.take() {
                    self.feed(place, h, Event::Released(button));
                }
            }
            Do::TurnMap if down => {
                self.begin_drag(place, h);
                if let Some(Held::Map { last, origin, .. }) = self.held {
                    self.held = Some(Held::Turn { last, origin, moved: false });
                }
            }
            Do::TurnMap if up => match self.held.take() {
                Some(Held::Window(button)) => _ = self.feed(place, h, Event::Released(button)),
                // (only pressed: back to how the flat picture shows it)
                Some(Held::Turn { moved: false, .. }) => place.straighten(a),
                _ => {}
            },
            Do::Walk if down => place.stand(a),
            Do::TurnLeft | Do::TurnRight | Do::TiltUp | Do::TiltDown if input.phase == Phase::Step => place.turn_step(a, input),
            // (held buttons zoom in `Place::glide`)
            Do::ZoomIn | Do::ZoomOut | Do::ListUp | Do::ListDown => {
                let way = if matches!(input.action, Do::ZoomIn | Do::ListUp) { 1.0 } else { -1.0 };
                let list = matches!(input.action, Do::ListUp | Do::ListDown);
                if input.phase == Phase::Step && !self.feed(place, h, Event::Wheel(way as i32)) && !list {
                    place.zoom(a, 1.15f32.powf(way * input.amount.abs()));
                }
            }
            // (the key that has asked is a yes, too; but nobody gives up who only wanted to write)
            Do::Chat | Do::TeamChat if down && self.asked_for(None) && !self.asked_for(Some(questions::RESIGN)) => {
                _ = self.feed(place, h, Event::Key(Key::Confirm));
            }
            Do::QuickLoad if down && self.asked_for(Some(questions::LOAD)) => _ = self.feed(place, h, Event::Key(Key::Confirm)),
            Do::Chat | Do::TeamChat if down && a.mode.chat => place.write(input.action == Do::TeamChat),
            Do::Draw if down => place.draws = true,
            Do::Draw if up => {
                if std::mem::take(&mut place.draws) {
                    self.signal(place, h, Do::Draw);
                }
                place.out.push(Out::Drawn { seat: place.number });
            }
            action if down => self.key(place, h, action),
            _ => {}
        }
    }

    /// A question waits for an answer: this one, or any.
    fn asked_for(&self, kind: Option<u16>) -> bool {
        matches!(self.ui.windows().last(), Some(Window::Extra(e)) if e.is_question() && kind.is_none_or(|k| k == e.kind))
    }

    /// Asks whether to load the match saved last: the question, what it is about, and the keys.
    pub fn ask_to_load(&mut self, place: &Place, h: Here, words: [String; 3]) {
        self.memo.load = Some(words);
        self.open(place, h, Window::Extra(Extra { kind: questions::LOAD, ..Extra::default() }));
    }

    /// Nothing can be done on the land while the time stands still, as in the original.
    fn is_stopped(&self) -> bool {
        self.ui.paused && !self.ui.options.busy_pause
    }

    fn signal(&self, place: &mut Place, h: Here, what: Do) {
        if !self.is_over(place, h) {
            place.signal_here(h.a, what);
        }
    }

    fn key(&mut self, place: &mut Place, h: Here, action: Do) {
        let a = h.a;
        let window = match action {
            Do::Ping | Do::PingAttack | Do::PingDefend => return self.signal(place, h, action),
            Do::NextOfKind | Do::PreviousOfKind => return self.next_house(place, h, action == Do::PreviousOfKind),
            Do::StopWork | Do::StopWorkOfKind => return self.stop_work(place, h, action == Do::StopWorkOfKind),
            Do::RepeatBuilding => {
                let kind = place.placed.filter(|_| !self.is_over(place, h));
                if let Some((kind, at)) = kind.zip(place.node(a)) {
                    self.todo.push(Action::Build(super::point(at), Building::Other(kind.0)));
                }
                return;
            }
            Do::Numbers => {
                place.no_numbers = !place.no_numbers;
                return;
            }
            Do::ZoomReset => return place.zoom_usual(a),
            Do::NormalSpeed if !a.mode.network => return place.out.push(Out::Speed(1.0)),
            Do::Faster | Do::Slower if !a.mode.network => return place.out.push(Out::Speed(speed(a.mode.speed, action == Do::Faster))),
            Do::QuickSave => return place.out.push(Out::Save),
            Do::QuickLoad if !a.mode.network => return place.out.push(Out::Load),
            Do::SwitchLook if !a.options.look_switch.is_empty() => return place.out.push(Out::SwitchLook),
            Do::ChooseSize | Do::NextSize | Do::PreviousSize => return place.out.push(Out::Display(action)),
            Do::RelationColours => return place.out.push(Out::RelationColours),
            Do::Standing if a.options.standing.is_some() => return place.out.push(Out::Standing),
            Do::Chains if a.options.chains.is_some() => {
                let game = answers(h, place, &self.memo, &self.minis);
                let house = self.open_house().and_then(|at| game.house(at)).map(|h| h.kind);
                return self.todo.push(Action::Chains(house));
            }
            Do::Statistics => Window::Statistics,
            other => match a.keys.own(other) {
                Some(Own::LastPlace) => return place.eye.back(),
                Some(Own::MainMenu) => Window::MainMenu,
                Some(Own::Names) => return self.todo.push(Action::ToggleNames),
                Some(Own::Status) => return self.todo.push(Action::ToggleProductivity),
                Some(Own::Levels) => {
                    place.shown.soldiers = !place.shown.soldiers;
                    return;
                }
                Some(Own::WareNumbers) => Window::Merchandise,
                Some(Own::BuildingNumbers) => Window::Buildings,
                Some(Own::SoldierNumbers) => Window::Statistics,
                Some(Own::Objectives) => Window::Mission,
                Some(Own::Players) => Window::Diplomacy,
                Some(Own::Help) if a.options.help.is_some() => return self.todo.push(Action::Help),
                Some(Own::Help) => Window::Extra(Extra { kind: pages::HELP, ..Extra::default() }),
                Some(Own::SkipMinute) if !a.mode.network => return place.out.push(Out::SkipMinute),
                Some(Own::SkipMinute) => return,
                Some(Own::Quit) if a.options.client_asks => return place.out.push(Out::AskToLeave),
                Some(Own::Quit) => Window::EndGame,
                Some(Own::NewsPlace) => {
                    let all = place.seat.player.map(|p| &a.state.players[usize::from(p)].messages);
                    let last = all.and_then(|m| m.iter().rev().find_map(|m| m.at));
                    return place.signal.take().or(last).into_iter().for_each(|p| place.eye.jump(a.land, p));
                }
                None => return self.ui_key(place, h, other),
            },
        };
        self.toggle(place, h, window);
    }

    /// The keys that the windows know themselves.
    fn ui_key(&mut self, place: &mut Place, h: Here, action: Do) {
        let key = match action {
            Do::Cancel => Key::Back,
            Do::GameMenu => Key::GameMenu,
            Do::Pause => Key::Pause,
            Do::GoHome => Key::Headquarters,
            Do::Messages => Key::Messages,
            Do::MinimapView => Key::Map,
            Do::BuildingSites => Key::Aid,
            Do::GoodsMenu => Key::Stock,
            _ => return,
        };
        let taken = self.feed(place, h, Event::Key(key));
        // Escape with nothing to close.
        let keys = !matches!(place.hints, Hints::Pad(_)) && (h.a.options.quick_orders || h.a.keys.layout.same);
        if key == Key::Back && !taken && keys {
            self.toggle(place, h, Window::GameMenu);
        }
        self.focus = key != Key::Back;
    }

    // --- Windows ---

    pub fn toggle(&mut self, place: &Place, h: Here, window: Window) {
        self.ui.toggle(&answers(h, place, &self.memo, &self.minis), window);
        self.focus = true;
    }

    /// Opens it unless it is there.
    pub fn open(&mut self, place: &Place, h: Here, window: Window) {
        if !self.ui.windows().contains(&window) {
            self.toggle(place, h, window);
        }
    }

    /// The window that is nearest to one of this crate's own. `closes`: if it is there already.
    pub fn open_topic(&mut self, place: &mut Place, h: Here, topic: &Topic, closes: bool) {
        let window = match topic {
            Topic::Place(p) => return self.press_point(place, h, *p),
            Topic::Building(id) => match h.a.state.as_building(*id) {
                Some(b) => Window::House(super::point(b.at)),
                None => return,
            },
            Topic::Messages => Window::Post,
            Topic::SmallMap => Window::Map,
            Topic::Stock => Window::Stock,
            Topic::Statistics | Topic::SoldierStatistics => Window::Statistics,
            Topic::WareStatistics => Window::Merchandise,
            Topic::BuildingStatistics => Window::Buildings,
            Topic::Objectives => Window::Mission,
            Topic::Players => Window::Diplomacy,
            Topic::MainMenu => Window::GameMenu,
            Topic::Encyclopedia => Window::Extra(Extra { kind: pages::HELP, ..Extra::default() }),
            Topic::Economy(_) => Window::Extra(Extra { kind: pages::STOCKS, ..Extra::default() }),
            _ => return,
        };
        if closes { self.toggle(place, h, window) } else { self.open(place, h, window) }
    }

    /// All buildings of the kind of the one there, which comes first, in the order in which its window goes on
    /// to the next.
    fn alike(game: &dyn Game, at: Point) -> Vec<Point> {
        let mut all = vec![at];
        while let Some(next) = all.last().and_then(|p| game.next_house(*p)).filter(|p| !all.contains(p)) {
            all.push(next);
        }
        all
    }

    /// From the open window of a building to that of another one of its kind.
    fn next_house(&mut self, place: &Place, h: Here, back: bool) {
        let Some(at) = self.open_house() else { return };
        let game = answers(h, place, &self.memo, &self.minis);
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
    fn stop_work(&mut self, place: &Place, h: Here, all: bool) {
        let Some(at) = self.open_house().filter(|_| place.seat.player.is_some()) else { return };
        let game = answers(h, place, &self.memo, &self.minis);
        let stopped = |at: Point| match game.house(at)?.inside {
            Inside::Work(w) => Some(w.stopped),
            _ => None,
        };
        let Some(now) = stopped(at) else { return };
        let all = if all { Self::alike(&game, at) } else { vec![at] };
        let all: Vec<Point> = all.into_iter().filter(|p| stopped(*p) == Some(now)).collect();
        self.todo.extend(all.into_iter().map(|at| Action::Production { at, stopped: !now }));
    }

    /// The item of the topmost window at the pointer.
    fn item(&self, place: &Place, h: Here) -> Option<Item> {
        let (x, y) = self.own(place.local());
        let shown = self.ui.shown(&answers(h, place, &self.memo, &self.minis));
        let window = shown.iter().rev().find(|w| w.at.contains(x, y))?;
        let (x, y) = (x - window.at.x, y - window.at.y);
        let large = |k: &Kind| matches!(k, Kind::List { .. } | Kind::Page { .. } | Kind::World { .. } | Kind::Map { .. });
        window.placed.items.iter().rev().find(|i| i.at.contains(x, y) && (i.is_live() || large(&i.kind))).cloned()
    }

    /// Is the pointer over one of the windows?
    fn is_over(&self, place: &Place, h: Here) -> bool {
        let (x, y) = self.own(place.local());
        self.ui.shown(&answers(h, place, &self.memo, &self.minis)).iter().any(|w| w.at.contains(x, y))
    }

    fn begin_drag(&mut self, place: &mut Place, h: Here) {
        self.move_pointer(place, h);
        if !self.is_over(place, h) {
            let land = place.touch || h.a.options.drag == Drag::Land;
            self.held = Some(Held::Map { last: place.pointer, origin: place.pointer, land });
            return;
        }
        self.held = match self.item(place, h) {
            Some(Item { kind: Kind::World { .. }, .. }) => {
                self.feed(place, h, Event::Pressed(Button::Right));
                Some(Held::Window(Button::Right))
            }
            Some(Item { kind: Kind::List { .. } | Kind::Page { .. }, .. }) if place.touch => Some(Held::List { y: place.pointer.1 }),
            _ if place.touch => {
                self.feed(place, h, Event::Pressed(Button::Left));
                Some(Held::Window(Button::Left))
            }
            _ => None,
        };
    }

    // --- The land ---

    /// Somebody presses a place of the land.
    pub fn press_point(&mut self, place: &mut Place, h: Here, at: Pt) {
        place.chosen = Some(at);
        let actions = self.ui.press_point(&answers(h, place, &self.memo, &self.minis), super::point(at));
        self.todo.extend(actions);
        self.jump(place, h);
        self.focus = true;
    }

    /// A road from an own flag, or a new flag, without a window.
    fn quick_order(&mut self, place: &mut Place, h: Here) {
        if place.seat.player.is_none() {
            return;
        }
        if self.ui.road().is_some() {
            self.feed(place, h, Event::Key(Key::Back));
            return;
        }
        let Some(p) = place.node(h.a) else { return };
        let at = super::point(p);
        let node = answers(h, place, &self.memo, &self.minis).node(at);
        if node.flag.is_some() {
            self.ui.close_all();
            let actions = self.ui.start_road(at, false);
            self.todo.extend(actions);
            self.focus = false;
        } else if node.free_for_flag {
            self.todo.push(Action::SetFlag(at));
        } else {
            self.press_point(place, h, p);
        }
    }

    /// After all input of a frame: a controller goes on inside a window that was opened with the pointer.
    fn settle_focus(&mut self, place: &mut Place, h: Here) {
        let steps = self.contexts(place, h.a.options).first() == Some(&Context::Menu);
        if std::mem::take(&mut self.focus) && steps {
            self.move_pointer(place, h);
            self.feed(place, h, Event::Focus(Way::Down));
        }
    }

    /// Observation windows that were opened or closed.
    fn update_worlds(&mut self, place: &mut Place, h: Here) {
        let windows = self.ui.windows();
        place.worlds.retain(|n, _| windows.contains(&Window::World(*n)));
        for window in windows {
            let Window::World(n) = window else { continue };
            if place.worlds.contains_key(&n) {
                continue;
            }
            let mut eye = place.eye.clone();
            eye.zoom = 1.0;
            if let Some(at) = place.chosen {
                eye.look_at(h.a.land, at);
            }
            place.worlds.insert(n, World { eye, follow: None });
        }
    }

    // --- What comes of it ---

    fn act(&mut self, place: &mut Place, h: Here, action: Action) {
        let a = h.a;
        if action.is_command() {
            return self.order(place, h, action);
        }
        match action {
            Action::Note(o) if o.kind == orders::LOAD => place.out.push(Out::LoadNow),
            Action::Note(o) => {
                if let Some(player) = place.rules(a.state) {
                    orders::remember(a.state, player, &mut self.memo, &o);
                }
            }
            Action::GoTo(p) => place.eye.jump(a.land, pt(p)),
            Action::GoBack => place.eye.back(),
            Action::DeleteMessage(id) => {
                place.read.read.insert(id);
                place.read.archived.insert(id);
            }
            Action::ToggleAid => place.shown.places = !place.shown.places,
            Action::ToggleNames => place.shown.names = !place.shown.names,
            Action::ToggleProductivity => place.shown.status = !place.shown.status,
            Action::ToggleZoom => {
                let zoom = if place.eye.zoom > 1.5 { 1.0 } else { 2.0 };
                place.zoom_land(a, zoom, zoom / place.eye.zoom, [0.0; 2]);
            }
            Action::SwitchLook => place.out.push(Out::SwitchLook),
            Action::Standing => place.out.push(Out::Standing),
            Action::Settings => place.out.push(Out::Settings),
            Action::TryThings => place.out.push(Out::TryThings),
            Action::Report => {
                let area = [place.area.x, place.area.y, place.area.w, place.area.h];
                place.out.push(Out::Report { player: place.seat.player, area });
            }
            Action::Chains(house) => {
                let front = told::front(&self.ui, &answers(h, place, &self.memo, &self.minis));
                let beside = self.on_screen(place, front);
                let house = house.and_then(Building::other).and_then(|n| a.state.data.buildings.get(usize::from(n)));
                let area = [place.area.x, place.area.y, place.area.w, place.area.h];
                let player = place.seat.player.unwrap_or(0);
                place.out.push(Out::Chains { seat: place.number, player, house: house.map(|b| b.object.name.clone()), area, beside });
            }
            Action::Help => {
                let asked = self.asked(place, h);
                place.out.push(Out::Help(asked.into()));
            }
            Action::TogglePause => place.out.push(Out::Pause(!a.mode.paused)),
            Action::ToggleSpeed => {
                let now = a.mode.speed;
                place.out.push(Out::Speed(if now > 1.0 { 1.0 } else { speed(speed(now.max(1.0), true), true) }));
            }
            Action::Saves { load } => place.out.push(Out::Saves { load }),
            Action::Save(_) => place.out.push(Out::Save),
            Action::Load(_) => place.out.push(Out::Load),
            Action::AskToLeave => place.out.push(Out::AskToLeave),
            Action::Quit => place.out.push(Out::Leave),
            Action::Answer { question, choice } => {
                place.out.extend(place.seat.player.map(|player| Out::Answer { player, question, choice }));
            }
            // (news make their own sound here)
            Action::Play(Click::Pigeon) => {}
            Action::Play(_) => place.out.push(crate::seat::click(place.number)),
            Action::PressWorld { window, x, y } => self.press_world(place, h, window, [x as f32, y as f32]),
            Action::MoveWorld { window, dx, dy } => {
                if let Some(world) = place.worlds.get_mut(&window) {
                    world.follow = None;
                    world.eye.scroll(a.land, place.k, [dx as f32, dy as f32]);
                }
            }
            Action::ZoomWorld { window } => {
                if let Some(world) = place.worlds.get_mut(&window) {
                    world.eye.zoom = if world.eye.zoom > 1.5 { 1.0 } else { 2.0 };
                }
            }
            Action::GoToWorld { window } => {
                if let Some(center) = place.worlds.get(&window).map(|w| w.eye.center) {
                    let (x, y) = a.land.node_at(center);
                    place.eye.jump(a.land, a.land.size.wrap(x, y));
                    place.eye.center = center;
                }
            }
            Action::FollowInWorld { window } => {
                if let Some(world) = place.worlds.get_mut(&window) {
                    world.follow = match world.follow {
                        Some(_) => None,
                        None => nearest_person(a, &world.eye),
                    };
                }
            }
            _ => {}
        }
    }

    fn press_world(&mut self, place: &mut Place, h: Here, window: u32, at: [f32; 2]) {
        let Some(world) = place.worlds.get(&window) else { return };
        let game = answers(h, place, &self.memo, &self.minis);
        let is = |i: &&Item| matches!(i.kind, Kind::World { window: n } if n == window);
        let area = self.ui.shown(&game).iter().find_map(|w| w.placed.items.iter().find(is).map(|i| i.at));
        let Some(area) = area else { return };
        let k = self.ui.scale();
        let p = node_at(h.a.land, &world.eye.camera(place.k), (area.w as u32 * k, area.h as u32 * k), at);
        self.press_point(place, h, p);
    }

    /// Something for the rules.
    fn order(&mut self, place: &mut Place, h: Here, action: Action) {
        let state = h.a.state;
        let Some(player) = place.rules(state) else { return };
        if let Action::ShipCancel { ship } = action {
            if let Some(id) = orders::ships(state, player).get(ship) {
                let (number, at) = orders::about(*id);
                self.open(place, h, Window::Extra(Extra { kind: questions::HOME, number, at }));
            }
            return;
        }
        let Some(order) = orders::order(state, player, &self.memo, &action) else { return };
        orders::before(state, player, &action).into_iter().for_each(|o| place.order(o));
        place.order(order);
        let mut flag = None;
        match &action {
            // the goods are asked for once more, the player and the number stay
            Action::Other(o) if o.kind == orders::OFFER => {
                self.memo.draft.gives.clear();
                self.memo.draft.wants.clear();
            }
            Action::Build(at, kind) => {
                place.placed = kind.other().map(BuildingId);
                flag = Some(state.ground.next(pt(*at), Dir::SE));
            }
            Action::SetFlag(at) => flag = Some(pt(*at)),
            // (there is another building now)
            Action::Other(o) if matches!(o.kind, orders::ENHANCE | orders::DISMANTLE) => self.ui.shut(Window::House(o.at)),
            // Flags all along it.
            Action::BuildRoad(road) if place.ctrl || place.shift => {
                let step = if place.shift { 1 } else { 2 };
                let inner = road.points.get(1..road.points.len().saturating_sub(1)).unwrap_or_default();
                inner.iter().rev().skip(1).step_by(step).for_each(|p| place.order(Order::Flag(pt(*p))));
            }
            _ => {}
        }
        // The road from it, unless it has one.
        if let Some(flag) = flag.filter(|f| h.a.options.road_follows && !place.ctrl && !is_joined(state, *f)) {
            let actions = self.ui.start_road(super::point(flag), false);
            self.todo.extend(actions);
        }
    }

    // --- Every picture ---

    /// What is to be painted, in the interface's own pixels.
    pub fn paint(&mut self, place: &Place, h: Here, above: overlay::Above) -> Vec<wusel_ui_s2::paint::Draw> {
        let drags = !place.touch && self.drags_map().is_some();
        self.ui.show_pointer = !place.touch && !place.waiting && !(drags && h.a.options.hide_dragging);
        self.ui.scrolls = drags;
        let look: Arc<wusel_ui_s2::look::Look> = self.ui.look.clone();
        let corner = overlay::corner(&self.ui, place, h.a);
        self.ui.corner = corner.0.bottom();
        let mut p = wusel_ui_s2::paint::Painter::new(&look);
        overlay::numbers(&self.ui, place, h, &mut p);
        overlay::buildings(&self.ui, place, h, &mut p);
        let game = answers(h, place, &self.memo, &self.minis);
        p.out.extend(self.ui.paint(&game));
        let top = self.ui.goal_lines(&game).last().filter(|_| self.ui.is_small()).map(|l| l.0.bottom() + 2);
        overlay::texts(&self.ui, place, h.a, corner, top, above, &mut p);
        if above.framed {
            overlay::frame(&self.ui, &mut p);
        }
        p.out
    }
}

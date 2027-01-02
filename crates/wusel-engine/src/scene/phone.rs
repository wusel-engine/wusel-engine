// SPDX-License-Identifier: GPL-3.0-or-later

//! Settlers IV on a phone: what fingers do on the land, and what the interface for it ([`crate::ui::phone`]) wants
//! from the map view. It lies over the finished picture in pixels of the window, whatever size those of the view have.
//!
//! One finger moves the land, two zoom ([`crate::touch`]). A tap selects; while somebody is selected it sends them
//! there. A house in hand is shown where one taps, and can be drawn along; only the tick builds it.

use wusel_game::entity::Id;
use wusel_game::game::Command;
use wusel_game::grid::Pos;
use wusel_game::orders::mv;
use wusel_input::action::Action;
use wusel_phone::size::{Glass, is_phone};

use super::Scene;
use super::hand::{ALIKE, Mods, Pressed};
use crate::gpu::Gpu;
use crate::mil_view::{SOLDIERS, SelKind, Sort, sel_kind, sort_of};
use crate::ui::UiEvent;
use crate::ui::phone::{About, Map, Order, Phone, Wish};

/// The letters of the game that are still there (signs over houses, notices) are 13 pixels high, and this many
/// millimetres: 8 points.
const LETTERS: (f32, f32) = (13.0, 2.82);
/// The finger of the mouse.
pub(crate) const MOUSE: u64 = u64::MAX;

/// What is left for the window to do.
pub(crate) enum Left {
    Event(UiEvent),
    Act(Action),
}

/// A phone has an interface of its own. For those who work on it: `WUSEL_PHONE=0` leaves it out.
fn is_wanted() -> bool {
    static ON: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("WUSEL_PHONE").is_none_or(|v| v != "0"));
    *ON
}

/// The glass of a window of this size, if it is a phone.
fn glass(size: (u32, u32)) -> Option<Glass> {
    let density = crate::home::folders::density();
    let there = is_wanted() && is_phone(size, density) && size.0 > size.1;
    there.then(|| Glass { left_handed: crate::options::on("left_handed"), ..Glass::new(size.0 as f32, size.1 as f32, density) })
}

/// Before every picture of a window of this size. `alone`: nobody else has a part of it, or there is the interface of
/// the computer, as in a lesson, which explains that one.
pub(crate) fn settle(scene: Option<&mut Scene>, size: (u32, u32), alone: bool) {
    let Some(scene) = scene else { return crate::panel_size::set_lines(0) };
    let glass = glass(size).filter(|_| alone && !scene.ui.script.tutorial_game);
    crate::panel_size::set_lines(glass.map_or(0, |g| lines(&g)));
    (scene.ui.on_phone, scene.touch_ui) = (glass.is_some(), scene.touch_ui || glass.is_some());
    match (glass, &mut scene.phone) {
        (Some(glass), Some(phone)) => phone.set_glass(glass),
        (Some(glass), phone) => *phone = Some(Box::new(Phone::new(glass))),
        (None, phone) => *phone = None,
    }
}

/// So many pixels high is the view behind it.
fn lines(glass: &Glass) -> u32 {
    (glass.h / glass.mm * LETTERS.0 / LETTERS.1).round().max(1.0) as u32
}

impl Scene {
    pub(crate) fn on_phone(&self) -> bool {
        self.phone.is_some()
    }

    /// The interface for phones is to be seen, and fingers reach it.
    fn phone_shown(&self) -> bool {
        // (a menu of the platform is part of the picture below it)
        self.phone.is_some() && !self.only_land && !self.large.is_open() && self.overlay.is_none()
    }

    /// Pixels of the window for one of the view.
    fn per_pixel(&self) -> f32 {
        self.phone.as_ref().map_or(1.0, |p| p.glass().w / self.ui.screen.0.max(1) as f32)
    }

    // ---- fingers ----

    /// A finger comes down at a point of the window. False: it is for the land.
    pub(crate) fn finger_down(&mut self, finger: u64, x: f32, y: f32) -> bool {
        if !self.phone_shown() {
            return false;
        }
        let k = self.per_pixel();
        let house = self.house_in_hand();
        let Some(phone) = self.phone.as_mut() else { return false };
        if phone.down(finger, x, y) {
            return true;
        }
        // (somebody takes hold of the house)
        if let Some([hx, hy]) = house.map(|at| at.map(|v| v * k))
            && phone.held.is_none()
            && (hx - x).hypot(hy - y) < phone.reach()
        {
            phone.held = Some((finger, [hx - x, hy - y]));
            return true;
        }
        false
    }

    /// Where the house is that one is about to build, in pixels of the view.
    fn house_in_hand(&self) -> Option<[f32; 2]> {
        let (_, at) = self.hand.tried.filter(|t| self.ui.selected_building == Some(t.0))?;
        let (w, h) = self.ui.screen;
        self.eye(w, h).place(&self.session.game().world, at, 0.0)
    }

    /// It moves. None: it is not one of the interface.
    pub(crate) fn finger_moved(&mut self, finger: u64, x: f32, y: f32) -> Option<Vec<Left>> {
        let k = self.per_pixel();
        let phone = self.phone.as_mut()?;
        if let Some((_, [dx, dy])) = phone.held.filter(|h| h.0 == finger) {
            self.show_house_at((x + dx) / k, (y + dy) / k);
            return Some(Vec::new());
        }
        if !phone.has(finger) {
            return None;
        }
        let wishes = phone.moved(finger, x, y, &mut self.ui);
        Some(self.grant(wishes))
    }

    /// It lifts.
    pub(crate) fn finger_up(&mut self, finger: u64, x: f32, y: f32) -> Option<Vec<Left>> {
        let phone = self.phone.as_mut()?;
        if phone.held.take_if(|h| h.0 == finger).is_some() {
            return Some(Vec::new());
        }
        if !phone.has(finger) {
            return None;
        }
        let wishes = phone.up(finger, x, y, &mut self.ui);
        Some(self.grant(wishes))
    }

    /// Something else came over the match.
    pub(crate) fn fingers_gone(&mut self) {
        if let Some(phone) = &mut self.phone {
            phone.held = None;
            phone.let_go();
        }
    }

    /// Between two pictures: what is held down does it again.
    pub(crate) fn pass_phone(&mut self) -> Vec<Left> {
        let Some(phone) = self.phone.as_mut() else { return Vec::new() };
        if self.net.input.is_some() {
            phone.show_messages();
        }
        let wishes = phone.pass(&mut self.ui);
        self.grant(wishes)
    }

    // ---- what was pressed ----

    fn grant(&mut self, wishes: Vec<Wish>) -> Vec<Left> {
        let mut left = Vec::new();
        for wish in wishes {
            match wish {
                Wish::Event(event) => left.push(Left::Event(event)),
                Wish::Order(Order::Act(action)) => left.push(Left::Act(action)),
                Wish::Order(Order::Own(own)) => {
                    if let Pressed::Event(event) = self.own(own) {
                        left.push(Left::Event(event));
                    }
                }
                Wish::Order(Order::Tick) => self.build_it(),
                Wish::Order(Order::Cross) => {
                    self.hand.tried = None;
                    self.leave_modes();
                }
                Wish::Order(Order::Halt) => self.all_halt(),
                Wish::Order(Order::Alike(far)) => self.select_alike(far),
                Wish::Order(Order::Idle) => self.next_idle(),
                Wish::Show(x, y) => {
                    let map = self.ui.map_shape();
                    if let Some(at) = map.cell_at(self.land_size(), x * map.w as f32, y * map.h as f32) {
                        self.center_on(at);
                    }
                }
                Wish::Unselect => self.set_selection(Vec::new()),
            }
        }
        left
    }

    /// The tick: the house in hand is built where it is shown, if it can stand there.
    fn build_it(&mut self) {
        if let Some((btype, at)) = self.hand.tried.filter(|t| self.ui.selected_building == Some(t.0))
            && self.session.game().check_build(self.player, btype, at).is_some()
        {
            self.hand.tried = None;
            self.place(btype, at, false);
        }
    }

    fn show_house_at(&mut self, x: f32, y: f32) {
        let (w, h) = self.ui.screen;
        let Some((btype, at)) = self.ui.selected_building.zip(self.pick(x, y, w, h)) else { return };
        self.hand.tried = Some((btype, self.aimed(btype, at)));
    }

    /// Everybody who is selected stays where they are. (The ring's own order goes by what the panel shows, so it knows
    /// soldiers and vehicles only.)
    fn all_halt(&mut self) {
        let g = self.session.game();
        let player = self.player;
        // (who works goes nowhere instead; soldiers keep watch there)
        let stays = |&id: &Id| {
            let flags = match sel_kind(g, player, id)? {
                SelKind::Units => mv::GUARD,
                SelKind::Specialists => mv::FORCED,
                _ => return None,
            };
            Some(Command::MoveUnits { player, ids: vec![id], to: g.entities.get(id)?.pos, flags })
        };
        let all: Vec<Command> = self.mil.selected.iter().filter_map(stays).collect();
        for c in all {
            self.player_command(c);
        }
        self.stop_vehicles();
    }

    /// All of the kind of the first one who is selected, around them.
    fn select_alike(&mut self, far: bool) {
        let first = self.mil.selected.iter().find_map(|&id| Some((id, sort_of(self.session.game(), self.player, id)?)));
        if let Some((id, sort)) = first {
            let all = self.alike(id, sort, ALIKE[usize::from(far)], self.session.game().max_group());
            self.set_selection(all);
        }
    }

    /// The specialists who have nothing to do, in an order that stays.
    fn idle_ones(&self) -> Vec<Id> {
        let g = self.session.game();
        let idle = |&id: &Id| sel_kind(g, self.player, id) == Some(SelKind::Specialists) && !g.specialists.units.contains_key(&id);
        self.own_units().into_iter().map(|u| u.0).filter(idle).collect()
    }

    fn next_idle(&mut self) {
        let all = self.idle_ones();
        let now = self.mil.selected.first().copied();
        let after = all.iter().find(|&&id| now.is_some_and(|n| id > n)).or(all.first()).copied();
        if let Some(id) = after
            && let Some(at) = self.session.game().entities.get(id).map(|e| e.pos)
        {
            self.set_selection(vec![id]);
            self.center_on(at);
        }
    }

    /// The button "back" of the phone. False: there was nothing to step back from.
    pub(crate) fn phone_back(&mut self) -> bool {
        let Some(mut phone) = self.phone.take() else { return false };
        phone.stale();
        let back = self.show_all()
            || self.close_large_map()
            || phone.step_back(&mut self.ui)
            || std::mem::take(&mut self.hand.tried).is_some() && self.leave_modes()
            || self.leave_modes()
            || self.has_somebody();
        self.phone = Some(phone);
        back
    }

    pub(crate) fn open_phone_menu(&mut self) {
        if let Some(phone) = &mut self.phone {
            phone.open_menu();
        }
    }

    /// Taps and boxes on a phone add to those who are selected.
    pub(crate) fn is_adding(&self) -> bool {
        self.phone.as_ref().is_some_and(|p| p.is_adding())
    }

    /// Somebody or a building is selected, and no longer.
    fn has_somebody(&mut self) -> bool {
        let there = !self.mil.selected.is_empty() || self.ui.building_shown().is_some();
        if there {
            self.set_selection(Vec::new());
        }
        there
    }

    // ---- the land ----

    /// A tap on the land. `held`: keys of a keyboard, if there is one.
    pub(crate) fn tap(&mut self, x: f32, y: f32, size: (u32, u32), held: Mods, building: Option<u16>) {
        let Some(mut phone) = self.phone.take() else { return self.click(x, y, size, held, building) };
        let k = phone.glass().w / size.0.max(1) as f32;
        if building.is_some() {
            self.click(x, y, size, held, building);
        } else if phone.tapped_beside(&mut self.ui) {
            // (the window is closed, and nothing else)
        } else if let Some(signal) = phone.take_signal() {
            self.give_signal(signal, (x, y));
        } else if self.ui.selected_building.is_some() {
            self.show_house_at(x, y);
        } else if self.ui.in_mode() {
            self.click(x, y, size, Mods::default(), None);
        } else {
            let (second, adding) = (phone.is_second_tap(x * k, y * k), phone.is_adding());
            let held = if held == Mods::default() { phone.mods() } else { held };
            self.tap_on_land((x, y), size, held, second, adding);
        }
        phone.stale();
        self.phone = Some(phone);
    }

    fn tap_on_land(&mut self, (x, y): (f32, f32), size: (u32, u32), held: Mods, second: bool, adding: bool) {
        let Some(at) = self.ordered_at(x, y, size, held) else { return };
        if adding {
            let ctrl = Mods { ctrl: true, ..Mods::default() };
            if !self.select_unit_at(x, y, size, ctrl) && let Some(id) = self.building_at(at).filter(|&id| self.is_own_building(id)) {
                self.click_house(id, ctrl, ALIKE[0]);
            }
            return;
        }
        let selected = self.selected_sort();
        // (whoever watches sends nobody anywhere)
        if selected.is_none() || self.session.is_replay() {
            return self.click(x, y, size, Mods::default(), None);
        }
        let g = self.session.game();
        let ids = &self.mil.selected;
        let kind = ids.iter().find_map(|&id| sel_kind(g, self.player, id));
        // (they go aboard)
        if kind.is_some_and(|k| self.boat_at(k, ids, at).is_some()) {
            self.order_units(at, held);
        } else if let Some((id, sort)) = self.unit_at(x, y, size.0, size.1) {
            let all = if second { self.in_view(id, sort, size) } else { vec![id] };
            self.set_selection(all);
        } else if let Some(id) = self.house_to_open(at, selected.is_some_and(|s| s.class == SOLDIERS)) {
            self.select(id);
        } else {
            self.order_units(at, held);
        }
    }

    /// The player's own house there, unless soldiers are to man it.
    fn house_to_open(&self, at: Pos, soldiers: bool) -> Option<Id> {
        let id = self.building_at(at).filter(|&id| self.is_own_building(id))?;
        let b = self.session.game().entities.building(id)?;
        let tower = wusel_game::military::bt::is_tower(wusel_game::ids::building::canonical(b.btype));
        (!(soldiers && tower)).then_some(id)
    }

    /// All of the kind who are to be seen, the nearest first.
    fn in_view(&self, id: Id, sort: Sort, (w, h): (u32, u32)) -> Vec<Id> {
        let eye = self.eye(w, h);
        let seen = |x: &Id| {
            let at = self.unit_screen(&eye, *x).map(|s| s.0);
            at.is_some_and(|[x, y]| x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32)
        };
        let limit = self.session.game().max_group();
        self.alike(id, sort, i32::MAX, usize::MAX).into_iter().filter(seen).take(limit).collect()
    }

    // ---- pictures ----

    /// Before it is drawn: what it shows now. `picture`: the small map, if there is a new one; `people`: who is on it.
    pub(super) fn lay_phone(&mut self, picture: Option<Vec<u8>>, people: &[([f32; 2], [u8; 3])], size: (u32, u32)) {
        let Some(mut phone) = self.phone.take() else { return };
        let shape = self.ui.map_shape();
        let side = shape.side() as f32 / crate::minimap::SMALL.side() as f32;
        let person = |&([x, y], [r, g, b]): &([f32; 2], [u8; 3])| ([x + side / 2.0, y + side / 2.0], side, [r, g, b, 255]);
        let mut dots: Vec<_> = people.iter().map(person).collect();
        dots.extend(self.marks_on_map());
        phone.set_map(Map {
            picture: picture.map(|p| (shape.w, shape.h, p)),
            size: (shape.w as f32, shape.h as f32),
            dots,
            frame: shape.frame(self.land_size(), self.minimap_view(size.0, size.1)),
        });
        if phone.is_due() {
            let house = self.preview();
            let may_speed = match &self.session {
                crate::session::Session::Local { .. } => crate::options::on("game_speed"),
                other => other.may_set_speed(),
            };
            let (paused, may_skip, idle) = (self.paused(), self.may_skip(), !self.idle_ones().is_empty());
            let has_friends = crate::options::on("signals") && !self.mates().is_empty();
            let about = About {
                running: self.session.running(),
                paused,
                may_speed,
                may_skip,
                may_chat: self.session.is_multiplayer() && self.session.chat_allowed(),
                has_friends,
                watches: self.session.is_replay(),
                typing: self.net.input.clone(),
                hearers: self.net.hearers(&self.session).then(|| self.session.hearers_in_line(&self.net.to)),
                shown: house.is_some(),
                fits: house.is_some_and(|p| p.fits()),
                idle,
            };
            phone.build(&mut self.ui, self.session.game(), &mut self.sets, &about);
        }
        self.phone = Some(phone);
    }

    /// Over the finished picture of the window.
    pub(crate) fn draw_phone(&mut self, gpu: &Gpu, format: wgpu::TextureFormat, view: &wgpu::TextureView, size: (u32, u32)) {
        if self.phone_shown() && let Some(phone) = self.phone.as_mut() {
            phone.draw(gpu, format, view, size);
        }
    }

    /// For pictures without a window: a finger taps there, in pixels of the picture.
    pub(crate) fn try_tap(&mut self, x: f32, y: f32) -> Vec<Left> {
        if self.finger_down(MOUSE, x, y) {
            return self.finger_up(MOUSE, x, y).unwrap_or_default();
        }
        let k = self.per_pixel();
        if !self.show_all() && !self.minimap_click(x / k, y / k) {
            self.tap(x / k, y / k, self.ui.screen, Mods::default(), None);
        }
        Vec::new()
    }

    /// For pictures without a window: what each button does, and where it is.
    pub(crate) fn phone_buttons(&self) -> Vec<(String, (f32, f32))> {
        self.phone.as_ref().map_or(Vec::new(), |p| p.buttons())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever is left of the game's own letters is 8 points high on every phone.
    #[test]
    fn the_letters_behind_it_can_be_read() {
        for (w, h, mm) in [(1280, 720, 11.6), (2400, 1080, 15.9), (3120, 1440, 19.9)] {
            let glass = Glass::new(w as f32, h as f32, mm);
            let letter = 13.0 * h as f32 / lines(&glass) as f32 / mm;
            assert!((2.75..2.9).contains(&letter), "{w} × {h}: {letter} mm");
        }
    }
}

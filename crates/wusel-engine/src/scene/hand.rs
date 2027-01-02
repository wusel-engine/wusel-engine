//! Mouse and keyboard on the map: who is selected by a click, a box or a number, and
//! what the right button orders. All as in the original, whose manual has the table.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use wusel_game::entity::{Entity, Id, Kind};
use wusel_game::game::{BEAT, Command};
use wusel_game::grid::Pos;
use wusel_game::orders::mv;
use wusel_game::specialists::PIONEER;
use wusel_input::action::Action;

use super::Scene;
use crate::keys::{Keys, Own};
use crate::mil_view::{DONKEYS, SOLDIERS, SelKind, Sort, sel_kind, selectable, sort_of};
use crate::ui::UiEvent;
use crate::ui::keys::Jump;
use crate::ui::zoom::Reach;

/// Cells around a click with Shift, and with Alt, that are searched for others of the kind.
const ALIKE: [i32; 2] = [31, 80];
/// Rings around the click in which a house is looked for.
const HOUSE_REACH: i32 = 5;
/// The second press of a number is quicker than this.
const TWICE: Duration = Duration::from_millis(430);

/// After that time at the latest an order has reached whom it was for.
const ARRIVES: u32 = 4 * BEAT.per_second();

/// Pioneers the player has sent out himself while a computer player looks after the land: until they are done they are
/// his, by their unique number, and when that was.
#[derive(Default)]
pub(super) struct Sent(HashMap<Id, (u32, u32)>);

impl Sent {
    fn note(&mut self, all: impl Iterator<Item = (Id, u32)>, tick: u32) {
        self.0.extend(all.map(|(id, uid)| (id, (uid, tick))));
    }

    /// Whoever has nothing more to do is the computer's again, but the order may be under way.
    fn has(&self, id: Id, uid: u32, idle: bool, tick: u32) -> bool {
        self.0.get(&id).is_some_and(|s| s.0 == uid && (!idle || tick < s.1 + ARRIVES))
    }
}

/// The keys held down with a mouse button or another key.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl Mods {
    /// Ctrl and Shift together are Alt (which a desktop may keep for itself).
    pub fn new(shift: bool, ctrl: bool, alt: bool) -> Self {
        let alt = alt || (shift && ctrl);
        Self { shift: shift && !ctrl, ctrl: ctrl && !alt, alt }
    }
}

/// The same ones, in whatever order. (Nobody is not a group.)
fn same_members(some: &[Id], others: &[Id]) -> bool {
    let there: HashSet<Id> = some.iter().copied().collect();
    !others.is_empty() && some.len() == others.len() && others.iter().all(|id| there.contains(id))
}

/// `more` join `ids`, each once, until there are as many as one order reaches.
fn add_to(ids: &mut Vec<Id>, more: impl Iterator<Item = Id>, limit: usize) {
    let mut there: HashSet<Id> = ids.iter().copied().collect();
    for id in more {
        if ids.len() < limit && there.insert(id) {
            ids.push(id);
        }
    }
}

/// Who is clicked is the nearest one. `away`: pixels of the pictures from the middle of the body; `on`: the pointer is
/// on the picture of a ship or vehicle, and then it is as near as its middle, but for somebody who stands right there.
fn how_near(sort: Sort, away: f32, on: bool) -> Option<f32> {
    let reach = match sort {
        Sort { class: 5, .. } => 45.0,
        Sort { class: 4, trade: 0, .. } => 32.0,
        _ => 20.0,
    };
    if on { Some(away.min(12.0)) } else { Some(away).filter(|a| *a < reach) }
}

/// Priests stay behind if there are soldiers among these, unless there is nobody else (option
/// `priests_apart`; whoever wants them too takes them with Ctrl).
pub(super) fn without_priests(all: &mut Vec<(Id, Sort)>) {
    if all.iter().any(|x| x.1.class == SOLDIERS && !x.1.is_priest()) {
        all.retain(|x| !x.1.is_priest());
    }
}

/// What a key did.
pub enum Pressed {
    Nothing,
    Done,
    Event(UiEvent),
}

#[derive(Default)]
pub struct Hand {
    /// The number pressed last, and when.
    digit: Option<(u8, Instant)>,
    /// The building looked at last, going from one to the next: unique number and type.
    pub(super) house: Option<(u32, u16)>,
    /// The type that was placed last.
    pub(super) placed: Option<u16>,
    pub(super) places: super::extra::Places,
    /// All working areas are shown.
    pub(super) areas: bool,
    /// Every sign over houses, and what all towers in view can hit.
    pub(super) signs: bool,
    /// Working areas for buildings that were just ordered, and the last one that was looked for.
    pub(super) wishes: Vec<super::near_work::Wish>,
    pub(super) found: Option<super::near_work::Found>,
    /// Where the areas of buildings were put that way, by their unique numbers.
    pub(super) led: std::collections::HashMap<u32, Pos>,
    /// Houses that are chosen together.
    pub(super) many: super::many::Many,
    /// Orders for sites that come first, which may not have arrived yet.
    pub(super) first: super::first::Sent,
    /// Pioneers that do what the player wants, not what a computer player does.
    pub(super) pioneers: Sent,
    /// What a soldier had to do, for others.
    pub(super) way: Option<super::ways::Way>,
    /// How to take back what was ordered.
    pub(super) back: super::back::Back,
    /// Towers that are being filled with the strongest soldiers near by.
    pub(super) fillings: Vec<wusel_game::strongest::Filling>,
    /// What a finger has put somewhere to look at it, and where.
    pub(super) tried: Option<(u16, Pos)>,
}

/// What a number does with its group.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Select,
    Make,
    Add,
}

impl Scene {
    // ---- who is selected ----

    /// Select these (nobody: the panel closes).
    pub(super) fn set_selection(&mut self, ids: Vec<Id>) {
        if ids.is_empty() {
            self.clear_selection();
            self.ui.close_context();
            return;
        }
        self.end_placing();
        self.mil.selected = ids;
        self.ui.units = self.mil.selected.clone();
        self.ui.show_units();
    }

    /// As in the original either a house is being placed or somebody is selected, and what comes
    /// later counts: a click could mean both, and the pointer shows one. Here somebody or something
    /// is selected …
    pub(super) fn end_placing(&mut self) {
        if self.ui.selected_building.is_some() {
            self.ui.cancel_selection();
        }
    }

    /// … and here a house was chosen while people were selected.
    pub(super) fn one_of_both(&mut self) {
        if self.ui.selected_building.is_some() && !self.mil.selected.is_empty() {
            self.clear_selection();
        }
    }

    /// All of the player's own who can be selected.
    pub(super) fn own_units(&self) -> Vec<(Id, Sort)> {
        let g = self.session.game();
        let p = self.player;
        let known = g.mil.units.keys().chain(g.veh.ids.keys()).chain(g.specialists.units.keys()).chain(g.dark.kopters.keys()).copied();
        // (idle specialists have no order record)
        let idle = g.entities.iter().filter(|e| {
            e.owner == p && matches!(&e.kind, Kind::Settler(s) if wusel_game::specialists::is_specialist(s.stype))
        });
        let mut ids: Vec<Id> = known.chain(idle.map(|e| e.id)).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().filter_map(|id| Some((id, sort_of(g, p, id)?))).collect()
    }

    /// The pioneers a computer player leads that plays in this place. Whoever wants one of them clicks on him; a box, or
    /// all of a kind at once, leaves them to it.
    pub(crate) fn led_pioneers(&self) -> HashSet<Id> {
        let (g, player) = (self.session.game(), self.player);
        if self.session.running().guest_computer(player).is_none() && !g.leads_pioneers(player) {
            return HashSet::new();
        }
        let led = |e: &&Entity| matches!(&e.kind, Kind::Settler(s) if s.stype == PIONEER && !self.hand.pioneers.has(e.id, e.uid, s.is_idle(), g.tick));
        g.entities.of(player).filter(led).map(|e| e.id).collect()
    }

    /// Pioneers among these do what the player wants from now on.
    pub(super) fn note_pioneers(&mut self, c: &Command) {
        if let Command::MoveSpecialists { ids, .. } | Command::PioneerWay { ids, .. } = c {
            let g = self.session.game();
            let pioneer = |id: &Id| g.entities.settler(*id).is_some_and(|s| s.stype == PIONEER);
            let sent = ids.iter().filter(|id| pioneer(id)).filter_map(|id| Some((*id, g.entities.get(*id)?.uid)));
            self.hand.pioneers.note(sent, g.tick);
        }
    }

    /// What the first of the selected is.
    fn selected_sort(&self) -> Option<Sort> {
        let g = self.session.game();
        self.mil.selected.iter().find_map(|&id| sort_of(g, self.player, id))
    }

    /// The player's own under a point of the picture.
    fn unit_at(&mut self, px: f32, py: f32, w: u32, h: u32) -> Option<(Id, Sort)> {
        let (here, drawn) = self.hulls_at(px, py, (w, h));
        let eye = self.eye(w, h);
        let hit = |(id, sort): (Id, Sort)| {
            let (sp, zoom) = self.unit_screen(&eye, id)?;
            let d = (sp[0] - px).powi(2) + (sp[1] - py).powi(2);
            let on = here.contains(&id) || (!drawn.contains(&id) && self.along_ship(&eye, id, [px, py]));
            Some((how_near(sort, d.sqrt() / zoom.max(0.5), on)?, id, sort))
        };
        let g = self.session.game();
        let donkeys = g.entities.of(self.player).filter_map(|e| Some((e.id, sort_of(g, self.player, e.id).filter(|s| s.class == DONKEYS)?)));
        let best = self.own_units().into_iter().chain(donkeys).filter_map(hit).min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((best.1, best.2))
    }

    /// Select the one under the pointer. Shift takes all of the same kind near by too,
    /// Alt those further away; Ctrl adds this one, or takes it out again.
    pub fn select_unit_at(&mut self, px: f32, py: f32, (w, h): (u32, u32), held: Mods) -> bool {
        let Some((id, sort)) = self.unit_at(px, py, w, h) else { return false };
        let limit = self.session.game().max_group();
        let ids = if held.ctrl && self.selected_sort() == Some(sort) {
            let mut ids = self.mil.selected.clone();
            match ids.iter().position(|&x| x == id) {
                Some(i) => drop(ids.remove(i)),
                None if ids.len() < limit => ids.push(id),
                None => {}
            }
            ids
        } else if held.shift || held.alt {
            self.alike(id, sort, ALIKE[usize::from(held.alt)], limit)
        } else {
            vec![id]
        };
        self.set_selection(ids);
        true
    }

    /// Those of one kind around one of them on the same land, the nearest first.
    fn alike(&self, id: Id, sort: Sort, reach: i32, limit: usize) -> Vec<Id> {
        let g = self.session.game();
        let place = |id: Id| {
            let at = g.entities.get(id).map_or(Pos::new(0, 0), |e| e.pos);
            (at, g.tiling.as_ref().map_or(0, |t| t.sector(&g.world, at)))
        };
        let (middle, land) = place(id);
        let led = self.led_pioneers();
        let mut all: Vec<(i32, Id)> = self
            .own_units()
            .into_iter()
            .filter(|&(x, s)| s == sort && (x == id || !led.contains(&x)))
            .map(|(x, _)| (x, place(x)))
            .filter(|(_, (_, l))| *l == land)
            .map(|(x, (at, _))| (middle.dist(at), x))
            .filter(|x| x.0 <= reach)
            .collect();
        all.sort_unstable_by_key(|&(d, x)| (d, x != id, x));
        all.into_iter().map(|x| x.1).take(limit).collect()
    }

    /// Select what stands in a rectangle of the picture (x0, y0, x1, y1): ships before
    /// vehicles, soldiers and specialists of one trade, and a building if there is none
    /// of them. `more`: those like the selected join them. False if nothing was there.
    pub fn select_units_in(&mut self, r: [f32; 4], (w, h): (u32, u32), more: bool) -> bool {
        self.leave_modes();
        let (x0, x1) = (r[0].min(r[2]), r[0].max(r[2]));
        let (y0, y1) = (r[1].min(r[3]), r[1].max(r[3]));
        let inside = |p: [f32; 2], dx: f32, dy: f32| p[0] >= x0 - dx && p[0] <= x1 + dx && p[1] >= y0 - dy && p[1] <= y1 + dy;
        let (mut found, led) = (self.own_units(), self.led_pioneers());
        let eye = self.eye(w, h);
        found.retain(|&(id, _)| !led.contains(&id) && self.unit_screen(&eye, id).is_some_and(|(p, _)| inside(p, 6.0, 15.0)));
        if !more && crate::options::on("priests_apart") {
            without_priests(&mut found);
        }
        // row by row as they are drawn: it says who is in a group before its leader, and who is
        // left out if there are too many
        found.sort_by_key(|&(id, _)| self.session.game().entities.get(id).map(|e| (e.pos.y, e.pos.x)));
        let foot = |sc: &Self, p: Pos| sc.eye(w, h).place(&sc.session.game().world, p, 0.0).is_some_and(|at| inside(at, 0.0, 0.0));
        if more && self.add_houses(foot) {
            return true;
        }
        let present = self.selected_sort().filter(|_| more);
        let best = found.iter().map(|x| x.1).rev().max_by_key(|s| s.class);
        if let Some(sort) = present.or(best) {
            // as many as one order reaches
            let limit = self.session.game().max_group();
            let mut ids = if present.is_some() { self.mil.selected.clone() } else { Vec::new() };
            add_to(&mut ids, found.into_iter().filter(|x| x.1.in_box_with(sort)).map(|x| x.0), limit);
            if !ids.is_empty() {
                self.set_selection(ids);
                return true;
            }
        }
        let g = self.session.game();
        let house = g
            .entities
            .iter()
            .find(|e| e.alive && e.owner == self.player && matches!(e.kind, Kind::Building(_)) && foot(&*self, e.pos))
            .map(|e| e.id);
        if let Some(id) = house {
            self.select(id);
        } else if !more {
            self.set_selection(Vec::new());
        }
        house.is_some()
    }

    /// The living members of control group `n`.
    fn group(&self, n: u8) -> Vec<Id> {
        let g = self.session.game();
        let player = self.player;
        let of = g.mil.players.get(usize::from(player).saturating_sub(1));
        let ids = of.and_then(|m| m.groups.get(usize::from(n))).cloned().unwrap_or_default();
        ids.into_iter().filter(|&id| selectable(g, player, id)).collect()
    }

    /// Select control group `n`.
    pub fn select_group(&mut self, n: u8) {
        let ids = self.group(n);
        if !ids.is_empty() {
            self.set_selection(ids);
        }
    }

    /// All members of group `n` and nobody else are selected.
    fn group_is_selected(&self, n: u8) -> bool {
        same_members(&self.mil.selected, &self.group(n))
    }

    /// The button of group `n` was clicked: its members are selected, with the next click the view
    /// goes there. If the key is held that
    /// makes a group, or the button is there for the next new one, the selected become it.
    pub fn press_group(&mut self, n: u8, make: bool) {
        if n == crate::ui::army::ALL {
            let all = crate::ui::Ui::army_of(self.session.game(), self.player);
            if !all.is_empty() {
                self.set_selection(all);
            }
            return;
        }
        if let Some(mut all) = crate::ui::Ui::of_kind(self.session.game(), self.player, n) {
            // (a number of the overview: as with a group the second click goes there)
            let led = self.led_pioneers();
            all.retain(|id| !led.contains(id));
            all.truncate(self.session.game().max_group());
            if same_members(&self.mil.selected, &all) {
                self.look_at_all(&all);
            } else if !all.is_empty() {
                self.set_selection(all);
            }
            return;
        }
        let free = self.group(n).is_empty() && crate::options::value("side_columns") != 0;
        if !(make || free) {
            // (as its number does when it is pressed twice; here it may take longer)
            let again = self.group_is_selected(n) && crate::options::value("side_columns") != 0;
            if again {
                self.look_at_group(n);
            } else {
                self.select_group(n);
            }
            self.ui.came_by_group();
        } else if !self.mil.selected.is_empty() {
            self.assign_group(n);
            self.ui.made_group();
        }
    }

    /// The next control group that has somebody in it, or the one before.
    fn next_group(&mut self, back: bool) -> bool {
        let mut groups: Vec<(u8, Vec<Id>)> = (1..=9).chain([0]).map(|n| (n, self.group(n))).filter(|g| !g.1.is_empty()).collect();
        if back {
            groups.reverse();
        }
        let next = groups.iter().position(|g| same_members(&self.mil.selected, &g.1)).map_or(0, |at| (at + 1) % groups.len());
        let Some((_, ids)) = groups.into_iter().nth(next) else { return false };
        self.set_selection(ids);
        true
    }

    /// The members of control group `n` join the selected if they are like them.
    fn add_group(&mut self, n: u8) {
        let Some(sort) = self.selected_sort() else { return self.select_group(n) };
        let limit = self.session.game().max_group();
        let mut ids = self.mil.selected.clone();
        let fits = |id: &Id| sort_of(self.session.game(), self.player, *id).is_some_and(|s| s.in_box_with(sort));
        add_to(&mut ids, self.group(n).into_iter().filter(fits), limit);
        self.set_selection(ids);
    }

    /// Make the selected units control group `n`.
    pub fn assign_group(&mut self, n: u8) {
        let player = self.player;
        let ids = self.mil.selected.clone();
        if ids.iter().any(|&id| sel_kind(self.session.game(), player, id) == Some(SelKind::Donkey)) {
            return;
        }
        self.player_command(Command::SetGroup { player, group: n, ids });
    }

    /// The view goes to the middle of control group `n`.
    fn look_at_group(&mut self, n: u8) {
        let ids = self.group(n);
        self.look_at_all(&ids);
    }

    /// The view goes to the middle of these.
    fn look_at_all(&mut self, ids: &[Id]) {
        let g = self.session.game();
        let at: Vec<Pos> = ids.iter().filter_map(|id| Some(g.entities.get(*id)?.pos)).collect();
        let Ok(count @ 1..) = i32::try_from(at.len()) else { return };
        let sum = |of: fn(&Pos) -> i32| at.iter().map(of).sum::<i32>() / count;
        self.center_on(Pos::new(sum(|p| p.x), sum(|p| p.y)));
    }

    // ---- the left button ----

    /// The next click on the map is an ordinary one again.
    pub fn leave_modes(&mut self) -> bool {
        let placing = self.ui.selected_building.is_some();
        if placing {
            self.ui.cancel_selection();
        }
        self.ui.leave_modes() | self.ui.close_counters() | placing
    }

    /// One step back: from what the next click would do, or from what is selected.
    pub fn step_back(&mut self) {
        if !self.leave_modes() {
            self.set_selection(Vec::new());
        }
    }

    /// A click with the left button at a point of the map view; `building`: the type to
    /// be placed.
    pub fn click(&mut self, x: f32, y: f32, size: (u32, u32), held: Mods, building: Option<u16>) {
        let Some(at) = self.pick(x, y, size.0, size.1) else { return };
        if self.ui.window.choosing {
            self.choose_for_window(at);
        } else if let Some(id) = self.ui.work_area {
            // (as in the original one click after the other moves it, until the right button)
            if let Some(at) = self.session.game().work_center(id, at) {
                self.house_command(Command::SetWorkArea { id, at });
            }
        } else if let Some(id) = self.ui.trade_pick {
            if let Some(target) = self.trade_target_at(id, at) {
                self.ui.leave_modes();
                self.house_command(Command::SetTradeTarget { id, target });
            } else {
                self.ui.trade_refused = self.building_at(at).and_then(|b| self.session.game().no_trade(id, b));
            }
        } else if self.ui.patrol_pending() {
            self.order_units(at, Mods { ctrl: true, ..Mods::default() });
            self.ui.leave_modes();
        } else if self.ui.unload_pending() {
            // (where none of them can let anybody out it stays chosen, for another place; but not when nobody is
            // aboard any more, as a finger has no right button)
            if self.unload_there(at) || !self.carries_people() {
                self.ui.leave_modes();
            }
        } else if self.ui.casting() && self.touch_ui {
            // a finger has no right button
            if self.cast(at) {
                self.ui.leave_modes();
            }
        } else if let Some(btype) = self.ui.selected_building.or(building) {
            let at = self.aimed(btype, at);
            if let Some(at) = self.tapped(btype, at) {
                self.place(btype, at, held.shift);
            }
        } else {
            self.ui.leave_modes();
            // (whoever chooses houses means houses)
            let house = if held.ctrl && self.has_houses() { self.own_house_at(at) } else { None };
            if house.is_none() && self.select_unit_at(x, y, size, held) {
                // selected
            } else if let Some(id) = house.or_else(|| self.own_house_at(at)) {
                self.click_house(id, held, ALIKE[usize::from(held.alt)]);
            } else if !held.ctrl {
                self.set_selection(Vec::new());
                self.ui.land_clicked();
            }
        }
    }

    /// A good place becomes a building site and ends the placing (as in the original,
    /// unless one building after the other is placed); a bad one changes nothing.
    fn place(&mut self, btype: u16, at: Pos, shift: bool) {
        let player = self.player;
        if self.session.game().check_build(player, btype, at).is_none() {
            return;
        }
        self.player_command(Command::Build { player, btype, at });
        self.wish_area(btype, at);
        self.set_new_house(btype, at);
        self.hand.placed = Some(btype);
        let again = match crate::options::value("repeat_build") {
            1 => shift,
            2 => true,
            _ => false,
        };
        if self.ui.selected_building.is_some() && !again {
            self.ui.cancel_selection();
        }
    }

    /// The nearest building around a click that `from` can send goods to.
    fn trade_target_at(&self, from: Id, at: Pos) -> Option<Id> {
        let g = self.session.game();
        let fits = |id: Id| g.trade_possible(from, id);
        self.building_at(at).filter(|&id| fits(id)).or_else(|| g.nearest_house(at, HOUSE_REACH, fits))
    }

    /// The player's own house a click means: the one that stands there, else the nearest one
    /// around. A roof is painted far above the ground its house stands on.
    fn own_house_at(&self, at: Pos) -> Option<Id> {
        let own = |id: Id| self.is_own_building(id);
        self.building_at(at).filter(|&id| own(id)).or_else(|| self.session.game().nearest_house(at, HOUSE_REACH, own))
    }

    /// The interface comes back if it was hidden ([`Own::OnlyLand`]).
    pub fn show_all(&mut self) -> bool {
        std::mem::take(&mut self.only_land)
    }

    // ---- the right button ----

    /// A click with the right button: it ends placing and choosing, casts the chosen
    /// spell, sends the selected units or closes the panel of a building. On the small
    /// map it is the same, but where nobody is to go it shows that map larger (the option
    /// `large_map`), and the next one closes it. On the interface see [`Jump`].
    pub fn right_click(&mut self, x: f32, y: f32, size: (u32, u32), held: Mods) {
        if self.show_all() {
            return;
        }
        if let Some(at) = self.ordered_at(x, y, size, held) {
            if self.order_at(at, held) {
            } else if self.cell_on_map(x, y).is_some() && self.has_large_map() {
                self.enlarge_map();
            } else {
                self.ui.close_context();
            }
        } else if self.ui.covers(x, y) {
            match self.ui.right_click(self.session.game(), x, y, held.ctrl) {
                Some(Jump::Window) => self.go_to_window(),
                Some(Jump::To(at)) => self.center_on(at),
                Some(Jump::Unit(id, at)) => self.show_unit(id, at),
                Some(Jump::Open(id, at)) => {
                    self.center_on(at);
                    self.select(id);
                }
                None => {}
            }
        }
    }

    /// The cell of the map, or of the small one, that an order at this point is for. On the sail of a ship that is the
    /// ship's, not the one far behind it.
    pub(super) fn ordered_at(&mut self, x: f32, y: f32, (w, h): (u32, u32), held: Mods) -> Option<Pos> {
        if let Some(at) = self.cell_on_map(x, y) {
            return Some(at);
        }
        let at = self.pick(x, y, w, h).filter(|_| !self.ui.covers(x, y))?;
        let ship = if held.alt || self.ui.casting() { None } else { self.ship_meant(x, y, (w, h)) };
        Some(ship.unwrap_or(at))
    }

    /// An order as the ring gives it (`held`: with the keys of the original).
    pub(super) fn order_from(&mut self, x: f32, y: f32, size: (u32, u32), held: Mods) {
        if let Some(at) = self.ordered_at(x, y, size, held)
            && !self.order_at(at, held)
        {
            self.ui.close_context();
        }
    }

    /// False: nothing was chosen, and nobody goes there.
    fn order_at(&mut self, at: Pos, held: Mods) -> bool {
        let casting = self.ui.casting();
        if casting && !held.alt {
            let goes = self.cast(at);
            // (one more click would cast it once more; with Shift that is what somebody wants. One that does not go stays
            // chosen, for another place or a little later)
            if goes && !held.shift && crate::options::on("priests_apart") {
                self.leave_modes();
            }
            return true;
        }
        (!casting && self.leave_modes()) || self.order_units(at, held) || self.gathers_at(at)
    }

    /// Whoever is done in the temple or fortress of the Dark Tribe whose page is open goes there from now on. False: none is.
    fn gathers_at(&mut self, at: Pos) -> bool {
        let g = self.session.game();
        let own = |id: &Id| g.dark_trains(*id) && g.entities.get(*id).is_some_and(|e| e.owner == self.player);
        let Some((id, at)) = self.ui.building_shown().filter(own).and_then(|id| Some((id, g.work_center(id, at)?))) else { return false };
        self.house_command(Command::SetWorkArea { id, at });
        self.audio.gui_sound(3);
        true
    }

    /// The nearest of the selected priests casts the chosen spell, the shamans theirs. False: as it is now nobody can.
    fn cast(&mut self, at: Pos) -> bool {
        let g = self.session.game();
        let of = |stype: u16| {
            let mut ids: Vec<(i32, Id)> = Vec::new();
            for &id in &self.mil.selected {
                if g.entities.settler(id).is_some_and(|s| s.stype == stype) {
                    ids.push((g.entities.get(id).map_or(0, |e| e.pos.dist(at)), id));
                }
            }
            ids.sort_unstable();
            ids
        };
        if let Some(spell) = self.ui.shaman_cast {
            let shamans = of(wusel_game::dark::SHAMAN);
            let goes = shamans.iter().any(|s| g.shaman_can_cast(s.1, spell, at));
            for (_, shaman) in shamans {
                self.player_command(Command::DarkShamanCast { shaman, spell, at });
            }
            goes
        } else if let Some(spell) = self.ui.spell
            && let Some(&(_, priest)) = of(wusel_game::military::PRIEST).first()
        {
            let goes = g.can_cast(priest, spell, at);
            self.player_command(Command::CastSpell { priest, spell, at });
            goes
        } else {
            false
        }
    }

    /// Send the selected to a cell: soldiers move, specialists go to work, vehicles
    /// drive, sail or attack an enemy there; an own ferry or manakopter there is
    /// boarded. Shift: when they have done what they do, pioneers all the way; Ctrl: soldiers go to and fro;
    /// Alt: nobody fights or works. False if nobody is selected.
    pub fn order_units(&mut self, to: Pos, held: Mods) -> bool {
        let g = self.session.game();
        let player = self.player;
        let ids = self.mil.selected.clone();
        let Some(kind) = ids.iter().find_map(|&id| sel_kind(g, player, id)).filter(|k| *k != SelKind::Donkey) else { return false };
        for c in self.orders(kind, ids, to, held) {
            self.player_command(c);
        }
        self.audio.gui_sound(3);
        true
    }

    fn orders(&self, kind: SelKind, ids: Vec<Id>, to: Pos, held: Mods) -> Vec<Command> {
        let g = self.session.game();
        let player = self.player;
        // own manakopter or ferry under the click: board it
        if let Some(boat) = self.boat_at(kind, &ids, to) {
            let flies = g.dark.kopters.contains_key(&boat);
            return vec![if flies { Command::DarkBoard { player, kopter: boat, ids } } else { Command::BoardFerry { player, ferry: boat, ids } }];
        }
        match kind {
            SelKind::Vehicles => {
                let enemy = self.entity_near(to, 2, |e| {
                    // (nobody aims at somebody who is disguised, and nothing may tell that he is there)
                    g.enemies(player, e.owner) && self.mil.fog_at(e.pos) < 3 && !g.is_disguised(e.id) && !matches!(e.kind, Kind::Pile(_) | Kind::Deco(_))
                });
                let fights = |id: &Id| {
                    let armed = g.entities.vehicle(*id).is_some_and(|v| wusel_game::vehicle::is_armed(v.vtype));
                    armed && enemy.is_some() && !held.alt
                };
                let (armed, other): (Vec<Id>, Vec<Id>) = ids.into_iter().partition(fights);
                let mut all = Vec::new();
                if !armed.is_empty() {
                    all.push(Command::VehicleAttack { player, ids: armed, at: to });
                }
                if !other.is_empty() {
                    all.push(Command::MoveVehicles { player, ids: other, to });
                }
                all
            }
            // specialists who are only to go there
            SelKind::Specialists if held.alt => vec![Command::MoveUnits { player, ids, to, flags: mv::FORCED }],
            SelKind::Specialists => {
                // dark gardeners take Dark Tribe work orders
                let dark = |id: &Id| g.entities.settler(*id).is_some_and(|s| s.stype == wusel_game::dark::DARK_GARDENER);
                let (dark, ids): (Vec<Id>, Vec<Id>) = ids.into_iter().partition(dark);
                // with Shift pioneers take the land of the whole way
                let digs = |id: &Id| held.shift && g.tweaks.pioneer_ways && g.entities.settler(*id).is_some_and(|s| s.stype == wusel_game::specialists::PIONEER);
                let (pioneers, ids): (Vec<Id>, Vec<Id>) = ids.into_iter().partition(digs);
                let mut all = Vec::new();
                if !pioneers.is_empty() {
                    all.push(Command::PioneerWay { player, ids: pioneers, to });
                }
                // with Shift geologists put their signs close together, with Ctrl far apart
                let room = if held.shift { 1 } else { 2 };
                let probes = |id: &Id| {
                    let told = (held.shift || held.ctrl) && g.tweaks.sign_room != 0;
                    told && g.entities.settler(*id).is_some_and(|s| s.stype == wusel_game::specialists::GEOLOGIST)
                };
                let (geologists, ids): (Vec<Id>, Vec<Id>) = ids.into_iter().partition(probes);
                if !geologists.is_empty() {
                    all.push(Command::Probe { player, ids: geologists, to, room });
                }
                if !ids.is_empty() {
                    all.push(Command::MoveSpecialists { player, ids, to });
                }
                if !dark.is_empty() {
                    all.push(Command::DarkWork { player, ids: dark, at: to });
                }
                all
            }
            SelKind::Kopter => ids.into_iter().map(|kopter| Command::DarkFly { kopter, to }).collect(),
            SelKind::Donkey => Vec::new(),
            SelKind::Units => {
                let on = |flag: u8, held: bool| if held { flag } else { 0 };
                let flags = on(mv::APPEND, held.shift) | on(mv::PATROL, held.ctrl) | on(mv::FORCED, held.alt);
                vec![Command::MoveUnits { player, ids, to, flags }]
            }
        }
    }

    /// Stop the selected vehicles.
    pub fn stop_vehicles(&mut self) {
        let player = self.player;
        let g = self.session.game();
        let ids: Vec<Id> = self.mil.selected.iter().copied().filter(|&id| g.entities.vehicle(id).is_some()).collect();
        if !ids.is_empty() {
            self.player_command(Command::StopVehicles { player, ids });
        }
    }

    // ---- the keyboard ----

    fn zoom_by(&mut self, steps: f32) {
        self.look_from(Reach::now().stepped(self.zoom(), steps, false));
    }

    /// All working areas, or all signs and ranges, are shown or no longer.
    pub fn turn_shown(&mut self, what: Action) {
        let shown = if what == Action::AllSigns { &mut self.hand.signs } else { &mut self.hand.areas };
        *shown = !*shown;
    }

    /// What a key or a button does on the map view.
    pub fn act(&mut self, keys: &Keys, action: Action) -> Pressed {
        let event = |e: Option<UiEvent>| e.map_or(Pressed::Nothing, Pressed::Event);
        let done = |done: bool| if done { Pressed::Done } else { Pressed::Nothing };
        match action {
            Action::Group(n) => self.group_key(n, Group::Select),
            Action::MakeGroup(n) => self.group_key(n, Group::Make),
            Action::ZoomIn => self.zoom_by(1.0),
            Action::ZoomOut => self.zoom_by(-1.0),
            Action::ZoomReset => self.look_from(1.0),
            Action::Faster => return done(self.change_speed(true)),
            Action::Slower => return done(self.change_speed(false)),
            Action::NormalSpeed => return done(self.normal_speed()),
            Action::GoHome => {
                if let Some(p) = self.session.game().players.get(usize::from(self.player).saturating_sub(1)) {
                    let start = p.start;
                    self.center_on(start);
                }
            }
            Action::Halt => self.stop_vehicles(),
            Action::SwitchLook if crate::options::may_switch_four() => return Pressed::Event(UiEvent::SwitchLook),
            Action::ChooseSize | Action::NextSize | Action::PreviousSize => return Pressed::Event(UiEvent::Display(action)),
            Action::RelationColours => match crate::table::turn_colors() {
                Some(text) => self.ui.push_state(text),
                None => return Pressed::Nothing,
            },
            Action::Standing if crate::options::may_compare() => return Pressed::Event(UiEvent::Standing),
            Action::Chains if crate::options::may_open_chains() => {
                let shown = self.ui.building_shown().and_then(|id| self.session.game().entities.building(id));
                return Pressed::Event(UiEvent::Chains(shown.map(|b| wusel_game::ids::building::canonical(b.btype))));
            }
            Action::Ping | Action::PingAttack | Action::PingDefend => {
                let at = self.cursor;
                return done(crate::signals::of_action(action).is_some_and(|s| self.give_signal(s, at)));
            }
            // (one press begins, the next one ends it: whatever can be held has [`Self::draw_key`])
            Action::Draw => self.turn_draw_key(),
            Action::LastMessage => return event(self.ui.newest_message()),
            Action::SelectSoldiers => return done(self.select_soldiers()),
            Action::NextOfKind => return done(self.next_of_kind(false)),
            Action::PreviousOfKind => return done(self.next_of_kind(true)),
            Action::StopWork => return event(self.ui.press_on_panel(&["GUI_CT_STPWRK_TT"])),
            Action::StopWorkOfKind => return done(self.stop_kind()),
            Action::Demolish => return event(self.ui.press_on_panel(&["GUI_CT_DSTROY_TT", "GUI_Q_YES_TT"])),
            Action::WorkArea => return event(self.ui.press_on_panel(&["GUI_CT_WRKAR_TT", "GUI_CTB_WORKAREA_TT"])),
            Action::AllWorkAreas | Action::AllSigns => self.turn_shown(action),
            Action::LargeMap => self.enlarge_map(),
            Action::Numbers => self.ui.pulse_hidden = !self.ui.pulse_hidden,
            Action::RepeatBuilding => return event(self.place_again()),
            Action::NextGroup => return done(self.next_group(false)),
            Action::PreviousGroup => return done(self.next_group(true)),
            Action::BuildMenu if !self.ui.script.tutorial_game => return event(self.ui.open_tab(0, 0)),
            Action::Statistics if !self.ui.script.tutorial_game => return event(self.ui.open_tab(3, 0)),
            other => match keys.own(other) {
                Some(Own::Wounded) => self.ui.keep_wounded(true),
                Some(Own::Healthy) => self.ui.keep_wounded(false),
                Some(Own::Only(which)) => return done(self.ui.keep_only(self.session.game(), which)),
                Some(Own::CopyWay) => return done(self.copy_way()),
                Some(Own::PasteWay) => return done(self.paste_way()),
                Some(Own::GroupZero) => self.group_key(0, Group::Select),
                Some(Own::MakeGroupZero) => self.group_key(0, Group::Make),
                Some(Own::AddGroup(n)) => self.group_key(n, Group::Add),
                Some(Own::LastPlace) => return done(self.last_place(true)),
                Some(Own::BuildLike) => return event(self.place_like()),
                Some(Own::CopyHouse) => return done(self.copy_house()),
                Some(Own::PasteHouse) => return done(self.paste_house()),
                Some(Own::TakeBack) => return done(self.turn_orders(false)),
                Some(Own::GiveAgain) => return done(self.turn_orders(true)),
                Some(Own::BuildAgain) => return done(self.build_again()),
                Some(Own::AskCrush) => match crate::ui::turn_asking() {
                    Some(text) => self.ui.push_state(text),
                    None => return Pressed::Nothing,
                },
                Some(Own::Site { back }) => return done(self.next_site(back)),
                Some(Own::AllSites) => return done(self.choose_sites()),
                Some(Own::OnlyLand) => self.only_land = !self.only_land,
                Some(Own::Same { back }) => return done(self.next_same(back)),
                Some(Own::Needy) => return done(self.next_needy()),
                Some(Own::Priority) => return event(self.ui.press_on_panel(&["GUI_CT_HIGHPRIORITY_TT"])),
                Some(Own::PriorityOfKind) => return done(self.first_of_kind()),
                Some(Own::NoPriority) => return done(self.none_first()),
                Some(Own::FillTower) => return event(self.ui.press_on_panel(&["GUI_CT_FULL_TT"])),
                Some(Own::EmptyTower) => return event(self.ui.press_on_panel(&["GUI_CT_EMPTY_TT"])),
                Some(Own::Unload) => return event(self.ui.press_on_vehicles("GUI_CT_UNLOAD_TT")),
                Some(Own::ClearChat) => return done(self.ui.clear_chat()),
                Some(Own::NextPlace) => return done(self.last_place(false)),
                // (it is there, and stays: what a script counts down is no matter of this key)
                Some(Own::Clock) if !crate::options::clock_may_go() => return Pressed::Nothing,
                Some(Own::Clock) => {
                    // (a countdown stays)
                    let block = self.ui.has_number_block();
                    let script = &mut self.ui.script;
                    let clock = &mut script.clock;
                    if clock.is_none_or(|c| c == 0) && crate::glance::bar() && !block {
                        (*clock, script.clock_off) = (None, !script.clock_off);
                        // (or the other numbers would tell the time in its place)
                        self.ui.pulse_hidden = script.clock_off;
                        return Pressed::Done;
                    }
                    if clock.is_none_or(|c| c == 0) && self.ui.pulse.time.is_some() {
                        self.ui.pulse_hidden = !self.ui.pulse_hidden;
                        return Pressed::Done;
                    }
                    *clock = match *clock {
                        None => Some(0),
                        Some(0) => None,
                        more => more,
                    };
                }
                Some(Own::SkipMinute) => return done(self.skip_minute()),
                Some(Own::Players) => return event(self.ui.show_players()),
                Some(own @ (Own::PlayersBack | Own::PlayersNext)) => {
                    if !self.ui.turn_leaf(own == Own::PlayersNext) {
                        return Pressed::Nothing;
                    }
                }
                Some(Own::Settings) if crate::options::may_open_settings() => return Pressed::Event(UiEvent::Settings),
                // (a tutorial says itself what may be pressed)
                Some(Own::Page(main, tab)) if !self.ui.script.tutorial_game => {
                    return event(self.ui.open_tab(main.into(), tab.into()));
                }
                Some(Own::StopNext) => return event(self.press_and_go_on("GUI_CT_STPWRK_TT")),
                Some(Own::PriorityNext) => return event(self.press_and_go_on("GUI_CT_HIGHPRIORITY_TT")),
                Some(Own::Workshop(name)) => return done(self.go_to_workshop(name)),
                Some(Own::Amount(step)) => return event(self.ui.change_amount(step)),
                Some(Own::Nth(n)) => {
                    let house = self.ui.nth_house(n.into());
                    return event(house.and_then(|b| self.ui.choose_house(b)));
                }
                Some(Own::Ornament { back }) => {
                    let next = self.ui.next_ornament(self.hand.placed, back);
                    return event(next.and_then(|b| self.ui.choose_house(b)));
                }
                Some(Own::Ornaments) if !self.ui.script.tutorial_game => return event(self.ui.show_ornaments()),
                _ => {
                    let Some(house) = keys.house(other) else { return Pressed::Nothing };
                    let btype = self.session.game().rules().names().g(&format!("BUILDING_{house}"));
                    return event(u16::try_from(btype).ok().filter(|b| *b > 0).and_then(|b| self.place_house(b)));
                }
            },
        }
        Pressed::Done
    }

    /// Numbers select a control group, and go there when pressed twice.
    fn group_key(&mut self, n: u8, what: Group) {
        let last = self.hand.digit.take();
        match what {
            Group::Make => self.assign_group(n),
            Group::Add => self.add_group(n),
            Group::Select if last.is_some_and(|(d, t)| d == n && t.elapsed() < TWICE) => self.look_at_group(n),
            Group::Select => {
                self.select_group(n);
                self.hand.digit = Some((n, Instant::now()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second click on a group goes to it, whichever way it was selected.
    #[test]
    fn a_group_that_is_selected() {
        assert!(same_members(&[3, 1, 2], &[1, 2, 3]));
        assert!(!same_members(&[1, 2], &[1, 2, 3]) && !same_members(&[1, 2, 3], &[1, 2]));
        assert!(!same_members(&[1, 2, 4], &[1, 2, 3]) && !same_members(&[], &[]));
    }

    /// A pioneer the player has sent is his until he is done, somebody else with his number never was.
    #[test]
    fn sent_pioneers_are_the_players() {
        let mut sent = Sent::default();
        sent.note([(7, 70), (8, 80)].into_iter(), 1000);
        assert!(sent.has(7, 70, true, 1001), "the order is under way");
        assert!(sent.has(7, 70, false, 90_000), "he still works");
        assert!(!sent.has(7, 70, true, 1000 + ARRIVES), "he is done");
        assert!(!sent.has(7, 71, false, 1001) && !sent.has(9, 90, false, 1001));
    }

    /// A ship is clicked wherever it is seen, and somebody at the shore before it all the same.
    #[test]
    fn a_ship_is_as_near_as_its_picture() {
        let sort = |class| Sort { class, trade: 0, arm: 0 };
        let (ship, soldier) = (sort(5), sort(SOLDIERS));
        assert_eq!(how_near(ship, 120.0, false), None);
        assert_eq!(how_near(ship, 120.0, true), Some(12.0));
        assert!(how_near(soldier, 8.0, false) < how_near(ship, 120.0, true));
        assert!(how_near(soldier, 18.0, false) > how_near(ship, 120.0, true));
        assert_eq!([how_near(sort(4), 30.0, false), how_near(soldier, 30.0, false)], [Some(30.0), None]);
    }

    #[test]
    fn priests_do_not_go_with_soldiers() {
        let sort = |class, trade, arm| Sort { class, trade, arm };
        let (sword, bow, priest, digger) = (sort(SOLDIERS, 0, 2), sort(SOLDIERS, 0, 3), sort(SOLDIERS, 0, 0), sort(2, 5, 0));
        let left = |all: &[Sort]| {
            let mut all: Vec<(Id, Sort)> = (1..).zip(all.iter().copied()).collect();
            without_priests(&mut all);
            all.into_iter().map(|x| x.0).collect::<Vec<Id>>()
        };
        assert_eq!(left(&[priest, sword, digger, priest, bow]), [2, 3, 5]);
        assert_eq!(left(&[priest, priest]), [1, 2], "nobody else is there");
        assert_eq!(left(&[digger, priest]), [1, 2]);
        assert_eq!(left(&[]), [0; 0]);
    }

    #[test]
    fn keys_held_together() {
        let m = |shift, ctrl, alt| Mods { shift, ctrl, alt };
        assert_eq!(Mods::new(true, false, false), m(true, false, false));
        assert_eq!(Mods::new(true, true, false), m(false, false, true));
        assert_eq!(Mods::new(false, true, true), m(false, false, true));
        assert_eq!(Mods::new(true, false, true), m(true, false, true));
    }
}

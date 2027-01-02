// SPDX-License-Identifier: GPL-3.0-or-later

//! Units are found and chosen more easily (option `vehicle_details`): the page "find a settler" knows
//! donkeys and vehicles, too, and at the pictures of units the right button shows them one after
//! the other, the wheel takes some of them out of what is chosen and back in.
//!
//! A click on such a picture leaves only those of its kind chosen and the right button takes them out,
//! as players know it from "Settlers United".

use std::time::{Duration, Instant};

use super::plate::Look;
use super::sidebars::Member;
use super::{Extra, Local, Ui};
use crate::scene::hand::Mods;
use wusel_formats::guidat::Control;
use wusel_game::entity::{Entity, Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::settler;
use wusel_game::military::{is_unit, level, warrior_type, wt};
use wusel_game::vehicle::vt;

/// The page.
const FIND: usize = 29;
/// What the page looks for is a trade; from here on it is a kind of vehicle.
const VEHICLES: u16 = 1000;

/// In the free part of the page below the soldiers, three beside each other: the first one's
/// corner, from one to the next, the size of the picture.
const FIRST: [f32; 2] = [13.0, 219.0];
const STEP: [f32; 2] = [60.0, 37.0];
const PICTURE: [f32; 2] = [35.0, 34.0];
/// With fewer pages it is the page of all trades: all six beside each other below them.
const FIRST_OF_ROW: [f32; 2] = [18.0, 302.0];
const STEP_IN_ROW: f32 = 61.0;
const ALL: [u16; 6] = [
    settler::DONKEY,
    VEHICLES + vt::CART as u16,
    VEHICLES + vt::WARMACHINE as u16,
    VEHICLES + vt::TRANSPORT as u16,
    VEHICLES + vt::FERRY as u16,
    VEHICLES + vt::WARSHIP as u16,
];

/// The second click on a picture is quicker than this.
const TWICE: Duration = Duration::from_millis(430);
/// So many the wheel takes at once with Ctrl.
const MANY: u32 = 10;

/// A picture of chosen units on the page that is open.
#[derive(Clone)]
struct Picture {
    rect: [f32; 4],
    /// The healthiest first.
    who: Vec<Id>,
    /// Arm and level of soldiers; nobody else has others beside or below him.
    kind: Option<(u8, u8)>,
}

/// What is remembered of it.
#[derive(Default)]
pub(crate) struct Finder {
    /// Whom the view was led to last.
    pub last: Option<Id>,
    pictures: Vec<Picture>,
    /// Whom the last click on a picture meant, where it was and when. (With fewer kinds chosen the
    /// picture may be in another place.)
    clicked: Option<([f32; 4], Vec<Id>, Instant)>,
    /// Those the wheel took out, by the place of their picture, and what was left then: when
    /// somebody else is chosen it does not count any more.
    out: Vec<([f32; 4], Id)>,
    left: Vec<Id>,
}

impl Finder {
    /// Nobody comes back from the dead, and the others still do: also when it was one of those who
    /// stayed chosen, for nobody has chosen anybody else.
    fn drop_gone(&mut self, g: &Game, player: u8) {
        let there = |id: &Id| crate::mil_view::selectable(g, player, *id);
        self.out.retain(|o| there(&o.1));
        self.left.retain(there);
    }
}

pub(crate) fn on() -> bool {
    crate::options::on("vehicle_details")
}

/// Whether the page means this one of the player's when it looks for `what`.
pub(crate) fn is(e: &Entity, what: u16) -> bool {
    match &e.kind {
        Kind::Settler(s) => s.stype == what && warrior_type(what) != wt::NONE,
        Kind::Vehicle(v) => what == VEHICLES + u16::from(v.vtype) && v.ready() && v.aboard == 0,
        _ => false,
    }
}

/// Nobody can choose a donkey, only look at it.
pub(crate) fn only_shown(what: u16) -> bool {
    what == settler::DONKEY
}

pub(crate) fn is_ship(what: u16) -> bool {
    what.checked_sub(VEHICLES).is_some_and(|v| wusel_game::vehicle::is_ship(v as u8))
}

/// All of them, the newest first.
pub(crate) fn all(g: &Game, player: u8, what: u16) -> Vec<Id> {
    let own = g.entities.iter().filter(|e| e.alive && e.owner == player && is(e, what));
    let mut all: Vec<(u32, Id)> = own.map(|e| (e.uid, e.id)).collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().map(|a| a.1).collect()
}

/// The one after `last`, or the first again.
pub(super) fn after(ids: &[Id], last: Option<Id>) -> Option<Id> {
    let at = last.and_then(|last| ids.iter().position(|id| *id == last));
    at.and_then(|i| ids.get(i + 1)).or(ids.first()).copied()
}

fn within([x, y, w, h]: [f32; 4], (px, py): (f32, f32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

impl Ui {
    /// The next donkey, or whom else nobody can choose.
    pub(crate) fn next_shown(&mut self, g: &Game, what: u16) -> Option<Pos> {
        let next = after(&all(g, self.player, what), self.finder.last)?;
        self.finder.last = Some(next);
        g.entities.get(next).map(|e| e.pos)
    }

    /// The page "find a settler" has donkeys and vehicles, too.
    pub(super) fn finds_vehicles(&self) -> bool {
        on() && !self.dark
    }

    /// Donkeys and vehicles on the page "find a settler", with how many there are.
    pub(super) fn fill_find(&mut self, g: &Game) {
        if !self.is_open(FIND) || !self.finds_vehicles() {
            return;
        }
        let (page, first, step, beside) = if self.is_modern() {
            (super::modern::PEOPLE, FIRST_OF_ROW, [STEP_IN_ROW, STEP[1]], ALL.len())
        } else {
            (FIND, FIRST, STEP, 3)
        };
        let Some([x, y]) = self.container(page).map(|c| [f32::from(c.x), f32::from(c.y)]) else { return };
        let mut there = [0u32; ALL.len()];
        for e in g.entities.iter().filter(|e| e.alive && e.owner == self.player) {
            if let Some(i) = ALL.iter().position(|what| is(e, *what)) {
                there[i] += 1;
            }
        }
        for (i, (what, n)) in ALL.into_iter().zip(there).enumerate() {
            let at = [x + first[0] + (i % beside) as f32 * step[0], y + first[1] + (i / beside) as f32 * step[1]];
            let who = what.checked_sub(VEHICLES).map_or(Member::Settler(what), |v| Member::Vehicle(v as u8));
            let name = match who {
                Member::Vehicle(v) => self.vehicle_name(self.tribe, v),
                Member::Settler(_) => tr!("ui-donkeys"),
            };
            let place = [at[0], at[1], STEP[0] - 2.0, STEP[1] - 2.0];
            self.extras.push(Extra { clear: true, on: self.sel.find == what, tip: Some(name), ..Extra::local(place, "", Local::Find(what)) });
            self.extras.push(Extra { look: Look::Who(who), ..Extra::label([at[0] + 1.0, at[1] + 1.0, PICTURE[0], PICTURE[1] - 1.0], "") });
            let number = [at[0] + PICTURE[0], at[1] + 8.0, place[2] - PICTURE[0], 18.0];
            self.extras.push(Extra { center: true, font: 12, ..Extra::label(number, n.to_string()) });
        }
    }

    /// The page looks for this kind now.
    pub(super) fn look_for(&mut self, what: u16) {
        self.sel.find = what;
        let settlers: Vec<u16> = self.container(FIND).map_or(Vec::new(), |c| c.controls.iter().map(|k| k.id).collect());
        for id in settlers {
            if self.sought(id).is_some() {
                self.set_pressed(FIND, id, false);
            }
        }
    }

    /// What the picture at (x, y) of the page "find a settler" stands for.
    fn sought_at(&self, x: f32, y: f32) -> Option<u16> {
        if !self.is_open(FIND) {
            return None;
        }
        let ours = self.extras.iter().find(|e| e.contains(x, y) && matches!(e.local, Some(Local::Find(_))));
        if let Some(Local::Find(what)) = ours.and_then(|e| e.local) {
            return Some(what);
        }
        self.control_at(x, y).filter(|(c, _)| *c == FIND).and_then(|(_, k)| self.sought(k.id))
    }

    /// A picture of chosen units, for the mouse.
    pub(super) fn picture_of(&mut self, g: &Game, rect: [f32; 4], mut who: Vec<Id>) {
        self.finder.drop_gone(g, self.player);
        let share = |id: &Id| {
            let (hp, max) = match g.entities.get(*id) {
                Some(e) if matches!(e.kind, Kind::Settler(_)) => g.settler_hp(*id).unwrap_or((1, 1)),
                Some(e) => (e.health, g.entities.vehicle(*id).map_or(1, |v| g.vehicle_max_hp(e.tribe, v.vtype))),
                None => (0, 1),
            };
            std::cmp::Reverse(i64::from(hp.max(0)) * 1000 / i64::from(max.max(1)))
        };
        who.sort_by_key(share);
        let soldier = |s: u16| is_unit(s) && !matches!(s, 44 | 45);
        let kind = who.first().and_then(|id| g.entities.settler(*id)).map(|s| s.stype).filter(|s| soldier(*s));
        self.finder.pictures.push(Picture { rect, who, kind: kind.map(|s| (warrior_type(s), level(s))) });
    }

    /// No page with pictures any more, or it is filled again.
    pub(super) fn no_pictures(&mut self) {
        self.finder.pictures.clear();
    }

    /// Whom a click on the picture at (x, y) means: those of the picture, with Ctrl everybody of
    /// their level (the column), with Shift everybody of their arm (the row).
    fn meant_at(&self, at: (f32, f32)) -> Option<Vec<Id>> {
        let pictures = &self.finder.pictures;
        let this = pictures.iter().find(|p| within(p.rect, at) && !p.who.is_empty())?;
        let along = |p: &&Picture| match (p.kind, this.kind) {
            (Some(one), Some(other)) if self.mods.ctrl => one.1 == other.1,
            (Some(one), Some(other)) if self.mods.shift => one.0 == other.0,
            _ => p.rect == this.rect,
        };
        let who = pictures.iter().filter(along).flat_map(|p| &p.who).copied();
        Some(who.filter(|id| self.units.contains(id)).collect())
    }

    /// A click on a picture leaves only those it means chosen, a second one at once a single one of
    /// them. False if there is no picture.
    pub(super) fn choose_pictured(&mut self, at: (f32, f32)) -> bool {
        if !self.shows_units() {
            return false;
        }
        let plain = self.mods == Mods::default();
        let last = self.finder.clicked.take().filter(|(rect, _, when)| plain && within(*rect, at) && when.elapsed() < TWICE);
        if let Some(one) = last.and_then(|(_, who, _)| who.into_iter().find(|id| self.units.contains(id))) {
            self.units = vec![one];
            return true;
        }
        let Some(who) = self.meant_at(at).filter(|who| !who.is_empty()) else { return false };
        if plain {
            self.finder.clicked = self.finder.pictures.iter().find(|p| within(p.rect, at)).map(|p| (p.rect, who.clone(), Instant::now()));
        }
        self.units = who;
        true
    }

    /// The right button on a picture takes those it means out. False if there is no picture.
    pub(super) fn drop_pictured(&mut self, at: (f32, f32)) -> bool {
        if !self.shows_units() {
            return false;
        }
        let Some(who) = self.meant_at(at) else { return false };
        self.units.retain(|id| !who.contains(id));
        true
    }

    /// A page with pictures of chosen units is open.
    fn shows_units(&self) -> bool {
        !self.units.is_empty() && [40, 44, 45].iter().any(|c| self.is_open(*c))
    }

    /// The red cross finds nobody, however it is pressed.
    pub(super) fn nobody_to_heal(&self) -> bool {
        self.snap.wounded.is_empty() && self.snap.hurt.is_empty()
    }

    /// The red cross: the badly wounded stay chosen, with Ctrl everybody who is hurt at all.
    pub(super) fn choose_wounded(&mut self) {
        let hurt = if self.mods.ctrl { &self.snap.hurt } else { &self.snap.wounded };
        if !hurt.is_empty() {
            self.units.clone_from(hurt);
        }
    }

    /// The right button on it: only those who are not hurt stay chosen. False if it is not there.
    pub(super) fn choose_unhurt(&mut self, x: f32, y: f32) -> bool {
        let cross = |(c, k): &(usize, Control)| matches!(c, 44 | 45) && self.tname(k.tooltip) == "GUI_CT_SELBAD_TT";
        if self.control_at(x, y).filter(cross).is_none() {
            return false;
        }
        let hurt = &self.snap.hurt;
        let left: Vec<Id> = self.units.iter().copied().filter(|id| !hurt.contains(id)).collect();
        if !left.is_empty() {
            self.units = left;
        }
        true
    }

    /// The wheel over the picture of chosen units: down takes one of them out, the weakest first, up
    /// takes the last one in again. False if there is no picture.
    pub(super) fn wheel_units(&mut self, at: (f32, f32), up: bool, steps: u32) -> bool {
        if self.units.is_empty() {
            return false;
        }
        let steps = if self.mods.ctrl { steps.saturating_mul(MANY) } else { steps };
        let Finder { pictures, out, left, .. } = &mut self.finder;
        let Some(Picture { rect, who, .. }) = pictures.iter_mut().find(|p| within(p.rect, at)) else { return false };
        if *left != self.units {
            out.clear();
        }
        for _ in 0..steps {
            if up {
                let Some(i) = out.iter().rposition(|o| o.0 == *rect) else { break };
                let id = out.remove(i).1;
                who.push(id);
                self.units.push(id);
            } else {
                // (somebody stays, or the page would close)
                let Some(id) = who.last().copied().filter(|_| self.units.len() > 1) else { break };
                who.pop();
                self.units.retain(|u| *u != id);
                out.push((*rect, id));
            }
        }
        left.clone_from(&self.units);
        true
    }

    /// Whoever is dead or in a house by now is not chosen any more, and the wheel does not bring him back.
    pub(crate) fn drop_gone(&mut self, g: &Game, player: u8) {
        self.units.retain(|id| crate::mil_view::selectable(g, player, *id));
        self.finder.drop_gone(g, player);
    }

    /// The right button on a picture of units leads to them, one after the other.
    pub(super) fn show_next(&mut self, g: &Game, x: f32, y: f32) -> Option<Pos> {
        if !on() {
            return None;
        }
        if let Some(what) = self.sought_at(x, y) {
            return self.next_shown(g, what);
        }
        let who = self.finder.pictures.iter().find(|p| within(p.rect, (x, y)) && !p.who.is_empty())?;
        let mut ids = who.who.clone();
        // (their health changes, their numbers do not)
        ids.sort_unstable();
        let next = after(&ids, self.finder.last)?;
        self.finder.last = Some(next);
        g.entities.get(next).map(|e| e.pos)
    }

    /// Those of the chosen that `mine` says, with their picture `k` on page `c`.
    pub(super) fn units_with_picture(&mut self, g: &Game, c: usize, [x, y, w, h]: [u16; 4], mine: impl Fn(&Entity) -> bool) {
        let Some(corner) = self.container(c).map(|c| [f32::from(c.x), f32::from(c.y)]) else { return };
        let who: Vec<Id> = self.units.iter().copied().filter(|id| g.entities.get(*id).is_some_and(&mine)).collect();
        self.picture_of(g, [corner[0] + f32::from(x), corner[1] + f32::from(y), f32::from(w), f32::from(h)], who);
    }
}

/// Whether `e` is a settler of one of these trades.
pub(super) fn is_of(e: &Entity, trades: &[u16]) -> bool {
    matches!(&e.kind, Kind::Settler(s) if trades.contains(&s.stype))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn one_after_the_other_and_round_again() {
        assert_eq!(after(&[], Some(3)), None);
        assert_eq!([None, Some(5), Some(9), Some(2), Some(4)].map(|last| after(&[5, 9, 2], last)), [Some(5), Some(9), Some(2), Some(5), Some(5)]);
    }

    /// Somebody of the first player on a free cell near `at`.
    fn spawn(g: &mut Game, stype: u16, at: Pos) -> Option<Id> {
        let p = g.free_cell_near(at)?;
        g.spawn_settler(1, stype, p)
    }

    /// A match with some of everybody (with the installed game only).
    pub(in crate::ui) fn some() -> Option<(Ui, Game, Vec<Id>)> {
        let dir = wusel_formats::install::find()?;
        let map = wusel_formats::map::MapFile::open(&dir.join("Map/Campaign/roman01.map")).ok()?;
        let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&dir, false).unwrap());
        let mut g = Game::from_map(&map, rules).unwrap();
        let ui = Ui::new(&dir, 0, g.rules().names()).unwrap();
        let at = g.players[0].start.offset(3, 3);
        // (each on a cell of his own: whoever does not stand on the map takes no orders)
        let soldiers: Vec<Id> = (0..4).filter_map(|_| spawn(&mut g, 29, at)).collect();
        soldiers.iter().for_each(|id| _ = g.make_unit(*id));
        for _ in 0..2 {
            spawn(&mut g, settler::DONKEY, at);
        }
        g.add_vehicle(1, vt::CART, at.offset(6, 0), -1);
        Some((ui, g, soldiers))
    }

    #[test]
    fn donkeys_and_vehicles_are_found() {
        let Some((mut ui, g, _)) = some() else { return };
        crate::options::EVERY.set(Some(3));
        ui.player = 1;
        let donkeys = all(&g, 1, settler::DONKEY);
        assert!(donkeys.len() >= 2 && only_shown(settler::DONKEY));
        assert!(!all(&g, 1, VEHICLES + u16::from(vt::CART)).is_empty());
        // (a player who is not there has none)
        assert!(all(&g, 8, VEHICLES + u16::from(vt::CART)).is_empty());
        // each of them once, then the first again
        let shown: Vec<_> = (0..=donkeys.len()).filter_map(|_| ui.next_shown(&g, settler::DONKEY).and(ui.finder.last)).collect();
        assert_eq!((&shown[..donkeys.len()], shown.last()), (&donkeys[..], donkeys.first()));
        ui.open_tab(1, 3);
        ui.update(&g, 1, &crate::audio::Settings::default());
        let buttons = ui.extras.iter().filter(|e| matches!(e.local, Some(Local::Find(_)))).count();
        assert_eq!(buttons, ALL.len());
        crate::options::EVERY.set(None);
    }

    /// Neither a donkey nor a trading ship can be sent anywhere, the others can.
    #[test]
    fn who_trades_takes_no_orders() {
        use crate::mil_view::{selectable, steered};
        let Some((_, mut g, soldiers)) = some() else { return };
        // (ships only where there is water enough for them)
        let (w, h) = (g.world.w, g.world.h);
        let mut add = |kind| (0..h / 4).flat_map(|y| (0..w / 4).map(move |x| Pos::new(x * 4, y * 4))).find_map(|at| g.add_vehicle(1, kind, at, -1));
        let [Some(trader), Some(ferry), Some(cart)] = [vt::TRANSPORT, vt::FERRY, vt::CART].map(&mut add) else { panic!("there is no room for them") };
        let donkey = all(&g, 1, settler::DONKEY)[0];
        assert!([trader, ferry, cart, donkey, soldiers[0]].iter().all(|&id| selectable(&g, 1, id)));
        assert_eq!([trader, ferry, cart, donkey, soldiers[0]].map(|id| steered(&g, id)), [false, true, true, false, true]);
    }

    /// As in the original a click on an own donkey shows its load, or that it has none.
    #[test]
    fn donkeys_can_be_looked_at() {
        use crate::mil_view::{SelKind, sel_kind};
        let Some((mut ui, g, _)) = some() else { return };
        let donkey = all(&g, 1, settler::DONKEY)[0];
        for how in [3, 0] {
            crate::options::EVERY.set(Some(how));
            assert_eq!((sel_kind(&g, 1, donkey), sel_kind(&g, 2, donkey)), (Some(SelKind::Donkey), None));
        }
        ui.player = 1;
        ui.units = vec![donkey];
        assert_eq!(ui.selection_panel(&g), 41);
        ui.show_units();
        ui.update(&g, 1, &crate::audio::Settings::default());
        assert!(ui.is_open(41));
        crate::options::EVERY.set(None);
    }

    #[test]
    fn some_of_the_chosen_ones_stay() {
        use crate::keys::Which;
        let Some((mut ui, mut g, soldiers)) = some() else { return };
        let at = g.players[0].start.offset(3, 3);
        let best: Vec<Id> = (0..2).filter_map(|_| spawn(&mut g, 31, at)).collect();
        let leader = spawn(&mut g, 44, at).unwrap();
        for id in best.iter().chain([&leader]) {
            g.make_unit(*id);
        }
        let everybody: Vec<Id> = soldiers.iter().chain(&best).chain([&leader]).copied().collect();
        let mut kept = |g: &Game, which| {
            ui.units = everybody.clone();
            (ui.keep_only(g, which), ui.units.clone())
        };
        assert_eq!(kept(&g, Which::Best), (true, best.clone()));
        assert_eq!(kept(&g, Which::Lowest), (true, soldiers.clone()));
        // nobody is on patrol, and everybody is without an order: nothing to choose
        assert_eq!([Which::Patrolling, Which::Idle].map(|w| kept(&g, w).0), [false; 2]);
        let far = g.players[0].start.offset(-12, -6);
        let (flags, ids) = (wusel_game::orders::mv::PATROL, soldiers.clone());
        g.step(&[(1, wusel_game::game::Command::MoveUnits { player: 1, ids, to: far, flags })]);
        assert_eq!(kept(&g, Which::Patrolling), (true, soldiers.clone()));
        assert!(kept(&g, Which::Idle).1.iter().all(|id| !soldiers.contains(id)));
    }

    #[test]
    fn the_wheel_takes_some_out_and_in_again() {
        let Some((mut ui, mut g, soldiers)) = some() else { return };
        crate::options::EVERY.set(Some(3));
        let weak = soldiers[1];
        if let Some(e) = g.entities.get_mut(weak) {
            e.health /= 2;
        }
        ui.units = soldiers.clone();
        ui.show_units();
        ui.update(&g, 1, &crate::audio::Settings::default());
        let Picture { rect, who, .. } = ui.finder.pictures.iter().find(|p| !p.who.is_empty()).cloned().expect("the picture of the swordsmen");
        assert_eq!((who.len(), who.last()), (4, Some(&weak)));
        let at = (rect[0] + 5.0, rect[1] + 5.0);
        // (as in a match, where a frame is between two turns of the wheel)
        let turn = |ui: &mut Ui, g: &Game, up, steps| {
            assert!(ui.wheel(at, up, steps));
            ui.drop_gone(g, 1);
            ui.update(g, 1, &crate::audio::Settings::default());
            ui.units.len()
        };
        assert_eq!(turn(&mut ui, &g, false, 1), 3);
        assert!(!ui.units.contains(&weak));
        assert_eq!(turn(&mut ui, &g, false, 9), 1);
        assert_eq!(turn(&mut ui, &g, true, 1), 2);
        assert_eq!(turn(&mut ui, &g, true, 9), 4);
        // whoever died meanwhile does not come back, the others do
        assert_eq!(turn(&mut ui, &g, false, 2), 2);
        let dead = *soldiers.iter().find(|id| **id != weak && !ui.units.contains(id)).expect("the second one");
        g.entities.get_mut(dead).unwrap().alive = false;
        assert_eq!(turn(&mut ui, &g, true, 9), 3);
        g.entities.get_mut(dead).unwrap().alive = true;
        // one of those who stayed dies: the others come back all the same
        ui.units = soldiers.clone();
        ui.update(&g, 1, &crate::audio::Settings::default());
        assert_eq!(turn(&mut ui, &g, false, 2), 2);
        let dead = ui.units[0];
        g.entities.get_mut(dead).unwrap().alive = false;
        ui.drop_gone(&g, 1);
        ui.update(&g, 1, &crate::audio::Settings::default());
        assert_eq!(ui.units.len(), 1);
        assert_eq!(turn(&mut ui, &g, true, 9), 3);
        assert!(!ui.units.contains(&dead));
        g.entities.get_mut(dead).unwrap().alive = true;
        ui.units = soldiers.clone();
        ui.update(&g, 1, &crate::audio::Settings::default());
        // the right button leads to each of them
        let mut seen: Vec<_> = (0..4).filter_map(|_| ui.show_next(&g, at.0, at.1).and(ui.finder.last)).collect();
        seen.sort_unstable();
        let mut all = soldiers.clone();
        all.sort_unstable();
        assert_eq!(seen, all);
        // somebody else is chosen: those that were taken out stay out
        ui.wheel(at, false, 1);
        ui.units = vec![soldiers[0]];
        ui.update(&g, 1, &crate::audio::Settings::default());
        ui.wheel(at, true, 1);
        assert_eq!(ui.units, [soldiers[0]]);
        crate::options::EVERY.set(None);
    }

    /// Swordsmen of level 1 and 3 and bowmen of level 1, and the middle of the picture of each kind.
    fn army() -> Option<(Ui, Game, [Vec<Id>; 3])> {
        let (mut ui, mut g, swords) = some()?;
        let at = g.players[0].start.offset(3, 3);
        let mut more = |stype| -> Vec<Id> { (0..3).filter_map(|_| spawn(&mut g, stype, at)).collect() };
        let (best, bows) = (more(31), more(32));
        best.iter().chain(&bows).for_each(|id| _ = g.make_unit(*id));
        ui.player = 1;
        Some((ui, g, [swords, best, bows]))
    }

    fn choose(ui: &mut Ui, g: &Game, who: &[&Vec<Id>]) {
        ui.units = who.iter().flat_map(|w| w.iter().copied()).collect();
        ui.show_units();
        ui.update(g, 1, &crate::audio::Settings::default());
    }

    fn picture(ui: &Ui, of: &[Id]) -> (f32, f32) {
        let p = ui.finder.pictures.iter().find(|p| p.who.contains(&of[0])).expect("their picture");
        (p.rect[0] + 5.0, p.rect[1] + 5.0)
    }

    fn sorted(ids: &[Id]) -> Vec<Id> {
        let mut ids = ids.to_vec();
        ids.sort_unstable();
        ids
    }

    const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };
    const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };

    #[test]
    fn a_click_on_a_picture_chooses_its_kind() {
        let Some((mut ui, g, [swords, best, bows])) = army() else { return };
        crate::options::EVERY.set(Some(3));
        let none = Mods::default();
        let all = [&swords, &best, &bows];
        // on the picture of the swordsmen of level 1: who stays, and who stays with the right button
        for (mods, left, right) in [
            (none, vec![&swords], vec![&best, &bows]),
            (CTRL, vec![&swords, &bows], vec![&best]),
            (SHIFT, vec![&swords, &best], vec![&bows]),
        ] {
            for (button, stay) in [(true, left), (false, right)] {
                choose(&mut ui, &g, &all);
                let at = picture(&ui, &swords);
                (ui.mods, ui.finder.clicked) = (mods, None);
                match button {
                    true => assert!(matches!(ui.click(at.0, at.1), Some(super::super::UiEvent::Clicked))),
                    false => assert!(ui.right_click(&g, at.0, at.1, false).is_none()),
                }
                let stay: Vec<Id> = stay.into_iter().flatten().copied().collect();
                assert_eq!(sorted(&ui.units), sorted(&stay), "{mods:?} left: {button}");
            }
        }
        // twice at once: a single one
        ui.mods = none;
        choose(&mut ui, &g, &all);
        let at = picture(&ui, &bows);
        ui.finder.clicked = None;
        ui.click(at.0, at.1);
        ui.mouse_up(at.0, at.1);
        ui.update(&g, 1, &crate::audio::Settings::default());
        ui.click(at.0, at.1);
        assert!(ui.units.len() == 1 && bows.contains(&ui.units[0]));
        // the last ones can be taken out, too: nobody is chosen
        ui.update(&g, 1, &crate::audio::Settings::default());
        ui.right_click(&g, at.0, at.1, false);
        assert!(ui.units.is_empty());
        // ten at once
        choose(&mut ui, &g, &all);
        ui.mods = CTRL;
        ui.wheel(picture(&ui, &swords), false, 1);
        assert_eq!(sorted(&ui.units), sorted(&[best.clone(), bows.clone()].concat()));
        crate::options::EVERY.set(None);
    }

    /// Carts move up into the row of the war machines when only they are left: the second click means them.
    #[test]
    fn a_double_click_on_a_picture_that_moves() {
        let Some((mut ui, mut g, _)) = some() else { return };
        crate::options::EVERY.set(Some(3));
        ui.player = 1;
        let at = g.players[0].start.offset(12, 12);
        let mut add = |kind, n: i32| -> Vec<Id> { (0..n).filter_map(|i| g.add_vehicle(1, kind, at.offset(i * 6, 0), -1)).collect() };
        let (machines, carts) = (add(vt::WARMACHINE, 2), add(vt::CART, 2));
        assert_eq!((machines.len(), carts.len()), (2, 2));
        choose(&mut ui, &g, &[&machines, &carts]);
        let place = picture(&ui, &carts);
        ui.click(place.0, place.1);
        ui.mouse_up(place.0, place.1);
        assert_eq!(sorted(&ui.units), sorted(&carts));
        ui.update(&g, 1, &crate::audio::Settings::default());
        assert_ne!(picture(&ui, &carts), place, "their picture moves");
        ui.click(place.0, place.1);
        assert!(ui.units.len() == 1 && carts.contains(&ui.units[0]));
        crate::options::EVERY.set(None);
    }

    #[test]
    fn the_red_cross_knows_who_is_hurt_a_little() {
        let Some((mut ui, mut g, [swords, best, bows])) = army() else { return };
        let (bad, little) = (swords[0], bows[0]);
        g.entities.get_mut(bad).unwrap().health /= 4;
        g.entities.get_mut(little).unwrap().health -= 1;
        let all = [&swords, &best, &bows];
        let mut press = |option: i32, mods: Mods, left: bool, g: &Game| {
            crate::options::EVERY.set(Some(option));
            choose(&mut ui, g, &all);
            let k = ui.by_tip(45, "GUI_CT_SELBAD_TT").expect("the red cross");
            let c = ui.container(45).unwrap();
            let (x, y) = (f32::from(c.x + k.x + k.width / 2), f32::from(c.y + k.y + k.height / 2));
            ui.mods = mods;
            if left {
                ui.click(x, y);
                ui.mouse_up(x, y);
            } else {
                ui.right_click(g, x, y, false);
            }
            crate::options::EVERY.set(None);
            sorted(&ui.units)
        };
        let none = Mods::default();
        assert_eq!(press(3, none, true, &g), [bad]);
        assert_eq!(press(3, CTRL, true, &g), sorted(&[bad, little]));
        let healthy = press(3, none, false, &g);
        assert!(healthy.len() == 8 && !healthy.contains(&bad) && !healthy.contains(&little));
        // no option is asked for this: it is the same for whoever has all of them off
        assert_eq!(press(0, none, true, &g), [bad]);
        assert_eq!(press(0, CTRL, true, &g), sorted(&[bad, little]));
        assert_eq!(press(0, none, false, &g), healthy);
        // nobody is badly wounded: with Ctrl the button still finds the other one
        let whole = g.entities.get(swords[1]).unwrap().health;
        g.entities.get_mut(bad).unwrap().health = whole;
        assert_eq!(press(3, none, true, &g).len(), 10);
        assert_eq!(press(3, CTRL, true, &g), [little]);
    }
}

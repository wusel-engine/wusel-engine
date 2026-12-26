// SPDX-License-Identifier: GPL-3.0-or-later

//! Units are found and chosen more easily (option `unit_finder`): the page "find a settler" knows
//! donkeys and vehicles, too, and at the pictures of units the right button shows them one after
//! the other, the wheel takes some of them out of what is chosen and back in.

use super::plate::Look;
use super::sidebars::Member;
use super::{Extra, Local, Ui};
use wusel_game::entity::{Entity, Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::Pos;
use wusel_game::ids::settler;
use wusel_game::military::{warrior_type, wt};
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
const ALL: [u16; 6] = [
    settler::DONKEY,
    VEHICLES + vt::CART as u16,
    VEHICLES + vt::WARMACHINE as u16,
    VEHICLES + vt::TRANSPORT as u16,
    VEHICLES + vt::FERRY as u16,
    VEHICLES + vt::WARSHIP as u16,
];

/// What is remembered of it.
#[derive(Default)]
pub(crate) struct Finder {
    /// Whom the view was led to last.
    pub last: Option<Id>,
    /// The pictures of chosen units on the page that is open: where, and who, the healthiest first.
    pictures: Vec<([f32; 4], Vec<Id>)>,
    /// Those the wheel took out, by the place of their picture, and what was left then: when
    /// somebody else is chosen it does not count any more.
    out: Vec<([f32; 4], Id)>,
    left: Vec<Id>,
}

pub(crate) fn on() -> bool {
    crate::options::on("unit_finder")
}

/// Whether somebody with so much of their health is one of the badly wounded: with less than half of
/// it, or as much as the player says (option `wounded_share`).
pub(super) fn is_wounded(hp: i64, max: i64) -> bool {
    let share = match crate::options::value("wounded_share") {
        0 => 50,
        n => i64::from(n),
    };
    hp < max * share / 100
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
fn after(ids: &[Id], last: Option<Id>) -> Option<Id> {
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

    /// Donkeys and vehicles on the page "find a settler", with how many there are.
    pub(super) fn fill_find(&mut self, g: &Game) {
        if !self.is_open(FIND) || self.dark || !on() {
            return;
        }
        let Some([x, y]) = self.container(FIND).map(|c| [f32::from(c.x), f32::from(c.y)]) else { return };
        let mut there = [0u32; ALL.len()];
        for e in g.entities.iter().filter(|e| e.alive && e.owner == self.player) {
            if let Some(i) = ALL.iter().position(|what| is(e, *what)) {
                there[i] += 1;
            }
        }
        for (i, (what, n)) in ALL.into_iter().zip(there).enumerate() {
            let at = [x + FIRST[0] + (i % 3) as f32 * STEP[0], y + FIRST[1] + (i / 3) as f32 * STEP[1]];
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

    /// A picture of chosen units, for the wheel and the right button.
    pub(super) fn picture_of(&mut self, g: &Game, rect: [f32; 4], mut who: Vec<Id>) {
        if !on() {
            return;
        }
        let share = |id: &Id| {
            let (hp, max) = match g.entities.get(*id) {
                Some(e) if matches!(e.kind, Kind::Settler(_)) => g.settler_hp(*id).unwrap_or((1, 1)),
                Some(e) => (e.health, g.entities.vehicle(*id).map_or(1, |v| g.vehicle_max_hp(e.tribe, v.vtype))),
                None => (0, 1),
            };
            std::cmp::Reverse(i64::from(hp.max(0)) * 1000 / i64::from(max.max(1)))
        };
        who.sort_by_key(share);
        self.finder.pictures.push((rect, who));
    }

    /// No page with pictures any more, or it is filled again.
    pub(super) fn no_pictures(&mut self) {
        self.finder.pictures.clear();
    }

    /// The wheel over the picture of chosen units: down takes one of them out, the weakest first, up
    /// takes the last one in again. False if there is no picture.
    pub(super) fn wheel_units(&mut self, at: (f32, f32), up: bool, steps: u32) -> bool {
        if self.units.is_empty() || !on() {
            return false;
        }
        let Finder { pictures, out, left, .. } = &mut self.finder;
        let Some((rect, who)) = pictures.iter_mut().find(|p| within(p.0, at)) else { return false };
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

    /// The right button on a picture of units leads to them, one after the other.
    pub(super) fn show_next(&mut self, g: &Game, x: f32, y: f32) -> Option<Pos> {
        if !on() {
            return None;
        }
        if let Some(what) = self.sought_at(x, y) {
            return self.next_shown(g, what);
        }
        let who = self.finder.pictures.iter().find(|p| within(p.0, (x, y)) && !p.1.is_empty())?;
        let mut ids = who.1.clone();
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
    fn half_of_it_if_nobody_says_more() {
        crate::options::EVERY.set(Some(0));
        assert_eq!([(37, 75), (36, 75), (50, 100), (49, 100)].map(|(hp, max)| is_wounded(hp, max)), [false, true, false, true]);
        crate::options::EVERY.set(Some(90));
        assert_eq!([90, 89].map(|hp| is_wounded(hp, 100)), [false, true]);
        crate::options::EVERY.set(None);
    }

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
            g.spawn_settler(1, settler::DONKEY, at);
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
        let (rect, who) = ui.finder.pictures.iter().find(|p| !p.1.is_empty()).cloned().expect("the picture of the swordsmen");
        assert_eq!((who.len(), who.last()), (4, Some(&weak)));
        let at = (rect[0] + 5.0, rect[1] + 5.0);
        assert!(ui.wheel(at, false, 1));
        assert!(ui.units.len() == 3 && !ui.units.contains(&weak));
        assert!(ui.wheel(at, false, 9));
        assert_eq!(ui.units.len(), 1);
        assert!(ui.wheel(at, true, 9));
        assert_eq!(ui.units.len(), 4);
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
}

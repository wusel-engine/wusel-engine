//! What keys and the right mouse button do in the interface (the original's manual has
//! the table).

use std::collections::HashMap;

use wusel_game::entity::{Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::Pos;

use super::{Ui, UiEvent, tables};
use crate::keys::{Step, Which};

/// Where a click with the right button leads.
pub enum Jump {
    /// What the second view of the map shows.
    Window,
    To(Pos),
    /// A building, whose panel opens too.
    Open(Id, Pos),
    /// A unit, which is then the only one chosen.
    Unit(Id, Pos),
}

/// The buildings last jumped to, by type.
pub type Visited = HashMap<u16, u32>;

impl Ui {
    /// The next click on the map is an ordinary one again. Returns whether it was
    /// to choose something.
    pub fn leave_modes(&mut self) -> bool {
        let casting = self.casting();
        self.spell = None;
        self.shaman_cast = None;
        let mut any = casting | std::mem::take(&mut self.patrol) | std::mem::take(&mut self.unload) | std::mem::take(&mut self.window.choosing);
        any |= self.work_area.take().is_some();
        any |= self.trade_pick.take().is_some();
        self.trade_refused = None;
        any
    }

    /// The next click on the map is to choose something.
    pub(crate) fn in_mode(&self) -> bool {
        self.casting() || self.patrol || self.unload || self.window.choosing || self.work_area.is_some() || self.trade_pick.is_some()
    }

    /// A spell is chosen.
    pub fn casting(&self) -> bool {
        self.spell.is_some() || self.shaman_cast.is_some()
    }

    /// Open tab `nth` (from the left) of the main tab `main`.
    pub fn open_tab(&mut self, main: usize, nth: usize) -> Option<UiEvent> {
        let &(name, bar, _) = tables::MAIN_TABS.get(main)?;
        let mut tabs = self.container(bar)?.controls.clone();
        tabs.retain(|k| tables::SUB_TABS.iter().any(|t| t.0 == self.tname(k.tooltip)));
        self.in_order(bar, &mut tabs);
        // (without a task its key shows who plays)
        let nth = if (bar, nth) == (8, 1) && !self.has_task_tab() { 2 } else { nth };
        let tab = tabs.into_iter().nth(nth)?;
        match bar {
            tables::STATISTICS if self.has_only_large_statistics() => {
                self.standing = true;
                return Some(UiEvent::Clicked);
            }
            // (their buttons are for saving and for the menu)
            7 if super::match_page::on() => self.show_main_tab(tables::MAIN_TABS[main]),
            8 if super::match_page::on() => self.open_menu(),
            _ => {
                let button = self.by_tip(0, name)?;
                self.action(0, &button);
            }
        }
        if bar == 8 && super::match_page::on() {
            // (the list has a line for each of them)
            match nth {
                0 => return Some(UiEvent::Saves { load: false }),
                3 => {
                    self.open_page(34);
                    return Some(UiEvent::PlaceBuilding(None));
                }
                _ => {}
            }
        }
        self.action(bar, &tab);
        Some(UiEvent::PlaceBuilding(None))
    }

    /// The page that asks whether to leave the match.
    pub fn ask_to_quit(&mut self) -> Option<UiEvent> {
        self.open_tab(5, 3)
    }

    /// Whether it asks that now.
    pub fn asks_to_leave(&self) -> bool {
        self.asked.is_none() && self.is_open(34)
    }

    /// "Back" on that page; nothing if it does not ask that.
    pub fn stay(&mut self) -> Option<UiEvent> {
        if !self.asks_to_leave() {
            return None;
        }
        match crate::home::saving::has_page() {
            true => self.open_menu(),
            false => self.open_page(33),
        }
        Some(UiEvent::Clicked)
    }

    /// The same page asks whether to load this savegame: the question, what it is about, and the
    /// keys for the answer.
    pub fn ask_to_load(&mut self, path: std::path::PathBuf, words: [String; 3]) -> Option<UiEvent> {
        let before = (self.bar, self.pages.clone());
        let ev = self.ask_to_quit();
        self.asked = Some(super::Asked { path, words, before });
        ev
    }

    /// Whether it asks that now.
    pub fn asks_to_load(&self) -> bool {
        self.asked.is_some() && self.is_open(34)
    }

    /// The answer; the page is again what it was before the question.
    pub fn answer(&mut self, yes: bool) -> Option<UiEvent> {
        let super::Asked { path, before: (bar, pages), .. } = self.asked.take().filter(|_| self.is_open(34))?;
        self.pages = pages;
        self.open_bar(bar, 9);
        Some(if yes { UiEvent::LoadSave(path) } else { UiEvent::Clicked })
    }

    /// The page with the players and who is with whom.
    pub fn show_players(&mut self) -> Option<UiEvent> {
        self.open_tab(5, 2)
    }

    /// The building whose panel is open.
    pub fn building_shown(&self) -> Option<Id> {
        match self.context {
            super::Context::Building { id } => Some(id),
            _ => None,
        }
    }

    /// As a click on a button of the building's panel, by the button's name.
    pub fn press_on_panel(&mut self, names: &[&str]) -> Option<UiEvent> {
        self.building_shown()?;
        self.press_in(self.snap.ctx.container, names)
    }

    /// The same on the page of the vehicles that are chosen.
    pub fn press_on_vehicles(&mut self, name: &str) -> Option<UiEvent> {
        let c = [40, 41, 42].into_iter().find(|c| self.is_open(*c))?;
        self.press_in(c, &[name])
    }

    fn press_in(&mut self, c: usize, names: &[&str]) -> Option<UiEvent> {
        let button = names.iter().find_map(|n| self.by_tip(c, n))?;
        if !self.is_open(c) || self.ctl_ref(c, button.id).is_some_and(|s| s.disabled || s.hidden) {
            return None;
        }
        self.action(c, &button)
    }

    pub fn tribe(&self) -> u8 {
        self.tribe
    }

    /// Begin to place this building, with the page of the panel that has it. Nothing if
    /// the player's people do not build it.
    pub fn choose_house(&mut self, btype: u16) -> Option<UiEvent> {
        let btype = wusel_game::ids::building::plain(btype);
        let own = |k: &super::Control| self.build_buttons.get(&k.id) == Some(&btype);
        let pages = self.dat.containers.iter().flatten().filter(|c| (9..=13).contains(&c.index) || c.index == tables::ORNAMENTS);
        let (page, button) = pages.filter_map(|c| Some((c.index, c.controls.iter().find(|k| own(k))?.clone()))).next()?;
        if self.script.tutorial_game && !self.control_allowed(page, button.kind, button.id) {
            return None;
        }
        if self.selected_building != Some(btype) {
            let tab = if page == tables::ORNAMENTS { 12 } else { page };
            let (name, bar, _) = *tables::MAIN_TABS.first()?;
            let main = self.by_tip(0, name)?;
            self.action(0, &main);
            let tip = tables::SUB_TABS.iter().find(|t| t.1 == tab)?.0;
            if let Some(tab) = self.by_tip(bar, tip) {
                self.action(bar, &tab);
            }
            if page == tables::ORNAMENTS {
                self.open_container(page);
            }
            return self.action(page, &button);
        }
        Some(UiEvent::PlaceBuilding(Some(btype)))
    }

    /// The buildings of a page in the order one reads it, without those that the player's people do not have.
    pub(super) fn houses_on(&self, page: usize) -> Vec<u16> {
        let Some(c) = self.container(page) else { return Vec::new() };
        let hidden = |id: u16| self.ctl_ref(page, id).is_some_and(|k| k.hidden);
        let there = c.controls.iter().filter(|k| !hidden(k.id));
        let mut all: Vec<_> = there.filter_map(|k| Some((k.y, k.x, k.height, *self.build_buttons.get(&k.id)?))).collect();
        all.sort_unstable();
        // (a button that lies a little lower than its neighbour is in the same row)
        let mut top = 0;
        for k in &mut all {
            if k.0 > top + k.2 / 2 {
                top = k.0;
            }
            k.0 = top;
        }
        all.sort_by_key(|k| (k.0, k.1));
        all.into_iter().map(|k| k.3).collect()
    }

    /// The building with this number (from 1) on the page that is open; the ornaments count before the
    /// page beside them.
    pub fn nth_house(&self, n: usize) -> Option<u16> {
        let page = [tables::ORNAMENTS].into_iter().chain(9..=13).find(|c| self.is_open(*c))?;
        self.houses_on(page).get(n.checked_sub(1)?).copied()
    }

    /// The ornament after (or before) the one that is chosen or was placed last; else the first (or the last).
    pub fn next_ornament(&self, placed: Option<u16>, back: bool) -> Option<u16> {
        let all = self.houses_on(tables::ORNAMENTS);
        let plain = |b: u16| wusel_game::ids::building::plain(b);
        let at = self.selected_building.or(placed).and_then(|b| all.iter().position(|o| *o == plain(b)));
        let n = all.len();
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => n.checked_sub(1)?,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        all.get(next).copied()
    }

    /// The page with the ornaments.
    pub fn show_ornaments(&mut self) -> Option<UiEvent> {
        let event = self.open_tab(0, 3)?;
        if !self.is_open(tables::ORNAMENTS) {
            let button = self.by_tip(tables::TOWN, "GUI_BB_EYECATCHERGENERAL_TT")?;
            return self.action(tables::TOWN, &button);
        }
        Some(event)
    }

    /// As a click on one of the buttons beside an amount, on whatever page has them.
    pub fn change_amount(&mut self, step: Step) -> Option<UiEvent> {
        let wanted = match step {
            Step::Less(n) => (-i32::from(n), None),
            Step::More(n) => (i32::from(n), None),
            Step::NoEnd => (0, Some(100)),
            Step::Nothing => (0, Some(0)),
        };
        let found = self.open.iter().rev().find_map(|d| {
            let fits = |k: &&super::Control| {
                Self::step_of(self.tname(k.tooltip)) == Some(wanted)
                    && !d.ctl.get(&k.id).is_some_and(|s| s.disabled || s.hidden)
                    && self.control_allowed(d.container, k.kind, k.id)
            };
            Some((d.container, self.container(d.container)?.controls.iter().find(fits)?.clone()))
        });
        let (c, button) = found?;
        self.action(c, &button)
    }

    /// Of the selected units, only the badly wounded stay selected, or only the others.
    pub fn keep_wounded(&mut self, wounded: bool) {
        let hurt = &self.snap.wounded;
        let left: Vec<wusel_game::entity::Id> = self.units.iter().copied().filter(|id| hurt.contains(id) == wounded).collect();
        if !left.is_empty() {
            self.units = left;
        }
    }

    /// Of the selected units only these stay selected. False if that is none of them, or all.
    pub fn keep_only(&mut self, g: &Game, which: Which) -> bool {
        use wusel_game::military::{is_unit, level, warrior_type};
        // (whoever has no level is none of these soldiers: leaders, priests, specialists)
        let level = |id: Id| {
            let s = g.entities.settler(id).filter(|s| is_unit(s.stype) && !matches!(s.stype, 44 | 45))?;
            Some(level(s.stype))
        };
        let there = self.units.iter().filter_map(|id| level(*id));
        let wanted = if which == Which::Best { there.max() } else { there.min() };
        let stays = |id: &Id| match which {
            Which::Best | Which::Lowest => level(*id).is_some_and(|l| Some(l) == wanted),
            Which::Level(n) => level(*id) == Some(n),
            Which::Arm(arm) => g.entities.settler(*id).is_some_and(|s| warrior_type(s.stype) == arm),
            Which::Hurt => g.settler_hp(*id).is_some_and(|(hp, max)| hp < max),
            Which::Patrolling => g.unit(*id).is_some_and(|u| u.patrol.is_some()),
            Which::Idle => match g.entities.get(*id).map(|e| &e.kind) {
                Some(Kind::Settler(s)) => match g.unit(*id) {
                    Some(u) => u.dest.is_none() && u.patrol.is_none() && u.target == 0 && u.spell.is_none(),
                    None => s.is_idle(),
                },
                Some(Kind::Vehicle(v)) => v.order == wusel_game::vehicle::Order::None,
                _ => false,
            },
        };
        let left: Vec<Id> = self.units.iter().copied().filter(stays).collect();
        if left.is_empty() || left.len() == self.units.len() {
            return false;
        }
        self.units = left;
        true
    }

    /// The middle of the working area, if this is its button (option `near_work`).
    fn area_shown_by(&self, g: &Game, tip: u16) -> Option<Pos> {
        let its = matches!(self.tname(tip), "GUI_CT_WRKAR_TT" | "GUI_CTB_WORKAREA_TT") && crate::options::on("near_work");
        let id = self.building_shown().filter(|_| its)?;
        let (x, y) = g.entities.building(id)?.work_center;
        Some(g.entities.get(id)?.pos.offset(x, y))
    }

    /// How many of the selected units are badly wounded.
    pub fn wounded(&self) -> usize {
        self.snap.wounded.len()
    }

    /// The selected units hold the places where they stand (flag 8).
    pub fn stand(&mut self) {
        let player = self.player;
        // (the list is from when soldiers were last selected, and that may be over)
        for &(id, pos) in self.snap.units_pos.iter().filter(|(id, _)| self.units.contains(id)) {
            self.commands.push(wusel_game::game::Command::MoveUnits { player, ids: vec![id], to: pos, flags: 8 });
        }
    }

    /// What a click with the right button on the interface leads to: the crosshair to
    /// what the second view of the map shows, a building's button to the next one of the
    /// kind (`open`: with its panel), one of the numbers the player has chosen to the next one it
    /// counts, a picture of units to the next of them (or it takes them out), the button for the working area to its middle.
    /// Any other number is chosen, or no more. What somebody has said is copied.
    pub fn right_click(&mut self, g: &Game, x: f32, y: f32, open: bool) -> Option<Jump> {
        if self.glance.covers(x, y) {
            return self.glance.find(g, self.player, x, y).map(Jump::To);
        }
        if self.copy_said(x, y) {
            return None;
        }
        if self.choose_unhurt(x, y) || self.drop_pictured((x, y)) {
            return None;
        }
        if let Some(one) = self.one_of_kind(g, x, y) {
            return one.map(|(id, at)| Jump::Unit(id, at));
        }
        if let Some(at) = self.show_next(g, x, y) {
            return Some(Jump::To(at));
        }
        let (c, k) = self.control_at(x, y)?;
        if c == tables::WINDOW {
            return (k.id == tables::CROSSHAIR).then_some(Jump::Window);
        }
        if let Some(at) = self.area_shown_by(g, k.tooltip) {
            return Some(Jump::To(at));
        }
        let Some(&btype) = self.build_buttons.get(&k.id) else {
            if let Some(what) = self.counted_at(x, y).filter(|_| self.glance.counts()) {
                self.glance.toggle(what);
            }
            return None;
        };
        let same = |t: u16| wusel_game::ids::building::canonical(t) == wusel_game::ids::building::canonical(btype);
        let mut own: Vec<(u32, Id, Pos)> = g
            .entities
            .iter()
            .filter(|e| e.alive && e.owner == self.player && matches!(&e.kind, Kind::Building(b) if same(b.btype)))
            .map(|e| (e.uid, e.id, e.pos))
            .collect();
        // the newest first
        own.sort_by_key(|e| std::cmp::Reverse(e.0));
        let last = self.visited.get(&btype).copied().unwrap_or(u32::MAX);
        let &(uid, id, at) = own.iter().find(|e| e.0 < last).or(own.first())?;
        self.visited.insert(btype, uid);
        Some(if open { Jump::Open(id, at) } else { Jump::To(at) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tab of the page that is open already lets go of the chosen house, and its button does
    /// not look chosen any more (with the installed game only).
    #[test]
    fn a_house_let_go_does_not_look_chosen() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        let hut = wusel_game::ids::building::WOODCUTTERHUT;
        let framed = |ui: &Ui| ui.open.iter().filter(|d| (9..=13).contains(&d.container)).any(|d| d.ctl.values().any(|k| k.pressed));
        for main in [true, false] {
            ui.choose_house(hut);
            assert!(ui.selected_building == Some(hut) && framed(&ui));
            let (name, bar, _) = tables::MAIN_TABS[0];
            let (c, tip) = if main { (0, name) } else { (bar, tables::SUB_TABS.iter().find(|t| t.1 == 9).unwrap().0) };
            let tab = ui.by_tip(c, tip).unwrap();
            ui.action(c, &tab);
            assert!(ui.selected_building.is_none() && !framed(&ui), "{tip}");
        }
    }

    /// Buildings are counted as one reads the page, and ornaments come one after the other (with the
    /// installed game only).
    #[test]
    fn houses_by_their_place_on_the_page() {
        let Some(dir) = wusel_formats::install::find() else { return };
        let rules = wusel_game::rules::Rules::load(&dir, false).unwrap();
        let mut ui = Ui::new(&dir, 0, rules.names()).unwrap();
        ui.open_tab(0, 0);
        assert_eq!(ui.nth_house(1), Some(wusel_game::ids::building::WOODCUTTERHUT));
        assert!(ui.nth_house(0).is_none() && ui.nth_house(99).is_none());
        ui.show_ornaments();
        let all = ui.houses_on(tables::ORNAMENTS);
        assert!(ui.is_open(tables::ORNAMENTS) && all.len() > 1);
        assert_eq!(ui.nth_house(2), Some(all[1]));
        ui.selected_building = None;
        assert_eq!((ui.next_ornament(None, false), ui.next_ornament(None, true)), (Some(all[0]), all.last().copied()));
        assert_eq!((ui.next_ornament(Some(all[0]), false), ui.next_ornament(Some(all[0]), true)), (Some(all[1]), all.last().copied()));
    }
}

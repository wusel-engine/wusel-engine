// SPDX-License-Identifier: GPL-3.0-or-later

//! The savegames of the match below, on one page: save it, load another one, and look after them.
//! Those of the same map come first, and of these the newest.

use super::List;
use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    usual::held,
    world::*,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_ui::{
    node::{Align, Id, Kind, Len, Node, Sign, column, id, label, note, picture, press, row, rows, space},
    page::*,
    screen::Room,
    theme::Plate,
    ui::{Event, Place, Ui, What},
};

/// More than this are searched.
const MANY: usize = 12;
/// The longest name one can type, as in the games' own windows.
pub(crate) const LONGEST: usize = 40;

#[derive(Default)]
pub struct At {
    pub list: List,
    /// Of a new savegame, as far as somebody has typed one.
    pub name: String,
    /// Whoever has come wants to load one: they begin at the list.
    pub loads: bool,
}

/// What a line says at its right end.
struct Line {
    time: Rc<str>,
    players: Rc<str>,
    when: Rc<str>,
}

/// How wide the columns are; those there is no room for are 0. The name takes the rest. When it was
/// is always there.
#[derive(Clone, Copy)]
struct Columns {
    pic: f32,
    time: f32,
    players: f32,
    when: f32,
}

impl Columns {
    fn of(w: f32) -> Columns {
        let from = |least: f32, wide: f32| if w >= least { wide } else { 0.0 };
        // (as wide as their titles and the letters of Settlers II need it)
        Columns { pic: from(560.0, 96.0), time: from(960.0, 176.0), players: from(1180.0, 200.0), when: if w >= 880.0 { 290.0 } else { 240.0 } }
    }
}

const ROW: f32 = 84.0;
const GAP: f32 = 14.0;

/// One savegame: what it is on the left, when it was on the right, each in its own place.
fn line(i: &Item, l: &Line, chosen: bool, c: Columns) -> Node {
    let mut kids = Vec::new();
    if c.pic > 0.0 {
        // (the names begin below each other, also where a picture is missing)
        kids.push(i.pic.map_or_else(space, |p| picture(p, c.pic, 60.0)).width(Len::Units(c.pic)).height(Len::Units(60.0)));
    }
    // (a long one takes nothing from the columns: all of it is in the help)
    let name = label(&i.name).lines(1).brief();
    let name = if i.note.is_empty() { name } else { column(vec![name, note(&i.note).lines(1).brief()]).gap(0.0) };
    kids.push(name.wide());
    for (text, w) in [(&l.time, c.time), (&l.players, c.players), (&l.when, c.when)] {
        if w > 0.0 {
            kids.push(label(text).lines(1).right().width(Len::Units(w)));
        }
    }
    let line = row(kids).gap(GAP).align(Align::Center, Align::Start);
    held(i, press(i.id, line).plate(Plate::Row).chosen(chosen)).help(&i.help)
}

/// What the columns are, in the words of `names`, and below all savegames.
fn table(items: &Items, lines: &Rc<[Line]>, names: &[Rc<str>; 3], room: &Room) -> Node {
    let c = Columns::of(room.w);
    let (all, said, chosen) = (items.items.clone(), lines.clone(), items.chosen);
    let mut list = rows(items.id, all.len(), ROW, move |i| line(&all[i], &said[i], chosen == Some(i), c)).gap(6.0);
    if let Kind::Rows(r) = &mut list.kind {
        r.ids = items.items.iter().map(|i| i.id).collect();
        r.chosen = items.chosen;
        r.steady = room.h >= 420.0;
    }
    if room.h < 420.0 {
        return list;
    }
    let mut top = vec![space().wide()];
    for (name, w) in names.iter().zip([c.time, c.players, c.when]) {
        if w > 0.0 {
            top.push(note(name).lines(1).right().width(Len::Units(w)));
        }
    }
    // (over the texts of the lines, which have a rim, and a bar beside them)
    column(vec![row(top).gap(GAP).pad(40.0, 0.0), list]).gap(4.0).fill()
}

/// The name as its file can have it: the client writes it like that.
fn file_name(typed: &str) -> String {
    let clean = typed.replace(|c: char| c.is_control() || "/\\:*?\"<>|".contains(c), "_");
    clean.trim_matches('.').trim().into()
}

impl Menu {
    /// All that belong here, in the order of the page.
    fn saves_of_match(&self) -> Vec<&Save> {
        let v = self.world.saving.clone().unwrap_or_default();
        let ours = |s: &&Save| !s.elsewhere && s.network == v.network && (v.games.is_empty() || s.games.iter().any(|g| v.games.contains(g)));
        let mut all: Vec<&Save> = self.world.saves.iter().filter(ours).collect();
        // (the match may know its map by another name than the lists)
        let title = wusel_catalog::plain(&v.map);
        let known = |m: &&wusel_catalog::MapEntry| m.titles.contains(&title) && (v.games.is_empty() || v.games.contains(&m.game));
        let map = self.world.maps.iter().find(known).map_or_else(|| v.map.clone(), |m| m.name.show(self.world.language));
        // (they come sorted by when they were written)
        all.sort_by_key(|s| (!s.unsaved, map.is_empty() || s.map != map && s.map != v.map));
        all
    }

    fn found_saves(&self) -> Vec<&Save> {
        let find = &self.at.saving.list.text;
        self.saves_of_match().into_iter().filter(|s| Menu::fits(find, &[&s.name, &s.map, &s.when])).collect()
    }

    fn saving_items(&self) -> Items {
        self.kept("saving-list", &self.at.saving.list, || {
            let make = |s: &&Save| {
                let name = if s.auto && !s.unsaved { self.t("saved-by-itself") } else { s.name.clone() };
                let help = match &s.broken {
                    Some(why) => why.clone(),
                    None => Menu::line(&[&s.name, &s.when]),
                };
                // (first: the name of a map may take the whole line)
                let cheated = if s.cheated { self.t("cheated") } else { String::new() };
                Item {
                    note: Menu::line(&[&cheated, if s.map == name { "" } else { s.map.as_str() }]).into(),
                    pic: s.picture.clone().and_then(|p| self.pic(p)),
                    help: help.into(),
                    ..Item::new(self.id(&format!("save:{}", s.id)), &name)
                }
            };
            self.found_saves().iter().map(make).collect()
        })
    }

    pub(crate) fn saving(&self) -> Page {
        let Some(v) = &self.world.saving else { return Page::new("saving", "saving", &self.t("saving")) };
        let mut p = Page::new("saving", "saving", &self.t("saving"));
        let l = &self.at.saving.list;
        let mut first = Id::NONE;
        // what they came for is the button that stands out
        let loads = self.at.saving.loads && v.can_load;
        if !v.name.is_empty() {
            let save = if loads { self.small("save", "save", Some(Sign::Save)) } else { self.main("save", "save", Some(Sign::Save)) };
            first = save.id;
            let name = Body::Search { id: self.id("save-name"), text: self.at.saving.name.as_str().into(), hint: v.name.as_str().into() };
            p = p.with("name", name).with("save", self.small_items("saving-save", vec![save]));
        }
        if self.saves_of_match().len() > MANY || !l.text.is_empty() {
            p = p.with("search", self.search("search", &l.text, "search")).hint(Action::Search, &self.t("search"));
        }
        let items = self.saving_items();
        if items.items.is_empty() {
            let (title, text) = if l.text.is_empty() { ("saves-none", "saves-none-text") } else { ("no-hits", "no-hits-text") };
            return p.with("story", self.empty(title, text)).first(first);
        }
        if first.is_none() || loads {
            first = items.chosen.map_or(first, |n| items.items[n].id);
        }
        let found = self.found_saves();
        let said = |s: &&Save| Line {
            time: if s.seconds > 0 { clock(s.seconds).into() } else { "".into() },
            players: if s.players > 0 { s.players.to_string().into() } else { "".into() },
            when: s.when.as_str().into(),
        };
        let lines: Rc<[Line]> = found.iter().map(said).collect();
        let names = ["saving-time", "saving-players", "saving-when"].map(|k| Rc::from(self.t(k)));
        let shown = items.clone();
        p = p.with("list", Body::Own(Rc::new(move |room| table(&shown, &lines, &names, room))));
        if let Some(s) = items.chosen.and_then(|n| found.get(n)) {
            let mut act = Vec::new();
            if v.can_load {
                let load = if loads { self.main("load", "load", Some(Sign::Flag)) } else { self.small("load", "load", Some(Sign::Flag)) };
                act.push(Item { locked: s.broken.is_some(), ..load });
            }
            // (the next one that is written by itself would take its place)
            // (and a match of other games would be another file)
            if !v.name.is_empty() && !s.auto && !s.unsaved && (v.games.is_empty() || s.games == v.games) {
                act.push(self.small("overwrite", "overwrite", Some(Sign::Save)));
            }
            act.push(self.small("rename", "rename", None));
            act.push(self.small("delete", "delete", Some(Sign::Cross)));
            p = p.with("act", Body::Items(Items::new("saving-act", act)));
        }
        p.first(first).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// `load`: whoever comes wants another savegame, not to save this match.
    pub fn open_saving(&mut self, ui: &mut Ui, load: bool) {
        self.at.saving = At { loads: load, ..At::default() };
        self.open(ui, "saving");
    }

    pub(crate) fn on_saving(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Text(t), "search") => self.at.saving.list.text = t.clone(),
            (What::Text(t), "save-name") => self.at.saving.name = t.chars().take(LONGEST).collect(),
            // (whoever has typed a name presses once more)
            (What::Done, "save-name") => ui.focus(e.seat, id("save"), 0),
            (What::Press, "save") => self.save_match(ui),
            (What::Press, _) => {
                let items = self.saving_items();
                let row = self.at.is_row(name);
                if row && !self.choose_row("saving", &items, name) {
                    return;
                }
                self.with_kept(ui, &items, if row { "load" } else { name });
            }
            _ => {}
        }
    }

    fn save_match(&mut self, ui: &mut Ui) {
        let Some(v) = &self.world.saving else { return };
        let typed = self.at.saving.name.trim();
        let name = if typed.is_empty() { v.name.clone() } else { file_name(typed) };
        // (also one of another game: they lie in the same folder)
        let same = |s: &&Save| !s.elsewhere && !s.unsaved && s.network == v.network && s.name.to_lowercase() == name.to_lowercase();
        match self.world.saves.iter().find(same).map(|s| s.name.clone()) {
            Some(old) => self.ask_overwrite(ui, &old),
            None => self.out(Out::SaveMatch(name)),
        }
    }

    fn ask_overwrite(&mut self, ui: &mut Ui, name: &str) {
        let q = Question { text: self.tw("ask-overwrite", &[("name", name)]), ..self.question("overwrite", "", &["no", "overwrite"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::SaveMatch(name.into())])));
    }

    /// With the one that is chosen.
    fn with_kept(&mut self, ui: &mut Ui, items: &Items, what: &str) {
        let Some(v) = self.world.saving.clone() else { return };
        let Some(s) = self.chosen_row(items, &self.at.saving.list).and_then(|n| self.save_named(&n)).cloned() else { return };
        match what {
            "load" if !v.can_load => {}
            "load" => match s.broken {
                Some(why) => self.error(ui, &why),
                None if v.lost.is_empty() => self.out(Out::Load(s.id)),
                None => {
                    let q = Question { text: v.lost, ..self.question("load", "", &["cancel", "load"]) };
                    self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Load(s.id)])));
                }
            },
            "overwrite" => self.ask_overwrite(ui, &s.name),
            "rename" => self.rename(ui, "save", &s.id, &s.name),
            "delete" => self.ask_delete(ui, &s.name, Then::Do(vec![Out::DeleteSave(s.id)])),
            _ => {}
        }
    }
}

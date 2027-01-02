// SPDX-License-Identifier: GPL-3.0-or-later

//! The savegames of the match below, on one page: save it, load another one, and look after them.
//! They are shown map by map, like folders, beginning with the one of this match.

use super::{
    List,
    saves::{folder_row, folders},
};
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
    skin,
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
    /// The map whose savegames are shown; `None`: that of the match.
    pub folder: Option<String>,
}

/// From this width of the list on (in units) the maps stand beside their savegames.
pub(crate) const BESIDE: f32 = 1360.0;
/// And that wide they are then.
const MAPS: f32 = 380.0;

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
    /// `pic`: with a picture of the map.
    fn of(w: f32, pic: bool) -> Columns {
        // (as wide as their titles and the letters of Settlers II need it; a name comes before all others)
        let pic = if pic && w >= 560.0 { 96.0 } else { 0.0 };
        let when = if w >= 880.0 { 312.0 } else { 240.0 };
        let mut rest = w - 40.0 - NAME - when - GAP - if pic > 0.0 { pic + GAP } else { 0.0 };
        let mut take = |wide: f32| {
            let room = rest >= wide + GAP;
            rest -= if room { wide + GAP } else { 0.0 };
            if room { wide } else { 0.0 }
        };
        let (time, players) = (take(176.0), take(200.0));
        Columns { pic, time, players, when }
    }
}

/// A name gets so much at least where there is room for more than that and when it was.
const NAME: f32 = 480.0;
/// Where a look has less room than it says, the other columns give way before a name gets less.
const LEAST: f32 = 200.0;
const ROW: f32 = 84.0;
/// The name of the list of the maps.
pub(crate) const MAP_LIST: &str = "saving-maps";
/// Without a picture.
const LOW: f32 = 62.0;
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
    kids.push(name.wide().least(LEAST, 0.0));
    for (text, w) in [(&l.time, c.time), (&l.players, c.players)] {
        if w > 0.0 {
            kids.push(label(text).lines(1).right().width(Len::Units(w)).spare());
        }
    }
    kids.push(label(&l.when).lines(1).right().width(Len::Units(c.when)));
    let line = row(kids).gap(GAP).align(Align::Center, Align::Start);
    held(i, press(i.id, line).plate(Plate::Row).chosen(chosen)).help(&i.help)
}

/// One of the maps: how many savegames there are of it at its right end.
fn map_line(i: &Item, chosen: bool) -> Node {
    let pic = i.pic.map_or_else(space, |p| picture(p, 72.0, 45.0)).width(Len::Units(72.0)).height(Len::Units(45.0));
    let line = row(vec![pic, label(&i.name).lines(2).brief().wide(), note(&i.note).lines(1)]).gap(10.0).align(Align::Center, Align::Start);
    press(i.id, line).plate(Plate::Row).chosen(chosen).help(&i.help)
}

/// All maps, below each other.
fn maps(items: &Items) -> Node {
    let (all, chosen) = (items.items.clone(), items.chosen);
    let mut list = rows(items.id, all.len(), ROW, move |i| map_line(&all[i], chosen == Some(i))).gap(6.0);
    if let Kind::Rows(r) = &mut list.kind {
        r.ids = items.items.iter().map(|i| i.id).collect();
        r.chosen = items.chosen;
    }
    list
}

/// Beside `list` all maps, where there is room for them. It is made for the rest of the width.
fn beside(all: Option<&Items>, room: &Room, list: impl Fn(&Room) -> Node) -> Node {
    let Some(all) = all.filter(|_| room.w >= BESIDE) else { return list(room) };
    let rest = Room { w: room.w - MAPS - 16.0, ..*room };
    row(vec![column(vec![maps(all)]).width(Len::Units(MAPS)).tall(), list(&rest).fill()]).gap(16.0).fill()
}

/// What the columns are, in the words of `names`, and below all savegames. `one`: all of one map, which
/// is named and drawn beside them.
fn table(items: &Items, lines: &Rc<[Line]>, names: &[Rc<str>; 3], one: bool, room: &Room) -> Node {
    let c = Columns::of(room.w, !one);
    let (all, said, chosen) = (items.items.clone(), lines.clone(), items.chosen);
    // (a second line says which build one is of)
    let low = one && all.iter().all(|i| i.note.is_empty());
    let mut list = rows(items.id, all.len(), if low { LOW } else { ROW }, move |i| line(&all[i], &said[i], chosen == Some(i), c)).gap(6.0);
    if let Kind::Rows(r) = &mut list.kind {
        r.ids = items.items.iter().map(|i| i.id).collect();
        r.chosen = items.chosen;
        r.steady = room.h >= 420.0;
    }
    if room.h < 420.0 {
        return list;
    }
    // (what gives way in the lines does so here, too)
    let before = if c.pic > 0.0 { c.pic + GAP } else { 0.0 };
    let mut top = vec![space().height(Len::Fit).wide().least(LEAST + before, 0.0)];
    for (name, w) in names.iter().zip([c.time, c.players]) {
        if w > 0.0 {
            top.push(note(name).lines(1).right().width(Len::Units(w)).spare());
        }
    }
    top.push(note(&names[2]).lines(1).right().width(Len::Units(c.when)));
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
        // (the one that it writes itself goes on all the time: the note says so)
        let ours = |s: &&Save| !s.elsewhere && s.id != v.file && s.network == v.network && (v.games.is_empty() || s.games.iter().any(|g| v.games.contains(g)));
        let mut all: Vec<&Save> = self.world.saves.iter().filter(ours).collect();
        let map = self.map_of_match();
        // (they come sorted by when they were written)
        all.sort_by_key(|s| (!s.unsaved, map.is_empty() || s.map != map));
        all
    }

    /// Its map, as savegames of it are called.
    fn map_of_match(&self) -> String {
        let Some(v) = &self.world.saving else { return String::new() };
        // (the match may know it by another name than the lists)
        let title = wusel_catalog::plain(&v.map);
        let known = |m: &&wusel_catalog::MapEntry| m.titles.contains(&title) && (v.games.is_empty() || v.games.contains(&m.game));
        let map = self.world.maps.iter().find(known).map_or_else(|| v.map.clone(), |m| m.name.show(self.world.language));
        let there = |map: &str| self.world.saves.iter().any(|s| s.map == map);
        if there(&v.map) && !there(&map) { v.map.clone() } else { map }
    }

    /// The maps there are savegames of, that of the match first; none if there is no choice.
    fn maps_of_saves(&self) -> Vec<(String, usize, Option<Picture>)> {
        if !self.by_map() {
            return Vec::new();
        }
        let own = self.map_of_match();
        let all = self.saves_of_match();
        let all = folders(all.iter().copied());
        let mut out: Vec<_> = all.iter().map(|f| (f.map.to_string(), f.saves.len(), f.picture())).collect();
        match out.iter().position(|f| f.0 == own) {
            Some(n) => out[..=n].rotate_right(1),
            None => out.insert(0, (own, 0, None)),
        }
        if out.len() > 1 { out } else { Vec::new() }
    }

    /// The map whose savegames the page shows; `None`: all of them.
    fn map_shown(&self) -> Option<String> {
        let at = &self.at.saving;
        if !self.by_map() || !at.list.text.is_empty() {
            return None;
        }
        let own = self.map_of_match();
        // (the last one of another map may have been deleted)
        let there = |map: &String| self.saves_of_match().iter().any(|s| s.map == *map);
        Some(at.folder.clone().filter(there).unwrap_or(own))
    }

    fn found_saves(&self) -> Vec<&Save> {
        let find = &self.at.saving.list.text;
        let map = self.map_shown();
        let shown = |s: &&Save| map.as_ref().is_none_or(|map| s.map == *map) && Menu::fits(find, &[&s.name, &s.map, &s.when]);
        self.saves_of_match().into_iter().filter(shown).collect()
    }

    /// To the savegames of another map. True if they were not shown.
    pub(crate) fn show_map(&mut self, map: &str) -> bool {
        if self.map_shown().as_deref() == Some(map) {
            return false;
        }
        let at = &mut self.at.saving;
        (at.folder, at.list) = (Some(map.into()), List::default());
        self.lists.borrow_mut().remove("saving-list");
        true
    }

    fn saving_items(&self) -> Items {
        self.kept("saving-list", &self.at.saving.list, || {
            // (the map is named and drawn beside those of one)
            let one = self.at.saving.list.text.is_empty() && !self.maps_of_saves().is_empty();
            let make = |s: &&Save| {
                let name = if s.auto && !s.unsaved { self.t("saved-by-itself") } else { s.name.clone() };
                let build = s.build.as_deref().unwrap_or_default();
                let map = if one || s.map == name { "" } else { s.map.as_str() };
                let help = match &s.broken {
                    Some(why) => why.clone(),
                    None => Menu::line(&[&s.name, &s.when, build]),
                };
                // (first: the name of a map may take the whole line)
                let cheated = if s.cheated { self.t("cheated") } else { String::new() };
                Item {
                    note: Menu::line(&[&cheated, map, build]).into(),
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
        let map = self.map_of_match();
        let about = match v.file.is_empty() {
            true => map,
            false => Menu::line(&[&map, &clock(v.seconds), &self.t("match-saved")]),
        };
        let mut p = Page::new("saving", "saving", &self.t("saving")).note(&about);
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
        let all_maps = self.maps_of_saves();
        let one = !all_maps.is_empty() && l.text.is_empty();
        let mut folders = None;
        if !all_maps.is_empty() {
            let shown = self.map_shown();
            let at = shown.and_then(|map| all_maps.iter().position(|f| f.0 == map));
            let called = |map: &str| if map.is_empty() { self.t("folder-other") } else { map.to_string() };
            let row = |(map, n, pic): &(String, usize, Option<Picture>)| Item {
                note: n.to_string().into(),
                help: Menu::line(&[&called(map), &self.save_count(*n)]).into(),
                pic: pic.clone().and_then(|p| self.pic(p)),
                ..Item::new(self.id(&folder_row(map)), &called(map))
            };
            folders = Some(Items { chosen: at, ..Items::new(MAP_LIST, all_maps.iter().map(row).collect()) });
            // (where there is no room for them)
            if let Some(at) = at {
                let names = all_maps.iter().map(|f| called(&f.0)).collect();
                p = p.with("map", Body::Pick(self.pick("save-map", "", names, at)));
            }
        }
        let items = self.saving_items();
        if items.items.is_empty() {
            let (title, text) = if l.text.is_empty() { ("saves-none", "saves-none-text") } else { ("no-hits", "no-hits-text") };
            let none = self.empty(title, text);
            if folders.is_none() {
                return p.with("story", none).first(first);
            }
            let words = move |room: &Room| column(vec![skin::part(&none, room)]).fill();
            return p.with("list", Body::Own(Rc::new(move |room| beside(folders.as_ref(), room, &words)))).first(first);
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
        p = p.with("list", Body::Own(Rc::new(move |room| {
            beside(folders.as_ref(), room, |room| table(&shown, &lines, &names, one, room))
        })));
        if let Some(s) = items.chosen.and_then(|n| found.get(n)) {
            let mut act = Vec::new();
            if v.can_load {
                let load = if loads { self.main("load", "load", Some(Sign::Flag)) } else { self.small("load", "load", Some(Sign::Flag)) };
                act.push(Item { locked: s.broken.is_some(), ..load });
            }
            // (the next one that is written by itself would take its place)
            // (and a match of other games would be another file)
            if !v.name.is_empty() && !s.auto && !s.unsaved && !s.whole && s.build.is_none() && (v.games.is_empty() || s.games == v.games) {
                act.push(self.small("overwrite", "overwrite", Some(Sign::Save)));
            }
            if s.build.is_none() {
                act.push(self.small("rename", "rename", None));
            }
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
            (What::Choose(n), "save-map") => {
                if let Some((map, ..)) = self.maps_of_saves().into_iter().nth(*n) {
                    self.show_map(&map);
                }
            }
            (What::Press, _) if name.starts_with("folder:") => _ = self.show_map(&name["folder:".len()..]),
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
        // (also one of another game: they lie in the same folder, those of another build do not)
        let same = |s: &&Save| !s.elsewhere && !s.unsaved && !s.whole && s.build.is_none() && s.network == v.network && s.name.to_lowercase() == name.to_lowercase();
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
            "overwrite" if s.build.is_none() && !s.whole => self.ask_overwrite(ui, &s.name),
            "rename" if s.build.is_none() => self.rename(ui, "save", &s.id, &s.name),
            "delete" => self.delete_save(ui, &s),
            _ => {}
        }
    }
}

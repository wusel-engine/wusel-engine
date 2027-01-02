// SPDX-License-Identifier: GPL-3.0-or-later

//! What is on the pages: the bars over the land, and everything else in sheets.

use crate::{
    acts::{Do, text_of},
    desk::{Desk, Drawer, Small, Wheel},
    hand::{self, Areas, Kit, Value as Set, area_key, height_key, resource_key},
    keep,
    look::{self, Stock, owner_color, resource_color},
    marks::Show,
    paper::{Pen, WIDEST},
    picked::obstacle_key,
    script::View,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_map::{
    check::{Fault, Problem, Severity},
    doc::{Layer, MAX_SIDE, MIN_SIDE, Mode, Resource, StartGoods, TextKind, slot},
    fair::Good,
    formats::{Loss, Lost},
    grid::{Symmetry, WhyNot},
    houses,
    memory, names, repeat, whole,
};
use wusel_mapgen::sketch::{Close, Paint, Wrong};
use wusel_ui::{
    draw::Pic,
    node::{Column, Id, Len, Sign, id},
    page::*,
};

/// What lies over the land now.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Sheet {
    /// The page with everything else, by tab.
    Map(usize),
    /// Everything there is for the tool in the hand; a page of its own on a small screen.
    More(bool),
    Layers,
    Symmetry,
    /// Everything that can be the ground of the chosen place, or (first `true`) grow there; a page
    /// of its own on a small screen.
    There(bool, bool),
    Tribe(usize),
    /// The random map, by group of settings.
    Random(usize),
    /// Maps from the same sketch, to choose one.
    Four,
    Script(View),
    Ask(Ask),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    Leave,
    Open,
    Export,
}

/// Tabs of the page of the map, as in `TABS`; the first is about the map itself.
pub(crate) const PLAYERS: usize = 1;
pub(crate) const CHECK: usize = 2;
pub(crate) const FAIR: usize = 3;
pub(crate) const WHOLE: usize = 4;
pub(crate) const SCRIPT: usize = 5;
pub(crate) const FILE: usize = 6;
const TABS: [&str; 7] = ["map", "players", "check", "fair", "whole", "script", "file"];

impl Sheet {
    pub fn id(&self) -> Id {
        id(match self {
            Sheet::Map(_) => "map",
            Sheet::More(_) => "more",
            Sheet::Layers => "layers",
            Sheet::Symmetry => "symmetry",
            Sheet::There(..) => "there",
            Sheet::Tribe(_) => "tribe",
            Sheet::Random(_) => "random",
            Sheet::Four => "four",
            Sheet::Script(v) => v.name(),
            Sheet::Ask(_) => "ask",
        })
    }

    /// It is a page of its own and not a sheet.
    pub fn is_page(&self) -> bool {
        matches!(self, Sheet::Map(_) | Sheet::Random(_) | Sheet::Four | Sheet::Script(_) | Sheet::More(true) | Sheet::There(_, true))
    }

    /// It shows what only a look at the whole map tells.
    pub fn is_studied(&self) -> bool {
        matches!(self, Sheet::Map(CHECK | FAIR | FILE))
    }
}

/// Stands for a new line where a text is typed.
pub(crate) const NEW_LINE: &str = "¶";

/// The languages a map can have texts in. The first is for all others.
const LANGUAGES: [&str; 8] = ["*", "en", "de", "es", "fr", "ru", "zh-Hans", "pl"];

pub(crate) fn text_language(n: usize) -> &'static str {
    LANGUAGES[n.min(LANGUAGES.len() - 1)]
}

/// Symmetries somebody would look for, for each kind of ground.
fn symmetry_key(s: Symmetry) -> &'static str {
    match s {
        Symmetry::None => "none",
        Symmetry::Diagonal => "diagonal",
        Symmetry::AntiDiagonal => "anti-diagonal",
        Symmetry::BothDiagonals => "both-diagonals",
        Symmetry::HalfTurn => "half-turn",
        Symmetry::LeftRight => "left-right",
        Symmetry::UpDown => "up-down",
        Symmetry::LeftRightUpDown => "four",
        Symmetry::RepeatAcross => "repeat-across",
        Symmetry::RepeatDown => "repeat-down",
        Symmetry::RepeatBoth => "repeat-both",
        Symmetry::Eight => "eight",
        Symmetry::ThirdTurns { .. } => "third-turns",
        Symmetry::SixthTurns { .. } => "sixth-turns",
        Symmetry::QuarterTurns => "quarter-turns",
        Symmetry::Repeat { .. } => "repeat",
    }
}

pub(crate) fn why_key(w: WhyNot) -> &'static str {
    match w {
        WhyNot::Slanted => "slanted",
        WhyNot::NotSlanted => "not-slanted",
        WhyNot::SixNeighbours => "six",
        WhyNot::NotSquare => "not-square",
        WhyNot::HasEdge => "edge",
        WhyNot::OddWidth => "odd-width",
        WhyNot::HeightNotBy4 => "height-by-4",
        WhyNot::OddHeight => "odd-height",
        WhyNot::DoesNotFit => "no-room",
        WhyNot::UnequalParts => "unequal",
    }
}

fn fault_key(f: Fault) -> &'static str {
    match f {
        Fault::NoLand => "no-land",
        Fault::ManyLands => "many-lands",
        Fault::UnknownTerrain => "unknown-terrain",
        Fault::OpenEdge => "open-edge",
        Fault::Neighbours => "neighbours",
        Fault::Steep => "steep",
        Fault::HighWater => "high-water",
        Fault::Objects => "objects",
        Fault::Resources => "resources",
        Fault::Ports => "ports",
        Fault::ThingsOfNobody => "things-of-nobody",
        Fault::ThingsInWater => "things-in-water",
        Fault::HousesMisplaced => "houses-misplaced",
        Fault::HousesHomeless => "houses-homeless",
        Fault::HousesEmpty => "houses-empty",
        Fault::HousesStrange => "houses-strange",
        Fault::NoPlayers => "no-players",
        Fault::ManyPlayers => "many-players",
        Fault::NoStart(_) => "no-start",
        Fault::StartGround(_) => "start-ground",
        Fault::StartRoom(_) => "start-room",
        Fault::StartsClose(..) => "starts-close",
        Fault::ComputerAlone(_) => "computer-alone",
        Fault::MixedStarts => "mixed-starts",
        Fault::FirstNotHuman => "first-not-human",
        Fault::DarkTribes => "dark-tribes",
        Fault::NoTrees => "no-trees",
        Fault::NoStones => "no-stones",
        Fault::Missing(_) => "missing",
        Fault::NoRiver => "no-river",
        Fault::NoText => "no-text",
        Fault::NoRules => "no-rules",
    }
}

const GOODS: [&str; 8] = ["land", "trees", "stones", "fish", "coal", "iron", "gold", "distance"];

fn items(name: &str, all: Vec<Item>) -> Body {
    Body::Items(Items::new(name, all))
}

impl Desk {
    /// Remembers what an item does and gives it its name.
    pub(crate) fn does(&mut self, name: &str, d: Do) -> Id {
        let id = id(name);
        self.acts.insert(id, d);
        id
    }

    /// A button with the texts `map-<key>` and `map-<key>-help`.
    pub(crate) fn item(&mut self, key: &str, sign: Option<Sign>, d: Do) -> Item {
        let id = self.does(key, d);
        let help = self.words.say(&format!("map-{key}-help"));
        Item { sign, help: help.into(), ..Item::new(id, &self.words.say(&format!("map-{key}"))) }
    }

    /// The same as only a sign: its name begins the help.
    fn sign(&mut self, key: &str, sign: Sign, d: Do) -> Item {
        let i = self.item(key, Some(sign), d);
        Item { help: format!("{}. {}", i.name, i.help).into(), ..i }
    }

    pub(crate) fn entry(&mut self, key: &str, d: Do, value: Value) -> Entry {
        let id = self.does(key, d);
        Entry::new(id, &self.words.say(&format!("map-{key}")), &self.words.say(&format!("map-{key}-help")), value)
    }

    pub(crate) fn head(&self, key: &str) -> Entry {
        Entry::new(id(key).at(1), &self.words.say(&format!("map-{key}")), "", Value::Head)
    }

    /// A line that does something when it is pressed.
    fn line_to_press(&mut self, key: &str, d: Do) -> Entry {
        self.entry(key, d, Value::Press("".into()))
    }

    pub(crate) fn choice(&self, prefix: &str, names: &[&str], at: usize) -> Value {
        Value::Choice { names: names.iter().map(|n| self.words.say(&format!("map-{prefix}-{n}")).into()).collect(), at }
    }

    fn small_picture(&mut self, name: &str, s: Small) -> Pic {
        let pic = id("small").at(id(name).0 as usize).at(self.maps);
        self.pics.entry(pic).or_insert(s);
        pic
    }

    pub(crate) fn player_name(&self, owner: u8) -> String {
        if owner == 0 { self.words.say("map-nobody") } else { self.words.fill("map-player", &[("n", &owner.to_string())]) }
    }

    // ---- over the land ----

    pub(crate) fn land_page(&mut self) -> Page {
        if self.on_paper() {
            return self.paper_page();
        }
        let kit = self.hand.kit;
        let small = self.small();
        let key = format!("map-tool-{}", kit.key());
        let mut p = Page::new("land", "land", &self.words.say(&key));
        let kits = Kit::of(self.ed.doc().ground());
        let mut tools: Vec<Item> = Vec::new();
        for k in &kits {
            let mut i = self.sign(&format!("tool-{}", k.key()), k.sign(), Do::Kit(*k));
            if !small {
                i.help = format!("{} [{}]", i.help, k.number()).into();
            }
            tools.push(i);
        }
        let chosen = kits.iter().position(|k| *k == kit);
        let picks = Item { rank: Rank::Small, ..self.sign("symmetry", Sign::Mirror, Do::Symmetry) };
        let settings = self.wheel.is_none() && (!small && self.panel || self.drawer == Some(Drawer::Settings));
        if small {
            let mut now = self.sign("tools", kit.sign(), Do::Drawer(Drawer::Tools));
            now.first = true;
            let set = self.sign("settings", Sign::Gear, Do::Drawer(Drawer::Settings));
            let rubber = Item { locked: kit == Kit::Select, ..self.sign("eraser", Sign::Rubber, Do::Eraser) };
            let chosen = match self.drawer {
                _ if self.erasing => Some(2),
                Some(Drawer::Tools) => Some(0),
                Some(Drawer::Settings) => Some(1),
                None => None,
            };
            p = p.with("tools", Body::Items(Items { chosen, ..Items::new("bar", vec![now, set, rubber]) }));
        } else {
            p = p.with("tools", Body::Items(Items { chosen, ..Items::new("bar", tools.clone()) }));
        }
        if small && self.drawer == Some(Drawer::Tools) {
            p.title = self.words.say("map-tools").into();
            let mut all = tools;
            let i = self.item("layers", Some(Sign::Layers), Do::Layers);
            all.extend([picks.clone(), i]);
            // their names stand beside the signs
            for (n, k) in kits.iter().enumerate() {
                all[n].help = self.words.say(&format!("map-tool-{}-help", k.key())).into();
            }
            p = p.with("drawer", Body::Items(Items { chosen, ..Items::new("drawer", all) }));
        } else if settings {
            p = self.settings(p);
        }

        let done = |label: Option<&str>| label.map(|l| self.words.say(&format!("map-did-{l}")));
        let (undo, redo) = (done(self.ed.undo_label()), done(self.ed.redo_label()));
        let mut quick = Vec::new();
        for (key, sign, d, label) in [("undo", Sign::Undo, Do::Undo, undo), ("redo", Sign::Redo, Do::Redo, redo)] {
            let mut i = self.sign(key, sign, d);
            i.locked = label.is_none();
            if let Some(l) = label {
                i.help = format!("{}: {l}", i.name).into();
            }
            quick.push(i);
        }
        if !small {
            if self.uses_fingers() {
                quick.push(Item { locked: kit == Kit::Select, ..self.sign("eraser", Sign::Rubber, Do::Eraser) });
            }
            quick.push(picks);
            quick.push(self.sign("layers", Sign::Layers, Do::Layers));
            quick.push(self.sign("try", Sign::Play, Do::Try));
            quick.push(self.sign("save", Sign::Save, Do::Save));
        }
        quick.push(self.sign("menu", Sign::Menu, Do::Menu));
        p = p.with("quick", Body::Items(Items::new("quick", quick)));

        if let (Some(pic), false) = (self.mini, small) {
            let (w, h) = self.ed.doc().size();
            // (a world of Settlers I leans as well, but goes on at its sides)
            let slanted = self.ed.doc().ground().has_rings();
            let wide = f32::from(w) + if slanted { f32::from(h) / 2.0 } else { 0.0 };
            // rows are closer together than points in a row
            let m = self.canvas.measure();
            let part = f32::from(h) * m.down / (wide * m.across);
            let k = (250.0f32).min(190.0 / part);
            let help = self.words.say("map-mini-help");
            let i = Item { pic: Some(pic), place: Some((k, k * part)), help: help.into(), ..Item::new("mini", "") };
            p = p.with("mini", items("minis", vec![i]));
        }
        if small && self.drawer.is_none() && self.wheel.is_none() && kit.has_brush() {
            let v = f32::from(self.hand.brush().radius);
            let e = self.entry("size", Do::Set("size"), Value::Slider { v, from: 0.0, to: v.max(24.0), step: 1.0, unit: "".into() });
            p = p.with("size", Body::Options(vec![e].into()));
        }
        if let Some((title, text)) = self.status(small) {
            p = p.with("say", Body::Story { title: title.into(), text: text.into(), pic: None });
        }
        if let Some((w, r)) = &self.wheel {
            let chosen = r.chosen().map(|c| c.1);
            let w = *w;
            p = p.with("wheel", self.wheel_items(w, chosen));
        } else if self.sheets.is_empty() && (self.uses_pad() || self.uses_mouse()) {
            for (a, key) in self.button_words() {
                p = p.hint(a, &self.words.say(&format!("map-{key}")));
            }
        }
        p
    }

    /// What the buttons do now.
    fn button_words(&self) -> Vec<(Action, &'static str)> {
        let pad = self.uses_pad();
        let away = if pad { Action::Cancel } else { Action::DropTool };
        if self.pasting || self.carry {
            return vec![(Action::Paint, "paste"), (away, "do-away")];
        }
        let (does, other) = match self.hand.kit {
            Kit::Select if self.under().is_some_and(|at| self.is_picked(at)) => ("do-next", None),
            Kit::Select => ("do-choose", None),
            Kit::Height => (["heights-raise", "heights-level", "heights-flatten", "heights-smooth", "heights-rough", "heights-site"][self.hand.heights as usize], Some("do-lower")),
            Kit::Starts | Kit::Things => ("paste", Some("erase")),
            Kit::Areas if self.names_areas() => ("paste", Some("erase")),
            _ => ("paint", Some("erase")),
        };
        let mut all = vec![(Action::Paint, does)];
        all.extend(other.map(|o| (Action::Erase, o)));
        let has_tool = self.hand.kit != self.hand.rest;
        if has_tool {
            all.push((away, "do-away"));
        }
        match pad {
            true => all.extend([(Action::Pick, "pick"), (Action::ToolWheel, "tools"), (Action::GameMenu, "menu")]),
            false => all.push((Action::DragMap, "do-map")),
        }
        if !pad && !has_tool {
            all.push((Action::ZoomIn, "do-zoom"));
        }
        all
    }

    pub(crate) fn uses_fingers(&self) -> bool {
        self.ui.screen().touch
    }

    /// What there is to say: about the place under the pointer, or what to do now.
    fn status(&mut self, small: bool) -> Option<(String, String)> {
        if self.wheel.is_some() {
            return None;
        }
        if self.pasting {
            return Some((self.words.say("map-paste"), self.words.say(if small { "map-paste-finger" } else { "map-paste-how" })));
        }
        if small || self.uses_pad() {
            return None;
        }
        if self.carry {
            let why = self.site.as_ref().and_then(|s| s.done.err()).map(|o| format!("map-no-place-{}", obstacle_key(o)));
            return Some((self.words.say("map-move-it"), self.words.say(&why.unwrap_or("map-paste-how".into()))));
        }
        let i = self.under()?;
        if let Some(why) = self.site.as_ref().and_then(|s| s.done.err()) {
            return Some((String::new(), self.words.say(&format!("map-no-place-{}", obstacle_key(why)))));
        }
        let doc = self.ed.doc();
        let (x, y) = self.ed.grid().xy(i);
        let mut parts = vec![self.words.fill("map-height-is", &[("n", &doc.get(Layer::Height, i).to_string())])];
        let ground = look::meant(doc.ground(), doc.get(Layer::Ground, i));
        parts.extend(look::grounds(doc).iter().find(|g| g.id == ground).map(|g| self.words.name(&g.name)));
        let object = doc.object(i);
        if !object.is_empty() {
            parts.push(self.words.name(object));
        }
        if let Some((r, n)) = Resource::read(doc.get(Layer::Resource, i)).filter(|r| r.1 > 0 && r.0 != Resource::Water) {
            parts.push(format!("{} {n}", self.words.say(&format!("map-resource-{}", resource_key(r)))));
        }
        if let Some(t) = self.thing_under(i).and_then(|n| doc.things().get(n)) {
            parts.push(self.thing_words(t));
        }
        parts.extend(self.areas_at(i).into_iter().filter_map(|n| Some(doc.info().places.get(n)?.name.clone())));
        Some((format!("{x}, {y}"), parts.join(" · ")))
    }

    /// The panel of the tool.
    fn settings(&mut self, mut p: Page) -> Page {
        let kit = self.hand.kit;
        if self.picked.is_some() {
            return self.picked_panel(p);
        }
        if kit == Kit::Select && self.selection.is_empty() && !self.pasting {
            p.note = self.words.say(if self.uses_fingers() { "map-select-finger" } else { "map-select-how" }).into();
        }
        // the kinds of work this tool can do
        let mut modes: Vec<(Item, bool)> = Vec::new();
        match kit {
            Kit::Height => {
                for h in hand::HEIGHTS {
                    let on = self.hand.heights == h;
                    modes.push((self.item(&format!("heights-{}", height_key(h)), None, Do::Heights(h)), on));
                }
            }
            Kit::Areas => {
                let all = hand::areas(self.ed.doc().ground());
                for a in all.iter().filter(|_| all.len() > 1) {
                    let on = self.hand.areas == *a;
                    modes.push((self.item(&format!("areas-{}", area_key(*a)), None, Do::Areas(*a)), on));
                }
            }
            Kit::Things => {
                for n in look::kinds(self.ed.doc().ground()) {
                    let key = look::KINDS[n].1;
                    let on = self.hand.kind == n;
                    modes.push((self.item(&format!("kind-{key}"), None, Do::Kind(n)), on));
                }
            }
            _ => {}
        }
        if !modes.is_empty() {
            let chosen = modes.iter().position(|m| m.1);
            p = p.with("drawer", Body::Items(Items { chosen, ..Items::new("modes", modes.into_iter().map(|m| m.0).collect()) }));
        }
        let kinds = self.kinds(if self.small() { 7 } else { 11 });
        if !kinds.is_empty() {
            let mut all = Vec::new();
            for (n, (mut i, d, on)) in kinds.into_iter().enumerate() {
                i.id = self.does(&format!("kind:{n}"), d);
                if on {
                    i.sign = Some(Sign::Check);
                }
                all.push(i);
            }
            if matches!(kit, Kit::Ground | Kit::Nature | Kit::Things) {
                all.push(self.sign("more", Sign::Search, Do::More));
            }
            let chosen = all.iter().position(|i| i.sign == Some(Sign::Check));
            p = p.with("kind", Body::Items(Items { chosen, ..Items::new("kinds", all) }));
        }
        let mut lines = Vec::new();
        if matches!(kit, Kit::Ground | Kit::Nature) {
            lines.push(self.entry("mixing", Do::Mixing, Value::Switch(self.hand.mixing)));
            let parts = if kit == Kit::Ground { self.hand.ground.len() } else { self.hand.nature.len() };
            if self.hand.mixing && parts > 1 {
                let v = Value::Slider { v: self.hand.share() as f32, from: 1.0, to: 10.0, step: 1.0, unit: " ".into() };
                lines.push(self.entry("share", Do::Share, v));
            }
        }
        if kit == Kit::Things && look::KINDS[self.hand.kind].1 != "goods" {
            let n = self.ed.doc().info().players.len();
            let names = (1..=n.max(1) as u8).map(|o| self.player_name(o).into()).collect();
            lines.push(self.entry("owner", Do::OwnerChoice, Value::Choice { names, at: usize::from(self.hand.master()) - 1 }));
        }
        if let Some(a) = self.ed.doc().info().places.get(self.hand.place).filter(|_| self.names_areas()) {
            let name = a.name.clone();
            lines.push(self.typed_line("area-name", Do::AreaName, name, crate::named::NAME));
        }
        // (what is copied matters once there is something to copy)
        let idle = kit == Kit::Select && self.selection.is_empty() && self.clip.is_none();
        for s in self.hand.settings(self.ed.doc()).into_iter().filter(|_| !idle) {
            let value = match s.value {
                Set::Switch(on) => Value::Switch(on),
                Set::Choice(names, at) => self.choice(s.key, &names, at),
                Set::Slider(v, from, to, step, unit) => {
                    Value::Slider { v: v as f32, from: from as f32, to: to as f32, step: step as f32, unit: unit.into() }
                }
            };
            lines.push(self.entry(s.key, Do::Set(s.key), value));
        }
        if !lines.is_empty() {
            p = p.with("set", Body::Options(lines.into()));
        }
        let mut acts = Vec::new();
        if kit == Kit::Select {
            let selected = !self.selection.is_empty();
            for (key, sign, d, on) in [
                ("copy", Sign::Plus, Do::Copy, selected),
                ("cut", Sign::Cross, Do::Cut, selected),
                ("paste", Sign::Down, Do::Paste, self.clip.is_some()),
                ("delete", Sign::Delete, Do::Delete, selected),
                ("select-all", Sign::Frame, Do::SelectAll, true),
                ("select-none", Sign::Cross, Do::SelectNone, selected || self.pasting),
                ("turn", Sign::Turn, Do::Turn(1), self.clip.is_some()),
                ("mirror", Sign::Mirror, Do::Mirror, self.clip.is_some()),
            ] {
                if on || !idle {
                    acts.push(Item { locked: !on, ..self.item(key, Some(sign), d) });
                }
            }
        }
        if !acts.is_empty() {
            p = p.with("act", items("acts", acts));
        }
        p
    }

    /// What the tool can put down, the chosen ones first, then what was used last, then the usual:
    /// the item, what it does, and whether it is in the hand.
    pub(crate) fn kinds(&mut self, most: usize) -> Vec<(Item, Do, bool)> {
        let doc = self.ed.doc();
        let game = doc.ground();
        let mut out = Vec::new();
        match self.hand.kit {
            Kit::Ground => {
                let all = look::grounds(doc);
                let used = self.hand.ground.iter().map(|g| g.0);
                let usual = all.iter().take(most).map(|g| g.id);
                // those in view stay where they are while one after the other is tried
                let mut ids: Vec<u16> = usual.collect();
                for id in used.chain(self.recent.grounds.iter().copied()) {
                    if !ids.contains(&id) {
                        ids.insert(0, id);
                    }
                }
                ids.truncate(most);
                for id in ids {
                    let Some(g) = all.iter().find(|g| g.id == id) else { continue };
                    let on = self.hand.ground.iter().any(|x| x.0 == id);
                    out.push((self.ground_item(g), Do::Ground(id), on));
                }
            }
            Kit::Nature => {
                let all: Vec<Rc<Stock>> = look::stocks(game, doc.landscape()).into_iter().map(Rc::new).collect();
                let mut list: Vec<Rc<Stock>> = all.iter().take(most).cloned().collect();
                let used = self.hand.nature.iter().map(|n| n.0.clone());
                for s in used.chain(self.recent.stocks.iter().filter(|s| all.contains(s)).cloned()) {
                    if !list.iter().any(|x| x.name == s.name) {
                        list.insert(0, s);
                    }
                }
                list.truncate(most);
                for s in list {
                    let on = self.hand.nature.iter().any(|x| x.0.name == s.name);
                    out.push((self.stock_item(&s), Do::Stock(s), on));
                }
            }
            Kit::Resources => {
                for r in look::resources(game) {
                    let name = self.words.say(&format!("map-resource-{}", resource_key(*r)));
                    let pic = self.small_picture(resource_key(*r), Small::Coin(resource_color(*r)));
                    out.push((Item { pic: Some(pic), ..Item::new("", &name) }, Do::Resource(*r), self.hand.resource == *r));
                }
            }
            Kit::Starts => {
                let players = doc.info().players.len();
                for n in 0..players {
                    let i = self.owner_item(n as u8 + 1);
                    out.push((i, Do::Player(n), self.hand.player == n));
                }
                let i = self.sign("add-player", Sign::Plus, Do::AddPlayer);
                out.push((i, Do::AddPlayer, false));
            }
            Kit::Things => {
                let kind = self.hand.kind.min(3);
                let all = self.things_of(kind);
                // (another tribe does not have the one from before)
                if let Some(first) = all.first().filter(|_| !all.contains(&self.hand.things[kind])) {
                    self.hand.things[kind] = first.clone();
                }
                let now = self.hand.things[kind].clone();
                let mut list: Vec<String> = all.iter().take(most).cloned().collect();
                for t in std::iter::once(now.clone()).chain(self.recent.things.iter().filter(|t| all.contains(t)).cloned()) {
                    if !list.contains(&t) {
                        list.insert(0, t);
                    }
                }
                list.truncate(most);
                for t in list {
                    let on = t == now;
                    out.push((self.thing_item(&t), Do::Thing(t), on));
                }
            }
            Kit::Areas => match self.hand.areas {
                Areas::Owner => {
                    let players = doc.info().players.len();
                    for n in 0..=players {
                        let i = self.owner_item(n as u8);
                        out.push((i, Do::Owner(n as u8), usize::from(self.hand.owner) == n));
                    }
                }
                Areas::Animals => {
                    for (n, a) in look::animals(game).iter().enumerate() {
                        let i = Item::new("", &self.words.name(a));
                        out.push((i, Do::Animal(n as u8 + 1), usize::from(self.hand.animal) == n + 1));
                    }
                }
                Areas::Named => {
                    let names: Vec<String> = doc.info().places.iter().map(|p| p.name.clone()).collect();
                    let chosen = self.hand.place;
                    // (the chosen one is there, however many there are)
                    let from = (chosen + 1).min(names.len()).saturating_sub(most);
                    for (n, name) in names.iter().enumerate().skip(from).take(most) {
                        out.push((Item::new("", name), Do::Area(n), chosen == n));
                    }
                    let i = self.sign("new-area", Sign::Plus, Do::Area(names.len()));
                    out.push((i, Do::Area(names.len()), chosen >= names.len()));
                }
                _ => {}
            },
            Kit::Height | Kit::Select => {}
        }
        out
    }

    /// What can be put down of a kind: only buildings the player's tribe has, if that is known.
    fn things_of(&self, kind: usize) -> Vec<String> {
        let doc = self.ed.doc();
        let mut all = look::things(doc.ground(), look::KINDS[kind].0);
        if let (0, Some(h)) = (kind, self.rules()) {
            let tribes = houses::tribes(doc, self.hand.master());
            all.retain(|n| tribes.iter().all(|t| h.plan(doc.ground(), t, &houses::turned(n)[0]).is_some()));
        }
        all
    }

    pub(crate) fn ground_item(&mut self, g: &look::Ground) -> Item {
        let pic = match g.name.contains(':') {
            true => self.small_picture(&format!("ground {}", g.name), Small::Ground(g.name.clone(), g.color)),
            false => self.small_picture(&format!("ground {:?}", g.color), Small::Patch(g.color)),
        };
        Item { pic: Some(pic), ..Item::new("", &self.words.name(&g.name)) }
    }

    pub(crate) fn stock_item(&mut self, s: &Stock) -> Item {
        let one = if s.name.starts_with("mix:") { s.name.clone() } else { s.mix[0].0.clone() };
        let pic = self.small_picture(&one, Small::Growth(one.clone(), s.kind));
        let name = match s.name.strip_prefix("mix:") {
            Some(m) => self.words.say(&format!("map-mix-{m}")),
            None => self.words.name(&s.name),
        };
        Item { pic: Some(pic), ..Item::new("", &name) }
    }

    fn thing_item(&mut self, name: &str) -> Item {
        // without pictures of the game the name says more than any sign
        // (a port stands in the files once for every side the water can be on)
        let pic = self.canvas.has_pictures().then(|| self.small_picture(name, Small::Thing(houses::turned(name).swap_remove(0))));
        Item { pic, ..Item::new("", &self.words.name(name)) }
    }

    fn owner_item(&mut self, owner: u8) -> Item {
        let pic = self.small_picture(&format!("owner {owner}"), Small::Coin(owner_color(owner)));
        Item { pic: Some(pic), ..Item::new("", &self.player_name(owner)) }
    }

    fn wheel_items(&mut self, w: Wheel, chosen: Option<usize>) -> Body {
        let mut all: Vec<Item> = match w {
            Wheel::Tools if self.on_paper() => {
                Pen::ALL.iter().map(|p| self.item(&format!("pen-{}", p.key()), Some(p.sign()), Do::Pen(*p))).collect()
            }
            Wheel::Kinds if self.on_paper() => {
                let paints = self.paints();
                paints.into_iter().enumerate().map(|(n, p)| Item { id: id(&format!("wheel:{n}")), ..self.paint_item(p) }).collect()
            }
            Wheel::Tools => {
                let kits = Kit::of(self.ed.doc().ground());
                kits.iter().map(|k| self.item(&format!("tool-{}", k.key()), Some(k.sign()), Do::Kit(*k))).collect()
            }
            Wheel::Kinds => {
                let kinds = self.kinds(10);
                kinds.into_iter().enumerate().map(|(n, (i, d, _))| Item { id: self.does(&format!("wheel:{n}"), d), ..i }).collect()
            }
        };
        if all.is_empty() {
            all.push(Item::new("wheel:none", &self.words.say("map-nothing-to-choose")));
        }
        let n = all.len() as f32;
        for (k, i) in all.iter_mut().enumerate() {
            // the first at the top, then clockwise, as the stick points
            let (sin, cos) = (k as f32 / n * std::f32::consts::TAU).sin_cos();
            i.place = Some((0.5 + sin * 0.4, 0.5 - cos * 0.42));
            i.id = i.id.at(7);
        }
        Body::Items(Items { chosen, ..Items::new("wheel", all) })
    }

    // ---- sheets ----

    pub(crate) fn sheet_page(&mut self, s: &Sheet) -> Page {
        self.acts.insert(BACK, Do::Close);
        let done = self.words.say("map-back");
        let p = match s {
            Sheet::Map(tab) => self.map_page(*tab),
            Sheet::More(page) => self.more_page(*page),
            Sheet::Layers => self.layers_page(),
            Sheet::Symmetry => self.symmetry_page(),
            Sheet::There(grows, whole) => self.there_page(*grows, *whole),
            Sheet::Tribe(p) => self.tribe_page(*p),
            Sheet::Random(g) => self.random_page(*g),
            Sheet::Four => self.four_page(),
            Sheet::Script(v) => self.script_page(*v),
            Sheet::Ask(a) => self.ask_page(*a),
        };
        p.back(&done)
    }

    fn more_page(&mut self, whole: bool) -> Page {
        let p = Page::new("more", if whole { "things" } else { "behind" }, &self.words.say(&format!("map-tool-{}", self.hand.kit.key())));
        let search = id("search");
        self.acts.insert(search, Do::More);
        let hint = self.words.say("map-search");
        let game = self.ed.doc().ground();
        let mut all: Vec<(Item, Do, bool)> = Vec::new();
        match self.hand.kit {
            Kit::Nature => {
                for s in look::stocks(game, self.ed.doc().landscape()) {
                    let s = Rc::new(s);
                    let on = self.hand.nature.iter().any(|x| x.0.name == s.name);
                    all.push((self.stock_item(&s), Do::Stock(s), on));
                }
            }
            Kit::Things => {
                let kind = self.hand.kind.min(3);
                for t in self.things_of(kind) {
                    let on = self.hand.things[kind] == t;
                    all.push((self.thing_item(&t), Do::Thing(t), on));
                }
            }
            _ => {
                for g in look::grounds(self.ed.doc()) {
                    let on = self.hand.ground.iter().any(|x| x.0 == g.id);
                    all.push((self.ground_item(&g), Do::Ground(g.id), on));
                }
            }
        }
        let wanted = self.search.trim().to_lowercase();
        let mut list = Vec::new();
        for (n, (mut i, d, on)) in all.into_iter().enumerate() {
            if wanted.is_empty() || i.name.to_lowercase().contains(&wanted) {
                i.id = self.does(&format!("more:{n}"), d);
                i.sign = on.then_some(Sign::Check);
                list.push(i);
            }
        }
        let chosen = list.iter().position(|i| i.sign.is_some());
        let p = p.with("search", Body::Search { id: search, text: self.search.as_str().into(), hint: hint.into() });
        if list.is_empty() {
            let text = self.words.say("map-nothing-found");
            return p.with("story", Body::Story { title: text.into(), text: "".into(), pic: None });
        }
        p.with(if whole { "main" } else { "list" }, Body::Items(Items { chosen, ..Items::new("all", list) }))
    }

    fn layers_page(&mut self) -> Page {
        let p = Page::new("layers", "behind", &self.words.say("map-layers"));
        let mut lines = Vec::new();
        for s in Show::ALL {
            let on = self.shows.contains(&s);
            lines.push(self.entry(&format!("show-{}", s.key()), Do::Show(s), Value::Switch(on)));
        }
        p.with("main", Body::Options(lines.into()))
    }

    /// How often the map of the sketch lies side by side and below each other.
    fn sketch_times(&self) -> (u16, u16) {
        self.recipe.as_ref().map_or((1, 1), |r| (r.repeat().across, r.repeat().down))
    }

    /// The same for the sheet of a sketch: what is drawn on one side appears on the others.
    fn sketch_symmetry_page(&mut self) -> Page {
        let p = Page::new("symmetry", "symmetry", &self.words.say("map-symmetry"));
        let Some(paper) = self.open_paper() else { return p };
        let (mirror, game) = (paper.mirror, paper.game);
        let kinds: Vec<(&'static str, Symmetry, usize)> =
            paper.mirrors().into_iter().filter_map(|w| Some((w, paper.symmetry(w)?))).map(|(w, i)| (w, i.symmetry, i.parts())).collect();
        let mut list = Vec::new();
        for (word, s, parts) in kinds {
            let key = word.replace('_', "-");
            let id = self.does(&format!("sketch-mirror:{word}"), Do::SketchMirror(word));
            let mut i = Item::new(id, &self.words.say(&format!("gen-symmetry-{key}")));
            i.pic = Some(self.small_picture(&format!("symmetry {game:?} {key}"), Small::Pattern(game, s)));
            if parts > 1 {
                i.note = self.words.fill("map-symmetry-parts", &[("n", &parts.to_string())]).into();
            }
            i.first = word == mirror;
            list.push(i);
        }
        let chosen = list.iter().position(|i| i.first);
        let mut p = p.with("main", Body::Items(Items { chosen, ..Items::new("symmetries", list) }));
        let (across, down) = self.sketch_times();
        let count = |now: u16| Value::Choice { names: (1..=(now + 4).max(8)).map(|n| n.to_string().into()).collect(), at: usize::from(now) - 1 };
        let mut lines = vec![self.head("enlarge-head")];
        lines.push(self.entry("tiles-across", Do::SketchSet("across"), count(across)));
        lines.push(self.entry("tiles-down", Do::SketchSet("down"), count(down)));
        if repeat::Repeat::can_mirror(game) {
            let on = self.recipe.as_ref().is_some_and(|r| r.repeat().mirrored);
            lines.push(self.entry("tiles-mirrored", Do::SketchSet("mirrored"), Value::Switch(on)));
        }
        p = p.with("rules", Body::Options(lines.into()));
        p
    }

    fn symmetry_page(&mut self) -> Page {
        if self.on_paper() {
            return self.sketch_symmetry_page();
        }
        let p = Page::new("symmetry", "symmetry", &self.words.say("map-symmetry"));
        let (grid, game, t) = (*self.ed.grid(), self.ed.doc().ground(), self.tiles);
        let mut list = Vec::new();
        // the others behind them, with the reason
        let mut without = Vec::new();
        for (s, can) in grid.symmetries() {
            // (chosen below, for any number of parts)
            if matches!(s, Symmetry::RepeatAcross | Symmetry::RepeatDown | Symmetry::RepeatBoth) || t.once && s == Symmetry::None {
                continue;
            }
            let key = symmetry_key(s);
            let name = self.words.say(&format!("map-symmetry-{key}"));
            match can {
                Ok(images) => {
                    let id = self.does(&format!("symmetry:{key}"), Do::Mirrored(s));
                    let mut i = Item::new(id, &name);
                    i.pic = Some(self.small_picture(&format!("symmetry {game:?} {key}"), Small::Pattern(game, s)));
                    if images.parts() > 1 {
                        i.note = self.words.fill("map-symmetry-parts", &[("n", &images.parts().to_string())]).into();
                    }
                    i.first = !t.once && s == self.symmetry;
                    list.push(i);
                }
                // no map of this game can have these
                Err(WhyNot::Slanted | WhyNot::NotSlanted | WhyNot::SixNeighbours | WhyNot::HasEdge) => {}
                Err(why) => {
                    let id = self.does(&format!("symmetry:{key}"), Do::NotHere(why));
                    let why = self.words.say(&format!("map-why-{}", why_key(why)));
                    let pic = Some(self.small_picture(&format!("symmetry {game:?} {key}"), Small::Pattern(game, s)));
                    without.push(Item { sign: Some(Sign::Lock), pic, help: why.into(), ..Item::new(id, &name) });
                }
            }
        }
        // so many parts as are chosen beside it
        let parts = Symmetry::Repeat { across: t.across, down: t.down };
        let times = format!("{} × {}", t.across, t.down);
        let fits = grid.symmetry(parts).is_ok();
        let several = t.across * t.down > 1;
        if several && fits {
            let id = self.does("symmetry:repeat", Do::Mirrored(parts));
            let mut i = Item::new(id, &self.words.fill("map-symmetry-repeat", &[("n", &times)]));
            i.pic = Some(self.small_picture(&format!("symmetry {game:?} {times}"), Small::Pattern(game, parts)));
            i.note = self.words.fill("map-symmetry-parts", &[("n", &(t.across * t.down).to_string())]).into();
            i.first = !t.once && self.symmetry == parts;
            list.push(i);
        }
        let chosen = list.iter().position(|i| i.first);
        list.append(&mut without);
        let p = p.with("main", Body::Items(Items { chosen, ..Items::new("symmetries", list) }));

        let mut lines = vec![self.entry("symmetry-how", Do::SymmetryHow, self.choice("symmetry-how", &["keep", "once"], usize::from(t.once)))];
        lines.push(self.head("tiles"));
        let count = |now: u16| {
            let names = (1..=(now + 4).max(8)).map(|n| n.to_string().into()).collect();
            Value::Choice { names, at: usize::from(now) - 1 }
        };
        lines.push(self.entry("tiles-across", Do::TilesAcross, count(t.across)));
        lines.push(self.entry("tiles-down", Do::TilesDown, count(t.down)));
        let named = |e: Entry, name: String| Entry { name: name.into(), ..e };
        let size = |(w, h): (u16, u16)| format!("{w} × {h}");
        if several && !fits {
            let near = whole::dividing_size(game, self.ed.doc().size(), t.across, t.down);
            let e = self.line_to_press("tiles-fit", Do::TilesFit);
            let name = near.map_or_else(|| self.words.say("map-tiles-never"), |s| self.words.fill("map-tiles-fit", &[("size", &size(s))]));
            lines.push(Entry { off: near.is_none(), ..named(e, name) });
        }
        lines.push(self.head("enlarge-head"));
        let mirrors = repeat::Repeat::can_mirror(game);
        if mirrors {
            lines.push(self.entry("tiles-mirrored", Do::TilesMirrored, Value::Switch(t.mirrored)));
        }
        let (w, h) = self.ed.doc().size();
        let large = w.checked_mul(t.across).zip(h.checked_mul(t.down)).filter(|(w, h)| *w <= MAX_SIDE && *h <= MAX_SIDE);
        let e = self.line_to_press("enlarge", Do::Enlarge);
        let room = large.map(|(w, h)| memory::check(game, u64::from(w) * u64::from(h), 0));
        let name = match (large, &room) {
            (_, Some(Err(wusel_map::Error::Memory { need, have }))) => {
                let (need, have) = (memory::gigabytes(*need), memory::gigabytes(*have));
                self.words.fill("map-enlarge-memory", &[("n", &times), ("need", &need), ("have", &have)])
            }
            (Some(s), _) => self.words.fill("map-enlarge", &[("n", &times), ("size", &size(s))]),
            (None, _) => self.words.say("map-enlarge-not"),
        };
        lines.push(Entry { off: !matches!(room, Some(Ok(()))) || !several, ..named(e, name) });
        p.with("rules", Body::Options(lines.into()))
    }

    fn tribe_page(&mut self, player: usize) -> Page {
        let p = Page::new("tribe", "choose", &self.words.say("map-tribe"));
        let game = self.ed.doc().ground();
        let now = self.ed.doc().info().players.get(player).map(|p| p.tribe.clone()).unwrap_or_default();
        let known = (0..12).map(|n| names::tribe(game, n)).filter(|t| !t.contains('#'));
        let all: Vec<String> = std::iter::once(String::new()).chain(known).collect();
        let chosen = all.iter().position(|t| *t == now);
        let mut list = Vec::new();
        for (n, t) in all.into_iter().enumerate() {
            let name = if t.is_empty() { self.words.say("map-tribe-any") } else { self.words.name(&t) };
            let id = self.does(&format!("tribe:{n}"), Do::TribeIs(player, t));
            list.push(Item::new(id, &name));
        }
        p.with("main", Body::Items(Items { chosen, ..Items::new("tribes", list) }))
    }

    fn ask_page(&mut self, a: Ask) -> Page {
        let key = match a {
            Ask::Leave | Ask::Open => "ask-leave",
            Ask::Export => "ask-export",
        };
        let mut text = self.words.say(&format!("map-{key}-text"));
        let mut acts = vec![self.item("stay", None, Do::Close)];
        match a {
            Ask::Leave => {
                if !self.ed.is_saved() {
                    acts.push(self.item("save-and-leave", None, Do::SaveAndLeave));
                }
                acts.push(self.item("leave-now", None, Do::LeaveNow));
            }
            Ask::Open => acts.push(self.item("leave-now", None, Do::OpenNow)),
            Ask::Export => {
                for l in self.study.losses.iter().take(8) {
                    text += &format!("\n• {}", self.loss(l));
                }
                acts.push(self.item("export-now", None, Do::ExportNow));
            }
        }
        acts[0].first = true;
        if a != Ask::Export && self.sketch_waits() {
            let more = self.words.say("map-ask-sketch");
            text = if self.ed.is_saved() { more } else { format!("{text}\n{more}") };
        }
        let title = self.words.say(&format!("map-{key}"));
        let p = Page::new("ask", "message", &title);
        p.with("story", Body::Story { title: title.into(), text: text.into(), pic: None }).with("act", items("answers", acts))
    }

    // ---- the page with everything else ----

    fn map_page(&mut self, tab: usize) -> Page {
        self.acts.insert(id("tabs"), Do::Tabs);
        let names = TABS.iter().map(|t| self.words.say(&format!("map-tab-{t}")).into()).collect();
        let tabs = Pick { id: id("tabs"), name: "".into(), names, at: tab, help: "".into(), tabs: true, key: None, notes: Vec::new(), heads: Vec::new() };
        let mut p = Page::new("map", "map", &self.title()).with("tabs", Body::Pick(tabs));
        let doc = self.ed.doc();
        let (w, h) = doc.size();
        p.note = format!("{w} × {h}").into();
        let p = match tab {
            PLAYERS => self.players_tab(p),
            CHECK => self.check_tab(p),
            FAIR => self.fair_tab(p),
            WHOLE => self.whole_tab(p),
            SCRIPT => self.script_tab(p),
            FILE => self.file_tab(p),
            _ => self.about_tab(p),
        };
        p.with("help", Body::Explain(2))
    }

    pub(crate) fn typed_line(&mut self, key: &str, d: Do, text: String, most: usize) -> Entry {
        let hint = self.words.say("map-type-here");
        // a field has one line
        let text = text.replace("\r\n", "\n").replace('\n', NEW_LINE);
        self.entry(key, d, Value::Text { text: text.into(), hint: hint.into(), most })
    }

    /// The language of the texts below.
    pub(crate) fn language_line(&mut self) -> Entry {
        let names = LANGUAGES.iter().map(|l| if *l == "*" { self.words.say("map-every-language") } else { self.words.say(&format!("map-language-{l}")) });
        let languages = Value::Choice { names: names.map(Rc::from).collect(), at: self.texts_in };
        self.entry("text-language", Do::TextLanguage, languages)
    }

    fn about_tab(&mut self, p: Page) -> Page {
        let info = self.ed.doc().info().clone();
        let language = text_language(self.texts_in);
        let texts = [TextKind::Description, TextKind::Tips].map(|k| text_of(self.ed.doc(), k, language));
        let [description, tips] = texts;
        let mode = [Mode::Conflict, Mode::Mission, Mode::Cooperation].iter().position(|m| *m == info.mode).unwrap_or(0);
        let goods = [StartGoods::Default, StartGoods::Few, StartGoods::Medium, StartGoods::Many].iter().position(|m| *m == info.start_goods).unwrap_or(0);
        let mut lines = vec![
            self.typed_line("title", Do::Title, info.title.clone(), 60),
            self.typed_line("author", Do::Author, info.author.clone(), 40),
            self.head("goals"),
        ];
        let v = self.choice("mode", &["conflict", "mission", "cooperation"], mode);
        lines.push(self.entry("mode", Do::Mode, v));
        let v = self.choice("goods", &["default", "few", "medium", "many"], goods);
        lines.push(self.entry("goods", Do::Goods, v));
        lines.push(self.head("texts"));
        lines.push(self.language_line());
        lines.push(self.typed_line("description", Do::Description, description, 900));
        lines.push(self.typed_line("tips", Do::Tips, tips, 900));
        p.with("main", Body::Options(lines.into()))
    }

    fn players_tab(&mut self, p: Page) -> Page {
        let doc = self.ed.doc();
        let game = doc.ground();
        let players = doc.info().players.clone();
        let setup = doc.info().setups.first().cloned().unwrap_or_default();
        let column = |w: &crate::Words, key: &str, wide: f32, least: f32, drop: u8| Column {
            title: if key.is_empty() { "".into() } else { w.say(&format!("map-{key}")).into() },
            w: Len::Fill(wide),
            least,
            align: 0.0,
            drop,
            above: false,
        };
        let mut columns = vec![column(&self.words, "", 0.3, 60.0, 0), column(&self.words, "column-start", 1.0, 170.0, 0)];
        let tribes = names::has_tribes(game);
        if tribes {
            columns.push(column(&self.words, "column-tribe", 1.0, 170.0, 0));
        }
        columns.push(column(&self.words, "column-team", 0.8, 130.0, 1));
        columns.push(column(&self.words, "column-who", 1.0, 170.0, 2));
        let first = game.first_team();
        let mut rows = Vec::new();
        for (n, player) in players.iter().enumerate() {
            let [r, g, b] = owner_color(n as u8 + 1);
            let (team, who) = setup.places.get(n).copied().unwrap_or((n as u8 + first, slot::OPEN));
            let name = self.player_name(n as u8 + 1);
            let press = |desk: &mut Desk, key: &str, name: String, d: Do| {
                let id = desk.does(&format!("{key}:{n}"), d);
                Cell::Press { id, name: name.into(), help: desk.words.say(&format!("map-column-{key}-help")).into() }
            };
            let start = self.words.say(if player.start.is_some() { "map-start-show" } else { "map-start-set" });
            let mut cells = vec![Cell::Place { number: n + 1, color: [r, g, b, 255] }, press(self, "start", start, Do::Start(n))];
            if tribes {
                let tribe = if player.tribe.is_empty() { self.words.say("map-tribe-any") } else { self.words.name(&player.tribe) };
                cells.push(press(self, "tribe", tribe, Do::Tribe(n)));
            }
            // (a number the game does not know is that of its first team)
            let team = if first == 0 && usize::from(team) > players.len().max(8) { 0 } else { team };
            let team = if team < first { self.words.say("map-team-none") } else { self.words.fill("map-team", &[("n", &(u32::from(team - first) + 1).to_string())]) };
            cells.push(press(self, "team", team, Do::Team(n)));
            let who = self.words.say(["map-who-open", "map-who-human", "map-who-computer"][usize::from(who).min(2)]);
            cells.push(press(self, "who", who, Do::Who(n)));
            rows.push(Person { id: id(&name), seat: None, who: Default::default(), cells, under: None });
        }
        let mut more = vec![Item { rank: Rank::Small, ..self.item("add-player", Some(Sign::Plus), Do::AddPlayer) }];
        if players.len() > 1 {
            more.push(Item { rank: Rank::Small, ..self.item("remove-player", Some(Sign::Cross), Do::RemovePlayer) });
        }
        p.with("people", Body::People(People { id: id("players"), columns, rows })).with("more", items("player acts", more))
    }

    pub(crate) fn fault(&self, p: &Problem) -> (String, String) {
        let key = fault_key(p.fault);
        let player = |n: u8| self.player_name(n + 1);
        let count = p.count.to_string();
        let mut with: Vec<(&str, String)> = vec![("n", count)];
        match p.fault {
            Fault::NoStart(a) | Fault::StartGround(a) | Fault::StartRoom(a) | Fault::ComputerAlone(a) => with.push(("a", player(a))),
            Fault::StartsClose(a, b) => with.extend([("a", player(a)), ("b", player(b))]),
            Fault::Missing(r) => with.push(("a", self.words.say(&format!("map-resource-{}", resource_key(r))))),
            _ => {}
        }
        let with: Vec<(&str, &str)> = with.iter().map(|w| (w.0, &*w.1)).collect();
        (self.words.fill(&format!("map-fault-{key}"), &with), self.words.fill(&format!("map-fault-{key}-help"), &with))
    }

    fn check_tab(&mut self, p: Page) -> Page {
        let known = self.study.state == self.ed.state();
        let problems = std::mem::take(&mut self.study.problems);
        let p = if problems.is_empty() || self.study.state == u64::MAX {
            let key = if known { "map-check-good" } else { "map-check-waits" };
            let (title, text) = (self.words.say(key), self.words.say(&format!("{key}-text")));
            // the same page as with problems, or everything on it would jump
            let one = Item { sign: known.then_some(Sign::Check), ..Item::new("nothing", &title) };
            p.with("list", items("problems", vec![one])).with("story", Body::Story { title: title.into(), text: text.into(), pic: None })
        } else {
            let at = self.problem.min(problems.len() - 1);
            let mut list = Vec::new();
            for (n, x) in problems.iter().enumerate() {
                let id = self.does(&format!("problem:{n}"), Do::Problem(n));
                let sign = if x.severity == Severity::Error { Sign::Cross } else { Sign::Star };
                list.push(Item { sign: Some(sign), ..Item::new(id, &self.fault(x).0) });
            }
            let x = &problems[at];
            let (title, help) = self.fault(x);
            let weight = self.words.say(if x.severity == Severity::Error { "map-check-error" } else { "map-check-warning" });
            let mut acts = Vec::new();
            if let Some(f) = x.fix {
                acts.push(Item { rank: Rank::Main, key: Some(Action::Extra), ..self.item("repair", Some(Sign::Check), Do::Fix(f)) });
            }
            if !x.places.is_empty() {
                let rank = if acts.is_empty() { Rank::Main } else { Rank::Small };
                acts.push(Item { rank, ..self.item("show-place", Some(Sign::Search), Do::Look(at)) });
            }
            let p = p.with("list", Body::Items(Items { chosen: Some(at), ..Items::new("problems", list) }));
            let mut p = p.with("story", Body::Story { title: title.into(), text: format!("{help}\n\n{weight}").into(), pic: None });
            if !acts.is_empty() {
                p = p.with("act", items("problem acts", acts));
            }
            if problems.iter().filter(|x| x.fix.is_some()).count() > 1 {
                let all = Item { rank: Rank::Small, ..self.item("repair-all", Some(Sign::Check), Do::FixAll) };
                p = p.with("more", items("problem more", vec![all]));
            }
            p
        };
        self.study.problems = problems;
        p
    }

    fn fair_tab(&mut self, p: Page) -> Page {
        let known = self.study.state == self.ed.state();
        let Some(f) = self.study.fair.as_ref().filter(|_| known) else {
            let key = if known { "map-fair-none" } else { "map-check-waits" };
            let (title, text) = (self.words.say(key), self.words.say(&format!("{key}-text")));
            return p.with("story", Body::Story { title: title.into(), text: text.into(), pic: None });
        };
        let number = |title: String, least: f32, drop: u8| Column { title: title.into(), w: Len::Fill(1.0), least, align: 1.0, drop, above: false };
        let mut columns = vec![Column { title: "".into(), w: Len::Fill(0.5), least: 60.0, align: 0.0, drop: 0, above: false }];
        columns.push(number(self.words.say("map-fair-score"), 100.0, 0));
        // gold and distance are what people argue about, stones are the least of it
        let drops = [1, 2, 6, 7, 4, 5, 3, 8];
        for (n, key) in GOODS.iter().enumerate() {
            columns.push(number(self.words.say(&format!("map-good-{key}")), 110.0, drops[n]));
        }
        debug_assert_eq!(Good::ALL.len(), GOODS.len());
        let rows = f.starts.iter().map(|s| {
            let [r, g, b] = owner_color(s.player as u8 + 1);
            let mut cells = vec![Cell::Place { number: s.player + 1, color: [r, g, b, 255] }, Cell::Number(format!("{} %", s.score).into())];
            cells.extend(s.goods.iter().map(|n| Cell::Number(n.to_string().into())));
            Person { id: id("fair").at(s.player), seat: None, who: Default::default(), cells, under: None }
        });
        let rows = rows.collect();
        let score = f.score;
        let key = if score >= 85 { "good" } else if score >= 60 { "middling" } else { "bad" };
        let title = self.words.fill("map-fair", &[("n", &score.to_string())]);
        let text = format!("{}\n\n{}", self.words.say(&format!("map-fair-{key}")), self.words.say("map-fair-text"));
        p.with("people", Body::People(People { id: id("fairness"), columns, rows })).with("story", Body::Story { title: title.into(), text: text.into(), pic: None })
    }

    fn whole_tab(&mut self, p: Page) -> Page {
        let (w, h) = self.new_size;
        let grid = *self.ed.grid();
        let step = if self.ed.doc().ground().has_triangles() { 4.0 } else { 16.0 };
        let game = self.ed.doc().ground();
        let longest = memory::longest_side(game);
        let size = |v: u16| Value::Slider { v: v.into(), from: MIN_SIDE.into(), to: longest.max(v).into(), step, unit: " ".into() };
        let mut lines = vec![self.head("size-of-map")];
        lines.push(self.entry("width", Do::Width, size(w)));
        lines.push(self.entry("height", Do::Height, size(h)));
        if w.max(h) > memory::usual_side(game) {
            let need = memory::of_match(game, u64::from(w) * u64::from(h), 0);
            let mut text = self.words.fill("map-land-memory", &[("need", &memory::gigabytes(need))]);
            if memory::here() > 0 {
                text = format!("{text} {}", self.words.fill("map-land-memory-here", &[("have", &memory::gigabytes(memory::here()))]));
            }
            lines[1..].iter_mut().for_each(|e| e.help = text.as_str().into());
        }
        let mut e = self.line_to_press("resize", Do::Resize);
        e.off = self.ed.doc().size() == (w, h);
        lines.push(e);
        lines.push(self.head("turning"));
        let possible = [Symmetry::HalfTurn, Symmetry::LeftRight, Symmetry::UpDown, Symmetry::Diagonal, Symmetry::AntiDiagonal, Symmetry::LeftRightUpDown, Symmetry::BothDiagonals];
        for s in possible {
            let Ok(images) = grid.symmetry(s) else { continue };
            // a single picture turns the map, several make it symmetric
            if images.parts() == 2 {
                lines.push(self.line_to_press(&format!("turned-{}", symmetry_key(s)), Do::Turned(s)));
            }
        }
        if grid.wraps {
            lines.push(self.line_to_press("centre", Do::Centre));
        }
        lines.push(self.head("make-symmetric"));
        for s in possible {
            if grid.symmetry(s).is_ok() {
                let key = symmetry_key(s);
                let id = self.does(&format!("symmetric:{key}"), Do::Symmetric(s));
                lines.push(Entry::new(id, &self.words.say(&format!("map-symmetry-{key}")), &self.words.say("map-make-symmetric-help"), Value::Press("".into())));
            }
        }
        p.with("main", Body::Options(lines.into()))
    }

    fn file_tab(&mut self, p: Page) -> Page {
        let game = self.ed.doc().ground();
        let mut lines = vec![self.line_to_press("save", Do::Save)];
        if keep::has_files(game) {
            lines.push(self.line_to_press("export", Do::Export));
        }
        lines.push(self.line_to_press("try", Do::Try));
        lines.push(self.line_to_press("open", Do::Open));
        if wusel_mapgen::settings::GAMES.contains(&game) {
            lines.push(self.line_to_press("random", Do::Random));
            lines.push(self.line_to_press("sketch", Do::Sketch));
        }
        lines.push(self.line_to_press("leave", Do::Leave));
        let key = if self.ed.is_saved() { "map-is-saved" } else { "map-is-not-saved" };
        let file = self.file.as_ref().map(|f| f.display().to_string()).unwrap_or_default();
        let p = p.with("main", Body::Options(lines.into()));
        p.with("story", Body::Story { title: self.words.say(key).into(), text: file.into(), pic: None })
    }

    fn loss(&self, l: &Loss) -> String {
        let key = match &l.what {
            Lost::Ground(_) => "ground",
            Lost::Size(..) => "size",
            Lost::Objects(_) => "objects",
            Lost::Things(..) => "things",
            Lost::Resource(_) => "resource",
            Lost::Players(_) => "players",
            Lost::Tribes => "tribes",
            Lost::PlayerNames => "names",
            Lost::Setups => "teams",
            Lost::Title | Lost::Author | Lost::Texts | Lost::Letters | Lost::Length => "texts",
            Lost::Settings => "settings",
            Lost::Script | Lost::Places => "script",
            Lost::Layer(_) => "layer",
            Lost::Heights(_) => "heights",
        };
        self.words.fill(&format!("map-lost-{key}"), &[("n", &l.count.to_string())])
    }

    fn random_page(&mut self, group: usize) -> Page {
        use wusel_mapgen::settings::{Group, Kind, OF_A_MATCH, Value as V, about, matters};
        let p = Page::new("random", "generator", &self.words.say("map-random"));
        let Some(r) = self.recipe.clone() else { return p };
        let table = about(r.game());
        let groups: Vec<Group> = Group::ALL.into_iter().filter(|g| table.iter().any(|s| s.group == *g)).collect();
        self.acts.insert(id("groups"), Do::Group);
        let names = groups.iter().map(|g| self.words.say(&format!("map-group-{}", format!("{g:?}").to_lowercase())).into()).collect();
        let tabs = Pick { id: id("groups"), name: "".into(), names, at: group, help: "".into(), tabs: true, key: None, notes: Vec::new(), heads: Vec::new() };
        let mut lines = Vec::new();
        if group == 0 {
            lines.push(self.typed_line("seed", Do::Seed, r.seed.clone(), 60));
        }
        // a world of Settlers I that the game itself would make has only a size
        for s in table.iter().filter(|s| Some(&s.group) == groups.get(group) && matters(s.id, r.is_world())) {
            let key = format!("gen-{}", s.id.replace('_', "-"));
            let value = match (&s.kind, r.get(s.id).unwrap_or(&s.default)) {
                (Kind::Switch, V::Switch(on)) => Value::Switch(*on),
                (Kind::Amount { min, max, step, .. }, V::Number(n)) => {
                    Value::Slider { v: *n as f32, from: *min as f32, to: *max as f32, step: *step as f32, unit: " ".into() }
                }
                (Kind::Choice { options, .. }, V::Word(w)) => {
                    // (here a map is made, and no match)
                    let options = || options.iter().filter(|o| !OF_A_MATCH.contains(&o.0));
                    Value::Choice {
                        names: options().map(|o| self.words.say(&format!("{key}-{}", o.0.replace('_', "-"))).into()).collect(),
                        at: options().position(|o| o.0 == w).unwrap_or(0),
                    }
                }
                _ => continue,
            };
            let id = self.does(&format!("dial:{}", s.id), Do::Dial(s.id));
            lines.push(Entry::new(id, &self.words.say(&key), &self.words.say(&format!("{key}-help")), value));
        }
        let title = if self.made.why.is_empty() { r.name() } else { self.words.say("map-random-failed") };
        let text = if self.made.waits { self.words.say("map-random-waits") } else { self.made.why.clone() };
        let presets = wusel_mapgen::presets::presets();
        self.acts.insert(id("presets"), Do::Preset(""));
        let names = presets.iter().map(|p| self.words.say(&format!("gen-preset-{}", p.id.replace('_', "-"))).into()).collect();
        let preset = Pick { id: id("presets"), name: self.words.say("map-preset").into(), names, at: self.preset, help: self.words.say("map-preset-help").into(), tabs: false, key: None, notes: Vec::new(), heads: Vec::new() };
        let mut acts = vec![Item { rank: Rank::Small, ..self.item("surprise", Some(Sign::Dice), Do::Surprise) }];
        if self.on_paper() {
            // the sheet is below, and has its own way to the map
            acts.push(Item { rank: Rank::Small, ..self.item("to-sketch", Some(Sign::Brush), Do::Close) });
        } else {
            let take = Item { rank: Rank::Main, key: Some(Action::Extra), ..self.item("take-map", Some(Sign::Check), Do::TakeMap) };
            acts.insert(0, take);
            acts.push(Item { rank: Rank::Small, ..self.item("sketch", Some(Sign::Brush), Do::Sketch) });
        }
        p.with("main", Body::Options(lines.into()))
            .with("tabs", Body::Pick(tabs))
            .with("story", Body::Story { title: title.into(), text: text.into(), pic: self.made.picture })
            .with("act", items("random acts", acts))
            .with("preset", Body::Pick(preset))
    }

    // ---- the sheet for a sketch ----

    /// The colours, what is left to chance last.
    pub(crate) fn paints(&self) -> Vec<Paint> {
        Paint::ALL.into_iter().filter(|p| *p != Paint::Chance).chain([Paint::Chance]).collect()
    }

    fn paint_item(&mut self, paint: Paint) -> Item {
        let key = format!("paint-{}", paint.key());
        let pic = self.small_picture(&key, Small::Patch(paint.color()));
        let i = self.item(&key, None, Do::Paint(paint));
        Item { pic: Some(pic), help: format!("{}. {}", i.name, i.help).into(), ..i }
    }

    /// What is wrong with the sheet, in words.
    pub(crate) fn trouble(&self, w: Wrong) -> String {
        let (key, with) = w.text();
        let with: Vec<(&str, String)> = with.into_iter().map(|(name, n)| (name, n.to_string())).collect();
        self.words.fill(key, &with.iter().map(|(name, n)| (*name, n.as_str())).collect::<Vec<_>>())
    }

    /// For how many players a map of the sketch can be: the least and the most.
    pub(crate) fn sketch_players(&self) -> (usize, usize) {
        use wusel_mapgen::settings::{Kind, about};
        let s = self.recipe.as_ref().and_then(|r| about(r.game()).into_iter().find(|s| s.id == "players"));
        match s.map(|s| s.kind) {
            Some(Kind::Amount { min, max, .. }) => (min.max(1) as usize, max.max(1) as usize),
            _ => (1, 1),
        }
    }

    /// The sheet with its pens: over it the same bars as over the land.
    fn paper_page(&mut self) -> Page {
        let small = self.small();
        let Some(paper) = self.open_paper() else { return Page::new("land", "land", "") };
        let (pen, paint, wide, player, players) = (paper.pen, paper.paint, paper.wide, paper.player, paper.players);
        let (mirror, close) = (paper.mirror, paper.sketch.close);
        let (undo, redo, blank) = (paper.can_undo(), paper.can_redo(), paper.sketch.is_blank());
        let stands: Vec<bool> = (0..players).map(|n| paper.sketch.start(n).is_some()).collect();
        let placed = paper.placed();
        // what cannot work comes first, and there is room for two things
        let mut wrong: Vec<Wrong> = paper.troubles.iter().map(|t| t.what).collect();
        wrong.sort_by_key(|w| !w.is_fatal());
        let is_fatal = wrong.first().is_some_and(|w| w.is_fatal());
        let texts: Vec<String> = wrong.iter().take(if is_fatal || small { 1 } else { 2 }).map(|w| self.trouble(*w)).collect();
        let wrong = (!texts.is_empty()).then(|| (is_fatal, texts.join(" ")));
        let (least, most) = self.sketch_players();
        let of = self.words.fill("map-sketch-placed", &[("n", &placed.to_string()), ("all", &players.to_string())]);

        let amount = |n: usize| Value::Slider { v: n as f32, from: least as f32, to: most as f32, step: 1.0, unit: " ".into() };

        let mut p = Page::new("land", "land", &self.words.say("map-sketch"));
        let mut pens = Vec::new();
        for (n, k) in Pen::ALL.iter().enumerate() {
            let mut i = self.sign(&format!("pen-{}", k.key()), k.sign(), Do::Pen(*k));
            if !small {
                i.help = format!("{} [{}]", i.help, n + 1).into();
            }
            pens.push(i);
        }
        let chosen = Some(pen as usize);
        let first = |i: Item| Item { rank: Rank::Main, first: true, ..i };
        let settings = self.wheel.is_none() && (!small && self.panel || self.drawer == Some(Drawer::Settings));
        if small {
            let mut now = self.sign("tools", pen.sign(), Do::Drawer(Drawer::Tools));
            now.first = true;
            let set = self.sign("settings", Sign::Gear, Do::Drawer(Drawer::Settings));
            let rubber = self.sign("eraser", Sign::Rubber, Do::Eraser);
            let chosen = match self.drawer {
                _ if self.erasing => Some(2),
                Some(Drawer::Tools) => Some(0),
                Some(Drawer::Settings) => Some(1),
                None => None,
            };
            p = p.with("tools", Body::Items(Items { chosen, ..Items::new("bar", vec![now, set, rubber]) }));
        } else {
            p = p.with("tools", Body::Items(Items { chosen, ..Items::new("bar", pens.clone()) }));
        }
        let drawer = small && self.drawer == Some(Drawer::Tools);
        if drawer {
            for (i, k) in pens.iter_mut().zip(Pen::ALL) {
                i.help = self.words.say(&format!("map-pen-{}-help", k.key())).into();
            }
            p = p.with("drawer", Body::Items(Items { chosen, ..Items::new("drawer", pens) }));
        }
        // the colours belong to the pens: on a small screen both are behind the first button
        if drawer || settings && !small {
            let mut all = Vec::new();
            if pen == Pen::Start {
                for (n, stands) in stands.iter().enumerate() {
                    let pic = self.small_picture(&format!("flag {n} {stands}"), Small::Flag(n, *stands));
                    let id = self.does(&format!("kind:{n}"), Do::SketchPlayer(n));
                    all.push(Item { pic: Some(pic), first: n == player, ..Item::new(id, &self.player_name(n as u8 + 1)) });
                }
                all.push(Item { locked: players >= most, ..self.sign("sketch-more", Sign::Plus, Do::SketchMore) });
                all.push(Item { locked: !stands[player], ..self.sign("sketch-take", Sign::Delete, Do::SketchTake) });
            } else {
                for k in self.paints() {
                    let mut i = self.paint_item(k);
                    i.first = k == paint;
                    all.push(i);
                }
            }
            let chosen = all.iter().position(|i| i.first);
            for i in &mut all {
                i.first = false;
            }
            p = p.with("kind", Body::Items(Items { chosen, ..Items::new("kinds", all) }));
            p.note = match pen {
                Pen::Start => self.words.fill("map-sketch-now-player", &[("n", &(player + 1).to_string())]),
                _ => self.words.say(&format!("map-paint-{}", paint.key())),
            }
            .into();
        }
        if settings {
            let mut lines = Vec::new();
            if !small && matches!(pen, Pen::Brush | Pen::Line) {
                let v = Value::Slider { v: wide as f32, from: 1.0, to: WIDEST as f32, step: 1.0, unit: " ".into() };
                lines.push(self.entry("size", Do::SketchSet("wide"), v));
            }
            if pen != Pen::Start {
                // (the pens are signs without names: nobody would look for it there)
                let e = self.entry("pen-start", Do::Pen(Pen::Start), Value::Press(format!("{placed} / {players}").into()));
                self.acts.insert(e.id.at(1), Do::Pen(Pen::Start));
                lines.push(Entry { id: e.id.at(1), ..e });
            }
            let at = Close::ALL.iter().position(|c| *c == close).unwrap_or(1);
            let v = self.choice("sketch-close", &Close::ALL.map(|c| c.key()), at);
            lines.push(self.entry("sketch-close", Do::SketchSet("close"), v));
            // (all kinds with their pictures are on a page of their own)
            let (word, times) = (self.words.say(&format!("gen-symmetry-{}", mirror.replace('_', "-"))), self.sketch_times());
            let now = if times == (1, 1) { word } else { format!("{word} · {} × {}", times.0, times.1) };
            lines.push(self.entry("sketch-mirror", Do::Symmetry, Value::Press(now.into())));
            lines.push(self.entry("sketch-players", Do::SketchSet("players"), amount(players)));
            p = p.with("set", Body::Options(lines.into()));
            let mut acts = vec![Item { locked: blank, ..self.item("sketch-make", Some(Sign::Check), Do::Four) }];
            acts.push(self.item("sketch-dials", Some(Sign::Gear), Do::Random));
            acts.push(Item { locked: blank, ..self.item("sketch-clear", Some(Sign::Delete), Do::SketchClear) });
            acts.push(Item { locked: blank, ..self.item("sketch-code", Some(Sign::Globe), Do::SketchCode) });
            if self.gives_recipe {
                acts.push(self.item("sketch-done", Some(Sign::Left), Do::SketchDone));
            } else {
                acts.push(self.item("sketch-close-sheet", Some(Sign::Layers), Do::SketchClose));
            }
            p = p.with("act", items("acts", acts));
        }

        let mut quick = Vec::new();
        for (key, sign, d, on) in [("undo", Sign::Undo, Do::Undo, undo), ("redo", Sign::Redo, Do::Redo, redo)] {
            quick.push(Item { locked: !on, ..self.sign(key, sign, d) });
        }
        if !small && self.uses_fingers() {
            quick.push(self.sign("eraser", Sign::Rubber, Do::Eraser));
        }
        let make = self.sign("sketch-make", Sign::Check, Do::Four);
        quick.push(Item { id: make.id.at(1), locked: blank, ..first(make) });
        self.acts.insert(id("sketch-make").at(1), Do::Four);
        quick.push(self.sign("menu", Sign::Menu, Do::Menu));
        p = p.with("quick", Body::Items(Items::new("quick", quick)));

        if let (Some(pic), false) = (self.made.picture, small || blank) {
            let (w, h) = self.made.size;
            let k = (300.0f32).min(230.0 * w / h.max(1.0));
            let mut i = self.item("sketch-picture", None, Do::Four);
            i.help = format!("{}. {}", i.name, i.help).into();
            (i.pic, i.place, i.name) = (Some(pic), Some((k, k * h / w.max(1.0))), "".into());
            p = p.with("mini", items("minis", vec![i]));
        }
        if small && self.drawer.is_none() && self.wheel.is_none() && matches!(pen, Pen::Brush | Pen::Line) {
            let v = Value::Slider { v: wide as f32, from: 1.0, to: WIDEST as f32, step: 1.0, unit: "".into() };
            let e = self.entry("size", Do::SketchSet("wide"), v);
            p = p.with("size", Body::Options(vec![e].into()));
        }
        if small && self.drawer.is_none() && self.wheel.is_none() && pen == Pen::Start {
            // one after the other: a finger does not hit one of two hundred on a slider
            let names = (least..=(players + 4).max(8).min(most)).map(|n| n.to_string().into()).collect();
            let e = self.entry("sketch-players", Do::SketchSet("player-list"), Value::Choice { names, at: players.max(least) - least });
            p = p.with("size", Body::Options(vec![e].into()));
        }
        let say = match wrong {
            _ if self.wheel.is_some() || small && self.drawer.is_some() => None,
            Some((is_fatal, text)) => Some((if is_fatal { self.words.say("map-sketch-wrong") } else { String::new() }, text)),
            None if pen == Pen::Start => {
                let key = if placed < players { "map-sketch-now-set" } else { "map-sketch-all-set" };
                let mut text = self.words.fill(key, &[("n", &(player + 1).to_string())]);
                // (a controller has its hints below)
                if placed > 0 && !self.uses_pad() {
                    text = format!("{text} {}", self.words.say(if self.uses_fingers() { "map-sketch-rub" } else if self.uses_mouse() { "map-sketch-ctrl" } else { "map-sketch-right" }));
                }
                Some((of, text))
            }
            None if blank => {
                let how = self.words.say("map-sketch-how");
                Some((String::new(), if small { how } else { format!("{how} {}", self.words.say("map-sketch-how-rest")) }))
            }
            None if !self.made.why.is_empty() => Some((self.words.say("map-random-failed"), self.made.why.clone())),
            None if self.made.waits && !small => Some((String::new(), self.words.say("map-random-waits"))),
            None => None,
        };
        if let Some((title, text)) = say {
            p = p.with("say", Body::Story { title: title.into(), text: text.into(), pic: None });
        }
        if let Some((w, r)) = &self.wheel {
            let chosen = r.chosen().map(|c| c.1);
            let w = *w;
            p = p.with("wheel", self.wheel_items(w, chosen));
        } else if self.uses_mouse() && self.sheets.is_empty() {
            for (a, key) in [(Action::Paint, "paint"), (Action::Erase, "erase"), (Action::DragMap, "do-map")] {
                p = p.hint(a, &self.words.say(&format!("map-{key}")));
            }
        } else if self.uses_pad() && self.sheets.is_empty() {
            for (a, key) in [(Action::Paint, "paint"), (Action::Erase, "erase"), (Action::Pick, "pick"), (Action::ToolWheel, "tools"), (Action::TerrainWheel, "paints"), (Action::GameMenu, "menu")] {
                p = p.hint(a, &self.words.say(&format!("map-{key}")));
            }
        }
        p
    }

    /// The same sketch with four seeds.
    fn four_page(&mut self) -> Page {
        let p = Page::new("four", "pictures", &self.words.say("map-four"));
        let mut list = Vec::new();
        for n in 0..self.four.len() {
            let id = self.does(&format!("four:{n}"), Do::ChooseFour(n));
            let (seed, m) = &self.four[n];
            let note = if m.waits { self.words.say("map-random-waits") } else { m.why.clone() };
            // without a picture the card would be as high as its name
            let pic = m.picture.or(self.made.picture.filter(|_| m.waits));
            list.push(Item { pic, note: note.into(), locked: !m.waits && m.picture.is_none(), ..Item::new(id, seed) });
        }
        let ready = self.four.get(self.chosen).is_some_and(|f| f.1.picture.is_some());
        let chosen = Some(self.chosen).filter(|n| *n < list.len());
        let mut acts = Vec::new();
        let main = |i: Item| Item { rank: Rank::Main, locked: !ready, key: Some(Action::Extra), ..i };
        if self.gives_recipe {
            acts.push(main(self.item("sketch-use", Some(Sign::Check), Do::TakeFour(self.chosen))));
        } else {
            acts.push(main(self.item("take-map", Some(Sign::Check), Do::TakeFour(self.chosen))));
            acts.push(Item { rank: Rank::Small, locked: !ready, ..self.item("sketch-play", Some(Sign::Play), Do::PlayFour) });
        }
        acts.push(Item { rank: Rank::Small, ..self.item("four-more", Some(Sign::Dice), Do::FourMore) });
        acts.push(Item { rank: Rank::Small, ..self.item("to-sketch", Some(Sign::Brush), Do::Close) });
        let text = self.words.say("map-four-help");
        // the chosen one larger
        let large = self.four.get(self.chosen).and_then(|f| f.1.picture);
        p.with("main", Body::Items(Items { chosen, ..Items::new("four maps", list) }))
            .with("story", Body::Story { title: "".into(), text: text.into(), pic: large })
            .with("act", items("four acts", acts))
    }
}

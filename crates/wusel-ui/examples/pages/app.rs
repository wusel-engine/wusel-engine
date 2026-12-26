//! A small application behind the pages: what is chosen, and what an event
//! changes. It knows nothing about skins.

use super::words::Words;
use std::{collections::HashMap, rc::Rc};
use wusel_input::{
    action::Action,
    device::PadButton,
    icon::Icon,
    key::Key,
    kind::PadKind,
};
use wusel_ui::{
    node::{self, Column, Id, Kind, Len, Sign, Stop, button, id},
    page::*,
    screen::Room,
    skin::{dialog, item_lines},
    theme::{Plate, SEATS},
    ui::{Event, Place, Ui, What},
};

pub const KINDS: [&str; 5] = ["start", "campaigns", "people", "options", "maps"];

/// Twenty campaigns: key, and missions done and there.
pub const CAMPAIGNS: [(&str, usize, usize); 20] = [
    ("s1-missions", 12, 30),
    ("s1-training", 6, 6),
    ("s2-roman", 3, 10),
    ("s2-world", 0, 9),
    ("s3-tutorial", 1, 3),
    ("s3-roman", 8, 8),
    ("s3-egyptian", 2, 8),
    ("s3-asian", 0, 8),
    ("s3-amazon", 0, 9),
    ("s3-gods", 0, 6),
    ("s4-tutorial", 6, 6),
    ("s4-roman", 3, 3),
    ("s4-viking", 7, 12),
    ("s4-maya", 0, 3),
    ("s4-dark", 5, 12),
    ("s4-trojan", 0, 12),
    ("s4-md_conflict", 0, 5),
    ("s4-md2_roman", 1, 4),
    ("s4-xmd3_viking", 0, 6),
    ("s4-md_bonus", 0, 1),
];

const NAMES: [&str; 12] =
    ["Alba", "Bruno", "Chiara", "Dimitri", "Élodie", "Finn", "Greta", "Haruto", "Иван", "Jasper", "Kata Szabó", "小明"];

const CATEGORIES: [(&str, &str); 6] = [
    ("optcat-general", "language fullscreen fx-volume music-volume controller auto-updates show-changelog crash-reports"),
    ("optcat-display", "resizable-window fullscreen-key hd-graphics hd-ground"),
    ("optcat-interface", "touch-buttons replays repeat-build map-search big-selection game-speed"),
    ("optcat-gameplay", "transport-order settler-limit"),
    ("optcat-multiplayer", "split-screen shared-tribes coop-campaign"),
    ("optcat-advanced", "frame-log hd-memory threads debug-build-key"),
];

const KEYS: [(&str, Key, PadButton); 14] = [
    ("k-build", Key::KeyB, PadButton::West),
    ("k-stats", Key::KeyT, PadButton::North),
    ("k-map", Key::KeyM, PadButton::View),
    ("k-pause", Key::KeyP, PadButton::Menu),
    ("k-home", Key::KeyH, PadButton::LeftStick),
    ("k-soldiers", Key::KeyQ, PadButton::RightStick),
    ("k-save", Key::F5, PadButton::LeftBumper),
    ("k-load", Key::F9, PadButton::RightBumper),
    ("k-closer", Key::PageUp, PadButton::RightTrigger),
    ("k-farther", Key::PageDown, PadButton::LeftTrigger),
    ("k-faster", Key::Period, PadButton::Right),
    ("k-slower", Key::Comma, PadButton::Left),
    ("k-chat", Key::Enter, PadButton::Up),
    ("k-photo", Key::F12, PadButton::Down),
];

pub struct App {
    pub words: Words,
    pub game: usize,
    pub tab: usize,
    pub preset: usize,
    /// The name of the preset opens something.
    pub opens: bool,
    pub search: String,
    pub values: HashMap<Id, f32>,
    pub waiting: Option<Id>,
    /// The campaign somebody looks at.
    pub story: Id,
    pub stop: usize,
    pub tribes: [usize; 20],
    /// What would have happened in a real program.
    pub log: Vec<String>,
}

const SEARCH: Id = id("search");
const PRESET: Id = id("preset");
const TABS: Id = id("tabs");
const GAME: Id = id("game");

impl App {
    pub fn new(language: &str) -> App {
        App {
            words: Words::load(language),
            game: 0,
            tab: 0,
            preset: 2,
            opens: false,
            search: String::new(),
            values: HashMap::new(),
            waiting: None,
            story: id("s4-viking"),
            stop: 0,
            tribes: std::array::from_fn(|i| i % 5),
            log: Vec::new(),
        }
    }

    pub fn page(&self, kind: &str) -> Page {
        match kind {
            "campaigns" => self.campaigns(),
            "people" => self.people(),
            "options" => self.options(),
            "maps" => self.maps(),
            _ => self.start(),
        }
    }

    fn start(&self) -> Page {
        let w = &self.words;
        let item = |key: &str, sign: Sign, place: (f32, f32), rank: Rank| Item {
            help: w.get(&format!("{key}-help")).into(),
            sign: Some(sign),
            place: Some(place),
            rank,
            ..Item::new(key, w.get(key))
        };
        let items = vec![
            Item {
                note: w.get("go-on-note").into(),
                help: w.get("go-on-note").into(),
                first: true,
                ..item("go-on", Sign::Right, (0.2, 0.3), Rank::Main)
            },
            item("campaigns", Sign::Flag, (0.52, 0.2), Rank::Main),
            item("free", Sign::Globe, (0.76, 0.42), Rank::Main),
            item("ranked", Sign::Star, (0.2, 0.62), Rank::Main),
            item("editor", Sign::Plus, (0.5, 0.56), Rank::Small),
            Item { help: "".into(), ..item("options", Sign::Gear, (0.78, 0.8), Rank::Small) },
            Item { help: "".into(), ..item("quit", Sign::Cross, (0.46, 0.86), Rank::Small) },
        ];
        Page::new("start", "start", "Wusel Engine")
            .with("main", Body::Items(Items::new("start items", items)))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, w.get("choose"))
            .hint(Action::Details, w.get("details"))
    }

    fn campaigns(&self) -> Page {
        let w = &self.words;
        let shown = |k: &str| self.game == 0 || k[1..2] == self.game.to_string();
        let items: Vec<Item> = CAMPAIGNS
            .iter()
            .filter(|c| shown(c.0))
            .map(|(k, done, all)| Item {
                badge: ["I", "II", "III", "IV"][k.as_bytes()[1] as usize - 49].into(),
                note: w.with("missions", &[("done", &done.to_string()), ("all", &all.to_string())]).into(),
                progress: Some(*done as f32 / *all as f32),
                pic: Some(id(k)),
                first: *k == "s4-viking",
                locked: *k == "s4-md_bonus",
                ..Item::new(*k, w.get(&format!("catalog-{k}")))
            })
            .collect();
        let names = vec![w.get("all").into(), "I".into(), "II".into(), "III".into(), "IV".into()];
        let game = Pick { id: GAME, name: "".into(), names, at: self.game, help: "".into(), tabs: true, key: None, notes: Vec::new() };
        let story = CAMPAIGNS.iter().find(|c| id(c.0) == self.story).map_or("s4-viking", |c| c.0);
        Page::new("campaigns", "campaigns", w.get("campaigns"))
            .back(w.get("menu-back"))
            .with("game", Body::Pick(game))
            .with("main", Body::Items(Items::new("campaign list", items)))
            .with(
                "story",
                Body::Story { title: w.get(&format!("catalog-{story}")).into(), text: w.get("story").into(), pic: Some(self.story) },
            )
            .first("s4-viking")
            .hint(Action::Confirm, w.get("choose"))
    }

    fn people(&self) -> Page {
        let w = &self.words;
        let column = |t: &str, w: Len, least: f32, drop: u8| Column { title: t.into(), w, least, align: if matches!(w, Len::Units(_)) { 0.5 } else { 0.0 }, drop, above: false };
        let columns = vec![
            column("", Len::Units(56.0), 56.0, 0),
            column(w.get("player"), Len::Fill(3.0), 210.0, 0),
            column(w.get("device"), Len::Units(70.0), 70.0, 3),
            column(w.get("tribe"), Len::Fill(2.0), 210.0, 0),
            column(w.get("team"), Len::Fill(1.0), 130.0, 2),
            column(w.get("ready"), Len::Units(110.0), 110.0, 1),
        ];
        let tribes = ["romans", "vikings", "mayans", "dark", "trojans"];
        let rows = (0..20).map(|n| {
            let place = Cell::Place { number: n + 1, color: if n < 12 { SEATS[n] } else { [0x6c, 0x6c, 0x70, 255] } };
            let (name, device) = match n {
                0..12 => (Cell::Name(NAMES[n].into()), Cell::Sign([Sign::Pad, Sign::Mouse, Sign::Keyboard, Sign::Touch][[0, 1, 0, 0, 2, 0, 0, 3][n % 8]])),
                12..15 => (Cell::Name(w.get("computer").into()), Cell::Sign(Sign::Computer)),
                _ => (Cell::Note(w.get("open").into()), Cell::Empty),
            };
            let taken = n < 15;
            let tribe = Cell::Press {
                id: id("tribe").at(n),
                name: w.get(&format!("tribe-{}", tribes[self.tribes[n]])).into(),
                help: "".into(),
            };
            let team = (n % 4 + 1).to_string();
            let team = Cell::Press {
                id: id("team").at(n),
                name: w.with("lobby-team", &[("team", &team)]).into(),
                help: "".into(),
            };
            let ready = if n % 3 != 1 { Cell::Sign(Sign::Check) } else { Cell::Note("–".into()) };
            let cells = if taken { vec![place, name, device, tribe, team, ready] } else { vec![place, name, device, Cell::Empty, Cell::Empty, Cell::Empty] };
            Person { id: id("place").at(n), seat: (n < 12).then_some(n), who: Who::Here, cells, under: None }
        });
        let start = Item { sign: Some(Sign::Flag), hold: 0.8, help: w.get("hold-help").into(), rank: Rank::Main, key: Some(Action::Extra), ..Item::new("begin", w.get("start")) };
        Page::new("people", "people", w.get("free"))
            .note("Eldermoor")
            .back(w.get("menu-back"))
            .with("people", Body::People(People { id: id("people table"), columns, rows: rows.collect() }))
            .with("begin", Body::Items(Items::new("begin items", vec![start])))
            .with("help", Body::Explain(1))
            .hint(Action::Confirm, w.get("choose"))
    }

    /// What the other pages do not have: a long sorted list, places on a
    /// picture, a carousel.
    fn maps(&self) -> Page {
        let w = &self.words;
        let mut names: Vec<String> = CAMPAIGNS.iter().map(|c| w.get(&format!("catalog-{}", c.0)).to_string()).collect();
        names.sort();
        let names: Vec<String> = names.iter().flat_map(|n| (1..=150).map(move |i| format!("{n} {i}"))).collect();
        let list = names.iter().enumerate().map(|(i, n)| Item { note: format!("{}", 2 + i % 19).into(), ..Item::new(id("map").at(i), n) });
        let list = Items { sorted: true, ..Items::new("map list", list.collect()) };
        // three start places, and everybody at one of them
        let flags = (0..12).map(|n| ([(0.2, 0.35), (0.55, 0.3), (0.75, 0.75)][n % 3], node::press(id("flag").at(n), node::disc(SEATS[n], n + 1)).begins(Some(n))));
        let flags: Vec<_> = flags.collect();
        let stops: Vec<Stop> = CAMPAIGNS
            .iter()
            .map(|c| Stop { pic: Some(id(c.0)), title: w.get(&format!("catalog-{}", c.0)).into(), note: format!("{} / {}", c.1, c.2).into() })
            .collect();
        let at = self.stop;
        let body = move |room: &Room| {
            let mut places = node::places("start places", flags.clone());
            if let Kind::Places(p) = &mut places.kind {
                (p.pic, p.spread) = (Some(id("s4-roman")), true);
            }
            let low = room.h < 900.0;
            let stops = node::carousel("stops", stops.clone(), at).height(Len::Units(if low { 250.0 } else { 320.0 }));
            let right = vec![places.fill(), node::progress(0.4).wide(), stops];
            let list = item_lines(&list, 0.0);
            if room.w < 1000.0 {
                return list;
            }
            node::row(vec![list.width(Len::Fill(1.0)).tall(), node::column(right).width(Len::Fill(1.4)).tall()]).gap(30.0).fill()
        };
        Page::new("maps", "maps", w.get("menu-choose-map")).back(w.get("menu-back")).with("main", Body::Own(Rc::new(body)))
    }

    fn entries(&self, names: &str) -> Vec<Entry> {
        let w = &self.words;
        let one = |n: &str| {
            let key = format!("opt-{n}");
            let me = id(&key);
            let v = self.values.get(&me).copied();
            let choices: Vec<Rc<str>> = match n {
                "language" => ["Deutsch", "English", "Español", "Français", "Русский", "简体中文"].map(Rc::from).to_vec(),
                "game-speed" => ["1×", "2×", "4×", "8×"].map(Rc::from).to_vec(),
                _ => w.keys(&format!("{key}-")).iter().filter(|k| !["-desc", "-more", "-help", "-words"].iter().any(|end| k.ends_with(end))).map(|k| w.get(k).into()).collect(),
            };
            let at = v.unwrap_or(0.0) as usize;
            let value = match n {
                "fx-volume" | "music-volume" => Value::Slider { v: v.unwrap_or(70.0), from: 0.0, to: 100.0, step: 5.0, unit: " %".into() },
                _ if choices.len() > 1 => Value::Choice { at: at.min(choices.len() - 1), names: choices },
                _ => Value::Switch(v.unwrap_or(if n.len() % 3 > 0 { 1.0 } else { 0.0 }) > 0.5),
            };
            let changed = v.is_some() || n == "hd-graphics";
            let off = n == "debug-build-key";
            Entry { changed, off, ..Entry::new(me, w.get(&key), w.get(&format!("{key}-desc")), value) }
        };
        names.split(' ').filter(|n| w.has(&format!("opt-{n}"))).map(one).collect()
    }

    fn bound(&self) -> Vec<Entry> {
        let w = &self.words;
        let one = |(k, key, button): (&str, Key, PadButton)| {
            let me = id(k);
            let letter = key.us_char().map_or(format!("{key:?}"), |c| c.to_uppercase().to_string());
            let chords = vec![vec![Icon::Key(key, letter)], vec![Icon::Pad(button)]];
            let waiting = (self.waiting == Some(me)).then(|| w.get("press-key").into());
            Entry::new(me, w.get(k), w.get("k-help"), Value::Keys { chords, pad: PadKind::Xbox, waiting })
        };
        let mut all: Vec<Entry> = KEYS.into_iter().map(one).collect();
        all.push(Entry::new("reset", w.get("reset"), "", Value::Press("".into())));
        all
    }

    fn options(&self) -> Page {
        let w = &self.words;
        let mut entries = Vec::new();
        if self.search.is_empty() {
            entries = if self.tab < CATEGORIES.len() { self.entries(CATEGORIES[self.tab].1) } else { self.bound() };
        } else {
            let find = self.search.to_lowercase();
            for (name, options) in CATEGORIES {
                let hits: Vec<Entry> = self.entries(options).into_iter().filter(|e| e.name.to_lowercase().contains(&find)).collect();
                if !hits.is_empty() {
                    entries.push(Entry::new(name, w.get(name), "", Value::Head));
                    entries.extend(hits);
                }
            }
            if entries.is_empty() {
                entries.push(Entry::new("no hits", w.get("settings-no-hits"), "", Value::Head));
            }
        }
        let mut names: Vec<Rc<str>> = CATEGORIES.iter().map(|c| w.get(c.0).into()).collect();
        names.push(w.get("keys").into());
        let presets = ["preset-vanilla", "preset-vanilla-plus", "preset-recommended"];
        let preset = Pick {
            id: PRESET,
            name: w.get("settings-preset").into(),
            names: presets.iter().map(|p| w.get(p).into()).collect(),
            at: self.preset,
            help: w.get(&format!("{}-desc", presets[self.preset])).into(),
            tabs: false,
            key: Some(Action::Extra),
            notes: Vec::new(),
        };
        let tabs = Pick { id: TABS, name: "".into(), names, at: self.tab, help: "".into(), tabs: true, key: None, notes: Vec::new() };
        let first = entries.iter().find(|e| !matches!(e.value, Value::Head)).map_or(SEARCH, |e| e.id);
        let opens = if self.opens { vec![PRESET] } else { Vec::new() };
        Page { opens, ..Page::new("options", "options", w.get("options")) }
            .back(w.get("menu-back"))
            .with("preset", Body::Pick(preset))
            .with("search", Body::Search { id: SEARCH, text: self.search.as_str().into(), hint: w.get("settings-search").into() })
            .with("tabs", Body::Pick(tabs))
            .with("main", Body::Options(entries.into()))
            .with("help", Body::Explain(3))
            .first(first)
    }

    /// What an event does. Pages are made anew where something changed.
    pub fn event(&mut self, ui: &mut Ui, e: &Event) {
        self.log.push(format!("{}: {:?}", e.seat, e.what));
        let page = |k: &str| id(k) == e.page;
        match &e.what {
            What::Back => _ = ui.back(),
            What::Press if e.id == BACK || page("more") => _ = ui.back(),
            What::Focus if page("campaigns") && CAMPAIGNS.iter().any(|c| id(c.0) == e.id) => self.story = e.id,
            What::Press if page("start") => {
                for (item, kind) in [("campaigns", "campaigns"), ("free", "people"), ("options", "options")] {
                    if e.id == id(item) {
                        ui.open(self.page(kind));
                    }
                }
            }
            What::Press if page("people") => {
                for n in 0..20 {
                    if e.id == id("tribe").at(n) {
                        self.tribes[n] = (self.tribes[n] + 1) % 5;
                    }
                }
            }
            What::Press if page("options") && KEYS.iter().any(|k| id(k.0) == e.id) => self.waiting = Some(e.id),
            What::Choose(n) if e.id == id("stops") => self.stop = *n,
            What::Press if page("maps") => return ui.notify(self.words.get("mp-joining"), 3.0),
            What::Choose(n) if e.id == GAME => self.game = *n,
            What::Choose(n) if e.id == TABS => (self.tab, self.search) = (*n, String::new()),
            What::Choose(n) if e.id == PRESET => {
                self.preset = *n;
                self.values.clear();
            }
            What::Choose(n) => _ = self.values.insert(e.id, *n as f32),
            What::Switch(on) => _ = self.values.insert(e.id, *on as i32 as f32),
            What::Slide(v) => _ = self.values.insert(e.id, *v),
            What::Text(t) if e.id == SEARCH => self.search = t.clone(),
            What::More if e.id != Id::NONE => {
                let w = &self.words;
                let buttons = vec![button("no", w.get("settings-cancel")), button("yes", w.get("settings-ok")).plate(Plate::Main)];
                ui.open_sheet("more", dialog(w.get("details"), w.get("story"), buttons), None, Place::Center);
            }
            _ => return,
        }
        for k in KINDS {
            if ui.is_open(k) && page(k) {
                ui.set(k, self.page(k));
            }
        }
    }
}

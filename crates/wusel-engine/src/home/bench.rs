// SPDX-License-Identifier: GPL-3.0-or-later

//! The map editor. It lies over the pages, which stay as they are below it,
//! and comes back after a match that tries its map.

use super::{Act, Begin, Home, controls, fonts, ground, maps_to_read, screen};
use crate::online::HostMap;
use crate::session::Session;
use crate::{options, platform, remembered, table};
use anyhow::{Context, Result};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{TryRecvError, channel};
use std::sync::{Arc, Mutex};
use wusel_input::defaults::{self, Profile};
use wusel_map::doc::{Document, Game, Player, ThingKind};
use wusel_map::edit::Editor;
use wusel_map::rings::Grow;
use wusel_map::terrain::Table;
use wusel_map::tools::Tool;
use wusel_map::houses::{self, Houses};
use wusel_map::{file, formats, names, wl};
use wusel_map_ui::{Desk, Drag, Out, Trial, With, canvas, keep};
use wusel_mapgen::{Recipe, recipe::words as seed_words};
use wusel_match::houses::Rulers;
use wusel_match::setup::{Device, Wish};
use wusel_match::{GameId, files};
use wusel_menu::world::{Numbers, Picture, Recent};

/// What [`remembered`] calls the tools of the editor.
const TOOLS: &str = "editor";
/// Frames until people can read that a match begins.
const SHOWN: u8 = 3;

pub struct Bench {
    pub(super) desk: Desk,
    /// The pages lie over it: somebody looks for another map.
    aside: bool,
    /// The match to try the map in begins in so many frames.
    trial: Option<(u8, Trial)>,
    /// It is there only for the sketch of the generator's page.
    only_sketch: bool,
    /// This page lies over it for a moment: whoever leaves it is back at once.
    called: Option<&'static str>,
}

/// A map to work on, and its file if it is one of the editor's own.
pub(super) struct Draft {
    doc: Document,
    file: Option<PathBuf>,
    /// It would be gone with the editor: made just now, or left over from
    /// last time.
    is_loose: bool,
    /// Begin with a sheet for the sketch of such a map.
    sketch: Option<Recipe>,
}

const GAMES: [(GameId, Game); 5] =
    [(GameId::S1, Game::S1), (GameId::S2, Game::S2), (GameId::S3, Game::S3), (GameId::S4, Game::S4), (GameId::Wl, Game::Widelands)];

fn game_id(g: Game) -> Option<GameId> {
    GAMES.iter().find(|x| x.1 == g).map(|x| x.0)
}

fn game(g: GameId) -> Game {
    GAMES.iter().find(|x| x.0 == g).map_or(Game::S4, |x| x.1)
}

fn folder() -> PathBuf {
    crate::paths::user_dir().join("maps")
}

/// (Not in the cache: whoever has not saved a map yet has it only here.)
fn copies() -> PathBuf {
    crate::paths::user_dir().join(wusel_setup::MAP_COPIES)
}

fn is_own(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == file::EXTENSION)
}

/// The maps somebody has worked on here, the newest first.
pub(super) fn recent() -> Vec<Recent> {
    let left = keep::rescued(&copies());
    let own = std::fs::read_dir(folder()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| is_own(p));
    let mut all: Vec<(i64, Recent)> = own
        .chain(left.iter().cloned())
        .filter_map(|path| {
            let head = file::peek_file(&path).map_err(|e| log::warn!("{}: {e}", path.display())).ok()?;
            let changed = path.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64;
            let name = match (head.title.trim(), path.file_stem()) {
                // (copies have a number after the name)
                ("", Some(f)) => f.to_string_lossy().split('~').next().unwrap_or_default().to_owned(),
                (t, _) => t.to_owned(),
            };
            Some((changed, Recent { name, game: game_id(head.ground)?, when: crate::dates::moment(changed), is_copy: left.contains(&path), path }))
        })
        .collect();
    all.sort_by_key(|r| std::cmp::Reverse(r.0));
    all.into_iter().map(|r| r.1).collect()
}

/// The picture inside one of the editor's own files.
pub(super) fn picture(path: &Path) -> Option<wusel_input::draw::Image> {
    let p = file::peek_file(path).ok()?.preview?;
    let rgba = p.rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    Some(wusel_input::draw::Image { w: p.width as u32, h: p.height as u32, rgba })
}

/// What the games call their buildings, settlers and goods, by the names on
/// the map.
fn words(numbers: &[Numbers]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let titles = |tag: &str| numbers.iter().find(|n| n.tag == tag).map(|n| &n.titles);
    if let Some(t) = titles("s4") {
        // a good and who makes it can have the same name: buildings first
        for kind in ["BUILDING_", "SETTLER_", "GOOD_"] {
            for (name, title) in t.iter().filter_map(|(n, t)| Some((n.strip_prefix(kind)?, t))) {
                let name = name.to_ascii_lowercase();
                let title = if kind == "SETTLER_" { with_level(&name, title) } else { title.clone() };
                out.entry(format!("s4:{name}")).or_insert(title);
            }
        }
    }
    if let Some(t) = titles("s3") {
        use wusel_formats_s3::map::types;
        let mut add = |kind, n: u8, key: Option<String>| {
            if let Some(title) = key.and_then(|k| t.get(&k)) {
                let name = names::thing(Game::S3, kind, n.into());
                let title = if kind == ThingKind::Settler { with_level(&name, title) } else { title.clone() };
                out.entry(name).or_insert(title);
            }
        };
        for n in 0..=u8::MAX {
            let building = match n {
                _ if types::MACHINE_HALLS.contains(&n) => Some("MACHINE_HALL"),
                types::POWDER_WORKS => Some("POWDER_MAKER"),
                _ => types::building(n).map(|b| b.name()),
            };
            add(ThingKind::Building, n, building.map(|b| format!("building:{b}")));
            add(ThingKind::Settler, n, types::settler(n).map(|s| format!("unit:{}", s.name())));
            add(ThingKind::Goods, n, types::good(n).map(|g| format!("good:{}", g.name())));
        }
    }
    // (buildings that the maps have once for every side of the shore, or for every tribe)
    for (name, all) in houses::FAMILIES {
        if let Some(title) = all.iter().find_map(|n| out.get(*n)).cloned() {
            out.entry(name.into()).or_insert(title);
        }
    }
    out
}

/// The games call a soldier the same at every level: `swordsman_02` is one of level 2.
fn with_level(name: &str, title: &str) -> String {
    match name.rsplit_once('_').and_then(|n| n.1.parse::<u16>().ok()) {
        Some(level) if !title.contains(char::is_numeric) => tr!("own-soldier", name = title, level = level),
        _ => title.to_owned(),
    }
}

/// The same with Widelands, whose files are read when somebody first asks: they tell the names
/// themselves, in the player's language.
fn all_words(numbers: &[Numbers]) -> wusel_map_ui::Names {
    let (words, world) = (words(numbers), std::cell::OnceCell::new());
    Rc::new(move |name| {
        if !name.starts_with("wl:") {
            return words.get(name).cloned();
        }
        let world = world.get_or_init(|| files::widelands().map(|w| canvas::wl::names(&w.data)).unwrap_or_default());
        world.get(name).cloned()
    })
}

/// Reading the files of some games takes a moment: better now than when the editor opens.
fn with_files(doc: Document) -> Document {
    match doc.ground() {
        Game::Widelands => _ = files::widelands(),
        Game::S4 => _ = rulers().knows(Game::S4),
        _ => {}
    }
    doc
}

/// What the matches say about buildings, with the files of The Settlers IV in use now.
fn rulers() -> Arc<Rulers> {
    static KEPT: Mutex<Option<(Option<PathBuf>, Arc<Rulers>)>> = Mutex::new(None);
    let folder = files::folder(GameId::S4);
    let mut kept = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    match &*kept {
        Some((of, r)) if *of == folder => r.clone(),
        _ => {
            let from = folder.clone();
            let load = move || wusel_game::rules::Rules::load(&from?, true).map_err(|e| log::warn!("no rules for buildings: {e:#}")).ok();
            let r = Arc::new(Rulers::new(move || load().map(Arc::new)));
            *kept = Some((folder, r.clone()));
            r
        }
    }
}

/// A new map: land of the wanted kind, in the sea if the game has one.
fn new_doc(game: Game, (width, height): (u16, u16), players: u8, ground: &str) -> wusel_map::Result<Document> {
    let landscape = match (game, ground) {
        (Game::S2, "winter") => 2,
        (Game::S2, "wasteland" | "dark") => 1,
        (Game::Widelands, "wasteland" | "dark") => wl::WASTELAND,
        (Game::Widelands, "winter") => wl::WINTER,
        (Game::Widelands, "desert") => wl::DESERT,
        _ => 0,
    };
    wusel_map::memory::check_new(game, (width, height))?;
    let mut e = Editor::new(Document::new(game, landscape, width, height)?);
    e.edit_info("players", |i| i.players = vec![Player::default(); players.max(1).into()]);
    let grid = *e.grid();
    if ground == "water" {
        // (III and IV begin as open sea)
        if !game.has_rings() {
            let sea = wusel_map_ui::look::grounds(e.doc()).into_iter().find(|t| t.name.to_lowercase().starts_with("water") || t.name.to_lowercase().ends_with("water"));
            let all: Vec<usize> = (0..grid.len()).collect();
            if let Some(t) = sea {
                e.fill(&Tool::Ground { mix: vec![(t.id, 1)], grow: Grow::Auto }, &all, 100, 1)?;
            }
        }
        return Ok(e.into_doc());
    }
    if game.has_rings() {
        let key = match ground {
            "desert" => "desert",
            "winter" => "snow",
            "swamp" => "swamp",
            "wasteland" => "mud",
            _ => "grass",
        };
        let id = |key: &str| Table::of(game).and_then(|t| t.terrains.iter().find(|t| t.key == key)).map(|t| t.id);
        // the sea around it, with its shallows, is as wide as it has to be
        let rim = (width.min(height) / 8).clamp(12, 32);
        let inside = |i: &usize| {
            let (x, y) = grid.xy(*i);
            (rim..width - rim).contains(&x) && (rim..height - rim).contains(&y)
        };
        let cells: Vec<usize> = (0..grid.len()).filter(inside).collect();
        if let Some(id) = id(key).or_else(|| id("grass")) {
            e.fill(&Tool::Ground { mix: vec![(id, 1)], grow: Grow::Auto }, &cells, 100, 1)?;
        }
        if ground == "dark" && game == Game::S4 {
            e.fill(&Tool::Dark(true), &cells, 100, 1)?;
        }
    } else if game == Game::S2
        && ground == "desert"
        && let Some(t) = wusel_map_ui::look::grounds(e.doc()).into_iter().find(|t| t.name == "steppe")
    {
        // (nobody can walk in the desert itself)
        let all: Vec<usize> = (0..grid.len()).collect();
        e.fill(&Tool::Ground { mix: vec![(t.id, 1)], grow: Grow::Auto }, &all, 100, 1)?;
    }
    Ok(e.into_doc())
}

fn titled(doc: Document, title: &str) -> Document {
    if !doc.info().title.trim().is_empty() {
        return doc;
    }
    let mut e = Editor::new(doc);
    e.edit_info("settings", |i| i.title = title.to_owned());
    e.into_doc()
}

/// The match a map is tried in: everybody else is a computer.
fn trial(t: Trial) -> Result<Begin> {
    let game = game_id(t.game).context("no such game")?;
    let ending = formats::Format::for_game(t.game).map_or(file::EXTENSION, |f| f.extension());
    let path = wusel_formats::home::cache().join(format!("trial.{ending}"));
    std::fs::create_dir_all(path.parent().context("no folder")?)?;
    std::fs::write(&path, &t.file)?;
    let mut map = HostMap::open(&path)?;
    anyhow::ensure!(map.game() == game, "the file is of another game");
    map.title.clone_from(&t.title);
    let name = platform::own_name();
    let mut setup = map.setup(&name)?;
    setup.set_script(t.script.clone());
    let place = u8::try_from(t.player + 1).ok();
    if let Some(p) = place.filter(|p| setup.place(*p).is_some_and(|x| x.computer.is_some())) {
        setup.set_computer(p, None);
    }
    setup.apply(0, Wish::Join { local: 0, name: name.clone(), device: Device::Mouse });
    setup.apply(0, Wish::Sit { local: 0, place });
    for n in t.idle.iter().filter_map(|n| u8::try_from(n + 1).ok()).filter(|n| Some(*n) != place) {
        setup.set_closed(n, true);
    }
    for n in 1..=setup.places.len() as u8 {
        let is_free = !setup.taken(n) && setup.place(n).is_some_and(|p| !p.closed);
        if let Some(c) = setup.usual_computer(n).filter(|_| is_free) {
            setup.set_computer(n, Some(c));
        }
    }
    options::set_campaign(None);
    let m = map.begin(&setup)?;
    let me = setup.players_of(0).into_iter().find(|p| *p > 0).unwrap_or(1);
    platform::get().game_started(None);
    let seats = vec![table::Seat { player: Some(me), name, device: String::new() }];
    Ok(Begin { session: Session::local(m, me), texture_set: map.texture_set().into(), title: t.title, map: Some(path), seats, mission: None, trial: true })
}

impl Home {
    /// Somebody works on a map now.
    pub fn at_bench(&self) -> bool {
        self.bench.as_ref().is_some_and(|b| !b.aside)
    }

    /// Where the hand with the mouse began to drag the map of the editor.
    pub fn holds_pointer(&self) -> Option<(f32, f32)> {
        self.bench.as_ref().filter(|_| self.at_bench()).and_then(|b| b.desk.holds_pointer())
    }

    pub fn hides_pointer(&self) -> bool {
        let choosing = self.choosing.as_ref().is_some_and(|c| c.hides_pointer());
        choosing || self.at_bench() && self.bench.as_ref().is_some_and(|b| b.desk.hides_pointer())
    }

    pub(super) fn desk(&mut self) -> Option<&mut Desk> {
        self.bench.as_mut().filter(|b| !b.aside).map(|b| &mut b.desk)
    }

    /// For a match, after which it goes on.
    pub fn take_bench(&mut self) -> Option<Box<Bench>> {
        self.leave_bench();
        self.bench.take()
    }

    pub fn put_bench(&mut self, b: Box<Bench>) {
        self.bench = Some(b);
        self.menu.world.recent = recent();
        self.open("editor");
        self.enter_bench();
    }

    /// The program ends: nothing gets lost.
    pub fn rescue(&mut self) {
        if let Some(b) = &mut self.bench {
            remembered::set(TOOLS, json!(b.desk.tools()));
            b.desk.rescue();
        }
    }

    fn enter_bench(&mut self) {
        if let Some(b) = &mut self.bench {
            b.aside = false;
            b.desk.set_devices(std::mem::take(&mut self.input.devices));
            // (people may have been to the settings)
            b.desk.set_controls(controls::read(), !options::on("editor_mouse"));
            b.desk.set_pointer_size(crate::cursor::percent() as f32 / 100.0);
            let (pulls, hides_pointer) = (options::on("drag_land"), options::dragging() == options::Dragging::Hidden);
            b.desk.set_drag(Drag { pulls, hides_pointer });
            // (as fast as in a match)
            b.desk.set_pace((300.0 + crate::settings::get().scroll_speed as f32 * 12.0) / 900.0);
            b.desk.wear(self.look.skin.clone());
        }
    }

    pub(super) fn leave_bench(&mut self) {
        if let Some(b) = self.bench.as_mut().filter(|b| !b.aside) {
            b.aside = true;
            remembered::set(TOOLS, json!(b.desk.tools()));
            self.input.devices = b.desk.take_devices();
        }
    }

    // ---- maps to work on ----

    /// Reading, or making, takes a moment.
    fn draft(&mut self, title: String, picture: Option<Picture>, make: impl FnOnce() -> Result<Draft> + Send + 'static) {
        self.loading(title, picture, true);
        let (tx, rx) = channel();
        let work = move || _ = tx.send(make().map_err(|e| format!("{e:#}")));
        match std::thread::Builder::new().name("map".into()).spawn(work) {
            Ok(_) => self.drafting = Some(rx),
            Err(e) => self.error(&e.to_string()),
        }
    }

    pub(super) fn edit_map(&mut self, path: PathBuf) {
        let title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        self.draft(title.clone(), Some(Picture::Map(path.clone())), move || {
            let doc = titled(formats::open(&path)?, &title);
            // (like a match: a map is only worked on where all its games are)
            crate::owned::check_games(doc.games_needed().into_iter().filter_map(game_id))?;
            let doc = with_files(doc);
            let own = is_own(&path) && !path.starts_with(copies());
            Ok(Draft { doc, is_loose: path.starts_with(copies()), file: own.then_some(path), sketch: None })
        });
    }

    pub(super) fn new_map(&mut self, g: GameId, size: (u32, u32), players: u8, ground: String) {
        let size = (size.0.min(u16::MAX.into()) as u16, size.1.min(u16::MAX.into()) as u16);
        self.draft(String::new(), None, move || Ok(Draft { doc: with_files(new_doc(game(g), size, players, &ground)?), file: None, is_loose: false, sketch: None }));
    }

    /// The same, but it begins with a sketch.
    pub(super) fn new_sketch(&mut self, g: GameId, size: (u32, u32), players: u8) {
        let mut recipe = Recipe::new(game(g), &seed_words(super::generator::chance()));
        for (id, n) in [("size", size.0 as i32), ("height", size.1 as i32), ("players", players.into())] {
            // (maps of Settlers III and IV are square: they have no height)
            if recipe.get(id).is_some() && (id != "height" || size.0 != size.1) {
                _ = recipe.set(id, n).map_err(|e| log::info!("sketch: {e}"));
            }
        }
        let size = (size.0.min(u16::MAX.into()) as u16, size.1.min(u16::MAX.into()) as u16);
        self.draft(String::new(), None, move || {
            Ok(Draft { doc: with_files(new_doc(game(g), size, players, "green")?), file: None, is_loose: false, sketch: Some(recipe) })
        });
    }

    /// The sheet for the generator's page, which gets the recipe back. A map that somebody works on
    /// stays as it is.
    pub(super) fn sketch(&mut self, r: &wusel_menu::world::Recipe) {
        let recipe = super::generator::recipe(r);
        if self.bench.is_none() {
            let doc = match new_doc(recipe.game(), (128, 128), 1, "green") {
                Ok(d) => d,
                Err(e) => return self.error(&e.to_string()),
            };
            let desk = self.new_desk(Draft { doc, file: None, is_loose: false, sketch: None });
            self.bench = Some(Box::new(Bench { desk, aside: true, trial: None, only_sketch: true, called: None }));
        }
        if let Some(b) = &mut self.bench {
            b.desk.begin_sketch(recipe, true);
        }
        self.enter_bench();
    }

    pub(super) fn edit_doc(&mut self, doc: Document, title: &str) {
        self.work_on(Draft { doc: titled(doc, title), file: None, is_loose: true, sketch: None });
    }

    fn work_on(&mut self, mut d: Draft) {
        let (is_loose, sketch) = (d.is_loose, d.sketch.take());
        // under it people come back to where they can take another one
        self.loaded();
        self.open("editor");
        match &mut self.bench {
            Some(b) => b.desk.open(d.doc, d.file),
            None => {
                let desk = self.new_desk(d);
                self.bench = Some(Box::new(Bench { desk, aside: true, trial: None, only_sketch: false, called: None }));
            }
        }
        if let (Some(b), Some(r)) = (&mut self.bench, sketch) {
            b.desk.begin_sketch(r, false);
        }
        if let Some(b) = self.bench.as_mut().filter(|_| is_loose) {
            b.desk.set_unsaved();
        }
        self.enter_bench();
    }

    fn new_desk(&self, d: Draft) -> Desk {
        let (gpu, format) = (self.gpu.clone(), self.format);
        let land = move |doc: &Document| -> Box<dyn wusel_map_ui::Canvas> {
            if doc.ground() == Game::Widelands {
                // (a match has them, too)
                match files::widelands() {
                    Ok(w) => return Box::new(canvas::wl::Wl::new(format, w.files.clone(), w.data.clone())),
                    Err(e) => log::warn!("no pictures for the map: {e}"),
                }
            }
            let root = game_id(doc.ground()).and_then(files::folder);
            if let (Game::S4, Some(root)) = (doc.ground(), &root) {
                match ground::S4::open(&gpu, format, root, doc) {
                    Ok(c) => return Box::new(c),
                    Err(e) => log::warn!("no pictures for the map: {e:#}"),
                }
            }
            canvas::open(format, doc, root.as_deref())
        };
        let with = With {
            fonts: fonts(),
            screen: screen(self.size),
            language: crate::tr::language(),
            names: all_words(&self.menu.world.numbers),
            folder: folder(),
            autosaves: Some(copies()),
            author: platform::get().player_name(),
            controls: controls::read(),
            profile: Profile { paints: !options::on("editor_mouse"), ..Profile::new(defaults::Game::S4) },
            houses: Some(rulers()),
            tools: serde_json::from_value(remembered::get(TOOLS)).unwrap_or_default(),
            ..With::new(self.look.skin.clone(), format, land)
        };
        Desk::new(d.doc, d.file, with)
    }

    /// What was read or made for the editor.
    pub(super) fn look_drafts(&mut self) {
        let Some(r) = &self.drafting else { return };
        match r.try_recv() {
            Err(TryRecvError::Empty) => {}
            Ok(Ok(d)) => {
                self.drafting = None;
                self.work_on(d);
            }
            Ok(Err(why)) => {
                self.drafting = None;
                self.error(&why);
            }
            Err(TryRecvError::Disconnected) => {
                self.drafting = None;
                self.loaded();
            }
        }
    }

    // ---- every frame ----

    /// A page is opened over it, and nothing but that.
    pub(super) fn call_from_bench(&mut self, page: &'static str) {
        if self.at_bench() {
            self.leave_bench();
            if let Some(b) = &mut self.bench {
                b.called = Some(page);
            }
        }
    }

    /// Back from the pages without another map.
    pub(super) fn look_bench(&mut self) {
        let page = self.menu.page();
        if let Some(b) = self.bench.as_mut().filter(|b| b.called.is_some_and(|c| c != page)) {
            b.called = None;
            self.open("editor");
            return self.enter_bench();
        }
        if self.bench.as_ref().is_some_and(|b| b.aside) && self.menu.page() == "start" {
            self.open("editor");
            self.enter_bench();
        }
    }

    pub(super) fn work(&mut self, dt: f32) {
        let (size, screen) = (self.size, screen(self.size));
        let Some(b) = &mut self.bench else { return };
        b.desk.set_screen(screen);
        let mut all = b.desk.frame(dt, size);
        if let Some((frames, _)) = &mut b.trial {
            if *frames > 0 {
                *frames -= 1;
            } else if let Some((_, t)) = b.trial.take() {
                match trial(t) {
                    Ok(begin) => self.acts.push(Act::Begin(Box::new(begin))),
                    Err(e) => {
                        log::warn!("the map cannot be tried: {e:#}");
                        b.desk.message(&format!("{e:#}"));
                    }
                }
            }
        }
        for out in all.drain(..) {
            match out {
                Out::Leave => {
                    self.leave_bench();
                    self.bench = None;
                    self.menu.world.recent = recent();
                    return self.menu.refresh(&mut self.ui);
                }
                Out::Open => {
                    self.leave_bench();
                    self.menu.world.recent = recent();
                    self.open("editor");
                    return self.menu.refresh(&mut self.ui);
                }
                Out::Try(t) => {
                    if let Some(b) = &mut self.bench {
                        b.desk.message(&tr!("menu-loading"));
                        b.trial = Some((SHOWN, t));
                    }
                }
                Out::Code(r) => crate::outside::copy(&r.code(crate::online::VERSION)),
                Out::Copy(text) => crate::outside::copy(&text),
                Out::Paste => {
                    if let Some(b) = &mut self.bench {
                        b.desk.paste(&crate::outside::paste());
                    }
                }
                Out::Recipe(r) => {
                    self.leave_bench();
                    if self.bench.as_ref().is_some_and(|b| b.only_sketch) {
                        self.bench = None;
                    }
                    self.sketched(&r);
                    return self.menu.refresh(&mut self.ui);
                }
                // (a world of Settlers I is played from the editor's own file)
                Out::Saved(_) if self.bench.as_ref().is_none_or(|b| b.desk.doc().ground() != Game::S1) => {}
                // it can be played from now on
                Out::Exported(_) | Out::Saved(_) => self.maps = wusel_catalog::MapList::start(maps_to_read()),
                Out::Fullscreen => self.acts.push(Act::Fullscreen),
                Out::Screenshot => self.acts.push(Act::Screenshot),
                Out::Pointer { x, y } => self.acts.push(Act::Pointer(x, y)),
                Out::Sound(_) => self.click(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_map::check::{self, Fault, Severity};

    #[test]
    fn soldiers_have_their_level_in_the_name() {
        let two = with_level("swordsman_02", "Swordsman");
        assert!(two.starts_with("Swordsman") && two.contains('2'), "{two}");
        assert_eq!(with_level("swordsman_2", "Swordsman 2"), "Swordsman 2");
        assert_eq!(with_level("priest", "Priest"), "Priest");
    }

    #[test]
    fn new_maps_of_all_kinds() {
        for (_, game) in GAMES {
            for ground in ["green", "desert", "winter", "swamp", "wasteland", "dark", "water"] {
                let doc = new_doc(game, (128, 192), 3, ground).unwrap();
                assert_eq!((doc.size(), doc.info().players.len()), ((128, 192), 3), "{game:?} {ground}");
                let bad: Vec<_> = check::check(&doc).into_iter().filter(|p| p.severity == Severity::Error).map(|p| p.fault).collect();
                // (nobody has a start yet, and there is no land only where nothing but water was asked for)
                assert_eq!(bad.contains(&Fault::NoLand), ground == "water", "{game:?} {ground}: {bad:?}");
                assert!(bad.iter().all(|f| matches!(f, Fault::NoLand | Fault::NoStart(_))), "{game:?} {ground}: {bad:?}");
            }
        }
        let doc = titled(new_doc(Game::S4, (128, 128), 2, "green").unwrap(), "One");
        assert_eq!(titled(doc, "Two").info().title, "One");
    }
}

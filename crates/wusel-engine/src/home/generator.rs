// SPDX-License-Identifier: GPL-3.0-or-later

//! Random maps. The page shows the settings of `wusel-mapgen`'s own table; a
//! thread draws the map of the newest recipe while people still turn the
//! dials. The same thread makes the random maps of the originals
//! (`wusel-mapkeys`).

use super::{Home, gather};
use crate::tr;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use wusel_input::draw::Image;
use wusel_map::doc::Game;
use wusel_mapgen::settings::{self, Kind, Value};
use wusel_mapgen::{Generator, Map, Note, Recipe, Sketch, presets};
use wusel_mapkeys::MapKey;
use wusel_mapkeys::s4::Fields;
use wusel_match::{GameId, files};
use wusel_menu::world::{self, Dial, DialKind, Named, Net, Setting, Text};
use wusel_ui::draw::Pic;

/// Games a map can be written for.
const GAMES: [(GameId, Game); 5] =
    [(GameId::S4, Game::S4), (GameId::S3, Game::S3), (GameId::S2, Game::S2), (GameId::Wl, Game::Widelands), (GameId::S1, Game::S1)];
/// Longer side of the picture.
const SIDE: usize = 480;
/// Whoever waits longer sees the land grow.
const PATIENCE: Duration = Duration::from_millis(700);
/// A small picture of a symmetry.
const PATTERN: (u32, u32) = (168, 120);
/// Pictures that are kept on the graphics card.
const PICTURES: usize = 8;

enum Made {
    Drawn(Image),
    Ready(Box<Map>),
    /// Settlers I makes its worlds itself: this is the name that stands for one.
    World(PathBuf),
    /// The same for the random maps of the originals.
    Keyed,
    Failed(String),
}

enum Wish {
    Recipe(Recipe),
    Key(MapKey),
}

enum Playable {
    Map(Box<Map>),
    World(PathBuf),
}

pub struct Workshop {
    ask: Sender<(u64, Wish)>,
    made: Receiver<(u64, Made)>,
    /// Number of the newest recipe: answers to older ones come to nothing.
    newest: u64,
    recipe: Option<Recipe>,
    /// The game whose settings the page has, and whether they are those of a world that the game
    /// makes itself.
    described: Option<(Game, bool)>,
    ready: Option<Playable>,
    /// Somebody wants to play on it as soon as it is ready.
    wanted: bool,
    /// Not play, but work on it.
    edits: bool,
    /// The newest pictures with their numbers. The page may ask for one after the next has come.
    images: VecDeque<(u64, Image)>,
    /// Pictures on the graphics card, the oldest first.
    shown: VecDeque<Pic>,
}

impl Default for Workshop {
    fn default() -> Self {
        let (ask, asked) = channel();
        let (send, made) = channel();
        if let Err(e) = std::thread::Builder::new().name("random maps".into()).spawn(move || work(&asked, &send)) {
            log::error!("no thread for random maps: {e}");
        }
        Self { ask, made, newest: 0, recipe: None, described: None, ready: None, wanted: false, edits: false, images: VecDeque::new(), shown: VecDeque::new() }
    }
}

impl Workshop {
    fn keep(&mut self, number: u64, i: Image) {
        self.images.push_back((number, i));
        // (nobody asks for older ones any more)
        if self.images.len() > 3 {
            self.images.pop_front();
        }
    }

    fn picture(&mut self, number: u64) -> Option<Image> {
        let at = self.images.iter().position(|i| i.0 == number)?;
        self.images.remove(at).map(|i| i.1)
    }
}

/// Only the newest recipe counts: between two steps there may be another.
fn work(asked: &Receiver<(u64, Wish)>, send: &Sender<(u64, Made)>) {
    let mut next = None;
    while let Some((n, wish)) = next.take().or_else(|| asked.recv().ok()) {
        let answer = |m| _ = send.send((n, m));
        let recipe = match wish {
            Wish::Recipe(r) => r,
            Wish::Key(key) => {
                // (the whole map takes a second or two; the original shows this until then)
                let mut parts = None;
                if let MapKey::S4(key) = &key {
                    parts = Fields::of(key);
                    answer(Made::Drawn(leaning(&wusel_mapkeys::s4::preview(key), parts.as_ref())));
                }
                next = asked.try_iter().last();
                if next.is_none() {
                    answer(match wusel_catalog::whole(&key.path(), SIDE as u32) {
                        Ok(p) => {
                            answer(Made::Drawn(spotted(p, parts.as_ref())));
                            Made::Keyed
                        }
                        Err(e) => Made::Failed(e),
                    });
                }
                continue;
            }
        };
        let slanted = recipe.game().is_slanted();
        let of_four = recipe.game() == Game::S4;
        let picture = |g: &Generator| {
            let p = g.preview(SIDE, slanted, false);
            answer(Made::Drawn(numbered(if of_four { low(p) } else { p })));
        };
        let newer = || asked.try_iter().last();
        if recipe.is_world() {
            let (number, size) = recipe.world();
            let repeat = recipe.repeat();
            answer(match wusel_catalog::worlds::repeated(&number, size, repeat.across, repeat.down) {
                Some(path) => {
                    if let Ok(p) = wusel_catalog::preview(&path, SIDE as u32, SIDE as u32) {
                        answer(Made::Drawn(Image { w: p.width, h: p.height, rgba: p.rgba }));
                    }
                    Made::World(path)
                }
                None => Made::Failed(number),
            });
            next = newer();
            continue;
        }
        let mut g = match Generator::new(&recipe) {
            Ok(g) => g,
            Err(e) => {
                answer(Made::Failed(why(e)));
                continue;
            }
        };
        // (of a large map something is seen as soon as there is land)
        let mut last = need_of(&recipe).is_none().then(Instant::now);
        let mut more = true;
        while more && next.is_none() {
            more = g.step();
            if !more || g.progress().0 > 1 && last.is_none_or(|l| l.elapsed() > PATIENCE) {
                picture(&g);
                last = Some(Instant::now());
            }
            next = newer();
        }
        if next.is_none() {
            answer(match g.finish() {
                Ok(m) => {
                    if recipe.game() == Game::Widelands {
                        // (whoever plays or works on it needs them, and that takes a moment)
                        _ = files::widelands();
                    }
                    if of_four && let Some(p) = as_the_others(&m) {
                        answer(Made::Drawn(p));
                    } else if recipe.repeat().copies() > 1 {
                        // now also with the ways between the copies
                        answer(Made::Drawn(whole(&m, slanted)));
                    }
                    Made::Ready(Box::new(m))
                }
                Err(e) => Made::Failed(why(e)),
            });
        }
    }
}

fn why(e: wusel_mapgen::Error) -> String {
    match e {
        wusel_mapgen::Error::Map(wusel_map::Error::Memory { need, have }) => crate::online::no_memory(need, have),
        e => e.to_string(),
    }
}

/// The memory (in MB) that a match takes on a map larger than those of the original games.
fn need_of(r: &Recipe) -> Option<u32> {
    let number = |id| if let Some(Value::Number(n)) = r.get(id) { u64::from(n.unsigned_abs()) } else { 0 };
    let (w, h) = (number("size"), if number("height") > 0 { number("height") } else { number("size") });
    let copies = r.repeat().copies() as u64;
    let large = w.max(h) > settings::usual_largest(r.game()) as u64;
    large.then(|| wusel_map::memory::of_match(r.game(), w * h * copies, number("players") * copies))
}

/// Whoever chooses such a map should know what it takes.
fn large(r: &Recipe) -> Option<String> {
    let line = match need_of(r) {
        Some(need) => tr!("gen-note-large", need = &wusel_match::repeat::gigabytes(need)),
        // (and why the page begins with less than elsewhere)
        None if is_modest() && r.game().has_rings() && values(r) == values(&presets::beginning(r.game(), true)) => tr!("gen-note-modest"),
        None => return None,
    };
    Some(format!("{}: {line}", tr!("gen-note")))
}

/// A recipe somebody shares, as the menu has it.
pub(super) fn of_text(json: &serde_json::Value) -> Option<world::Recipe> {
    Recipe::from_json(json).ok().map(|(r, _)| shown(&r))
}

/// The picture of a map of Settlers IV while it is made, as low as its land is seen: the rows stand closer together than
/// the points of a row.
fn low(p: wusel_mapgen::Preview) -> wusel_mapgen::Preview {
    let (w, h) = (p.picture.width, p.picture.height);
    let to = (h * 1500 / 1732).max(1);
    let mut rgb = Vec::with_capacity(w * to * 3);
    for y in 0..to {
        rgb.extend_from_slice(&p.picture.rgb[y * h / to * w * 3..][..w * 3]);
    }
    let starts = p.starts.iter().map(|s| (s.0, s.1 * to / h, s.2)).collect();
    wusel_mapgen::Preview { picture: wusel_map::picture::Picture { width: w, height: to, rgb }, starts }
}

/// A finished map of Settlers IV, drawn as those that game makes itself, so that both look the same on its page.
fn as_the_others(m: &Map) -> Option<Image> {
    let data = wusel_map::formats::for_playing(&m.doc).map_err(|e| e.to_string());
    let file = data.and_then(|d| wusel_formats::map::MapFile::parse(d).map_err(|e| e.to_string()));
    let ground = file.and_then(|f| wusel_catalog::Ground::of(&wusel_match::setup::MapData::S4(Box::new(f))));
    let ground = ground.inspect_err(|e| log::warn!("no better picture of the random map: {e}")).ok()?;
    Some(spotted(ground.whole(SIDE as u32), None))
}

/// The finished map as it is, with a spot for every player.
fn whole(m: &Map, slanted: bool) -> Image {
    use wusel_map::picture::{Layout, render};
    let picture = render(&m.doc, SIDE, if slanted { Layout::Slanted } else { Layout::Square });
    let (w, h) = m.doc.size();
    let (w, h) = (usize::from(w), usize::from(h));
    // (a world of Settlers I leans as well, but goes on at its sides)
    let rings = m.doc.ground().has_rings();
    let full = if rings { w + h / 2 } else { w };
    let place = |(x, y): (u16, u16)| {
        let (x, y) = (usize::from(x), usize::from(y));
        let x = match slanted {
            true if rings => x + (h - 1 - y) / 2,
            true => (x + w * h - y.div_ceil(2)) % w,
            false => x,
        };
        (x * picture.width / full, y * picture.height / h)
    };
    let starts = m.doc.info().players.iter().filter_map(|p| p.start).map(place).map(|(x, y)| (x, y, 0)).collect();
    image(&wusel_mapgen::Preview { picture: picture.clone(), starts }.with_starts())
}

/// The original's own small picture: it is a square and leans to the right like the map.
fn leaning(p: &wusel_mapkeys::s4::Preview, parts: Option<&Fields>) -> Image {
    // (as wide and as high as the large one will be)
    let (side, w, h) = (p.side, SIDE, SIDE * 1000 / 1732);
    let mut rgb = vec![0; w * h * 3];
    for (i, dot) in rgb.chunks_exact_mut(3).enumerate() {
        // (in halves of its pixels)
        let (x, y) = (i % w * 3 * side / w, i / w * 2 * side / h);
        let along = (x + y / 2).checked_sub(side).map(|x| x / 2).filter(|x| *x < side);
        if let Some(x) = along {
            dot.copy_from_slice(&p.rgb[(y / 2 * side + x) * 3..][..3]);
        }
    }
    let place = |&(x, y): &(usize, usize)| ((2 * x + side - y) * w / (3 * side), y * h / side, 0);
    let starts = p.starts.iter().map(place).collect();
    let mut picture = wusel_map::picture::Picture { width: w, height: h, rgb };
    parts.into_iter().for_each(|parts| divided(&mut picture, parts));
    numbered(wusel_mapgen::Preview { picture, starts })
}

/// Thin lines between the equal parts of a map that leans like this one.
fn divided(p: &mut wusel_map::picture::Picture, parts: &Fields) {
    let (w, h, size) = (p.width as i32, p.height as i32, i32::from(parts.size()));
    let part = |x: i32, y: i32| {
        let down = y * size / h;
        let along = (3 * size * x / w + down - size) / 2;
        (0..size).contains(&along).then(|| parts.at((along, down)))
    };
    for (i, dot) in p.rgb.chunks_exact_mut(3).enumerate() {
        let (x, y) = (i as i32 % w, i as i32 / w);
        let Some(here) = part(x, y) else { continue };
        if [part(x + 1, y), part(x, y + 1)].into_iter().flatten().any(|n| n != here) {
            dot.iter_mut().for_each(|c| *c = *c / 2 + 120);
        }
    }
}

/// The land of a map with a spot for every player.
fn spotted(p: wusel_catalog::Picture, parts: Option<&Fields>) -> Image {
    let rgb = p.rgba.chunks_exact(4).flat_map(|c| if c[3] > 0 { [c[0], c[1], c[2]] } else { [0; 3] }).collect();
    let starts = p.starts.iter().map(|s| (s.x as usize, s.y as usize, 0)).collect();
    let mut picture = wusel_map::picture::Picture { width: p.width as usize, height: p.height as usize, rgb };
    parts.into_iter().for_each(|parts| divided(&mut picture, parts));
    numbered(wusel_mapgen::Preview { picture, starts })
}

/// Of more players there are only spots, for want of room.
const NUMBERS: usize = 20;

/// Where everybody begins: a spot in the player's colour with the number on it, as on the page of
/// Settlers IV.
fn numbered(p: wusel_mapgen::Preview) -> Image {
    let starts = p.starts.clone();
    let mut picture = p.with_starts();
    for (n, &(x, y, _)) in starts.iter().enumerate().filter(|_| starts.len() <= NUMBERS) {
        number(&mut picture, (x as i32, y as i32), n + 1);
    }
    image(&picture)
}

fn number(p: &mut wusel_map::picture::Picture, (x, y): (i32, i32), n: usize) {
    /// Three dots across and five down, from the top left.
    const DIGITS: [u16; 10] = [
        0b111_101_101_101_111, 0b010_110_010_010_111, 0b111_001_111_100_111, 0b111_001_111_001_111, 0b101_101_111_001_001,
        0b111_100_111_001_111, 0b111_100_111_101_111, 0b111_001_001_001_001, 0b111_101_111_101_111, 0b111_101_111_001_111,
    ];
    const RADIUS: i32 = 9;
    let (w, h) = (p.width as i32, p.height as i32);
    let mut dot = |x: i32, y: i32, c: [u8; 3]| {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            p.rgb[(y * w + x) as usize * 3..][..3].copy_from_slice(&c);
        }
    };
    let color = wusel_players::color::color(n - 1);
    for (dx, dy) in (-RADIUS..=RADIUS).flat_map(|dy| (-RADIUS..=RADIUS).map(move |dx| (dx, dy))) {
        match dx * dx + dy * dy {
            // (not quite black: that is where a map has no land)
            d if d > RADIUS * RADIUS => {}
            d if d > (RADIUS - 1) * (RADIUS - 1) => dot(x + dx, y + dy, [8; 3]),
            _ => dot(x + dx, y + dy, color),
        }
    }
    let light = 3 * u32::from(color[0]) + 6 * u32::from(color[1]) + u32::from(color[2]);
    let ink = if light > 1300 { [8; 3] } else { [255; 3] };
    let digits: Vec<usize> = if n > 9 { vec![n / 10 % 10, n % 10] } else { vec![n] };
    let left = x + 1 - 4 * digits.len() as i32;
    for (k, d) in (0..).zip(digits) {
        for i in (0..15).filter(|i| DIGITS[d] >> (14 - i) & 1 == 1) {
            // (dots of two by two)
            let (x, y) = (left + 8 * k + i % 3 * 2, y - 5 + i / 3 * 2);
            for (a, b) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                dot(x + a, y + b, ink);
            }
        }
    }
}

/// Nothing is seen where a slanted map has no land.
fn image(p: &wusel_map::picture::Picture) -> Image {
    let mut rgba: Vec<u8> = p.rgb.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect();
    for row in rgba.chunks_exact_mut(p.width * 4) {
        let empty = |c: &&mut [u8]| c[..3] == [0; 3];
        row.chunks_exact_mut(4).take_while(empty).for_each(|c| c[3] = 0);
        row.chunks_exact_mut(4).rev().take_while(empty).for_each(|c| c[3] = 0);
    }
    Image { w: p.width as u32, h: p.height as u32, rgba }
}

fn game(g: GameId) -> Game {
    GAMES.iter().find(|x| x.0 == g).map_or(Game::S4, |x| x.1)
}

fn game_id(g: Game) -> GameId {
    GAMES.iter().find(|x| x.1 == g).map_or(GameId::S4, |x| x.0)
}

fn setting(v: &Value) -> Setting {
    match v {
        Value::Word(w) => Setting::Name(w.clone()),
        Value::Number(n) => Setting::Number(*n),
        Value::Switch(on) => Setting::On(*on),
    }
}

/// The generator's recipe from the page's.
pub(super) fn recipe(r: &world::Recipe) -> Recipe {
    let mut out = Recipe::new(game(r.game), &r.seed);
    if r.version > 0 {
        out.generator = r.version;
    }
    for (id, v) in &r.values {
        let value = match v {
            Setting::Name(w) => Value::Word(w.clone()),
            Setting::Number(n) => Value::Number(*n),
            Setting::On(on) => Value::Switch(*on),
        };
        if let Err(e) = out.set(id, value) {
            log::info!("random map: {e}");
        }
    }
    let sketch = r.sketch.as_ref().and_then(|s| serde_json::from_str(s).ok());
    out.sketch = sketch.and_then(|s: serde_json::Value| Sketch::from_json(&s, &mut Vec::new()));
    out
}

/// And back.
pub(super) fn shown(r: &Recipe) -> world::Recipe {
    let version = if r.generator == wusel_mapgen::GENERATOR { 0 } else { r.generator };
    let sketch = r.sketch.as_ref().map(|s| s.to_json().to_string());
    world::Recipe { game: game_id(r.game()), seed: r.seed.clone(), version, values: values(r), sketch }
}

/// A text of ours if there is one in the player's language, else the
/// generator's own.
fn text(key: &str, english: &str) -> Text {
    let key = key.replace('_', "-");
    if tr::has(&key) { Text::Key(key) } else { Text::Is(english.into()) }
}

/// `mountain_size` → `Mountain size`.
fn plain(id: &str) -> String {
    let s = id.replace('_', " ");
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// A match on the largest usual map with eight players takes more than this device has to give: a
/// tablet with six cores and 4 GB plays it at full speed, with an hour behind it as well.
pub(super) fn is_modest() -> bool {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let memory = wusel_map::memory::here();
    (1..MUCH).contains(&memory) || (cfg!(target_os = "android") && cores < 6)
}

/// MB that a match may take on a device where the large map is the first choice: half of what one
/// with 3 GB has.
const MUCH: u32 = 1540;

fn values(r: &Recipe) -> BTreeMap<String, Setting> {
    settings::about(r.game()).iter().filter_map(|s| Some((s.id.to_string(), setting(r.get(s.id)?)))).collect()
}

/// `is_world`: only those that matter for a world Settlers I makes itself.
fn dials(g: Game, is_world: bool) -> Vec<Dial> {
    let first = presets::beginning(g, is_modest());
    let one = |s: settings::Setting| Dial {
        id: s.id.into(),
        group: format!("gen-group-{}", s.group.name()),
        name: text(&format!("gen-{}", s.id), &plain(s.id)),
        help: text(&format!("gen-{}-help", s.id), s.text),
        kind: match &s.kind {
            Kind::Switch => DialKind::Switch,
            Kind::Choice { options, .. } => {
                DialKind::Choice(options.iter().map(|o| Named { id: o.0.into(), text: text(&format!("gen-{}-{}", s.id, o.0), o.1) }).collect())
            }
            Kind::Amount { min, max, step, .. } => DialKind::Amount { from: *min, to: *max, step: *step, unit: " ".into() },
        },
        usual: setting(first.get(s.id).unwrap_or(&s.default)),
        kept: s.locked,
    };
    let is_there = |s: &settings::Setting| settings::matters(s.id, is_world);
    settings::about(g).into_iter().filter(is_there).map(one).collect()
}

fn templates(g: Game) -> Vec<(Named, BTreeMap<String, Setting>)> {
    let first = presets::beginning(g, is_modest());
    let one = |p: &presets::Preset| {
        // (the first one is as the page begins with it on this device)
        let r = p.recipe(g, "");
        let r = if r.get("team_layout") == first.get("team_layout") && g.has_rings() { &first } else { &r };
        (Named { id: p.id.into(), text: text(&format!("gen-preset-{}", p.id), p.name) }, values(r))
    };
    presets::presets().iter().map(one).collect()
}

/// What the page shows before anybody has touched it.
pub fn world(old: world::Generator) -> world::Generator {
    let games: Vec<GameId> = GAMES.into_iter().map(|g| g.0).filter(|g| files::folder(*g).is_some()).collect();
    let Some(first) = games.first() else { return world::Generator::default() };
    let g = game(*first);
    // (the page keeps its recipe when the list of games is read again)
    if old.games == games {
        return old;
    }
    let former = games.iter().map(|g| values(&Recipe::new(game(*g), ""))).collect();
    world::Generator { dials: dials(g, false), presets: templates(g), games, former, modest: is_modest(), ..old }
}

/// A line about what the generator changed or does not know.
fn note(n: &Note, dials: &[Dial]) -> String {
    let name = |id: &str| match dials.iter().find(|d| d.id == id).map(|d| &d.name) {
        Some(Text::Key(k)) => tr!(k),
        Some(Text::Is(s)) => s.clone(),
        None => plain(id),
    };
    match n {
        Note::UnknownSetting(id) => tr!("gen-note-unknown", name = id.as_str()),
        Note::UnknownChoice { id, value } => tr!("gen-note-unknown", name = format!("{}: {value}", name(id)).as_str()),
        Note::Limited { id, now, .. } | Note::Instead { id, now, .. } => tr!("gen-note-instead", name = name(id).as_str(), now = now.as_str()),
        Note::Newer { .. } | Note::StepGone { .. } => tr!("gen-note-other-version"),
        Note::Larger { from, to } => tr!("gen-note-larger", from = *from, to = *to),
        Note::NoRoom(what) | Note::Symmetry(what) => tr!("gen-note-no-room", what = *what),
        Note::FileHolds { players } => tr!("gen-note-players", n = *players),
    }
}

/// What cannot be done as somebody has drawn it.
fn trouble(w: wusel_mapgen::sketch::Wrong) -> String {
    let (key, with) = w.text();
    let with: Vec<(&str, tr::Arg)> = with.into_iter().map(|(name, n)| (name, tr::Arg::from(n))).collect();
    tr::format(key, &with)
}

/// Where the map is kept: random maps are files like all others, so that
/// savegames, replays and the list of maps find them. They have a folder of
/// their own and can be thrown away together.
fn write(map: &Map, name: &str) -> anyhow::Result<PathBuf> {
    let bytes = wusel_map::formats::for_playing(&map.doc)?;
    let ending = wusel_map::formats::Format::for_game(map.doc.ground()).map_or(wusel_map::file::EXTENSION, |f| f.extension());
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).collect();
    let folder = crate::paths::user_dir().join("maps").join("random");
    std::fs::create_dir_all(&folder)?;
    // the same name with other settings is another map
    let names = std::iter::once(name.trim().to_string()).chain((2..).map(|n| format!("{} ({n})", name.trim())));
    for n in names {
        let path = folder.join(format!("{n}.{ending}"));
        match std::fs::read(&path) {
            Ok(old) if old == bytes => return Ok(path),
            Ok(_) => {}
            Err(_) => {
                wusel_files::replace(&path, &bytes)?;
                return Ok(path);
            }
        }
    }
    unreachable!("there is always another number")
}

impl Home {
    /// Other games are here.
    pub(super) fn games_for_maps(&mut self) {
        let w = &mut self.menu.world;
        (w.generator, w.can.generator) = (world(std::mem::take(&mut w.generator)), gather::can().generator);
        if let Some(r) = &self.workshop.recipe {
            self.describe_generator(r.game(), r.is_world());
        }
    }

    /// The settings are those of this game from now on.
    fn describe_generator(&mut self, g: Game, is_world: bool) {
        let w = &mut self.menu.world.generator;
        (w.dials, w.presets) = (dials(g, is_world), templates(g));
        self.workshop.described = Some((g, is_world));
    }

    pub(super) fn generate(&mut self, r: &world::Recipe) {
        let new = recipe(r);
        let first = || self.menu.world.generator.games.first().map(|g| (game(*g), false));
        if self.workshop.described.or_else(first) != Some((new.game(), new.is_world())) {
            self.describe_generator(new.game(), new.is_world());
        }
        let w = &mut self.workshop;
        if w.recipe.as_ref() == Some(&new) && w.ready.is_some() {
            return;
        }
        w.newest += 1;
        (w.ready, w.wanted) = (None, false);
        self.menu.world.generator.notes = large(&new).into_iter().collect();
        w.recipe = Some(new.clone());
        self.ask_for(Wish::Recipe(new));
    }

    /// The same for the random maps of the originals.
    pub(super) fn make_key(&mut self, key: MapKey) {
        let w = &mut self.workshop;
        w.newest += 1;
        // (the page's recipe stays, its map is made again)
        (w.ready, w.wanted) = (None, false);
        let g = &mut self.menu.world.generator;
        (g.fairness, g.notes) = (None, Vec::new());
        g.facts = vec![(tr!("gen-size-of"), format!("{0} × {0}", key.size())), (tr!("gen-players-on"), key.players().to_string())];
        // (larger than those of the original: whoever chooses one should know what it takes)
        if let MapKey::S4(k) = &key
            && k.is_larger()
        {
            let need = wusel_map::memory::of_match(Game::S4, u64::from(k.size).pow(2), k.players.into());
            g.facts.push((tr!("gen-note"), tr!("gen-note-large", need = &wusel_match::repeat::gigabytes(need))));
        }
        self.ask_for(Wish::Key(key));
    }

    fn ask_for(&mut self, wish: Wish) {
        let w = &self.workshop;
        self.menu.world.generator.state = match w.ask.send((w.newest, wish)) {
            Ok(()) => Net::Busy,
            Err(e) => Net::Failed(e.to_string()),
        };
        self.menu.refresh(&mut self.ui);
    }

    pub(super) fn surprise(&mut self, r: &world::Recipe, kept: &BTreeSet<String>) {
        let mut new = recipe(r);
        for s in settings::about(new.game()) {
            new.lock(s.id, kept.contains(s.id));
        }
        new.surprise(chance());
        if kept.contains("seed") {
            new.seed.clone_from(&r.seed);
        }
        self.menu.recipe(shown(&new));
    }

    pub(super) fn other_game(&mut self, r: &world::Recipe, g: GameId) {
        let mut new = recipe(r);
        new.set_game(game(g));
        self.describe_generator(new.game(), new.is_world());
        self.menu.recipe(shown(&new));
    }

    /// Somebody has drawn a sketch for the map of the page.
    pub(super) fn sketched(&mut self, r: &Recipe) {
        self.menu.recipe(shown(r));
    }

    pub(super) fn copy_recipe(&mut self, r: &world::Recipe) {
        crate::outside::copy(&recipe(r).code(crate::online::VERSION));
    }

    pub(super) fn read_recipe(&mut self, json: &serde_json::Value) {
        let read = Recipe::from_json(json).map_err(|e| e.to_string()).and_then(|(r, notes)| {
            let there = self.menu.world.generator.games.contains(&game_id(r.game())) && GAMES.iter().any(|g| g.1 == r.game());
            if !there {
                return Err(tr!("gen-no-game"));
            }
            let dials = dials(r.game(), false);
            Ok((shown(&r), notes.iter().map(|n| note(n, &dials)).collect()))
        });
        self.menu.recipe_read(&mut self.ui, read);
    }

    /// Play on it, now or as soon as it is ready.
    pub(super) fn open_generated(&mut self, r: &world::Recipe) {
        self.generate(r);
        (self.workshop.wanted, self.workshop.edits) = (true, false);
        self.take_generated();
    }

    /// The same, but for the map editor.
    pub(super) fn edit_generated(&mut self, r: &world::Recipe) {
        self.generate(r);
        (self.workshop.wanted, self.workshop.edits) = (true, true);
        self.take_generated();
    }

    fn take_generated(&mut self) {
        let w = &mut self.workshop;
        if !w.wanted {
            return;
        }
        let (Some(ready), Some(r)) = (&w.ready, &w.recipe) else { return };
        w.wanted = false;
        let name = r.name();
        let map = match ready {
            Playable::Map(map) => map,
            Playable::World(_) if w.edits => match r.world_map() {
                Some(Ok(doc)) => return self.edit_doc(doc, &name),
                Some(Err(e)) => return self.menu.map_opened(&mut self.ui, Err(e.to_string())),
                None => return,
            },
            Playable::World(path) => {
                let path = path.clone();
                return self.read_map(path, name, None, false);
            }
        };
        if w.edits {
            let doc = map.doc.clone();
            return self.edit_doc(doc, &name);
        }
        match write(map, &name) {
            Ok(path) => {
                let teams = map.teams.clone();
                self.read_map_with(path, name, None, false, teams);
                // it is in the list from now on
                self.maps = wusel_catalog::MapList::start(super::maps_to_read());
            }
            Err(e) => self.menu.map_opened(&mut self.ui, Err(format!("{e:#}"))),
        }
    }

    /// What the thread has made. True if the page has to be drawn again.
    pub(super) fn look_generator(&mut self) -> bool {
        let mut changed = false;
        while let Ok((n, made)) = self.workshop.made.try_recv() {
            if n != self.workshop.newest {
                continue;
            }
            changed = true;
            let g = &mut self.menu.world.generator;
            match made {
                Made::Drawn(i) => {
                    g.picture += 1;
                    self.workshop.keep(g.picture, i);
                }
                Made::Ready(m) => {
                    (g.state, g.fairness) = (Net::Ready, Some((100 - m.report.difference).clamp(0, 100) as u8));
                    let (w, h) = m.doc.size();
                    let ground = |n: usize| m.report.lands.iter().filter(|l| **l == m.report.lands[n]).count();
                    let islands = (1..m.report.lands.len()).any(|n| m.report.lands[n] != m.report.lands[0]);
                    let alone = (0..m.report.lands.len()).all(|n| ground(n) == 1);
                    let sea = if !islands { "gen-by-land" } else if alone { "gen-by-sea" } else { "gen-by-both" };
                    g.facts = vec![
                        (tr!("gen-size-of"), format!("{w} × {h}")),
                        (tr!("gen-players-on"), m.report.goods.len().to_string()),
                        (tr!("gen-ways"), tr!(sea)),
                    ];
                    let notes: Vec<String> = m.notes.iter().map(|n| note(n, &g.dials)).collect();
                    let troubles = m.troubles.iter().map(|t| trouble(t.what));
                    let notes = notes.into_iter().chain(troubles).map(|n| format!("{}: {n}", tr!("gen-note")));
                    g.notes = self.workshop.recipe.as_ref().and_then(large).into_iter().chain(notes).collect();
                    self.workshop.ready = Some(Playable::Map(m));
                    self.take_generated();
                }
                Made::World(path) => {
                    (g.state, g.fairness, g.notes) = (Net::Ready, None, Vec::new());
                    let number = self.workshop.recipe.as_ref().map(|r| r.world().0).unwrap_or_default();
                    g.facts = vec![(tr!("gen-world-number"), number)];
                    if let Some(f) = wusel_catalog::format_of(&path, &wusel_catalog::FORMATS)
                        && let Ok(h) = (f.head)(&path)
                    {
                        g.facts.push((tr!("gen-size-of"), format!("{} × {}", h.width, h.height)));
                        g.facts.push((tr!("gen-players-on"), h.players.to_string()));
                    }
                    self.workshop.ready = Some(Playable::World(path));
                    self.take_generated();
                }
                Made::Keyed => g.state = Net::Ready,
                Made::Failed(why) => {
                    g.state = Net::Failed(why.clone());
                    if std::mem::take(&mut self.workshop.wanted) {
                        self.menu.map_opened(&mut self.ui, Err(why));
                    }
                }
            }
        }
        changed
    }

    /// A small picture of a choice on the page "symmetry".
    pub(super) fn symmetry_picture(&mut self, pic: Pic, game: &str, choice: &str) {
        let Some(p) = Game::from_prefix(game).and_then(|g| wusel_mapgen::pattern(g, choice, PATTERN.0, PATTERN.1)) else { return };
        self.ui.picture(pic, p.width as f32, p.height as f32);
        self.fresh.push_back((pic, Image { w: p.width, h: p.height, rgba: p.rgba }));
    }

    /// A picture of the map that is made, asked for by the page.
    pub(super) fn generated_picture(&mut self, pic: Pic, number: u64) {
        let Some(i) = self.workshop.picture(number) else { return };
        self.ui.picture(pic, i.w as f32, i.h as f32);
        self.ui.land(pic, &i);
        self.fresh.push_back((pic, i));
        self.workshop.shown.push_back(pic);
        if self.workshop.shown.len() > PICTURES
            && let Some(old) = self.workshop.shown.pop_front()
        {
            self.paint.remove(old);
        }
    }
}

pub(super) fn chance() -> u64 {
    std::time::UNIX_EPOCH.elapsed().map_or(1, |t| t.as_nanos() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_mapgen::settings::Group;

    #[test]
    fn a_recipe_goes_to_the_page_and_back() {
        for (_, g) in GAMES {
            let mut r = Recipe::new(g, "abc");
            r.surprise(5);
            assert_eq!(recipe(&shown(&r)).to_json()["settings"], r.to_json()["settings"]);
            assert_eq!(recipe(&shown(&r)).seed, r.seed);
            // all dials have a value of their kind
            let page = shown(&r);
            for d in dials(g, r.is_world()) {
                let v = &page.values[&d.id];
                assert!(matches!((&d.kind, v), (DialKind::Switch, Setting::On(_)) | (DialKind::Choice(_), Setting::Name(_)) | (DialKind::Amount { .. }, Setting::Number(_))), "{}", d.id);
            }
        }
    }

    /// A map somebody copied is known again in the clipboard.
    #[test]
    fn a_shared_recipe_is_the_same_one() {
        let one = shown(&Recipe::new(Game::S4, "one"));
        assert_eq!(of_text(&recipe(&one).to_json()), Some(one));
    }

    /// Nobody has chosen a tribe on a new map: chance decides, or the option about tribes.
    #[test]
    fn a_new_map_leaves_the_tribes_open() {
        let mut r = Recipe::new(Game::S4, "tribes");
        r.set("size", 128).unwrap();
        r.set("players", 4).unwrap();
        let bytes = wusel_map::formats::for_playing(&wusel_mapgen::generate(&r).unwrap().doc).unwrap();
        let path = std::env::temp_dir().join(format!("wusel-tribes-{}.map", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let setup = crate::online::HostMap::open(&path).and_then(|m| m.setup("Host"));
        std::fs::remove_file(&path).unwrap();
        let places = setup.unwrap().places;
        assert!(places.len() == 4 && places.iter().all(|p| p.tribe.is_none() && !p.fixed), "{places:?}");
    }

    #[test]
    fn a_picture_is_still_there_when_the_next_has_come() {
        let mut w = Workshop::default();
        let i = |w: u32| Image { w, h: 1, rgba: vec![0; 4 * w as usize] };
        (1..=4).for_each(|n| w.keep(n, i(n as u32)));
        // (each once, in any order)
        for (n, there) in [(3, true), (4, true), (4, false), (1, false), (2, true)] {
            assert_eq!(w.picture(n).map(|i| i.w), there.then_some(n as u32), "{n}");
        }
    }

    #[test]
    fn starts_have_numbers() {
        let picture = |starts: &[(usize, usize, u8)]| {
            let green = wusel_map::picture::Picture { width: 60, height: 40, rgb: [20, 120, 30].repeat(60 * 40) };
            numbered(wusel_mapgen::Preview { picture: green, starts: starts.to_vec() })
        };
        let changed = |i: &Image| i.rgba.chunks_exact(4).filter(|c| c[..3] != [20, 120, 30]).count();
        // (one at the very corner)
        let (one, two) = (picture(&[(30, 20, 0)]), picture(&[(30, 20, 0), (0, 0, 0)]));
        assert!((200..300).contains(&changed(&one)) && changed(&two) > changed(&one));
        assert!(one.rgba.chunks_exact(4).any(|c| c[..3] == [255; 3]) || one.rgba.chunks_exact(4).any(|c| c[..3] == [8; 3]));
        // where there is no room there are spots
        assert!(changed(&picture(&[(30, 20, 0); NUMBERS + 1])) < 100);
    }

    #[test]
    fn every_group_has_a_name() {
        for g in Group::ALL {
            assert!(tr::has(&format!("gen-group-{}", g.name())), "{}", g.name());
        }
    }
}

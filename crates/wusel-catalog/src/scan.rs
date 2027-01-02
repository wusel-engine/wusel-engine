// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads the maps in the background. First every map's facts from the
//! beginning of its file, which takes a moment; then the kind of land and whether
//! there is a sea, for which a file has to be read whole. Both are kept in a small file, so
//! that the next start only looks at names, sizes and dates.

use crate::files::Files;
use crate::format::is_own;
use crate::maps::{display_name, folders, plain, random_maps, s4_key, s4_title};
use crate::texts::{S2Texts, S4Texts};
use crate::{FORMATS, Format, Head, Land, Language, MapEntry, Text, What, format_of};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, UNIX_EPOCH};
use wusel_match::{GameId, lends};

/// What to read.
#[derive(Debug, Clone)]
pub struct Request {
    pub language: Language,
    /// The installed games and their folders. `None`: ask
    /// [`wusel_match::files`] (in the background, as it may have to search).
    pub games: Option<Vec<(GameId, PathBuf)>>,
    /// The player's own folders, with the folders in them; maps of all games.
    pub own_folders: Vec<PathBuf>,
    /// Folders in these that are left out: of sources that are switched off.
    pub without: Vec<PathBuf>,
    /// Folder for the file of results; `None` = always read everything.
    pub cache: Option<PathBuf>,
    /// Kinds of map files.
    pub formats: Vec<Format>,
}

impl Request {
    pub fn new(language: Language) -> Self {
        Request { language, games: None, own_folders: Vec::new(), without: Vec::new(), cache: None, formats: FORMATS.to_vec() }
    }
}

/// How the reading went.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub files: usize,
    /// Of these, how many were known from the last time.
    pub known: usize,
    /// Until every map was in the list.
    pub listed: Duration,
    /// Until the land of every map was known, too.
    pub finished: Duration,
}

enum Event {
    Maps(Vec<MapEntry>),
    /// That was the last of them.
    Listed,
    Land(Vec<(PathBuf, Land, bool)>),
    Broken(PathBuf, String),
    Done(Stats),
}

/// The maps, filled by a background thread. Ends the thread when dropped.
pub struct MapList {
    /// In no order; new ones are added at the end, none is moved or removed,
    /// so a number stays valid.
    pub maps: Vec<MapEntry>,
    /// Files that look like maps but cannot be read, and why.
    pub broken: Vec<(PathBuf, String)>,
    pub done: bool,
    /// Every map is there; of some it may not be known yet what land they have.
    pub listed: bool,
    /// Complete once `done` is set.
    pub stats: Stats,
    by_path: HashMap<PathBuf, usize>,
    events: Receiver<Event>,
    stop: Arc<AtomicBool>,
}

impl MapList {
    pub fn start(request: Request) -> Self {
        let (send, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = stop.clone();
        let thread = std::thread::Builder::new().name("maps".into()).spawn(move || run(&request, &send, &thread_stop));
        if let Err(e) = thread {
            log::error!("no thread for the map list: {e}");
        }
        Self::of(events, stop, false)
    }

    /// For whoever shows no maps: complete at once, and nothing is read.
    pub fn none() -> Self {
        Self::of(channel().1, Arc::default(), true)
    }

    fn of(events: Receiver<Event>, stop: Arc<AtomicBool>, done: bool) -> Self {
        MapList {
            maps: Vec::new(),
            broken: Vec::new(),
            done,
            listed: done,
            stats: Stats::default(),
            by_path: HashMap::new(),
            events,
            stop,
        }
    }

    /// Takes what has arrived, without waiting. True if something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        loop {
            match self.events.try_recv() {
                Ok(e) => self.take(e),
                Err(TryRecvError::Empty) => return changed,
                Err(TryRecvError::Disconnected) => {
                    changed |= !self.done;
                    (self.listed, self.done) = (true, true);
                    return changed;
                }
            }
            changed = true;
        }
    }

    /// Waits for the end (tools, tests).
    pub fn wait(&mut self) {
        while let Ok(e) = self.events.recv() {
            self.take(e);
        }
        (self.listed, self.done) = (true, true);
    }

    fn take(&mut self, event: Event) {
        match event {
            Event::Maps(maps) => {
                for m in maps {
                    if let Some(p) = m.path() {
                        self.by_path.insert(p.to_path_buf(), self.maps.len());
                    }
                    self.maps.push(m);
                }
            }
            Event::Land(lands) => {
                for (path, land, sea) in lands {
                    if let Some(&i) = self.by_path.get(&path) {
                        let m = &mut self.maps[i];
                        (m.land, m.sea) = (m.land.or(Some(land)), Some(sea));
                    }
                }
            }
            Event::Listed => self.listed = true,
            Event::Broken(path, why) => self.broken.push((path, why)),
            Event::Done(stats) => {
                self.stats = stats;
                (self.listed, self.done) = (true, true);
            }
        }
    }
}

impl Drop for MapList {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

// ---- the file of results ----

const CACHE_FILE: &str = "maps.json";
/// Raise this when the same file would give other results.
const CACHE_VERSION: u32 = 3;

#[derive(Default, Serialize, Deserialize)]
struct Cache {
    version: u32,
    files: HashMap<PathBuf, Known>,
}

/// What is known about a file. It counts as long as size and date are the same.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
struct Known {
    size: u64,
    /// Nanoseconds since 1970.
    date: u64,
    source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    titles: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    players: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    land: Option<Land>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sea: Option<bool>,
    #[serde(default, skip_serializing_if = "is_false")]
    single_player: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    coop: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    asks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    needs: Option<String>,
    /// Why it cannot be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    broken: Option<String>,
}

fn is_false(b: &bool) -> bool {
    !b
}

fn read_cache(folder: Option<&Path>) -> HashMap<PathBuf, Known> {
    let Some(text) = folder.and_then(|f| std::fs::read(f.join(CACHE_FILE)).ok()) else { return HashMap::new() };
    // A damaged or older file only costs the time to read the maps again.
    let cache: Cache = serde_json::from_slice(&text).unwrap_or_default();
    if cache.version == CACHE_VERSION { cache.files } else { HashMap::new() }
}

fn write_cache(folder: Option<&Path>, files: HashMap<PathBuf, Known>) {
    let Some(folder) = folder else { return };
    // Names that are no text cannot be in the file; those maps are read anew.
    let files = files.into_iter().filter(|(p, _)| p.to_str().is_some()).collect();
    let write = || {
        std::fs::create_dir_all(folder)?;
        let text = serde_json::to_vec(&Cache { version: CACHE_VERSION, files })?;
        wusel_files::replace(&folder.join(CACHE_FILE), &text)
    };
    if let Err(e) = write() {
        log::warn!("{}: {e}", folder.display());
    }
}

// ---- the thread ----

/// More maps than this are not read.
const MAX_FILES: usize = 20_000;
/// Folders in folders; also ends a circle of links.
const MAX_DEPTH: usize = 12;
/// So many maps are handed over at once.
const BATCH: usize = 32;

struct File {
    path: PathBuf,
    size: u64,
    date: u64,
    own: bool,
}

impl File {
    fn new(path: PathBuf, about: &std::fs::Metadata, own: bool) -> File {
        let date = about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        File { path, size: about.len(), date: date.map_or(0, |d| d.as_nanos() as u64), own }
    }

    fn of(path: PathBuf, own: bool) -> Option<File> {
        let about = path.metadata().ok()?;
        Some(File::new(path, &about, own))
    }
}

/// Maps of other copies of a game. What the player has thrown away in the one in use is not among them.
fn lent_maps(game: GameId) -> Vec<lends::Map> {
    let gone = wusel_match::files::folder(game).map(|f| wusel_files::carry::away(&f)).unwrap_or_default();
    let mut all = lends::maps(game);
    all.retain(|m| !m.own || !m.path.file_name().is_some_and(|n| gone.has(&Path::new(m.folder).join(n), &m.path)));
    all
}

fn run(request: &Request, send: &Sender<Event>, stop: &AtomicBool) {
    let begin = Instant::now();
    let stopped = || stop.load(Ordering::Relaxed);
    // (whoever names the folders wants these and no others)
    let (games, lent) = match &request.games {
        Some(games) => (games.clone(), Vec::new()),
        None => {
            let games = GameId::ALL.into_iter().filter_map(|g| Some((g, wusel_match::files::folder(g)?))).collect();
            (games, GameId::ALL.into_iter().flat_map(lent_maps).collect())
        }
    };
    let mut places = Vec::new();
    let mut names = HashMap::new();
    for (game, folder) in &games {
        let mut files = Files::new(folder);
        places.extend(folders(*game, &mut files));
        if *game == GameId::S2 {
            names = S2Texts::new(request.language).map_names(&mut files);
        }
    }
    places.extend(request.own_folders.iter().map(|f| (f.clone(), true)));
    let mut without_files: Vec<MapEntry> = games.iter().map(|(g, _)| random_maps(*g)).collect();
    if games.iter().any(|(g, _)| *g == GameId::S1) {
        without_files.extend(crate::worlds::list());
    }
    if send.send(Event::Maps(without_files)).is_err() {
        return;
    }

    let endings: Vec<&str> = request.formats.iter().flat_map(|f| f.endings).copied().collect();
    let mut files = Vec::new();
    let mut seen: HashSet<PathBuf> = request.without.iter().filter_map(|f| f.canonicalize().ok()).collect();
    for (folder, own) in &places {
        collect(folder, *own, &endings, 0, &mut seen, &mut files);
    }
    files.extend(lent.into_iter().filter_map(|m| File::of(m.path, m.own)));
    without_copies(&mut files);

    // (reading the texts of the game takes a moment: once, if a map asks for one)
    let iv = OnceCell::new();
    let word = |key: &str| {
        let at = games.iter().find(|(g, _)| *g == GameId::S4).map(|(_, folder)| folder);
        iv.get_or_init(|| Some(S4Texts::open(&mut Files::new(at?), request.language))).as_ref()?.get(key)
    };

    let before = read_cache(request.cache.as_deref());
    let mut now: HashMap<PathBuf, Known> = HashMap::new();
    let mut stats = Stats { files: files.len(), ..Stats::default() };
    let mut batch = Vec::new();
    let mut changed = files.len() != before.len();
    for f in &files {
        if stopped() {
            return;
        }
        let known = before.get(&f.path).filter(|k| (k.size, k.date) == (f.size, f.date));
        stats.known += known.is_some() as usize;
        changed |= known.is_none();
        let k = match known {
            Some(k) => k.clone(),
            None => match read(f, &request.formats) {
                Some(k) => k,
                // some other file with the same ending
                None => continue,
            },
        };
        match &k.broken {
            Some(why) => _ = send.send(Event::Broken(f.path.clone(), why.clone())),
            None => batch.extend(entry(f, &k, &request.formats, &names, &word)),
        }
        now.insert(f.path.clone(), k);
        if batch.len() >= BATCH {
            _ = send.send(Event::Maps(std::mem::take(&mut batch)));
        }
    }
    _ = send.send(Event::Maps(batch));
    _ = send.send(Event::Listed);
    stats.listed = begin.elapsed();

    let open: Vec<&File> =
        files.iter().filter(|f| now.get(&f.path).is_some_and(|k| (k.land.is_none() || k.sea.is_none()) && k.broken.is_none())).collect();
    let lands = lands(&open, &request.formats, send, stop);
    changed |= !lands.is_empty();
    for (path, land, sea) in lands {
        if let Some(k) = now.get_mut(&path) {
            (k.land, k.sea) = (k.land.or(Some(land)), Some(sea));
        }
    }
    // what was found so far is worth keeping even if nobody wants the rest
    if changed {
        write_cache(request.cache.as_deref(), now);
    }
    stats.finished = begin.elapsed();
    _ = send.send(Event::Done(stats));
}

/// Finds the files with the right endings, in order of their names.
fn collect(folder: &Path, own: bool, endings: &[&str], depth: usize, seen: &mut HashSet<PathBuf>, out: &mut Vec<File>) {
    // the same folder can be given twice, or lie in another one
    let real = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    if depth > MAX_DEPTH || !seen.insert(real) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        let ending = path.extension().and_then(|e| e.to_str()).map(str::to_lowercase);
        let named_so = ending.is_some_and(|e| endings.contains(&e.as_str()));
        let Ok(about) = path.metadata() else { continue };
        if named_so {
            if out.len() < MAX_FILES {
                out.push(File::new(path, &about, own));
            }
        } else if about.is_dir() {
            collect(&path, own, endings, depth + 1, seen, out);
        }
    }
}

/// The map editor saves a map in its own file, and on request in one for the original game beside
/// it: of the two only the one that was written last is in the list.
fn without_copies(files: &mut Vec<File>) {
    let own: HashMap<PathBuf, u64> = files.iter().filter(|f| is_own(&f.path)).map(|f| (f.path.with_extension(""), f.date)).collect();
    let mut newer = HashSet::new();
    files.retain(|f| {
        let name = f.path.with_extension("");
        match own.get(&name) {
            Some(date) if !is_own(&f.path) => {
                let is_newer = f.date > *date;
                if is_newer {
                    newer.insert(name);
                }
                is_newer
            }
            _ => true,
        }
    });
    files.retain(|f| !is_own(&f.path) || !newer.contains(&f.path.with_extension("")));
}

fn read(f: &File, formats: &[Format]) -> Option<Known> {
    let format = format_of(&f.path, formats)?;
    let (head, broken) = match (format.head)(&f.path) {
        Ok(h) => (h, None),
        Err(e) => {
            log::info!("{}: {e}", f.path.display());
            (Head::default(), Some(e))
        }
    };
    Some(Known {
        size: f.size,
        date: f.date,
        source: format.source.to_string(),
        name: head.name,
        titles: head.titles,
        author: head.author,
        width: head.width,
        height: head.height,
        players: head.players,
        land: head.land,
        sea: None,
        single_player: head.single_player,
        coop: head.coop,
        asks: head.asks,
        needs: head.needs,
        broken,
    })
}

/// What else than `name`, which the lists show, a map is called.
fn titles(k: &Known, path: &Path, name: &str, word: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let said = |t: &String| match s4_key(t) {
        Some(key) => s4_title(&word(&key)?),
        None => Some(plain(t)),
    };
    // (a match on a map without a title is called as its file)
    let file = path.file_stem().map(|s| plain(&s.to_string_lossy()));
    let mut all: Vec<String> = k.name.iter().chain(&k.titles).filter_map(said).chain(file).filter(|t| t != name).collect();
    all.dedup();
    all
}

/// `word`: one of the texts of Settlers IV.
fn entry(f: &File, k: &Known, formats: &[Format], names: &HashMap<String, String>, word: &dyn Fn(&str) -> Option<String>) -> Option<MapEntry> {
    let name = display_name(k.name.as_deref(), &f.path, names);
    Some(MapEntry {
        game: formats.iter().find(|x| x.source == k.source)?.game,
        source: k.source.clone(),
        titles: titles(k, &f.path, &name, word),
        name: Text::Game(name),
        what: What::File(f.path.clone()),
        author: k.author.clone(),
        width: k.width,
        height: k.height,
        players: k.players,
        land: k.land,
        sea: k.sea,
        single_player: k.single_player,
        coop: k.coop,
        asks: k.asks,
        needs: k.needs.clone(),
        new_world: k.needs.as_deref() == Some("s4:new-world"),
        own: f.own,
    })
}

/// The land of maps that do not tell it at their beginning, and whether it has a sea. A few threads, but
/// not all of the computer: the menu is running meanwhile.
fn lands(files: &[&File], formats: &[Format], send: &Sender<Event>, stop: &AtomicBool) -> Vec<(PathBuf, Land, bool)> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 3).clamp(1, 3);
    let next = AtomicUsize::new(0);
    let all = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..threads.min(files.len()) {
            let (next, all, send) = (&next, &all, send.clone());
            scope.spawn(move || {
                while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let ground = format_of(&f.path, formats).map(|x| (x.ground)(&f.path, false));
                    match ground {
                        Some(Ok(g)) => {
                            let land = (f.path.clone(), g.land(), g.sea());
                            _ = send.send(Event::Land(vec![land.clone()]));
                            all.lock().unwrap_or_else(|e| e.into_inner()).push(land);
                        }
                        Some(Err(e)) => log::info!("{}: {e}", f.path.display()),
                        None => {}
                    }
                }
            });
        }
    });
    all.into_inner().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_map_is_called() {
        let word = |key: &str| (key == "MAP_A_DESC").then(|| "Two\n Rivers@Hold the ford@…".to_string());
        let of = |name: Option<&str>, titles: &[&str], path: &str, shown: &str| {
            let k = Known { name: name.map(Into::into), titles: titles.iter().map(|t| t.to_string()).collect(), ..serde_json::from_str(r#"{"size": 1, "date": 1, "source": "s4"}"#).unwrap() };
            super::titles(&k, Path::new(path), shown, &word)
        };
        assert_eq!(of(None, &["$MAP_A$"], "/m/Zweistrom.map", "Zweistrom"), ["Two Rivers"], "by the game's own text");
        assert_eq!(of(None, &["$MAP_B$"], "/m/Zweistrom.map", "Zweistrom"), [""; 0], "it has no such text");
        assert_eq!(of(None, &["Zwei Flüsse", "Two Rivers"], "/m/two_rivers.map", "two rivers"), ["Zwei Flüsse", "Two Rivers", "two_rivers"]);
        assert_eq!(of(Some("The Ring"), &[], "/m/KARTE05.WLD", "Der Ring"), ["The Ring", "KARTE05"]);
    }
}

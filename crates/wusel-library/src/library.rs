// SPDX-License-Identifier: GPL-3.0-or-later

//! The library as the interface sees it: ask as often as you like, nothing
//! here waits for the disk or the network.

use crate::collections::{Collection, Copies};
use crate::download::{self, Stop, Want, Watch};
use crate::entry::{Entry, Get, Index, Kind};
use crate::error::{Error, Result};
use crate::http::Client;
use crate::index::{OWN, Trust};
use crate::preview::{self, Key as PictureKey, Pictures, Preview};
use crate::sign::Key;
use crate::hand::{self, Candidate, Got, Hand, Order};
use crate::kept::{self, Kept};
use crate::known::{self, Sort};
use crate::recognise::Graphics;
use crate::store::{Check, Content, Folders, Installed};
use crate::unpack::{self, Limits, Unpacked};
use crate::update::{ListAddress, Lists, Sketches};
use crate::there::{self, There};
use crate::widelands::{self, Data};
use crate::{address, campaign, facts, store};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use wusel_catalog::{Campaign, Language};
use wusel_match::GameId;

#[derive(Clone)]
pub struct Config {
    pub folders: Folders,
    /// `None`: no network, only the list that came with the game.
    pub list: Option<ListAddress>,
    /// Collections with an index of their own, read from where they are.
    pub collections: Vec<Collection>,
    /// Who may sign the list.
    pub keys: Vec<Key>,
    /// `index.json.gz` and `sketches.json.gz` as they were at the release.
    pub built_in: (Cow<'static, [u8]>, Cow<'static, [u8]>),
    pub trust: Trust,
    pub check: Check,
    /// The same for collections of thousands: only what stands at the
    /// beginning of a map.
    pub glance: Check,
    /// The name we give to web sites. Nothing about the player belongs here.
    pub client_name: String,
    /// Where the player says Widelands' data is; see [`widelands::VARIABLE`].
    pub widelands_given: Vec<PathBuf>,
    /// Where an installed Widelands may be.
    pub widelands_programs: Vec<PathBuf>,
}

impl Config {
    /// `save`: the player's folder for this game.
    pub fn new(save: &Path) -> Config {
        Config {
            folders: Folders { maps: save.join("library"), data: save.join("data"), games: None },
            list: None,
            collections: Vec::new(),
            keys: Vec::new(),
            built_in: (
                Cow::Borrowed(include_bytes!("../built-in/index.json.gz")),
                Cow::Borrowed(include_bytes!("../built-in/sketches.json.gz")),
            ),
            trust: Trust::Published,
            check: Arc::new(facts::read),
            glance: Arc::new(facts::glance),
            client_name: "wusel-engine".into(),
            widelands_given: widelands::given(),
            widelands_programs: widelands::program_folders(),
        }
    }
}

/// How the list itself is.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ListStatus {
    /// It can be shown: the last good one, or the one of the release.
    pub ready: bool,
    /// The server is being asked for a newer one.
    pub refreshing: bool,
    /// When the server was asked last, in seconds since 1970.
    pub checked: Option<u64>,
    /// Why that did not work. The list we have stays in use: show a small
    /// note, not an empty page.
    pub problem: Option<Error>,
}

/// What the interface shows for an entry.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Nobody by that name.
    Unknown,
    /// No address: "open page", then "add a file".
    OnlyOnPage,
    Available,
    /// In line behind others from the same site.
    Waiting,
    /// Bytes.
    Loading { done: u64, total: u64 },
    Paused { done: u64, total: u64 },
    /// Bytes.
    Unpacking { done: u64, total: u64 },
    Checking,
    Installed,
    /// Installed, and there is a newer version.
    Update,
    /// On this computer anyway: the data of a free game, or the very same map
    /// file, also under another name ([`Library::compare`]).
    AlreadyThere(PathBuf),
    /// The site has been away for a while; the page link may help.
    Offline,
    /// Ask with `Library::is_installed` if an older version still works.
    Failed(Error),
}

/// Which versions to remove.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Versions {
    All,
    /// Only those that a newer one has replaced.
    Old,
}

/// What became of a file the player added.
#[derive(Debug, Clone, PartialEq)]
pub struct Added {
    pub path: PathBuf,
    pub result: std::result::Result<Got, Error>,
}

/// Something of a source that is here.
#[derive(Debug, Clone, PartialEq)]
pub struct Holding {
    /// For [`Library::forget`].
    pub id: String,
    /// Id of the known source, or [`OWN`].
    pub source: String,
    pub title: String,
    pub kind: Sort,
    /// Of pictures: which.
    pub graphics: Option<Graphics>,
    /// Of sounds: a SoundFont, not recordings.
    pub instruments: bool,
    /// `s1` … `wl`; empty for nothing.
    pub game: String,
    pub folder: PathBuf,
    /// The player's own folder; else a copy of ours.
    pub watched: bool,
    /// The folder is not there now: a stick that is not plugged in.
    pub gone: bool,
    pub maps: usize,
    /// 0: not counted.
    pub bytes: u64,
    /// Seconds since 1970.
    pub since: u64,
    /// The player says its maps are a campaign.
    pub campaign: bool,
    /// It is loaded from the list, not handed over.
    pub loaded: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Entry(String),
    Hand(Order),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Waiting,
    Loading,
    Unpacking,
    Checking,
}

struct Job {
    number: u64,
    what: What,
    /// One at a time from each; empty for the player's own files.
    host: String,
    stage: Stage,
    running: bool,
    stop: Arc<Stop>,
    done: Arc<(AtomicU64, AtomicU64)>,
}

#[derive(Default)]
struct Inner {
    /// Our own list, and what the collections say; `index` is all of it.
    own: Arc<Index>,
    collected: BTreeMap<String, Vec<Entry>>,
    /// Only the collections for these games count; `None`: all.
    collect: Option<Vec<GameId>>,
    index: Arc<Index>,
    by_id: Arc<HashMap<String, usize>>,
    sketches: Arc<Sketches>,
    status: ListStatus,
    /// Asked for before the list was open.
    refresh_wanted: Option<bool>,
    installed: Arc<Vec<Installed>>,
    kept: Kept,
    widelands: Arc<Vec<Data>>,
    /// Maps by their hash: those in our folders, and all on this computer that
    /// [`Library::compare`] was asked about.
    taken: There,
    there: Arc<There>,
    comparing: bool,
    /// Asked for while the last question is not answered yet.
    compare_next: Option<Vec<PathBuf>>,
    jobs: Vec<Job>,
    next_job: u64,
    failed: HashMap<String, Error>,
    /// What is to be removed, and whether somebody is at it.
    going: Vec<Installed>,
    removing: bool,
    added: VecDeque<Added>,
    pictures: Pictures,
}

struct Shared {
    config: Config,
    client: Client,
    /// Held only for moments, never while something is read or loaded.
    inner: Mutex<Inner>,
    /// Held while the file with the player's choices is written.
    writing: Mutex<()>,
    /// Held while the disk is looked at: an older look never comes after a newer one.
    looking: Mutex<()>,
    changes: AtomicU64,
}

pub struct Library {
    shared: Arc<Shared>,
    seen: u64,
}

/// Downloads at the same time, from different sites.
const AT_ONCE: usize = 3;

impl Library {
    /// Opens the list and looks at what is installed in the background. The
    /// network is not touched before [`Library::refresh`].
    pub fn start(config: Config) -> Library {
        let client = Client::new(&config.client_name);
        let shared = Arc::new(Shared { config, client, inner: Mutex::default(), writing: Mutex::default(), looking: Mutex::default(), changes: AtomicU64::new(0) });
        shared.spawn("library", Shared::open);
        Library { shared, seen: 0 }
    }

    /// Once per frame: true if something changed since the last time.
    pub fn poll(&mut self) -> bool {
        let now = self.shared.changes.load(Ordering::Acquire);
        std::mem::replace(&mut self.seen, now) != now
    }

    /// Call it when the player opens the list. Asks the server at most once a
    /// day; `at_once`: the player pressed the button.
    pub fn refresh(&self, at_once: bool) {
        let mut inner = self.shared.lock();
        if !inner.status.ready {
            inner.refresh_wanted = Some(at_once || inner.refresh_wanted == Some(true));
        } else if !inner.status.refreshing && self.shared.config.asks_somebody() {
            inner.status.refreshing = true;
            drop(inner);
            self.shared.spawn("library list", move |s| s.refresh(at_once));
        }
    }

    pub fn status(&self) -> ListStatus {
        self.shared.lock().status.clone()
    }

    pub fn index(&self) -> Arc<Index> {
        self.shared.lock().index.clone()
    }

    /// The entry in the list, or the one an installed map came with.
    pub fn entry(&self, id: &str) -> Option<Entry> {
        let inner = self.shared.lock();
        let installed = || inner.installed.iter().find(|i| i.entry.id == id).map(|i| i.entry.clone());
        inner.entry(id).cloned().or_else(installed)
    }

    pub fn installed(&self) -> Arc<Vec<Installed>> {
        self.shared.lock().installed.clone()
    }

    pub fn is_installed(&self, id: &str) -> bool {
        let inner = self.shared.lock();
        let id = inner.entry(id).map_or(id, |e| &e.id);
        inner.installed.iter().any(|i| i.entry.id == id)
    }

    /// The installed entry a map file belongs to, for title and credits in
    /// other lists.
    pub fn of_map(&self, path: &Path) -> Option<Installed> {
        self.shared.lock().installed.iter().find(|i| path.starts_with(&i.folder)).cloned()
    }

    /// Whose collections count from now on; at first all of them. Nobody else's
    /// index is asked for.
    pub fn collect_for(&self, games: Vec<GameId>) {
        let mut inner = self.shared.lock();
        if inner.collect.as_ref() != Some(&games) {
            inner.collect = Some(games);
            self.shared.join(&mut inner);
            drop(inner);
            self.shared.changed();
        }
    }

    /// The maps on this computer, from wherever: entries that are the very same
    /// file become [`State::AlreadyThere`]. Reads new files in the background
    /// and remembers what it has read.
    pub fn compare(&self, maps: Vec<PathBuf>) {
        let mut inner = self.shared.lock();
        inner.compare_next = Some(maps);
        if !std::mem::replace(&mut inner.comparing, true) {
            drop(inner);
            self.shared.spawn("library files", Shared::compare);
        }
    }

    /// Folders for `wusel_catalog::Request::own_folders`.
    pub fn map_folders(&self) -> Vec<PathBuf> {
        self.map_places().0
    }

    /// Where Widelands' data is, the best first.
    pub fn widelands(&self) -> Arc<Vec<Data>> {
        self.shared.lock().widelands.clone()
    }

    pub fn state(&self, id: &str) -> State {
        self.shared.lock().state(id)
    }

    /// Loads an entry and what it needs from the list; for a campaign of
    /// single maps, all of them. Also after a pause or a failure. False if
    /// there is nothing to load.
    pub fn download(&self, id: &str) -> bool {
        let mut inner = self.shared.lock();
        let mut any = false;
        for id in inner.with_parts(id) {
            any |= inner.queue(&id);
        }
        drop(inner);
        self.shared.changed();
        self.shared.start_jobs();
        any
    }

    /// Whether something is being loaded or waits for it.
    pub fn is_loading(&self) -> bool {
        self.shared.lock().jobs.iter().any(|j| !j.stop.is_paused())
    }

    /// Keeps what has arrived; [`Library::download`] goes on.
    pub fn pause(&self, id: &str) {
        let inner = self.shared.lock();
        for id in inner.with_parts(id) {
            inner.jobs.iter().filter(|j| j.is(&id)).for_each(|j| j.stop.pause());
        }
        drop(inner);
        self.shared.changed();
    }

    pub fn cancel(&self, id: &str) {
        let mut inner = self.shared.lock();
        let mut parts = Vec::new();
        for id in inner.with_parts(id) {
            let inner = &mut *inner;
            inner.failed.remove(&id);
            inner.jobs.iter().filter(|j| j.is(&id)).for_each(|j| j.stop.cancel());
            if inner.jobs.iter().any(|j| j.is(&id) && !j.running) {
                parts.extend(inner.entry(&id).cloned());
                inner.jobs.retain(|j| !j.is(&id) || j.running);
            }
        }
        drop(inner);
        self.shared.changed();
        if !parts.is_empty() {
            self.shared.spawn("library", move |s| parts.iter().for_each(|e| s.forget_parts(e)));
        }
    }

    /// Of a campaign of single maps, all of them.
    pub fn remove(&self, id: &str, which: Versions) {
        let mut inner = self.shared.lock();
        let mut ids: Vec<String> = vec![id.to_string()];
        ids.extend(inner.entry(id).into_iter().flat_map(|e| e.missions.iter().filter_map(|m| m.map.clone())));
        let of = |i: &&Installed| ids.contains(&i.entry.id);
        let current = |i: &Installed| inner.current(&i.entry.id) == Some(&i.version);
        let gone: Vec<Installed> =
            inner.installed.iter().filter(of).filter(|i| which == Versions::All || !current(i)).cloned().collect();
        inner.going.extend(gone);
        // (hundreds of maps of one source go one after the other, and the disk is looked at after many of them)
        if !std::mem::replace(&mut inner.removing, true) {
            drop(inner);
            self.shared.spawn("library", Shared::remove_all);
        }
    }

    /// Somebody else has changed what is installed.
    pub fn look_again(&self) {
        self.shared.spawn("library", |s| {
            s.look_at_disk();
            s.changed();
        });
    }

    /// A map, an archive or a folder the player loaded with a browser or got
    /// from a friend. The answer comes with [`Library::take_added`].
    pub fn add_file(&self, path: PathBuf) {
        self.hand_over(Order { path, ..Order::default() });
    }

    /// The same with what the player said about it. Pressed twice it is still one file.
    pub fn hand_over(&self, order: Order) {
        let mut inner = self.shared.lock();
        if inner.jobs.iter().any(|j| !j.stop.is_cancelled() && matches!(&j.what, What::Hand(o) if *o == order)) {
            return;
        }
        inner.push(What::Hand(order), String::new());
        drop(inner);
        self.shared.changed();
        self.shared.start_jobs();
    }

    pub fn take_added(&self) -> Option<Added> {
        self.shared.lock().added.pop_front()
    }

    /// What is being taken over: the paths, and how far they are together.
    pub fn handing(&self) -> Option<(Vec<PathBuf>, f32)> {
        let inner = self.shared.lock();
        let of = |j: &Job| if let What::Hand(o) = &j.what { Some((o.path.clone(), j.part())) } else { None };
        let (paths, parts): (Vec<_>, Vec<f32>) = inner.jobs.iter().filter_map(of).unzip();
        (!paths.is_empty()).then(|| (paths, parts.iter().sum::<f32>() / parts.len() as f32))
    }

    pub fn stop_handing(&self) {
        let mut inner = self.shared.lock();
        let of = |j: &Job| matches!(j.what, What::Hand(_));
        inner.jobs.iter().filter(|j| of(j)).for_each(|j| j.stop.cancel());
        inner.jobs.retain(|j| !of(j) || j.running);
        drop(inner);
        self.shared.changed();
    }

    /// Everything of all sources that is here, also what is switched off.
    pub fn holdings(&self) -> Vec<Holding> {
        self.shared.lock().holdings()
    }

    pub fn is_on(&self, source: &str) -> bool {
        self.shared.lock().kept.is_on(source)
    }

    /// Maps, campaigns and graphics of a source that is off stay on the disk
    /// and are seen nowhere.
    pub fn switch(&self, source: &str, on: bool) {
        let source = source.to_string();
        self.shared.keep(move |k| if on { _ = k.off.remove(&source) } else { _ = k.off.insert(source) });
    }

    /// The maps of a pack belong together and are played in order.
    pub fn is_campaign(&self, holding: &str, yes: bool) {
        let id = holding.to_string();
        self.shared.keep(move |k| if yes { _ = k.campaigns.insert(id) } else { _ = k.campaigns.remove(&id) });
    }

    /// Of a watched folder only that we know it; else our copy is deleted.
    pub fn forget(&self, holding: &str) {
        let inner = self.shared.lock();
        let Some(h) = inner.holdings().into_iter().find(|h| h.id == holding) else { return };
        drop(inner);
        if h.watched {
            self.shared.keep(move |k| k.watched.retain(|w| w.folder != h.folder));
        } else {
            self.remove(holding, Versions::All);
        }
    }

    /// Is what somebody has downloaded here already?
    pub fn has(&self, c: &Candidate) -> bool {
        let inner = self.shared.lock();
        inner.installed.iter().any(|i| match &*c.number {
            "" => i.watched && i.folder == c.path,
            n => i.entry.known.iter().any(|k| k == n) || i.maps.iter().any(|m| m.sha256 == n),
        })
    }

    /// Folders with graphics in place of a game's own, or for its view in 3D, the newest first.
    pub fn graphics(&self, which: Graphics) -> Vec<PathBuf> {
        self.those(|h| h.graphics == Some(which))
    }

    /// Folders with recordings to be played in place of a game's own music, the newest first.
    pub fn music(&self, game: GameId) -> Vec<PathBuf> {
        let game = facts::game_name(game);
        self.those(|h| h.kind == Sort::Sounds && h.game == game && !h.instruments)
    }

    /// Folders with a SoundFont for the notes of the games, the newest first.
    pub fn instruments(&self) -> Vec<PathBuf> {
        self.those(|h| h.instruments)
    }

    fn those(&self, fits: impl Fn(&Holding) -> bool) -> Vec<PathBuf> {
        let mut all = self.shared.lock().holdings();
        all.retain(|h| fits(h) && !h.gone && self.is_on(&h.source));
        all.sort_by_key(|h| std::cmp::Reverse(h.since));
        all.into_iter().map(|h| h.folder).collect()
    }

    /// Folders for `wusel_catalog::Request`: where to look, and what in them
    /// to leave out.
    pub fn map_places(&self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        kept::places(&self.shared.config.folders, &self.shared.lock().kept)
    }

    /// A picture that fits into this size: of the installed map, else from
    /// the sketch, all in the same colours. Of a campaign: its first map.
    pub fn preview(&self, id: &str, width: u32, height: u32) -> Preview {
        self.picture(id, 0, width, height)
    }

    /// Whether there is anything to make a preview from.
    pub fn has_preview(&self, id: &str) -> bool {
        self.shared.lock().picture_source(id, 0).is_some()
    }

    /// 0: the preview; from 1: one of [`Entry::pictures`].
    pub fn picture(&self, id: &str, number: usize, width: u32, height: u32) -> Preview {
        let mut inner = self.shared.lock();
        let key = PictureKey { id: id.into(), number, width, height };
        if let Some(p) = inner.pictures.get(&key) {
            return p;
        }
        if inner.picture_source(id, number).is_none() {
            return Preview::Missing;
        }
        inner.pictures.wish(key);
        if !std::mem::replace(&mut inner.pictures.drawing, true) {
            drop(inner);
            self.shared.spawn("library pictures", Shared::draw);
        }
        Preview::Drawing
    }

    /// The campaigns of the list and those the player added, also those with
    /// missing maps, but none of which we know only the page. `games`: what is
    /// installed.
    pub fn campaigns(&self, language: Language, games: &[GameId]) -> Vec<Campaign> {
        let inner = self.shared.lock();
        let installed = |id: &str| inner.best(id);
        let map_of = |id: &str| installed(id).and_then(|i| Some(i.path(i.maps.first()?)));
        let mut out: Vec<Campaign> = Vec::new();
        let mut add = |entry: &Entry, i: Option<&Installed>| {
            let made = campaign::campaign(entry, i, map_of, language, games);
            out.extend(made.filter(|c| out.iter().all(|o| o.id != c.id)));
        };
        inner.index.entries.iter().filter(|e| e.kind == Kind::Campaign).for_each(|e| add(e, installed(&e.id)));
        inner.installed.iter().filter(|i| !i.entry.missions.is_empty()).for_each(|i| add(&i.entry, Some(i)));
        let here: Vec<&Installed> = inner.installed.iter().filter(|i| inner.kept.is_on(source_of(&i.entry))).collect();
        for c in campaign::of_maps(&here, &inner.kept, language, games) {
            if out.iter().all(|o| o.id != c.id) {
                out.push(c);
            }
        }
        out
    }
}

impl Drop for Library {
    /// Running downloads stop and go on the next time.
    fn drop(&mut self) {
        self.shared.lock().jobs.iter().for_each(|j| j.stop.pause());
    }
}

impl Job {
    /// A cancelled one is as good as gone.
    fn is(&self, id: &str) -> bool {
        matches!(&self.what, What::Entry(e) if e == id) && !self.stop.is_cancelled()
    }

    fn part(&self) -> f32 {
        let (done, all) = (self.done.0.load(Ordering::Relaxed), self.done.1.load(Ordering::Relaxed));
        if self.stage == Stage::Checking { 0.95 } else { 0.9 * done as f32 / all.max(1) as f32 }
    }
}

impl Config {
    fn asks_somebody(&self) -> bool {
        self.list.is_some() || !self.collections.is_empty()
    }
}

impl Inner {
    fn collects(&self, c: &Collection) -> bool {
        self.collect.as_ref().is_none_or(|games| games.iter().any(|g| facts::game_name(*g) == c.game))
    }

    /// The very same map on this computer, whatever it is called there.
    fn file_of(&self, entry: &Entry) -> Option<&PathBuf> {
        let hashes = entry.get.iter().map(|g| &g.sha256).chain(&entry.known).filter(|_| entry.kind == Kind::Map);
        hashes.into_iter().find_map(|h| self.taken.get(h).or_else(|| self.there.get(h)))
    }

    fn entry(&self, id: &str) -> Option<&Entry> {
        self.index.entries.get(*self.by_id.get(id)?)
    }

    fn holdings(&self) -> Vec<Holding> {
        let copies = self.installed.iter().map(|i| {
            let source = source_of(&i.entry);
            let is = |what: &str| i.entry.unlocks.iter().any(|u| u.what == what);
            let graphics = i.entry.unlocks.iter().find_map(|u| Graphics::of(&u.what, &i.entry.game));
            Holding {
                id: i.entry.id.clone(),
                source: source.into(),
                title: i.entry.title.show(Language::English).into(),
                kind: match known::find(source).map(|k| k.kind) {
                    _ if graphics.is_some() || i.entry.kind == Kind::Pictures => Sort::Pictures,
                    _ if is(kept::MUSIC) || is(kept::INSTRUMENTS) => Sort::Sounds,
                    Some(k) if !matches!(k, Sort::Pictures | Sort::Sounds) => k,
                    _ if i.entry.kind == Kind::Campaign => Sort::Campaign,
                    _ if matches!(i.entry.kind, Kind::Data | Kind::AddOn) => Sort::AddOns,
                    _ => Sort::Maps,
                },
                graphics,
                instruments: is(kept::INSTRUMENTS),
                game: i.entry.game.clone(),
                folder: i.folder.clone(),
                watched: i.watched,
                gone: i.watched && !i.folder.is_dir(),
                maps: i.maps.len(),
                bytes: i.bytes,
                since: i.installed,
                campaign: self.kept.campaigns.contains(&i.entry.id),
                loaded: i.entry.get.is_some(),
            }
        });
        let kind = |w: &kept::Watched| match &*w.what {
            kept::GRAPHICS | kept::MODELS | kept::NATURE | kept::DRAWINGS => Some(Sort::Pictures),
            kept::MUSIC | kept::INSTRUMENTS => Some(Sort::Sounds),
            _ => None,
        };
        let others = self.kept.watched.iter().filter_map(|w| Some((w, kind(w)?))).map(|(w, kind)| Holding {
            id: w.folder.to_string_lossy().into_owned(),
            source: w.source.clone(),
            title: w.folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            kind,
            graphics: Graphics::of(&w.what, &w.game),
            instruments: w.what == kept::INSTRUMENTS,
            game: w.game.clone(),
            folder: w.folder.clone(),
            watched: true,
            gone: !w.folder.is_dir(),
            maps: 0,
            bytes: 0,
            since: w.added,
            campaign: false,
            loaded: false,
        });
        copies.chain(others).collect()
    }

    /// The version the list has now, or the newest installed one.
    fn best(&self, id: &str) -> Option<&Installed> {
        let id = self.entry(id).map_or(id, |e| &e.id);
        let current = self.current(id);
        let all = || self.installed.iter().filter(|i| i.entry.id == id);
        all().find(|i| Some(&i.version) == current).or_else(|| all().max_by_key(|i| i.installed))
    }

    /// The folder name of the version to play: that of the list if it is
    /// there, else the one installed last.
    fn current(&self, id: &str) -> Option<&String> {
        let wanted = self.entry(id).filter(|e| e.get.is_some()).map(Entry::version_name);
        let mut of_id: Vec<&Installed> = self.installed.iter().filter(|i| i.entry.id == id).collect();
        of_id.sort_by_key(|i| (Some(&i.version) == wanted.as_ref(), i.installed));
        of_id.last().map(|i| &i.version)
    }

    /// An entry, the entries it needs and the maps of a campaign.
    fn with_parts(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut open = vec![id.to_string()];
        while let Some(id) = open.pop() {
            let Some(e) = self.entry(&id) else { continue };
            if out.contains(&e.id) || out.len() >= 500 {
                continue;
            }
            out.push(e.id.clone());
            open.extend(e.missions.iter().rev().filter_map(|m| m.map.clone()));
            open.extend(e.needs.iter().filter(|n| n.contains('/')).cloned());
        }
        out
    }

    fn push(&mut self, what: What, host: String) {
        self.next_job += 1;
        let (stop, done) = Default::default();
        self.jobs.push(Job { number: self.next_job, what, host, stage: Stage::Waiting, running: false, stop, done });
    }

    fn queue(&mut self, id: &str) -> bool {
        let Some(entry) = self.entry(id) else { return false };
        let (Some(get), version) = (&entry.get, entry.version_name()) else { return false };
        let Some(host) = address::host(&get.url) else { return false };
        if self.installed.iter().any(|i| i.entry.id == id && i.version == version) {
            return false;
        }
        self.failed.remove(id);
        match self.jobs.iter_mut().find(|j| j.is(id)) {
            Some(job) => job.stop.go_on(),
            None => self.push(What::Entry(id.into()), host),
        }
        true
    }

    fn state(&self, id: &str) -> State {
        let Some(entry) = self.entry(id) else {
            return if self.installed.iter().any(|i| i.entry.id == id) { State::Installed } else { State::Unknown };
        };
        let own = self.own_state(entry);
        let maps: Vec<&str> = entry.missions.iter().filter_map(|m| m.map.as_deref()).collect();
        if maps.is_empty() || own != State::OnlyOnPage {
            return own;
        }
        // a campaign of single maps is as far as they are together
        let states: Vec<State> = maps.iter().filter_map(|id| self.entry(id)).map(|e| self.own_state(e)).collect();
        together(&states)
    }

    fn own_state(&self, entry: &Entry) -> State {
        if let Some(job) = self.jobs.iter().find(|j| j.is(&entry.id)) {
            let (done, total) = (job.done.0.load(Ordering::Relaxed), job.done.1.load(Ordering::Relaxed));
            return match job.stage {
                _ if job.stop.is_paused() => State::Paused { done, total },
                Stage::Waiting => State::Waiting,
                Stage::Loading => State::Loading { done, total },
                Stage::Unpacking => State::Unpacking { done, total },
                Stage::Checking => State::Checking,
            };
        }
        if let Some(e) = self.failed.get(&entry.id) {
            return State::Failed(e.clone());
        }
        let mut versions = self.installed.iter().filter(|i| i.entry.id == entry.id).peekable();
        if versions.peek().is_some() {
            let newest = entry.get.as_ref().map(|_| entry.version_name());
            let current = match newest {
                Some(v) => versions.any(|i| i.version == v),
                // (a collection has another file under this name now)
                None => !self.collected.contains_key(&entry.source) || self.file_of(entry).is_some(),
            };
            return if current { State::Installed } else { State::Update };
        }
        if entry.kind == Kind::Data
            && entry.game == "wl"
            && let Some(d) = self.widelands.first()
        {
            return State::AlreadyThere(d.folder.clone());
        }
        if let Some(path) = self.file_of(entry) {
            return State::AlreadyThere(path.clone());
        }
        match (&entry.get, entry.offline) {
            (_, true) => State::Offline,
            (Some(_), _) => State::Available,
            (None, _) => State::OnlyOnPage,
        }
    }

    fn picture_source(&self, id: &str, number: usize) -> Option<preview::From> {
        if number > 0 {
            let entry = self.entry(id)?;
            return preview::web(&self.index, entry, entry.pictures.get(number - 1)?);
        }
        let map = |id: &str| self.best(id).and_then(|i| Some(i.path(i.maps.first()?)));
        let Some(entry) = self.entry(id) else { return map(id).map(preview::From::File) };
        let file = |e: &Entry| map(&e.id).or_else(|| self.file_of(e).cloned());
        let of = |e: &Entry| preview::source(&self.index, e, file(e), self.sketches.get(&e.id));
        let first = || entry.missions.iter().filter_map(|m| self.entry(m.map.as_deref()?)).find_map(of);
        of(entry).or_else(first)
    }
}

fn together(states: &[State]) -> State {
    let all = |s: &State| !states.is_empty() && states.iter().all(|x| x == s);
    for same in [State::Installed, State::OnlyOnPage] {
        if all(&same) {
            return same;
        }
    }
    let (mut done, mut total) = (0, 0);
    for s in states {
        if let State::Loading { done: d, total: t } | State::Paused { done: d, total: t } = s {
            (done, total) = (done + d, total + t);
        }
    }
    let any = |f: &dyn Fn(&State) -> bool| states.iter().any(f);
    if any(&|s| matches!(s, State::Loading { .. } | State::Unpacking { .. } | State::Checking)) {
        return State::Loading { done, total };
    }
    if any(&|s| matches!(s, State::Waiting)) {
        return State::Waiting;
    }
    if any(&|s| matches!(s, State::Paused { .. })) {
        return State::Paused { done, total };
    }
    if let Some(failed) = states.iter().find(|s| matches!(s, State::Failed(_))) {
        return failed.clone();
    }
    if any(&|s| matches!(s, State::Update)) {
        return State::Update;
    }
    if any(&|s| matches!(s, State::Available)) { State::Available } else { State::OnlyOnPage }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        // a panic elsewhere leaves plain data behind, which is still good
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::Release);
    }

    fn spawn(self: &Arc<Self>, name: &str, work: impl FnOnce(&Arc<Shared>) + Send + 'static) {
        let shared = self.clone();
        if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(move || work(&shared)) {
            log::error!("no thread for the library: {e}");
        }
    }

    fn lists(&self) -> Lists<'_> {
        let folder = self.config.folders.maps.join(store::LIST);
        Lists { folder, keys: &self.config.keys, trust: self.config.trust }
    }

    fn copies(&self) -> Copies {
        Copies { folder: self.config.folders.maps.join(store::LIST).join("collections") }
    }

    fn open(self: &Arc<Self>) {
        self.config.folders.tidy();
        let list = self.lists().open(&self.config.built_in.0, &self.config.built_in.1);
        let copies = self.copies();
        let collected: Vec<_> = self.config.collections.iter().filter_map(|c| Some((c, copies.open(c)?))).collect();
        self.look_at_disk();
        let checked = list.checked.into_iter().chain(collected.iter().map(|c| c.1.1)).max();
        self.lock().collected = collected.into_iter().map(|(c, (entries, _))| (c.key.clone(), entries)).collect();
        self.use_list(list.index, list.sketches);
        let mut inner = self.lock();
        inner.status.ready = true;
        inner.status.checked = checked;
        let refresh = inner.refresh_wanted.take().filter(|_| self.config.asks_somebody());
        inner.status.refreshing = refresh.is_some();
        drop(inner);
        self.changed();
        if let Some(at_once) = refresh {
            self.refresh(at_once);
        }
    }

    fn refresh(self: &Arc<Self>, at_once: bool) {
        let mut problem = None;
        let mut failed = |what: &str, e: Error| {
            log::info!("{what}: {e}");
            problem = Some(e);
        };
        if let Some(at) = &self.config.list {
            let have = self.lock().own.clone();
            match self.lists().refresh(&self.client, at, &have, at_once) {
                Ok(Some(list)) => self.use_list(list.index, list.sketches),
                Ok(None) => {}
                Err(e) => failed("the list of community maps", e),
            }
        }
        let wanted: Vec<&Collection> = self.config.collections.iter().filter(|c| self.lock().collects(c)).collect();
        for c in wanted {
            match self.copies().refresh(&self.client, c, at_once) {
                Ok(Some(entries)) => {
                    let mut inner = self.lock();
                    inner.collected.insert(c.key.clone(), entries);
                    self.join(&mut inner);
                    drop(inner);
                    self.changed();
                }
                Ok(None) => {}
                Err(e) => failed(&c.index, e),
            }
        }
        let mut inner = self.lock();
        inner.status.refreshing = false;
        if problem.is_none() {
            inner.status.checked = Some(crate::update::now());
        }
        inner.status.problem = problem;
        drop(inner);
        self.changed();
    }

    fn use_list(&self, index: Index, sketches: Sketches) {
        let mut inner = self.lock();
        inner.own = Arc::new(index);
        inner.sketches = Arc::new(sketches);
        self.join(&mut inner);
    }

    /// One list of everything.
    fn join(&self, inner: &mut Inner) {
        let mut index = Index::clone(&inner.own);
        for c in self.config.collections.iter().filter(|c| inner.collects(c)) {
            if let Some(entries) = inner.collected.get(&c.key) {
                index.sources.insert(c.key.clone(), c.source.clone());
                index.entries.extend(entries.iter().cloned());
            }
        }
        let mut by_id = HashMap::with_capacity(index.entries.len());
        for (i, e) in index.entries.iter().enumerate() {
            e.same_as.iter().for_each(|old| _ = by_id.entry(old.clone()).or_insert(i));
        }
        by_id.extend(index.entries.iter().enumerate().map(|(i, e)| (e.id.clone(), i)));
        inner.index = Arc::new(index);
        inner.by_id = Arc::new(by_id);
        inner.pictures.forget(None);
    }

    /// Reads anew what is installed.
    fn look_at_disk(&self) {
        let _looking = self.looking.lock().unwrap_or_else(|e| e.into_inner());
        let kept = Kept::read(&self.config.folders);
        let mut installed = self.config.folders.scan();
        installed.extend(kept.watched.iter().filter(|w| w.what == kept::MAPS).map(hand::watched));
        let data = widelands::find_in(&self.config.widelands_given, &installed, &self.config.widelands_programs);
        let named = |i: &Installed| i.maps.iter().filter(|m| !m.sha256.is_empty()).map(|m| (m.sha256.clone(), i.path(m))).collect::<Vec<_>>();
        let taken = installed.iter().flat_map(named).collect();
        let mut inner = self.lock();
        inner.taken = taken;
        inner.installed = Arc::new(installed);
        inner.widelands = Arc::new(data);
        inner.kept = kept;
    }

    /// Changes what the player has decided, and looks at the disk again.
    fn keep(self: &Arc<Self>, change: impl FnOnce(&mut Kept) + Send + 'static) {
        self.spawn("library", move |s| {
            s.keep_now(change);
            s.look_at_disk();
            s.changed();
        });
    }

    fn keep_now(&self, change: impl FnOnce(&mut Kept)) {
        let _writing = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        let mut kept = Kept::read(&self.config.folders);
        change(&mut kept);
        if let Err(e) = kept.write(&self.config.folders) {
            log::warn!("what the player decided about sources: {e}");
        }
    }

    fn compare(self: &Arc<Self>) {
        let remembered = self.config.folders.remembered();
        loop {
            let mut inner = self.lock();
            let Some(maps) = inner.compare_next.take() else {
                inner.comparing = false;
                return;
            };
            drop(inner);
            let there = Arc::new(there::look(&maps, &remembered));
            let mut inner = self.lock();
            let other = *inner.there != *there;
            inner.there = there;
            drop(inner);
            if other {
                self.changed();
            }
        }
    }

    // ---- jobs ----

    fn start_jobs(self: &Arc<Self>) {
        let mut inner = self.lock();
        loop {
            let busy: Vec<String> = inner.jobs.iter().filter(|j| j.running).map(|j| j.host.clone()).collect();
            if busy.len() >= AT_ONCE {
                return;
            }
            let next = inner.jobs.iter_mut().find(|j| !j.running && !j.stop.is_paused() && !busy.contains(&j.host));
            let Some(job) = next else { return };
            (job.running, job.stage) = (true, Stage::Loading);
            let (number, what, stop, done) = (job.number, job.what.clone(), job.stop.clone(), job.done.clone());
            self.spawn("library download", move |s| s.run(number, what, &stop, &done));
        }
    }

    fn run(self: &Arc<Self>, number: u64, what: What, stop: &Stop, done: &(AtomicU64, AtomicU64)) {
        let progress = |a: u64, b: u64| {
            done.0.store(a, Ordering::Relaxed);
            done.1.store(b, Ordering::Relaxed);
            self.changed();
        };
        let watch = Watch { stop, progress: &progress };
        let stage = |stage: Stage| {
            if let Some(j) = self.lock().jobs.iter_mut().find(|j| j.number == number) {
                j.stage = stage;
            }
            self.changed();
        };
        let result = match &what {
            What::Entry(id) => self.load_entry(id, &watch, &stage).map(|_| None),
            What::Hand(order) => self.take(order, &watch, &stage).map(Some),
        };
        if result.is_ok() {
            self.look_at_disk();
        }
        let mut inner = self.lock();
        if let Some(i) = inner.jobs.iter().position(|j| j.number == number) {
            let job = &mut inner.jobs[i];
            job.running = false;
            if result == Err(Error::Stopped) && !job.stop.is_cancelled() {
                // it stays in line until the player goes on
                job.stage = Stage::Waiting;
            } else {
                inner.jobs.remove(i);
            }
        }
        match (&what, result) {
            (What::Hand(o), Ok(Some(got))) => {
                inner.pictures.forget(None);
                inner.added.push_back(Added { path: o.path.clone(), result: Ok(got) });
            }
            (What::Hand(o), Err(e)) if e != Error::Stopped => {
                log::info!("{}: {e}", o.path.display());
                inner.added.push_back(Added { path: o.path.clone(), result: Err(e) });
            }
            (What::Hand(_), _) => {}
            (What::Entry(id), Ok(_)) => inner.pictures.forget(Some(id)),
            (_, Err(Error::Stopped)) => {}
            (What::Entry(id), Err(e)) => {
                log::info!("{id}: {e}");
                inner.failed.insert(id.clone(), e);
            }
        }
        drop(inner);
        self.changed();
        self.start_jobs();
    }

    fn load_entry(&self, id: &str, watch: &Watch, stage: &dyn Fn(Stage)) -> Result<Installed> {
        let index = self.lock().index.clone();
        let entry = index.get(id).ok_or(Error::OnlyOnPage)?;
        let get = entry.get.as_ref().ok_or(Error::OnlyOnPage)?;
        let hosts = &index.source(entry).ok_or(Error::OnlyOnPage)?.hosts;
        let folders = &self.config.folders;
        let limits = if entry.kind.is_files() { Limits::DATA } else { Limits::MAPS };
        let work = folders.work_for(entry)?;
        if !get.files.is_empty() {
            let content = self.load_files(entry, get, hosts, &work, watch)?;
            return self.finish(entry, work, content, watch.stop, stage);
        }

        let want = Want { url: &get.url, hosts, bytes: get.bytes, sha256: &get.sha256, repacked: get.contents.is_some() };
        let part = folders.part(entry.kind, &get.sha256)?;
        let exact = download::load(&self.client, want, &part, watch)?;
        stage(Stage::Unpacking);
        let done = || {
            let last = get.url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("");
            let name = format!("{}.{}", id.rsplit('/').next().unwrap_or("map"), last.rsplit('.').next().unwrap_or(""));
            let content = store::unfold(&work, &part, &name, Some(get), limits, watch)?;
            let same = |c: &crate::entry::Contents| unpack::contents_of(&content.files).sha256.eq_ignore_ascii_case(&c.sha256);
            if !exact && !get.contents.as_ref().is_some_and(same) {
                return Err(Error::Changed);
            }
            Ok(content)
        };
        let content = done();
        // Loaded for nothing if the file is bad; but a full disk or a pause
        // should not cost it.
        let keep = matches!(content, Err(Error::DiskFull | Error::NoRoom { .. } | Error::Disk(_) | Error::Stopped)) && !watch.stop.is_cancelled();
        if !keep {
            download::remove_part(&part);
        }
        self.finish(entry, work, content?, watch.stop, stage)
    }

    fn load_files(&self, entry: &Entry, get: &Get, hosts: &[String], work: &store::Work, watch: &Watch) -> Result<Content> {
        let total = entry.download_size();
        let mut before = 0;
        let mut files = Vec::new();
        for f in &get.files {
            let progress = |done: u64, _: u64| (watch.progress)(before + done, total);
            let watch = Watch { stop: watch.stop, progress: &progress };
            let url = format!("{}{}", get.url, escape(&f.name));
            let want = Want { url: &url, hosts, bytes: f.bytes, sha256: &f.sha256, repacked: false };
            let to = work.path().join(&f.name);
            if let Some(folder) = to.parent() {
                std::fs::create_dir_all(folder)?;
            }
            if f.bytes == 0 {
                std::fs::write(&to, [])?;
            } else {
                let part = self.config.folders.part(entry.kind, &f.sha256)?;
                download::load(&self.client, want, &part, &watch)?;
                // (it may be on another disk)
                if std::fs::rename(&part, &to).is_err() {
                    std::fs::copy(&part, &to)?;
                    download::remove_part(&part);
                }
            }
            before += f.bytes;
            files.push(Unpacked { name: f.name.clone(), was: f.name.clone(), bytes: f.bytes, sha256: f.sha256.clone() });
        }
        Ok(Content { files })
    }

    fn finish(&self, entry: &Entry, work: store::Work, mut content: Content, stop: &Stop, stage: &dyn Fn(Stage)) -> Result<Installed> {
        stage(Stage::Checking);
        let mut maps = Vec::new();
        if matches!(entry.kind, Kind::Map | Kind::Campaign) {
            maps = store::check_maps(&work, &mut content, &self.config.check, stop)?;
            if maps.iter().any(|m| m.facts.game != entry.game) {
                return Err(Error::NotAMap("it belongs to another game".into()));
            }
            // the one the entry means comes first
            let main = entry.get.as_ref().and_then(|g| g.file.clone());
            maps.sort_by_key(|m| Some(&m.file) != main.as_ref());
            // (named by the collection, as if the player had handed it over)
            if self.config.collections.iter().any(|c| c.key == entry.source) {
                hand::read_well(&work, &mut content.files, &mut maps, Some(entry.title.show(Language::English)))?;
            }
        }
        store::install(&self.config.folders, work, entry, &entry.version_name(), &content, maps)
    }

    fn forget_parts(&self, entry: &Entry) {
        let Some(get) = &entry.get else { return };
        for hash in [&get.sha256].into_iter().chain(get.files.iter().map(|f| &f.sha256)).filter(|h| !h.is_empty()) {
            if let Ok(part) = self.config.folders.part(entry.kind, hash) {
                download::remove_part(&part);
            }
        }
    }

    fn remove_all(self: &Arc<Self>) {
        loop {
            let mut inner = self.lock();
            let gone = std::mem::take(&mut inner.going);
            if gone.is_empty() {
                inner.removing = false;
                return;
            }
            drop(inner);
            self.remove(gone);
        }
    }

    fn remove(&self, gone: Vec<Installed>) {
        let results: Vec<Result<()>> = gone.iter().map(|i| self.config.folders.remove(i)).collect();
        self.look_at_disk();
        let mut inner = self.lock();
        for (i, result) in gone.iter().zip(results) {
            inner.pictures.forget(Some(&i.entry.id));
            match result {
                Ok(()) => _ = inner.failed.remove(&i.entry.id),
                Err(e) => _ = inner.failed.insert(i.entry.id.clone(), e),
            }
        }
        drop(inner);
        self.changed();
    }

    // ---- files of the player ----

    fn take(&self, order: &Order, watch: &Watch, stage: &dyn Fn(Stage)) -> Result<Got> {
        stage(Stage::Unpacking);
        let inner = self.lock();
        let (index, all) = (inner.own.clone(), inner.index.clone());
        drop(inner);
        let Config { folders, check, glance, .. } = &self.config;
        let got = Hand { folders, check, glance, index: &index, all: &all, watch, checking: &|| stage(Stage::Checking) }.take(order)?;
        if let Some(new) = got.watched.clone() {
            self.keep_now(move |k| {
                k.watched.retain(|w| w.folder != new.folder);
                k.watched.push(new);
            });
        }
        Ok(got)
    }

    // ---- pictures ----

    fn draw(self: &Arc<Self>) {
        let cache = self.config.folders.maps.join(store::LIST).join("pictures");
        loop {
            let mut inner = self.lock();
            let Some(key) = inner.pictures.next() else {
                inner.pictures.drawing = false;
                return;
            };
            let source = inner.picture_source(&key.id, key.number);
            drop(inner);
            let picture = source.and_then(|s| match preview::draw(s, &key, &self.client, &cache) {
                Ok(p) => Some(Arc::new(p)),
                Err(e) => {
                    log::info!("no picture of {}: {e}", key.id);
                    None
                }
            });
            self.lock().pictures.put(key, picture);
            self.changed();
        }
    }
}

/// A path in an address.
fn escape(path: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~/".contains(&b);
    path.bytes().map(|b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Which source something is from: by the middle of its id, as entries of the
/// list know nothing of our sources.
fn source_of(entry: &Entry) -> &str {
    let part = entry.id.split('/').nth(1).unwrap_or(OWN);
    let mine = |k: &&known::Known| k.owns(part) && k.games.contains(&entry.game);
    known::all().iter().find(mine).map_or(part, |k| &k.id)
}

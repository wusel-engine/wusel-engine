// SPDX-License-Identifier: GPL-3.0-or-later

//! The library as the interface sees it: ask as often as you like, nothing
//! here waits for the disk or the network.

use crate::download::{self, Stop, Want, Watch};
use crate::entry::{Entry, Get, Index, Kind};
use crate::error::{Error, Result};
use crate::http::Client;
use crate::index::{self, OWN, Trust};
use crate::preview::{self, Key as PictureKey, Pictures, Preview};
use crate::sign::Key;
use crate::store::{Check, Content, Folders, Installed, InstalledMap};
use crate::unpack::{self, Limits, Unpacked};
use crate::update::{ListAddress, Lists, Sketches};
use crate::widelands::{self, Data};
use crate::{address, campaign, facts, names, store};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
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
    /// Who may sign the list.
    pub keys: Vec<Key>,
    /// `index.json.gz` and `sketches.json.gz` as they were at the release.
    pub built_in: (Cow<'static, [u8]>, Cow<'static, [u8]>),
    pub trust: Trust,
    pub check: Check,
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
            folders: Folders { maps: save.join("library"), data: save.join("data") },
            list: None,
            keys: Vec::new(),
            built_in: (
                Cow::Borrowed(include_bytes!("../built-in/index.json.gz")),
                Cow::Borrowed(include_bytes!("../built-in/sketches.json.gz")),
            ),
            trust: Trust::Published,
            check: Arc::new(facts::read),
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
    /// Data of a free game that is on this computer anyway.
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
    /// Ids of what is installed now; those of the list have credits and page.
    pub result: std::result::Result<Vec<String>, Error>,
}

#[derive(Debug, Clone, PartialEq)]
enum What {
    Entry(String),
    File(PathBuf),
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
    index: Arc<Index>,
    by_id: Arc<HashMap<String, usize>>,
    sketches: Arc<Sketches>,
    status: ListStatus,
    /// Asked for before the list was open.
    refresh_wanted: Option<bool>,
    installed: Arc<Vec<Installed>>,
    widelands: Arc<Vec<Data>>,
    jobs: Vec<Job>,
    next_job: u64,
    failed: HashMap<String, Error>,
    added: VecDeque<Added>,
    pictures: Pictures,
}

struct Shared {
    config: Config,
    client: Client,
    /// Held only for moments, never while something is read or loaded.
    inner: Mutex<Inner>,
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
        let shared = Arc::new(Shared { config, client, inner: Mutex::default(), changes: AtomicU64::new(0) });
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
        } else if !inner.status.refreshing && self.shared.config.list.is_some() {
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

    /// Folders for `wusel_catalog::Request::own_folders`.
    pub fn map_folders(&self) -> Vec<PathBuf> {
        self.shared.config.folders.map_folders()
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
        let inner = self.shared.lock();
        let mut ids: Vec<String> = vec![id.to_string()];
        ids.extend(inner.entry(id).into_iter().flat_map(|e| e.missions.iter().filter_map(|m| m.map.clone())));
        let of = |i: &&Installed| ids.contains(&i.entry.id);
        let current = |i: &Installed| inner.current(&i.entry.id) == Some(&i.version);
        let gone: Vec<Installed> =
            inner.installed.iter().filter(of).filter(|i| which == Versions::All || !current(i)).cloned().collect();
        drop(inner);
        self.shared.spawn("library", move |s| s.remove(gone));
    }

    /// A map or an archive the player loaded with a browser or got from a
    /// friend. The answer comes with [`Library::take_added`].
    pub fn add_file(&self, path: PathBuf) {
        let mut inner = self.shared.lock();
        inner.push(What::File(path), String::new());
        drop(inner);
        self.shared.changed();
        self.shared.start_jobs();
    }

    pub fn take_added(&self) -> Option<Added> {
        self.shared.lock().added.pop_front()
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
        inner.installed.iter().for_each(|i| add(&i.entry, Some(i)));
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
}

impl Inner {
    fn entry(&self, id: &str) -> Option<&Entry> {
        self.index.entries.get(*self.by_id.get(id)?)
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
            let current = newest.is_none_or(|v| versions.any(|i| i.version == v));
            return if current { State::Installed } else { State::Update };
        }
        if entry.kind == Kind::Data
            && entry.game == "wl"
            && let Some(d) = self.widelands.first()
        {
            return State::AlreadyThere(d.folder.clone());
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
        let of = |e: &Entry| preview::source(&self.index, e, map(&e.id), self.sketches.get(&e.id));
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

    fn open(self: &Arc<Self>) {
        self.config.folders.tidy();
        let list = self.lists().open(&self.config.built_in.0, &self.config.built_in.1);
        self.look_at_disk();
        self.use_list(list.index, list.sketches);
        let mut inner = self.lock();
        inner.status.ready = true;
        inner.status.checked = list.checked;
        let refresh = inner.refresh_wanted.take().filter(|_| self.config.list.is_some());
        inner.status.refreshing = refresh.is_some();
        drop(inner);
        self.changed();
        if let Some(at_once) = refresh {
            self.refresh(at_once);
        }
    }

    fn refresh(self: &Arc<Self>, at_once: bool) {
        let Some(at) = &self.config.list else { return };
        let have = self.lock().index.clone();
        let result = self.lists().refresh(&self.client, at, &have, at_once);
        let mut problem = None;
        match result {
            Ok(Some(list)) => self.use_list(list.index, list.sketches),
            Ok(None) => {}
            Err(e) => {
                log::info!("the list of community maps: {e}");
                problem = Some(e);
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
        let mut by_id = HashMap::with_capacity(index.entries.len());
        for (i, e) in index.entries.iter().enumerate() {
            e.same_as.iter().for_each(|old| _ = by_id.entry(old.clone()).or_insert(i));
        }
        by_id.extend(index.entries.iter().enumerate().map(|(i, e)| (e.id.clone(), i)));
        let mut inner = self.lock();
        inner.index = Arc::new(index);
        inner.by_id = Arc::new(by_id);
        inner.sketches = Arc::new(sketches);
        inner.pictures.forget(None);
    }

    /// Reads anew what is installed.
    fn look_at_disk(&self) {
        let installed = self.config.folders.scan();
        let data = widelands::find_in(&self.config.widelands_given, &installed, &self.config.widelands_programs);
        let mut inner = self.lock();
        inner.installed = Arc::new(installed);
        inner.widelands = Arc::new(data);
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
            What::Entry(id) => self.load_entry(id, &watch, &stage).map(|_| vec![id.clone()]),
            What::File(path) => self.add(path, &watch, &stage),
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
            (What::File(path), result) => inner.added.push_back(Added { path: path.clone(), result }),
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
        let limits = if matches!(entry.kind, Kind::Data | Kind::AddOn) { Limits::DATA } else { Limits::MAPS };
        let work = folders.work(entry.kind)?;
        if !get.files.is_empty() {
            let content = self.load_files(entry, get, hosts, &work, watch)?;
            return self.finish(entry, work, content, stage);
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
        let keep = matches!(content, Err(Error::DiskFull | Error::Disk(_) | Error::Stopped)) && !watch.stop.is_cancelled();
        if !keep {
            download::remove_part(&part);
        }
        self.finish(entry, work, content?, stage)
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
                std::fs::rename(&part, &to)?;
            }
            before += f.bytes;
            files.push(Unpacked { name: f.name.clone(), was: f.name.clone(), bytes: f.bytes, sha256: f.sha256.clone() });
        }
        Ok(Content { files })
    }

    fn finish(&self, entry: &Entry, work: store::Work, mut content: Content, stage: &dyn Fn(Stage)) -> Result<Installed> {
        stage(Stage::Checking);
        let mut maps = Vec::new();
        if matches!(entry.kind, Kind::Map | Kind::Campaign) {
            maps = store::check_maps(&work, &mut content, &self.config.check)?;
            if maps.iter().any(|m| m.facts.game != entry.game) {
                return Err(Error::NotAMap("it belongs to another game".into()));
            }
            // the one the entry means comes first
            let main = entry.get.as_ref().and_then(|g| g.file.clone());
            maps.sort_by_key(|m| Some(&m.file) != main.as_ref());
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

    fn remove(self: &Arc<Self>, gone: Vec<Installed>) {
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

    fn add(&self, path: &Path, watch: &Watch, stage: &dyn Fn(Stage)) -> Result<Vec<String>> {
        stage(Stage::Unpacking);
        let bytes = path.metadata()?.len();
        if bytes > index::MAX_ARCHIVE {
            return Err(Error::TooLarge);
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let folders = &self.config.folders;
        let work = folders.work(Kind::Map)?;
        let mut content = store::unfold(&work, path, &name, None, Limits::MAPS, watch)?;
        let hash = facts::sha256_of(path)?;
        stage(Stage::Checking);
        let maps = store::check_maps(&work, &mut content, &self.config.check)?;
        let index = self.lock().index.clone();

        // the whole archive is known, or each map for itself
        let whole = by_hash(&index, &hash);
        let mut groups: BTreeMap<Option<&str>, Vec<InstalledMap>> = BTreeMap::new();
        for m in maps {
            let entry = whole.or_else(|| recognise(&index, &m));
            groups.entry(entry.map(|e| e.id.as_str())).or_default().push(m);
        }
        let put = |work: store::Work, files: Vec<Unpacked>, id: Option<&str>, maps: Vec<InstalledMap>| -> Result<String> {
            let entry = id.and_then(|id| index.get(id)).cloned().unwrap_or_else(|| own_entry(&name, &hash, &maps));
            let version = version_of(&entry, &hash, &maps);
            Ok(store::install(folders, work, &entry, &version, &Content { files }, maps)?.entry.id)
        };
        if groups.len() == 1 {
            let (id, maps) = groups.pop_first().unwrap_or_default();
            return Ok(vec![put(work, content.files, id, maps)?]);
        }
        // An archive of several known maps, such as a campaign: each goes to
        // its own entry, and what nobody knows stays together.
        let unknown = groups.remove(&None);
        let mut ids = Vec::new();
        for (id, maps) in groups {
            let own = folders.work(Kind::Map)?;
            let files = move_maps(&work, &own, &maps, &mut content)?;
            ids.push(put(own, files, id, maps)?);
        }
        if let Some(maps) = unknown {
            ids.push(put(work, content.files, None, maps)?);
        }
        Ok(ids)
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

fn by_hash<'a>(index: &'a Index, sha256: &str) -> Option<&'a Entry> {
    let same = |h: &String| h.eq_ignore_ascii_case(sha256);
    index.entries.iter().find(|e| e.get.as_ref().is_some_and(|g| same(&g.sha256)) || e.known.iter().any(same))
}

/// By its hash, else by title and size if only one entry has both.
fn recognise<'a>(index: &'a Index, map: &InstalledMap) -> Option<&'a Entry> {
    if let Some(e) = by_hash(index, &map.sha256) {
        return Some(e);
    }
    let plain = |t: &str| wusel_catalog::fold(t).chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let stem = map.file.rsplit('/').next().and_then(|f| f.rsplit_once('.')).map_or("", |f| f.0);
    let names: HashSet<String> =
        [map.facts.title.as_deref().unwrap_or(""), stem].iter().map(|t| plain(t)).filter(|t| t.chars().count() >= 4).collect();
    let f = &map.facts;
    let mut fitting = index.entries.iter().filter(|e| {
        e.kind == Kind::Map
            && e.game == f.game
            && (e.width, e.height) == (f.width, f.height)
            && (e.players == 0 || e.players == f.players)
            && e.title.0.values().any(|t| names.contains(&plain(t)))
    });
    let first = fitting.next()?;
    fitting.next().is_none().then_some(first)
}

/// For a file nobody knows. The number in the id keeps two maps with the same
/// name apart, and the same file is the same entry when added again.
fn own_entry(name: &str, hash: &str, maps: &[InstalledMap]) -> Entry {
    let stem = name.rsplit_once('.').map_or(name, |n| n.0);
    let only = if let [m] = maps { Some(&m.facts) } else { None };
    let game = maps.first().map_or("s4", |m| m.facts.game.as_str()).to_string();
    let title = only.and_then(|f| f.title.clone()).unwrap_or_else(|| stem.replace('_', " "));
    let mut slug = names::safe(stem).replace('.', "-");
    slug.truncate(40);
    let id = format!("{game}/{OWN}/{}-{}", if slug.is_empty() { "map" } else { slug.trim_end_matches('-') }, &hash[..6]);
    let mut e = Entry {
        id,
        title: crate::entry::Words::name(index::clean(&title, 120)),
        authors: only.and_then(|f| f.author.as_deref()).map(|a| index::clean(a, 80)).filter(|a| !a.is_empty()).into_iter().collect(),
        licence: "not-stated".into(),
        source: OWN.into(),
        known: vec![hash.to_string()],
        game,
        ..Entry::default()
    };
    e.authors_from = if e.authors.is_empty() { "unknown" } else { "file" }.into();
    if let Some(f) = only {
        (e.width, e.height, e.players, e.land) = (f.width, f.height, f.players, f.land);
        (e.single_player, e.coop, e.scripted) = (f.single_player, f.coop, f.scripted);
        e.needs = f.needs.clone().into_iter().collect();
    }
    e
}

/// The same name as if the list had loaded it, so that it does not count as
/// an old version.
fn version_of(entry: &Entry, file: &str, maps: &[InstalledMap]) -> String {
    let hash = entry.get.as_ref().map(|g| g.sha256.as_str()).filter(|h| *h == file || maps.iter().any(|m| m.sha256 == *h));
    let only = if let [m] = maps { m.sha256.as_str() } else { file };
    crate::entry::short(hash.unwrap_or(only))
}

fn move_maps(from: &store::Work, to: &store::Work, maps: &[InstalledMap], content: &mut Content) -> Result<Vec<Unpacked>> {
    let mine = |f: &mut Unpacked| maps.iter().any(|m| m.file == f.name);
    let files: Vec<Unpacked> = content.files.extract_if(.., mine).collect();
    for f in &files {
        let new = to.path().join(&f.name);
        if let Some(folder) = new.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::rename(from.path().join(&f.name), new)?;
    }
    Ok(files)
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! The page about games and add-ons: what there is, what of it is here, and
//! taking in what the player hands over. What something is, `wusel-library`
//! finds out; here are the words for it.

use super::{Home, drawings, gather, into_3d, library::why, waiting};
use crate::{hd, options, outside, paths, records, settings, solid};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use wusel_catalog::{MapEntry, ORIGINAL_FILE, Progress};
use wusel_formats::text::find_ci;
use wusel_library::download::Stop;
use wusel_library::index::OWN;
use wusel_library::known::{self, Known, Sort, Step};
use wusel_library::recognise::{Graphics, What};
use wusel_library::{Added, Candidate, Error, Got, Holding, Library, Order, candidates};
use wusel_match::{GameId, copies, files, lends};
use wusel_menu::world::*;

/// Names of folders of games in the settings, besides the one in use of each.
const ALSO: &str = "also-";

/// What was handed over and is not told yet: files often come in tens.
#[derive(Default)]
pub(super) struct Taken(Vec<Added>);

/// The player's downloads are being looked through.
pub(super) struct Looking {
    found: Receiver<Vec<Candidate>>,
    stop: Arc<Stop>,
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

/// A site is being asked where its file lies today.
pub(super) struct Asking {
    answer: Receiver<wusel_library::Result<String>>,
    /// Opened if there is no good answer until then.
    page: String,
    until: Instant,
}

/// Longer than this nobody waits for a browser that they have asked for.
const ASKING: Duration = Duration::from_secs(8);

impl Asking {
    /// What to open, as soon as that is clear.
    fn done(&self) -> Option<String> {
        match self.answer.try_recv() {
            Ok(Ok(file)) => Some(file),
            Err(TryRecvError::Empty) if Instant::now() < self.until => None,
            Ok(Err(e)) => {
                log::warn!("no address of the file: {e}");
                Some(self.page.clone())
            }
            Err(_) => Some(self.page.clone()),
        }
    }
}

/// What somebody has won in the campaigns, if this file is one that the page `campaigns` wrote.
fn progress_in(path: &Path) -> Option<Progress> {
    let text = String::from_utf8(short(path, 4 << 20)?).ok()?;
    Progress::parse(&text).ok().filter(|p| !p.campaigns.is_empty())
}

/// The same from the file of the original Settlers IV. It is only read.
fn original_in(path: &Path) -> Option<Progress> {
    Progress::of_original(&String::from_utf8_lossy(&short(path, 64 << 10)?))
}

/// What is in a file that is not longer than this.
fn short(path: &Path, longest: u64) -> Option<Vec<u8>> {
    std::fs::metadata(path).ok().filter(|m| m.is_file() && m.len() <= longest)?;
    std::fs::read(path).ok()
}

/// The folder in which the original Settlers IV keeps what the player has won; the newest if there
/// are several. This looks through many folders.
#[cfg_attr(target_os = "android", allow(dead_code))]
pub(super) fn original_progress() -> Option<PathBuf> {
    // the Gold Edition writes beside the game, the History Edition into the player's documents
    let games = files::folders(GameId::S4);
    // (or Windows keeps what it may not write there somewhere else)
    #[cfg(windows)]
    let games = {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let aside: Vec<_> = local.iter().flat_map(|l| games.iter().map(|g| kept_aside(l, g))).collect();
        games.into_iter().chain(aside)
    };
    #[cfg(windows)]
    let documents = wusel_setup::documents();
    #[cfg(not(windows))]
    let documents = wusel_formats::install::drives().into_iter().flat_map(|drive| {
        let people = std::fs::read_dir(drive.join("users")).into_iter().flatten().flatten();
        people.flat_map(|p| ["Documents", "My Documents"].map(|d| p.path().join(d)))
    });
    newest_original(games.into_iter().chain(documents.into_iter().map(|d| d.join("TheSettlers4"))))
}

/// Where Windows puts what an old program writes into a folder in which it may not write, as in `Program Files`.
#[cfg(any(windows, test))]
fn kept_aside(local: &Path, folder: &Path) -> PathBuf {
    let inside = folder.components().filter(|c| matches!(c, std::path::Component::Normal(_)));
    local.join("VirtualStore").join(inside.collect::<PathBuf>())
}

fn newest_original(places: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    let file = |place: PathBuf| {
        let config = find_ci(&place, "Config")?;
        let changed = find_ci(&config, ORIGINAL_FILE)?.metadata().ok().filter(|m| m.is_file())?.modified().ok()?;
        Some((changed, config))
    };
    places.filter_map(file).max().map(|(_, config)| config)
}

// ---- what is here ----

fn group(k: Sort) -> Group {
    match k {
        Sort::Pictures => Group::Pictures,
        Sort::Sounds => Group::Sounds,
        Sort::Maps => Group::Maps,
        Sort::Campaign => Group::Campaigns,
        Sort::AddOns => Group::AddOns,
    }
}

/// `alone`: nobody has to come back with the file. `bytes`: of the only thing one press loads.
fn step(s: Step, alone: bool, bytes: Option<u64>) -> String {
    let phone = super::folders::phone();
    match s {
        Step::Page => tr!("step-page"),
        Step::PageMap => tr!("step-page-map"),
        Step::GithubZip => tr!("step-github-zip"),
        Step::Installer => tr!("step-installer"),
        Step::Game => tr!("step-game"),
        Step::Browser => tr!("step-browser"),
        Step::Unpack => tr!("step-unpack"),
        Step::HandOver if alone => tr!("step-by-itself"),
        Step::HandOver if phone => tr!("step-hand-over-phone"),
        Step::HandOver => tr!("step-hand-over"),
        Step::OnePress => match bytes {
            Some(b) => tr!("step-one-press-size", size = b.div_ceil(1 << 20)),
            None => tr!("step-one-press"),
        },
        Step::Nothing => String::new(),
    }
}

/// The day, as people everywhere can read it.
fn day(seconds: u64) -> String {
    if seconds == 0 { String::new() } else { crate::dates::day(crate::dates::day_at(seconds as i64)) }
}

fn here(h: &Holding) -> Here {
    Here {
        id: h.id.clone(),
        title: h.title.clone(),
        group: group(h.kind),
        tag: h.game.clone(),
        folder: h.folder.clone(),
        watched: h.watched,
        gone: h.gone,
        maps: h.maps,
        bytes: h.bytes,
        when: day(h.since),
        campaign: h.campaign,
    }
}

/// Whether it is a copy of a game: those stand with the games.
fn is_game(h: &Holding) -> bool {
    h.kind == Sort::AddOns && known::find(&h.source).is_none()
}

pub(super) fn sources(library: &Library, offers: &[Offer]) -> Vec<Source> {
    let holdings = library.holdings();
    let language = gather::language();
    let looks = !super::folders::no_access();
    let one = |k: &Known| {
        let mut all: Vec<Here> = holdings.iter().filter(|h| h.source == k.id).map(here).collect();
        // with its own installer it comes into the folder of the game
        if k.id == HD && all.is_empty() && let Some(f) = hd::there() {
            all.push(Here { title: k.name.clone(), group: Group::Pictures, tag: "s4".into(), folder: f.root.clone(), watched: true, ..Here::default() });
        }
        if k.id == solid::MODELS && all.is_empty() && let Some(folder) = files::tenth() {
            all.push(Here { title: k.name.clone(), group: Group::Pictures, tag: "s2".into(), folder, watched: true, ..Here::default() });
        }
        let mut people = k.people.clone();
        if k.more_people && !people.is_empty() {
            people.push(tr!("and-others"));
        }
        let offered: Vec<&Offer> = offers.iter().filter(|o| k.one_press.as_deref().is_some_and(|s| o.id.split('/').nth(1) == Some(s))).collect();
        let bytes = if let [only] = offered[..] { Some(only.bytes).filter(|b| *b > 0) } else { None };
        Source {
            id: k.id.clone(),
            group: group(k.kind),
            games: k.games.clone(),
            name: k.name.clone(),
            about: k.about.show(language).into(),
            note: k.note.show(language).into(),
            people,
            licence: Some(k.licence.clone()).filter(|l| l != "not-stated"),
            page: Some(k.page.clone()).filter(|p| !p.is_empty()),
            steps: k.steps.iter().map(|s| step(*s, k.browser.is_some() && looks, bytes)).filter(|s| !s.is_empty()).collect(),
            browser: k.browser.as_ref().map(|b| b.bytes),
            press: k.one_press.is_some(),
            listed: super::library::is_listed(k),
            built_in: k.built_in,
            own: false,
            on: library.is_on(&k.id),
            newer: offered.iter().filter(|o| matches!(o.state, OfferState::Here { newer: true, .. })).count(),
            here: all,
            busy: None,
            waits: None,
        }
    };
    let own = |h: &Holding| {
        let entry = library.entry(&h.id);
        let of = entry.as_ref();
        Source {
            id: own_id(&h.id),
            group: if h.campaign { Group::Campaigns } else { group(h.kind) },
            games: Some(h.game.clone()).filter(|g| !g.is_empty()).into_iter().collect(),
            name: h.title.clone(),
            about: of.map_or_else(String::new, |e| e.about.show(language).into()),
            people: of.map_or_else(Vec::new, |e| e.authors.clone()),
            own: true,
            on: true,
            here: vec![here(h)],
            ..Source::default()
        }
    };
    let strange = holdings.iter().filter(|h| known::find(&h.source).is_none() && !is_game(h));
    known::all().iter().map(one).chain(strange.map(own)).collect()
}

/// The HD graphics of Settlers IV in the list of sources.
pub(super) const HD: &str = "hd-patch";
/// Where the page begins if no graphics of II and III are here.
pub(super) const PACK: &str = "winter-skin";

fn own_id(holding: &str) -> String {
    format!("own:{holding}")
}

/// Where the maps are from. A folder of the player's counts for all in it.
pub(super) fn origins(library: &Library, maps: &[MapEntry]) -> HashMap<PathBuf, Arc<Origin>> {
    let mut out = HashMap::new();
    let mut folders = Vec::new();
    let holdings = library.holdings();
    for i in library.installed().iter() {
        let holding = holdings.iter().find(|h| h.id == i.entry.id);
        let Some(h) = holding.filter(|h| !matches!(h.kind, Sort::Pictures | Sort::Sounds) && !is_game(h)) else { continue };
        let source = if known::find(&h.source).is_some() { h.source.clone() } else { own_id(&h.id) };
        let licence = Some(i.entry.licence.clone()).filter(|l| !l.is_empty() && l != "not-stated");
        let alone = (h.maps == 1 && !h.watched).then(|| h.id.clone());
        let origin = Arc::new(Origin { source, people: i.entry.authors.clone(), licence, alone });
        out.extend(i.maps.iter().map(|m| (i.path(m), origin.clone())));
        folders.push((i.folder.clone(), origin));
    }
    for p in maps.iter().filter_map(|m| m.path()) {
        if !out.contains_key(p) && let Some((_, o)) = folders.iter().find(|(f, _)| p.starts_with(f)) {
            out.insert(p.to_path_buf(), o.clone());
        }
    }
    out
}

/// Every copy of every game, with those we have unpacked ourselves.
pub(super) fn game_copies(library: Option<&Library>) -> Vec<GameCopy> {
    let ours = library.map(|l| l.holdings()).unwrap_or_default();
    let added: Vec<PathBuf> = settings::get().folders.into_values().collect();
    let of = |game: GameId| {
        let used = files::folder(game);
        let (ours, added) = (&ours, &added);
        let lent = lends::lent(game, settings::language().0);
        copies::all(game).into_iter().map(move |c| {
            let names: Vec<&str> = c.languages.iter().map(|l| language_name(l)).collect();
            GameCopy {
                tag: tag(game).into(),
                edition: edition(c.edition),
                languages: names.join(", "),
                used: used.as_ref() == Some(&c.folder),
                added: added.contains(&c.folder),
                ours: if super::own::is_ours(&c.folder) {
                    Some(format!("{}{}", super::own::ID, c.folder.display()))
                } else {
                    ours.iter().find(|h| is_game(h) && c.folder.starts_with(&h.folder)).map(|h| h.id.clone())
                },
                lacks: (!c.lacks.is_empty()).then(|| c.lacks.join(", ")),
                lends: lent.iter().find(|l| l.0 == c.folder).map(|l| Lends { music: l.1.music, films: l.1.films, texts: l.1.texts, maps: l.1.maps }).unwrap_or_default(),
                folder: c.folder,
            }
        })
    };
    GameId::ALL.into_iter().flat_map(of).collect()
}

pub(crate) fn edition(e: copies::Edition) -> String {
    match e {
        copies::Edition::History => "History Edition",
        copies::Edition::Gog => "GOG",
        copies::Edition::Gold => "Gold Edition",
        copies::Edition::Other => "",
    }
    .into()
}

/// As the people who speak it write it, as far as our letters go.
fn language_name(tag: &'static str) -> &'static str {
    match tag {
        "en" => "English",
        "de" => "Deutsch",
        "fr" => "Français",
        "es" => "Español",
        "it" => "Italiano",
        "pl" => "Polski",
        "sv" => "Svenska",
        "da" => "Dansk",
        "no" => "Norsk",
        "hu" => "Magyar",
        "cs" => "Čeština",
        "fi" => "Suomi",
        "ru" => "Русский",
        "zh" => "中文",
        "ja" => "日本語",
        "ko" => "Korean",
        "he" => "Hebrew",
        "th" => "Thai",
        other => other,
    }
}

/// The place of a folder in the settings: no tag of a game.
pub fn is_other(tag: &str) -> bool {
    tag.starts_with(ALSO)
}

/// Keep it in the list of copies, also when another one is in use.
pub(super) fn keep_folder(folder: &Path) {
    settings::update(|s| keep(&mut s.folders, folder));
}

fn keep(folders: &mut BTreeMap<String, PathBuf>, folder: &Path) {
    if folders.iter().any(|(k, f)| is_other(k) && f == folder) {
        return;
    }
    let free = (1..).map(|n| format!("{ALSO}{n}")).find(|k| !folders.contains_key(k));
    folders.extend(free.map(|k| (k, folder.into())));
}

// ---- graphics in place of a game's own ----

/// Of II (ground) and III, as far as they are here and switched on.
static PACKS: Mutex<[Option<PathBuf>; 2]> = Mutex::new([None, None]);

/// From now on the graphics, music and models are used that are installed there.
pub(super) fn know_packs(library: &Library) {
    let first = |g| library.graphics(g).into_iter().next();
    *PACKS.lock().unwrap_or_else(PoisonError::into_inner) = [first(Graphics::Ground), first(Graphics::S3)];
    records::use_own(library.music(GameId::S2));
    records::use_instruments(library.instruments());
    hd::use_folders(library.graphics(Graphics::Hd), library.is_on(HD));
    drawings::know(library);
    solid::use_folders(library.graphics(Graphics::Tenth), library.is_on(solid::MODELS), library.graphics(Graphics::Nature));
    // (when the program starts nothing is shown yet; what is loaded later stays beside the old one until then)
    static FIRST: AtomicBool = AtomicBool::new(true);
    if library.status().ready && FIRST.swap(false, Ordering::Relaxed) {
        into_3d::tidy(library);
        drawings::tidy(library);
    }
}

/// The same for a match that begins without the menu, which would have done it: a launcher goes on with a
/// saved one, or a file is named on the command line.
pub fn know_packs_without_menu() {
    let (library, since) = (super::library::start(), Instant::now());
    // (it reads two small files; a match with the usual pictures is better than none)
    while !library.status().ready && since.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(2));
    }
    know_packs(&library);
    log::info!("the packs are known after {:?}", since.elapsed());
}

/// Is there anything the option `graphics_packs` could show?
pub fn has_packs() -> bool {
    PACKS.lock().unwrap_or_else(PoisonError::into_inner).iter().any(Option::is_some)
}

/// Before the pictures of a match are opened: whose they are, until this is given back. (Two may be
/// opened at the same time, that of the player and the one behind the pages, and not with the same.)
#[must_use]
pub fn use_packs() -> MutexGuard<'static, ()> {
    static OPENS: Mutex<()> = Mutex::new(());
    let opens = OPENS.lock().unwrap_or_else(PoisonError::into_inner);
    let on = options::value("graphics_packs") > 0;
    let [ground, winter] = PACKS.lock().unwrap_or_else(PoisonError::into_inner).clone().map(|p| p.filter(|_| on));
    wusel_formats_s2::terrain::use_pack(ground);
    wusel_formats_s3::graphics::use_pack(winter);
    opens
}

// ---- the player's downloads ----

/// Where the browser puts what it loads.
pub fn downloads() -> Option<PathBuf> {
    if let Some(f) = std::env::var_os("WUSEL_DOWNLOADS").filter(|f| !f.is_empty()) {
        return Some(f.into());
    }
    #[cfg(windows)]
    if let Some(f) = wusel_setup::downloads().filter(|f| f.is_dir()) {
        return Some(f);
    }
    #[cfg(target_os = "android")]
    return Some(crate::android::storage().join("Download"));
    #[cfg(not(target_os = "android"))]
    {
        let home = PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?);
        // (a Linux desktop may have it under another name, in the player's language)
        let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
        let named = xdg(&paths::text_of(&config.join("user-dirs.dirs")), &home).filter(|_| cfg!(target_os = "linux"));
        named.into_iter().chain([home.join("Downloads")]).find(|f| f.is_dir())
    }
}

/// The line `XDG_DOWNLOAD_DIR="$HOME/Downloads"`.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn xdg(text: &str, home: &Path) -> Option<PathBuf> {
    let line = text.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?;
    let path = line.trim().trim_matches('"');
    let path = path.strip_prefix("$HOME/").map_or_else(|| path.into(), |p| home.join(p));
    // (the whole home folder means: there is none)
    Some(path).filter(|p| p.is_absolute() && p.parent().is_some() && p != home && p.join("") != home.join(""))
}

/// What it is, for people.
fn in_words(what: What, source: Option<&str>) -> (String, &'static str) {
    let campaign = source.and_then(known::find).is_some_and(|k| k.kind == Sort::Campaign);
    let game = |g: GameId| crate::tr::text(&format!("page-game-{}", tag(g)));
    match what {
        What::Game(g) => (tr!("found-game", game = game(g).as_str()), tag(g)),
        What::Graphics(g) => (tr!("found-graphics", game = game(g.game()).as_str()), tag(g.game())),
        What::Music => (tr!("found-music", game = game(GameId::S2).as_str()), "s2"),
        What::Instruments => (tr!("found-instruments"), "s2"),
        What::Maps if campaign => (tr!("found-campaign"), known_tag(source)),
        What::Maps => (tr!("found-maps"), known_tag(source)),
        What::Archives => (tr!("found-archives"), known_tag(source)),
        What::AddOn => (tr!("found-add-on"), "wl"),
    }
}

fn known_tag(source: Option<&str>) -> &'static str {
    source.and_then(known::find).and_then(|k| k.games.first()).map_or("", |g| g.as_str())
}

impl Home {
    pub(super) fn look_in_downloads(&mut self) {
        let Some(folder) = downloads() else {
            self.menu.world.downloads.state = Net::Ready;
            return self.menu.refresh(&mut self.ui);
        };
        let (tx, found) = std::sync::mpsc::channel();
        let stop = Arc::new(Stop::default());
        let look = {
            let stop = stop.clone();
            move || _ = tx.send(candidates(&folder, &stop))
        };
        if std::thread::Builder::new().name("downloads".into()).spawn(look).is_ok() {
            self.looking = Some(Looking { found, stop });
        }
    }

    fn found(&mut self) -> bool {
        let Some(l) = &self.looking else { return false };
        let all = match l.found.try_recv() {
            Err(TryRecvError::Empty) => return false,
            all => all.unwrap_or_default(),
        };
        self.looking = None;
        let row = |c: Candidate| {
            let here = self.shelf.library.has(&c);
            let (what, tag) = in_words(c.what, c.source.as_deref());
            let tag = c.game.unwrap_or(tag.into());
            let name = c.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            Found { name, what, tag, source: c.source, bytes: c.bytes, here, path: c.path }
        };
        // what no version can use yet would only make people press in vain
        let rows = all.into_iter().filter(|c| c.what != What::AddOn).map(row).collect();
        let d = &mut self.menu.world.downloads;
        (d.state, d.files) = (Net::Ready, rows);
        true
    }

    // ---- the browser ----

    pub(super) fn web(&mut self, page: &str) {
        if !outside::web(page) {
            self.error(page);
        }
    }

    /// The player's browser loads the file of this source. Where it is, its
    /// site says; without a good answer it is the page.
    pub(super) fn load_in_browser(&mut self, source: &str) {
        let Some(k) = known::find(source) else { return };
        if k.browser.is_some() && self.await_file(source) {
            return self.menu.refresh(&mut self.ui);
        }
        let (tx, answer) = std::sync::mpsc::channel();
        let ask = k.browser.as_ref().is_some_and(|b| {
            let ask = move || _ = tx.send(b.address("wusel-engine"));
            std::thread::Builder::new().name("address".into()).spawn(ask).is_ok()
        });
        if ask {
            self.asking = Some(Asking { answer, page: k.page.clone(), until: Instant::now() + ASKING });
        } else {
            self.web(&k.page);
        }
    }

    fn asked(&mut self) {
        if let Some(url) = self.asking.as_ref().and_then(Asking::done) {
            self.asking = None;
            self.web(&url);
        }
    }

    // ---- handing over ----

    pub(super) fn hand_over(&mut self, files: Vec<PathBuf>, source: Option<String>, copy: bool) {
        self.menu.world.handing_failed = None;
        self.handed_for(&files, source.as_deref());
        for path in files {
            if let Some(p) = progress_in(&path) {
                self.take_progress(p, false);
                continue;
            }
            if let Some(p) = original_in(&path) {
                self.take_progress(p, true);
                continue;
            }
            self.shelf.library.hand_over(Order { path, source: source.clone(), copy });
        }
        self.show_handing();
        self.menu.refresh(&mut self.ui);
    }

    /// The missions won somewhere else are won here, too. `original`: in the original game, whose file does not
    /// tell us everything.
    fn take_progress(&mut self, from: Progress, original: bool) {
        let won = |p: &Progress| p.campaigns.values().map(|c| c.won.len()).sum::<usize>();
        let before = won(&self.menu.world.progress);
        super::keep_progress(|p| p.merge(from));
        self.menu.world.progress = super::progress();
        let new = won(&self.menu.world.progress).saturating_sub(before);
        if original {
            self.ui.notify(&tr!("progress-original", n = new), 14.0);
        } else {
            self.ui.notify(&tr!("progress-taken", n = new), 6.0);
        }
    }

    pub(super) fn stop_handing(&mut self) {
        if self.awaited.as_ref().is_some_and(waiting::Awaited::is_busy) {
            self.stop_waiting();
        }
        self.shelf.library.stop_handing();
    }

    fn show_handing(&mut self) -> bool {
        let now = self.shelf.library.handing().and_then(|(paths, part)| {
            let name = paths.first()?.file_name()?.to_string_lossy().into_owned();
            Some((name, (part * 100.0).round() / 100.0))
        });
        let changed = self.menu.world.handing != now;
        self.menu.world.handing = now;
        changed
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_sources(&mut self) -> bool {
        #[cfg(target_os = "android")]
        {
            // "open with", or shared by another app
            let files: Vec<PathBuf> = crate::android::take_handed().into_iter().filter_map(|f| self.keep_ours(f)).collect();
            if !files.is_empty() {
                self.hand_over(files, None, false);
            }
        }
        while let Some(a) = self.shelf.library.take_added() {
            self.taken.0.push(a);
        }
        self.asked();
        let mut changed = self.found();
        changed |= self.show_handing();
        changed |= self.look_waiting();
        if self.menu.world.handing.is_none() && !self.taken.0.is_empty() {
            let all = std::mem::take(&mut self.taken.0);
            self.tell(all);
            changed = true;
        }
        changed
    }

    /// What became of the files somebody handed over, all at once.
    fn tell(&mut self, all: Vec<Added>) {
        if self.is_opened(&all) {
            return;
        }
        let (mut good, mut bad) = (Vec::new(), Vec::new());
        let (mut source, mut map) = (None, None);
        for a in all {
            // (a phone gives us a copy, which the library has copied once more)
            if a.path.starts_with(paths::handed_dir()) {
                _ = std::fs::remove_file(&a.path);
                a.path.parent().filter(|p| *p != paths::handed_dir()).map(std::fs::remove_dir);
            }
            let name = a.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            if self.is_awaited(&a.path) {
                bad.extend(self.set_up(&a.path, a.result).map(|why| format!("{name}: {why}")));
                continue;
            }
            match a.result {
                Ok(got) => {
                    for f in &mut self.menu.world.downloads.files {
                        f.here |= f.path == a.path;
                    }
                    // a game stays where it is, and is in use at once if there was none
                    if let (What::Game(g), Some(folder)) = (got.what, &got.folder) && got.ids.is_empty() {
                        keep_folder(folder);
                        files::add_folders([folder.clone()]);
                        // (a match of Settlers IV hears of the first copy, too)
                        super::window::use_folders();
                        if files::folder(g).is_none() {
                            files::choose(g, folder.clone());
                        }
                        self.games_changed();
                    }
                    source = source.or(place_of(&got));
                    if got.maps > 0 {
                        map = map.or_else(|| got.ids.iter().find_map(|id| self.shelf.map(id)));
                    }
                    good.push(told(&name, &got));
                }
                Err(Error::Stopped) => {}
                Err(e) => bad.push(format!("{name}: {}", why(&e))),
            }
        }
        // twenty lines are enough to understand
        let short = |mut all: Vec<String>| {
            let more = all.len().saturating_sub(20);
            all.truncate(20);
            if more > 0 {
                all.push(tr!("hand-more", n = more as i64));
            }
            all.join("\n")
        };
        let title = if good.is_empty() { tr!("hand-not") } else { tr!("hand-done") };
        let text = [short(good), short(bad)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join("\n\n");
        if !text.is_empty() {
            self.shelf_changed();
            if let Some(map) = map {
                self.menu.map_added(map);
            }
            self.menu.handed(&mut self.ui, &title, &text, source.as_deref());
        }
    }

    /// What the page shows of the library, made anew.
    pub(super) fn shelf_changed(&mut self) {
        know_packs(&self.shelf.library);
        // (the menu may have other music now)
        self.sound_like_the_look();
        let w = &mut self.menu.world;
        w.sources = sources(&self.shelf.library, &w.library);
        // (what somebody has made or found is named by nobody)
        let here = w.sources.iter().filter(|s| !s.own && !s.built_in && s.on && !s.here.is_empty());
        crate::report::set_addons(here.map(|s| s.id.clone()).collect());
        w.origins = origins(&self.shelf.library, &w.maps);
        w.copies = game_copies(Some(&self.shelf.library));
        w.options = gather::options();
    }

    pub(super) fn use_copy(&mut self, tag: &str, folder: &Path) {
        let Some(game) = gather::game_of(tag) else { return };
        // the one from before stays in the list
        if let Some(before) = files::folder(game) {
            keep_folder(&before);
            self.maps_move(&before, folder);
        }
        settings::update(|s| _ = s.folders.insert(tag.into(), folder.into()));
        files::choose(game, folder.into());
        crate::hd::look_again();
        self.games_changed();
    }

    pub(super) fn forget_copy(&mut self, folder: &Path) {
        settings::update(|s| s.folders.retain(|_, f| f != folder));
        // (the one in use is chosen, and would be found again)
        GameId::ALL.into_iter().filter(|g| files::folder(*g).is_some_and(|f| f == folder)).for_each(files::unchoose);
        files::drop_folders(&[folder.into()]);
        super::window::use_folders();
        self.games_changed();
    }
}

/// Where the page shows it.
fn place_of(got: &Got) -> Option<String> {
    if let What::Game(g) = got.what {
        return Some(tag(g).into());
    }
    let own = || got.ids.first().cloned().or_else(|| Some(got.watched.as_ref()?.folder.to_string_lossy().into_owned()));
    let from_list = || got.ids.iter().find_map(|id| known::find(id.split('/').nth(1)?)).map(|k| k.id.clone());
    got.source.clone().filter(|s| s != OWN).or_else(from_list).or_else(|| own().map(|id| own_id(&id)))
}

/// What came of one file or folder.
fn told(name: &str, got: &Got) -> String {
    let campaign = got.source.as_deref().and_then(known::find).is_some_and(|k| k.kind == Sort::Campaign);
    let maps = got.maps as i64;
    let mut text = match got.what {
        What::Game(g) => tr!("hand-game", game = crate::tr::text(&format!("page-game-{}", tag(g))).as_str()),
        What::Graphics(_) => tr!("hand-graphics", name = name),
        What::Music => tr!("hand-music", name = name),
        What::Instruments => tr!("hand-instruments", name = name),
        _ if campaign => tr!("hand-campaign", name = name, n = maps),
        _ if maps == 1 => tr!("hand-map", name = name),
        _ => tr!("hand-maps", name = name, n = maps),
    };
    if got.closed > 0 {
        text = format!("{text} {}", tr!("hand-closed", n = got.closed as i64));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg_attr(windows, ignore = "only Linux has this file")]
    fn the_folder_for_downloads() {
        let home = Path::new("/home/anna");
        let of = |text: &str| xdg(text, home);
        assert_eq!(of("# made by a program\nXDG_DOWNLOAD_DIR=\"$HOME/Heruntergeladen\"\n"), Some("/home/anna/Heruntergeladen".into()));
        assert_eq!(of("XDG_DOWNLOAD_DIR=\"/data/new\""), Some("/data/new".into()));
        // switched off
        assert_eq!(of("XDG_DOWNLOAD_DIR=\"$HOME/\""), None);
        assert_eq!(of("XDG_MUSIC_DIR=\"$HOME/Music\""), None);
    }

    #[test]
    fn copies_stay_in_the_list() {
        let mut all = BTreeMap::from([("s2".to_string(), PathBuf::from("/a"))]);
        for f in ["/b", "/a", "/b", "/c"] {
            keep(&mut all, Path::new(f));
        }
        let of = |k: &str| all.get(k).map(|f| f.display().to_string());
        assert_eq!((of("s2").as_deref(), of("also-1").as_deref(), of("also-2").as_deref(), of("also-3").as_deref()), (Some("/a"), Some("/b"), Some("/a"), Some("/c")));
        assert_eq!(all.len(), 4);
        // none of them is the folder of a game
        assert!(all.keys().filter(|k| is_other(k)).all(|k| gather::game_of(k).is_none()));
        // one was forgotten: its place is free again
        all.remove("also-1");
        keep(&mut all, Path::new("/d"));
        assert_eq!(all["also-1"], Path::new("/d"));
    }

    /// The file with what has been won is known by what is in it.
    #[test]
    fn progress_that_is_handed_over() {
        let folder = std::env::temp_dir().join(format!("wusel-progress-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Campaign progress.txt");
        let mut p = Progress::default();
        p.won("s4:dark", "1", wusel_catalog::Win::default());
        std::fs::write(&file, p.to_text()).unwrap();
        assert_eq!(progress_in(&file), Some(p));
        for other in ["{}", "{\"maps\": 3}", "words"] {
            std::fs::write(&file, other).unwrap();
            assert_eq!(progress_in(&file), None, "{other}");
        }
        assert_eq!(progress_in(&folder), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn what_windows_keeps_aside() {
        #[cfg(windows)]
        let game = Path::new(r"C:\Games\Settlers 4");
        #[cfg(not(windows))]
        let game = Path::new("/Games/Settlers 4");
        assert_eq!(kept_aside(Path::new("local"), game), Path::new("local/VirtualStore/Games/Settlers 4"));
    }

    /// The original's file is known, too, and found where it lies. Nobody writes it.
    #[test]
    fn progress_of_the_original() {
        let folder = std::env::temp_dir().join(format!("wusel-original-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&folder);
        let [game, documents, nothing] = ["game", "documents/TheSettlers4", "nothing"].map(|f| folder.join(f));
        // (the History Edition has the folder twice, a system may write it otherwise)
        for f in [game.join("Config"), documents.join("config"), nothing.join("Config")] {
            std::fs::create_dir_all(f).unwrap();
        }
        let places = || [&game, &documents, &nothing, &folder].into_iter().cloned();
        assert_eq!(newest_original(places()), None);
        let file = documents.join("config").join("MiscData2.cfg");
        let text = "[MISCDATA2]\n{\n    Data01 = 5\n    Data06 = 2\n}\n";
        std::fs::write(&file, text).unwrap();
        assert!(newest_original(places()).is_some_and(|f| f.join("MiscData2.cfg").is_file()));
        let p = original_in(&file).unwrap();
        assert_eq!((p.campaigns.len(), p.campaigns["s4:ao_roman"].won.len()), (1, 2));
        // what was won here stays as it was, and nothing that only we have is lost
        let mut ours = Progress::default();
        let hard = || wusel_catalog::Win::new(Some(wusel_catalog::campaigns::Difficulty::Hard), Some(5), Some(60));
        ours.won("s4:ao_roman", "1", hard());
        ours.won("s4:ao_roman", "4", hard());
        ours.merge(p.clone());
        let won = &ours.campaigns["s4:ao_roman"].won;
        assert_eq!(won.keys().collect::<Vec<_>>(), ["1", "2", "4"]);
        assert_eq!((&won["1"], &won["4"]), (&hard(), &hard()));
        assert_eq!(progress_in(&file), None);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        // nor is ours taken for theirs
        std::fs::write(folder.join("ours"), p.to_text()).unwrap();
        assert_eq!(original_in(&folder.join("ours")), None);
        assert_eq!(original_in(&folder), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The file if its site says where it is; else the page, and nobody waits for long.
    #[test]
    fn asking_for_the_file() {
        let ask = |until| {
            let (tx, answer) = std::sync::mpsc::channel();
            (tx, Asking { answer, page: "https://a.org/".into(), until })
        };
        let later = Instant::now() + Duration::from_secs(600);
        let (tx, a) = ask(later);
        assert_eq!(a.done(), None);
        tx.send(Ok("https://b.a.org/x.zip".into())).unwrap();
        assert_eq!(a.done().as_deref(), Some("https://b.a.org/x.zip"));
        let (tx, a) = ask(later);
        tx.send(Err(Error::Address("https://c.org/x.zip".into()))).unwrap();
        assert_eq!(a.done().as_deref(), Some("https://a.org/"));
        let (tx, a) = ask(later);
        drop(tx);
        assert_eq!(a.done().as_deref(), Some("https://a.org/"));
        let (_tx, a) = ask(Instant::now());
        assert_eq!(a.done().as_deref(), Some("https://a.org/"));
    }

    /// Everything that can be said about a source has words.
    #[test]
    fn words_for_every_step() {
        for k in known::all() {
            for s in &k.steps {
                for text in [step(*s, false, None), step(*s, true, None), step(*s, false, Some(35_000_000))] {
                    assert!(*s == Step::Nothing || (text.len() > 10 && !text.starts_with("step-")), "{s:?}: {text}");
                }
            }
        }
        assert!(step(Step::OnePress, false, Some(35_000_000)).contains("34"), "how much it is, before anybody loads it");
        assert!([HD, PACK, solid::MODELS, solid::FREE].iter().all(|id| known::find(id).is_some()));
    }

    /// The menu of a game shows only what is for this game: what 3D needs has to be in all that can be seen in it.
    #[test]
    fn what_3d_needs_is_in_every_menu_that_has_it() {
        for id in [solid::MODELS, solid::FREE] {
            let games = &known::find(id).unwrap().games;
            assert!(["s1", "s2", "s4"].iter().all(|g| games.iter().any(|x| x == g)), "{id}: {games:?}");
        }
    }
}

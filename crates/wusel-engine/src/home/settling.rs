// SPDX-License-Identifier: GPL-3.0-or-later

//! What the program does by itself while a game is set up (the page `landscape`): our own copy of the game ([`super::own`]), and
//! for Settlers IV the finer pictures of its community, from the site of their makers, who have allowed it and are named there.
//! The pictures go on being loaded during a match; after a restart both go on where they stopped, until they are there or
//! somebody has stopped them. Not on a phone: there the page has a button for the pictures, and the games stay where they are.
//! Whoever has done without the pictures gets them in the same way from the line "Graphics" in the settings.

use super::{Home, folders, gather, own, sources::HD};
use crate::{hd, remembered};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use wusel_files::carry;
use wusel_library::{Error, Result, download, http::Client, known};
use wusel_match::{GameId, files};
use wusel_menu::world::{Fetch, Getting, Settles, tag};

/// In what is remembered: games whose menu was opened once, and what is still to come.
const SETTLED: &str = "settled";
const FINER: &str = "finer-wanted";
const COPIES: &str = "copies-wanted";
/// Somebody had changed the game: at the next start it may be whole again.
const LATER: &str = "copies-later";
/// Its name while it is there.
const FILE: &str = "hd-patch.zip";
/// So much of the bar is for loading them; the rest is for unpacking.
const LOADED: f32 = 0.8;
/// The pages that show how far it is, and how often that is looked up for them.
const SHOWN: [&str; 8] = ["bought", "games", "files", "anew", "missing", "landscape", "options", "topic"];
const OFTEN: Duration = Duration::from_millis(150);

/// The pictures are being loaded.
#[derive(Default)]
struct Loading {
    stop: download::Stop,
    done: AtomicU64,
    all: AtomicU64,
    end: OnceLock<Result<PathBuf>>,
}

/// It does not belong to the pages, which go when a match begins.
static LOADING: Mutex<Option<Arc<Loading>>> = Mutex::new(None);

fn loading() -> Option<Arc<Loading>> {
    LOADING.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// It is in the folder for what is not complete: so what is unpacked there has one step to its place.
fn file() -> PathBuf {
    wusel_formats::home::copies().join(carry::UNFINISHED).join(FILE)
}

/// While it is not complete.
fn part() -> PathBuf {
    file().with_extension("part")
}

fn is_file_of(name: &str) -> bool {
    [file(), part()].iter().any(|f| f.file_name().is_some_and(|n| n == name))
}

/// Somebody still wants to go on with this, which lies there under this name.
pub(super) fn wants(name: &str) -> bool {
    is_file_of(name) && !wanted(FINER).is_empty() || own::is_outdated(name) || wanted(COPIES).iter().any(|t| own::title(t) == name || t == tag(GameId::S4) && name == own::title(HD))
}

/// Right now, by this program.
pub(super) fn is_loading(name: &str) -> bool {
    is_file_of(name) && loading().is_some()
}

/// Up to 0.5 the file lay in this folder. Whoever does not want it any more has no use for what came of it.
pub(super) fn tidy(data: &Path) {
    if wanted(FINER).is_empty() {
        [FILE, "hd-patch.part"].iter().for_each(|f| _ = std::fs::remove_file(data.join(f)));
    }
}

/// What came of it goes on in the new place, also from another disk.
fn bring_over(data: &Path) -> std::io::Result<()> {
    for (old, new) in [(data.join(FILE), file()), (data.join("hd-patch.part"), part())] {
        if !old.is_file() {
            continue;
        }
        if !new.exists() && wusel_files::rename(&old, &new).is_err() {
            // (never half of it: that would go on in the wrong place)
            let half = new.with_extension("moving");
            std::fs::copy(&old, &half).inspect_err(|_| _ = std::fs::remove_file(&half))?;
            wusel_files::rename(&half, &new)?;
        }
        _ = std::fs::remove_file(&old);
    }
    Ok(())
}

/// It is the file that the program has loaded.
pub(super) fn is_loaded(path: &std::path::Path) -> bool {
    path == file()
}

fn load(l: &Loading) -> Result<PathBuf> {
    let b = known::find(HD).and_then(|k| k.browser.as_ref()).ok_or(Error::Gone)?;
    let to = file();
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    if let Err(e) = bring_over(&gather::library_folders().data) {
        log::warn!("what was loaded of the HD graphics before: {e}");
    }
    // (it was loaded before, and the program ended while it was unpacked)
    if to.is_file() {
        return Ok(to);
    }
    let url = b.address("wusel-engine")?;
    let part = part();
    let watch = download::Watch {
        stop: &l.stop,
        progress: &|done, all| {
            l.done.store(done, Ordering::Relaxed);
            l.all.store(all, Ordering::Relaxed);
        },
    };
    let want = download::Want { url: &url, hosts: std::slice::from_ref(&b.host), bytes: b.bytes, sha256: "", repacked: true };
    download::load(&Client::new("wusel-engine"), want, &part, &watch)?;
    std::fs::rename(&part, &to)?;
    Ok(to)
}

/// Games (`s4`) that are here and whose menu nobody has opened yet. Whoever had the program before there was such a page has
/// seen the menus of all games that are here.
pub(super) fn unsettled() -> Vec<String> {
    let here: Vec<String> = GameId::ALL.into_iter().filter(|g| *g != GameId::Wl && files::folder(*g).is_some()).map(|g| tag(g).to_owned()).collect();
    if remembered::get(SETTLED).is_null() && crate::settings::first_launch_done() {
        remembered::set(SETTLED, json!(here));
    }
    let known = remembered::get(SETTLED);
    here.into_iter().filter(|t| !known.as_array().is_some_and(|all| all.iter().any(|k| k == t))).collect()
}

fn wanted(what: &str) -> Vec<String> {
    remembered::get(what).as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect()
}

fn want(what: &str, tag: &str, on: bool) {
    let mut all = wanted(what);
    all.retain(|t| t != tag);
    if on {
        all.push(tag.into());
    }
    remembered::set(what, json!(all));
}

impl Home {
    /// Somebody opens the menu of this game for the first time.
    pub(super) fn settle(&mut self, game: GameId) {
        self.settling = Some(game);
        // (the page asks about the finer pictures, nowhere else than on a computer)
        if !folders::phone() {
            self.fetch_copy(game, true);
        }
    }

    /// The player has bought these: our copies of them are made, one after the other.
    pub(super) fn confirmed(&mut self, games: &[GameId]) {
        own::confirm(games);
        self.menu.world.to_confirm = own::to_confirm();
        // (first a folder that was there already, or a copy of an earlier version: nothing else would look at them afterwards)
        self.complete_copies();
        for g in games {
            self.fetch_copy(*g, true);
        }
    }

    pub(super) fn settled(&mut self, game: GameId) {
        want(SETTLED, tag(game), true);
        self.settling = None;
    }

    pub(super) fn fetch(&mut self, finer: bool, on: bool) {
        match self.settling {
            _ if finer => self.fetch_finer(on),
            Some(game) => self.fetch_copy(game, on),
            None => {}
        }
    }

    fn fetch_finer(&mut self, on: bool) {
        self.finer_failed = None;
        want(FINER, HD, on);
        match (on, loading()) {
            (true, None) => begin(),
            (false, Some(l)) => {
                l.stop.cancel();
                *LOADING.lock().unwrap_or_else(PoisonError::into_inner) = None;
            }
            (false, None) if self.awaits_finer() => self.stop_handing(),
            _ => {}
        }
    }

    fn fetch_copy(&mut self, game: GameId, on: bool) {
        want(COPIES, tag(game), on && self.menu.world.own_copies.is_some() && own::is_confirmed(game) && own::awaits_copy(game));
        if on { self.go_on_copying() } else { self.own_step(wusel_menu::OwnStep::Stop) }
    }

    /// The next copy that is still to come, or the use of one that has come during a match.
    pub(super) fn go_on_copying(&mut self) {
        for t in wanted(COPIES) {
            let Some(game) = gather::game_of(&t) else { continue };
            if self.takes_copy(game) && !own::lacks_rest(game) {
                want(COPIES, &t, false);
            } else if self.copy_one(game) {
                return;
            }
        }
    }

    /// Whatever became of the copy that was made: it is not tried again. (`stopped`: the program ends, or somebody wants it so.)
    pub(super) fn copied(&mut self, stopped: bool) {
        let now = self.menu.world.own_copies.as_ref().and_then(|c| c.now.as_ref()).map(|n| n.0.clone());
        if let Some(t) = now.filter(|_| !stopped) {
            // (the HD graphics come with their game)
            want(COPIES, if t == HD { tag(GameId::S4) } else { &t }, false);
        }
    }

    /// The game that is copied now is not as in any edition we know.
    pub(super) fn copy_later(&mut self) {
        if let Some((t, _)) = self.menu.world.own_copies.as_ref().and_then(|c| c.now.as_ref()) {
            want(LATER, t, true);
        }
    }

    /// The program begins, or a match is over.
    pub(super) fn resume_settling(&mut self) {
        for t in wanted(LATER) {
            want(LATER, &t, false);
            want(COPIES, &t, true);
        }
        if !wanted(FINER).is_empty() && loading().is_none() && !hd::there().is_some() && !folders::phone() {
            begin();
        }
        self.go_on_copying();
    }

    /// Every frame. True if the page has to be drawn again.
    pub(super) fn look_settling(&mut self) -> bool {
        if let Some(l) = loading()
            && let Some(end) = l.end.get()
        {
            *LOADING.lock().unwrap_or_else(PoisonError::into_inner) = None;
            match end {
                Ok(path) => self.set_up_loaded(HD, path.clone()),
                Err(Error::Stopped) => {}
                Err(e) => {
                    log::warn!("the HD graphics: {e}");
                    self.finer_failed = Some(why(e));
                }
            }
        }
        if hd::there().is_some() && !wanted(FINER).is_empty() && !self.awaits_finer() {
            want(FINER, HD, false);
            _ = std::fs::remove_file(file());
            _ = file().parent().map(std::fs::remove_dir);
        }
        let now = self.settling.map(|game| Settles { copy: self.copy_of(game) });
        let mut changed = self.menu.world.settling != now;
        if changed {
            self.menu.settling(&mut self.ui, now);
        }
        // (the file system is asked for it)
        let due = self.got.is_none_or(|t| t.elapsed() >= OFTEN);
        if due && SHOWN.contains(&self.menu.page()) {
            self.got = Some(Instant::now());
            let now = self.getting();
            if self.menu.world.getting != now {
                self.menu.getting(&mut self.ui, now);
                changed = true;
            }
        }
        changed
    }

    /// How far everything is that the program makes of the games.
    pub(super) fn getting(&self) -> Getting {
        let copies = self.menu.world.own_copies.as_ref();
        // (the HD graphics come with their game)
        let now = copies.and_then(|c| c.now.as_ref()).and_then(|n| if n.0 == HD { Some(GameId::S4) } else { gather::game_of(&n.0) });
        let wanted = wanted(COPIES);
        // (nobody waits for a copy of what cannot be copied; only as long as such a folder may still become one of ours)
        let comes = |g: GameId| own::awaits_copy(g) && (own::can_copy(g) || self.tends_copies());
        let waits = |g: &GameId| copies.is_some() && (now == Some(*g) || wanted.iter().any(|t| t == tag(*g)) && comes(*g));
        let here = || GameId::ALL.into_iter().filter(|g| files::folder(*g).is_some());
        let names = |all: Vec<GameId>| all.into_iter().map(|g| tag(g).to_owned()).collect();
        Getting {
            done: names(here().filter(|g| !waits(g) && (own::has_copy(*g) || own::stands_alone(*g))).collect()),
            waits: names(here().filter(waits).collect()),
            finer: files::folder(GameId::S4).map(|_| self.finer()),
            finer_bytes: known::find(HD).and_then(|k| k.browser.as_ref()).map_or(0, |b| b.bytes),
            tenth: files::tenth().is_some(),
        }
    }

    /// They cannot be set up. Without room for them the file stays, for another try; a broken one goes.
    pub(super) fn finer_failed(&mut self, e: &Error) {
        want(FINER, HD, false);
        if !matches!(e, Error::NoRoom { .. }) {
            _ = std::fs::remove_file(file());
        }
        self.finer_failed = Some(why(e));
    }

    fn finer(&self) -> Fetch {
        let rounded = |part: f32| Fetch::Coming((part * 100.0).round() / 100.0);
        if hd::there().is_some() {
            return Fetch::Here;
        }
        if let Some(l) = loading() {
            let (done, all) = (l.done.load(Ordering::Relaxed) as f32, l.all.load(Ordering::Relaxed).max(1) as f32);
            return rounded(done / all * LOADED);
        }
        match &self.finer_failed {
            _ if self.awaits_finer() => rounded(LOADED + (1.0 - LOADED) * self.shelf.library.handing().map_or(0.0, |h| h.1)),
            Some(why) => Fetch::Failed(why.clone()),
            None => Fetch::Away,
        }
    }

    fn awaits_finer(&self) -> bool {
        self.is_awaited(&file())
    }

    fn copy_of(&self, game: GameId) -> Option<Fetch> {
        let c = self.menu.world.own_copies.as_ref().filter(|_| !own::stands_alone(game))?;
        Some(match &c.now {
            _ if own::has_copy(game) => Fetch::Here,
            Some((t, part)) if t == tag(game) => Fetch::Coming(*part),
            _ => c.failed.clone().map_or(Fetch::Away, Fetch::Failed),
        })
    }
}

/// Why the pictures are not there, as the pages say it.
fn why(e: &Error) -> String {
    if let Error::NoConnection { .. } = e { tr!("page-finer-failed-text") } else { super::library::why(e) }
}

fn begin() {
    let l = Arc::new(Loading::default());
    *LOADING.lock().unwrap_or_else(PoisonError::into_inner) = Some(l.clone());
    let work = move || _ = l.end.set(load(&l));
    if let Err(e) = std::thread::Builder::new().name("finer pictures".into()).spawn(work) {
        log::error!("no thread for the HD graphics: {e}");
    }
}

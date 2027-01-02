// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the games are, as the player tells it: the system's window for
//! folders, what is wrong with the one somebody chose, and games that came
//! while the player was elsewhere (a phone's settings, a file manager).

use super::{Home, gather, window};
use crate::settings;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};
use wusel_match::{GameId, files, folders};
use wusel_menu::world::GameFiles;

/// Hundredths of a pixel per millimetre of a screen that is held in the
/// hands; 0: nobody knows.
static DENSITY: AtomicU32 = AtomicU32::new(0);

/// How much larger than usual the system of a computer shows everything, in
/// hundredths; 0: a television, where people sit far away.
static SCALE: AtomicU32 = AtomicU32::new(100);

/// A phone or a tablet, also one that is only played for a picture.
pub fn phone() -> bool {
    crate::touch::is_phone() || density() > 0.0
}

/// Pixels per millimetre, 0 if nobody knows (all computers).
pub fn density() -> f32 {
    DENSITY.load(Ordering::Relaxed) as f32 / 100.0
}

pub fn set_density(mm: f32) {
    DENSITY.store((mm * 100.0) as u32, Ordering::Relaxed);
}

pub fn scale() -> f32 {
    SCALE.load(Ordering::Relaxed) as f32 / 100.0
}

pub fn set_scale(scale: f32) {
    SCALE.store((scale * 100.0).round() as u32, Ordering::Relaxed);
}

/// Settlers IV is here without its program, which has the names of its texts
/// and buttons. (On a computer, where people play it from its own folder, it
/// may start without them.)
pub fn lacks_exe() -> bool {
    phone() && files::folder(GameId::S4).is_some_and(|f| wusel_formats::install::exe_path(&f).is_none())
}

/// Search all places again, those of the player's own choice first.
pub fn look_again() {
    files::forget();
    #[cfg(target_os = "android")]
    crate::android::locate_data();
    window::use_folders();
}

/// A search for the games that nobody waits for.
pub(super) struct Search {
    found: Receiver<Vec<GameFiles>>,
    since: Instant,
    /// The player was away once more meanwhile.
    again: bool,
}

/// Search all places again in a thread of its own: on a phone that can take seconds, and the
/// system ends a program that does not answer. The pages go on with what was found before.
fn search_beside() -> Option<Search> {
    let (tx, found) = std::sync::mpsc::channel();
    let search = move || {
        #[cfg(target_os = "android")]
        {
            files::look_again(crate::android::games_folders());
            crate::android::locate_data();
        }
        #[cfg(not(target_os = "android"))]
        files::look_again([]);
        window::use_folders();
        _ = tx.send(gather::games());
    };
    std::thread::Builder::new().name("games".into()).spawn(search).ok()?;
    Some(Search { found, since: Instant::now(), again: false })
}

/// What the player is to choose in the system's window.
#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    /// The folder of this game; empty: of any.
    Game(String),
    /// Files to hand over, for this source if somebody was at one.
    Files(Option<String>),
    /// The same with a folder.
    Shelf(Option<String>),
    /// Where the program is to go (`setup.rs`).
    Place,
    /// Where to put one's own edition (`edition.rs`).
    Edition,
}

/// In place of the tag of a game: the folder for the program.
const INSTALLED: &str = "setup";
const EDITION: &str = "setup-edition";

/// What came of the system's window for folders.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
enum Answer {
    Folder(PathBuf),
    Files(Vec<PathBuf>),
    /// A place that is no folder of this machine.
    Elsewhere,
    Closed,
    /// The system has no such window.
    Nothing,
}

/// The window for folders or files that is open.
pub(super) struct Asked {
    what: Wanted,
    since: Instant,
    /// `None`: on Android the activity has the answer.
    from: Option<Receiver<Option<Vec<PathBuf>>>>,
}

/// At start: while a phone's window for folders is open, the system may end
/// the app, and gives its answer to the next one.
pub(super) fn left_open() -> Option<Asked> {
    cfg!(target_os = "android").then(|| Asked { what: Wanted::Game(String::new()), since: Instant::now(), from: None })
}

/// A window that is closed faster than this was never there.
const BLINK: Duration = Duration::from_millis(400);

impl Asked {
    fn answer(&self) -> Option<Answer> {
        #[cfg(target_os = "android")]
        if self.from.is_none() && matches!(self.what, Wanted::Files(_)) {
            return crate::android::take_files().map(|f| if f.is_empty() { Answer::Closed } else { Answer::Files(f) });
        }
        #[cfg(target_os = "android")]
        if self.from.is_none() {
            return crate::android::take_folder().map(|address| match folders::of_tree(&address, &crate::android::storage()) {
                _ if address.is_empty() => Answer::Closed,
                Some(folder) => Answer::Folder(folder),
                None => Answer::Elsewhere,
            });
        }
        match self.from.as_ref()?.try_recv() {
            Ok(Some(all)) if matches!(self.what, Wanted::Files(_)) => Some(Answer::Files(all)),
            Ok(Some(all)) => Some(all.into_iter().next().map_or(Answer::Closed, Answer::Folder)),
            Ok(None) if self.since.elapsed() < BLINK => Some(Answer::Nothing),
            Ok(None) => Some(Answer::Closed),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Answer::Nothing),
        }
    }
}

/// Finds the folder in which that window opens; on its thread, as this may take a while.
#[cfg(not(target_os = "android"))]
type Start = Box<dyn FnOnce() -> Option<PathBuf> + Send>;

/// The system's window for folders, or for files, on a thread of its own: the
/// pages go on behind it.
#[cfg(not(target_os = "android"))]
fn dialog(window: &winit::window::Window, title: String, start: Start, files: bool) -> Option<Receiver<Option<Vec<PathBuf>>>> {
    #[cfg(any(windows, target_os = "linux"))]
    let ask = {
        let mut d = rfd::FileDialog::new().set_title(title).set_parent(window);
        move || {
            if let Some(start) = start() {
                d = d.set_directory(start);
            }
            if files { d.pick_files() } else { d.pick_folder().map(|f| vec![f]) }
        }
    };
    #[cfg(target_os = "macos")]
    let ask = {
        _ = (window, start);
        move || {
            // (the title is an argument, no part of the script)
            let script: &[&str] = if files {
                &[
                    "on run argv",
                    "activate",
                    "set all to \"\"",
                    "repeat with f in (choose file with prompt (item 1 of argv) with multiple selections allowed)",
                    "set all to all & POSIX path of f & linefeed",
                    "end repeat",
                    "return all",
                    "end run",
                ]
            } else {
                &["on run argv", "activate", "POSIX path of (choose folder with prompt (item 1 of argv))", "end run"]
            };
            let lines = script.iter().flat_map(|l| ["-e", *l]);
            let done = std::process::Command::new("osascript").args(lines).arg(title).stdin(std::process::Stdio::null()).output().ok()?;
            let paths = String::from_utf8(done.stdout).ok()?;
            let all: Vec<PathBuf> = paths.lines().filter(|l| !l.trim().is_empty()).map(PathBuf::from).collect();
            (done.status.success() && !all.is_empty()).then_some(all)
        }
    };
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let ask = {
        _ = (window, title, start, files);
        || None
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("folders".into()).spawn(move || _ = tx.send(ask())).ok()?;
    Some(rx)
}

/// What somebody typed or pasted: with quotes, or from their own folder on.
fn typed(text: &str) -> PathBuf {
    let text = text.trim();
    let bare = ['"', '\''].iter().find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q)).unwrap_or(text);
    match (bare.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => Path::new(&home).join(rest),
        _ => bare.into(),
    }
}

/// Its name in the player's language.
fn name(game: GameId) -> String {
    crate::tr::text(&format!("page-game-{}", wusel_menu::world::tag(game)))
}

/// Why nothing in this folder is what somebody wanted (`None`: any game).
fn wrong(wanted: Option<GameId>, folder: &Path, found: &[(GameId, PathBuf)]) -> String {
    let place = folder.display().to_string();
    let place = place.as_str();
    if let Err(e) = std::fs::read_dir(folder) {
        log::info!("{place}: {e}");
        return tr!("folder-closed", folder = place);
    }
    let Some(game) = wanted else { return tr!("folder-empty", folder = place) };
    let (title, lacks) = (name(game), folders::lacks(game, folder));
    let title = title.as_str();
    if let Some((other, _)) = found.first() {
        return tr!("folder-other", folder = place, game = title, other = name(*other).as_str());
    }
    let all = folders::all_parts(game);
    if lacks.is_empty() || lacks.len() == all.len() {
        return tr!("folder-wrong", folder = place, game = title, parts = all.join(", ").as_str());
    }
    tr!("folder-part", folder = place, parts = lacks.join(", ").as_str())
}

impl Home {
    /// Show the system's window for it.
    pub fn ask_player(&mut self, window: &winit::window::Window, what: Wanted) {
        if self.asked.is_some() && !phone() {
            // (it is still open, maybe behind this one)
            return;
        }
        #[cfg(target_os = "android")]
        let from = {
            _ = window;
            let there = if matches!(what, Wanted::Files(_)) { crate::android::choose_files() } else { crate::android::choose_folder() };
            there.then_some(None)
        };
        #[cfg(not(target_os = "android"))]
        let from = {
            let mut start: Option<Start> = None;
            let (title, near) = match &what {
                Wanted::Game(tag) => {
                    let game = gather::game_of(tag);
                    // where the game is now, or where another one is
                    let near = game.and_then(files::folder).or_else(|| files::installed().first().and_then(|g| files::folder(*g)));
                    (game.map_or_else(|| tr!("folder-title"), name), near.and_then(|f| Some(f.parent()?.to_path_buf())))
                }
                // (what somebody has won in the campaigns)
                Wanted::Files(None) if self.menu.page().starts_with("campaign") => {
                    start = Some(Box::new(super::sources::original_progress));
                    (tr!("hand-progress-title", file = wusel_catalog::ORIGINAL_FILE), None)
                }
                Wanted::Files(_) => (tr!("hand-files-title"), None),
                Wanted::Shelf(_) => (tr!("hand-folder-title"), None),
                Wanted::Place => (tr!("setup-folder-title"), None),
                Wanted::Edition => (tr!("edition-folder-title"), None),
            };
            let start = start.unwrap_or_else(|| Box::new(move || near));
            dialog(window, title, start, matches!(what, Wanted::Files(_))).map(Some)
        };
        match from {
            Some(from) => self.asked = Some(Asked { what, since: Instant::now(), from }),
            None => self.no_window(&what),
        }
    }

    /// The system has no window for it: then the player types a folder, or
    /// draws the file here.
    fn no_window(&mut self, what: &Wanted) {
        match what {
            Wanted::Game(tag) => self.menu.type_folder(&mut self.ui, tag),
            Wanted::Shelf(_) => self.menu.type_folder(&mut self.ui, ""),
            Wanted::Place => self.menu.type_folder(&mut self.ui, INSTALLED),
            Wanted::Edition => self.menu.type_folder(&mut self.ui, EDITION),
            Wanted::Files(_) => self.error(&tr!("hand-no-window")),
        }
    }

    /// Every frame: has somebody chosen one?
    pub(super) fn look_folder(&mut self) {
        let Some(answer) = self.asked.as_ref().and_then(Asked::answer) else { return };
        let Some(asked) = self.asked.take() else { return };
        self.chosen(answer, asked.what);
    }

    /// For a script, which has no window: the question stays open.
    pub(super) fn keep_question(&mut self, what: Wanted) {
        self.asked = Some(Asked { what, since: Instant::now(), from: None });
    }

    /// The script's answer to it. False: nobody has asked for a folder.
    pub(super) fn answer_with(&mut self, folder: &Path) -> bool {
        let Some(asked) = self.asked.take_if(|a| a.from.is_none() && !matches!(a.what, Wanted::Files(_))) else { return false };
        self.chosen(Answer::Folder(folder.into()), asked.what);
        true
    }

    fn chosen(&mut self, answer: Answer, what: Wanted) {
        match (answer, what) {
            (Answer::Folder(folder), Wanted::Game(tag)) => self.take_folder(&tag, &folder),
            (Answer::Folder(folder), Wanted::Files(source) | Wanted::Shelf(source)) => self.hand_over(vec![folder], source, false),
            (Answer::Files(files), Wanted::Files(source) | Wanted::Shelf(source)) => self.hand_over(files, source, false),
            (Answer::Files(files), Wanted::Game(_)) => self.hand_over(files, None, false),
            (Answer::Folder(folder), Wanted::Place) => self.setup_folder(&folder),
            (Answer::Folder(folder), Wanted::Edition) => self.edition_folder(&folder),
            (Answer::Files(_), Wanted::Place | Wanted::Edition) => {}
            (Answer::Elsewhere, _) => self.error(&tr!("folder-elsewhere")),
            (Answer::Closed, _) => {}
            (Answer::Nothing, what) => self.no_window(&what),
        }
    }

    /// The folder of a game as text (`tag` empty: whatever is in it), or none:
    /// look for it again.
    pub(super) fn folder(&mut self, tag: &str, folder: &str) {
        if tag == EDITION {
            if !folder.trim().is_empty() {
                self.edition_folder(&typed(folder));
            }
            return;
        }
        if tag == INSTALLED {
            if !folder.trim().is_empty() {
                self.setup_folder(&typed(folder));
            }
            return;
        }
        if !folder.trim().is_empty() {
            let folder = typed(folder);
            // (without a game it may be a folder with maps as well)
            if tag.is_empty() && self.menu.page() == "sources" && folders::games_in(&folder).is_empty() {
                return self.hand_over(vec![folder], None, false);
            }
            return self.take_folder(tag, &folder);
        }
        if let Some(game) = gather::game_of(tag) {
            settings::update(|s| _ = s.folders.remove(tag));
            files::unchoose(game);
        }
        look_again();
        self.games_changed();
    }

    /// A folder may have several games: all that are new here count.
    fn take_folder(&mut self, tag: &str, folder: &Path) {
        let wanted = gather::game_of(tag);
        let found = folders::games_in(folder);
        let new: Vec<_> = found.iter().filter(|(g, _)| wanted == Some(*g) || wanted.is_none() || files::folder(*g).is_none()).cloned().collect();
        for (game, folder) in &new {
            let tag = wusel_menu::world::tag(*game);
            // the one from before stays in the list of copies
            files::folder(*game).filter(|f| f != folder).iter().for_each(|f| super::sources::keep_folder(f));
            settings::update(|s| _ = s.folders.insert(tag.into(), folder.clone()));
            files::choose(*game, folder.clone());
        }
        if !new.is_empty() {
            self.games_changed();
            self.look_at_files_again();
            self.menu.games_found(&mut self.ui);
        }
        if found.is_empty() || wanted.is_some_and(|w| !found.iter().any(|f| f.0 == w)) {
            self.error(&wrong(wanted, folder, &found));
        }
    }

    /// The player comes back from elsewhere, maybe with a game or with leave to
    /// see the files.
    pub fn returned(&mut self) {
        // (they may have copied something elsewhere)
        self.clip.known = false;
        let shown = ["files", "sources", "bought", "games", "missing"].contains(&self.menu.page());
        // (a computer's disks are large, and people go to and fro all the time)
        if self.at_bench() || !(phone() || shown && files::installed().is_empty()) {
            return;
        }
        match &mut self.searching {
            // (one return is told of twice, by the window and by the focus)
            Some(s) => s.again |= s.since.elapsed() > Duration::from_secs(1),
            None => self.searching = search_beside(),
        }
    }

    /// Every frame: has the search found something else than before?
    pub(super) fn look_games(&mut self) {
        let Some(s) = self.searching.as_ref().filter(|_| !self.at_bench()) else { return };
        let games = match s.found.try_recv() {
            Err(TryRecvError::Empty) => return,
            games => games,
        };
        self.searching = if s.again { search_beside() } else { None };
        let no_access = no_access();
        if games.is_err() || games.is_ok_and(|g| (no_access, &g) == (self.menu.world.no_access, &self.menu.world.games)) {
            return;
        }
        self.games_changed();
        if ["files", "bought", "games", "missing"].contains(&self.menu.page()) {
            self.menu.games_found(&mut self.ui);
        }
    }
}

/// The system does not let us see the player's files yet.
pub(super) fn no_access() -> bool {
    #[cfg(target_os = "android")]
    return crate::android::needs_all_files_access();
    #[cfg(not(target_os = "android"))]
    false
}

/// Let the player change that.
pub(super) fn ask_access() {
    #[cfg(target_os = "android")]
    crate::android::ask_files_access();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_folders() {
        assert_eq!(typed(" \"C:\\Games\\S4\" "), PathBuf::from("C:\\Games\\S4"));
        assert_eq!(typed("'/games/the settlers'"), PathBuf::from("/games/the settlers"));
        assert_eq!(typed("/games/it's"), PathBuf::from("/games/it's"));
        assert_eq!(typed("\""), PathBuf::from("\""));
        if let Some(home) = std::env::var_os("HOME") {
            assert_eq!(typed("~/games"), Path::new(&home).join("games"));
        }
    }

    /// Plain words for each kind of wrong folder.
    #[test]
    fn what_is_wrong_with_a_folder() {
        let dir = std::env::temp_dir().join(format!("wusel-wrong-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        for f in ["part/Gfx", "four/Gfx", "four/Map", "other"] {
            std::fs::create_dir_all(dir.join(f)).unwrap();
        }
        let of = |wanted, f: &str| wrong(wanted, &dir.join(f), &folders::games_in(&dir.join(f)));
        let s4 = Some(GameId::S4);
        assert!(of(s4, "part").contains("Map") && !of(s4, "part").contains("Gfx"), "{}", of(s4, "part"));
        assert!(of(s4, "other").contains("Gfx, Map"), "{}", of(s4, "other"));
        assert!(of(Some(GameId::S2), "four").contains(&name(GameId::S4)), "{}", of(Some(GameId::S2), "four"));
        let all = [of(s4, "part"), of(s4, "other"), of(Some(GameId::S2), "four"), of(None, "other"), of(None, "nowhere")];
        for (n, a) in all.iter().enumerate() {
            assert!(a.contains(&dir.display().to_string()), "{a}");
            assert!(all[..n].iter().all(|b| a != b), "{a}");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

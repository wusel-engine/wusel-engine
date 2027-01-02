// SPDX-License-Identifier: GPL-3.0-or-later

//! "Everything as on the first day": what the player chooses goes into a folder
//! (`before-reset-<date>`), from which the same page brings it back.
//!
//! Settings and savegames are in use while the program runs. So the page only
//! leaves a note ([`order`]) and the program starts again; the next one does it
//! ([`begin`]) before anything has read a file.
//!
//! A release that changes much begins like that for everybody, once ([`ROUND`]): whoever has played before agrees to it on
//! the first page, and keeps their language and where their games are, nothing else of the settings: what is asked at the first
//! start is asked again.
//!
//! `--clean`: a start as on the first day that leaves all of this alone ([`clean`]).

use crate::{options, paths, platform, updater};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// What can go. The menu has a text for each (`page-part-<name>`).
pub const PARTS: [&str; 6] = ["settings", "presets", "minds", "library", "saves", "replays"];

const NOTE: &str = "reset.json";
const CONTENTS: &str = "contents.json";
const FOLDER: &str = "before-reset-";
/// Counted up in a release that everybody is to begin with new settings. How many of them somebody has been through stands in
/// a file of its own ([`MARK`]): the settings go, and older ones can come back.
const ROUND: u32 = 2;
const MARK: &str = "fresh-start";
/// Set while the program runs with `--clean`, also for those it starts.
const CLEAN: &str = "WUSEL_CLEAN";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    /// These parts go into a folder.
    Reset(Vec<String>),
    /// The settings do, because this release changes much.
    Once,
    /// What is in this folder comes back.
    Back(String),
    /// What is made again by itself goes.
    Clear,
}

/// What a folder has, written before the first file moves.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Contents {
    /// Unix seconds.
    when: i64,
    parts: Vec<String>,
    /// Whose savegames and options these are, where a platform has a folder for every player.
    player: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Earlier {
    pub folder: String,
    /// Unix seconds.
    pub when: i64,
    pub parts: Vec<String>,
}

/// The machine's folder and the player's; mostly the same one.
struct Homes {
    own: PathBuf,
    player: PathBuf,
}

/// The two in a folder of things that were put aside.
const OWN: &str = "machine";
const PLAYER: &str = "player";

impl Homes {
    fn here() -> Homes {
        Homes { own: paths::user_dir(), player: platform::get().save_dir() }
    }

    fn of(&self, whose: &str) -> &Path {
        if whose == PLAYER { &self.player } else { &self.own }
    }

    /// The files of a part: whose they are, and where in that folder.
    fn files(&self, part: &str) -> Vec<(&'static str, PathBuf)> {
        let one = |whose, name: &str| (whose, PathBuf::from(name));
        let all_in = |whose, folder: &str| {
            let home = self.of(whose);
            let inside = |f: PathBuf| Some((whose, f.strip_prefix(home).ok()?.to_path_buf()));
            updater::walk(&home.join(folder)).into_iter().filter_map(inside).collect::<Vec<_>>()
        };
        // (a built-in preset with changes is how things are set now, not something people have made)
        let changed = |f: &Path| f.parent().is_some_and(|p| p.ends_with("presets")) && f.file_stem().and_then(|s| s.to_str()).is_some_and(|s| wusel_options::working(s).is_some());
        let mut all = match part {
            "settings" => {
                let mut all = vec![one(OWN, "settings.cfg"), one(OWN, "controls.txt"), one(PLAYER, "options.cfg"), one(OWN, "remembered.json")];
                all.extend(all_in(OWN, "presets").into_iter().filter(|f| changed(&f.1)));
                all
            }
            // (and the templates of whole matches, and what somebody sets at their beginning)
            "presets" => all_in(OWN, "presets").into_iter().filter(|f| !changed(&f.1)).chain(all_in(OWN, "matches")).chain(all_in(OWN, "starts")).collect(),
            "minds" => all_in(OWN, "minds"),
            "library" => all_in(PLAYER, "library"),
            "saves" => all_in(PLAYER, "saves"),
            "replays" => all_in(OWN, "replays"),
            _ => Vec::new(),
        };
        all.retain(|(whose, f)| self.of(whose).join(f).is_file());
        all
    }

    /// A folder of its own for what is put aside now.
    fn new_folder(&self, when: i64) -> PathBuf {
        let day = crate::dates::day_at(when);
        let name = |n: u32| self.own.join(if n < 2 { format!("{FOLDER}{day}") } else { format!("{FOLDER}{day}-{n}") });
        (1..).map(name).find(|p| !p.exists()).unwrap_or_else(|| name(1))
    }

    /// `None`: there was nothing.
    fn put_aside(&self, parts: &[String], when: i64) -> Result<Option<PathBuf>> {
        let files: Vec<_> = parts.iter().flat_map(|p| self.files(p)).collect();
        if files.is_empty() {
            return Ok(None);
        }
        let folder = self.new_folder(when);
        let contents = Contents { when, parts: parts.to_vec(), player: self.player.clone() };
        wusel_files::replace(&folder.join(CONTENTS), serde_json::to_string_pretty(&contents)?.as_bytes()).with_context(|| format!("{}", folder.display()))?;
        for (whose, f) in files {
            transfer(&self.of(whose).join(&f), &folder.join(whose).join(&f));
        }
        Ok(Some(folder))
    }

    /// The settings are exchanged with those of now, everything else comes beside what there is now.
    fn bring_back(&self, name: &str, when: i64) -> Result<()> {
        let earlier = earlier_in(&self.own).into_iter().find(|e| e.folder == name).context("it is not here")?;
        let folder = self.own.join(name);
        let contents = Contents::read(&folder).context("nobody knows what is in it")?;
        let settings = "settings".to_string();
        if earlier.parts.contains(&settings) {
            self.put_aside(&[settings], when)?;
        }
        let player = if contents.player.is_dir() { &contents.player } else { &self.player };
        for (whose, home) in [(OWN, &self.own), (PLAYER, player)] {
            let from = folder.join(whose);
            if whose == OWN {
                join_marks(&from.join("presets"), &home.join("presets"))?;
            }
            for f in updater::walk(&from) {
                let Ok(inside) = f.strip_prefix(&from) else { continue };
                transfer(&f, &free(&home.join(inside), &f));
            }
        }
        // (whatever could not be moved stays, and so does the way back)
        if [OWN, PLAYER].iter().all(|w| updater::walk(&folder.join(w)).is_empty()) {
            std::fs::remove_dir_all(&folder)?;
        }
        Ok(())
    }

    fn carry_out(&self, order: &Order, when: i64) -> Result<()> {
        match order {
            Order::Reset(parts) => self.put_aside(parts, when).map(|f| log::info!("as on the first day: {parts:?} went to {f:?}")),
            Order::Once => {
                let kept = crate::settings::kept_for_all(&paths::text_of(&self.own.join("settings.cfg")));
                let folder = self.put_aside(&["settings".to_string()], when)?;
                // (first of all: from now on nobody is asked again)
                note_round(&self.own)?;
                wusel_files::replace(&self.own.join("settings.cfg"), kept.as_bytes())?;
                log::info!("new settings for a new release: the old ones went to {folder:?}");
                Ok(())
            }
            Order::Clear => {
                crate::whereabouts::clear_cache(&wusel_formats::home::cache());
                Ok(())
            }
            Order::Back(name) => self.bring_back(name, when).map(|()| log::info!("{name} is back")),
        }
    }
}

impl Contents {
    fn read(folder: &Path) -> Option<Contents> {
        serde_json::from_slice(&std::fs::read(folder.join(CONTENTS)).ok()?).ok()
    }
}

/// Moves a file; one that cannot be moved stays where it is.
fn transfer(from: &Path, to: &Path) {
    let folder = to.parent().unwrap_or(to);
    let copied = || std::fs::copy(from, to).inspect_err(|_| _ = std::fs::remove_file(to)).and_then(|_| std::fs::remove_file(from));
    if let Err(e) = std::fs::create_dir_all(folder).and_then(|()| wusel_files::rename(from, to).or_else(|_| copied())) {
        log::warn!("{} stays where it is: {e}", from.display());
    }
}

/// Stars and groups of the presets are one file: where both have some, those of now count.
fn join_marks(old: &Path, new: &Path) -> Result<()> {
    let file = |of: &Path| of.join("marks.list");
    if file(old).is_file() && file(new).is_file() {
        let store = |of: &Path| options::Store { dir: of.into() };
        let mut all = store(old).marks();
        all.extend(store(new).marks());
        store(new).save_marks(all.iter().map(|(id, m)| (id.as_str(), m)))?;
        std::fs::remove_file(file(old))?;
    }
    Ok(())
}

/// This name, or the next one that nobody has: nothing that is there is overwritten, unless it is
/// the same.
fn free(path: &Path, newcomer: &Path) -> PathBuf {
    let (stem, ending) = (path.file_stem().unwrap_or_default().to_string_lossy(), path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    let name = |n: u32| if n < 2 { path.to_path_buf() } else { path.with_file_name(format!("{stem}-{n}{ending}")) };
    let same = |p: &Path| matches!((std::fs::read(p), std::fs::read(newcomer)), (Ok(a), Ok(b)) if a == b);
    (1..).map(name).find(|p| !p.exists() || same(p)).unwrap_or_else(|| path.to_path_buf())
}

fn earlier_in(own: &Path) -> Vec<Earlier> {
    let folders = std::fs::read_dir(own).into_iter().flatten().flatten();
    let one = |e: std::fs::DirEntry| {
        let folder = e.file_name().into_string().ok().filter(|n| n.starts_with(FOLDER))?;
        let Contents { when, parts, .. } = Contents::read(&e.path())?;
        Some(Earlier { folder, when, parts })
    };
    let mut all: Vec<_> = folders.filter_map(one).collect();
    all.sort_by(|a, b| (b.when, &b.folder).cmp(&(a.when, &a.folder)));
    all
}

/// What was put aside before, the newest first.
pub fn earlier() -> Vec<Earlier> {
    earlier_in(&paths::user_dir())
}

// ------------------------------------------------------- once for everybody

/// Somebody has been through all rounds there are.
fn note_round(own: &Path) -> Result<()> {
    Ok(wusel_files::replace(&own.join(MARK), ROUND.to_string().as_bytes())?)
}

/// Whoever begins now has the new settings already.
pub fn begins_now() {
    if let Err(e) = note_round(&paths::user_dir()) {
        log::warn!("{MARK}: {e}");
    }
}

/// How many rounds somebody has been through. (Pages that a script opens are not to be covered by the question unless the
/// file asks for it.)
fn rounds(own: &Path, scripted: bool) -> u32 {
    let there = std::fs::read_to_string(own.join(MARK)).ok().and_then(|t| t.trim().parse().ok());
    there.unwrap_or(if scripted { ROUND } else { 0 })
}

/// Somebody has played before and is to begin with new settings. Not in a release beside this one, nor with `--clean`: both
/// have a folder of their own.
pub fn is_due() -> bool {
    let own = crate::releases::beside().is_none() && !is_clean();
    own && crate::settings::first_launch_done() && rounds(&paths::user_dir(), std::env::var_os("WUSEL_PAGES").is_some()) < ROUND
}

// ------------------------------------------------------------- starting again

static AGAIN: AtomicBool = AtomicBool::new(false);

/// The next start does it. The caller closes the window.
pub fn order(what: &Order) -> Result<()> {
    wusel_files::replace(&paths::user_dir().join(NOTE), serde_json::to_string(what)?.as_bytes())?;
    AGAIN.store(true, Ordering::Relaxed);
    Ok(())
}

/// At start, before anything reads a file of the player's: do what the last run was asked to.
pub fn begin() {
    let note = paths::user_dir().join(NOTE);
    let Ok(text) = std::fs::read(&note) else { return };
    // (first of all: whatever happens now, the start after this one is a usual one)
    if let Err(e) = std::fs::remove_file(&note) {
        return log::warn!("{}: {e}", note.display());
    }
    let done = serde_json::from_slice(&text).context("the note is damaged").and_then(|o| Homes::here().carry_out(&o, crate::replay::unix_now()));
    if let Err(e) = done {
        log::warn!("as on the first day: {e:#}");
    }
}

/// After the window has closed: start again if somebody has asked for something ([`order`]).
pub fn run_again() {
    if !AGAIN.swap(false, Ordering::Relaxed) {
        return;
    }
    #[cfg(target_os = "android")]
    crate::android::restart();
    #[cfg(not(target_os = "android"))]
    {
        let again = wusel_formats::home::program().and_then(|exe| {
            let mut next = wusel_formats::home::command(&exe);
            // (nothing was asked yet)
            next.args(crate::releases::own_arguments(std::env::args_os().skip(1))).env_remove(crate::home::own::WAS_PUT_OFF);
            let mut next = next.spawn()?;
            // (a handheld goes back to its own menu when this program ends)
            if std::env::var_os("WUSEL_PORTMASTER").is_some() {
                next.wait()?;
            }
            Ok(())
        });
        if let Err(e) = again {
            log::warn!("starting again: {e}");
        }
    }
}

// ------------------------------------------------------------------- --clean

/// Runs with files of its own (`--clean`).
pub fn is_clean() -> bool {
    std::env::var_os(CLEAN).is_some()
}

/// `--clean`, first of all at start: an empty folder instead of the player's. It stays until the
/// next such start.
pub fn clean(mut args: impl Iterator<Item = String>) {
    if is_clean() || !args.any(|a| a == "--clean") {
        return;
    }
    let folder = paths::user_dir().join("clean");
    if let Err(e) = std::fs::remove_dir_all(&folder)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("{}: {e}", folder.display());
    }
    // SAFETY: at start, before any other thread of the program runs
    unsafe {
        std::env::set_var("WUSEL_HOME", &folder);
        std::env::set_var(CLEAN, "1");
    }
    log::info!("as on the first day, in {}", folder.display());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temporary(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wusel-fresh-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Everything a player can have, in two folders.
    fn furnished(d: &Path) -> Homes {
        let homes = Homes { own: d.join("own"), player: d.join("accounts/7") };
        let own = ["settings.cfg", "controls.txt", "player-id", "presets/changed-vanilla.json", "presets/castle.json", "presets/marks.list", "presets/deleted/old.json", "minds/fox.json", "remembered.json", "matches/match-1.json", "starts/start-1.json", "maps/my.wmap", "replays/a.wrep", "cache/x"];
        let player = ["options.cfg", "progress.json", "saves/one.wsave", "saves/network/two.wsave", "library/map/7/entry.json"];
        for (home, all) in [(&homes.own, &own[..]), (&homes.player, &player[..])] {
            for f in all {
                std::fs::create_dir_all(home.join(f).parent().unwrap()).unwrap();
                std::fs::write(home.join(f), if f.ends_with(".list") { r#"{"castle":{"star":true}}"#.to_string() } else { format!("old {f}") }).unwrap();
            }
        }
        homes
    }

    fn tree(d: &Path) -> Vec<(String, String)> {
        let read = |f: PathBuf| (f.strip_prefix(d).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read_to_string(&f).unwrap());
        let mut all: Vec<_> = updater::walk(d).into_iter().map(read).collect();
        all.sort();
        all
    }

    fn reset(parts: &[&str]) -> Order {
        Order::Reset(parts.iter().map(|p| p.to_string()).collect())
    }

    #[test]
    fn only_what_is_ticked_goes_and_all_of_it_comes_back() {
        for parts in [&["settings"][..], &["presets"], &["minds", "library"], &["saves", "replays"], &PARTS] {
            let d = temporary("back");
            let homes = furnished(&d);
            let before = tree(&d);
            homes.carry_out(&reset(parts), 1_000_000).unwrap();
            let e = earlier_in(&homes.own);
            assert_eq!((e.len(), e[0].when, e[0].parts.len()), (1, 1_000_000, parts.len()), "{parts:?}");
            // nothing is lost, and what nobody has ticked is where it was
            let gone: Vec<_> = PARTS.iter().filter(|p| homes.files(p).is_empty()).copied().collect();
            assert_eq!(gone, PARTS.iter().filter(|p| parts.contains(p)).copied().collect::<Vec<_>>());
            for kept in ["own/player-id", "own/maps/my.wmap", "own/cache/x", "accounts/7/progress.json"] {
                assert!(d.join(kept).is_file(), "{kept} went with {parts:?}");
            }
            assert_eq!(tree(&d).len(), before.len() + 1);
            homes.carry_out(&Order::Back(e[0].folder.clone()), 1_000_100).unwrap();
            assert_eq!(tree(&d), before, "{parts:?}");
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn a_new_release_asks_once() {
        let d = temporary("once");
        let homes = furnished(&d);
        // a folder with the game, one with another game than it says, one that is gone, and a second copy of a game
        for (folder, file) in [("IV", "Gfx/2.gfx"), ("IV", "Map/x"), ("I", "loca/SPAE.PA")] {
            std::fs::create_dir_all(d.join("games").join(folder).join(file).parent().unwrap()).unwrap();
            std::fs::write(d.join("games").join(folder).join(file), "").unwrap();
        }
        let game = |name: &str| d.join("games").join(name).display().to_string();
        let folders = [("s4", "IV"), ("s2", "I"), ("s3", "III"), ("also-1", "I"), ("also-2", "away")].map(|(tag, name)| format!("folder_{tag} = {}\n", game(name)));
        // as 0.5.5294 wrote it, with something that nobody here knows
        let before = [
            "# Wusel Engine settings\nlanguage = 1\nfx_volume = 30\nscroll_speed = 9\n",
            &folders.concat(),
            "last_map = /maps/a.map\npreset = mine\ncampaign_preset = 0\noriginal = s4\ntest_versions = 1\nauto_updates = off\ngraphics = gl\ngraphics_failed = first\n",
            "crash_reports = 0\nonline_service = 0\nfirst_launch_done = 1\nlast_seen_version = 0.5.5294\nown_menu = original\nsomething_new = 7\n",
        ]
        .concat();
        std::fs::write(homes.own.join("settings.cfg"), &before).unwrap();
        assert_eq!((rounds(&homes.own, false), rounds(&homes.own, true)), (0, ROUND), "a script is not asked");
        std::fs::write(homes.own.join(MARK), "1").unwrap();
        assert!(rounds(&homes.own, false) < ROUND, "whoever was asked for an earlier release");
        homes.carry_out(&Order::Once, 1_000_000).unwrap();
        assert_eq!(rounds(&homes.own, false), ROUND);
        // their language and where their games lie stays, and nothing else of the settings
        let now = std::fs::read_to_string(homes.own.join("settings.cfg")).unwrap();
        assert_eq!(now, format!("language = 1\nfolder_s4 = {}\nfolder_also-1 = {}\npreset = {}\n", game("IV"), game("I"), options::FIRST));
        let new = crate::settings::Settings::parse(&now);
        assert!(!new.first_launch_done && !new.test_versions && new.graphics.is_empty() && new.own.is_empty(), "the first start comes again");

        for kept in ["own/player-id", "own/presets/castle.json", "own/replays/a.wrep", "own/maps/my.wmap", "accounts/7/saves/one.wsave", "accounts/7/progress.json", "accounts/7/library/map/7/entry.json"] {
            assert!(d.join(kept).is_file(), "{kept}");
        }
        // (what is remembered has the pages of the first setup that somebody has been through, and the games they have confirmed)
        for gone in [homes.own.join("controls.txt"), homes.own.join("remembered.json"), homes.own.join("presets/changed-vanilla.json"), homes.player.join("options.cfg")] {
            assert!(!gone.exists(), "{}", gone.display());
        }
        // the old ones can come back, and even then nobody is asked again
        let name = earlier_in(&homes.own)[0].folder.clone();
        homes.carry_out(&Order::Back(name), 1_000_100).unwrap();
        assert_eq!(std::fs::read_to_string(homes.own.join("settings.cfg")).unwrap(), before);
        assert_eq!(rounds(&homes.own, false), ROUND);
        // damaged: once more is better than never
        std::fs::write(homes.own.join(MARK), "?").unwrap();
        assert_eq!(rounds(&homes.own, false), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_came_since_stays() {
        let d = temporary("since");
        let homes = furnished(&d);
        homes.carry_out(&reset(&PARTS), 1_000_000).unwrap();
        let write = |f: &str, text: &str| {
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            std::fs::write(d.join(f), text).unwrap();
        };
        write("own/settings.cfg", "new");
        write("accounts/7/saves/one.wsave", "new");
        write("own/presets/castle.json", "new");
        write("own/presets/marks.list", r#"{"wall":{"star":true}}"#);
        let name = earlier_in(&homes.own)[0].folder.clone();
        homes.carry_out(&Order::Back(name.clone()), 1_000_100).unwrap();
        let read = |f: &str| std::fs::read_to_string(d.join(f)).unwrap();
        // the settings are exchanged
        assert_eq!(read("own/settings.cfg"), "old settings.cfg");
        let now = earlier_in(&homes.own);
        assert_eq!((now.len(), now[0].parts.clone()), (1, vec!["settings".to_string()]));
        assert_eq!(read(&format!("own/{}/machine/settings.cfg", now[0].folder)), "new");
        // and the rest is beside each other
        assert_eq!((read("accounts/7/saves/one.wsave"), read("accounts/7/saves/one-2.wsave")), ("new".into(), "old saves/one.wsave".into()));
        assert_eq!((read("own/presets/castle.json"), read("own/presets/castle-2.json")), ("new".into(), "old presets/castle.json".into()));
        let marks = options::Store { dir: homes.own.join("presets") }.marks();
        assert_eq!(marks.keys().collect::<Vec<_>>(), ["castle", "wall"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_on_one_day_and_nothing_at_all() {
        let d = temporary("twice");
        let homes = furnished(&d);
        homes.carry_out(&reset(&["settings"]), 1_000_000).unwrap();
        homes.carry_out(&reset(&["settings"]), 1_000_001).unwrap();
        assert_eq!(earlier_in(&homes.own).len(), 1, "there was nothing to put aside");
        homes.carry_out(&reset(&["saves"]), 1_000_002).unwrap();
        let all = earlier_in(&homes.own);
        assert_eq!(all.iter().map(|e| e.parts[0].as_str()).collect::<Vec<_>>(), ["saves", "settings"]);
        // a name from outside is no way out of the folder
        for bad in ["", "..", "../accounts", "saves", "before-reset-", "before-reset-/../.."] {
            assert!(homes.carry_out(&Order::Back(bad.into()), 1_000_003).is_err(), "{bad}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

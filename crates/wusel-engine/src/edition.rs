// SPDX-License-Identifier: GPL-3.0-or-later

//! One's own edition: the program, the player's own games, what they have fetched, settings and
//! savegames, each only if they want it, together in one folder that runs from a stick
//! ([`Goods::make`]) or in one ZIP file ([`Goods::pack`]); and all of it back onto a computer
//! ([`Goods::settle`]). It is built like any folder with a portable program
//! (`wusel_formats::home`), so nothing else has to know about it:
//!
//! ```text
//! Wusel Engine/wusel-engine.exe, README.txt …
//! Wusel Engine/portable/                    settings, savegames, maps
//! Wusel Engine/games/The Settlers II/       what we read of each game
//! ```
//!
//! The player's own folders are only read. The page is `home/edition.rs`.

use crate::replay::matches;
use crate::{hd, paths, platform, settings, updater};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, ErrorKind, Read, Result, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use wusel_catalog::Progress;
use wusel_files::carry::{self, Plan, Watch};
use wusel_formats::home;
use wusel_library::{HD_PARTS, store};
use wusel_match::{GameId, copies, files, lends};
use wusel_menu::world::tag;
use wusel_setup::{PROGRAM, Trouble, Wish};

/// What there is besides the games, as the page calls it.
pub const ENGINE: &str = "program";
pub const FETCHED: &str = "fetched";
pub const SETTINGS: &str = "settings";
pub const SAVES: &str = "saves";

/// The graphics that the community has made for IV, and their place in the game.
pub const HD: &str = "hd";
pub const HD_PLACE: [&str; 2] = ["Plugins", "HDPatch"];

/// Of what lies in our own folder. The rest belongs to the settings.
const OF_FETCHED: [&str; 3] = ["library", "maps", "data"];
const OF_SAVES: [&str; 5] = ["saves", "replays", "screenshots", "widelands-scenarios.json", crate::keyring::FOLDER];
/// These need more than copying.
const SETTINGS_FILE: &str = "settings.cfg";
const PROGRESS: [&str; 3] = ["campaigns.json", "campaigns.old.json", "progress.cfg"];
/// Whoever plays on two computers at once is two players, and what the editor saves by itself is not finished; the others come
/// again by themselves.
const LEFT_OUT: [&str; 6] = ["player-id", wusel_setup::MAP_COPIES, "shared", "release-notes.json", "whats-new.json", "campaigns.damaged.json"];

/// These are packed already.
const PACKED: [&str; 13] = ["png", "jpg", "jpeg", "ogg", "mp3", "flac", "zip", "7z", "gz", "webm", "mp4", "bik", matches::EXTENSION];

pub fn hd_plan(from: &Path) -> Plan {
    let parts = HD_PARTS.map(|p| wusel_formats::text::find_ci(from, p).and_then(|p| Some(p.strip_prefix(from).ok()?.to_path_buf())));
    Plan::new(from, &parts.into_iter().flatten().collect::<Vec<_>>())
}

/// What we read of a game, with what this copy lacks and another one has.
pub fn game_plan(game: GameId, from: &Path, lent: &[lends::Files]) -> Plan {
    let plan = Plan::new(from, &copies::needed(game, from));
    lent.iter().fold(plan, |p, l| p.and(Plan::new(&l.from, &l.names), &l.to))
}

fn add_on_place(games: &Path, name: &str) -> PathBuf {
    store::ADD_ONS.iter().fold(games.into(), |p: PathBuf, n| p.join(n)).join(name)
}

fn hd_place(game: &Path) -> PathBuf {
    HD_PLACE.iter().fold(game.into(), |p, n| p.join(n))
}

#[derive(PartialEq)]
enum Of {
    Game(GameId),
    Hd,
    /// What belongs to II and lies in a folder of its own there.
    AddOn(&'static str),
    Ours,
}

struct Piece {
    /// The row of the page it belongs to.
    tag: &'static str,
    plan: Plan,
    of: Of,
}

/// Everything that can be taken.
pub struct Goods {
    pieces: Vec<Piece>,
    /// Folders with what is the player's.
    ours: Vec<PathBuf>,
    /// This one, where a copy of its file is the whole program.
    program: Option<PathBuf>,
}

impl Goods {
    /// Takes a moment on a slow disk.
    pub fn look() -> Goods {
        let mut ours = vec![paths::user_dir(), platform::get().save_dir()];
        ours.dedup();
        let places = crate::home::gather::library_folders().places();
        let games = GameId::ALL.into_iter().filter_map(|g| Some((g, files::folder(g)?, lends::files(g)))).filter(|g| !places.contains(&g.1)).collect();
        let program = std::env::current_exe().ok().filter(|_| cfg!(any(windows, target_os = "linux")));
        let mut goods = Goods::new(ours, games, hd::there().map(|h| h.root.clone()), program);
        for (name, tag) in [(store::TENTH, FETCHED), (store::WIDELANDS, tag(GameId::Wl))] {
            let there = places.iter().find(|p| p.ends_with(name)).map(|p| Plan::new(p, &["".into()]));
            goods.pieces.extend(there.filter(|p| !p.is_empty()).map(|plan| Piece { tag, plan, of: Of::AddOn(name) }));
        }
        goods
    }

    fn new(ours: Vec<PathBuf>, games: Vec<(GameId, PathBuf, Vec<lends::Files>)>, hd: Option<PathBuf>, program: Option<PathBuf>) -> Goods {
        let mut pieces = Vec::new();
        for (game, from, lent) in &games {
            pieces.push(Piece { tag: tag(*game), plan: game_plan(*game, from, lent), of: Of::Game(*game) });
            if let Some(hd) = hd.as_ref().filter(|_| *game == GameId::S4) {
                pieces.push(Piece { tag: HD, plan: hd_plan(hd), of: Of::Hd });
            }
        }
        // (a game that was fetched has its own row)
        let used: Vec<&Path> = games.iter().map(|g| g.1.as_path()).chain(hd.as_deref()).collect();
        for folder in &ours {
            let names: Vec<String> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).collect();
            for tag in [FETCHED, SETTINGS, SAVES] {
                let places: Vec<PathBuf> = names.iter().filter(|n| group(n) == Some(tag)).flat_map(|n| without(folder, n.into(), &used)).collect();
                // (of a match that is being played only the match)
                let plan = Plan::new(folder, &places).except(|f| wusel_files::unfinished(f) || tag == SAVES && matches::is_lock(f));
                pieces.push(Piece { tag, plan, of: Of::Ours });
            }
        }
        pieces.retain(|p| !p.plan.is_empty());
        Goods { pieces, ours, program }
    }

    /// What there is and how large it is, in the order of the page.
    pub fn rows(&self) -> Vec<(&'static str, u64)> {
        let size = |p: &PathBuf| std::fs::metadata(p).map_or(0, |m| m.len());
        let mut all: Vec<(&'static str, u64)> = self.program.iter().map(|p| (ENGINE, size(p))).collect();
        for p in &self.pieces {
            match all.iter_mut().find(|r| r.0 == p.tag) {
                Some(row) => row.1 += p.plan.bytes(),
                None => all.push((p.tag, p.plan.bytes())),
            }
        }
        // (small, but there: whoever has never played has settings too)
        for (tag, there) in [(SETTINGS, self.has(&[SETTINGS_FILE])), (SAVES, self.has(&PROGRESS))] {
            if there && !all.iter().any(|r| r.0 == tag) {
                all.push((tag, 0));
            }
        }
        all
    }

    fn has(&self, names: &[&str]) -> bool {
        self.ours.iter().any(|f| names.iter().any(|n| f.join(n).is_file()))
    }

    fn wanted<'a>(&'a self, wanted: &'a [String]) -> impl Iterator<Item = &'a Piece> {
        self.pieces.iter().filter(|p| wants(wanted, p.tag))
    }

    /// Into this folder, which may have an older one of it: then only what is new.
    pub fn make(&self, wanted: &[String], to: &Path, watch: &Watch) -> std::result::Result<(), Trouble> {
        let data = to.join(home::PORTABLE);
        free_to_change(&data)?;
        std::fs::create_dir_all(&data).map_err(|e| Trouble::Closed(to.into(), e))?;
        if wants(wanted, ENGINE) {
            let wish = Wish { folder: to.into(), portable: true, in_menu: false, on_desktop: false };
            self.install(&wish, watch)?;
        }
        self.bring(wanted, &to.join("games"), &data, false, watch)
    }

    /// Onto this computer, as if it had always been here.
    pub fn settle(&self, wanted: &[String], watch: &Watch) -> std::result::Result<PathBuf, Trouble> {
        let data = home::usual();
        free_to_change(&data)?;
        let there = wusel_setup::installed();
        let folder = settled_folder();
        let older = there.as_ref().is_none_or(|t| !updater::newer(&t.version, updater::VERSION));
        if wants(wanted, ENGINE) && older {
            let entry = |of: fn(&wusel_setup::Installed) -> bool| there.as_ref().is_none_or(of);
            let wish = Wish { folder: folder.clone(), portable: false, in_menu: entry(|t| t.in_menu), on_desktop: cfg!(windows) && entry(|t| t.on_desktop) };
            self.install(&wish, watch)?;
        }
        let games = if folder.join(home::INSTALLED).is_file() { folder.join("games") } else { home::usual_copies() };
        self.bring(wanted, &games, &data, true, watch)?;
        Ok(folder)
    }

    fn install(&self, wish: &Wish, watch: &Watch) -> std::result::Result<(), Trouble> {
        let before = watch.done.load(Ordering::Relaxed);
        let size = self.program.as_ref().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len());
        let tell = |part: f32| watch.done.store(before + (size as f64 * part as f64) as u64, Ordering::Relaxed);
        wusel_setup::install(wish, updater::VERSION, &tell)?;
        watch.done.store(before + size, Ordering::Relaxed);
        Ok(())
    }

    /// The games into one folder, everything else into the other. `both`: of two savegames with one
    /// name none is lost.
    fn bring(&self, wanted: &[String], games: &Path, data: &Path, both: bool, watch: &Watch) -> std::result::Result<(), Trouble> {
        let closed = |e: std::io::Error| if e.kind() == ErrorKind::PermissionDenied { Trouble::Closed(games.into(), e) } else { e.into() };
        let s4 = games.join(GameId::S4.title());
        for p in self.wanted(wanted) {
            let (name, place) = match &p.of {
                Of::Ours => {
                    p.plan.bring(data, both && p.tag == SAVES, watch)?;
                    continue;
                }
                Of::Game(game) => (game.title(), games.join(game.title())),
                Of::Hd => ("HD", hd_place(&s4)),
                Of::AddOn(name) => (*name, add_on_place(games, name)),
            };
            let there = carry::origin(&place);
            if there.as_ref().is_some_and(|t| t.from != p.plan.from() && t.bytes != p.plan.bytes()) {
                // (another edition of it: half of each would be none)
                carry::remove(games, &place).map_err(closed)?;
            }
            let done = match there {
                // (without the game nobody needs them; and what somebody has put there is theirs)
                _ if p.of == Of::Hd && carry::origin(&s4).is_none() => Ok(_ = watch.done.fetch_add(p.plan.bytes(), Ordering::Relaxed)),
                _ if carry::is_free(&place, false) => p.plan.carry(games, name, &place, watch),
                Some(_) => carry::fill(&place, &p.plan, watch),
                None => Ok(_ = watch.done.fetch_add(p.plan.bytes(), Ordering::Relaxed)),
            };
            done.map_err(closed)?;
        }
        if wants(wanted, SETTINGS) {
            let place = |game: GameId| Some(games.join(game.title())).filter(|p| carry::origin(p).is_some());
            let to = data.join(SETTINGS_FILE);
            if let Some(text) = self.settings(|g| place(g).map(|p| seen(&p, data)), &to) {
                wusel_files::replace(&to, text.as_bytes())?;
            }
        }
        if wants(wanted, SAVES) && self.has(&PROGRESS) {
            let (mut all, _) = Progress::open(data);
            self.ours.iter().for_each(|f| all.merge(Progress::open(f).0));
            all.save(data)?;
        }
        Ok(())
    }

    /// Our settings, with the games that came along where they are now. `None`: there are none, or
    /// newer ones there.
    fn settings(&self, place: impl Fn(GameId) -> Option<String>, there: &Path) -> Option<String> {
        let from = self.ours.iter().map(|f| f.join(SETTINGS_FILE)).find(|f| f.is_file())?;
        let when = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        if when(there).zip(when(&from)).is_some_and(|(theirs, ours)| theirs > ours) {
            return None;
        }
        let places = GameId::ALL.into_iter().filter_map(|g| Some((tag(g), place(g)?))).collect();
        Some(settings::with_folders(&paths::text_of(&from), places))
    }

    /// Into one ZIP file, which is there when it is complete.
    pub fn pack(&self, wanted: &[String], zip: &Path, watch: &Watch) -> Result<()> {
        let new = zip.with_extension("zip.part");
        let work = || {
            let mut to = Pack { zip: zip::ZipWriter::new(BufWriter::new(File::create(&new)?)), names: HashSet::new(), watch };
            to.folder(home::PORTABLE)?;
            if let Some(program) = self.program.as_ref().filter(|_| wants(wanted, ENGINE)) {
                to.file(program, PROGRAM)?;
                wusel_setup::papers().try_for_each(|(name, text)| to.text(name, &text))?;
            }
            for p in self.wanted(wanted) {
                let place = match &p.of {
                    Of::Ours => PathBuf::from(home::PORTABLE),
                    Of::Game(game) => Path::new("games").join(game.title()),
                    Of::Hd if !wants(wanted, tag(GameId::S4)) => continue,
                    Of::Hd => hd_place(&Path::new("games").join(GameId::S4.title())),
                    Of::AddOn(name) => add_on_place(Path::new("games"), name),
                };
                p.plan.empty().try_for_each(|e| to.folder(&slashes(&place.join(e))))?;
                p.plan.files().try_for_each(|(from, f)| to.file(&from, &slashes(&place.join(f))))?;
                if p.of != Of::Ours {
                    let (name, text) = p.plan.note();
                    to.text(&slashes(&place.join(name)), text.as_bytes())?;
                }
            }
            if wants(wanted, SETTINGS) {
                let place = |game: GameId| wants(wanted, tag(game)).then(|| format!("./games/{}", game.title()));
                let text = self.settings(place, Path::new("")).unwrap_or_default();
                to.text(&format!("{}/{SETTINGS_FILE}", home::PORTABLE), text.as_bytes())?;
            }
            if wants(wanted, SAVES) {
                for file in self.ours.iter().flat_map(|f| PROGRESS.map(|n| f.join(n))).filter(|f| f.is_file()) {
                    let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    to.file(&file, &format!("{}/{name}", home::PORTABLE))?;
                }
            }
            to.done()?;
            wusel_files::rename(&new, zip)
        };
        work().inspect_err(|_| _ = std::fs::remove_file(&new))
    }
}

/// Only the savegames, those of matches with others too, into one ZIP file. `false`: there are none,
/// and no file.
pub fn pack_saves(saves: &Path, zip: &Path) -> Result<bool> {
    let all: Vec<PathBuf> = updater::walk(saves).into_iter().filter(|f| !wusel_files::unfinished(f) && !matches::is_lock(f)).collect();
    if all.is_empty() {
        return Ok(false);
    }
    if let Some(folder) = zip.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let (new, watch) = (zip.with_extension("zip.part"), Watch::default());
    let work = || {
        let mut to = Pack { zip: zip::ZipWriter::new(BufWriter::new(File::create(&new)?)), names: HashSet::new(), watch: &watch };
        for file in &all {
            to.file(file, &format!("saves/{}", slashes(file.strip_prefix(saves).unwrap_or(file))))?;
        }
        to.done()?;
        wusel_files::rename(&new, zip)
    };
    work().inspect_err(|_| _ = std::fs::remove_file(&new))?;
    Ok(true)
}

/// Where it goes on this computer.
pub fn settled_folder() -> PathBuf {
    wusel_setup::installed().map_or_else(wusel_setup::usual_folder, |t| t.folder)
}

/// A free name for the ZIP file in this folder.
pub fn zip_in(folder: &Path) -> PathBuf {
    free_zip(folder, wusel_setup::FOLDER)
}

pub fn free_zip(folder: &Path, name: &str) -> PathBuf {
    let name = |n: u32| folder.join(if n == 1 { format!("{name}.zip") } else { format!("{name} {n}.zip") });
    (1..).map(name).find(|p| !p.exists()).unwrap_or_else(|| name(1))
}

/// Whether nothing of an edition may go here: into a folder of a game, or to where this program is
/// or keeps its things.
pub fn is_taken(folder: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.into());
    // (it may be a new one)
    let at = folder.ancestors().find(|f| f.is_dir()).map_or_else(|| folder.into(), real);
    let games = GameId::ALL.into_iter().flat_map(files::folders);
    games.chain([paths::user_dir()]).any(|f| at.starts_with(real(&f))) || home::program_folder().is_some_and(|p| real(folder) == real(&p))
}

fn wants(wanted: &[String], tag: &str) -> bool {
    wanted.iter().any(|w| w == tag)
}

/// The row of what lies in our own folder under this name; `None`: it stays here, or needs more
/// than copying.
fn group(name: &str) -> Option<&'static str> {
    let theirs = platform::get().note() == Some(name) || platform::get().private().contains(&name);
    let left = theirs || LEFT_OUT.contains(&name) || crate::home::beside::LEFT_OUT.contains(&name) || name.starts_with("log") && name.ends_with(".txt") || wusel_files::unfinished(Path::new(name));
    match name {
        _ if left || name == SETTINGS_FILE || PROGRESS.contains(&name) => None,
        _ if OF_FETCHED.contains(&name) => Some(FETCHED),
        _ if OF_SAVES.contains(&name) => Some(SAVES),
        _ => Some(SETTINGS),
    }
}

/// This place, but not these folders in it.
fn without(from: &Path, place: PathBuf, used: &[&Path]) -> Vec<PathBuf> {
    let full = from.join(&place);
    if used.iter().any(|u| full.starts_with(u)) {
        return Vec::new();
    }
    if !used.iter().any(|u| u.starts_with(&full)) {
        return vec![place];
    }
    std::fs::read_dir(&full).into_iter().flatten().flatten().flat_map(|e| without(from, place.join(e.file_name()), used)).collect()
}

/// Nobody may play with what is changed here: their program writes its settings when it ends.
pub(crate) fn free_to_change(data: &Path) -> std::result::Result<(), Trouble> {
    let taken = |n: usize| {
        let place = data.join("running").join(n.to_string());
        place.is_file() && matches!(home::lock(&place), home::Lock::Taken)
    };
    if (1..=9).any(taken) { Err(Trouble::Running) } else { Ok(()) }
}

/// The folder of a game as the program with this folder for its data has it in its settings: where
/// both move together, as seen from the program.
pub(crate) fn seen(place: &Path, data: &Path) -> String {
    let inside = data.parent().filter(|_| data.ends_with(home::PORTABLE)).and_then(|top| place.strip_prefix(top).ok());
    inside.map_or_else(|| place.display().to_string(), |p| format!("./{}", slashes(p)))
}

fn slashes(path: &Path) -> String {
    let names = path.components().filter_map(|c| if let Component::Normal(n) = c { Some(n.to_string_lossy()) } else { None });
    names.collect::<Vec<_>>().join("/")
}

struct Pack<'a> {
    zip: zip::ZipWriter<BufWriter<File>>,
    /// Windows knows no difference between `a` and `A`.
    names: HashSet<String>,
    watch: &'a Watch,
}

impl Pack<'_> {
    fn done(self) -> Result<()> {
        self.zip.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()
    }

    fn is_new(&mut self, name: &str) -> bool {
        self.names.insert(name.to_lowercase())
    }

    fn folder(&mut self, name: &str) -> Result<()> {
        if self.is_new(name) {
            self.zip.add_directory(format!("{}/{name}/", wusel_setup::FOLDER), zip::write::SimpleFileOptions::default())?;
        }
        Ok(())
    }

    fn text(&mut self, name: &str, text: &[u8]) -> Result<()> {
        if self.is_new(name) {
            let how = zip::write::SimpleFileOptions::default().last_modified_time(moment(SystemTime::now()));
            self.zip.start_file(format!("{}/{name}", wusel_setup::FOLDER), how)?;
            self.zip.write_all(text)?;
        }
        Ok(())
    }

    fn file(&mut self, from: &Path, name: &str) -> Result<()> {
        if !self.is_new(name) {
            return Ok(());
        }
        let mut file = File::open(from)?;
        let about = file.metadata()?;
        let packed = from.extension().is_some_and(|e| PACKED.iter().any(|p| e.eq_ignore_ascii_case(p)));
        let how = if packed { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
        let how = zip::write::SimpleFileOptions::default()
            .compression_method(how)
            // (gigabytes: the fastest of its ways is good enough)
            .compression_level((!packed).then_some(1))
            .last_modified_time(moment(about.modified().unwrap_or(UNIX_EPOCH)))
            .unix_permissions(if name == PROGRAM { 0o755 } else { 0o644 })
            // (packed it may be a little larger than it is)
            .large_file(about.len() > 0xF000_0000);
        self.zip.start_file(format!("{}/{name}", wusel_setup::FOLDER), how)?;
        let mut block = vec![0; 1 << 18];
        loop {
            if self.watch.stop.load(Ordering::Relaxed) {
                return Err(ErrorKind::Interrupted.into());
            }
            let n = file.read(&mut block)?;
            if n == 0 {
                return Ok(());
            }
            self.zip.write_all(&block[..n])?;
            self.watch.done.fetch_add(n as u64, Ordering::Relaxed);
        }
    }
}

/// As a ZIP file has it: where the player lives, and not before 1980.
fn moment(when: SystemTime) -> zip::DateTime {
    let at = jiff::Timestamp::try_from(when).unwrap_or_default().to_zoned_datetime(jiff::tz::TimeZone::system());
    let part = |n: i8| u8::try_from(n).unwrap_or(0);
    let year = u16::try_from(at.year()).unwrap_or(1980);
    zip::DateTime::from_date_and_time(year, part(at.month()), part(at.day()), part(at.hour()), part(at.minute()), part(at.second())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Without one, a path is not a whole one on Windows.
    const DISK: &str = if cfg!(windows) { "C:" } else { "" };

    fn write(folder: &Path, files: &[&str]) {
        for name in files {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, name).unwrap();
        }
    }

    fn there(folder: &Path) -> Vec<String> {
        let mut all: Vec<String> = updater::walk(folder).iter().map(|f| slashes(f.strip_prefix(folder).unwrap())).collect();
        all.sort();
        all
    }

    /// The player's folder, a game with things we do not read, and one that was fetched.
    fn goods(top: &Path) -> Goods {
        let (ours, two) = (top.join("ours"), top.join("Spiele/Siedler 2"));
        write(&ours, &["options.cfg", "presets/mine.json", "player-id", "log.txt", "cache/big", "saves/Herbst.sav", "replays/1.rep", "library/s2/own/x/a.swd", "data/widelands/1.2/data/tribes", "data/pack/1/a"]);
        std::fs::write(ours.join("settings.cfg"), format!("language = 1\nfolder_s2 = {DISK}/old/place\nfolder_s3 = {DISK}/other\n")).unwrap();
        write(&two, &["DATA/a.lst", "GFX/b.lbm", "S2.EXE", "goggame-1.info"]);
        write(&top.join("GOG/Worlds"), &["theirs.swd", "ours.swd"]);
        goods_again(top)
    }

    fn folder(name: &str) -> PathBuf {
        let top = std::env::temp_dir().join(format!("wusel-edition-{}-{name}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        top
    }

    const ALL: [&str; 10] = [
        "games/The Settlers II/DATA/a.lst", "games/The Settlers II/GFX/b.lbm", "games/The Settlers II/WORLDS/theirs.swd", "games/The Settlers II/goggame-1.info", "games/The Settlers II/wusel-copy.txt",
        "portable/options.cfg", "portable/presets/mine.json", "portable/replays/1.rep", "portable/saves/Herbst.sav", "portable/settings.cfg",
    ];

    fn wanted(tags: &[&str]) -> Vec<String> {
        tags.iter().map(|t| t.to_string()).collect()
    }

    #[test]
    fn a_folder_with_what_somebody_wants() {
        let top = folder("make");
        let g = goods(&top);
        let rows = g.rows();
        assert_eq!(rows.iter().map(|r| r.0).collect::<Vec<_>>(), ["s2", "wl", FETCHED, SETTINGS, SAVES]);
        let to = top.join("Stick/Wusel Engine");
        let some = wanted(&["s2", SETTINGS, SAVES]);
        let watch = Watch::default();
        g.make(&some, &to, &watch).unwrap();
        // (a copy that is made here is locked at once, one from a ZIP file when it is seen first)
        let mut all: Vec<&str> = ALL.into_iter().chain(["games/The Settlers II/wusel-copy.list"]).collect();
        all.sort();
        assert_eq!(there(&to), all);
        assert_eq!(watch.done.into_inner(), rows.iter().filter(|r| wants(&some, r.0)).map(|r| r.1).sum::<u64>());
        assert_eq!(paths::text_of(&to.join("portable/settings.cfg")), format!("language = 1\nfolder_s2 = ./games/The Settlers II\nfolder_s3 = {DISK}/other\n"));
        // again, now with everything: a game that was fetched stands among the games
        std::fs::write(top.join("ours/saves/Winter.sav"), "new").unwrap();
        let g = goods_again(&top);
        g.make(&wanted(&["s2", "wl", FETCHED, SETTINGS, SAVES]), &to, &Watch::default()).unwrap();
        let now = there(&to);
        for new in ["games/Widelands/data/tribes", "portable/data/pack/1/a", "portable/library/s2/own/x/a.swd", "portable/saves/Winter.sav"] {
            assert!(now.iter().any(|n| n == new), "{new}: {now:?}");
        }
        assert!(!now.iter().any(|n| n.contains("(2)") || n.starts_with("portable/data/widelands")), "{now:?}");
        std::fs::remove_dir_all(&top).unwrap();
    }

    fn goods_again(top: &Path) -> Goods {
        let ours = top.join("ours");
        // another copy has a map that this one lacks
        let lent = lends::Files { from: top.join("GOG/Worlds"), names: vec!["theirs.swd".into()], to: "WORLDS".into() };
        Goods::new(vec![ours.clone()], vec![(GameId::S2, top.join("Spiele/Siedler 2"), vec![lent]), (GameId::Wl, ours.join("data/widelands/1.2"), Vec::new())], None, None)
    }

    #[test]
    fn one_file_with_the_same() {
        let top = folder("pack");
        let g = goods(&top);
        std::fs::create_dir_all(top.join("Spiele/Siedler 2/DATA/EMPTY")).unwrap();
        let g = Goods { pieces: goods_again(&top).pieces, ..g };
        let to = zip_in(&top);
        assert_eq!(to.file_name().unwrap(), "Wusel Engine.zip");
        let some = wanted(&["s2", SETTINGS, SAVES]);
        // stopped: nothing is left
        assert!(g.pack(&some, &to, &Watch { stop: true.into(), ..Watch::default() }).is_err());
        assert!(!to.exists() && !to.with_extension("zip.part").exists());
        g.pack(&some, &to, &Watch::default()).unwrap();
        let mut zip = zip::ZipArchive::new(File::open(&to).unwrap()).unwrap();
        zip.extract(top.join("unpacked")).unwrap();
        let place = top.join("unpacked/Wusel Engine");
        assert_eq!(there(&place), ALL);
        assert!(place.join("games/The Settlers II/DATA/EMPTY").is_dir());
        assert!(paths::text_of(&place.join("portable/settings.cfg")).contains("folder_s2 = ./games/The Settlers II\n"));
        assert_ne!(zip_in(&top), to);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn back_to_a_computer_where_somebody_has_played() {
        let top = folder("back");
        goods(&top);
        let (games, data) = (top.join("installed/games"), top.join("usual"));
        write(&data, &["saves/Herbst.sav", "saves/matches/1-sp0-Tal.wuselmatch", "options.cfg"]);
        write(&top.join("ours"), &["saves/matches/1-sp0-Tal.wuselmatch", "saves/matches/1-sp0-Tal.open"]);
        for file in ["saves/Herbst.sav", "saves/matches/1-sp0-Tal.wuselmatch"] {
            std::fs::write(data.join(file), "from here").unwrap();
        }
        let g = goods_again(&top);
        // (a game that somebody has put there is theirs)
        write(&games, &["The Settlers II/DATA/theirs"]);
        g.bring(&wanted(&["s2", SETTINGS, SAVES]), &games, &data, true, &Watch::default()).unwrap();
        assert_eq!(there(&games), ["The Settlers II/DATA/theirs"]);
        let saves = there(&data.join("saves"));
        assert_eq!(saves, ["Herbst (2).sav", "Herbst.sav", "matches/1-sp0-Tal (2).wuselmatch", "matches/1-sp0-Tal.wuselmatch"], "none is lost");
        assert!(paths::text_of(&data.join("settings.cfg")).contains(&format!("folder_s2 = {DISK}/old/place\n")));
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn what_goes_where() {
        for (name, tag) in [("saves", Some(SAVES)), ("library", Some(FETCHED)), ("controls.txt", Some(SETTINGS)), ("something new", Some(SETTINGS)), ("player-id", None), ("cache", None), ("log.txt", None), ("settings.cfg", None)] {
            assert_eq!(group(name), tag, "{name}");
        }
    }

    /// A backup that lacks a savegame, or takes the place of an earlier one, is none.
    #[test]
    fn all_savegames_in_one_file() {
        let top = folder("saves");
        let (saves, down) = (top.join("saves"), top.join("Downloads"));
        assert!(!pack_saves(&saves, &down.join("a.zip")).unwrap() && !down.exists(), "there are none: no file");
        // (of a match that is being played only the match)
        write(&saves, &["Herbst.s4save", "Größe 2.wsave", "online/room.wsave", "matches/1-sp0-Tal.wuselmatch", "matches/1-sp0-Tal.open"]);
        let first = free_zip(&down, "saves");
        assert!(pack_saves(&saves, &first).unwrap());
        assert_eq!((there(&down), free_zip(&down, "saves")), (vec!["saves.zip".to_string()], down.join("saves 2.zip")));
        let mut zip = zip::ZipArchive::new(File::open(&first).unwrap()).unwrap();
        let mut names: Vec<String> = zip.file_names().map(Into::into).collect();
        names.sort();
        assert_eq!(names, ["Größe 2.wsave", "Herbst.s4save", "matches/1-sp0-Tal.wuselmatch", "online/room.wsave"].map(|f| format!("Wusel Engine/saves/{f}")));
        let mut text = String::new();
        zip.by_name("Wusel Engine/saves/Herbst.s4save").unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "Herbst.s4save");
        std::fs::remove_dir_all(&top).unwrap();
    }
}

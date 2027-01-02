// SPDX-License-Identifier: GPL-3.0-or-later

//! What is installed: `<folder>/<id>/<version>/` with the files and
//! `entry.json`, the entry as it was. So credits, licence and page are there
//! offline, even if the entry leaves the list.
//!
//! Everything is prepared in a work folder beside it and moved into place in
//! one step. Whatever happens before leaves nothing where maps are looked for.
//!
//! What belongs to a game has one place in its folder ([`Folders::games`]), with the note and the
//! list of our copies (`wusel_files::carry`).

use crate::download::{Stop, Watch};
use crate::entry::{Entry, Get, Kind};
use crate::error::{Error, Result};
use crate::facts::Facts;
use crate::recognise::Graphics;
use crate::unpack::{self, ENDINGS, MAP_ENDINGS, Unpacked, has_ending};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use wusel_files::carry;

pub const ENTRY_FILE: &str = "entry.json";
/// Beside the data of a free game: where it is from and where its source is.
pub const SOURCE_FILE: &str = "SOURCE.txt";
const WORK: &str = ".work";
const LOCK: &str = "lock";
/// The folders in [`Folders::maps`].
pub const GAMES: [&str; 5] = ["s1", "s2", "s3", "s4", "wl"];
/// What Settlers United puts beside a map.
pub(crate) const SIDECAR: &str = "meta.json";
/// The list itself.
pub(crate) const LIST: &str = ".list";
/// Parts of downloads that nobody goes on with are thrown away after this.
const OLD_PART: Duration = Duration::from_secs(7 * 86_400);
/// Work folders are left behind if the game was closed or killed meanwhile.
/// Beside each lies a locked file, which says that somebody is at work there;
/// where files cannot be locked: nobody needs a folder for so long.
const OLD_WORK: Duration = Duration::from_secs(86_400);

/// Reads a map file; `Err` says why it is none. [`crate::facts::read`], or
/// something stricter.
pub type Check = Arc<dyn Fn(&Path) -> std::result::Result<Facts, String> + Send + Sync>;

/// Where things are kept.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Maps and campaigns: `<save folder>/library`.
    pub maps: PathBuf,
    /// Data of free games and their add-ons.
    pub data: PathBuf,
    /// Our copies of the games: what belongs to one of them lies in its folder. `None`: in `data`, like the rest.
    pub games: Option<PathBuf>,
}

/// The place of the finer pictures for IV, as seen from the folder for the games.
const HD: [&str; 3] = ["The Settlers IV", "Plugins", "HDPatch"];
/// What somebody can have besides II, each in a folder of its own.
pub const ADD_ONS: [&str; 2] = ["The Settlers II", "Add-ons"];
pub const TENTH: &str = "10th Anniversary";
pub const WIDELANDS: &str = "Widelands";

/// The place of these pictures, as seen from the folder for the games.
fn place_of(graphics: Graphics) -> Option<PathBuf> {
    match graphics {
        Graphics::Hd => Some(HD.iter().collect()),
        Graphics::Tenth => Some(ADD_ONS.iter().collect::<PathBuf>().join(TENTH)),
        Graphics::Ground | Graphics::S3 | Graphics::Nature | Graphics::Drawings => None,
    }
}

/// A map file of an installed entry.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InstalledMap {
    /// Below the folder, with `/`.
    pub file: String,
    pub sha256: String,
    pub facts: Facts,
    /// What the file was called before its name was made safe, without its
    /// ending: the title of many maps is nowhere else.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub was: String,
}

#[derive(Serialize, Deserialize)]
struct Record {
    format: u32,
    entry: Entry,
    /// Seconds since 1970.
    #[serde(default)]
    installed: u64,
    #[serde(default)]
    maps: Vec<InstalledMap>,
    #[serde(default)]
    bytes: u64,
    /// Only where the folder has another name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    version: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub entry: Entry,
    /// The version of the data, or part of a hash; mostly the name of its folder.
    pub version: String,
    pub folder: PathBuf,
    pub installed: u64,
    pub maps: Vec<InstalledMap>,
    /// On the disk.
    pub bytes: u64,
    /// Names of all files, with `/`; not for data packs with their thousands.
    pub files: Vec<String>,
    /// Not a copy of ours: the player's own folder, which nobody touches.
    pub watched: bool,
    /// Settlers II: what the missions' text files say, by their path.
    pub(crate) texts: BTreeMap<String, MissionTexts>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MissionTexts {
    pub story: Option<String>,
    pub task: Option<String>,
}

impl Installed {
    pub fn path(&self, map: &InstalledMap) -> PathBuf {
        self.folder.join(&map.file)
    }

    /// The files of its credits page that are there, by name.
    pub fn documents(&self) -> Vec<(String, PathBuf)> {
        let names = [SOURCE_FILE.to_string()].into_iter().chain(self.entry.documents.iter().cloned());
        names.map(|n| (n.clone(), self.folder.join(n))).filter(|(_, p)| p.is_file()).collect()
    }
}

impl Folders {
    fn root(&self, kind: Kind) -> &Path {
        match kind {
            Kind::Map | Kind::Campaign => &self.maps,
            Kind::Data | Kind::AddOn | Kind::Pictures => &self.data,
        }
    }

    pub fn of(&self, entry: &Entry, version: &str) -> PathBuf {
        let mut folder = self.root(entry.kind).to_path_buf();
        folder.extend(entry.id.split('/'));
        folder.join(version)
    }

    /// For `wusel_catalog::Request::own_folders`: one per game, so that the
    /// catalog never sees unfinished work.
    pub fn map_folders(&self) -> Vec<PathBuf> {
        GAMES.iter().map(|g| self.maps.join(g)).filter(|f| f.is_dir()).collect()
    }

    /// The file a download grows in. On the same disk as its target, so that
    /// moving is one step.
    pub fn part(&self, kind: Kind, sha256: &str) -> Result<PathBuf> {
        let parts = self.root(kind).join(WORK).join("parts");
        fs::create_dir_all(&parts)?;
        Ok(parts.join(format!("{}.part", &sha256[..sha256.len().min(32)])))
    }

    /// Where this has its place in the folder of a game, if something can come there.
    fn place(&self, entry: &Entry) -> Option<PathBuf> {
        let graphics = entry.unlocks.iter().find_map(|u| Graphics::of(&u.what, &entry.game));
        // (one that the player has handed over stays as it is)
        let widelands = || (entry.kind == Kind::Data && entry.game == "wl" && entry.get.is_some()).then(|| ADD_ONS.iter().collect::<PathBuf>().join(WIDELANDS));
        let place = self.games.as_ref()?.join(graphics.and_then(place_of).or_else(widelands)?);
        carry::is_free(&place, true).then_some(place)
    }

    /// At a start, for what came before there were such places: moves it there, where that is one step. The answer: what was
    /// where, and where it is now. On another disk that takes a while: [`Folders::bring_over`].
    pub fn move_over(&self) -> Vec<(PathBuf, PathBuf)> {
        let Some(games) = &self.games else { return Vec::new() };
        let mut moved = Vec::new();
        for (old, place) in self.strays() {
            if carry::origin(&place).is_some() {
                // (a whole one came from there: only now does the old one go)
                match self.remove(&old) {
                    Ok(()) => moved.push((old.folder, place)),
                    Err(e) => log::warn!("{}: {e}", old.folder.display()),
                }
                continue;
            }
            let move_it = || -> Result<()> {
                note_version(&old.folder, &old.version)?;
                carry::sign(&old.folder, Path::new(from(&old.entry)))?;
                Ok(carry::bring_in(games, &old.folder, &place)?)
            };
            match move_it() {
                Ok(()) => {
                    log::info!("{} is in {} now", old.folder.display(), place.display());
                    prune(&old.folder);
                    moved.push((old.folder, place));
                }
                Err(e) => {
                    log::info!("{}: {e}", old.folder.display());
                    _ = carry::let_be(&old.folder);
                }
            }
        }
        moved
    }

    /// The same for a disk that is not that of the games: copies them, every file with its sum. What was there before goes at the
    /// next start, when nobody reads it any more. True if something has come.
    pub fn bring_over(&self, watch: &carry::Watch) -> std::io::Result<bool> {
        let Some(games) = &self.games else { return Ok(false) };
        let mut some = false;
        for (old, place) in self.strays().into_iter().filter(|(_, place)| carry::origin(place).is_none()) {
            note_version(&old.folder, &old.version).map_err(std::io::Error::other)?;
            let plan = carry::Plan::new(&old.folder, &["".into()]);
            if carry::room(games).is_some_and(|free| free < plan.bytes() + SPARE) {
                log::warn!("no room for {} bytes: {} stays where it is", plan.bytes(), old.folder.display());
                continue;
            }
            plan.carry(games, &moving(&place), &place, watch)?;
            log::info!("{} was copied to {}", old.folder.display(), place.display());
            some = true;
        }
        Ok(some)
    }

    /// What lies in `data`, has a place with the games, and could go there; or is there already, and only the old one was left.
    fn strays(&self) -> Vec<(Installed, PathBuf)> {
        let Some(games) = self.games.as_ref().filter(|g| !self.data.starts_with(g)) else { return Vec::new() };
        let mut out: Vec<(Installed, PathBuf)> = Vec::new();
        let mut all = scan_in(&self.data);
        // (the newest version first)
        all.sort_by_key(|i| std::cmp::Reverse(i.installed));
        for i in all {
            let Some(place) = self.place(&i.entry) else { continue };
            // (whoever plays Widelands without II keeps it where it is)
            let alone = || i.entry.game == "wl" && !games.join(ADD_ONS[0]).is_dir();
            let other = || carry::origin(&place).is_some() && read(&place).ok().is_none_or(|t| t.entry.id != i.entry.id);
            if !alone() && !other() && !out.iter().any(|o| o.1 == place) {
                out.push((i, place));
            }
        }
        out
    }

    /// Something is to be brought over, or has never been looked at as a whole ([`carry::seal`]).
    pub fn has_work(&self) -> bool {
        self.strays().iter().any(|(_, place)| carry::origin(place).is_none()) || self.places().iter().any(|p| carry::origin(p).is_some() && !carry::is_sealed(p))
    }

    /// The names of what [`Folders::bring_over`] goes on with, where unfinished copies are.
    pub fn goes_on(&self, name: &str) -> bool {
        self.strays().iter().any(|(_, place)| carry::origin(place).is_none() && moving(place) == name)
    }

    /// An empty folder of our own.
    pub fn work(&self, kind: Kind) -> Result<Work> {
        self.work_in(self.root(kind).join(WORK))
    }

    /// The same for what will be this entry: on the disk of its place.
    pub(crate) fn work_for(&self, entry: &Entry) -> Result<Work> {
        self.place(entry).and(self.games.as_ref()).map_or_else(|| self.work(entry.kind), |g| self.work_in(g.join(carry::UNFINISHED)))
    }

    /// The same for these pictures.
    pub(crate) fn work_for_graphics(&self, graphics: Graphics) -> Result<Work> {
        let at = place_of(graphics).and(self.games.as_ref());
        at.map_or_else(|| self.work(Kind::Data), |g| self.work_in(g.join(carry::UNFINISHED)))
    }

    fn work_in(&self, work: PathBuf) -> Result<Work> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        fs::create_dir_all(&work)?;
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = work.join(format!("{}-{n}", std::process::id()));
            if path.exists() {
                continue;
            }
            let lock = path.with_extension(LOCK);
            let held = File::create(&lock).ok().filter(|f| f.try_lock().is_ok());
            if held.is_none() {
                _ = fs::remove_file(&lock);
            }
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Work(path, held)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// Throws away what earlier runs left behind.
    pub fn tidy(&self) {
        let older = |p: &Path, limit: Duration| {
            let date = p.metadata().and_then(|m| m.modified()).ok();
            date.and_then(|d| SystemTime::now().duration_since(d).ok()).is_some_and(|age| age > limit)
        };
        for root in [&self.maps, &self.data] {
            let work = root.join(WORK);
            for lock in entries(&work).into_iter().filter(|p| p.extension().is_some_and(|e| e == LOCK)) {
                // (it must be ours before the folder goes: then nobody is at work there)
                let Some(held) = File::open(&lock).ok().filter(|f| f.try_lock().is_ok()) else { continue };
                let folder = lock.with_extension("");
                if folder.exists()
                    && let Err(e) = fs::remove_dir_all(&folder)
                {
                    log::warn!("{}: {e}", folder.display());
                    continue;
                }
                drop(held);
                _ = fs::remove_file(&lock);
            }
            let folders = entries(&work).into_iter().filter(|p| !p.ends_with("parts") && !p.with_extension(LOCK).is_file() && older(p, OLD_WORK));
            let parts = entries(&work.join("parts")).into_iter().filter(|p| older(p, OLD_PART));
            for path in folders.chain(parts) {
                let gone = if path.is_dir() { fs::remove_dir_all(&path) } else { fs::remove_file(&path) };
                if let Err(e) = gone {
                    log::warn!("{}: {e}", path.display());
                }
            }
        }
    }

    /// Everything installed, in order of the ids.
    pub fn scan(&self) -> Vec<Installed> {
        let mut out = Vec::new();
        let mut roots = vec![&self.maps, &self.data];
        roots.dedup();
        roots.iter().for_each(|r| out.extend(scan_in(r)));
        for place in self.places() {
            match read(&place) {
                Ok(i) => {
                    // (one that came before, and was not moved yet)
                    out.retain(|o: &Installed| o.entry.id != i.entry.id);
                    out.push(i);
                }
                Err(e) => log::warn!("{}: {e}", place.display()),
            }
        }
        out.sort_by(|a, b| a.entry.id.cmp(&b.entry.id));
        out
    }

    /// What came from here and lies in the folder of a game.
    pub fn places(&self) -> Vec<PathBuf> {
        let Some(games) = &self.games else { return Vec::new() };
        let add_ons: PathBuf = ADD_ONS.iter().collect();
        let all = [HD.iter().collect(), add_ons.join(TENTH), add_ons.join(WIDELANDS)];
        all.into_iter().map(|p| games.join(p)).filter(|p| p.join(ENTRY_FILE).is_file()).collect()
    }

    /// Moves a finished folder to its place.
    fn commit(&self, work: Work, entry: &Entry, version: &str) -> Result<PathBuf> {
        if let Some((place, games)) = self.place_for(&work, entry) {
            let name = work.0.file_name().unwrap_or_default().to_string_lossy().into_owned();
            carry::put(games, &name, &place, true)?;
            return Ok(place);
        }
        let target = self.of(entry, version);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        if target.exists() {
            // the same version once more, perhaps because it was damaged
            let old = self.work(entry.kind)?;
            fs::rename(&target, old.0.join("old"))?;
        }
        match fs::rename(&work.0, &target) {
            // another program has just put the same there
            Err(_) if target.join(ENTRY_FILE).is_file() => {}
            done => done?,
        }
        Ok(target)
    }

    /// For what was made where the games are.
    fn place_for(&self, work: &Work, entry: &Entry) -> Option<(PathBuf, &PathBuf)> {
        let games = self.games.as_ref().filter(|g| work.0.starts_with(g))?;
        Some((self.place(entry)?, games))
    }

    pub fn remove(&self, installed: &Installed) -> Result<()> {
        if let Some(games) = self.games.as_ref().filter(|g| installed.folder.starts_with(g)) {
            return Ok(carry::remove(games, &installed.folder)?);
        }
        let trash = self.work(installed.entry.kind)?;
        // first away from where maps are looked for, then file by file
        fs::rename(&installed.folder, trash.0.join("old"))?;
        prune(&installed.folder);
        Ok(())
    }
}

/// The folders above it, as far as they are empty now.
fn prune(installed: &Path) {
    for folder in installed.ancestors().skip(1).take(3) {
        if fs::remove_dir(folder).is_err() {
            break;
        }
    }
}

fn scan_in(root: &Path) -> Vec<Installed> {
    let mut out = Vec::new();
    for version in entries(root).iter().flat_map(|g| entries(g)).flat_map(|s| entries(&s)).flat_map(|n| entries(&n)) {
        if !version.join(ENTRY_FILE).is_file() || version.strip_prefix(root).is_ok_and(|p| p.starts_with(WORK)) {
            continue;
        }
        match read(&version) {
            Ok(i) => out.push(i),
            Err(e) => log::warn!("{}: {e}", version.display()),
        }
    }
    out
}

/// So much stays free where the games are, when nobody has asked for more.
const SPARE: u64 = 1 << 30;

/// The name of what is on its way there.
fn moving(place: &Path) -> String {
    format!("{} (moving)", place.file_name().unwrap_or_default().to_string_lossy())
}

/// For the note: where it was loaded from, or the page about it.
fn from(entry: &Entry) -> &str {
    entry.get.as_ref().map_or(&entry.page, |g| &g.url)
}

/// Whether somebody prepares something in this folder now, or this is the file that says so.
pub fn is_at_work(path: &Path) -> bool {
    File::open(path.with_extension(LOCK)).is_ok_and(|f| f.try_lock().is_err())
}

/// The note and the list of our copies, for what has its place in the folder of a game.
fn seal(folder: &Path, entry: &Entry, files: &[Unpacked]) -> Result<()> {
    let mut all: Vec<(PathBuf, String)> = files.iter().map(|f| (PathBuf::from(&f.name), f.sha256.clone())).collect();
    for ours in [ENTRY_FILE, SOURCE_FILE].map(PathBuf::from) {
        let sum = crate::facts::sha256_of(&folder.join(&ours))?;
        all.push((ours, sum));
    }
    Ok(carry::take_over(folder, &all, Path::new(from(entry)), true)?)
}

/// Its folder will have another name.
fn note_version(folder: &Path, version: &str) -> Result<()> {
    let path = folder.join(ENTRY_FILE);
    let text = fs::read(&path)?;
    let mut record: serde_json::Value = serde_json::from_slice(&text).map_err(|e| Error::Disk(e.to_string()))?;
    record["version"] = version.into();
    Ok(wusel_files::replace(&path, &serde_json::to_vec_pretty(&record).map_err(|e| Error::Disk(e.to_string()))?)?)
}

/// A folder in the making; whatever is still in it at the end is thrown away.
pub struct Work(PathBuf, Option<File>);

impl Work {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        // (what was to come to a place in a game may be locked already)
        if self.0.exists() {
            carry::unlock_all(&self.0);
        }
        if self.0.exists()
            && let Err(e) = fs::remove_dir_all(&self.0)
        {
            log::warn!("{}: {e}", self.0.display());
        }
        if self.1.take().is_some() {
            _ = fs::remove_file(self.0.with_extension(LOCK));
        }
    }
}

pub(crate) fn entries(folder: &Path) -> Vec<PathBuf> {
    let Ok(list) = fs::read_dir(folder) else { return Vec::new() };
    let mut out: Vec<PathBuf> = list.flatten().map(|e| e.path()).collect();
    out.sort();
    out
}

pub(crate) fn read(folder: &Path) -> Result<Installed> {
    let mut text = Vec::new();
    fs::File::open(folder.join(ENTRY_FILE))?.take(8 << 20).read_to_end(&mut text)?;
    let record: Record = serde_json::from_slice(&text).map_err(|e| Error::Disk(e.to_string()))?;
    let mut files = Vec::new();
    if matches!(record.entry.kind, Kind::Map | Kind::Campaign) {
        walk(folder, "", 14, &mut files);
    }
    let mut maps = record.maps;
    // a file the player deleted is not there; the rest still is
    maps.retain(|m| files.contains(&m.file));
    Ok(Installed {
        version: Some(record.version).filter(|v| !v.is_empty()).unwrap_or_else(|| folder.file_name().unwrap_or_default().to_string_lossy().into_owned()),
        folder: folder.to_path_buf(),
        installed: record.installed,
        texts: if record.entry.game == "s2" { mission_texts(folder, &files) } else { BTreeMap::new() },
        entry: record.entry,
        maps,
        files,
        watched: false,
        bytes: record.bytes,
    })
}

fn walk(folder: &Path, before: &str, depth: usize, out: &mut Vec<String>) {
    for path in entries(folder) {
        let name = format!("{before}{}", path.file_name().unwrap_or_default().to_string_lossy());
        if path.is_dir() && depth > 0 {
            walk(&path, &format!("{name}/"), depth - 1, out);
        } else if path.is_file() && name != ENTRY_FILE {
            out.push(name);
        }
    }
}

/// Story and task of Settlers II's missions, `miss_000.ger` or `.eng`.
pub(crate) fn mission_texts(folder: &Path, files: &[String]) -> BTreeMap<String, MissionTexts> {
    let mut out = BTreeMap::new();
    for file in files {
        let name = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
        let path = folder.join(file);
        if !(name.starts_with("miss_") && has_ending(&name, &["eng", "ger"])) || path.metadata().is_ok_and(|m| m.len() > 1 << 20) {
            continue;
        }
        if let Ok(texts) = wusel_formats_s2::text::open(&path) {
            let get = |i: usize| texts.get(i).cloned().flatten().map(|t| tidy_text(&t)).filter(|t| !t.is_empty());
            out.insert(file.to_ascii_lowercase(), MissionTexts { story: get(0), task: get(1) });
        }
    }
    out
}

/// At most one empty line in a row.
fn tidy_text(text: &str) -> String {
    let mut out = String::new();
    for paragraph in text.replace("\r\n", "\n").replace('\r', "\n").split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&paragraph.lines().map(str::trim).collect::<Vec<_>>().join("\n"));
    }
    out
}

/// What was put into a work folder.
pub struct Content {
    pub files: Vec<Unpacked>,
}

/// Fills a work folder from a loaded file, plain or packed.
pub fn unfold(work: &Work, file: &Path, name: &str, get: Option<&Get>, limits: unpack::Limits, watch: &Watch) -> Result<Content> {
    let keep = get.map(|g| &g.keep[..]).unwrap_or_default();
    match unpack::kind_of(file)? {
        unpack::FileKind::Zip if !has_ending(name, &["wmf"]) => {
            Ok(Content { files: unpack::unpack(file, work.path(), keep, limits, watch)? })
        }
        // the original writes saved games with a program inside as ".map"
        unpack::FileKind::Foreign(_) | unpack::FileKind::Setup if has_ending(name, &MAP_ENDINGS) => Err(Error::SavedGame),
        unpack::FileKind::Foreign(what) => Err(Error::ForeignArchive(what)),
        unpack::FileKind::Setup => Err(Error::ForeignArchive(crate::error::Foreign::Program)),
        _ => {
            let was = name.to_string();
            let name = crate::names::safe_file(name);
            if !has_ending(&name, &ENDINGS) {
                return Err(Error::NoMap);
            }
            let bytes = file.metadata()?.len();
            if bytes > limits.file {
                return Err(Error::TooLarge);
            }
            let to = work.path().join(&name);
            // a finished download can move; the player's own file stays
            fs::copy(file, &to)?;
            let sha256 = crate::facts::sha256_of(&to)?;
            Ok(Content { files: vec![Unpacked { was, name, bytes, sha256 }] })
        }
    }
}

/// Reads every map in a work folder. Files that only look like maps are
/// thrown away; without a single good one it is an error.
pub fn check_maps(work: &Work, content: &mut Content, check: &Check, stop: &Stop) -> Result<Vec<InstalledMap>> {
    let list: Vec<&Unpacked> = content.files.iter().filter(|f| has_ending(&f.name, &MAP_ENDINGS)).collect();
    let results = read_all(&list, stop, |f| {
        let path = work.path().join(&f.name);
        if let Ok(unpack::FileKind::Foreign(_) | unpack::FileKind::Setup) = unpack::kind_of(&path) {
            return Err(Error::SavedGame);
        }
        check_one(&path, check)
    })?;
    let (mut maps, mut bad, mut why) = (Vec::new(), Vec::new(), Error::NoMap);
    for (f, result) in list.iter().zip(results) {
        match result {
            Ok(facts) => maps.push(InstalledMap { file: f.name.clone(), sha256: f.sha256.clone(), facts, was: stem(&f.was) }),
            Err(e) => {
                why = e;
                bad.push(f.name.clone());
            }
        }
    }
    for name in bad {
        fs::remove_file(work.path().join(&name))?;
        content.files.retain(|f| f.name != name);
    }
    let alone: Vec<bool> = maps.iter().map(|m| maps.iter().filter(|o| before(&o.file) == before(&m.file)).count() == 1).collect();
    for (m, alone) in maps.iter_mut().zip(alone) {
        if alone && m.facts.author.is_none() {
            m.facts.author = sidecar(work.path(), &m.file);
        }
    }
    if maps.is_empty() { Err(why) } else { Ok(maps) }
}

/// The readers return errors, but this is a stranger's file: should one of
/// them have a bug, it costs the map and not the game.
fn check_one(path: &Path, check: &Check) -> Result<Facts> {
    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| check(path)));
    read.unwrap_or_else(|_| Err("the reader failed".into())).map_err(Error::NotAMap)
}

/// Collections have thousands of maps: several are read at a time, but not
/// with all of the computer.
fn read_all<T: Sync, R: Send>(list: &[T], stop: &Stop, one: impl Fn(&T) -> R + Sync) -> Result<Vec<R>> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4).min(list.len());
    let (next, all) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(list.len())));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(f) = list.get(i).filter(|_| !stop.stopped()) else { return };
                    let r = one(f);
                    all.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
                }
            });
        }
    });
    let mut all = all.into_inner().unwrap_or_else(|e| e.into_inner());
    if all.len() < list.len() {
        return Err(Error::Stopped);
    }
    all.sort_by_key(|r| r.0);
    Ok(all.into_iter().map(|r| r.1).collect())
}

/// The folder a file is in, with `/`.
pub(crate) fn before(file: &str) -> &str {
    file.rfind('/').map_or("", |i| &file[..=i])
}

/// The name of a file without folders and ending.
pub(crate) fn stem(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |n| n.0).to_string()
}

/// Whom the file beside a map names as its author.
pub(crate) fn sidecar(folder: &Path, map: &str) -> Option<String> {
    let mut text = Vec::new();
    let file = folder.join(format!("{}{SIDECAR}", before(map)));
    fs::File::open(file).ok()?.take(64 << 10).read_to_end(&mut text).ok()?;
    let about: serde_json::Value = serde_json::from_slice(text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&text)).ok()?;
    Some(crate::index::clean(about.get("author")?.as_str()?, 80)).filter(|a| !a.is_empty())
}

/// Writes `entry.json` and moves everything into place.
pub fn install(folders: &Folders, work: Work, entry: &Entry, version: &str, content: &Content, maps: Vec<InstalledMap>) -> Result<Installed> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let bytes = content.files.iter().map(|f| f.bytes).sum();
    if entry.kind.is_files() {
        fs::write(work.path().join(SOURCE_FILE), source_text(entry))?;
    }
    let placed = folders.place_for(&work, entry).is_some();
    let record = Record { format: 1, entry: entry.clone(), installed: now, maps, bytes, version: if placed { version.into() } else { String::new() } };
    let mut file = fs::File::create(work.path().join(ENTRY_FILE))?;
    file.write_all(&serde_json::to_vec_pretty(&record).map_err(|e| Error::Disk(e.to_string()))?)?;
    file.sync_all()?;
    drop(file);
    if placed {
        seal(work.path(), entry, &content.files)?;
    }
    read(&folders.commit(work, entry, version)?)
}

/// For people who find the folder without the game: whose work it is, under
/// which licence, and where its source is.
fn source_text(entry: &Entry) -> String {
    let title = entry.title.show(wusel_catalog::Language::English);
    let version = entry.version.as_deref().unwrap_or("");
    let mut out = format!("{title} {version}\nby {}\n", entry.credits().names().unwrap_or("unknown authors".into()));
    let mut line = |what: &str, text: &str| {
        if !text.is_empty() {
            out += &format!("{what}: {text}\n");
        }
    };
    line("Licence", &entry.licence);
    line("Homepage", entry.homepage.as_deref().unwrap_or(""));
    line("Page", &entry.page);
    line("Source code", entry.source_code.as_deref().unwrap_or(""));
    line("Loaded from", entry.get.as_ref().map_or("", |g| &g.url));
    line("SHA-256", entry.get.as_ref().map_or("", |g| &g.sha256));
    line("Licences and credits", &entry.documents.join(", "));
    let end = match entry.get {
        Some(_) => "These files were loaded by Wusel Engine from the address above and are unchanged.",
        None => "These are copies of files that the player gave to Wusel Engine; they are unchanged.",
    };
    format!("{out}\n{end}\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Unlock;

    struct Top(PathBuf);

    impl Top {
        fn new(name: &str) -> Top {
            let top = std::env::temp_dir().join(format!("wusel-store-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&top);
            Top(top)
        }

        fn folders(&self) -> Folders {
            Folders { maps: self.0.join("library"), data: self.0.join("data"), games: Some(self.0.join("games")) }
        }

        /// As earlier versions had it: `data/<id>/<version>/`.
        fn old(&self, entry: &Entry, version: &str, installed: u64) -> PathBuf {
            let folder = self.folders().of(entry, version);
            fs::create_dir_all(folder.join("inside")).unwrap();
            fs::write(folder.join("inside/a"), version).unwrap();
            let record = Record { format: 1, entry: entry.clone(), installed, maps: Vec::new(), bytes: 3, version: String::new() };
            fs::write(folder.join(ENTRY_FILE), serde_json::to_vec(&record).unwrap()).unwrap();
            folder
        }

        fn inside(&self, place: &str) -> Option<String> {
            fs::read_to_string(self.0.join("games").join(place).join("inside/a")).ok()
        }
    }

    impl Drop for Top {
        fn drop(&mut self) {
            carry::unlock_all(&self.0);
            _ = fs::remove_dir_all(&self.0);
        }
    }

    fn entry(id: &str, what: &str) -> Entry {
        let unlocks = Some(what).filter(|w| !w.is_empty()).map(|w| Unlock { what: w.into(), count: 0 });
        Entry { id: id.into(), game: id.split('/').next().unwrap().into(), kind: Kind::Data, unlocks: unlocks.into_iter().collect(), ..Entry::default() }
    }

    const HD_AT: &str = "The Settlers IV/Plugins/HDPatch";
    const TENTH_AT: &str = "The Settlers II/Add-ons/10th Anniversary";
    const WIDELANDS_AT: &str = "The Settlers II/Add-ons/Widelands";

    #[test]
    fn what_belongs_to_a_game_moves_there() {
        let top = Top::new("over");
        let folders = top.folders();
        let (hd, tenth) = (entry("s4/hd-patch/hd", crate::kept::GRAPHICS), entry("s2/own/tenth", crate::kept::MODELS));
        let widelands = Entry { get: Some(Get { url: "https://example.org/wl.zip".into(), ..Get::default() }), ..entry("wl/widelands/data", "") };
        let old = [top.old(&hd, "1", 5), top.old(&tenth, "ab", 5), top.old(&widelands, "1.2", 5), top.old(&entry("s2/own/ground", crate::kept::GRAPHICS), "x", 5)];
        // (a phone has no such places)
        assert!(Folders { games: None, ..folders.clone() }.move_over().is_empty());
        let moved = folders.move_over();
        assert_eq!(moved.len(), 2, "nobody has II, so Widelands stays: {moved:?}");
        assert!(top.inside(HD_AT).as_deref() == Some("1") && top.inside(TENTH_AT).as_deref() == Some("ab"));
        assert!(!old[0].exists() && !old[1].exists() && old[2].exists() && old[3].exists());
        // the add-on alone is no II, but its folder is there
        assert_eq!(folders.move_over().len(), 1);
        assert_eq!(top.inside(WIDELANDS_AT).as_deref(), Some("1.2"));
        assert!(folders.move_over().is_empty());
        // and the library knows all of them, with the versions that they had as names
        let all: Vec<(String, String)> = folders.scan().into_iter().map(|i| (i.entry.id, i.version)).collect();
        let named = |i: &str, v: &str| (i.to_string(), v.to_string());
        assert_eq!(all, [named("s2/own/ground", "x"), named("s2/own/tenth", "ab"), named("s4/hd-patch/hd", "1"), named("wl/widelands/data", "1.2")]);
        assert!(folders.has_work(), "nobody has read them as a whole");
        for place in folders.places() {
            carry::seal(&place, &["".into()], &carry::Watch::default()).unwrap();
        }
        assert!(!folders.has_work());
        // gone like everything else in the library
        let hd = folders.scan().into_iter().find(|i| i.entry.game == "s4").unwrap();
        folders.remove(&hd).unwrap();
        assert!(!top.0.join("games/The Settlers IV").exists());
    }

    /// It ended after each step: the next start goes on.
    #[test]
    fn ended_in_the_middle() {
        for step in 0..3 {
            let top = Top::new(&format!("step{step}"));
            let (folders, hd) = (top.folders(), entry("s4/hd-patch/hd", crate::kept::GRAPHICS));
            let old = top.old(&hd, "1", 5);
            if step > 0 {
                note_version(&old, "1").unwrap();
            }
            if step > 1 {
                carry::sign(&old, Path::new("page")).unwrap();
            }
            folders.move_over();
            assert_eq!((top.inside(HD_AT).as_deref(), old.exists()), (Some("1"), false), "after step {step}");
            assert_eq!(folders.scan()[0].version, "1");
        }
    }

    #[test]
    fn from_another_disk() {
        let top = Top::new("disk");
        let (folders, hd) = (top.folders(), entry("s4/hd-patch/hd", crate::kept::GRAPHICS));
        let (older, old) = (top.old(&hd, "1", 5), top.old(&hd, "2", 9));
        assert!(folders.goes_on("HDPatch (moving)") && !folders.goes_on("The Settlers IV"));
        let stopped = carry::Watch::default();
        stopped.stop.store(true, Ordering::Relaxed);
        assert!(folders.bring_over(&stopped).is_err() && old.exists() && folders.places().is_empty());
        assert!(folders.bring_over(&carry::Watch::default()).unwrap());
        assert!(top.inside(HD_AT).as_deref() == Some("2") && old.exists(), "somebody may read the old one still");
        assert_eq!(folders.scan().len(), 1);
        assert!(!folders.bring_over(&carry::Watch::default()).unwrap());
        // the next start
        assert_eq!(folders.move_over().len(), 1);
        assert!(!old.exists() && top.inside(HD_AT).as_deref() == Some("2"));
        folders.move_over();
        assert!(!older.exists());
    }

    /// What somebody has put there themselves is not ours.
    #[test]
    fn a_taken_place() {
        let top = Top::new("taken");
        let (folders, hd) = (top.folders(), entry("s4/hd-patch/hd", crate::kept::GRAPHICS));
        let old = top.old(&hd, "1", 5);
        fs::create_dir_all(top.0.join("games").join(HD_AT).join("inside")).unwrap();
        fs::write(top.0.join("games").join(HD_AT).join("inside/a"), "theirs").unwrap();
        assert!(folders.move_over().is_empty() && !folders.bring_over(&carry::Watch::default()).unwrap());
        assert!(old.exists() && top.inside(HD_AT).as_deref() == Some("theirs"));
        assert_eq!(folders.scan().len(), 1);
    }
}

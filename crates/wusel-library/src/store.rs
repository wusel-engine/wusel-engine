// SPDX-License-Identifier: GPL-3.0-or-later

//! What is installed: `<folder>/<id>/<version>/` with the files and
//! `entry.json`, the entry as it was. So credits, licence and page are there
//! offline, even if the entry leaves the list.
//!
//! Everything is prepared in a work folder beside it and moved into place in
//! one step. Whatever happens before leaves nothing where maps are looked for.

use crate::download::{Stop, Watch};
use crate::entry::{Entry, Get, Kind};
use crate::error::{Error, Result};
use crate::facts::Facts;
use crate::unpack::{self, ENDINGS, MAP_ENDINGS, Unpacked, has_ending};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const ENTRY_FILE: &str = "entry.json";
/// Beside the data of a free game: where it is from and where its source is.
pub const SOURCE_FILE: &str = "SOURCE.txt";
const WORK: &str = ".work";
/// The folders in [`Folders::maps`].
pub const GAMES: [&str; 5] = ["s1", "s2", "s3", "s4", "wl"];
/// What Settlers United puts beside a map.
pub(crate) const SIDECAR: &str = "meta.json";
/// The list itself.
pub(crate) const LIST: &str = ".list";
/// Parts of downloads that nobody goes on with are thrown away after this.
const OLD_PART: Duration = Duration::from_secs(7 * 86_400);
/// Work folders are only left behind if the game was killed. Another running
/// game never needs one for so long.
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
}

#[derive(Debug, Clone, PartialEq)]
pub struct Installed {
    pub entry: Entry,
    /// The name of its folder: the version of the data, or part of a hash.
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
            Kind::Data | Kind::AddOn => &self.data,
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

    /// An empty folder of our own.
    pub fn work(&self, kind: Kind) -> Result<Work> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let work = self.root(kind).join(WORK);
        fs::create_dir_all(&work)?;
        loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = work.join(format!("{}-{n}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Work(path)),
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
            let folders = entries(&work).into_iter().filter(|p| !p.ends_with("parts") && older(p, OLD_WORK));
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
        for root in roots {
            for version in entries(root).iter().flat_map(|g| entries(g)).flat_map(|s| entries(&s)).flat_map(|n| entries(&n)) {
                if !version.join(ENTRY_FILE).is_file() || version.strip_prefix(root).is_ok_and(|p| p.starts_with(WORK)) {
                    continue;
                }
                match read(&version) {
                    Ok(i) => out.push(i),
                    Err(e) => log::warn!("{}: {e}", version.display()),
                }
            }
        }
        out
    }

    /// Moves a finished folder to its place.
    fn commit(&self, work: Work, entry: &Entry, version: &str) -> Result<PathBuf> {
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

    pub fn remove(&self, installed: &Installed) -> Result<()> {
        let trash = self.work(installed.entry.kind)?;
        // first away from where maps are looked for, then file by file
        fs::rename(&installed.folder, trash.0.join("old"))?;
        // the folders above it, as far as they are empty now
        for folder in installed.folder.ancestors().skip(1).take(3) {
            if fs::remove_dir(folder).is_err() {
                break;
            }
        }
        Ok(())
    }
}

/// A folder in the making; whatever is still in it at the end is thrown away.
pub struct Work(PathBuf);

impl Work {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        if self.0.exists()
            && let Err(e) = fs::remove_dir_all(&self.0)
        {
            log::warn!("{}: {e}", self.0.display());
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
        version: folder.file_name().unwrap_or_default().to_string_lossy().into_owned(),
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
    if matches!(entry.kind, Kind::Data | Kind::AddOn) {
        fs::write(work.path().join(SOURCE_FILE), source_text(entry))?;
    }
    let record = Record { format: 1, entry: entry.clone(), installed: now, maps, bytes };
    let mut file = fs::File::create(work.path().join(ENTRY_FILE))?;
    file.write_all(&serde_json::to_vec_pretty(&record).map_err(|e| Error::Disk(e.to_string()))?)?;
    file.sync_all()?;
    drop(file);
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

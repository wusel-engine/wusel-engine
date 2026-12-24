// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's presets: one JSON file for each in one folder. People may have thousands of them.
//!
//! | in the folder | what |
//! |---|---|
//! | `<id>.json` | a preset |
//! | `deleted/<id>.json` | one that was deleted in the last [`KEPT_DAYS`] days |
//! | `marks.list` | what people did with them ([`Mark`]), as JSON by id; another ending than the presets have, which older versions take for one of these |

use crate::preset::{Preset, RECOMMENDED, clean_name};
use crate::text::LONGEST;
use crate::{Mark, OPTIONS, Report};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Error, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a deleted preset can be brought back.
pub const KEPT_DAYS: u64 = 30;

pub struct Store {
    pub dir: PathBuf,
}

/// What a folder holds.
#[derive(Default)]
pub struct Found {
    /// Each with the time its file was written, in seconds since 1970.
    pub presets: Vec<(Preset, u64)>,
    /// Names of files that are no presets, although they look like some.
    pub broken: Vec<String>,
}

impl Store {
    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn deleted_dir(&self) -> PathBuf {
        self.dir.join("deleted")
    }

    /// The built-in presets, then the player's by name.
    pub fn list(&self) -> Vec<Preset> {
        let mut own: Vec<Preset> = self.own().presets.into_iter().map(|p| p.0).collect();
        own.sort_by_cached_key(|p| (crate::in_order(&p.name.to_lowercase()), p.id.clone()));
        (0..=RECOMMENDED).map(Preset::builtin).chain(own).collect()
    }

    /// The player's presets, by id. A file that cannot be read only hides itself.
    pub fn own(&self) -> Found {
        let mut all = read_folder(&self.dir);
        all.presets.retain(|(p, _)| Preset::by_id(&p.id).is_none());
        all
    }

    /// Those that were deleted lately, by id, with the time of that. Older ones are gone now.
    pub fn deleted(&self) -> Vec<(Preset, u64)> {
        let dir = self.deleted_dir();
        let oldest = now().saturating_sub(KEPT_DAYS * 24 * 3600);
        let mut all = read_folder(&dir).presets;
        all.retain(|(p, when)| {
            let keep = *when >= oldest;
            if !keep {
                let _ = fs::remove_file(dir.join(format!("{}.json", p.id)));
            }
            keep
        });
        all
    }

    pub fn load(&self, id: &str) -> Option<Preset> {
        Preset::by_id(id).or_else(|| Some(self.read(id)?.0))
    }

    /// One of the player's own, with what could not be read.
    pub fn read(&self, id: &str) -> Option<(Preset, Report)> {
        let id = Some(id).filter(|id| valid_id(id) && Preset::by_id(id).is_none())?;
        read_file(&self.path(id), id)
    }

    pub fn save(&self, p: &Preset) -> Result<()> {
        if !p.custom || !valid_id(&p.id) || Preset::by_id(&p.id).is_some() {
            return Err(Error::other("not a custom preset"));
        }
        write(&self.path(&p.id), &p.to_json())
    }

    /// Give a preset without a file (from a text, or [`Preset::own`]) one of its
    /// own.
    pub fn add(&self, mut p: Preset) -> Result<Preset> {
        p.custom = true;
        p.id = self.new_id(&p.name);
        self.save(&p)?;
        Ok(p)
    }

    /// A personal copy of `from` named `name` (saved).
    pub fn copy(&self, from: &Preset, name: &str) -> Result<Preset> {
        self.add(copy_of(from, name))
    }

    /// The preset that changes of a built-in one go to until it gets a name, just like `from` again
    /// (saved). What it was before, if anything, can be brought back.
    pub fn working_copy(&self, from: &Preset, name: &str) -> Result<Preset> {
        let mut p = copy_of(from, name);
        p.custom = true;
        p.id = crate::working_id(from.base);
        if self.path(&p.id).exists() {
            self.delete_as(&p.id, &self.former_id(&p.id))?;
        }
        self.save(&p)?;
        Ok(p)
    }

    /// One that got its name that way moves away: the next change of the built-in preset would take
    /// its place.
    pub fn rename(&self, id: &str, name: &str) -> Result<Preset> {
        let mut p = self.load(id).filter(|p| p.custom).ok_or_else(|| Error::other("no such preset"))?;
        let name = clean_name(name);
        if !name.is_empty() {
            p.name = name;
        }
        if crate::working(id).is_some() {
            let p = self.add(p)?;
            fs::remove_file(self.path(id))?;
            return Ok(p);
        }
        self.save(&p)?;
        Ok(p)
    }

    /// It stays among the deleted ones for a while.
    pub fn delete(&self, id: &str) -> Result<()> {
        match crate::working(id) {
            // (there will be another one with this id)
            Some(_) => self.delete_as(id, &self.former_id(id)),
            None => self.delete_as(id, id),
        }
    }

    /// The same, under another id: the old one is used again.
    pub fn delete_as(&self, id: &str, new: &str) -> Result<()> {
        if [id, new].iter().any(|id| Preset::by_id(id).is_some() || !valid_id(id)) {
            return Err(Error::other("a built-in preset"));
        }
        let (from, dir) = (self.path(id), self.deleted_dir());
        fs::create_dir_all(&dir)?;
        // (its time says from now on when it was deleted)
        let _ = fs::File::options().append(true).open(&from).and_then(|f| f.set_modified(SystemTime::now()));
        fs::rename(from, dir.join(format!("{new}.json")))
    }

    /// For ever.
    pub fn forget(&self, id: &str) -> Result<()> {
        if Preset::by_id(id).is_some() || !valid_id(id) {
            return Err(Error::other("a built-in preset"));
        }
        fs::remove_file(self.path(id))
    }

    /// Bring a deleted one back, under another id if that is another one: what was a changed version of
    /// a built-in preset is that again ([`crate::former`]).
    pub fn restore_as(&self, id: &str, new: &str) -> Result<()> {
        if ![id, new].into_iter().all(valid_id) || self.path(new).exists() {
            return Err(Error::other("there is one with this id"));
        }
        fs::rename(self.deleted_dir().join(format!("{id}.json")), self.path(new))
    }

    /// Whatever cannot be read is as if nobody had done anything.
    pub fn marks(&self) -> BTreeMap<String, Mark> {
        self.marks_as_written().into_iter().filter_map(|(id, v)| Some((id, Mark::read(v.as_object()?)))).collect()
    }

    /// All of them: whoever is not there loses theirs.
    pub fn save_marks<'a>(&self, marks: impl IntoIterator<Item = (&'a str, &'a Mark)>) -> Result<()> {
        let mut before = self.marks_as_written();
        let mut all = Map::new();
        for (id, mark) in marks {
            // (what a later version wrote stays)
            let mut entry = before.remove(id).and_then(|v| if let Value::Object(v) = v { Some(v) } else { None }).unwrap_or_default();
            mark.write(&mut entry);
            if !entry.is_empty() {
                all.insert(id.into(), entry.into());
            }
        }
        write(&self.marks_path(), &Value::Object(all).to_string())
    }

    fn marks_path(&self) -> PathBuf {
        self.dir.join("marks.list")
    }

    fn marks_as_written(&self) -> Map<String, Value> {
        let text = fs::read_to_string(self.marks_path()).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// A file id for a new preset named `name`.
    fn new_id(&self, name: &str) -> String {
        let letters: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
        let mut slug = letters.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
        slug.truncate(24);
        if slug.is_empty() {
            slug = "preset".into();
        }
        let first = format!("my-{slug}");
        if self.is_taken(&first) { self.numbered(&first) } else { first }
    }

    fn is_taken(&self, id: &str) -> bool {
        self.path(id).exists() || self.deleted_dir().join(format!("{id}.json")).exists()
    }

    fn numbered(&self, id: &str) -> String {
        (2..).map(|n| format!("{id}-{n}")).find(|id| !self.is_taken(id)).unwrap_or_default()
    }

    /// For the changed version of a built-in preset that is deleted.
    fn former_id(&self, id: &str) -> String {
        self.numbered(id)
    }
}

fn copy_of(from: &Preset, name: &str) -> Preset {
    let mut p = Preset { name: clean_name(name), ..from.clone() };
    // what a built-in one is today, not what it will be some day
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        p.values.insert(o.key.into(), from.value(o));
    }
    p
}

/// Ids are file names: letters, digits and dashes.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn now() -> u64 {
    seconds(SystemTime::now())
}

fn seconds(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs()
}

/// A crash in the middle must not cost what was there.
fn write(path: &Path, text: &str) -> Result<()> {
    fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
    // (another running program may write the same preset)
    let new = path.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, text)?;
    fs::rename(&new, path)
}

fn read_file(path: &Path, id: &str) -> Option<(Preset, Report)> {
    if fs::metadata(path).ok()?.len() > LONGEST {
        return None;
    }
    Preset::from_json(id, &fs::read_to_string(path).ok()?)
}

/// Thousands of files, on all processors: people wait for the first page.
fn read_folder(dir: &Path) -> Found {
    let files: Vec<(String, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?.to_owned(), p)))
        .collect();
    // everybody takes the next few until there are none: nobody waits long for a slow one
    const AT_ONCE: usize = 32;
    let next = AtomicUsize::new(0);
    let work = || {
        let mut all = Found::default();
        while let Some(part) = files.chunks(AT_ONCE).nth(next.fetch_add(1, Ordering::Relaxed)) {
            for (id, path) in part {
                let time = || fs::metadata(path).and_then(|m| m.modified()).map_or(0, seconds);
                match read_file(path, id).filter(|_| valid_id(id)) {
                    Some((p, _)) => all.presets.push((p, time())),
                    None => all.broken.push(format!("{id}.json")),
                }
            }
        }
        all
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(files.len() / AT_ONCE + 1).min(8);
    let mut all = std::thread::scope(|s| {
        let others: Vec<_> = (1..threads).map(|_| s.spawn(work)).collect();
        let mut all = work();
        for part in others.into_iter().filter_map(|t| t.join().ok()) {
            all.presets.extend(part.presets);
            all.broken.extend(part.broken);
        }
        all
    });
    all.presets.sort_by(|a, b| a.0.id.cmp(&b.0.id));
    all.broken.sort();
    all
}

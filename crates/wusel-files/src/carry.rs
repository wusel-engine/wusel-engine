//! Copies of folders that are not ours, in one of our own: only what is needed of them, so that it
//! can be stopped and goes on later, and so that half a copy is never taken for a whole one. What
//! is copied is only read.
//!
//! In the folder for copies lies one folder for each ([`Plan::carry`]), with a note that says where
//! it is from ([`origin`]); [`remove`] takes away only what has such a note. What is not complete
//! yet lies in [`UNFINISHED`] there.
//!
//! A copy is locked: its files are read-only, and a list in it has the sum (SHA-256) of each. [`look`] says which of them
//! somebody has changed or taken away, [`mend`] puts the right ones back. What somebody has put there besides is theirs: it is
//! not in the list, and nobody touches it.
//!
//! How a copy gets its place, how a new one takes that of an old one, and how one goes again: `carry/place.rs`.

use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod place;

pub use place::{ADDED, added, all, bring_in, clear, is_free, let_be, only_added, put, remove, sign, take_over, tidy};

pub const UNFINISHED: &str = "unfinished";
/// In a copy: a few words for people who find it, and where it is from.
const NOTE: &str = "wusel-copy.txt";
/// In the note of a folder that was there before, what `from` is in that of a copy.
const TAKEN: &str = "folder";
/// Behind the name of a file while it is being copied.
const PART: &str = ".part";
/// In a copy: its files, each with its sum.
const LIST: &str = "wusel-copy.list";
const LIST_BEGINS: &str = "wusel-copy 2";
/// How copies are made now ([`Origin::form`]). One more, and every copy that was made before is made anew once.
pub const FORM: u32 = 2;
/// What the system reads as a path, where it is strict about that: in UTF-16, with the 0 at its end.
const LONGEST: usize = 260;
/// Before the sum and the path of a file in the list that was let go ([`let_go`]). Versions that do not know it keep such a
/// line as it is.
const GONE: &str = "gone ";
/// Between two looks at whether somebody has stopped it.
const BLOCK: usize = 1 << 20;
/// Folders in folders; more of them are a link to itself.
const DEEP: usize = 16;

struct Part {
    /// As seen from the folder.
    path: PathBuf,
    /// Where it lies, if it is from another one ([`Plan::and`]).
    from: Option<PathBuf>,
    bytes: u64,
    when: Option<SystemTime>,
}

/// Files of a folder.
#[derive(Default)]
pub struct Plan {
    from: PathBuf,
    parts: Vec<Part>,
    /// Folders with nothing in them: that they are there may be how a game is recognised.
    empty: Vec<PathBuf>,
}

/// How far it is, for others to see, and whether it is to stop.
#[derive(Default)]
pub struct Watch {
    pub done: AtomicU64,
    pub stop: AtomicBool,
}

impl Watch {
    /// [`ErrorKind::Interrupted`]: somebody has stopped it.
    fn go_on(&self) -> Result<()> {
        if self.stop.load(Ordering::Relaxed) { Err(ErrorKind::Interrupted.into()) } else { Ok(()) }
    }
}

impl Plan {
    /// These files and folders of `from`, with everything in them.
    pub fn new(from: &Path, places: &[PathBuf]) -> Plan {
        let mut plan = Plan { from: from.into(), ..Plan::default() };
        places.iter().for_each(|p| plan.gather(p, 0));
        plan.parts.sort_by(|a, b| a.path.cmp(&b.path));
        plan.parts.dedup_by(|a, b| a.path == b.path);
        plan
    }

    /// With these files of another folder in `to`, where they are not there already.
    pub fn and(mut self, other: Plan, to: &Path) -> Plan {
        let Plan { from, parts, empty } = other;
        for p in parts {
            let path = to.join(&p.path);
            if let Err(at) = self.parts.binary_search_by(|o| o.path.cmp(&path)) {
                let from = p.from.unwrap_or_else(|| from.join(&p.path));
                self.parts.insert(at, Part { path, from: Some(from), ..p });
            }
        }
        self.empty.extend(empty.iter().map(|e| to.join(e)));
        self
    }

    /// Without the files of which this is true.
    pub fn except(mut self, left: impl Fn(&Path) -> bool) -> Plan {
        self.parts.retain(|p| !left(&p.path));
        self
    }

    fn gather(&mut self, path: &Path, deep: usize) {
        let Ok(about) = std::fs::metadata(self.from.join(path)) else { return };
        if about.is_dir() {
            let Some(inside) = std::fs::read_dir(self.from.join(path)).ok().filter(|_| deep < DEEP) else { return };
            let inside: Vec<_> = inside.flatten().collect();
            if inside.is_empty() {
                self.empty.push(path.into());
            }
            inside.iter().for_each(|e| self.gather(&path.join(e.file_name()), deep + 1));
        } else if about.is_file() && path.file_name().is_some_and(|n| n != NOTE && n != LIST) {
            self.parts.push(Part { path: path.into(), from: None, bytes: about.len(), when: about.modified().ok() });
        }
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn bytes(&self) -> u64 {
        self.parts.iter().map(|p| p.bytes).sum()
    }

    /// The folder it is from.
    pub fn from(&self) -> &Path {
        &self.from
    }

    /// Its files: where they are, and as seen from the folder.
    pub fn files(&self) -> impl Iterator<Item = (PathBuf, &Path)> {
        self.parts.iter().map(|p| (self.source(p), p.path.as_path()))
    }

    fn source(&self, part: &Part) -> PathBuf {
        part.from.clone().unwrap_or_else(|| self.from.join(&part.path))
    }

    /// Folders in it with nothing in them.
    pub fn empty(&self) -> impl Iterator<Item = &Path> {
        self.empty.iter().map(|p| p.as_path())
    }

    /// The note for a copy of it: its name, and what it says.
    pub fn note(&self) -> (&'static str, String) {
        (NOTE, words(&self.from, self.bytes(), true, FORM))
    }

    /// Bytes of it that were copied before somebody stopped it.
    pub fn begun(&self, copies: &Path, name: &str) -> u64 {
        let to = copies.join(UNFINISHED).join(name);
        if !to.is_dir() {
            return 0;
        }
        self.parts.iter().filter(|p| p.is_at(&to)).map(|p| p.bytes).sum()
    }

    /// Copies everything that is not there yet, and gives it its place when it is complete:
    /// `place`, a folder that is not there yet, or has nothing but what is [`ADDED`]. `copies`: the folder for all copies.
    pub fn carry(&self, copies: &Path, name: &str, place: &Path, watch: &Watch) -> Result<()> {
        self.make(copies, name, place, false, watch)
    }

    /// The same where a copy of ours may be already: the new one takes its place when it is complete, and no sooner does the old
    /// one go. What the player has put into that, and what is [`ADDED`], comes along.
    pub fn anew(&self, copies: &Path, name: &str, place: &Path, watch: &Watch) -> Result<()> {
        self.make(copies, name, place, true, watch)
    }

    fn make(&self, copies: &Path, name: &str, place: &Path, over: bool, watch: &Watch) -> Result<()> {
        if !place::is_free(place, over) {
            return Err(ErrorKind::AlreadyExists.into());
        }
        if cfg!(windows) && self.longest(copies, name, place) > LONGEST {
            return Err(ErrorKind::InvalidFilename.into());
        }
        let to = copies.join(UNFINISHED).join(name);
        std::fs::create_dir_all(&to)?;
        self.empty.iter().try_for_each(|e| std::fs::create_dir_all(to.join(e)))?;
        // (what the player has thrown away in the old one, or worked on, does not come again: theirs comes along)
        let gone = if over { List::read(place).unwrap_or_default().gone } else { BTreeSet::new() };
        let thrown = Gone::let_go(&gone);
        let (mut list, mut left) = (List { gone, ..List::default() }, 0);
        for p in &self.parts {
            watch.go_on()?;
            let file = to.join(&p.path);
            if thrown.has(&p.path, &self.source(p)) {
                // (from an earlier time, when it was not thrown away yet)
                unlock(&file);
                _ = std::fs::remove_file(&file);
                left += p.bytes;
                watch.done.fetch_add(p.bytes, Ordering::Relaxed);
                continue;
            }
            // (from an earlier time)
            let sum = if p.is(&file) { sum_of(&file, watch)? } else { self.one(p, &file, watch)? };
            list.note(&to, &p.path, sum);
        }
        list.write(&to)?;
        crate::replace(&to.join(NOTE), words(&self.from, self.bytes() - left, true, FORM).as_bytes())?;
        place::put(copies, name, place, over)?;
        _ = std::fs::remove_dir(copies.join(UNFINISHED));
        Ok(())
    }

    /// The longest path while this is copied, and afterwards.
    fn longest(&self, copies: &Path, name: &str, place: &Path) -> usize {
        let long = |p: &Path| p.to_string_lossy().encode_utf16().count() + 1;
        let on_the_way = copies.join(UNFINISHED).join(name);
        let folder = long(&on_the_way).max(long(place));
        self.parts.iter().map(|p| folder + long(&p.path) + PART.len()).max().unwrap_or(folder)
    }

    /// Brings into a folder that is in use what it does not have yet. Of two files with the same
    /// name the newer one keeps it; the other one stays only with `both`, with a number behind its
    /// name. Nothing else that is there is touched.
    pub fn bring(&self, to: &Path, both: bool, watch: &Watch) -> Result<()> {
        self.bring_and(to, both, watch, &|_| false, &mut |_, _| {})
    }

    /// `stays`: what lies there at this path is not touched. `came`: hears of each file that has come, and its sum.
    fn bring_and(&self, to: &Path, both: bool, watch: &Watch, stays: &dyn Fn(&Path) -> bool, came: &mut dyn FnMut(&Path, String)) -> Result<()> {
        std::fs::create_dir_all(to)?;
        self.empty.iter().try_for_each(|e| std::fs::create_dir_all(to.join(e)))?;
        for p in &self.parts {
            watch.go_on()?;
            if stays(&p.path) {
                watch.done.fetch_add(p.bytes, Ordering::Relaxed);
                continue;
            }
            let place = to.join(&p.path);
            let there = std::fs::metadata(&place).ok().filter(|_| !p.is(&place));
            let place = match there {
                None if place.exists() => None,
                None => Some(place),
                Some(t) if p.when.zip(t.modified().ok()).is_some_and(|(ours, theirs)| theirs > ours) => numbered(&place).find(|n| p.is(n) || !n.exists()).filter(|n| both && !n.exists()),
                Some(_) => {
                    if both && let Some(other) = numbered(&place).find(|n| !n.exists()) {
                        crate::rename(&place, &other)?;
                    }
                    Some(place)
                }
            };
            match place {
                Some(place) => {
                    let sum = self.one(p, &place, watch)?;
                    came(place.strip_prefix(to).unwrap_or(&p.path), sum);
                }
                None => _ = watch.done.fetch_add(p.bytes, Ordering::Relaxed),
            }
        }
        Ok(())
    }

    /// The answer: its sum.
    fn one(&self, part: &Part, to: &Path, watch: &Watch) -> Result<String> {
        bring_one(&self.source(part), part.when, to, watch)
    }
}

/// What the note of a copy says. `made`: by us. Else it has no word `from`: programs before 0.6 take each folder with one for
/// a copy of theirs, and would delete it or put other files into it.
fn words(from: &Path, bytes: u64, made: bool, form: u32) -> String {
    let text = if made { "Wusel Engine has made this copy for you alone. It can be deleted: the program does it, or you." } else { "Wusel Engine plays with this folder. It was there before: the program does not delete it." };
    let key = if made { "from" } else { TAKEN };
    format!("{text}\r\nWhat is in it belongs to its makers: please do not pass it on.\r\n\r\n{key} = {}\r\nbytes = {bytes}\r\nform = {form}\r\n", from.display())
}

fn bring_one(from: &Path, when: Option<SystemTime>, to: &Path, watch: &Watch) -> Result<String> {
    let mut name = to.file_name().ok_or(ErrorKind::InvalidInput)?.to_owned();
    name.push(PART);
    let new = to.with_file_name(name);
    let work = || {
        to.parent().map_or(Ok(()), std::fs::create_dir_all)?;
        // (not as a copy of the system's: one from a disc could not be deleted again)
        let (from, mut file) = (File::open(from)?, File::create(&new)?);
        let sum = read(from, watch, |block| file.write_all(block))?;
        if let Some(when) = when {
            _ = file.set_modified(when);
        }
        drop(file);
        crate::rename(&new, to)?;
        Ok(sum)
    };
    work().inspect_err(|_| _ = std::fs::remove_file(&new))
}

/// All of it, in blocks, and its sum.
fn read(mut from: File, watch: &Watch, mut each: impl FnMut(&[u8]) -> Result<()>) -> Result<String> {
    let (mut block, mut sum) = (vec![0; BLOCK], Sha256::new());
    loop {
        let n = match from.read(&mut block) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        sum.update(&block[..n]);
        each(&block[..n])?;
        watch.done.fetch_add(n as u64, Ordering::Relaxed);
        watch.go_on()?;
    }
    Ok(sum.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The sum of a file (SHA-256, in small letters).
pub fn sum_of(file: &Path, watch: &Watch) -> Result<String> {
    read(File::open(file)?, watch, |_| Ok(()))
}

/// `Autumn.sav`: `Autumn (2).sav`, `Autumn (3).sav` …
fn numbered(path: &Path) -> impl Iterator<Item = PathBuf> {
    let part = |p: Option<&std::ffi::OsStr>| p.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let (name, ending) = (part(path.file_stem()), path.extension().map(|e| format!(".{}", part(Some(e)))).unwrap_or_default());
    (2..1000).map(move |n| path.with_file_name(format!("{name} ({n}){ending}")))
}

impl Part {
    fn is_at(&self, folder: &Path) -> bool {
        self.is(&folder.join(&self.path))
    }

    /// Whether this file is a copy of it.
    fn is(&self, file: &Path) -> bool {
        let Ok(there) = std::fs::metadata(file) else { return false };
        there.is_file() && there.len() == self.bytes && self.when.zip(there.modified().ok()).is_none_or(|(a, b)| near(a, b))
    }
}

/// Some sticks know the time only to two seconds.
fn near(a: SystemTime, b: SystemTime) -> bool {
    a.duration_since(b).unwrap_or_else(|e| e.duration()) <= Duration::from_secs(2)
}

// ---- the list, and the lock ----

struct Listed {
    sum: String,
    bytes: u64,
    /// Of the file as it lies there, in seconds since 1970.
    when: u64,
}

/// The files of a copy, by their paths in it.
#[derive(Default)]
struct List {
    files: BTreeMap<PathBuf, Listed>,
    /// Files that came once, with these sums, and are the player's since: also if they have thrown them away.
    gone: BTreeSet<(PathBuf, String)>,
    /// Lines that say nothing to us. They cost only their own files, and stay as they are.
    strange: Vec<String>,
}

/// For people, with `/`.
pub fn slashes(path: &Path) -> String {
    path.iter().map(|n| n.to_string_lossy()).collect::<Vec<_>>().join("/")
}

/// One name of a path on one line of the list: whatever would be something else there, and what is no text at all, stands as
/// `%` and its number.
fn line_of(name: &[u8]) -> String {
    let mut line = String::new();
    for part in name.utf8_chunks() {
        for c in part.valid().chars() {
            if c.is_control() || matches!(c, '%' | '\\' | ':') {
                c.encode_utf8(&mut [0; 4]).bytes().for_each(|b| line += &format!("%{b:02x}"));
            } else {
                line.push(c);
            }
        }
        part.invalid().iter().for_each(|b| line += &format!("%{b:02x}"));
    }
    line
}

/// What [`line_of`] has written. `None`: it never writes such a thing.
fn name_of(line: &str) -> Option<Vec<u8>> {
    let mut parts = line.split('%');
    let mut name = parts.next()?.as_bytes().to_vec();
    for part in parts {
        name.push(u8::from_str_radix(part.get(..2).filter(|n| n.bytes().all(|b| b.is_ascii_hexdigit()))?, 16).ok()?);
        name.extend(&part.as_bytes()[2..]);
    }
    // (nothing outside of the copy, whoever has written this)
    (!matches!(&name[..], b"" | b"." | b"..") && !name.contains(&b'/') && !name.contains(&0)).then_some(name)
}

#[cfg(unix)]
fn bytes_of(name: &OsStr) -> Option<&[u8]> {
    Some(std::os::unix::ffi::OsStrExt::as_bytes(name))
}

#[cfg(unix)]
fn os_name(name: Vec<u8>) -> Option<OsString> {
    Some(std::os::unix::ffi::OsStringExt::from_vec(name))
}

/// (Half a letter of UTF-16 in a name: such a file is copied, but nobody can list it.)
#[cfg(not(unix))]
fn bytes_of(name: &OsStr) -> Option<&[u8]> {
    name.to_str().map(str::as_bytes)
}

/// (From a stick that was filled on another system: no file here has such a name.)
#[cfg(not(unix))]
fn os_name(name: Vec<u8>) -> Option<OsString> {
    String::from_utf8(name).ok().filter(|n| !n.contains(['\\', ':'])).map(OsString::from)
}

fn path_to_line(path: &Path) -> Option<String> {
    let names: Option<Vec<String>> = path.iter().map(|n| bytes_of(n).map(line_of)).collect();
    names.map(|n| n.join("/"))
}

fn path_of_line(line: &str) -> Option<PathBuf> {
    line.split('/').map(|n| name_of(n).and_then(os_name)).collect()
}

fn seconds(about: &std::fs::Metadata) -> u64 {
    about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

impl List {
    /// `None`: this copy has none, or half of one.
    fn read(copy: &Path) -> Option<List> {
        let text = String::from_utf8(std::fs::read(copy.join(LIST)).ok()?).ok()?;
        let mut lines = text.lines();
        lines.next().filter(|l| *l == LIST_BEGINS)?;
        let one = |line: &str| -> Option<(PathBuf, Listed)> {
            let mut parts = line.splitn(4, ' ');
            let (sum, bytes, when) = (parts.next()?.to_owned(), parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
            Some((path_of_line(parts.next()?)?, Listed { sum, bytes, when }))
        };
        let mut list = List::default();
        for line in lines {
            if let Some((sum, path)) = line.strip_prefix(GONE).and_then(|l| l.split_once(' '))
                && let Some(path) = path_of_line(path)
            {
                list.gone.insert((path, sum.to_owned()));
                continue;
            }
            match one(line) {
                Some((path, l)) => _ = list.files.insert(path, l),
                None => list.strange.push(line.to_owned()),
            }
        }
        // (a list of nothing but such lines is none)
        (!list.files.is_empty() || list.strange.is_empty()).then_some(list)
    }

    fn write(&self, copy: &Path) -> Result<()> {
        let ours = self.files.iter().filter_map(|(path, l)| Some(format!("{} {} {} {}\n", l.sum, l.bytes, l.when, path_to_line(path)?)));
        let gone = self.gone.iter().filter_map(|(path, sum)| Some(format!("{GONE}{sum} {}\n", path_to_line(path)?)));
        let lines: String = ours.chain(gone).chain(self.strange.iter().map(|l| format!("{l}\n"))).collect();
        crate::replace(&copy.join(LIST), format!("{LIST_BEGINS}\n{lines}").as_bytes())
    }

    fn note(&mut self, copy: &Path, path: &Path, sum: String) {
        let Ok(about) = std::fs::metadata(copy.join(path)) else { return };
        if path_to_line(path).is_some() {
            self.files.insert(path.into(), Listed { sum, bytes: about.len(), when: seconds(&about) });
        }
    }

    fn bytes(&self) -> u64 {
        self.files.values().map(|l| l.bytes).sum()
    }

    fn lock(&self, copy: &Path) {
        self.files.keys().for_each(|p| lock(&copy.join(p)));
    }
}

/// Nobody writes to this file by mistake. (Where a disk does not know such a thing, it stays as it is.)
pub fn lock(file: &Path) {
    set_locked(file, true);
}

/// It may be written to and deleted again.
pub fn unlock(file: &Path) {
    set_locked(file, false);
}

pub fn is_locked(file: &Path) -> bool {
    std::fs::metadata(file).is_ok_and(|m| m.permissions().readonly())
}

fn set_locked(file: &Path, on: bool) {
    let Ok(mut how) = std::fs::metadata(file).map(|m| m.permissions()) else { return };
    if how.readonly() == on {
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        how.set_mode(if on { how.mode() & !0o222 } else { how.mode() | 0o200 });
    }
    #[cfg(not(unix))]
    how.set_readonly(on);
    _ = std::fs::set_permissions(file, how);
}

/// Everything in this folder of ours.
pub fn unlock_all(folder: &Path) {
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        match e.file_type() {
            Ok(t) if t.is_dir() => unlock_all(&e.path()),
            Ok(t) if t.is_file() => unlock(&e.path()),
            _ => {}
        }
    }
}

/// Whether this disk knows files that are only read.
fn can_lock(copy: &Path) -> bool {
    let file = copy.join(NOTE);
    lock(&file);
    let can = is_locked(&file);
    unlock(&file);
    can
}

/// It has a list, and is locked.
pub fn is_sealed(copy: &Path) -> bool {
    List::read(copy).is_some()
}

/// Makes the list of a copy that was made without one, of these files in it, and locks them. Reads all of them.
pub fn seal(copy: &Path, names: &[PathBuf], watch: &Watch) -> Result<()> {
    origin(copy).ok_or(ErrorKind::NotFound)?;
    let mut list = List::default();
    for p in Plan::new(copy, names).parts {
        watch.go_on()?;
        list.note(copy, &p.path, sum_of(&copy.join(&p.path), watch)?);
    }
    list.write(copy)?;
    list.lock(copy);
    Ok(())
}

/// These files of a copy are the player's from now on: nobody looks at them any more, or puts others in their place. The copy
/// remembers that ([`gone`]).
pub fn let_go(copy: &Path, files: &[PathBuf]) -> Result<()> {
    let mut list = List::read(copy).ok_or(ErrorKind::NotFound)?;
    for path in files {
        if let Some(l) = list.files.remove(path) {
            list.gone.insert((path.clone(), l.sum));
        }
    }
    list.write(copy)?;
    note_size(copy, list.bytes())
}

/// Files that the player has thrown away in a copy, or taken over ([`gone`], [`away`]).
#[derive(Debug, Default)]
pub struct Gone(BTreeMap<String, Vec<Once>>);

#[derive(Debug)]
struct Once {
    sum: String,
    /// Where it has to be, if nobody has looked yet whether it still is ([`look`]).
    at: Option<PathBuf>,
}

impl Gone {
    fn of(files: impl Iterator<Item = (PathBuf, Once)>) -> Gone {
        let mut all = Gone::default();
        files.for_each(|(path, once)| all.0.entry(slashes(&path).to_lowercase()).or_default().push(once));
        all
    }

    fn let_go(files: &BTreeSet<(PathBuf, String)>) -> Gone {
        Gone::of(files.iter().map(|(path, sum)| (path.clone(), Once { sum: sum.clone(), at: None })))
    }

    /// Whether `from` is such a file, for this path in the copy, however it is written: in another edition the same folder
    /// has other capitals. Another file of that name is a new one.
    pub fn has(&self, path: &Path, from: &Path) -> bool {
        let Some(all) = self.0.get(&slashes(path).to_lowercase()) else { return false };
        let mut all = all.iter().filter(|o| o.at.as_ref().is_none_or(|f| matches!(f.try_exists(), Ok(false)))).peekable();
        all.peek().is_some() && sum_of(from, &Watch::default()).is_ok_and(|sum| all.any(|o| o.sum == sum))
    }
}

/// What was let go in this copy. Nothing in a folder that is none.
pub fn gone(copy: &Path) -> Gone {
    Gone::let_go(&List::read(copy).unwrap_or_default().gone)
}

/// The same, and what is only not there any more, whether the player has taken it away or it was lost: for files of which
/// that is the same.
pub fn away(copy: &Path) -> Gone {
    let mut all = gone(copy);
    let here = List::read(copy).unwrap_or_default().files.into_iter();
    for (path, once) in Gone::of(here.map(|(path, l)| (path.clone(), Once { sum: l.sum, at: Some(copy.join(path)) }))).0 {
        all.0.entry(path).or_default().extend(once);
    }
    all
}

/// The files of a copy and their sums, by their paths in it. Nothing without a list.
pub fn sums(copy: &Path) -> BTreeMap<PathBuf, String> {
    List::read(copy).map(|l| l.files.into_iter().map(|(path, l)| (path, l.sum)).collect()).unwrap_or_default()
}

/// Files that are not as they were when they came, or are not there any more. Only what somebody may have touched is read: by
/// its size and time, or because it is not locked. [`ErrorKind::NotFound`]: it has no list.
pub fn look(copy: &Path, watch: &Watch) -> Result<Vec<PathBuf>> {
    let mut list = List::read(copy).ok_or(ErrorKind::NotFound)?;
    let (mut wrong, mut new, locks) = (Vec::new(), false, can_lock(copy));
    for (path, l) in &mut list.files {
        watch.go_on()?;
        let file = copy.join(path);
        let Some(about) = std::fs::metadata(&file).ok().filter(|m| m.is_file() && m.len() == l.bytes) else {
            wrong.push(path.clone());
            continue;
        };
        let open = locks && !about.permissions().readonly();
        if !open && near(UNIX_EPOCH + Duration::from_secs(l.when), UNIX_EPOCH + Duration::from_secs(seconds(&about))) {
            continue;
        }
        if sum_of(&file, watch)? == l.sum {
            (l.when, new) = (seconds(&about), true);
            lock(&file);
        } else {
            wrong.push(path.clone());
        }
    }
    if new {
        list.write(copy)?;
    }
    Ok(wrong)
}

/// Its note says so many bytes.
fn note_size(copy: &Path, bytes: u64) -> Result<()> {
    let Origin { from, made, form, .. } = origin(copy).ok_or(ErrorKind::NotFound)?;
    crate::replace(&copy.join(NOTE), words(&from, bytes, made, form).as_bytes())
}

/// Where a copy is from, and how large it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub from: PathBuf,
    pub bytes: u64,
    /// By us. Else somebody had put it there, and has said that we are to play with it ([`take_over`]).
    pub made: bool,
    /// Which version of the program made it: [`FORM`] in those of today, 1 before there was a word about it.
    pub form: u32,
}

/// `None`: this folder is no copy of ours.
pub fn origin(copy: &Path) -> Option<Origin> {
    let text = String::from_utf8_lossy(&std::fs::read(copy.join(NOTE)).ok()?).into_owned();
    let value = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=').map(|v| v.trim().to_owned()));
    let from = value("from");
    let made = from.is_some();
    let number = |key: &str| -> Option<u64> { value(key)?.parse().ok() };
    Some(Origin { from: from.or_else(|| value(TAKEN))?.into(), bytes: number("bytes").unwrap_or(0), made, form: number("form").and_then(|f| f.try_into().ok()).unwrap_or(1) })
}

/// Brings what a copy of ours lacks ([`Plan::bring`]). Its note says how large it is afterwards: also when somebody
/// has stopped that in the middle, for what came until then is not counted another time.
pub fn fill(copy: &Path, plan: &Plan, watch: &Watch) -> Result<()> {
    origin(copy).ok_or(ErrorKind::NotFound)?;
    let mut list = List::read(copy);
    // (what is there and not in the list is the player's, and what they have thrown away stays away)
    let thrown = gone(copy);
    let is_theirs = |p: &Part| copy.join(&p.path).exists() || thrown.has(&p.path, &plan.source(p));
    let theirs: BTreeSet<&Path> = match &list {
        Some(l) => plan.parts.iter().filter(|p| !l.files.contains_key(&p.path) && is_theirs(p)).map(|p| p.path.as_path()).collect(),
        None => BTreeSet::new(),
    };
    plan.parts.iter().filter(|p| !theirs.contains(p.path.as_path())).for_each(|p| unlock(&copy.join(&p.path)));
    let mut came = |path: &Path, sum: String| list.iter_mut().for_each(|l| l.note(copy, path, sum.clone()));
    let brought = plan.bring_and(copy, false, watch, &|p| theirs.contains(p), &mut came);
    let noted = match &list {
        Some(l) => {
            l.lock(copy);
            l.write(copy).and_then(|()| note_size(copy, l.bytes()))
        }
        // (one from an earlier version, before it is sealed)
        None => std::fs::read_dir(copy).and_then(|all| {
            let names: Vec<PathBuf> = all.flatten().map(|e| e.file_name().into()).collect();
            note_size(copy, Plan::new(copy, &names).bytes())
        }),
    };
    // (what went wrong first says why)
    brought.and(noted)
}

/// Bytes that still fit where this folder is (or will be), if the system can tell.
pub fn room(folder: &Path) -> Option<u64> {
    free(folder.ancestors().find(|f| f.is_dir())?)
}

#[cfg(unix)]
fn free(folder: &Path) -> Option<u64> {
    let all = rustix::fs::statvfs(folder).ok()?;
    Some(all.f_bavail.saturating_mul(all.f_frsize))
}

#[cfg(windows)]
fn free(folder: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(folder: *const u16, ours: *mut u64, all: *mut u64, free: *mut u64) -> i32;
    }
    // (a network drive wants a `\` at the end)
    let name: Vec<u16> = folder.join("").as_os_str().encode_wide().chain([0]).collect();
    let mut ours = 0;
    // SAFETY: the name ends with 0, `ours` is one number, the others are not asked for
    let known = unsafe { GetDiskFreeSpaceExW(name.as_ptr(), &mut ours, std::ptr::null_mut(), std::ptr::null_mut()) } != 0;
    known.then_some(ours)
}

#[cfg(not(any(unix, windows)))]
fn free(_folder: &Path) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, files: &[(&str, usize)]) {
        for (name, bytes) in files {
            let path = folder.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![7; *bytes]).unwrap();
        }
    }

    /// The note says how large a copy is, also when what it lacked came in two parts because somebody stopped it.
    #[test]
    fn a_copy_that_was_filled_in_two_parts() {
        let dir = std::env::temp_dir().join(format!("wusel-fill-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let (game, copies) = (dir.join("game"), dir.join("copies"));
        write(&game, &[("a", 10), ("films/b", 200), ("films/c", 3000)]);
        let place = copies.join("Game");
        Plan::new(&game, &["a".into()]).carry(&copies, "Game", &place, &Watch::default()).unwrap();
        assert_eq!(origin(&place).unwrap().bytes, 10);
        // (the first file comes, then somebody stops it)
        let first = Plan::new(&game, &[PathBuf::from("films/b")]);
        fill(&place, &first, &Watch::default()).unwrap();
        let (stopped, all) = (Watch::default(), Plan::new(&game, &["films".into()]));
        stopped.stop.store(true, Ordering::Relaxed);
        assert_eq!(fill(&place, &all, &stopped).unwrap_err().kind(), ErrorKind::Interrupted);
        assert_eq!(origin(&place).unwrap().bytes, 210);
        fill(&place, &all, &Watch::default()).unwrap();
        assert_eq!(origin(&place).unwrap(), Origin { from: game, bytes: 3210, made: true, form: FORM });
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Whatever somebody does to a locked copy is found, and it is made anew from the game; what they have put beside its files
    /// stays.
    #[test]
    fn a_locked_copy() {
        let dir = std::env::temp_dir().join(format!("wusel-locked-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let (game, copies, watch) = (dir.join("game"), dir.join("copies"), Watch::default());
        write(&game, &[("Größe/a b", 10), ("films/b", 200), ("films/c", 3000), ("d", 4)]);
        let place = copies.join("Game");
        Plan::new(&game, &["Größe".into(), "films".into(), "d".into()]).carry(&copies, "Game", &place, &watch).unwrap();
        let all = ["Größe/a b", "d", "films/b", "films/c"];
        assert!(is_sealed(&place) && all.iter().all(|f| is_locked(&place.join(f)) && !is_locked(&game.join(f))));
        assert_eq!(sums(&place).into_keys().collect::<Vec<_>>(), all.map(PathBuf::from));
        if cfg!(windows) {
            // (whoever is root on Linux may write everywhere)
            assert!(std::fs::write(place.join("d"), "mine").is_err());
        }
        assert!(look(&place, &watch).unwrap().is_empty());

        // unlocked and as it was; changed, with the same size and time; another size; gone; something new
        let when = std::fs::metadata(place.join("films/b")).unwrap().modified().unwrap();
        ["Größe/a b", "films/b", "films/c", "d"].iter().for_each(|f| unlock(&place.join(f)));
        std::fs::write(place.join("films/b"), [8; 200]).unwrap();
        File::options().write(true).open(place.join("films/b")).unwrap().set_modified(when).unwrap();
        std::fs::write(place.join("films/c"), "short").unwrap();
        std::fs::remove_file(place.join("d")).unwrap();
        std::fs::write(place.join("films/mine"), "mine").unwrap();
        let wrong = look(&place, &watch).unwrap();
        assert_eq!(wrong, ["d", "films/b", "films/c"].map(PathBuf::from));
        assert!(is_locked(&place.join("Größe/a b")), "nothing was wrong with it");

        // the game itself has another `d` by now
        std::fs::write(game.join("d"), "else").unwrap();
        write(&game, &[("d", 5)]);
        Plan::new(&game, &["Größe".into(), "films".into(), "d".into()]).anew(&copies, "Game", &place, &watch).unwrap();
        assert!(look(&place, &watch).unwrap().is_empty());
        assert!(is_locked(&place.join("films/b")) && !is_locked(&place.join("films/mine")));
        assert_eq!(origin(&place).unwrap().bytes, 3215);

        // one of an earlier version has no list
        std::fs::remove_file(place.join(LIST)).unwrap();
        unlock_all(&place);
        assert_eq!(look(&place, &watch).unwrap_err().kind(), ErrorKind::NotFound);
        seal(&place, &["films".into(), "d".into()], &watch).unwrap();
        assert!(look(&place, &watch).unwrap().is_empty() && is_locked(&place.join("d")) && !is_locked(&place.join("Größe/a b")));
        // a line that nobody can read costs only itself, and nothing outside of the copy is believed
        let good = std::fs::read_to_string(place.join(LIST)).unwrap();
        std::fs::write(place.join(LIST), format!("{good}abc 4 5 ../d\nabc 4 5 a%2fb\nabc 4 5 100%\nabc\n")).unwrap();
        unlock(&place.join("d"));
        std::fs::write(place.join("d"), "mine").unwrap();
        assert_eq!(look(&place, &watch).unwrap(), [PathBuf::from("d")]);
        assert_eq!(sums(&place).len(), 4);
        // (it is the player's now)
        let sum = sums(&place).remove(Path::new("d")).unwrap();
        let_go(&place, &["d".into()]).unwrap();
        assert!(look(&place, &watch).unwrap().is_empty() && std::fs::read_to_string(place.join(LIST)).unwrap().ends_with(&format!("gone {sum} d\nabc 4 5 ../d\nabc 4 5 a%2fb\nabc 4 5 100%\nabc\n")));
        // another one of the same name is none of them, nor one that is there
        std::fs::write(dir.join("as before"), "it").unwrap();
        let (before, it) = (dir.join("as before"), sum_of(&dir.join("as before"), &watch).unwrap());
        std::fs::write(place.join(LIST), format!("{LIST_BEGINS}\n{it} 2 5 gone too\n{it} 2 5 films/b\ngone {it} d\n")).unwrap();
        let known = gone(&place);
        assert!(known.has(Path::new("D"), &before) && !known.has(Path::new("d"), &place.join(LIST)) && !known.has(Path::new("d"), Path::new("/not/here")));
        assert!(!known.has(Path::new("gone too"), &before) && !known.has(Path::new("films/b"), &before) && !gone(&game).has(Path::new("d"), &before));
        let known = away(&place);
        assert!(["d", "gone too"].iter().all(|f| known.has(Path::new(f), &before)) && !known.has(Path::new("films/b"), &before));
        std::fs::write(place.join(LIST), format!("{LIST_BEGINS}\nabc 4 5 ../d\n")).unwrap();
        assert!(!is_sealed(&place));
        std::fs::remove_dir_all(&dir).unwrap_or_else(|_| {
            unlock_all(&dir);
            std::fs::remove_dir_all(&dir).unwrap();
        });
    }

    /// What somebody has thrown away in a copy does not come again when it is made anew, and what was lost does.
    #[test]
    fn thrown_away_stays_away() {
        let dir = std::env::temp_dir().join(format!("wusel-thrown-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let (game, copies, watch) = (dir.join("game"), dir.join("copies"), Watch::default());
        write(&game, &[("maps/a", 10), ("maps/b", 20), ("maps/c", 30), ("x", 5)]);
        let (place, plan) = (copies.join("Game"), || Plan::new(&game, &["maps".into(), "x".into()]));
        plan().carry(&copies, "Game", &place, &watch).unwrap();
        ["maps/a", "maps/b"].iter().for_each(|f| unlock(&place.join(f)));
        std::fs::remove_file(place.join("maps/a")).unwrap();
        std::fs::write(place.join("maps/b"), "mine").unwrap();
        let_go(&place, &["maps/a".into(), "maps/b".into()]).unwrap();
        // (the second time the new list has to know it still)
        for _ in 0..2 {
            unlock(&place.join("x"));
            std::fs::remove_file(place.join("x")).unwrap();
            write(&copies.join(UNFINISHED).join("Game"), &[("maps/a", 10)]);
            plan().anew(&copies, "Game", &place, &watch).unwrap();
            assert!(!place.join("maps/a").exists() && gone(&place).has(Path::new("maps/a"), &game.join("maps/a")));
            assert_eq!(std::fs::read_to_string(place.join("maps/b")).unwrap(), "mine");
            assert_eq!(std::fs::read_dir(place.join("maps")).unwrap().count(), 2);
            assert_eq!(sums(&place).into_keys().collect::<Vec<_>>(), ["maps/c", "x"].map(PathBuf::from));
            assert_eq!(origin(&place).unwrap().bytes, 35);
        }
        fill(&place, &plan(), &watch).unwrap();
        assert!(!place.join("maps/a").exists() && std::fs::read_to_string(place.join("maps/b")).unwrap() == "mine");
        // another one that the game has under this name is a new one
        std::fs::write(game.join("maps/a"), "a new one").unwrap();
        fill(&place, &plan(), &watch).unwrap();
        assert!(std::fs::read_to_string(place.join("maps/a")).unwrap() == "a new one" && is_locked(&place.join("maps/a")));
        unlock_all(&dir);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// What somebody puts into a copy is theirs: nothing newer takes its place, and it stays when the copy goes.
    #[test]
    fn files_of_the_player_in_a_copy() {
        let dir = std::env::temp_dir().join(format!("wusel-theirs-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let (game, copies, watch) = (dir.join("game"), dir.join("copies"), Watch::default());
        write(&game, &[("maps/a", 10), ("hd/x", 20)]);
        let place = copies.join("Game");
        Plan::new(&game, &["maps".into()]).carry(&copies, "Game", &place, &watch).unwrap();
        Plan::new(&game.join("hd"), &["x".into()]).carry(&copies, "HD", &place.join("more/hd"), &watch).unwrap();
        std::fs::write(place.join("maps/mine"), "mine").unwrap();
        std::fs::write(place.join("more/hd/mine"), "mine, too").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        write(&game, &[("maps/mine", 77), ("maps/new", 5)]);
        fill(&place, &Plan::new(&game, &["maps".into()]), &watch).unwrap();
        assert_eq!(std::fs::read_to_string(place.join("maps/mine")).unwrap(), "mine");
        assert!(is_locked(&place.join("maps/new")) && !is_locked(&place.join("maps/mine")));
        assert_eq!(origin(&place).unwrap().bytes, 15);
        remove(&copies, &place).unwrap();
        let kept = copies.join("Game (your files)");
        let all: Vec<String> = Plan::new(&kept, &["".into()]).parts.iter().map(|p| slashes(&p.path)).collect();
        assert_eq!(all, ["maps/mine", "more/hd/mine"]);
        assert!(!place.exists() && !copies.join(UNFINISHED).exists());
        // the next one has its own folder for them, and one without any leaves nothing
        Plan::new(&game, &["maps/a".into()]).carry(&copies, "Game", &place, &watch).unwrap();
        std::fs::write(place.join("b"), "b").unwrap();
        remove(&copies, &place).unwrap();
        assert!(copies.join("Game (your files) 2/b").is_file());
        std::fs::remove_dir_all(&copies).unwrap();
        Plan::new(&game, &["maps/a".into()]).carry(&copies, "Game", &place, &watch).unwrap();
        remove(&copies, &place).unwrap();
        assert!(!copies.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn every_name_has_a_line() {
        for (name, line) in [(&b"gr\xfcn.swd"[..], "gr%fcn.swd"), ("grün 100%.swd".as_bytes(), "grün 100%25.swd"), (b"a\\b:c", "a%5cb%3ac"), (b"two\nlines\r", "two%0alines%0d"), (b" a  b ", " a  b ")] {
            assert_eq!(line_of(name), line);
            assert_eq!(name_of(line).as_deref(), Some(name), "{line}");
        }
        for line in ["", ".", "..", "%2e%2e", "a%2fb", "a%0", "a%zz", "a%+1", "%00"] {
            assert_eq!(name_of(line), None, "{line}");
        }
        assert_eq!(path_of_line("WORLDS/grün.swd"), Some(Path::new("WORLDS").join("grün.swd")));
        assert_eq!(path_of_line("WORLDS//x"), None);
    }

    /// Names that only such a system has. (macOS takes no name that is not UTF-8.)
    #[cfg(target_os = "linux")]
    #[test]
    fn strange_names_in_a_copy() {
        use std::os::unix::ffi::OsStrExt;
        let dir = std::env::temp_dir().join(format!("wusel-names-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        let (game, copies, watch) = (dir.join("game"), dir.join("copies"), Watch::default());
        write(&game, &[("maps/a\\b.swd", 1), ("maps/a:b.wld", 2), ("maps/two\nlines", 3), ("maps/100%", 4)]);
        let latin = Path::new("maps").join(OsStr::from_bytes(b"gr\xfcn.swd"));
        std::fs::write(game.join(&latin), "green").unwrap();
        let place = copies.join("Game");
        Plan::new(&game, &["maps".into()]).carry(&copies, "Game", &place, &watch).unwrap();
        assert!(is_sealed(&place) && look(&place, &watch).unwrap().is_empty());
        assert_eq!(sums(&place).len(), 5);
        unlock(&place.join(&latin));
        std::fs::write(place.join(&latin), "other").unwrap();
        assert_eq!(look(&place, &watch).unwrap(), [latin]);
        remove(&copies, &place).unwrap();
        assert!(!copies.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn two_folders_come_together() {
        let top = std::env::temp_dir().join(format!("wusel-bring-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, to) = (top.join("stick"), top.join("computer"));
        // (bytes tell which one it is; the hours say how old)
        let put = |folder: &Path, name: &str, bytes: usize, hours: u64| {
            write(folder, &[(name, bytes)]);
            let when = SystemTime::now() - Duration::from_secs(3600 * hours);
            File::options().write(true).open(folder.join(name)).unwrap().set_modified(when).unwrap();
        };
        for (name, stick, computer) in [("only.sav", Some((1, 5)), None), ("same.sav", Some((2, 5)), Some((2, 5))), ("network/a.sav", Some((3, 1)), Some((4, 9))), ("b", Some((5, 9)), Some((6, 1))), ("mine.sav", None, Some((7, 1)))] {
            stick.into_iter().for_each(|(bytes, hours)| put(&from, name, bytes, hours));
            computer.into_iter().for_each(|(bytes, hours)| put(&to, name, bytes, hours));
        }
        let plan = Plan::new(&from, &["".into()]);
        let sizes = |folder: &Path| {
            let all = Plan::new(folder, &["".into()]);
            all.parts.iter().map(|p| (p.path.display().to_string().replace('\\', "/"), p.bytes)).collect::<Vec<_>>()
        };
        let of = |all: &[(&str, u64)]| all.iter().map(|(n, b)| (n.to_string(), *b)).collect::<Vec<_>>();
        // (a second time changes nothing)
        for _ in 0..2 {
            let watch = Watch::default();
            plan.bring(&to, true, &watch).unwrap();
            assert_eq!(watch.done.into_inner(), plan.bytes());
            assert_eq!(sizes(&to), of(&[("b", 6), ("b (2)", 5), ("mine.sav", 7), ("network/a (2).sav", 4), ("network/a.sav", 3), ("only.sav", 1), ("same.sav", 2)]));
        }
        // settings: the newer ones, and no others
        let other = top.join("other");
        put(&other, "b", 8, 1);
        put(&other, "network/a.sav", 9, 9);
        plan.bring(&other, false, &Watch::default()).unwrap();
        assert_eq!(sizes(&other), of(&[("b", 8), ("network/a.sav", 3), ("only.sav", 1), ("same.sav", 2)]));
        assert_eq!(sizes(&from), of(&[("b", 5), ("network/a.sav", 3), ("only.sav", 1), ("same.sav", 2)]));
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn what_another_folder_adds() {
        let top = std::env::temp_dir().join(format!("wusel-and-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (one, other, copies) = (top.join("one"), top.join("other"), top.join("games"));
        write(&one, &[("DATA/a", 1), ("Worlds/mine.swd", 2)]);
        write(&other, &[("CD.gog", 30), ("maps/mine.swd", 9), ("maps/theirs.swd", 4)]);
        let plan = Plan::new(&one, &["DATA".into(), "Worlds".into()]);
        let plan = plan.and(Plan::new(&other, &["CD.gog".into()]), Path::new("")).and(Plan::new(&other.join("maps"), &["".into()]), Path::new("Worlds"));
        plan.carry(&copies, "II", &copies.join("II"), &Watch::default()).unwrap();
        let size = |name: &str| std::fs::metadata(copies.join("II").join(name)).map(|m| m.len()).ok();
        assert_eq!(["CD.gog", "DATA/a", "Worlds/mine.swd", "Worlds/theirs.swd"].map(size), [Some(30), Some(1), Some(2), Some(4)]);
        assert_eq!(all(&copies), [(copies.join("II"), Origin { from: one, bytes: 37, made: true, form: FORM })]);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn stops_goes_on_and_goes_away() {
        let top = std::env::temp_dir().join(format!("wusel-carry-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&top);
        let (from, copies) = (top.join("Spiele").join("Größe"), top.join("games"));
        write(&from, &[("Gfx/1.gfx", 1000), ("Gfx/2.gfx", 2000), ("Map/User/a.map", 30), ("setup.exe", 5000)]);
        std::fs::create_dir_all(from.join("Map/Empty")).unwrap();
        let plan = Plan::new(&from, &["Gfx".into(), "Map".into(), "not there".into(), "Gfx/1.gfx".into()]);
        assert_eq!((plan.parts.len(), plan.bytes(), plan.begun(&copies, "IV")), (3, 3030, 0));

        // stopped at once, and after the first file
        let watch = Watch { stop: true.into(), ..Watch::default() };
        let place = copies.join("IV");
        assert_eq!(plan.carry(&copies, "IV", &place, &watch).unwrap_err().kind(), ErrorKind::Interrupted);
        plan.one(&plan.parts[0], &copies.join(UNFINISHED).join("IV").join("Gfx/1.gfx"), &Watch::default()).unwrap();
        assert_eq!(plan.begun(&copies, "IV"), 1000);
        assert!(all(&copies).is_empty() && !place.exists(), "half a copy is none");

        let watch = Watch::default();
        plan.carry(&copies, "IV", &place, &watch).unwrap();
        assert_eq!(watch.done.into_inner(), 3030);
        assert!(place.join("Map/User/a.map").is_file() && place.join("Map/Empty").is_dir() && !place.join("setup.exe").exists() && !copies.join(UNFINISHED).exists());
        assert_eq!(all(&copies), [(place.clone(), Origin { from: from.clone(), bytes: 3030, made: true, form: FORM })]);
        assert_eq!(std::fs::metadata(place.join("Gfx/2.gfx")).unwrap().modified().unwrap(), std::fs::metadata(from.join("Gfx/2.gfx")).unwrap().modified().unwrap());
        // what is there is not written over
        assert_eq!(plan.carry(&copies, "IV", &place, &Watch::default()).unwrap_err().kind(), ErrorKind::AlreadyExists);

        // never what is not ours
        assert!(remove(&copies, &from).is_err() && from.join("setup.exe").is_file());
        clear(&copies, &|_| false).unwrap();
        remove(&copies, &place).unwrap();
        assert!(!copies.exists() && from.join("Gfx/2.gfx").is_file());
        clear(&copies, &|_| false).unwrap();
        assert!(room(&copies).is_some_and(|b| b > 0));
        std::fs::remove_dir_all(&top).unwrap();
    }
}

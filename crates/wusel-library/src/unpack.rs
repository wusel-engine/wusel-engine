// SPDX-License-Identifier: GPL-3.0-or-later

//! Unpacking archives of strangers. Nothing in an archive is believed: names
//! are made new or checked, sizes are counted while unpacking.

use crate::download::Watch;
use crate::entry::{Contents, Keep};
use crate::error::{Error, Foreign, Result};
use crate::facts::hex;
use crate::names;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::ops::ControlFlow;
use std::path::Path;
use zip::ZipArchive;
use zip::result::ZipError;

/// What a map or campaign can consist of; everything else stays packed.
pub const ENDINGS: [&str; 11] = ["map", "edm", "swd", "wld", "wmf", "wuselmap", "rtx", "eng", "ger", "lua", "txt"];
/// Of these, the maps. (The first game has no files for them; its worlds are the editor's own.)
pub const MAP_ENDINGS: [&str; 6] = ["map", "edm", "swd", "wld", "wmf", "wuselmap"];

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub files: usize,
    /// Unpacked: all files together, and one of them.
    pub bytes: u64,
    pub file: u64,
    /// The packed file itself.
    pub packed: u64,
}

impl Limits {
    pub const MAPS: Limits = Limits { files: 500, bytes: 256 << 20, file: 32 << 20, packed: 64 << 20 };
    /// For the data of a whole game.
    pub const DATA: Limits = Limits { files: 60_000, bytes: 3 << 30, file: 64 << 20, packed: 1 << 30 };
    /// For what the player hands over: collections of thousands of maps.
    pub const PACKS: Limits = Limits { files: 60_000, bytes: 8 << 30, file: 64 << 20, packed: 8 << 30 };
    /// The same for a game with its films, or graphics in high resolution.
    pub const LARGE: Limits = Limits { files: 100_000, bytes: 20 << 30, file: 2 << 30, packed: 20 << 30 };
}

/// More than this for every packed byte is a trap, not a map.
const RATIO: u64 = 200;
/// Tiny archives may pack well.
const RATIO_FROM: u64 = 1 << 20;
/// Folders in folders.
const MAX_DEPTH: usize = 12;
/// 7z archives say how much memory they need, in KB. Those of a normal
/// program need 64 MB at most.
const SEVEN_ZIP_MEMORY: usize = 256 << 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked {
    /// Below the target folder, with `/`.
    pub name: String,
    /// Its name in the archive.
    pub was: String,
    pub bytes: u64,
    pub sha256: String,
}

/// What a file is, by its first bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Zip,
    /// A setup program whose files can be read, as GOG has them.
    Setup,
    Foreign(Foreign),
    /// Perhaps a map.
    Other,
}

pub fn kind_of(path: &Path) -> std::io::Result<FileKind> {
    let mut first = Vec::new();
    File::open(path)?.take(8).read_to_end(&mut first)?;
    Ok(match &first[..] {
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => FileKind::Zip,
        [b'M', b'Z', ..] if wusel_inno::Setup::is_one(path) => FileKind::Setup,
        [b'M', b'Z', ..] => FileKind::Foreign(Foreign::Program),
        [b'R', b'a', b'r', b'!', ..] => FileKind::Foreign(Foreign::Rar),
        [b'7', b'z', 0xbc, 0xaf, ..] => FileKind::Foreign(Foreign::SevenZip),
        // gzip, xz, cabinet, bzip2
        [0x1f, 0x8b, ..] | [0xfd, b'7', b'z', b'X', ..] | [b'M', b'S', b'C', b'F', ..] | [b'B', b'Z', b'h', ..] => {
            FileKind::Foreign(Foreign::Other)
        }
        _ => FileKind::Other,
    })
}

pub(crate) fn has_ending(name: &str, endings: &[&str]) -> bool {
    name.rsplit_once('.').is_some_and(|(_, e)| endings.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// What to take out of an archive.
#[derive(Clone, Copy)]
pub enum Pick<'a> {
    /// Files that can belong to a map, with safe names.
    Maps,
    /// The same for a collection: the function says what of it, and may leave
    /// out folders at the beginning of the names.
    Pack(&'a dyn Fn(&str) -> Option<String>),
    /// These parts, with their own names; a name twice is an error.
    Parts(&'a [Keep]),
    /// What the function gives a name to, below the target folder.
    Named(&'a dyn Fn(&str) -> Option<String>),
}

/// A file in an archive, as the archive tells it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// With `/`; made of what the archive says, so never a path to use.
    pub name: String,
    pub bytes: u64,
    folder: bool,
    link: bool,
    locked: bool,
}

/// The names in an archive; nothing is unpacked.
pub fn list(archive: &Path, limits: Limits) -> Result<Vec<Listed>> {
    let mut all = match kind_of(archive)? {
        FileKind::Zip => zip_list(&mut open_zip(archive, limits)?)?,
        FileKind::Foreign(Foreign::SevenZip) => seven_zip_list(&open_seven_zip(archive, limits)?),
        FileKind::Setup => setup_list(&open_setup(archive, limits)?),
        FileKind::Foreign(f) => return Err(Error::ForeignArchive(f)),
        FileKind::Other => return Err(Error::BrokenArchive("no archive".into())),
    };
    all.iter_mut().for_each(|f| f.name = f.name.replace('\\', "/"));
    all.retain(|f| !f.folder && !f.name.ends_with('/'));
    Ok(all)
}

/// Unpacks into the empty folder `to`. `keep` empty: files that can belong to
/// a map, with safe names; else the parts it lists, with their own names. If
/// anything is wrong, the archive as a whole is refused; the caller throws the
/// folder away.
pub fn unpack(archive: &Path, to: &Path, keep: &[Keep], limits: Limits, watch: &Watch) -> Result<Vec<Unpacked>> {
    unpack_as(archive, to, if keep.is_empty() { Pick::Maps } else { Pick::Parts(keep) }, limits, watch)
}

/// The same for zip, 7z and setups, with a choice of what to take.
pub fn unpack_as(archive: &Path, to: &Path, pick: Pick, limits: Limits, watch: &Watch) -> Result<Vec<Unpacked>> {
    let packed = archive.metadata()?.len();
    let most = limits.bytes.min((packed.saturating_mul(RATIO)).max(RATIO_FROM));
    let mut write = Writing { to, limits, most, claimed: 0, sum: 0, part: vec![0; 128 << 10], out: Vec::new() };
    match kind_of(archive)? {
        FileKind::Zip => {
            let mut zip = open_zip(archive, limits)?;
            // First only look: a bad name at the end must not cost the work before.
            let (wanted, claimed) = choose(&zip_list(&mut zip)?, pick, limits, most)?;
            write.claimed = claimed;
            for (i, name, was) in wanted {
                let mut f = zip.by_index(i).map_err(broken)?;
                write.file(&mut f, name, was, watch)?;
            }
        }
        FileKind::Foreign(Foreign::SevenZip) => {
            let mut open = open_seven_zip(archive, limits)?;
            let all = seven_zip_list(&open);
            // What is not wanted has to be unpacked with the rest, as it lies between.
            if all.iter().map(|f| f.bytes).fold(0, u64::saturating_add) > most.saturating_mul(2) {
                return Err(Error::UnsafeArchive("too large when unpacked".into()));
            }
            let (wanted, claimed) = choose(&all, pick, limits, most)?;
            write.claimed = claimed;
            let mut wanted: std::collections::HashMap<String, (String, String)> =
                wanted.into_iter().map(|(i, name, was)| (all[i].name.clone(), (name, was))).collect();
            let mut result = Ok(());
            let read = open.for_each_entries(|e, from| {
                let next = match wanted.remove(&e.name).filter(|_| !e.is_directory) {
                    Some((name, was)) => write.file(from, name, was, watch),
                    None => skip(from, watch),
                };
                Ok(match next {
                    Ok(()) => ControlFlow::Continue(()),
                    Err(e) => {
                        result = Err(e);
                        ControlFlow::Break(())
                    }
                }
                .is_continue())
            });
            result?;
            read.map_err(broken_seven_zip)?;
            if !wanted.is_empty() {
                return Err(Error::BrokenArchive("files are missing".into()));
            }
        }
        FileKind::Setup => {
            let setup = open_setup(archive, limits)?;
            let (wanted, claimed) = choose(&setup_list(&setup), pick, limits, most)?;
            write.claimed = claimed;
            let mut unpack = setup.unpack();
            for (i, name, was) in wanted {
                write.file(&mut unpack.file(&setup.files()[i]), name, was, watch)?;
            }
        }
        FileKind::Foreign(f) => return Err(Error::ForeignArchive(f)),
        FileKind::Other => return Err(Error::BrokenArchive("no archive".into())),
    }
    Ok(write.out)
}

type Wanted = Vec<(usize, String, String)>;

/// Which files of an archive go where, and how large they say they are.
fn choose(all: &[Listed], pick: Pick, limits: Limits, most: u64) -> Result<(Wanted, u64)> {
    let mut wanted = Wanted::new();
    let mut names_taken = HashSet::new();
    let mut claimed = 0u64;
    for (i, f) in all.iter().enumerate() {
        let was = &f.name;
        let Some(name) = target(was, pick)? else { continue };
        if f.locked {
            return Err(Error::Encrypted);
        }
        if f.link {
            return Err(Error::UnsafeArchive(format!("a link: {was}")));
        }
        if f.folder || was.ends_with('/') {
            continue;
        }
        claimed = claimed.saturating_add(f.bytes);
        if f.bytes > limits.file || claimed > most {
            return Err(Error::UnsafeArchive("too large when unpacked".into()));
        }
        // the same name twice, also for systems that ignore upper and lower case
        let mut free = name.clone();
        let mut n = 2;
        while !names_taken.insert(free.to_lowercase()) {
            if !matches!(pick, Pick::Maps | Pick::Pack(_)) {
                return Err(Error::UnsafeArchive(format!("twice: {name}")));
            }
            let (stem, ending) = name.rsplit_once('.').unwrap_or((&name, ""));
            free = format!("{stem}-{n}.{ending}");
            n += 1;
        }
        wanted.push((i, free, was.clone()));
    }
    Ok((wanted, claimed))
}

struct Writing<'a> {
    to: &'a Path,
    limits: Limits,
    most: u64,
    claimed: u64,
    sum: u64,
    part: Vec<u8>,
    out: Vec<Unpacked>,
}

impl Writing<'_> {
    fn file(&mut self, from: &mut dyn Read, name: String, was: String, watch: &Watch) -> Result<()> {
        let path = self.to.join(&name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut target = File::create_new(&path)?;
        let (mut hash, mut bytes) = (Sha256::new(), 0u64);
        loop {
            watch.check()?;
            let n = from.read(&mut self.part).map_err(|e| Error::BrokenArchive(e.to_string()))?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            self.sum += n as u64;
            // the sizes in the archive may have been a lie
            if bytes > self.limits.file || self.sum > self.most {
                return Err(Error::UnsafeArchive("too large when unpacked".into()));
            }
            hash.update(&self.part[..n]);
            target.write_all(&self.part[..n])?;
        }
        (watch.progress)(self.sum, self.claimed);
        self.out.push(Unpacked { name, was, bytes, sha256: hex(&hash.finalize()) });
        Ok(())
    }
}

fn skip(from: &mut dyn Read, watch: &Watch) -> Result<()> {
    let mut part = vec![0; 64 << 10];
    loop {
        watch.check()?;
        if from.read(&mut part).map_err(|e| Error::BrokenArchive(e.to_string()))? == 0 {
            return Ok(());
        }
    }
}

type Zip = ZipArchive<BufReader<File>>;

fn open_zip(archive: &Path, limits: Limits) -> Result<Zip> {
    let mut file = File::open(archive)?;
    if file.metadata()?.len() > limits.packed {
        return Err(Error::TooLarge);
    }
    check_end(&mut file, limits)?;
    let zip = ZipArchive::new(BufReader::new(file)).map_err(broken)?;
    if zip.len() > limits.files {
        return Err(Error::UnsafeArchive("too many files".into()));
    }
    Ok(zip)
}

fn zip_list(zip: &mut Zip) -> Result<Vec<Listed>> {
    let count = zip.len();
    let one = |i: usize| {
        let f = zip.by_index_raw(i).map_err(broken)?;
        Ok(Listed {
            name: name_of(f.name_raw()),
            bytes: f.size(),
            folder: f.is_dir(),
            // regular files, folders, or no information
            link: f.unix_mode().is_some_and(is_odd),
            locked: f.encrypted(),
        })
    };
    (0..count).map(one).collect()
}

/// Neither a file nor a folder: a link or a device.
fn is_odd(mode: u32) -> bool {
    !matches!(mode & 0o170000, 0 | 0o100000 | 0o040000)
}

type SevenZip = sevenz_rust2::ArchiveReader<BufReader<File>>;

fn open_seven_zip(archive: &Path, limits: Limits) -> Result<SevenZip> {
    let file = File::open(archive)?;
    if file.metadata()?.len() > limits.packed {
        return Err(Error::TooLarge);
    }
    let password = sevenz_rust2::Password::empty();
    // Strangers' bytes: should the reader have a bug, it costs the archive and not the game.
    let open = || sevenz_rust2::ArchiveReader::new_with_memory_limit(BufReader::new(file), password, SEVEN_ZIP_MEMORY);
    let open = std::panic::catch_unwind(std::panic::AssertUnwindSafe(open));
    let open = open.unwrap_or_else(|_| Err(sevenz_rust2::Error::Other("the reader failed".into()))).map_err(broken_seven_zip)?;
    if open.archive().files.len() > limits.files {
        return Err(Error::UnsafeArchive("too many files".into()));
    }
    Ok(open)
}

fn seven_zip_list(open: &SevenZip) -> Vec<Listed> {
    let archive = open.archive();
    let one = |(i, f): (usize, &sevenz_rust2::ArchiveEntry)| Listed {
        name: f.name.clone(),
        bytes: f.size,
        folder: f.is_directory || f.is_anti_item,
        // what Unix says stands in the upper half, and Windows has a mark for its own links
        link: f.has_windows_attributes
            && (f.windows_attributes & 0x8000 != 0 && is_odd(f.windows_attributes >> 16) || f.windows_attributes & 0x400 != 0),
        locked: archive.is_file_encrypted(i),
    };
    archive.files.iter().enumerate().map(one).collect()
}

fn broken_seven_zip(e: sevenz_rust2::Error) -> Error {
    use sevenz_rust2::Error as E;
    match e {
        E::PasswordRequired | E::MaybeBadPassword(_) => Error::Encrypted,
        E::UnsupportedCompressionMethod(_) | E::Unsupported(_) | E::ExternalUnsupported | E::UnsupportedVersion { .. } => {
            Error::ForeignArchive(Foreign::SevenZip)
        }
        E::MaxMemLimited { .. } | E::EntryLimitExceeded { .. } | E::TotalSizeLimitExceeded { .. } => {
            Error::UnsafeArchive("too large when unpacked".into())
        }
        e => Error::BrokenArchive(e.to_string()),
    }
}

fn open_setup(archive: &Path, limits: Limits) -> Result<wusel_inno::Setup> {
    if archive.metadata()?.len() > limits.packed {
        return Err(Error::TooLarge);
    }
    let setup = wusel_inno::Setup::open(archive).map_err(|e| match e {
        wusel_inno::Error::NotInno => Error::ForeignArchive(Foreign::Program),
        wusel_inno::Error::Version(v) => {
            log::info!("{}: {v}", archive.display());
            Error::ForeignArchive(Foreign::Setup)
        }
        wusel_inno::Error::Locked => Error::Encrypted,
        e => Error::BrokenArchive(e.to_string()),
    })?;
    if setup.files().len() > limits.files {
        return Err(Error::UnsafeArchive("too many files".into()));
    }
    // (said before a gigabyte is unpacked)
    match setup.missing() {
        Some(part) => Err(Error::Part(part.file_name().unwrap_or_default().to_string_lossy().into_owned())),
        None => Ok(setup),
    }
}

/// Some files are there once for every language, with the same name: the first of them counts.
fn setup_list(setup: &wusel_inno::Setup) -> Vec<Listed> {
    let mut there = HashSet::new();
    let one = |f: &wusel_inno::File| {
        let again = !there.insert(f.name.to_lowercase());
        Listed { name: f.name.clone(), bytes: f.bytes, folder: again, link: false, locked: false }
    };
    setup.files().iter().map(one).collect()
}

fn broken(e: ZipError) -> Error {
    match e {
        ZipError::UnsupportedArchive(ZipError::PASSWORD_REQUIRED) => Error::Encrypted,
        ZipError::UnsupportedArchive(_) => Error::ForeignArchive(Foreign::Other),
        ZipError::Io(e) if e.kind() == std::io::ErrorKind::StorageFull => Error::DiskFull,
        e => Error::BrokenArchive(e.to_string()),
    }
}

/// Reads the number of files at the end of the archive before anything keeps
/// a list of them. Archives over 4 GB have another end, with larger numbers.
fn check_end(file: &mut File, limits: Limits) -> Result<()> {
    let size = file.metadata()?.len();
    let tail = size.min(22 + 65_535 + 20);
    file.seek(SeekFrom::Start(size - tail))?;
    let mut end = Vec::new();
    file.take(tail).read_to_end(&mut end)?;
    file.seek(SeekFrom::Start(0))?;
    let at = end.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or(Error::BrokenArchive("no end".into()))?;
    let field = end.get(at + 10..at + 12).ok_or(Error::BrokenArchive("cut off".into()))?;
    let count = u16::from_le_bytes([field[0], field[1]]);
    let mut count = u64::from(count);
    if at >= 20 && &end[at - 20..at - 16] == b"PK\x06\x07" {
        let number = |b: &[u8]| b.try_into().map_or(u64::MAX, u64::from_le_bytes);
        file.seek(SeekFrom::Start(number(&end[at - 12..at - 4])))?;
        let mut large = Vec::new();
        file.take(56).read_to_end(&mut large)?;
        file.seek(SeekFrom::Start(0))?;
        if large.len() < 56 || !large.starts_with(b"PK\x06\x06") {
            return Err(Error::BrokenArchive("no end".into()));
        }
        count = number(&large[24..32]).max(number(&large[32..40]));
    }
    if count > limits.files as u64 {
        return Err(Error::UnsafeArchive("too many files".into()));
    }
    Ok(())
}

/// Old archives do not say how their names are written.
fn name_of(raw: &[u8]) -> String {
    match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        // German letters of DOS programs lie here, those of Windows above
        Err(_) if raw.iter().any(|b| (0x80..=0xa5).contains(b)) => wusel_formats_s2::text::cp437(raw),
        Err(_) => raw.iter().map(|&b| crate::facts::windows_1252(b)).collect(),
    }
}

/// Where a file goes; `None`: it stays packed.
fn target(was: &str, pick: Pick) -> Result<Option<String>> {
    let bad = || Error::UnsafeArchive(format!("name: {}", was.chars().take(80).collect::<String>()));
    // old Windows programs write their own separator
    let path = was.replace('\\', "/");
    if path.starts_with('/') || path.contains(['\0', ':']) || path.split('/').any(|p| p == ".." || p == ".") {
        return Err(bad());
    }
    if path.split('/').count() > MAX_DEPTH {
        return Err(Error::UnsafeArchive("too many folders in folders".into()));
    }
    let kept = |name: &str, fits: fn(&str) -> bool| if name.split('/').all(fits) { Ok(Some(name.to_string())) } else { Err(bad()) };
    match pick {
        Pick::Maps if path.ends_with('/') || !has_ending(&path, &ENDINGS) => Ok(None),
        Pick::Maps => Ok(Some(safe_path(&path))),
        Pick::Pack(wanted) => Ok(wanted(&path).filter(|p| !p.ends_with('/')).map(|p| safe_path(&p))),
        Pick::Named(name) => name(&path).map_or(Ok(None), |n| kept(&n, names::is_file_name)),
        Pick::Parts(keep) => {
            for k in keep {
                let name = match path.strip_prefix(&k.from) {
                    Some("") if !k.from.ends_with('/') => k.to.clone(),
                    Some(rest) if k.from.ends_with('/') => format!("{}{rest}", k.to),
                    _ => continue,
                };
                return kept(name.trim_end_matches('/'), names::is_portable);
            }
            Ok(None)
        }
    }
}

/// The same path with names that every system can keep.
pub(crate) fn safe_path(path: &str) -> String {
    let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let file = names::safe_file(parts.pop().unwrap_or(""));
    let mut out: Vec<String> = parts.iter().map(|p| names::safe(p)).filter(|p| !p.is_empty()).collect();
    out.push(file);
    out.join("/")
}

/// One number for many files, whatever archive they came in: the hash of a
/// line `<sha256> <bytes> <name>` for each, sorted by name.
pub fn contents_of(files: &[Unpacked]) -> Contents {
    let mut sorted: Vec<&Unpacked> = files.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));
    let mut hash = Sha256::new();
    for f in &sorted {
        hash.update(format!("{} {} {}\n", f.sha256, f.bytes, f.name));
    }
    Contents { sha256: hex(&hash.finalize()), files: files.len(), bytes: files.iter().map(|f| f.bytes).sum() }
}

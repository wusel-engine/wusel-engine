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
}

impl Limits {
    pub const MAPS: Limits = Limits { files: 500, bytes: 256 << 20, file: 32 << 20 };
    /// For the data of a whole game.
    pub const DATA: Limits = Limits { files: 60_000, bytes: 3 << 30, file: 64 << 20 };
}

/// More than this for every packed byte is a trap, not a map.
const RATIO: u64 = 200;
/// Tiny archives may pack well.
const RATIO_FROM: u64 = 1 << 20;
/// Folders in folders.
const MAX_DEPTH: usize = 12;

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
    Foreign(Foreign),
    /// Perhaps a map.
    Other,
}

pub fn kind_of(path: &Path) -> std::io::Result<FileKind> {
    let mut first = Vec::new();
    File::open(path)?.take(8).read_to_end(&mut first)?;
    Ok(match &first[..] {
        [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => FileKind::Zip,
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

/// Unpacks into the empty folder `to`. `keep` empty: files that can belong to
/// a map, with safe names; else the parts it lists, with their own names. If
/// anything is wrong, the archive as a whole is refused; the caller throws the
/// folder away.
pub fn unpack(archive: &Path, to: &Path, keep: &[Keep], limits: Limits, watch: &Watch) -> Result<Vec<Unpacked>> {
    let mut file = File::open(archive)?;
    let packed = file.metadata()?.len();
    check_end(&mut file, limits)?;
    let mut zip = ZipArchive::new(BufReader::new(file)).map_err(broken)?;
    if zip.len() > limits.files {
        return Err(Error::UnsafeArchive("too many files".into()));
    }
    let most = limits.bytes.min((packed * RATIO).max(RATIO_FROM));

    // First only look: a bad name at the end must not cost the work before.
    let mut wanted: Vec<(usize, String, String)> = Vec::new();
    let mut names_taken = HashSet::new();
    let mut claimed = 0u64;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i).map_err(broken)?;
        let was = name_of(f.name_raw());
        let Some(name) = target(&was, keep)? else { continue };
        if f.encrypted() {
            return Err(Error::Encrypted);
        }
        // regular files, folders, or no information
        if f.unix_mode().is_some_and(|m| !matches!(m & 0o170000, 0 | 0o100000 | 0o040000)) {
            return Err(Error::UnsafeArchive(format!("a link: {was}")));
        }
        if f.is_dir() || was.ends_with('/') {
            continue;
        }
        claimed = claimed.saturating_add(f.size());
        if f.size() > limits.file || claimed > most {
            return Err(Error::UnsafeArchive("too large when unpacked".into()));
        }
        // the same name twice, also for systems that ignore upper and lower case
        let mut free = name.clone();
        let mut n = 2;
        while !names_taken.insert(free.to_lowercase()) {
            if !keep.is_empty() {
                return Err(Error::UnsafeArchive(format!("twice: {name}")));
            }
            let (stem, ending) = name.rsplit_once('.').unwrap_or((&name, ""));
            free = format!("{stem}-{n}.{ending}");
            n += 1;
        }
        wanted.push((i, free, was));
    }

    let mut out = Vec::with_capacity(wanted.len());
    let mut sum = 0u64;
    let mut part = vec![0; 128 << 10];
    for (i, name, was) in wanted {
        let mut f = zip.by_index(i).map_err(broken)?;
        let path = to.join(&name);
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut target = File::create_new(&path)?;
        let (mut hash, mut bytes) = (Sha256::new(), 0u64);
        loop {
            watch.check()?;
            let n = f.read(&mut part).map_err(|e| Error::BrokenArchive(e.to_string()))?;
            if n == 0 {
                break;
            }
            bytes += n as u64;
            sum += n as u64;
            // the sizes in the archive may have been a lie
            if bytes > limits.file || sum > most {
                return Err(Error::UnsafeArchive("too large when unpacked".into()));
            }
            hash.update(&part[..n]);
            target.write_all(&part[..n])?;
        }
        (watch.progress)(sum, claimed);
        out.push(Unpacked { name, was, bytes, sha256: hex(&hash.finalize()) });
    }
    Ok(out)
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
/// a list of them. Archives over 4 GB have another end; we need none of those.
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
    let large = at >= 20 && &end[at - 20..at - 16] == b"PK\x06\x07";
    if large || count as usize > limits.files {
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
fn target(was: &str, keep: &[Keep]) -> Result<Option<String>> {
    let bad = || Error::UnsafeArchive(format!("name: {}", was.chars().take(80).collect::<String>()));
    // old Windows programs write their own separator
    let path = was.replace('\\', "/");
    if path.starts_with('/') || path.contains(['\0', ':']) || path.split('/').any(|p| p == ".." || p == ".") {
        return Err(bad());
    }
    if path.split('/').count() > MAX_DEPTH {
        return Err(Error::UnsafeArchive("too many folders in folders".into()));
    }
    if keep.is_empty() {
        if path.ends_with('/') || !has_ending(&path, &ENDINGS) {
            return Ok(None);
        }
        let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        let file = names::safe_file(parts.pop().unwrap_or(""));
        let mut out: Vec<String> = parts.iter().map(|p| names::safe(p)).filter(|p| !p.is_empty()).collect();
        out.push(file);
        return Ok(Some(out.join("/")));
    }
    for k in keep {
        let name = match path.strip_prefix(&k.from) {
            Some("") if !k.from.ends_with('/') => k.to.clone(),
            Some(rest) if k.from.ends_with('/') => format!("{}{rest}", k.to),
            _ => continue,
        };
        let name = name.trim_end_matches('/');
        return if name.split('/').all(names::is_portable) { Ok(Some(name.to_string())) } else { Err(bad()) };
    }
    Ok(None)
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

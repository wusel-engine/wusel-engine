// SPDX-License-Identifier: GPL-3.0-or-later

//! The data files as one tree of paths with `/`, put together from folders
//! and zip archives: the game's data, add-ons, a map. Later mounts hide files
//! of earlier ones. Paths can not leave a mount.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::{Error, Result};

/// The largest file that is read; the largest in the data is a 13 MB map.
const MAX_FILE: u64 = 64 << 20;
/// Of an archive, together and unpacked. Zips can be made to grow endlessly.
const MAX_ENTRIES: usize = 60_000;
/// Folders in folders; links could go round in circles.
const MAX_DEPTH: usize = 8;

#[derive(Debug, Default)]
pub struct Files {
    mounts: Vec<Mount>,
}

#[derive(Debug)]
struct Mount {
    /// Empty or with `/` at the end.
    prefix: String,
    source: Source,
}

#[derive(Debug)]
enum Source {
    Folder(PathBuf),
    Zip(Zip),
    Memory(BTreeMap<String, Vec<u8>>),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
}

/// Resolves `.` and `..`. `None` if the path leaves the root or has parts
/// that mean something special on some system.
pub fn clean(path: &str) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()?),
            _ if part.contains(['\\', ':', '\0']) => return None,
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

impl Files {
    pub fn new() -> Files {
        Files::default()
    }

    /// Mounts a folder or a zip archive below `prefix` (empty for the root).
    pub fn mount(&mut self, prefix: &str, path: &Path) -> Result<()> {
        let source = match path.is_dir() {
            true => Source::Folder(path.into()),
            false => Source::Zip(Zip::open(ZipData::File(path.into()))?),
        };
        self.push(prefix, source)
    }

    /// An archive in memory, for instance a download.
    pub fn mount_zip(&mut self, prefix: &str, bytes: Vec<u8>) -> Result<()> {
        let source = Source::Zip(Zip::open(ZipData::Bytes(bytes))?);
        self.push(prefix, source)
    }

    /// Files made by the program.
    pub fn mount_memory(&mut self, prefix: &str, files: BTreeMap<String, Vec<u8>>) -> Result<()> {
        self.push(prefix, Source::Memory(files))
    }

    fn push(&mut self, prefix: &str, source: Source) -> Result<()> {
        let mut prefix =
            clean(prefix).ok_or_else(|| Error::Invalid(format!("bad path '{prefix}'")))?;
        if !prefix.is_empty() {
            prefix.push('/');
        }
        self.mounts.push(Mount { prefix, source });
        Ok(())
    }

    pub fn exists(&self, path: &str) -> bool {
        let Some(path) = clean(path) else {
            return false;
        };
        self.mounts.iter().any(|m| m.find(&path).is_some())
    }

    pub fn read(&self, path: &str) -> Result<Vec<u8>> {
        let missing = || Error::Missing(path.into());
        let clean = clean(path).ok_or_else(missing)?;
        let mount = self.mounts.iter().rev().find(|m| m.find(&clean).is_some());
        let mount = mount.ok_or_else(missing)?;
        let rest = &clean[mount.prefix.len()..];
        match &mount.source {
            Source::Folder(folder) => {
                let path = folder.join(rest);
                let io = |source| Error::Io {
                    path: path.clone(),
                    source,
                };
                let mut bytes = Vec::new();
                let file = File::open(&path).map_err(io)?;
                file.take(MAX_FILE + 1)
                    .read_to_end(&mut bytes)
                    .map_err(io)?;
                match bytes.len() as u64 > MAX_FILE {
                    true => Err(Error::Invalid(format!("{clean} is too large"))),
                    false => Ok(bytes),
                }
            }
            Source::Zip(zip) => zip.read(rest),
            Source::Memory(files) => Ok(files.get(rest).cloned().unwrap_or_default()),
        }
    }

    pub fn read_text(&self, path: &str) -> Result<String> {
        match String::from_utf8(self.read(path)?) {
            Ok(text) => Ok(text),
            Err(e) => Ok(String::from_utf8_lossy(e.as_bytes()).into_owned()),
        }
    }

    /// Files and folders in a folder, sorted by name.
    pub fn list(&self, folder: &str) -> Vec<Entry> {
        let Some(folder) = clean(folder) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let below = match folder.is_empty() {
            true => String::new(),
            false => format!("{folder}/"),
        };
        for mount in &self.mounts {
            if let Some(rest) = mount.prefix.strip_prefix(&below)
                && let Some((name, _)) = rest.split_once('/')
            {
                out.push(Entry {
                    name: name.into(),
                    folder: true,
                });
            } else if let Some(rest) = below.strip_prefix(&mount.prefix) {
                mount.source.list(rest, &mut out);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Every file below a folder by its path from there. What cannot be read
    /// is an error, and so is more than an archive may hold.
    pub fn all(&self, folder: &str) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut out = BTreeMap::new();
        let mut open = vec![(String::new(), 0)];
        let mut size = 0;
        while let Some((inside, depth)) = open.pop() {
            for entry in self.list(&format!("{folder}/{inside}")) {
                let path = format!("{inside}{}", entry.name);
                if entry.folder {
                    if depth < MAX_DEPTH {
                        open.push((format!("{path}/"), depth + 1));
                    }
                    continue;
                }
                let bytes = self.read(&format!("{folder}/{path}"))?;
                size += bytes.len() as u64;
                if size > 2 * MAX_FILE || out.len() >= MAX_ENTRIES {
                    return Err(Error::Invalid(format!("{folder} is too large")));
                }
                out.insert(path, bytes);
            }
        }
        Ok(out)
    }

    /// Files for a name in which each `?` is a digit: `idle_??.png` gives
    /// `idle_00.png`, `idle_01.png` … up to the first gap.
    pub fn numbered(&self, pattern: &str) -> Vec<String> {
        let digits = pattern.matches('?').count();
        if digits == 0 {
            let found = self.exists(pattern);
            return found.then(|| pattern.to_string()).into_iter().collect();
        }
        let mut out = Vec::new();
        for i in 0..10u32.pow(digits.min(4) as u32) {
            let number = format!("{i:0digits$}");
            let mut number = number.chars();
            let name: String = pattern
                .chars()
                .map(|c| {
                    if c == '?' {
                        number.next().unwrap_or('0')
                    } else {
                        c
                    }
                })
                .collect();
            if !self.exists(&name) {
                break;
            }
            out.push(name);
        }
        out
    }
}

impl Mount {
    /// `path` is clean.
    fn find(&self, path: &str) -> Option<()> {
        let rest = path.strip_prefix(&self.prefix)?;
        let found = match &self.source {
            Source::Folder(folder) => folder.join(rest).is_file(),
            Source::Zip(zip) => zip.entries.contains_key(rest),
            Source::Memory(files) => files.contains_key(rest),
        };
        found.then_some(())
    }
}

impl Source {
    /// `folder` is empty or ends with `/`.
    fn list(&self, folder: &str, out: &mut Vec<Entry>) {
        match self {
            Source::Folder(root) => {
                let Ok(entries) = std::fs::read_dir(root.join(folder)) else {
                    return;
                };
                for entry in entries.flatten().take(MAX_ENTRIES) {
                    if let Ok(name) = entry.file_name().into_string() {
                        out.push(Entry {
                            name,
                            folder: entry.path().is_dir(),
                        });
                    }
                }
            }
            Source::Zip(zip) => list_names(&zip.entries, folder, out),
            Source::Memory(files) => list_names(files, folder, out),
        }
    }
}

fn list_names<T>(files: &BTreeMap<String, T>, folder: &str, out: &mut Vec<Entry>) {
    let from = files.range(folder.to_string()..);
    for (path, _) in from.take_while(|(path, _)| path.starts_with(folder)) {
        let rest = &path[folder.len()..];
        let (name, inside) = match rest.split_once('/') {
            Some((name, _)) => (name, true),
            None => (rest, false),
        };
        if out.last().is_none_or(|e| e.name != name) {
            out.push(Entry {
                name: name.into(),
                folder: inside,
            });
        }
    }
}

#[derive(Debug)]
enum ZipData {
    File(PathBuf),
    Bytes(Vec<u8>),
}

#[derive(Debug)]
struct ZipEntry {
    at: u64,
    packed: u64,
    size: u64,
    crc: u32,
    deflated: bool,
}

/// A zip archive: stored and deflated files, no encryption, no zip64.
#[derive(Debug)]
struct Zip {
    data: ZipData,
    entries: BTreeMap<String, ZipEntry>,
}

fn u16_at(bytes: &[u8], at: usize) -> u64 {
    u64::from(u16::from_le_bytes([bytes[at], bytes[at + 1]]))
}

fn u32_at(bytes: &[u8], at: usize) -> u64 {
    u16_at(bytes, at) | u16_at(bytes, at + 2) << 16
}

impl Zip {
    fn open(data: ZipData) -> Result<Zip> {
        let bad = |what: &str| Error::Invalid(format!("damaged zip archive: {what}"));
        let mut zip = Zip {
            data,
            entries: BTreeMap::new(),
        };
        let len = zip.len()?;
        // The end record is 22 bytes long and followed by a comment.
        let tail_len = len.min(22 + 65_535);
        let tail = zip.bytes(len - tail_len, tail_len)?;
        let end = (0..tail.len().saturating_sub(21))
            .rev()
            .find(|&i| tail[i..].starts_with(b"PK\x05\x06"));
        let end = &tail[end.ok_or_else(|| bad("no end record"))?..];
        let (count, size, at) = (u16_at(end, 10), u32_at(end, 12), u32_at(end, 16));
        if size > 32 << 20 || count as usize > MAX_ENTRIES {
            return Err(bad("too many files"));
        }
        let directory = zip.bytes(at, size)?;
        let mut rest = &directory[..];
        for _ in 0..count {
            if rest.len() < 46 || !rest.starts_with(b"PK\x01\x02") {
                return Err(bad("directory"));
            }
            let name_len = u16_at(rest, 28) as usize;
            let next = 46 + name_len + u16_at(rest, 30) as usize + u16_at(rest, 32) as usize;
            let name = rest.get(46..46 + name_len).ok_or_else(|| bad("name"))?;
            let name = String::from_utf8_lossy(name);
            let encrypted = u16_at(rest, 8) & 1 != 0;
            let deflated = match u16_at(rest, 10) {
                0 => Some(false),
                8 => Some(true),
                _ => None,
            };
            let entry = ZipEntry {
                at: u32_at(rest, 42),
                packed: u32_at(rest, 20),
                size: u32_at(rest, 24),
                crc: u32_at(rest, 16) as u32,
                deflated: deflated.unwrap_or_default(),
            };
            // Folders are entries, too; names that leave the archive are left out.
            if !name.ends_with('/')
                && !encrypted
                && deflated.is_some()
                && let Some(name) = clean(&name)
            {
                zip.entries.insert(name, entry);
            }
            rest = rest.get(next..).ok_or_else(|| bad("directory"))?;
        }
        zip.strip_folder();
        Ok(zip)
    }

    /// Archives often hold one folder with everything in it.
    fn strip_folder(&mut self) {
        let Some((first, _)) = self.entries.first_key_value() else {
            return;
        };
        let Some((folder, _)) = first.split_once('/') else {
            return;
        };
        let folder = format!("{folder}/");
        if self.entries.keys().all(|k| k.starts_with(&folder)) {
            let entries = std::mem::take(&mut self.entries).into_iter();
            self.entries = entries
                .map(|(k, v)| (k[folder.len()..].to_string(), v))
                .collect();
        }
    }

    fn len(&self) -> Result<u64> {
        match &self.data {
            ZipData::Bytes(bytes) => Ok(bytes.len() as u64),
            ZipData::File(path) => match std::fs::metadata(path) {
                Ok(meta) => Ok(meta.len()),
                Err(source) => Err(Error::Io {
                    path: path.clone(),
                    source,
                }),
            },
        }
    }

    fn bytes(&self, at: u64, len: u64) -> Result<Vec<u8>> {
        let short = || Error::Invalid("damaged zip archive: too short".into());
        if at
            .checked_add(len)
            .is_none_or(|end| end > self.len().unwrap_or(0))
        {
            return Err(short());
        }
        match &self.data {
            ZipData::Bytes(bytes) => Ok(bytes[at as usize..(at + len) as usize].to_vec()),
            ZipData::File(path) => {
                let io = |source| Error::Io {
                    path: path.clone(),
                    source,
                };
                let mut file = File::open(path).map_err(io)?;
                file.seek(SeekFrom::Start(at)).map_err(io)?;
                let mut bytes = Vec::new();
                file.take(len).read_to_end(&mut bytes).map_err(io)?;
                match bytes.len() as u64 == len {
                    true => Ok(bytes),
                    false => Err(short()),
                }
            }
        }
    }

    fn read(&self, name: &str) -> Result<Vec<u8>> {
        let bad = || Error::Invalid(format!("damaged zip archive: {name}"));
        let entry = self
            .entries
            .get(name)
            .ok_or_else(|| Error::Missing(name.into()))?;
        if entry.size > MAX_FILE || entry.packed > MAX_FILE {
            return Err(Error::Invalid(format!("{name} is too large")));
        }
        let head = self.bytes(entry.at, 30)?;
        if !head.starts_with(b"PK\x03\x04") {
            return Err(bad());
        }
        let at = entry.at + 30 + u16_at(&head, 26) + u16_at(&head, 28);
        let packed = self.bytes(at, entry.packed)?;
        let bytes = if entry.deflated {
            let mut bytes = Vec::new();
            let inflate = flate2::read::DeflateDecoder::new(&packed[..]);
            let read = inflate.take(entry.size + 1).read_to_end(&mut bytes);
            read.map_err(|_| bad())?;
            bytes
        } else {
            packed
        };
        let mut crc = flate2::Crc::new();
        crc.update(&bytes);
        match bytes.len() as u64 == entry.size && crc.sum() == entry.crc {
            true => Ok(bytes),
            false => Err(bad()),
        }
    }
}

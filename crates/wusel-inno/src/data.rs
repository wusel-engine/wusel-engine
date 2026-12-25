// SPDX-License-Identifier: GPL-3.0-or-later

//! What is in the files. They lie in chunks, many files packed together as one; a chunk may go on
//! in the next file beside the setup (`setup-1.bin`, `setup-2.bin`, …).

use crate::{Error, Result, broken};
use flate2::read::ZlibDecoder;
use lzma_rust2::{Lzma2Reader, LzmaReader};
use sha1::{Digest, Sha1};
use sha2::Sha256;
use std::fs::File as OnDisk;
use std::io::{self, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// How much memory one of the packers may want, in KB.
const MEMORY: u32 = 512 << 10;
/// The jumps in programs are changed for packing, in blocks of this size.
const BLOCK: usize = 0x10000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Packed {
    Not,
    Zlib,
    Lzma,
    Lzma2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Sum {
    Sha1([u8; 20]),
    Sha256([u8; 32]),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Chunk {
    /// Which of the files beside it, from 0; one that is inside knows only 0.
    pub slice: u32,
    pub last_slice: u32,
    pub at: u32,
    /// Packed.
    pub size: u64,
    pub packed: Packed,
    pub locked: bool,
}

/// A file, or a part of one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub chunk: Chunk,
    /// Where it begins in the chunk, unpacked, and how long it is.
    pub at: u64,
    pub bytes: u64,
    pub sum: Sum,
    /// A program: the jumps in it have to be turned back.
    pub jumps: bool,
    /// It is packed once more by itself; this long without.
    pub deflated: Option<u64>,
}

/// Where the data of the setup lies.
#[derive(Debug, Clone)]
pub(crate) struct Place {
    pub setup: PathBuf,
    /// In the program itself, from there on. `None`: in files beside it.
    pub inside: Option<u64>,
    /// What those may be called, without `-1.bin`.
    pub names: Vec<String>,
    /// How many of them have the same number: `-1a.bin`, `-1b.bin`.
    pub each: u32,
}

impl Place {
    fn ending(&self, slice: u32) -> String {
        match self.each {
            1 => format!("-{}.bin", slice + 1),
            n => format!("-{}{}.bin", slice / n + 1, char::from(b'a' + (slice % n).min(25) as u8)),
        }
    }

    fn slice(&self, slice: u32) -> Option<PathBuf> {
        let folder = self.setup.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let wanted: Vec<String> = self.names.iter().map(|n| format!("{n}{}", self.ending(slice))).collect();
        let there = wanted.iter().map(|n| folder.join(n)).find(|p| p.is_file());
        // (another system may have changed small letters)
        there.or_else(|| {
            let mut all = std::fs::read_dir(folder).ok()?.flatten();
            all.find(|e| wanted.iter().any(|w| e.file_name().to_string_lossy().eq_ignore_ascii_case(w))).map(|e| e.path())
        })
    }

    pub fn missing(&self, slice: u32) -> Option<PathBuf> {
        (self.inside.is_none() && self.slice(slice).is_none())
            .then(|| self.setup.with_file_name(format!("{}{}", self.names.first().map_or("setup", String::as_str), self.ending(slice))))
    }
}

/// The packed bytes, one file after the other.
struct Slices {
    place: Place,
    file: OnDisk,
    slice: u32,
    left: u64,
}

impl Slices {
    fn open(place: Place, slice: u32, at: u32) -> Result<Slices> {
        let Some(inside) = place.inside else {
            let Some(path) = place.slice(slice) else {
                let name = place.missing(slice).and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
                return Err(Error::Missing(name.unwrap_or_default()));
            };
            let mut file = OnDisk::open(path)?;
            let mut head = [0; 12];
            file.read_exact(&mut head)?;
            let size = u64::from(crate::pe::u32_at(&head, 8));
            if ![*b"idska16\x1a", *b"idska32\x1a"].contains(head[..8].as_array().unwrap()) || size > file.metadata()?.len() {
                return broken("a file beside the setup");
            }
            // (counted from its beginning)
            let at = u64::from(at).max(12);
            file.seek(SeekFrom::Start(at))?;
            return Ok(Slices { place, file, slice, left: size.saturating_sub(at) });
        };
        if slice != 0 {
            return broken("a part in a file that cannot be");
        }
        let mut file = OnDisk::open(&place.setup)?;
        let (length, at) = (file.metadata()?.len(), inside + u64::from(at));
        file.seek(SeekFrom::Start(at))?;
        Ok(Slices { place, file, slice, left: length.saturating_sub(at) })
    }
}

impl Read for Slices {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.left == 0 && self.place.inside.is_none() && !to.is_empty() {
            *self = Slices::open(self.place.clone(), self.slice + 1, 0).map_err(as_io)?;
        }
        let most = to.len().min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let n = self.file.read(&mut to[..most])?;
        self.left -= n as u64;
        Ok(n)
    }
}

fn as_io(e: Error) -> io::Error {
    match e {
        Error::Io(e) => e,
        e => io::Error::new(io::ErrorKind::InvalidData, e),
    }
}

/// A chunk that is being unpacked.
struct Open {
    chunk: Chunk,
    from: Box<dyn Read + Send>,
    at: u64,
}

impl Open {
    fn new(place: &Place, chunk: Chunk) -> Result<Open> {
        if chunk.locked {
            return Err(Error::Locked);
        }
        let mut raw = Slices::open(place.clone(), chunk.slice, chunk.at)?;
        let mut mark = [0; 4];
        raw.read_exact(&mut mark)?;
        if mark != *b"zlb\x1a" {
            return broken("the beginning of a chunk");
        }
        let mut raw = BufReader::with_capacity(64 << 10, raw.take(chunk.size));
        let from: Box<dyn Read + Send> = match chunk.packed {
            Packed::Not => Box::new(raw),
            Packed::Zlib => Box::new(ZlibDecoder::new(raw)),
            Packed::Lzma => {
                let mut head = [0; 5];
                raw.read_exact(&mut head)?;
                let dictionary = crate::pe::u32_at(&head, 1);
                if dictionary >> 10 > MEMORY {
                    return broken("wants too much memory");
                }
                // (how long it is stands nowhere: nobody reads past the last file)
                Box::new(LzmaReader::new_with_props(raw, u64::MAX, head[0], dictionary, None)?)
            }
            Packed::Lzma2 => {
                let mut head = [0; 1];
                raw.read_exact(&mut head)?;
                let dictionary = match head[0] {
                    n @ 0..=36 => (2 | u32::from(n) & 1) << (n / 2 + 11),
                    _ => return broken("wants too much memory"),
                };
                Box::new(Lzma2Reader::new_mem_limit(raw, dictionary, MEMORY + (1 << 10), None)?)
            }
        };
        Ok(Open { chunk, from, at: 0 })
    }
}

/// Unpacks one file after the other.
pub struct Unpack {
    place: Place,
    open: Option<Open>,
}

impl Unpack {
    pub(crate) fn new(place: Place) -> Unpack {
        Unpack { place, open: None }
    }

    /// What is in this file. Reading to its end says whether it is whole.
    pub fn file<'a>(&'a mut self, file: &'a crate::File) -> Content<'a> {
        Content { unpack: self, parts: file.parts.iter(), now: None, failed: false }
    }

    /// The chunk of this part, at the place where the part begins.
    fn at(&mut self, part: &Part) -> Result<Open> {
        let kept = self.open.take().filter(|o| o.chunk == part.chunk && o.at <= part.at);
        let mut open = match kept {
            Some(o) => o,
            None => Open::new(&self.place, part.chunk)?,
        };
        let between = part.at - open.at;
        if io::copy(&mut (&mut open.from).take(between), &mut io::sink())? != between {
            return broken("a chunk that ends too soon");
        }
        open.at = part.at;
        Ok(open)
    }
}

enum Hash {
    Sha1(Sha1),
    Sha256(Sha256),
}

/// One part as it lies in the chunk, with the jumps turned back, and compared with its checksum.
struct Raw {
    open: Open,
    left: u64,
    block: Vec<u8>,
    given: usize,
    done: u32,
    jumps: bool,
    hash: Hash,
    sum: Sum,
}

impl Raw {
    fn new(open: Open, part: &Part) -> Raw {
        let hash = match part.sum {
            Sum::Sha1(_) => Hash::Sha1(Sha1::new()),
            Sum::Sha256(_) => Hash::Sha256(Sha256::new()),
        };
        Raw { open, left: part.bytes, block: Vec::new(), given: 0, done: 0, jumps: part.jumps, hash, sum: part.sum }
    }

    /// Is it what the setup says it is?
    fn is_whole(self) -> (Open, bool) {
        let same = match (self.hash, self.sum) {
            (Hash::Sha1(h), Sum::Sha1(s)) => h.finalize()[..] == s,
            (Hash::Sha256(h), Sum::Sha256(s)) => h.finalize()[..] == s,
            _ => false,
        };
        (self.open, same)
    }
}

impl Read for Raw {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if self.given == self.block.len() && self.left > 0 && !to.is_empty() {
            let n = self.left.min(BLOCK as u64) as usize;
            self.block.resize(n, 0);
            self.given = n;
            self.open.from.read_exact(&mut self.block)?;
            self.given = 0;
            self.open.at += n as u64;
            self.left -= n as u64;
            if self.jumps {
                turn_back(&mut self.block, self.done);
            }
            self.done = self.done.wrapping_add(n as u32);
            match &mut self.hash {
                Hash::Sha1(h) => h.update(&self.block),
                Hash::Sha256(h) => h.update(&self.block),
            }
        }
        let n = to.len().min(self.block.len() - self.given);
        to[..n].copy_from_slice(&self.block[self.given..][..n]);
        self.given += n;
        Ok(n)
    }
}

/// Programs pack better when jumps to the same place look the same, so the setup had written
/// where they lead instead of how far it is. `at`: where the block begins in the file.
fn turn_back(block: &mut [u8], at: u32) {
    let mut i = 0;
    while i + 5 <= block.len() {
        if !matches!(block[i], 0xe8 | 0xe9) {
            i += 1;
            continue;
        }
        let next = at.wrapping_add(i as u32 + 5) & 0xff_ffff;
        let to = &mut block[i + 1..i + 5];
        if matches!(to[3], 0 | 0xff) {
            let far = u32::from_le_bytes([to[0], to[1], to[2], 0]).wrapping_sub(next);
            to[..3].copy_from_slice(&far.to_le_bytes()[..3]);
            if far & 0x80_0000 != 0 {
                to[3] = !to[3];
            }
        }
        i += 5;
    }
}

enum Now {
    Plain(Raw),
    Deflated(Box<ZlibDecoder<Raw>>, u64),
}

/// The bytes of one file.
pub struct Content<'a> {
    unpack: &'a mut Unpack,
    parts: std::slice::Iter<'a, Part>,
    now: Option<Now>,
    failed: bool,
}

impl Content<'_> {
    fn part(&mut self, to: &mut [u8]) -> io::Result<usize> {
        loop {
            let n = match &mut self.now {
                None => {
                    let Some(part) = self.parts.next() else { return Ok(0) };
                    let raw = Raw::new(self.unpack.at(part).map_err(as_io)?, part);
                    self.now = Some(match part.deflated {
                        Some(bytes) => Now::Deflated(Box::new(ZlibDecoder::new(raw)), bytes),
                        None => Now::Plain(raw),
                    });
                    continue;
                }
                Some(Now::Plain(raw)) => raw.read(to)?,
                Some(Now::Deflated(z, left)) => {
                    let n = z.read(to)?;
                    let less = left.checked_sub(n as u64);
                    *left = less.ok_or_else(|| as_io(Error::Broken("a part that is too long".into())))?;
                    n
                }
            };
            if n > 0 {
                return Ok(n);
            }
            let raw = match self.now.take() {
                Some(Now::Plain(raw)) => raw,
                Some(Now::Deflated(_, 1..)) => return Err(as_io(Error::Broken("a part that is too short".into()))),
                Some(Now::Deflated(z, 0)) => {
                    let mut raw = z.into_inner();
                    io::copy(&mut raw, &mut io::sink())?;
                    raw
                }
                None => continue,
            };
            let (open, whole) = raw.is_whole();
            if !whole {
                return Err(as_io(Error::Broken("a file is not what it should be".into())));
            }
            self.unpack.open = Some(open);
        }
    }
}

impl Read for Content<'_> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if to.is_empty() {
            return Ok(0);
        }
        if self.failed {
            return Err(as_io(Error::Broken("read on after a mistake".into())));
        }
        self.part(to).inspect_err(|_| self.failed = true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jumps_are_turned_back() {
        // a jump at 0x10 to 0x40: how far it is is 0x2b, where it leads 0x40
        let mut b = vec![0x90; 0x20];
        b[0x10..0x15].copy_from_slice(&[0xe8, 0x40, 0, 0, 0]);
        turn_back(&mut b, 0);
        assert_eq!(b[0x10..0x15], [0xe8, 0x2b, 0, 0, 0]);
        // back, over the beginning of the block; and what only looks like one stays
        let mut b = vec![0xe9, 0x10, 0, 1, 0, 0xe8, 1, 2, 3, 4, 0xe8, 0, 0];
        turn_back(&mut b, 0x10000);
        assert_eq!(b, [0xe9, 0x0b, 0, 0, 0, 0xe8, 1, 2, 3, 4, 0xe8, 0, 0]);
        let mut b = vec![0xe8, 0, 0, 0, 0];
        turn_back(&mut b, 0x100);
        assert_eq!(b, [0xe8, 0xfb, 0xfe, 0xff, 0xff]);
    }
}

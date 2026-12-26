// SPDX-License-Identifier: GPL-3.0-or-later

//! The lists at the beginning of a setup: what it installs, which files, and where they lie.
//! Everything that is not about files is only passed by.

use crate::data::{Chunk, Packed, Part, Sum};
use crate::pe::{crc, u32_at};
use crate::{Error, Result, broken};
use lzma_rust2::LzmaReader;
use std::io::{Cursor, Read};

/// More than this is no list of files.
const MOST_PACKED: u32 = 64 << 20;
const MOST: u64 = 512 << 20;
const MOST_ENTRIES: u32 = 1 << 20;

/// The version of the format: `[5, 6, 2, 0]`. The last number tells apart what has the same name.
type Version = [u32; 4];

/// The variants of a version that call themselves the same.
fn variants(v: Version) -> Vec<Version> {
    match v {
        [5, 3, 10, 0] | [5, 4, 2, 0] | [5, 5, 0, 0] => vec![v, [v[0], v[1], v[2], 1]],
        [5, 5, 7 | 8, 0] => vec![[5, 5, 7, 0], [5, 5, 7, 1], [5, 6, 0, 0]],
        _ => vec![v],
    }
}

/// `Inno Setup Setup Data (5.6.2) (u)`: the version, and whether its texts are Unicode.
fn version(id: &[u8; 64]) -> Result<(Version, bool)> {
    let end = id.iter().position(|b| *b == 0).unwrap_or(id.len());
    let text = String::from_utf8_lossy(&id[..end]).into_owned();
    let Some(rest) = text.strip_prefix("Inno Setup Setup Data (") else { return Err(Error::Version(text)) };
    let Some((numbers, rest)) = rest.split_once(')') else { return Err(Error::Version(text)) };
    let mut v = [0; 4];
    let all: Vec<_> = numbers.split('.').map(str::parse::<u32>).collect();
    if !(3..=4).contains(&all.len()) {
        return Err(Error::Version(text));
    }
    for (to, n) in v.iter_mut().zip(all) {
        let Ok(n) = n else { return Err(Error::Version(text)) };
        *to = n;
    }
    if !([5, 3, 9, 0]..=[6, 4, 0, 1]).contains(&v) {
        return Err(Error::Version(numbers.into()));
    }
    Ok((v, v >= [6, 3, 0, 0] || rest.to_ascii_lowercase().contains("(u)")))
}

/// One file as the setup lists it.
pub(crate) struct Entry {
    /// `{app}\DATA\some.dat`.
    pub name: String,
    pub languages: String,
    /// Calls of functions of the setup.
    pub check: String,
    pub before: String,
    pub after: String,
    /// Which of the places; `u32::MAX`: none.
    pub location: u32,
    /// Only for the setup itself.
    pub not_copied: bool,
}

pub(crate) struct Data {
    pub part: Part,
}

pub(crate) struct Head {
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// What the files beside it are called.
    pub base: String,
    pub slices_per_disk: u32,
    pub made_with: String,
    pub files: Vec<Entry>,
    pub data: Vec<Data>,
}

/// A list: packed as a whole, with a checksum every 4096 bytes.
fn block(from: &mut impl Read) -> Result<Vec<u8>> {
    let mut head = [0; 9];
    from.read_exact(&mut head)?;
    if crc(&head[4..]) != u32_at(&head, 0) {
        return broken("the head of a list");
    }
    let (stored, packed) = (u32_at(&head, 4), head[8] != 0);
    if stored > MOST_PACKED {
        return broken("a list that is too long");
    }
    let mut raw = vec![0; stored as usize];
    from.read_exact(&mut raw)?;
    let mut all = Vec::with_capacity(raw.len());
    for part in raw.chunks(4096 + 4) {
        if part.len() < 5 || crc(&part[4..]) != u32_at(part, 0) {
            return broken("a list");
        }
        all.extend_from_slice(&part[4..]);
    }
    all.insert(0, packed as u8);
    Ok(all)
}

/// Reads one field after the other.
struct Fields {
    from: Box<dyn Read>,
    read: u64,
    unicode: bool,
}

impl Fields {
    fn new(block: Vec<u8>, unicode: bool) -> Result<Fields> {
        let packed = block.first() == Some(&1);
        let from: Box<dyn Read> = if packed {
            if block.len() < 6 {
                return broken("a list that is too short");
            }
            let (props, dictionary) = (block[1], u32_at(&block, 2));
            // (never more than the list can have)
            let dictionary = dictionary.min(MOST as u32);
            let mut packed = Cursor::new(block);
            packed.set_position(6);
            Box::new(LzmaReader::new_with_props(packed, u64::MAX, props, dictionary, None)?)
        } else {
            let mut plain = Cursor::new(block);
            plain.set_position(1);
            Box::new(plain)
        };
        Ok(Fields { from, read: 0, unicode })
    }

    fn fill(&mut self, b: &mut [u8]) -> Result<()> {
        self.read += b.len() as u64;
        if self.read > MOST {
            return broken("a list that is too long");
        }
        self.from.read_exact(b).or_else(|_| broken("a list that ends too soon"))
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let mut b = [0; N];
        self.fill(&mut b)?;
        Ok(b)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn u32(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn u64(&mut self) -> Result<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn skip(&mut self, mut n: u64) -> Result<()> {
        let mut b = [0; 4096];
        while n > 0 {
            let now = n.min(b.len() as u64) as usize;
            self.fill(&mut b[..now])?;
            n -= now as u64;
        }
        Ok(())
    }

    fn pass(&mut self, texts: usize) -> Result<()> {
        for _ in 0..texts {
            let n = self.u32()?;
            self.skip(n.into())?;
        }
        Ok(())
    }

    fn text(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        if n > 1 << 20 {
            return broken("a text that is too long");
        }
        let mut b = vec![0; n];
        self.fill(&mut b)?;
        if self.unicode {
            let all: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
            return Ok(String::from_utf16_lossy(&all));
        }
        // (names of files have no other letters in practice)
        Ok(b.iter().map(|c| char::from(*c)).collect())
    }

    /// Yes or no, one after the other: as many bytes as they need, but never three.
    fn flags(&mut self, n: usize) -> Result<u64> {
        let bytes = match n.div_ceil(8) {
            3 => 4,
            n => n,
        };
        let mut all = [0; 8];
        self.fill(&mut all[..bytes])?;
        Ok(u64::from_le_bytes(all))
    }

    /// The kinds of Windows something is for.
    fn windows(&mut self) -> Result<()> {
        self.skip(20)
    }
}

pub(crate) fn read(from: &mut impl Read, id: &[u8; 64]) -> Result<Head> {
    let (named, unicode) = version(id)?;
    let (first, second) = (block(from)?, block(from)?);
    let mut why = None;
    for v in variants(named) {
        match lists(v, unicode, first.clone(), second.clone()) {
            Ok(h) => return Ok(h),
            Err(e) => _ = why.get_or_insert(e),
        }
    }
    Err(why.unwrap_or(Error::NotInno))
}

fn lists(v: Version, unicode: bool, first: Vec<u8>, second: Vec<u8>) -> Result<Head> {
    let mut f = Fields::new(first, unicode)?;
    let since = |a, b, c| v >= [a, b, c, 0];

    // ---- what it installs ----
    let name = f.text()?;
    f.pass(3)?;
    let publisher = f.text()?;
    f.pass(4)?;
    let version = f.text()?;
    f.pass(2)?;
    let base = f.text()?;
    f.pass(11 + 1)?;
    let more = [since(5, 3, 10), since(5, 5, 0), since(5, 5, 6), since(5, 6, 1), since(5, 6, 1), since(6, 3, 0), since(6, 3, 0)];
    f.pass(more.into_iter().filter(|m| *m).count())?;
    // three texts to read, a signature, the program of the setup
    f.pass(3 + !since(5, 3, 10) as usize + 1)?;
    if !unicode {
        f.skip(32)?;
    }
    let mut count = [0; 16];
    for c in &mut count {
        *c = f.u32()?;
        if *c > MOST_ENTRIES {
            return broken("too many entries");
        }
    }
    let [languages, messages, permissions, types, components, tasks, folders, files, data, ..] = count;
    f.windows()?;
    let newest = v >= [6, 4, 0, 1];
    f.skip(if newest { 0 } else { 8 })?;
    f.skip(if since(5, 5, 7) { 0 } else { 4 })?;
    f.skip(if since(6, 0, 0) { 9 } else { 0 })?;
    f.skip(if since(5, 5, 7) { 1 } else { 0 })?;
    // the password, and what is mixed into it
    f.skip(if since(6, 4, 0) { 4 + 44 } else { 20 + 8 })?;
    f.skip(8)?;
    let slices_per_disk = f.u32()?;
    f.skip(3 + since(5, 7, 0) as u64 + 2)?;
    let packed = match f.u8()? {
        0 => Packed::Not,
        1 => Packed::Zlib,
        3 => Packed::Lzma,
        4 => Packed::Lzma2,
        2 => return Err(Error::Version("bzip2".into())),
        _ => return broken("how it is packed"),
    };
    f.skip(if since(6, 3, 0) { 0 } else { 2 })?;
    f.skip(if since(5, 3, 10) { 0 } else { 8 })?;
    f.skip(2)?;
    f.skip(if since(5, 5, 0) { 8 } else { 4 })?;
    f.skip(if v[3] == 1 && v < [5, 5, 7, 0] { 1 } else { 0 })?;
    let more = [
        (!since(5, 3, 10), 1),
        (!newest, 5),
        (!since(5, 6, 1), 2),
        (!unicode, 1),
        (since(5, 5, 0), 3),
        (since(5, 5, 7), 1),
        (since(6, 0, 0), 3),
        (since(6, 3, 0), 1),
    ];
    f.flags(36 + more.iter().filter(|m| m.0).map(|m| m.1).sum::<usize>())?;

    // ---- the lists before that of the files ----
    let odd = v == [5, 5, 7, 1];
    for _ in 0..languages {
        f.pass(10 + odd as usize)?;
        f.skip(4 + if unicode { 0 } else { 4 } + 16 + if odd { 4 } else { 0 } + 1)?;
    }
    for _ in 0..messages {
        f.pass(2)?;
        f.skip(4)?;
    }
    f.pass(permissions as usize)?;
    for _ in 0..types {
        f.pass(4)?;
        f.windows()?;
        f.skip(1 + 1 + 8)?;
    }
    for _ in 0..components {
        f.pass(5)?;
        f.skip(8 + 4 + 1)?;
        f.windows()?;
        f.skip(1 + 8)?;
    }
    for _ in 0..tasks {
        f.pass(6)?;
        f.skip(4 + 1)?;
        f.windows()?;
        f.skip(1)?;
    }
    for _ in 0..folders {
        f.pass(1 + 6)?;
        f.skip(4)?;
        f.windows()?;
        f.skip(2 + 1)?;
    }

    // ---- the files ----
    let mut entries = Vec::new();
    for _ in 0..files {
        f.pass(1)?;
        let name = f.text()?;
        // font, assembly; components, tasks
        f.pass(2 + 2)?;
        let (languages, check, after, before) = (f.text()?, f.text()?, f.text()?, f.text()?);
        f.windows()?;
        let location = f.u32()?;
        f.skip(4 + 8 + 2)?;
        let flags = f.flags(32)?;
        if f.u8()? > 2 || (location != u32::MAX && location >= data) {
            return broken("the list of the files");
        }
        entries.push(Entry { name, languages, check, before, after, location, not_copied: flags >> 19 & 1 != 0 });
    }

    // ---- where they lie: the second list ----
    let mut f = Fields::new(second, unicode)?;
    let mut places = Vec::new();
    for _ in 0..data {
        let (slice, last_slice, at) = (f.u32()?, f.u32()?, f.u32()?);
        let (inside, bytes, size) = (f.u64()?, f.u64()?, f.u64()?);
        let sum = if since(6, 4, 0) { Sum::Sha256(f.array()?) } else { Sum::Sha1(f.array()?) };
        f.skip(8 + 8)?;
        let signed = since(5, 5, 7) && !since(6, 3, 0);
        let flags = f.flags(9 + if signed { 2 } else { 0 })?;
        f.skip(if since(6, 3, 0) { 1 } else { 0 })?;
        let flag = |n: u32| flags >> n & 1 != 0;
        if last_slice < slice || last_slice > 10_000 {
            return broken("the list of the places");
        }
        let chunk = Chunk { slice, last_slice, at, size, packed: if flag(7) { packed } else { Packed::Not }, locked: flag(6) };
        places.push(Data { part: Part { chunk, at: inside, bytes, sum, jumps: flag(4), deflated: None } });
    }
    if f.from.read(&mut [0]).is_ok_and(|n| n > 0) {
        return broken("more places than files");
    }
    let made_with = format!("{}.{}.{}", v[0], v[1], v[2]);
    Ok(Head { name, publisher, version, base, slices_per_disk, made_with, files: entries, data: places })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        let of = |text: &str| {
            let mut id = [0; 64];
            id[..text.len()].copy_from_slice(text.as_bytes());
            version(&id).ok()
        };
        assert_eq!(of("Inno Setup Setup Data (5.6.2) (u)"), Some(([5, 6, 2, 0], true)));
        assert_eq!(of("Inno Setup Setup Data (5.5.0) (U)"), Some(([5, 5, 0, 0], true)));
        assert_eq!(of("Inno Setup Setup Data (5.4.2)"), Some(([5, 4, 2, 0], false)));
        assert_eq!(of("Inno Setup Setup Data (6.4.0.1)"), Some(([6, 4, 0, 1], true)));
        for no in ["Inno Setup Setup Data (5.2.3)", "Inno Setup Setup Data (6.5.0)", "Inno Setup Setup Data (x)", "Something else", ""] {
            assert_eq!(of(no), None, "{no}");
        }
    }
}

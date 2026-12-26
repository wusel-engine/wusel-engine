// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the parts of the setup lie in the program: a table among its resources.

use crate::{Error, Result};
use std::io::{Read, Seek, SeekFrom};

/// Number and kind of that resource.
const NUMBER: u32 = 11111;
const RAW: u32 = 10;
/// How the table begins, since 2006.
const TABLE: [u8; 12] = *b"rDlPtS\xcd\xe6\xd7\x7b\x0b\x2a";

pub(crate) struct Table {
    /// Where the lists begin.
    pub head: u32,
    /// Where the files begin; 0: in other files beside it.
    pub data: u32,
}

fn part<const N: usize>(f: &mut (impl Read + Seek), at: u64) -> Option<[u8; N]> {
    let mut b = [0; N];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(b)
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u16_at(b: &[u8], at: usize) -> u32 {
    u16::from_le_bytes([b[at], b[at + 1]]).into()
}

/// The place in the file of the resource with that number.
fn resource(f: &mut (impl Read + Seek)) -> Option<u64> {
    let dos: [u8; 64] = part(f, 0)?;
    if &dos[..2] != b"MZ" {
        return None;
    }
    let pe = u64::from(u32_at(&dos, 60));
    let head: [u8; 24] = part(f, pe)?;
    if &head[..4] != b"PE\0\0" {
        return None;
    }
    let (sections, optional) = (u16_at(&head, 6), u16_at(&head, 20));
    // the third of the tables: behind the fields that are longer in programs with 64 bits
    let magic: [u8; 2] = part(f, pe + 24)?;
    let tables = pe + 24 + if u16_at(&magic, 0) == 0x20b { 112 } else { 96 };
    let there: [u8; 8] = part(f, tables + 2 * 8)?;
    let root = u32_at(&there, 0);
    let mut all = Vec::new();
    for n in 0..u64::from(sections.min(96)) {
        let s: [u8; 40] = part(f, pe + 24 + u64::from(optional) + n * 40)?;
        all.push((u32_at(&s, 12), u32_at(&s, 8).max(u32_at(&s, 16)), u32_at(&s, 20)));
    }
    let place = |address: u32| all.iter().find(|s| address >= s.0 && address - s.0 < s.1).map(|s| u64::from(address - s.0) + u64::from(s.2));
    let base = place(root)?;
    // three levels: kind, number, language (any)
    let mut at = 0;
    for wanted in [Some(RAW), Some(NUMBER), None] {
        let head: [u8; 16] = part(f, base + at)?;
        let entries = u16_at(&head, 12) + u16_at(&head, 14);
        let mut found = None;
        for n in 0..u64::from(entries.min(4096)) {
            let e: [u8; 8] = part(f, base + at + 16 + n * 8)?;
            if wanted.is_none_or(|w| u32_at(&e, 0) == w) {
                found = Some(u32_at(&e, 4));
                break;
            }
        }
        let next = found?;
        if (next & 0x8000_0000 != 0) != wanted.is_some() {
            return None;
        }
        at = u64::from(next & 0x7fff_ffff);
    }
    let leaf: [u8; 16] = part(f, base + at)?;
    place(u32_at(&leaf, 0))
}

pub(crate) fn table(f: &mut (impl Read + Seek)) -> Result<Table> {
    let at = resource(f).ok_or(Error::NotInno)?;
    let t: [u8; 44] = part(f, at).ok_or(Error::NotInno)?;
    if t[..12] != TABLE {
        return Err(Error::NotInno);
    }
    // (the next revision has longer fields)
    let revision = u32_at(&t, 12);
    if revision != 1 {
        return Err(Error::Version(format!("table {revision}")));
    }
    if crc(&t[..40]) != u32_at(&t, 40) {
        return crate::broken("the table of the setup");
    }
    Ok(Table { head: u32_at(&t, 32), data: u32_at(&t, 36) })
}

pub(crate) fn crc(b: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(b);
    c.sum()
}

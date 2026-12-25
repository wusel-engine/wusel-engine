// SPDX-License-Identifier: GPL-3.0-or-later

//! Makes setups: programs that cannot run, with everything in them that is read.

use flate2::{Compression, Crc, write::ZlibEncoder};
use lzma_rust2::{Lzma2Options, Lzma2Writer, LzmaOptions, LzmaWriter};
use sha1::{Digest, Sha1};
use std::io::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pack {
    Not = 0,
    Zlib = 1,
    Lzma = 3,
    Lzma2 = 4,
}

/// A file in the list and what lies at its place.
#[derive(Clone, Default)]
pub struct Entry {
    pub name: String,
    pub check: String,
    pub before: String,
    pub after: String,
    pub bytes: Vec<u8>,
    /// As it lies there if that is not the same: with changed jumps.
    pub lies: Option<Vec<u8>>,
    pub not_copied: bool,
    /// Begins a chunk of its own.
    pub apart: bool,
    pub wrong_sum: bool,
    pub locked: bool,
}

impl Entry {
    pub fn new(name: &str, bytes: &[u8]) -> Entry {
        Entry { name: name.into(), bytes: bytes.into(), ..Entry::default() }
    }
}

pub struct Maker {
    pub version: [u32; 3],
    pub unicode: bool,
    pub pack: Pack,
    /// The data lies in files beside it, each at most this long.
    pub slices: Option<usize>,
}

fn crc(b: &[u8]) -> [u8; 4] {
    let mut c = Crc::new();
    c.update(b);
    c.sum().to_le_bytes()
}

fn lzma(b: &[u8]) -> Vec<u8> {
    let o = LzmaOptions::with_preset(3);
    let mut out = vec![o.get_props()];
    out.extend(o.dict_size.to_le_bytes());
    let mut w = LzmaWriter::new_no_header(&mut out, &o, false).unwrap();
    w.write_all(b).unwrap();
    w.finish().unwrap();
    out
}

fn packed(pack: Pack, b: &[u8]) -> Vec<u8> {
    match pack {
        Pack::Not => b.to_vec(),
        Pack::Zlib => zlib(b),
        Pack::Lzma => lzma(b),
        Pack::Lzma2 => {
            // 22: 8 MB
            let mut o = Lzma2Options::with_preset(3);
            o.lzma_options.dict_size = 8 << 20;
            let mut out = vec![22];
            let mut w = Lzma2Writer::new(&mut out, o);
            w.write_all(b).unwrap();
            w.finish().unwrap();
            out
        }
    }
}

pub fn zlib(b: &[u8]) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
    z.write_all(b).unwrap();
    z.finish().unwrap()
}

/// A list with its checksums.
fn block(plain: &[u8]) -> Vec<u8> {
    let mut stored = Vec::new();
    for part in lzma(plain).chunks(4096) {
        stored.extend(crc(part));
        stored.extend(part);
    }
    let mut head = (stored.len() as u32).to_le_bytes().to_vec();
    head.push(1);
    [&crc(&head)[..], &head, &stored].concat()
}

struct Out {
    all: Vec<u8>,
    unicode: bool,
}

impl Out {
    fn text(&mut self, t: &str) {
        let b: Vec<u8> = match self.unicode {
            true => t.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            false => t.chars().map(|c| c as u32 as u8).collect(),
        };
        self.all.extend((b.len() as u32).to_le_bytes());
        self.all.extend(b);
    }
    fn texts(&mut self, n: usize) {
        for i in 0..n {
            self.text(["", "some text", "ä"][i % 3]);
        }
    }
    fn n(&mut self, n: u32) {
        self.all.extend(n.to_le_bytes());
    }
    fn long(&mut self, n: u64) {
        self.all.extend(n.to_le_bytes());
    }
    fn some(&mut self, n: usize) {
        self.all.extend(std::iter::repeat_n(0x5a, n));
    }
}

impl Maker {
    pub fn new(version: [u32; 3], pack: Pack) -> Maker {
        Maker { version, unicode: true, pack, slices: None }
    }

    fn since(&self, a: u32, b: u32, c: u32) -> bool {
        self.version >= [a, b, c]
    }

    fn first(&self, entries: &[Entry]) -> Vec<u8> {
        let mut o = Out { all: Vec::new(), unicode: self.unicode };
        o.text("Some game");
        o.texts(3);
        o.text("GOG.com");
        o.texts(4);
        o.text("1.2");
        o.texts(2);
        o.text("setup_some_game");
        o.texts(12);
        for (a, b, c, n) in [(5, 3, 10, 1), (5, 5, 0, 1), (5, 5, 6, 1), (5, 6, 1, 2), (6, 3, 0, 2)] {
            o.texts(if self.since(a, b, c) { n } else { 0 });
        }
        o.texts(3);
        o.texts(if self.since(5, 3, 10) { 1 } else { 2 });
        o.some(if self.unicode { 0 } else { 32 });
        // languages, messages, permissions, types, components, tasks, folders; files, places; the rest
        for n in [2, 1, 1, 1, 1, 1, 2, entries.len() as u32, entries.len() as u32, 0, 0, 0, 0, 0, 0, 0] {
            o.n(n);
        }
        o.some(20 + 8);
        o.some(if self.since(5, 5, 7) { 0 } else { 4 });
        o.some(if self.since(6, 0, 0) { 9 } else { 0 });
        o.some(if self.since(5, 5, 7) { 1 } else { 0 });
        o.some(28 + 8);
        o.n(1);
        o.some(if self.since(5, 7, 0) { 6 } else { 5 });
        o.all.push(self.pack as u8);
        o.some(if self.since(6, 3, 0) { 0 } else { 2 });
        o.some(if self.since(5, 3, 10) { 0 } else { 8 });
        o.some(2);
        o.some(if self.since(5, 5, 0) { 8 } else { 4 });
        // yes or no
        let mut flags = 36 + 5;
        for (there, n) in [
            (!self.since(5, 3, 10), 1),
            (!self.since(5, 6, 1), 2),
            (!self.unicode, 1),
            (self.since(5, 5, 0), 3),
            (self.since(5, 5, 7), 1),
            (self.since(6, 0, 0), 3),
            (self.since(6, 3, 0), 1),
        ] {
            flags += if there { n } else { 0 };
        }
        o.some((flags as usize).div_ceil(8));
        for _ in 0..2 {
            o.texts(10);
            o.some(if self.unicode { 21 } else { 25 });
        }
        o.texts(2);
        o.some(4);
        o.texts(1);
        o.texts(4);
        o.some(20 + 10);
        o.texts(5);
        o.some(13 + 20 + 9);
        o.texts(6);
        o.some(5 + 20 + 1);
        for _ in 0..2 {
            o.texts(7);
            o.some(4 + 20 + 3);
        }
        for (n, e) in entries.iter().enumerate() {
            o.texts(1);
            o.text(&e.name);
            o.texts(4);
            for t in ["", &e.check, &e.after, &e.before] {
                o.text(t);
            }
            o.some(20);
            o.n(n as u32);
            o.some(14);
            o.n((e.not_copied as u32) << 19);
            o.all.push(0);
        }
        o.all
    }

    /// The setup, and the files beside it with what they are called.
    pub fn make(&self, entries: &[Entry]) -> (Vec<u8>, Vec<(String, Vec<u8>)>) {
        // ---- the data: in chunks, several files in each ----
        let mut data = Vec::new();
        let mut places: Vec<(usize, u64)> = Vec::new();
        let mut chunks: Vec<(u64, Vec<u8>)> = Vec::new();
        for e in entries {
            if chunks.is_empty() || e.apart {
                chunks.push((0, Vec::new()));
            }
            places.push((chunks.len() - 1, chunks.last().unwrap().1.len() as u64));
            chunks.last_mut().unwrap().1.extend(e.lies.as_ref().unwrap_or(&e.bytes));
        }
        let mut lie = Vec::new();
        for (_, plain) in &chunks {
            let p = packed(self.pack, plain);
            lie.push((data.len(), p.len()));
            data.extend(b"zlb\x1a");
            data.extend(p);
        }
        // ---- cut into files ----
        let room = self.slices.map_or(usize::MAX, |s| s - 12);
        // (a place in a slice counts from the beginning of its file)
        let slice = |at: usize| if self.slices.is_some() { (at / room, at % room + 12) } else { (0, at) };
        let mut o = Out { all: Vec::new(), unicode: self.unicode };
        for (e, (chunk, at)) in entries.iter().zip(&places) {
            let (begin, size) = lie[*chunk];
            let ((first, place), (last, _)) = (slice(begin), slice(begin + 4 + size - 1));
            for n in [first, last, place] {
                o.n(n as u32);
            }
            o.long(*at);
            o.long(e.bytes.len() as u64);
            o.long(size as u64);
            let mut sum = Sha1::digest(&e.bytes).to_vec();
            sum[0] ^= e.wrong_sum as u8;
            o.all.extend(sum);
            o.some(16);
            let flags = (e.lies.is_some() as u16) << 4 | (e.locked as u16) << 6 | ((self.pack != Pack::Not) as u16) << 7;
            o.all.extend(flags.to_le_bytes());
            o.some(if self.since(6, 3, 0) { 1 } else { 0 });
        }
        // ---- the program around it ----
        let v = self.version;
        let id = format!("Inno Setup Setup Data ({}.{}.{}){}", v[0], v[1], v[2], if self.unicode && !self.since(6, 3, 0) { " (u)" } else { "" });
        let mut head = id.into_bytes();
        head.resize(64, 0);
        head.extend(block(&self.first(entries)));
        head.extend(block(&o.all));
        let mut exe = program();
        let at = exe.len() as u32;
        let inside = self.slices.is_none();
        let begins = if inside { at + head.len() as u32 } else { 0 };
        let mut table = b"rDlPtS\xcd\xe6\xd7\x7b\x0b\x2a".to_vec();
        for n in [1, 0, 0, 0, 0, at, begins] {
            table.extend(n.to_le_bytes());
        }
        table.extend(crc(&table));
        exe[TABLE..][..table.len()].copy_from_slice(&table);
        exe.extend(head);
        if inside {
            exe.extend(data);
            return (exe, Vec::new());
        }
        let beside = data.chunks(room).enumerate().map(|(n, part)| {
            let size = part.len() as u32 + 12;
            (format!("setup_some_game-{}.bin", n + 1), [b"idska32\x1a", &size.to_le_bytes()[..], part].concat())
        });
        (exe, beside.collect())
    }
}

const TABLE: usize = 512 + 3 * 24 + 16;

/// The head of a program with one section: resources, and in them the one of the setup.
fn program() -> Vec<u8> {
    let mut b = vec![0; 1024];
    let mut put = |at: usize, what: &[u8]| b[at..at + what.len()].copy_from_slice(what);
    put(0, b"MZ");
    put(60, &64u32.to_le_bytes());
    put(64, b"PE\0\0");
    put(64 + 6, &1u16.to_le_bytes());
    put(64 + 20, &224u16.to_le_bytes());
    let optional = 64 + 24;
    put(optional, &0x10bu16.to_le_bytes());
    put(optional + 96 + 16, &0x1000u32.to_le_bytes());
    put(optional + 96 + 20, &512u32.to_le_bytes());
    let section = optional + 224;
    for (at, n) in [(8, 512u32), (12, 0x1000), (16, 512), (20, 512)] {
        put(section + at, &n.to_le_bytes());
    }
    for (level, (number, next)) in [(10u32, 0x8000_0000u32 + 24), (11111, 0x8000_0000 + 48), (1033, 72)].into_iter().enumerate() {
        let at = 512 + level * 24;
        put(at + 14, &1u16.to_le_bytes());
        put(at + 16, &number.to_le_bytes());
        put(at + 20, &next.to_le_bytes());
    }
    put(512 + 72, &(0x1000u32 + (TABLE - 512) as u32).to_le_bytes());
    put(512 + 76, &44u32.to_le_bytes());
    b
}

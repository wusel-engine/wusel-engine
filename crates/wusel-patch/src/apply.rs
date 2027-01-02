// SPDX-License-Identifier: GPL-3.0-or-later

//! The new package out of the old files and the patch, a piece at a time: it takes little memory,
//! however large they are.

use crate::{DICTIONARY, Head, MAGIC, hex};
use anyhow::{Context, Result, bail, ensure};
use lzma_rust2::Lzma2Reader;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path};

/// An old file.
pub trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

/// No head is longer.
const HEAD: u32 = 1 << 20;
/// Nor are there more old files: all of them are open at the same time.
const FILES: usize = 64;
const PIECE: usize = 64 << 10;

/// Build the new package, unpacked into one `.tar`, and write it to `to`. `open` opens an old file by its
/// path in the program's folder (with `/`). Returns the SHA-256 of what it has written. An error says that
/// this cannot be done here, because another version lies there, somebody has changed it or the disk is
/// full; then nothing is left of `to`.
pub fn apply(patch: &Path, open: &mut dyn FnMut(&str) -> io::Result<Box<dyn Source>>, to: &Path) -> Result<String> {
    let made = (|| -> Result<String> {
        let mut file = BufWriter::new(File::create(to)?);
        let sum = build(patch, open, &mut file)?;
        file.flush()?;
        Ok(sum)
    })();
    made.inspect_err(|_| _ = std::fs::remove_file(to))
}

pub fn build(patch: &Path, open: &mut dyn FnMut(&str) -> io::Result<Box<dyn Source>>, to: &mut dyn Write) -> Result<String> {
    let mut file = File::open(patch)?;
    let mut begin = [0; MAGIC.len() + 4];
    file.read_exact(&mut begin)?;
    let (magic, long) = begin.split_at(MAGIC.len());
    ensure!(magic == MAGIC, "no patch, or one of another kind");
    let long = u32::from_le_bytes(long.try_into()?);
    ensure!(long <= HEAD, "a bad patch");
    let mut head = vec![0; long as usize];
    file.read_exact(&mut head)?;
    let head: Head = serde_json::from_slice(&head)?;

    ensure!(head.old.len() <= FILES, "a bad patch");
    let mut old = Text::default();
    for o in &head.old {
        ensure!(Path::new(&o.path).components().all(|c| matches!(c, Component::Normal(_))), "a bad path in the patch");
        let mut source = open(&o.path).with_context(|| o.path.clone())?;
        let mut sum = Sha256::new();
        let size = io::copy(&mut (&mut source).take(o.size.saturating_add(1)), &mut sum)?;
        ensure!(size == o.size && hex(&sum.finalize()) == o.sha256, "{} is not the one the patch was made from", o.path);
        old.parts.push((old.size, BufReader::with_capacity(PIECE, source)));
        old.size += size;
    }

    let mut at = begin.len() as u64 + u64::from(long);
    let mut streams = Vec::new();
    for size in head.streams {
        let mut part = File::open(patch)?;
        part.seek(SeekFrom::Start(at))?;
        streams.push(BufReader::new(Lzma2Reader::new(BufReader::new(part.take(size)), DICTIONARY, None)));
        at = at.saturating_add(size);
    }
    let [list, differences, fresh] = &mut streams[..] else { bail!("a bad patch") };

    let mut out = Out { to, sum: Sha256::new(), left: head.size };
    let mut place = 0_u64;
    let (mut piece, mut change) = (vec![0; PIECE], vec![0; PIECE]);
    while out.left > 0 {
        let [ahead, new, go] = [number(list)?, number(list)?, number(list)?];
        ensure!(ahead > 0 || new > 0, "a bad patch");
        ensure!(ahead <= old.size.saturating_sub(place), "a bad patch");
        pieces(ahead, |n| {
            old.read(place, &mut piece[..n])?;
            differences.read_exact(&mut change[..n])?;
            piece[..n].iter_mut().zip(&change).for_each(|(a, b)| *a = a.wrapping_add(*b));
            place += n as u64;
            out.write(&piece[..n])
        })?;
        pieces(new, |n| {
            fresh.read_exact(&mut piece[..n])?;
            out.write(&piece[..n])
        })?;
        let far = go >> 1;
        place = if go & 1 == 1 { place.checked_sub(far) } else { place.checked_add(far) }.context("a bad patch")?;
    }
    let sum = hex(&out.sum.finalize());
    ensure!(sum == head.sha256, "what came out of it is damaged (checksum)");
    Ok(sum)
}

/// So many bytes, as many at a time as we have room for.
fn pieces(mut all: u64, mut each: impl FnMut(usize) -> Result<()>) -> Result<()> {
    while all > 0 {
        let n = all.min(PIECE as u64) as usize;
        each(n)?;
        all -= n as u64;
    }
    Ok(())
}

fn number(from: &mut impl Read) -> Result<u64> {
    let mut n = 0;
    for shift in (0..63).step_by(7) {
        let mut byte = [0];
        from.read_exact(&mut byte)?;
        n |= u64::from(byte[0] & 0x7f) << shift;
        if byte[0] < 0x80 {
            return Ok(n);
        }
    }
    bail!("a bad patch")
}

/// All old files, one behind the other.
#[derive(Default)]
struct Text {
    /// With the place where each begins.
    parts: Vec<(u64, BufReader<Box<dyn Source>>)>,
    size: u64,
}

impl Text {
    fn read(&mut self, mut at: u64, mut to: &mut [u8]) -> Result<()> {
        while !to.is_empty() {
            let n = self.parts.partition_point(|p| p.0 <= at);
            let end = self.parts.get(n).map_or(self.size, |p| p.0);
            let (begin, file) = self.parts.get_mut(n.wrapping_sub(1)).context("a bad patch")?;
            let many = (end - at).min(to.len() as u64) as usize;
            ensure!(many > 0, "a bad patch");
            // (what has been read already is kept as long as we stay near it)
            let now = file.stream_position()?;
            file.seek_relative((at - *begin) as i64 - now as i64)?;
            let (here, rest) = to.split_at_mut(many);
            file.read_exact(here)?;
            (to, at) = (rest, at + many as u64);
        }
        Ok(())
    }
}

struct Out<'a> {
    to: &'a mut dyn Write,
    sum: Sha256,
    /// So much is still to come.
    left: u64,
}

impl Out<'_> {
    fn write(&mut self, piece: &[u8]) -> Result<()> {
        self.left = self.left.checked_sub(piece.len() as u64).context("a bad patch")?;
        self.sum.update(piece);
        Ok(self.to.write_all(piece)?)
    }
}

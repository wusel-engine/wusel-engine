// SPDX-License-Identifier: GPL-3.0-or-later

//! How the file of a match is made up (`.wuselmatch`): savegame and recording in one. This is only
//! its form; what is written when, and what it is used for, is in [`super::matches`]. For people
//! with other programs it is described in `docs/match-file.md`.
//!
//! A file is [`MAGIC`] and then parts until its end: kind, length, content, checksum of all three. It
//! only grows, and what stands there stays as it is while something is added. So a file that is cut off
//! anywhere has all of its parts up to that place. A kind that nobody knows is left out, which is how later
//! versions can add something.
//!
//! In the file of a secret match some parts are closed ([`CLOSED`]): only all teams together can read what is in them
//! ([`wusel_net::keys`]), until the match is over and the key is in the file, too.
//!
//! Whole states are packed with the one before them as dictionary, as two of them, a few minutes
//! apart, are almost the same.

use crate::savegame::sum;
use anyhow::{Context, Result, ensure};
use lzma_rust2::{LzmaOptions, LzmaReader, LzmaWriter};
use std::io::{Read, Seek, SeekFrom, Write};
use wusel_net::keys::{Key, Lock, Secret};

pub const MAGIC: &[u8; 8] = b"WUSELMT1";

/// Who plays which match from here on, by which rules: JSON, [`super::matches::Chapter`].
pub const CHAPTER: u8 = 1;
/// The whole match at one tick: [`pack_state`].
pub const STATE: u8 = 2;
/// What was ordered since then: [`Turns`].
pub const TURNS: u8 = 3;
/// What lists show of it: JSON, [`super::matches::Note`]. The last one counts.
pub const NOTE: u8 = 4;
/// Who has which keys of a secret match: JSON, [`Lock`]. The last one counts.
pub const LOCK: u8 = 5;
/// A part that needs the key: its kind, and its content as [`Key::close`] has made it.
pub const CLOSED: u8 = 6;
/// The key, once it is for everybody: JSON, [`Key`].
pub const KEY: u8 = 7;

/// Before and after the content of a part.
const BEFORE: u64 = 5;
const AFTER: u64 = 8;
/// No part is longer than this.
pub const LONGEST: usize = 1 << 30;

/// One part as it stands in the file.
pub fn part(kind: u8, content: &[u8]) -> Result<Vec<u8>> {
    ensure!(content.len() <= LONGEST, "too much for a part of the file: {} bytes", content.len());
    let mut out = Vec::with_capacity(content.len() + (BEFORE + AFTER) as usize);
    out.push(kind);
    out.extend((content.len() as u32).to_le_bytes());
    out.extend_from_slice(content);
    let sum = sum(&out);
    out.extend(sum.to_le_bytes());
    Ok(out)
}

/// The lock of a file with the key to it.
#[derive(Clone, Debug)]
pub struct Opener {
    pub lock: Lock,
    key: Key,
    /// The match is over: what is written from now on is not closed any more.
    pub open: bool,
}

impl Opener {
    /// Of a match that is played.
    pub fn of(secret: &Secret) -> Opener {
        Opener { lock: secret.lock.clone(), key: secret.key(), open: secret.open }
    }

    /// For somebody who has the key of a file. Nothing: it is that of another one.
    pub fn with(lock: Lock, key: Key) -> Option<Opener> {
        lock.fits(&key).then(|| Opener { lock, key, open: true })
    }

    pub fn key(&self) -> &Key {
        &self.key
    }

    /// (Whose match it is as well: so no part can be put into the file of another.)
    fn about(&self, kind: u8) -> Vec<u8> {
        [self.lock.id.as_bytes(), &[kind]].concat()
    }

    /// The content of a [`CLOSED`] part.
    pub fn close(&self, kind: u8, content: &[u8]) -> Vec<u8> {
        [&[kind][..], &self.key.close(&self.about(kind), content)].concat()
    }

    fn open(&self, closed: &[u8]) -> Option<Vec<u8>> {
        let (kind, content) = closed.split_first()?;
        self.key.open(&self.about(*kind), content)
    }
}

/// Where a part is in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Also of one that is closed.
    pub kind: u8,
    pub at: u64,
    /// Of its content, as it is in the file.
    pub length: u32,
    pub closed: bool,
}

impl Place {
    /// The next one begins here.
    pub fn end(&self) -> u64 {
        self.at + BEFORE + u64::from(self.length) + AFTER
    }
}

/// The parts of a file, one after the other.
pub struct Parts<R> {
    file: R,
    next: u64,
    end: u64,
    opener: Option<Opener>,
}

impl<R: Read + Seek> Parts<R> {
    pub fn new(mut file: R) -> Result<Self> {
        let end = file.seek(SeekFrom::End(0))?;
        let mut first = [0; MAGIC.len()];
        file.rewind()?;
        file.read_exact(&mut first).ok().filter(|()| first == *MAGIC).context("not the file of a match")?;
        Ok(Self { file, next: MAGIC.len() as u64, end, opener: None })
    }

    /// Parts that are closed can be read from now on.
    pub fn opens_with(&mut self, opener: Option<Opener>) {
        self.opener = opener;
    }

    /// Goes on with the part that begins there.
    pub fn go_to(&mut self, at: u64) {
        self.next = at;
    }

    /// The next part. Nothing: the file ends there, or is cut off in the middle of it.
    pub fn next_one(&mut self) -> Result<Option<Place>> {
        let at = self.next;
        if at + BEFORE + AFTER > self.end {
            return Ok(None);
        }
        let mut head = [0; BEFORE as usize];
        self.file.seek(SeekFrom::Start(at))?;
        self.file.read_exact(&mut head)?;
        let [kind, length @ ..] = head;
        let mut place = Place { kind, at, length: u32::from_le_bytes(length), closed: false };
        if place.length as usize > LONGEST || place.end() > self.end {
            return Ok(None);
        }
        self.next = place.end();
        if kind == CLOSED && place.length > 0 {
            let mut inside = [0];
            self.file.read_exact(&mut inside)?;
            (place.kind, place.closed) = (inside[0], true);
        }
        Ok(Some(place))
    }

    /// What is in a part. Nothing: it is damaged. (A closed one without the key is an error.)
    pub fn read(&mut self, place: &Place) -> Result<Option<Vec<u8>>> {
        let mut all = vec![0; (place.end() - place.at) as usize];
        self.file.seek(SeekFrom::Start(place.at))?;
        self.file.read_exact(&mut all)?;
        let (_, last) = all.split_last_chunk::<{ AFTER as usize }>().context("a part without an end")?;
        let wanted = u64::from_le_bytes(*last);
        all.truncate(all.len() - AFTER as usize);
        if sum(&all) != wanted {
            return Ok(None);
        }
        all.drain(..BEFORE as usize);
        if place.closed {
            return Ok(self.opener.as_ref().context("the match is closed")?.open(&all));
        }
        Ok(Some(all))
    }
}

// ---------------------------------------------------------- what is in a state

/// The match itself (`Match::to_bytes`).
pub const MATCH: u8 = 1;
/// What its computer players remember (`Crew::to_bytes`).
pub const CREW: u8 = 2;
/// What its screen remembers: JSON, [`crate::savegame::Desk`].
pub const DESK: u8 = 3;
/// Who sits where, in a match with others: `wusel_net::msg::Roster`.
pub const ROSTER: u8 = 4;
/// The curves of Settlers IV's statistics.
pub const CURVES: u8 = 5;

/// All of a state: number, length and content of each.
pub fn sections(all: &[(u8, &[u8])]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(all.iter().map(|s| s.1.len() + 5).sum());
    for (tag, content) in all {
        out.push(*tag);
        out.extend(u32::try_from(content.len()).context("a match that is too large")?.to_le_bytes());
        out.extend_from_slice(content);
    }
    Ok(out)
}

/// One of them.
pub fn section(mut raw: &[u8], wanted: u8) -> Option<&[u8]> {
    while let Some((&tag, rest)) = raw.split_first() {
        let (length, rest) = rest.split_first_chunk::<4>()?;
        let (content, rest) = rest.split_at_checked(u32::from_le_bytes(*length) as usize)?;
        if tag == wanted {
            return Some(content);
        }
        raw = rest;
    }
    None
}

// ------------------------------------------------------------- packed states

/// So much of a state is packed at a time: what packs it needs about ten times as much memory as this,
/// and phones have large matches, too.
const BLOCK: usize = 2 << 20;
/// So far around the same place in the state before, something that is the same may have moved.
const AROUND: usize = 256 << 10;
/// The most of it that is looked at for one block.
const KNOWN: usize = BLOCK + (4 << 20);
/// What a file of ours never has: who reads it need not have memory for more.
const LARGEST: usize = 64 << 20;

/// A state for a [`STATE`]: its tick, 1 if the state before it in the file is needed to unpack it, its
/// unpacked length, and then its blocks: unpacked length, the bytes that are known already (from,
/// how many), packed length, packed bytes. The known ones are of the state before or, without it, of
/// this one, as far as it is unpacked.
pub fn pack_state(tick: u32, raw: &[u8], before: Option<&[u8]>) -> Result<Vec<u8>> {
    let mut out = tick.to_le_bytes().to_vec();
    out.push(before.is_some().into());
    out.extend(u32::try_from(raw.len()).context("a match that is too large")?.to_le_bytes());
    for (n, block) in raw.chunks(BLOCK).enumerate() {
        let at = n * BLOCK;
        let (from, to) = match before {
            Some(b) => beside(at, block.len(), raw.len(), b.len()),
            None => (at.saturating_sub(BLOCK), at),
        };
        let packed = squeeze(block, &before.unwrap_or(raw)[from..to])?;
        for number in [block.len(), from, to - from, packed.len()] {
            out.extend((number as u32).to_le_bytes());
        }
        out.extend(packed);
    }
    Ok(out)
}

/// Where to look for a block in the state before: what came in between may have moved it, by as much
/// as one of the two is longer.
fn beside(at: usize, block: usize, raw: usize, before: usize) -> (usize, usize) {
    let moved = (at + before).saturating_sub(raw);
    let to = (at.max(moved) + block + AROUND).min(before);
    let from = at.min(moved).saturating_sub(AROUND);
    (from.max(to.saturating_sub(KNOWN)).min(to), to)
}

/// The tick of a [`STATE`], and whether it needs the one before it.
pub fn about_state(packed: &[u8]) -> Option<(u32, bool)> {
    let (tick, rest) = packed.split_first_chunk::<4>()?;
    Some((u32::from_le_bytes(*tick), *rest.first()? & 1 != 0))
}

pub fn unpack_state(packed: &[u8], before: Option<&[u8]>) -> Result<Vec<u8>> {
    let (_, needs) = about_state(packed).context("a state that is cut off")?;
    let before = before.filter(|_| needs);
    ensure!(before.is_some() == needs, "the state before it is missing");
    let mut rest = &packed[5..];
    let length = number(&mut rest)?;
    let here = usize::try_from(u64::from(wusel_match::repeat::memory_here()) << 20).unwrap_or(usize::MAX);
    ensure!(length <= LONGEST.max(here / 2), "a state that is too large");
    let mut raw = Vec::new();
    while !rest.is_empty() {
        let [block, from, known, packed] = [number(&mut rest)?, number(&mut rest)?, number(&mut rest)?, number(&mut rest)?];
        ensure!(block <= LARGEST && known <= LARGEST && raw.len() + block <= length, "a state that is damaged");
        let (data, next) = rest.split_at_checked(packed).context("a state that is cut off")?;
        let known = before.unwrap_or(&raw).get(from..).and_then(|b| b.get(..known)).context("a state that is damaged")?.to_vec();
        expand(data, block, &known, &mut raw)?;
        rest = next;
    }
    ensure!(raw.len() == length, "a state that is cut off");
    Ok(raw)
}

fn number(rest: &mut &[u8]) -> Result<usize> {
    let (n, next) = rest.split_first_chunk::<4>().context("cut off")?;
    *rest = next;
    Ok(u32::from_le_bytes(*n) as usize)
}

/// Three bits of the byte before, none of the place for a letter, two for anything else, as usual.
const PROPERTIES: u8 = (2 * 5) * 9 + 3;

/// How far back something may be repeated: over everything there is.
fn window(data: usize, known: usize) -> u32 {
    (data + known).max(4096) as u32
}

/// LZMA without its head: the lengths and properties are known.
fn squeeze(data: &[u8], known: &[u8]) -> Result<Vec<u8>> {
    // (the quick way, and then as far as that goes: looking for more saves a tenth and takes five
    // times as long)
    let mut options = LzmaOptions::with_preset(2);
    options.depth_limit = 48;
    options.dict_size = window(data.len(), known.len());
    options.preset_dict = (!known.is_empty()).then(|| known.to_vec());
    let mut writer = LzmaWriter::new_no_header(Vec::new(), &options, false)?;
    writer.write_all(data)?;
    Ok(writer.finish()?)
}

fn expand(packed: &[u8], length: usize, known: &[u8], out: &mut Vec<u8>) -> Result<()> {
    let dictionary = (!known.is_empty()).then_some(known);
    let reader = LzmaReader::new_with_props(packed, length as u64, PROPERTIES, window(length, known.len()), dictionary)?;
    let from = out.len();
    reader.take(length as u64).read_to_end(out)?;
    ensure!(out.len() - from == length, "cut off");
    Ok(())
}

// -------------------------------------------------------- what happened in between

/// Kinds of [`record`]s: the orders of a tick as in `wusel_net::show::Film::orders`, and
/// `Match::quick_hash` after it.
pub const ORDERS: u8 = 0;
pub const CHECKSUM: u8 = 1;

/// What happened in some ticks: number of the first and the last one, 1 if the rest is packed (then its
/// length follows), and the records.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turns {
    /// Nothing is missing between the tick before `first` and `last`, also where there are no records.
    pub first: u32,
    pub last: u32,
    pub records: Vec<u8>,
}

/// One more, in the order of the ticks.
pub fn record(out: &mut Vec<u8>, tick: u32, kind: u8, content: &[u8]) {
    out.extend(tick.to_le_bytes());
    out.push(kind);
    out.extend((content.len() as u32).to_le_bytes());
    out.extend_from_slice(content);
}

impl Turns {
    /// `small`: they are worth packing.
    pub fn pack(&self, small: bool) -> Result<Vec<u8>> {
        let mut out = [self.first.to_le_bytes(), self.last.to_le_bytes()].concat();
        out.push(small.into());
        if small {
            out.extend(u32::try_from(self.records.len())?.to_le_bytes());
            out.extend(squeeze(&self.records, &[])?);
        } else {
            out.extend_from_slice(&self.records);
        }
        Ok(out)
    }

    /// The last tick of what [`Self::pack`] has made.
    pub fn last_of(packed: &[u8]) -> Option<u32> {
        packed.get(4..)?.first_chunk::<4>().map(|n| u32::from_le_bytes(*n))
    }

    pub fn unpack(mut packed: &[u8]) -> Result<Turns> {
        let [first, last] = [number(&mut packed)? as u32, number(&mut packed)? as u32];
        let (small, mut rest) = packed.split_first().context("cut off")?;
        let mut records = Vec::new();
        if small & 1 == 0 {
            records.extend_from_slice(rest);
        } else {
            let length = number(&mut rest)?;
            ensure!(length <= LARGEST, "orders that are damaged");
            expand(rest, length, &[], &mut records)?;
        }
        Ok(Turns { first, last, records })
    }

    /// Tick, kind and content of each.
    pub fn each(&self) -> impl Iterator<Item = (u32, u8, &[u8])> {
        let mut rest = &self.records[..];
        std::iter::from_fn(move || {
            let (tick, next) = rest.split_first_chunk::<4>()?;
            let (kind, next) = next.split_first()?;
            let (length, next) = next.split_first_chunk::<4>()?;
            let (content, next) = next.split_at_checked(u32::from_le_bytes(*length) as usize)?;
            rest = next;
            Some((u32::from_le_bytes(*tick), *kind, content))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// Something like a state: much of it is the same again and again, and some is not. What is in a match has
    /// numbers and places of its own, and by these the same is found again where it has moved to.
    fn land(bytes: usize, seed: u32) -> Vec<u8> {
        let mut x = seed | 1;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        let mut out = Vec::with_capacity(bytes + 16);
        while out.len() < bytes {
            let n = next();
            out.extend([0, 0, (n % 7) as u8, 0, 1, (n >> 8) as u8, 0, 0]);
            if n % 16 == 0 {
                out.extend(u64::from(next()).to_le_bytes());
            }
        }
        out.truncate(bytes);
        out
    }

    fn file(parts: &[(u8, &[u8])]) -> Vec<u8> {
        parts.iter().fold(MAGIC.to_vec(), |mut all, (kind, content)| {
            all.extend(part(*kind, content).unwrap());
            all
        })
    }

    fn read(file: &[u8]) -> Vec<(u8, Vec<u8>)> {
        let Ok(mut parts) = Parts::new(Cursor::new(file)) else { return Vec::new() };
        let mut all = Vec::new();
        while let Some(place) = parts.next_one().unwrap() {
            let Some(content) = parts.read(&place).unwrap() else { break };
            all.push((place.kind, content));
        }
        all
    }

    #[test]
    fn a_file_has_its_parts_up_to_where_it_is_cut_off() {
        let parts: [(u8, &[u8]); 4] = [(CHAPTER, b"{}"), (99, b"of a later version"), (TURNS, b""), (NOTE, b"{\"a\":1}")];
        let all = file(&parts);
        let ends: Vec<usize> = (0..=parts.len()).map(|n| file(&parts[..n]).len()).collect();
        for length in 0..=all.len() {
            let whole = ends.iter().filter(|e| **e <= length).count().saturating_sub(1);
            let wanted: Vec<_> = parts[..whole].iter().map(|(k, c)| (*k, c.to_vec())).collect();
            assert_eq!(read(&all[..length]), wanted, "{length}");
            // and the same if something else lies where the rest was
            let mut odd = all.clone();
            odd[length..].fill(0);
            assert!(read(&odd).len() >= whole, "{length}");
            assert_eq!(&read(&odd)[..whole], wanted, "{length}");
        }
        // one byte that is another one
        for at in MAGIC.len()..all.len() {
            let mut odd = all.clone();
            odd[at] ^= 0x10;
            let whole = ends.iter().filter(|e| **e <= at).count() - 1;
            assert_eq!(read(&odd).len(), whole, "{at}");
        }
    }

    /// Who finds a closed part has to see what it is (the lists count states), and nothing of what is in it.
    #[test]
    fn a_closed_part_needs_its_key() {
        let secret = || Secret::new(vec![(1, vec![(1, "Ann".into())]), (2, vec![(2, "Cora".into())])]).unwrap();
        let (own, other) = (Opener::of(&secret()), Opener::of(&secret()));
        let closed = own.close(STATE, b"the match");
        let all = file(&[(NOTE, b"{}"), (CLOSED, &closed), (TURNS, b"open")]);
        let read = |opener: Option<Opener>| {
            let mut parts = Parts::new(Cursor::new(&all[..])).unwrap();
            parts.opens_with(opener);
            let places: Vec<Place> = std::iter::from_fn(|| parts.next_one().unwrap()).collect();
            assert_eq!(places.iter().map(|p| (p.kind, p.closed)).collect::<Vec<_>>(), [(NOTE, false), (STATE, true), (TURNS, false)]);
            assert_eq!(parts.read(&places[2]).unwrap().as_deref(), Some(&b"open"[..]), "what is not closed needs no key");
            parts.read(&places[1])
        };
        assert!(read(None).is_err());
        assert_eq!(read(Some(own.clone())).unwrap().as_deref(), Some(&b"the match"[..]));
        // that of another match, also if somebody has changed the lock to fit
        assert!(read(Some(other.clone())).unwrap().is_none());
        assert!(read(Some(Opener { lock: other.lock, ..own.clone() })).unwrap().is_none());
        // and a part cannot pass for one of another kind
        let mut odd = closed.clone();
        odd[0] = TURNS;
        assert!(own.open(&odd).is_none() && own.open(&[]).is_none());
        assert!(!closed.windows(9).any(|w| w == b"the match"));
    }

    #[test]
    fn states_come_back() {
        let first = land(BLOCK + 300_000, 7);
        // (one that has grown in the middle, one that is shorter, one that is something else)
        let mut second = first.clone();
        second.splice(1_000_000..1_000_000, land(50_000, 99));
        second[17] ^= 1;
        let third = second[..second.len() - 70_000].to_vec();
        let fourth = land(5000, 12345);
        let mut before: Option<Vec<u8>> = None;
        let mut sizes = Vec::new();
        for (n, raw) in [&first, &second, &third, &fourth, &first, &Vec::new(), &fourth].into_iter().enumerate() {
            let packed = pack_state(n as u32, raw, before.as_deref()).unwrap();
            assert_eq!(about_state(&packed), Some((n as u32, before.is_some())));
            assert!(unpack_state(&packed, before.as_deref()).unwrap() == *raw, "{n}");
            assert_eq!(unpack_state(&packed, None).is_err(), before.is_some(), "{n}");
            sizes.push(packed.len());
            before = Some(raw.clone());
        }
        // (the next state costs what is new in it)
        assert!(sizes[1] < sizes[0] / 10 && sizes[2] < sizes[0] / 10, "{sizes:?}");
    }

    /// The same with a match as it is played, two minutes later.
    #[test]
    fn a_real_state_costs_what_is_new() {
        let Some(mut game) = crate::rewind::tests::small() else {
            eprintln!("no game data: skipped");
            return;
        };
        let first = game.to_bytes();
        for _ in 0..super::super::KEYFRAME_TICKS {
            game.step(&[]);
        }
        let second = game.to_bytes();
        let [alone, next] = [None, Some(&first[..])].map(|before| {
            let packed = pack_state(1, &second, before).unwrap();
            assert!(unpack_state(&packed, before).unwrap() == second);
            packed.len()
        });
        println!("{} bytes: {alone} alone, {next} after the one before", second.len());
        assert!(next < alone / 2, "{next} of {alone}");
    }

    #[test]
    fn a_damaged_state_is_an_error() {
        let (first, second) = (land(40_000, 3), land(41_000, 3));
        let packed = pack_state(5, &second, Some(&first)).unwrap();
        for length in 0..packed.len() {
            assert!(unpack_state(&packed[..length], Some(&first)).is_err(), "{length}");
        }
        // (the checksum of its part is what finds the rest; here it only must not fall over)
        for at in 0..packed.len().min(400) {
            let mut odd = packed.clone();
            odd[at] ^= 0x55;
            _ = unpack_state(&odd, Some(&first));
        }
    }

    #[test]
    fn a_block_looks_where_it_was() {
        for (raw, before) in [(10, 10), (5 * BLOCK, 5 * BLOCK), (5 * BLOCK, 4 * BLOCK), (4 * BLOCK, 9 * BLOCK), (BLOCK, 0), (9 * BLOCK, 10)] {
            for at in (0..raw).step_by(BLOCK) {
                let block = BLOCK.min(raw - at);
                let (from, to) = beside(at, block, raw, before);
                assert!(from <= to && to <= before && to - from <= KNOWN, "{at} of {raw} in {before}: {from}..{to}");
                if raw == before {
                    assert!(from <= at && to >= at + block);
                }
            }
        }
    }

    #[test]
    fn what_happened_comes_back() {
        let mut records = Vec::new();
        record(&mut records, 3, ORDERS, b"go there");
        record(&mut records, 3, CHECKSUM, &77u64.to_le_bytes());
        record(&mut records, 9, ORDERS, b"");
        let turns = Turns { first: 1, last: 12, records };
        for small in [false, true] {
            let packed = turns.pack(small).unwrap();
            assert_eq!(Turns::unpack(&packed).unwrap(), turns);
        }
        let all: Vec<_> = turns.each().map(|(t, k, c)| (t, k, c.len())).collect();
        assert_eq!(all, [(3, ORDERS, 8), (3, CHECKSUM, 8), (9, ORDERS, 0)]);
        // (nothing at all is packed, too)
        let none = Turns { first: 5, last: 4, records: Vec::new() };
        assert_eq!(Turns::unpack(&none.pack(true).unwrap()).unwrap(), none);
        assert_eq!(section(&sections(&[(MATCH, b"abc"), (DESK, b"")]).unwrap(), DESK), Some(&b""[..]));
        assert_eq!(section(&sections(&[(MATCH, b"abc")]).unwrap(), CREW), None);
    }
}

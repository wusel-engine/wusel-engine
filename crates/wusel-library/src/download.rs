// SPDX-License-Identifier: GPL-3.0-or-later

//! Loading one file, with everything that can go wrong on the way.

use crate::error::{Error, Result};
use crate::facts::hex;
use crate::http::{Answer, Client, Request};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

/// How the player stops a running download.
#[derive(Debug, Default)]
pub struct Stop(AtomicU8);

impl Stop {
    /// Keeps what has arrived.
    pub fn pause(&self) {
        _ = self.0.compare_exchange(0, 1, Ordering::Relaxed, Ordering::Relaxed);
    }

    /// Takes a pause back.
    pub fn go_on(&self) {
        _ = self.0.compare_exchange(1, 0, Ordering::Relaxed, Ordering::Relaxed);
    }

    pub fn cancel(&self) {
        self.0.store(2, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed) == 2
    }

    pub fn is_paused(&self) -> bool {
        self.0.load(Ordering::Relaxed) == 1
    }

    pub(crate) fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed) != 0
    }
}

/// What long work reports to and asks.
pub struct Watch<'a> {
    pub stop: &'a Stop,
    /// Done and all.
    pub progress: &'a (dyn Fn(u64, u64) + Sync),
}

impl Watch<'_> {
    pub fn check(&self) -> Result<()> {
        if self.stop.stopped() { Err(Error::Stopped) } else { Ok(()) }
    }
}

/// The file we want.
#[derive(Debug, Clone, Copy)]
pub struct Want<'a> {
    pub url: &'a str,
    pub hosts: &'a [String],
    pub bytes: u64,
    pub sha256: &'a str,
    /// The server packs the archive anew from time to time, so size and hash
    /// may differ a little; the caller then checks the contents.
    pub repacked: bool,
}

/// Beside a file that is not complete yet: what it is a part of.
#[derive(Serialize, Deserialize, PartialEq)]
struct Note {
    url: String,
    sha256: String,
    tag: Option<String>,
}

fn note_path(part: &Path) -> PathBuf {
    part.with_extension("json")
}

/// Loads into `part` and goes on where an earlier try stopped. `Ok(true)`: it
/// is exactly the wanted file; `Ok(false)` only with `repacked`.
pub fn load(client: &Client, want: Want, part: &Path, watch: &Watch) -> Result<bool> {
    let mut file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(part)?;
    // Two running games would write into each other's file. Where the system
    // cannot lock files, the hash still finds it out.
    if let Err(TryLockError::WouldBlock) = file.try_lock() {
        return Err(Error::Busy);
    }
    let mut resumed = continue_from(&mut file, want, part)?;
    loop {
        let wanted = resumed.0;
        match transfer(client, want, &mut file, part, resumed, watch) {
            // the site no longer knows that part
            Err(Error::Refused(206 | 416)) if wanted > 0 => {}
            Err(e) => {
                if watch.stop.is_cancelled() || !keeps_part(&e) {
                    drop(file);
                    remove_part(part);
                }
                return Err(e);
            }
            Ok(first) => {
                file.sync_all()?;
                let exact = hash_of(&mut file, watch)? == want.sha256.to_lowercase();
                if exact || want.repacked && first == 0 {
                    _ = std::fs::remove_file(note_path(part));
                    return Ok(exact);
                }
                if first == 0 {
                    drop(file);
                    remove_part(part);
                    return Err(Error::Changed);
                }
            }
        }
        // the beginning we had did not fit to the rest: once more, all of it
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        resumed = (0, None);
    }
}

/// After these, trying again can go on where it stopped.
fn keeps_part(e: &Error) -> bool {
    matches!(e, Error::NoConnection { .. } | Error::Later { .. } | Error::Stopped)
}

pub fn remove_part(part: &Path) {
    _ = std::fs::remove_file(part);
    _ = std::fs::remove_file(note_path(part));
}

type From = (u64, Option<String>);

fn continue_from(file: &mut File, want: Want, part: &Path) -> Result<From> {
    let have = file.metadata()?.len();
    let note = std::fs::read(note_path(part)).ok().and_then(|n| serde_json::from_slice::<Note>(&n).ok());
    if let Some(n) = note.filter(|n| n.url == want.url && n.sha256 == want.sha256 && have > 0 && have <= want.bytes) {
        file.seek(SeekFrom::End(0))?;
        return Ok((have, n.tag));
    }
    file.set_len(0)?;
    Ok((0, None))
}

/// Returns how much of an earlier try was used: none if the site cannot go on
/// in the middle and sent everything.
fn transfer(client: &Client, want: Want, file: &mut File, part: &Path, from: From, watch: &Watch) -> Result<u64> {
    let (mut have, tag) = from;
    (watch.progress)(have, want.bytes);
    if have == want.bytes {
        return Ok(have);
    }
    watch.check()?;
    let strong = tag.as_deref().filter(|t| !t.starts_with("W/"));
    let request = Request { url: want.url, hosts: want.hosts, from: Some((have, strong)), unless: None };
    // without "unless" there is always a file
    let Answer::File(mut body) = client.get(request)? else { return Err(Error::Refused(304)) };
    let most = if want.repacked { want.bytes + want.bytes / 8 } else { want.bytes };
    if body.total.is_some_and(|t| if want.repacked { t > most } else { t != want.bytes }) {
        return Err(Error::Changed);
    }
    if body.from == 0 {
        file.set_len(0)?;
        file.seek(SeekFrom::Start(0))?;
        have = 0;
    }
    let first = have;
    let note = Note { url: want.url.into(), sha256: want.sha256.into(), tag: body.tag.clone() };
    std::fs::write(note_path(part), serde_json::to_vec(&note).unwrap_or_default())?;
    let mut buffer = vec![0; 64 << 10];
    loop {
        watch.check()?;
        let n = body.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        have += n as u64;
        if have > most {
            return Err(Error::Changed);
        }
        file.write_all(&buffer[..n])?;
        (watch.progress)(have, want.bytes.max(have));
    }
    let whole = body.total.unwrap_or(want.bytes);
    if have < whole && !(want.repacked && body.total.is_none()) {
        return Err(Error::NoConnection { host: body.host, why: "cut off".into() });
    }
    Ok(first)
}

fn hash_of(file: &mut File, watch: &Watch) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut hash = Sha256::new();
    let mut part = vec![0; 256 << 10];
    loop {
        watch.check()?;
        match file.read(&mut part)? {
            0 => return Ok(hex(&hash.finalize())),
            n => hash.update(&part[..n]),
        }
    }
}

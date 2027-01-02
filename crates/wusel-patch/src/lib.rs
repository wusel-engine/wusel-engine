// SPDX-License-Identifier: GPL-3.0-or-later

//! An update that carries only what has changed. [`make`] compares two packages of the program and
//! writes a patch; [`apply`] builds the new package out of the files of an installed old one and the
//! patch.
//!
//! The packages are compressed, and two compressed files have nothing in common. So it is the
//! files in them that are compared, and what [`apply`] writes is the new package unpacked into one
//! `.tar`. Only an old file that is exactly the one the patch was made from, by its SHA-256, is
//! read, and the new package has a sum of its own in the patch: it is the right one or none at all.
//!
//! # The file
//!
//! [`MAGIC`], the length of the head as a little-endian `u32`, the head as JSON ([`Head`]) and three
//! streams, each packed with LZMA2. All old files of the head, one behind the other, are one long
//! text. The first stream is a list of steps, each of three numbers:
//!
//! 1. so many bytes come from the place where we are in the old text, each with one of the second
//!    stream added to it (nearly all of those are 0: addresses in a program differ, the rest does not),
//! 2. then so many from the third stream,
//! 3. and so far it goes on or back in the old text.
//!
//! The numbers have seven bits in each byte, the lowest first, and the highest bit while there are
//! more; in the third the lowest bit says that it goes back.

mod apply;
mod compare;
mod package;

pub use apply::{Source, apply};

use anyhow::{Context, Result, ensure};
use lzma_rust2::{Lzma2Options, Lzma2Writer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;

/// How a patch begins; the number is that of its layout.
pub const MAGIC: &[u8; 12] = b"wuselpatch1\n";

/// A smaller file is not looked for in the old version: the new one is in the patch as a whole. (Texts of
/// an installed copy may have been changed, and they are not worth the question.)
const LARGE: usize = 64 << 10;

/// How much of what it has written the packer looks back on. (Part of the layout: a program that is out
/// already unpacks with this.)
const DICTIONARY: u32 = 8 << 20;

#[derive(Debug, Serialize, Deserialize)]
struct Head {
    /// What has to be there, in the order of the old text.
    old: Vec<Old>,
    /// The new package, unpacked: its length and SHA-256.
    size: u64,
    sha256: String,
    /// The lengths of the three streams.
    streams: [u64; 3],
}

#[derive(Debug, Serialize, Deserialize)]
struct Old {
    /// In the folder that the package holds, with `/`.
    path: String,
    size: u64,
    sha256: String,
}

fn sum(data: &[u8]) -> String {
    hex(&Sha256::digest(data))
}

fn hex(sum: &[u8]) -> String {
    sum.iter().map(|b| format!("{b:02x}")).collect()
}

/// Compare the packages `old` and `new` (`.zip` or `.tar.gz`) and write the patch to `out`. The new
/// package is made out of it once to see that it works.
pub fn make(old: &Path, new: &Path, out: &Path) -> Result<()> {
    let files = package::large_files(old, LARGE).with_context(|| old.display().to_string())?;
    let new = package::as_tar(new).with_context(|| new.display().to_string())?;
    let text = files.iter().map(|f| f.1.as_slice()).collect::<Vec<_>>().concat();
    let steps = compare::compare(&text, &new);
    drop(text);
    let streams = [pack(&steps.list)?, pack(&steps.differences)?, pack(&steps.fresh)?];
    drop(steps);
    let old = files.iter().map(|(path, data)| Old { path: path.clone(), size: data.len() as u64, sha256: sum(data) }).collect();
    let head = Head { old, size: new.len() as u64, sha256: sum(&new), streams: streams.each_ref().map(|s| s.len() as u64) };
    let head = serde_json::to_vec(&head)?;
    let mut file = std::fs::File::create(out).with_context(|| out.display().to_string())?;
    file.write_all(MAGIC)?;
    file.write_all(&u32::try_from(head.len())?.to_le_bytes())?;
    for part in [&head, &streams[0], &streams[1], &streams[2]] {
        file.write_all(part)?;
    }
    drop(file);
    let mut made = Vec::with_capacity(new.len());
    let mut open = |path: &str| -> std::io::Result<Box<dyn Source>> {
        let found = files.iter().find(|f| f.0 == path).ok_or(std::io::ErrorKind::NotFound)?;
        Ok(Box::new(std::io::Cursor::new(found.1.clone())))
    };
    apply::build(out, &mut open, &mut made)?;
    ensure!(made == new, "the patch makes something else");
    Ok(())
}

fn pack(data: &[u8]) -> Result<Vec<u8>> {
    let mut options = Lzma2Options::with_preset(6);
    options.lzma_options.dict_size = DICTIONARY;
    let mut w = Lzma2Writer::new(Vec::new(), options);
    w.write_all(data)?;
    Ok(w.finish()?)
}

//! `.lib` archives of the GOG Gold Edition (`game.lib`, `gfx.lib`): the Gold
//! Edition keeps Config/GameData/Menu/Script/Txt and part of Gfx in them,
//! where the History Edition ships loose files. Layout ported from Settlers.ts
//! (MIT, see NOTICE.md): the last 4 bytes point at a header of six u32
//! (length, unknown, path-name bytes, path count, file-name bytes, file
//! count), followed by NUL-terminated path names, file names and one 24-byte
//! entry per file (offset, stored length, unpacked length, u16 path index,
//! u16 unknown, u32 compressed flag, u32 checksum). Compressed entries use the
//! same LZ+Huffman coding as map chunks. All integers little-endian.

use crate::{Error, Result, compress};
use std::path::Path;

pub struct Entry {
    /// Path inside the archive with `/` separators, e.g. `Menu/GUISetRomans.DAT`.
    pub name: String,
    offset: usize,
    len: usize,
    unpacked: usize,
    compressed: bool,
}

pub struct LibArchive {
    data: Vec<u8>,
    pub entries: Vec<Entry>,
}

fn u32_at(d: &[u8], p: usize) -> Result<usize> {
    d.get(p..p + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
        .ok_or(Error::Eof(p))
}

fn names(d: &[u8], mut p: usize, n: usize) -> Result<(Vec<String>, usize)> {
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        let end = d[p.min(d.len())..]
            .iter()
            .position(|&b| b == 0)
            .ok_or(Error::Eof(p))?
            + p;
        out.push(d[p..end].iter().map(|&b| b as char).collect());
        p = end + 1;
    }
    Ok((out, p))
}

impl LibArchive {
    pub fn open(path: &Path) -> Result<Self> {
        let data = std::fs::read(path).map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(data)
    }

    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < 28 {
            return Err(Error::Invalid("lib: too short".into()));
        }
        let h = u32_at(&data, data.len() - 4)?;
        let path_bytes = u32_at(&data, h + 8)?;
        let path_count = u32_at(&data, h + 12)?;
        let file_bytes = u32_at(&data, h + 16)?;
        let file_count = u32_at(&data, h + 20)?;
        let paths_at = h + 24;
        let (paths, _) = names(&data, paths_at, path_count)?;
        let (files, _) = names(&data, paths_at + path_bytes, file_count)?;
        let info = paths_at + path_bytes + file_bytes;
        let mut entries = Vec::with_capacity(file_count);
        for (i, f) in files.into_iter().enumerate() {
            let e = info + i * 24;
            let offset = u32_at(&data, e)?;
            let len = u32_at(&data, e + 4)?;
            let unpacked = u32_at(&data, e + 8)?;
            let pi = data.get(e + 12..e + 14).ok_or(Error::Eof(e))?;
            let pi = u16::from_le_bytes([pi[0], pi[1]]) as usize;
            let compressed = u32_at(&data, e + 16)? == 1;
            let dir = paths
                .get(pi)
                .ok_or_else(|| Error::Invalid(format!("lib: path index {pi}")))?
                .replace('\\', "/");
            let dir = dir.trim_matches('/');
            if offset + len > data.len() {
                return Err(Error::Invalid(format!("lib: entry {f} out of range")));
            }
            entries.push(Entry {
                name: if dir.is_empty() { f } else { format!("{dir}/{f}") },
                offset,
                len,
                unpacked,
                compressed,
            });
        }
        Ok(LibArchive { data, entries })
    }

    pub fn read(&self, e: &Entry) -> Result<Vec<u8>> {
        let raw = &self.data[e.offset..e.offset + e.len];
        if e.compressed {
            compress::decompress(raw, e.unpacked)
        } else {
            Ok(raw.to_vec())
        }
    }
}

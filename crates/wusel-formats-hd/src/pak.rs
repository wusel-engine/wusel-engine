//! The `.pak` files: ordinary zip archives, one picture per entry, named by
//! picture number (`17.png`, `36.dds`). Entries are stored or deflated.

use crate::{Error, Result, dds::Dds, picture::Picture};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

/// Largest unpacked entry accepted (the largest in use has 12 MB).
const MAX_ENTRY: u64 = 256 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// File name without folder, e.g. `17.png`.
    pub name: String,
    pub size: u64,
    packed: u64,
    deflated: bool,
    /// Where its local header starts.
    at: u64,
}

pub struct Pak {
    pub path: PathBuf,
    /// By picture number.
    pub pictures: BTreeMap<u32, Entry>,
    /// Entries whose name is not a number.
    pub others: Vec<Entry>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u16_at(b, at)? as u32 | (u16_at(b, at + 2)? as u32) << 16)
}

/// Find the directory: its position, length and number of entries.
fn directory(tail: &[u8]) -> Option<(u64, usize, usize)> {
    let at = (0..tail.len().checked_sub(21)?).rev().find(|&i| tail[i..].starts_with(b"PK\x05\x06"))?;
    let entries = u16_at(tail, at + 10)?;
    let (length, start) = (u32_at(tail, at + 12)?, u32_at(tail, at + 16)?);
    // 0xFFFF…: the 64-bit variant, not in use here
    (entries != u16::MAX && start != u32::MAX).then_some((start as u64, length as usize, entries as usize))
}

fn entries(dir: &[u8], count: usize) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    let mut at = 0;
    for _ in 0..count {
        if dir.get(at..at + 4)? != b"PK\x01\x02" {
            return None;
        }
        let (flags, method) = (u16_at(dir, at + 8)?, u16_at(dir, at + 10)?);
        let (packed, size) = (u32_at(dir, at + 20)?, u32_at(dir, at + 24)?);
        let name_len = u16_at(dir, at + 28)? as usize;
        let more = u16_at(dir, at + 30)? as usize + u16_at(dir, at + 32)? as usize;
        let name = String::from_utf8_lossy(dir.get(at + 46..at + 46 + name_len)?).into_owned();
        let usable = flags & 1 == 0 && (method == 0 || method == 8) && size as u64 <= MAX_ENTRY;
        if usable && !name.ends_with('/') {
            out.push(Entry {
                name: name.rsplit(['/', '\\']).next().unwrap_or("").to_string(),
                size: size as u64,
                packed: packed as u64,
                deflated: method == 8,
                at: u32_at(dir, at + 42)? as u64,
            });
        }
        at += 46 + name_len + more;
    }
    Some(out)
}

impl Pak {
    /// Read the directory only.
    pub fn open(path: &Path) -> Result<Self> {
        let io = |source| Error::Io {
            path: path.to_owned(),
            source,
        };
        let bad = || Error::Invalid(format!("{} is not a usable zip file", path.display()));
        let mut f = File::open(path).map_err(io)?;
        let len = f.metadata().map_err(io)?.len();
        // the directory's own position record is at the end, before a comment
        // of at most 64 KB
        let tail_at = len.saturating_sub(22 + 65535);
        let tail = read_at(&mut f, tail_at, (len - tail_at) as usize).map_err(io)?;
        let (start, length, count) = directory(&tail).ok_or_else(bad)?;
        if start + length as u64 > len {
            return Err(bad());
        }
        let dir = read_at(&mut f, start, length).map_err(io)?;
        let mut pak = Self {
            path: path.to_owned(),
            pictures: BTreeMap::new(),
            others: Vec::new(),
        };
        for e in entries(&dir, count).ok_or_else(bad)? {
            match e.name.split_once('.').and_then(|(n, _)| n.parse().ok()) {
                Some(n) => {
                    pak.pictures.insert(n, e);
                }
                None => pak.others.push(e),
            }
        }
        Ok(pak)
    }

    /// The bytes of one entry.
    pub fn read(&self, e: &Entry) -> Result<Vec<u8>> {
        let io = |source| Error::Io {
            path: self.path.clone(),
            source,
        };
        let bad = || Error::Invalid(format!("{}: entry {} is damaged", self.path.display(), e.name));
        let mut f = File::open(&self.path).map_err(io)?;
        let len = f.metadata().map_err(io)?.len();
        let head = read_at(&mut f, e.at, 30).map_err(io)?;
        if !head.starts_with(b"PK\x03\x04") {
            return Err(bad());
        }
        let names = u16_at(&head, 26).unwrap_or(0) as u64 + u16_at(&head, 28).unwrap_or(0) as u64;
        let start = e.at + 30 + names;
        if start + e.packed > len {
            return Err(bad());
        }
        let data = read_at(&mut f, start, e.packed as usize).map_err(io)?;
        let data = if e.deflated {
            miniz_oxide::inflate::decompress_to_vec_with_limit(&data, e.size as usize).map_err(|_| bad())?
        } else {
            data
        };
        if data.len() as u64 != e.size {
            return Err(bad());
        }
        Ok(data)
    }

    /// Decode picture `number` (PNG or DDS), `None` if the archive lacks it.
    pub fn picture(&self, number: u32) -> Result<Option<Picture>> {
        let Some(e) = self.pictures.get(&number) else {
            return Ok(None);
        };
        decode(&e.name, self.read(e)?).map(Some)
    }
}

/// Decode a file by the ending of its name.
pub fn decode(name: &str, data: Vec<u8>) -> Result<Picture> {
    match name.rsplit('.').next().map(str::to_ascii_lowercase).as_deref() {
        Some("png") => Picture::from_png(&data),
        Some("dds") => Ok(Dds::parse(data)?.decode()),
        _ => Err(Error::Invalid(format!("{name}: unknown kind of picture"))),
    }
}

fn read_at(f: &mut File, at: u64, len: usize) -> std::io::Result<Vec<u8>> {
    f.seek(SeekFrom::Start(at))?;
    let mut out = Vec::new();
    f.take(len as u64).read_to_end(&mut out)?;
    if out.len() < len {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A zip file with stored (even) and deflated (odd) entries.
    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut dir) = (Vec::new(), Vec::new());
        for (i, (name, data)) in files.iter().enumerate() {
            let method = if i % 2 == 1 { 8u16 } else { 0 };
            let packed = if method == 8 { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
            let mut common = vec![20, 0, 0, 0];
            common.extend(method.to_le_bytes());
            common.extend([0; 8]); // time, date, checksum
            common.extend((packed.len() as u32).to_le_bytes());
            common.extend((data.len() as u32).to_le_bytes());
            common.extend((name.len() as u16).to_le_bytes());
            common.extend([0, 0]);
            dir.extend(b"PK\x01\x02\x14\x00");
            dir.extend(&common);
            dir.extend([0; 10]);
            dir.extend((out.len() as u32).to_le_bytes());
            dir.extend(name.as_bytes());
            out.extend(b"PK\x03\x04");
            out.extend(&common);
            out.extend(name.as_bytes());
            out.extend(&packed);
        }
        let start = out.len() as u32;
        out.extend(&dir);
        out.extend(b"PK\x05\x06\0\0\0\0");
        out.extend([(files.len() as u16).to_le_bytes(); 2].concat());
        out.extend((dir.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([2, 0, b'h', b'i']); // a comment
        out
    }

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            Self(std::env::temp_dir().join(format!("wusel-hd-{name}-{}.pak", std::process::id())))
        }

        fn open(&self, data: &[u8]) -> Result<Pak> {
            std::fs::write(&self.0, data).unwrap();
            Pak::open(&self.0)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    #[test]
    fn reads_stored_and_deflated_pictures() {
        let mut p = Picture::new(3, 2);
        p.set_pixel(2, 1, [4, 3, 2, 1]);
        let png = p.to_png().unwrap();
        let t = Temp::new("read");
        let pak = t.open(&zip(&[("4.png", &png), ("x/17.png", &png), ("notes.txt", b"hello"), ("5.txt", b"")])).unwrap();
        assert_eq!(pak.pictures.keys().copied().collect::<Vec<_>>(), [4, 5, 17]);
        assert_eq!(pak.picture(4).unwrap().unwrap(), p);
        assert_eq!(pak.picture(17).unwrap().unwrap(), p);
        assert!(pak.picture(18).unwrap().is_none());
        assert!(pak.picture(5).is_err());
        assert_eq!(pak.read(&pak.others[0]).unwrap(), b"hello");
    }

    #[test]
    fn damaged_archives_do_not_panic() {
        let whole = zip(&[("1.png", b"not a picture"), ("2.png", b"neither is this one")]);
        let t = Temp::new("bad");
        for n in 0..whole.len() - 2 {
            assert!(t.open(&whole[..n]).is_err(), "cut at {n}");
        }
        for i in 0..whole.len() {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut bad = whole.clone();
                bad[i] = v;
                if let Ok(pak) = t.open(&bad) {
                    for e in pak.pictures.values().chain(&pak.others) {
                        let _ = pak.read(e);
                    }
                    assert!(pak.picture(1).is_err() || !pak.pictures.contains_key(&1));
                }
            }
        }
    }
}

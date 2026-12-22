// SPDX-License-Identifier: GPL-3.0-or-later

//! The archive `SPAx.PA` with all pictures and more. Entries are numbered
//! from 1 and carry no type: the number says what an entry is.

use crate::{
    Error, Result,
    animation::Animations,
    invalid,
    palette::Palette,
    picture::{self, Picture},
    reader::Reader,
    sound::Sound,
};
use std::path::Path;

/// First bytes of an archive that is packed as a whole (DOS releases).
const PACKED: &[u8; 4] = b"TPWM";
const HEADER: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Picture(picture::Kind),
    Palette,
    Animations,
    Sound,
    /// Music in the XMI format of old sound drivers. It is not decoded: the
    /// files of [`crate::sound::Music`] hold the same pieces.
    Music,
}

/// What an entry with this number holds, if there is one.
pub fn kind(number: usize) -> Option<Kind> {
    Some(match number {
        2 => Kind::Animations,
        3 | 3997 | 3998 => Kind::Palette,
        1 | 5..=57 | 260..=309 | 600..=603 | 660..=677 | 870..=1187 | 1750..=1805
        | 3880..=3882 => Kind::Picture(picture::Kind::Solid),
        60..=256 => Kind::Picture(picture::Kind::Mask),
        4 | 1500..=1693 => Kind::Picture(picture::Kind::Shadow),
        321..=521 | 610..=645 | 750..=853 | 1250..=1443 | 1850..=2390 | 2500..=3040
        | 3150..=3779 | 3999 => Kind::Picture(picture::Kind::Sprite),
        3901..=3989 => Kind::Sound,
        3990..=3994 => Kind::Music,
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct Archive {
    data: Vec<u8>,
    /// Offset and size; the first one belongs to entry 1.
    index: Vec<(usize, usize)>,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(crate::read_file(path)?)
    }

    /// Reads the table of entries; unpacks a packed archive first.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let data = if data.starts_with(PACKED) { unpack(&data)? } else { data };
        let mut r = Reader::new(&data);
        if r.u32()? as usize != data.len() {
            return invalid("not an archive, or a part of it is missing");
        }
        let count = r.u32()? as usize;
        if count > r.remaining() / 8 {
            return Err(Error::Eof(data.len()));
        }
        let mut index = Vec::with_capacity(count);
        for number in 1..=count {
            let (size, offset) = (r.u32()? as usize, r.u32()? as usize);
            let end = offset.checked_add(size);
            let fits = offset >= HEADER + count * 8 && end.is_some_and(|e| e <= data.len());
            if size > 0 && !fits {
                return invalid(format!("entry {number} lies outside the archive"));
            }
            index.push((offset, size));
        }
        Ok(Self { data, index })
    }

    /// The highest number of an entry.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    pub fn is_empty(&self) -> bool {
        self.index.is_empty()
    }

    /// The bytes of an entry, `None` if there is none with this number.
    pub fn entry(&self, number: usize) -> Option<&[u8]> {
        let &(offset, size) = self.index.get(number.checked_sub(1)?)?;
        (size > 0).then(|| &self.data[offset..offset + size])
    }

    /// Numbers of all entries that are not empty.
    pub fn numbers(&self) -> impl Iterator<Item = usize> + '_ {
        (1..=self.len()).filter(|&n| self.entry(n).is_some())
    }

    fn read<T>(
        &self,
        number: usize,
        what: &str,
        parse: impl FnOnce(&[u8]) -> Option<Result<T>>,
    ) -> Result<T> {
        let data = self
            .entry(number)
            .ok_or_else(|| Error::Invalid(format!("there is no entry {number}")))?;
        parse(data)
            .unwrap_or_else(|| invalid(format!("not a {what}")))
            .map_err(|e| Error::Invalid(format!("entry {number}: {e}")))
    }

    pub fn picture(&self, number: usize) -> Result<Picture> {
        self.read(number, "picture", |data| match kind(number) {
            Some(Kind::Picture(kind)) => Some(Picture::parse(kind, data)),
            _ => None,
        })
    }

    /// See [`crate::content::palette`].
    pub fn palette(&self, number: usize) -> Result<Palette> {
        self.read(number, "palette", |data| {
            (kind(number) == Some(Kind::Palette)).then(|| Palette::parse(data))
        })
    }

    pub fn animations(&self) -> Result<Animations> {
        self.read(2, "table of animations", |data| Some(Animations::parse(data)))
    }

    /// The archive's copy of a sound. Those in the folder `snd` are better.
    pub fn sound(&self, sound: usize) -> Result<Sound> {
        let number = sound.saturating_add(3900);
        self.read(number, "sound", |data| {
            (kind(number) == Some(Kind::Sound)).then(|| Ok(Sound::from_archive(sound, data)))
        })
    }
}

/// Unpacks the whole-file compression of the DOS releases: groups of eight
/// items, each a byte or a reference to earlier data, after a byte that says
/// which is which (highest bit first).
pub fn unpack(data: &[u8]) -> Result<Vec<u8>> {
    let mut r = Reader::new(data);
    if r.bytes(4)? != PACKED {
        return invalid("not a packed file");
    }
    let size = r.u32()? as usize;
    // two bytes give at most 18
    if size > r.remaining().saturating_mul(9) {
        return invalid(format!("{size} bytes cannot be packed in {}", r.remaining()));
    }
    let mut out = Vec::with_capacity(size);
    while out.len() < size {
        let flags = r.u8()?;
        for item in 0..8 {
            if out.len() == size {
                break;
            }
            if flags << item & 0x80 == 0 {
                out.push(r.u8()?);
                continue;
            }
            let (a, b) = (r.u8()? as usize, r.u8()? as usize);
            let (count, back) = ((a & 15) + 3, (a >> 4) << 8 | b);
            if back == 0 || back > out.len() || out.len() + count > size {
                return invalid("bad reference in a packed file");
            }
            // the copy may overlap what it writes
            for _ in 0..count {
                out.push(out[out.len() - back]);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An archive with these entries, for tests.
    pub(crate) fn build(entries: &[(usize, Vec<u8>)]) -> Vec<u8> {
        let count = entries.iter().map(|e| e.0).max().unwrap_or(0);
        let mut index = vec![(0u32, 0u32); count];
        let mut body: Vec<u8> = Vec::new();
        for (number, data) in entries {
            let offset = HEADER + count * 8 + body.len();
            index[number - 1] = (data.len() as u32, offset as u32);
            body.extend(data);
        }
        let mut out = ((HEADER + count * 8 + body.len()) as u32).to_le_bytes().to_vec();
        out.extend((count as u32).to_le_bytes());
        for (size, offset) in index {
            out.extend(size.to_le_bytes());
            out.extend(offset.to_le_bytes());
        }
        out.extend(body);
        out
    }

    fn sample() -> Vec<u8> {
        let solid = vec![1, 0, 2, 0, 1, 0, 0, 0, 0, 0, 7, 8];
        build(&[(1, solid), (3, vec![9; 768]), (4, vec![0; 10])])
    }

    /// Only literals.
    fn pack(data: &[u8]) -> Vec<u8> {
        let mut out = PACKED.to_vec();
        out.extend((data.len() as u32).to_le_bytes());
        for group in data.chunks(8) {
            out.push(0);
            out.extend(group);
        }
        out
    }

    #[test]
    fn entries() {
        let a = Archive::parse(sample()).unwrap();
        assert_eq!(a.numbers().collect::<Vec<_>>(), [1, 3, 4]);
        assert_eq!(a.picture(1).unwrap().pixels, [Some(7), Some(8)]);
        assert_eq!(a.palette(3).unwrap().colors[255], [9; 3]);
        assert!(a.picture(4).unwrap().pixels.is_empty());
        assert!(a.entry(0).is_none() && a.entry(2).is_none() && a.entry(5).is_none());
        for wrong in [a.picture(0), a.picture(2), a.picture(3), a.picture(usize::MAX)] {
            assert!(wrong.is_err());
        }
        assert!(a.palette(1).is_err() && a.animations().is_err());
        assert!(a.sound(1).is_err() && a.sound(usize::MAX).is_err());
    }

    #[test]
    fn damaged() {
        let f = sample();
        for n in 0..f.len() {
            assert!(Archive::parse(f[..n].to_vec()).is_err(), "{n}");
        }
        for n in 0..40 {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut f = f.clone();
                f[n] = v;
                if let Ok(a) = Archive::parse(f) {
                    a.numbers().for_each(|n| drop(a.picture(n)));
                }
            }
        }
    }

    #[test]
    fn packed() {
        let a = Archive::parse(pack(&sample())).unwrap();
        assert_eq!(a.numbers().count(), 3);
        // "abc", then 5 bytes from 3 back, overlapping, then "d"
        let f = [&b"TPWM\x09\0\0\0"[..], &[0b0001_0000], b"abc", &[2, 3], b"d"].concat();
        assert_eq!(unpack(&f).unwrap(), b"abcabcabd");
        for n in 0..f.len() {
            assert!(unpack(&f[..n]).is_err(), "{n}");
        }
        for (at, value) in [(13, 0), (13, 4), (12, 15), (7, 0xFF)] {
            let mut f = f.clone();
            f[at] = value;
            assert!(unpack(&f).is_err(), "{at}");
        }
        // twelve bits of distance: 0x101 back
        let mut far: Vec<u8> = (0..=255).collect();
        far.push(77);
        let mut f = pack(&far);
        f[4..8].copy_from_slice(&260u32.to_le_bytes());
        let last = f.len() - 2;
        f[last] = 0x40;
        f.extend([0x10, 0x01]);
        assert_eq!(unpack(&f).unwrap()[256..], [77, 0, 1, 2]);
    }
}

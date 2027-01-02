// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Archives: `.LST`, `.DAT` with `.IDX`, `.BOB` and `.FNT` files, and the
//! entry types they share.

use crate::{
    Error, Map, Palette, Picture, Result,
    bob::Bob,
    font::Font,
    invalid,
    palette::PaletteAnim,
    reader::Reader,
    sound::Sound,
    text::{self, TEXT_ARCHIVE},
};
use std::path::{Path, PathBuf};

const LST_HEADER: u16 = 0x4E20;
const BOB_HEADER: u16 = 0x01F6;

#[derive(Debug, Clone)]
pub enum Item {
    Sound(Sound),
    Picture(Picture),
    Font(Font),
    Palette(Box<Palette>),
    Bob(Bob),
    Map(Box<Map>),
    Text(String),
    PaletteAnim(PaletteAnim),
}

impl Item {
    /// Reads the entry of type `kind` at the reader's position. Type 0 is an
    /// empty entry.
    pub fn read(kind: i16, r: &mut Reader) -> Result<Option<Self>> {
        Ok(Some(match kind {
            0 => return Ok(None),
            1 => {
                let len = r.u32()? as usize;
                Self::Sound(Sound::parse(r.bytes(len)?)?)
            }
            2 => Self::Picture(Picture::read_rle(r)?),
            3 => Self::Font(Font::read(r)?),
            4 => Self::Picture(Picture::read_player(r)?),
            5 => {
                if r.u16()? != 256 {
                    return invalid("palette without 256 colours");
                }
                Self::Palette(Box::new(Palette::read(r)?))
            }
            6 => Self::Bob(Bob::read(r)?),
            7 => Self::Picture(Picture::read_shadow(r)?),
            8 => Self::Map(Box::new(Map::read(r)?)),
            9 => Self::Text(text::decode(r.rest())),
            14 => Self::Picture(Picture::read_raw(r)?),
            15 => Self::PaletteAnim(PaletteAnim::read(r)?),
            _ => return invalid(format!("entry type {kind}")),
        }))
    }

    /// A short name of the type.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Sound(_) => "sound",
            Self::Picture(_) => "picture",
            Self::Font(_) => "font",
            Self::Palette(_) => "palette",
            Self::Bob(_) => "bob",
            Self::Map(_) => "map",
            Self::Text(_) => "text",
            Self::PaletteAnim(_) => "palette animation",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Entry {
    /// Only entries of `.IDX` files have a name.
    pub name: String,
    pub item: Option<Item>,
}

#[derive(Debug, Clone, Default)]
pub struct Archive {
    pub entries: Vec<Entry>,
}

impl Archive {
    /// Opens an `.LST`, `.BOB`, `.FNT`, `.IDX` or `.DAT` file. The last two
    /// belong together: the other one is looked for next to it.
    pub fn open(path: &Path) -> Result<Self> {
        let ext = path.extension().unwrap_or_default().to_ascii_lowercase();
        if ext == "dat" || ext == "idx" {
            let idx = crate::read_file(&sibling(path, "IDX"))?;
            return Self::parse_dat_idx(&crate::read_file(&sibling(path, "DAT"))?, &idx);
        }
        let data = crate::read_file(path)?;
        match data.first_chunk::<2>().map(|b| u16::from_le_bytes(*b)) {
            Some(LST_HEADER) => Self::parse_lst(&data),
            Some(TEXT_ARCHIVE) => Ok(Self::from_texts(text::parse(&data)?)),
            Some(BOB_HEADER) => Ok(Self::single(Item::Bob(Bob::parse(&data)?))),
            Some(3) if ext == "fnt" => Ok(Self::single(Item::Font(Font::parse(&data)?))),
            _ => invalid("not an archive"),
        }
    }

    pub fn parse_lst(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        if r.u16()? != LST_HEADER {
            return invalid("not an LST file");
        }
        let count = r.u32()?;
        let mut entries = Vec::new();
        for i in 0..count {
            let mut entry = Entry::default();
            if r.i16()? == 1 {
                let kind = r.i16()?;
                entry.item = Item::read(kind, &mut r).map_err(|e| in_entry(i, e))?;
            }
            entries.push(entry);
        }
        Ok(Self { entries })
    }

    /// Every entry has its own place: one that cannot be read keeps its name
    /// and the others can be used. An error only if nothing can be read.
    pub fn parse_dat_idx(dat: &[u8], idx: &[u8]) -> Result<Self> {
        let mut r = Reader::new(idx);
        let count = r.u32()?;
        let mut entries = Vec::new();
        let mut first = None;
        for i in 0..count {
            let name = r.bytes(16)?;
            let offset = r.u32()? as usize;
            r.bytes(6)?;
            let kind = r.i16()?;
            let mut d = Reader::at(dat, offset);
            let item = match d.i16() {
                Ok(k) if k == kind => Item::read(kind, &mut d),
                Ok(_) => invalid("types in IDX and DAT differ"),
                Err(e) => Err(e),
            };
            let item = item.unwrap_or_else(|e| {
                first.get_or_insert(in_entry(i, e));
                None
            });
            entries.push(Entry { name: text::fixed(name), item });
        }
        match first {
            Some(e) if entries.iter().all(|e| e.item.is_none()) => Err(e),
            _ => Ok(Self { entries }),
        }
    }

    fn single(item: Item) -> Self {
        Self {
            entries: vec![Entry {
                name: String::new(),
                item: Some(item),
            }],
        }
    }

    fn from_texts(texts: Vec<Option<String>>) -> Self {
        let entry = |t: Option<String>| Entry {
            name: String::new(),
            item: t.map(Item::Text),
        };
        Self {
            entries: texts.into_iter().map(entry).collect(),
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn item(&self, index: usize) -> Option<&Item> {
        self.entries.get(index)?.item.as_ref()
    }

    /// Number of the entry with this name. The two editions have the parts of
    /// `RESOURCE.DAT` in different places but under the same names.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    pub fn picture(&self, index: usize) -> Option<&Picture> {
        match self.item(index)? {
            Item::Picture(p) => Some(p),
            _ => None,
        }
    }

    pub fn picture_named(&self, name: &str) -> Option<&Picture> {
        self.picture(self.find(name)?)
    }

    pub fn font(&self, index: usize) -> Option<&Font> {
        match self.item(index)? {
            Item::Font(f) => Some(f),
            _ => None,
        }
    }

    pub fn font_named(&self, name: &str) -> Option<&Font> {
        self.font(self.find(name)?)
    }

    /// The font with this name, which ends with its height (`font11`). An
    /// edition in another language may call its fonts otherwise: then the one
    /// that is nearest in height.
    pub fn font_like(&self, name: &str) -> Option<&Font> {
        /// Nobody could read anything lower: it is damaged.
        const LOWEST: u8 = 5;
        self.font_named(name).or_else(|| {
            let height: u8 = name.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().ok()?;
            let fonts = (0..self.len()).filter_map(|i| self.font(i)).filter(|f| !f.unicode && f.height >= LOWEST);
            fonts.min_by_key(|f| f.height.abs_diff(height))
        })
    }

    /// The bob of a `.BOB` file.
    pub fn bob(&self) -> Option<&Bob> {
        match self.item(0)? {
            Item::Bob(b) => Some(b),
            _ => None,
        }
    }

    pub fn sound(&self, index: usize) -> Option<&Sound> {
        match self.item(index)? {
            Item::Sound(s) => Some(s),
            _ => None,
        }
    }

    pub fn text(&self, index: usize) -> Option<&str> {
        match self.item(index)? {
            Item::Text(t) => Some(t),
            _ => None,
        }
    }
}

fn in_entry(i: u32, e: Error) -> Error {
    Error::Invalid(format!("entry {i}: {e}"))
}

/// The file with another extension in the same folder, in any case.
fn sibling(path: &Path, ext: &str) -> PathBuf {
    let path = path.with_extension(ext);
    match (path.parent(), path.file_name().and_then(|n| n.to_str())) {
        (Some(dir), Some(name)) if !path.exists() => {
            let dir = if dir.as_os_str().is_empty() { Path::new(".") } else { dir };
            crate::resolve(dir, name)
        }
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(px: u8) -> Vec<u8> {
        let mut v = vec![1, 0, 1, 0, 0, 0, px, 0, 0, 0, 0, 1, 0, 1, 0];
        v.extend([0; 8]);
        v
    }

    #[test]
    fn lst() {
        let mut f = vec![0x20, 0x4E, 3, 0, 0, 0, 0, 0, 1, 0, 14, 0];
        f.extend(raw(9));
        f.extend([1, 0, 0, 0]);
        let a = Archive::parse_lst(&f).unwrap();
        assert_eq!(a.len(), 3);
        assert!(a.item(0).is_none() && a.item(2).is_none() && a.item(3).is_none());
        assert_eq!(a.picture(1).unwrap().pixels, [9]);
        for n in 0..f.len() {
            assert!(Archive::parse_lst(&f[..n]).is_err(), "{n}");
        }
        f[10] = 77;
        assert!(Archive::parse_lst(&f).is_err());
    }

    #[test]
    fn dat_idx() {
        let mut dat = vec![0xEE, 14, 0];
        dat.extend(raw(5));
        let mut idx = vec![1, 0, 0, 0];
        idx.extend(b"part_one\0\0\0\0\0\0\0\0");
        idx.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 14, 0]);
        let a = Archive::parse_dat_idx(&dat, &idx).unwrap();
        assert_eq!(a.picture_named("part_one").unwrap().pixels, [5]);
        assert!(a.picture_named("other").is_none());
        for n in 0..idx.len() {
            assert!(Archive::parse_dat_idx(&dat, &idx[..n]).is_err(), "{n}");
        }
        for n in 0..dat.len() {
            assert!(Archive::parse_dat_idx(&dat[..n], &idx).is_err(), "{n}");
        }
        idx[20..24].fill(0xFF);
        assert!(Archive::parse_dat_idx(&dat, &idx).is_err());
    }

    /// `RESOURCE.DAT` of an edition in another language.
    #[test]
    fn one_bad_entry_does_not_take_the_others() {
        let mut dat = vec![99, 0];
        dat.extend([14, 0]);
        dat.extend(raw(5));
        let mut idx = vec![3, 0, 0, 0];
        // a type nobody knows, a good one, and one of another type than in the DAT
        for (name, at, kind) in [(b"odd_part", 0, 99), (b"part_one", 2, 14), (b"part_two", 2, 3)] {
            idx.extend(name);
            idx.extend([0; 8]);
            idx.extend([at, 0, 0, 0, 0, 0, 0, 0, 0, 0, kind, 0]);
        }
        let a = Archive::parse_dat_idx(&dat, &idx).unwrap();
        assert_eq!((a.len(), a.find("odd_part"), a.find("part_two")), (3, Some(0), Some(2)));
        assert!(a.item(0).is_none() && a.item(2).is_none());
        assert_eq!(a.picture_named("part_one").unwrap().pixels, [5]);
    }

    #[test]
    fn fonts_with_other_names() {
        let font = |name: &str, height, unicode| Entry {
            name: name.into(),
            item: Some(Item::Font(Font { width: 8, height, glyphs: Vec::new(), unicode })),
        };
        let height = |a: &Archive, name: &str| a.font_like(name).map(|f| f.height);
        let mut a = Archive { entries: vec![font("big", 15, false), font("small", 8, false), font("mid", 11, false), font("new", 14, true)] };
        assert_eq!(["font09", "font11", "font14"].map(|n| height(&a, n)), [Some(8), Some(11), Some(15)]);
        a.entries.push(font("font09", 20, false));
        assert_eq!(height(&a, "font09"), Some(20), "its name counts first");
        assert_eq!(height(&a, "other"), None);
        let damaged = Archive { entries: vec![font("a", 0, false), font("b", 1, false), font("c", 30, false)] };
        assert_eq!(height(&damaged, "font09"), Some(30));
        assert_eq!(height(&Archive::default(), "font09"), None);
    }
}

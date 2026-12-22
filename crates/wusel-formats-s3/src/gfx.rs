// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see LICENSE-JSETTLERS.

//! Graphics files `Siedler3_NN.<colour masks>.dat`.
//!
//! A 96-byte header points to six tables. Each table has a type and the
//! positions of its entries:
//! - *settlers*: sequences of up to 255 pictures (settlers, animals, buildings,
//!   objects); *player* and *shadow* tables hold the matching layers,
//! - *landscape* and *gui*: one picture per entry.
//!
//! The header ends with one more table, empty in the files with pictures: the
//! texts of the game in eight languages (files 07, 08, 09, 99). JSettlers
//! takes the empty table for a fixed signature and does not read these files.
//!
//! The layer tables may be shorter than the settler table. Which layer
//! belongs to which sequence is not stored in the file; the rules in
//! [`shadow_entry`] and [`align_shadows`] say it.

use crate::{
    Error, Result,
    color::ColorFormat,
    invalid,
    picture::{self, LayeredPicture, Picture, Storage},
    read_file,
    reader::Reader,
    version::{FileMapping, Hashes},
};
use std::path::Path;

const START_1: [u8; 33] = [
    0x04, 0x13, 0x04, 0, 0x0c, 0, 0, 0, 0, 0, 0, 0, 0x54, 0, 0, 0, 0x20, 0, 0, 0, 0x40, 0, 0, 0, 0,
    0, 0, 0, 0x10, 0, 0, 0, 0,
];
const START_2: [u8; 10] = [0, 0, 0x1f, 0, 0, 0, 0, 0, 0, 0];
const TEXTS: u32 = 0x1904;
const SEQUENCE_START: [u8; 7] = [0x02, 0x14, 0, 0, 0x08, 0, 0];

const TABLES: usize = 6;
const SETTLERS: u32 = 0x106;
const PLAYER: u32 = 0x3112;
const LANDSCAPE: u32 = 0x2412;
const SHADOWS: u32 = 0x5982;
const GUI: u32 = 0x11306;

/// Language of the texts in files 07, 08, 09 and 99, in the files' order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
    Italian,
    French,
    Polish,
    Spanish,
    Korean,
    Japanese,
}

impl Language {
    pub const ALL: [Self; 8] = [
        Self::German,
        Self::English,
        Self::Italian,
        Self::French,
        Self::Polish,
        Self::Spanish,
        Self::Korean,
        Self::Japanese,
    ];

    /// Windows code page of the language's texts.
    pub fn code_page(self) -> u16 {
        match self {
            Self::Polish => 1250,
            Self::Korean => 949,
            Self::Japanese => 932,
            _ => 1252,
        }
    }
}

/// One graphics file. Sequence and picture numbers are those of the Gold
/// Edition; see [`DatFile::with_mapping`] for the demos.
pub struct DatFile {
    data: Vec<u8>,
    format: ColorFormat,
    number: Option<u8>,
    mapping: Option<&'static FileMapping>,
    settlers: Vec<u32>,
    player: Vec<Option<u32>>,
    shadows: Vec<Option<u32>>,
    /// `shadows` has the settler sequences' numbers.
    shadows_aligned: bool,
    landscape: Vec<u32>,
    gui: Vec<u32>,
    unknown: Vec<(u32, usize)>,
    /// All texts of the first language, then of the second ...
    texts: Vec<u32>,
    languages: usize,
}

/// File number from a name like `Siedler3_13.f8007e01f.dat`.
pub fn file_number(path: &Path) -> Option<u8> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    let rest = name.strip_prefix("siedler3_")?;
    rest.split('.').next()?.parse().ok()
}

impl DatFile {
    /// Opens a file; its number (needed for some shadows) is taken from its name.
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(read_file(path)?, file_number(path))
    }

    pub fn parse(data: Vec<u8>, number: Option<u8>) -> Result<Self> {
        let mut r = Reader::new(&data);
        r.expect(&START_1)?;
        let format = ColorFormat::from_signature(r.bytes(5)?)?;
        r.expect(&START_2)?;
        let length = r.u32()? as usize;
        if length != data.len() {
            return invalid(format!(
                "file is {} bytes long but its header says {length}",
                data.len()
            ));
        }
        r.u32()?; // unknown
        let mut starts = [0; TABLES];
        for s in &mut starts {
            *s = r.u32()? as usize;
        }
        r.u32()?; // unknown
        r.expect(&TEXTS.to_le_bytes())?;
        let bytes = r.u32()? as usize;
        let (texts, languages) = (r.u16()? as usize, r.u16()? as usize);
        if bytes != texts * languages * 4 + 12 || texts * languages > r.remaining() / 4 {
            return invalid(format!(
                "{texts} texts in {languages} languages do not fit {bytes} bytes"
            ));
        }
        let texts = (0..texts * languages)
            .map(|_| r.u32())
            .collect::<Result<_>>()?;

        let mut settlers = Vec::new();
        let mut player = Vec::new();
        let mut shadows = Vec::new();
        let mut landscape = Vec::new();
        let mut gui = Vec::new();
        let mut unknown = Vec::new();
        for start in starts {
            let (kind, pointers) = Reader::at(&data, start).pointer_table()?;
            match kind {
                SETTLERS => settlers = pointers,
                PLAYER => player = pointers,
                SHADOWS => shadows = pointers,
                LANDSCAPE => landscape = pointers,
                GUI => gui = pointers,
                _ if pointers.is_empty() => {}
                _ => unknown.push((kind, pointers.len())),
            }
        }
        let player = align_player(settlers.len(), &optional(&player));
        let shadows = optional(&shadows);
        let entry = shadow_entry(number, settlers.len(), shadows.len());
        let shadows_aligned = entry.is_some();
        let shadows = match entry {
            Some(entry) => (0..settlers.len())
                .map(|i| shadows.get(entry(i)?).copied()?)
                .collect(),
            None => align_shadows(settlers.len(), &shadows),
        };
        Ok(Self {
            data,
            format,
            number,
            mapping: None,
            settlers,
            player,
            shadows,
            shadows_aligned,
            landscape,
            gui,
            unknown,
            texts,
            languages,
        })
    }

    /// Translates Gold Edition numbers for another edition.
    pub fn with_mapping(mut self, mapping: Option<&'static FileMapping>) -> Self {
        self.mapping = mapping;
        self
    }

    pub fn format(&self) -> ColorFormat {
        self.format
    }

    pub fn number(&self) -> Option<u8> {
        self.number
    }

    /// Tables JSettlers does not know: (type, number of entries). Files x5
    /// have one of type `0x21702`.
    pub fn unknown_tables(&self) -> &[(u32, usize)] {
        &self.unknown
    }

    pub fn settler_count(&self) -> usize {
        self.mapping
            .map_or(self.settlers.len(), |m| m.settler_count())
    }

    pub fn landscape_count(&self) -> usize {
        self.landscape.len()
    }

    pub fn gui_count(&self) -> usize {
        self.mapping.map_or(self.gui.len(), |m| m.gui_count())
    }

    fn map_settler(&self, sequence: usize) -> Option<usize> {
        self.mapping.map_or(Some(sequence), |m| m.settler(sequence))
    }

    /// Positions of the pictures of a sequence.
    fn frames(&self, start: u32) -> Result<Vec<usize>> {
        let mut r = Reader::at(&self.data, start as usize);
        r.expect(&SEQUENCE_START)?;
        let count = r.u8()?;
        (0..count)
            .map(|_| Ok(start as usize + r.u32()? as usize))
            .collect()
    }

    fn settler_frames(&self, sequence: usize) -> Result<Vec<usize>> {
        let start = self
            .map_settler(sequence)
            .and_then(|i| self.settlers.get(i))
            .ok_or_else(|| Error::NotFound(format!("settler sequence {sequence}")))?;
        self.frames(*start)
    }

    fn player_start(&self, sequence: usize) -> Option<u32> {
        *self.player.get(self.map_settler(sequence)?)?
    }

    fn shadow_start(&self, sequence: usize) -> Option<u32> {
        let sequence = if self.shadows_aligned {
            sequence
        } else {
            shadow_sequence(self.number, sequence)?
        };
        *self.shadows.get(self.map_settler(sequence)?)?
    }

    /// Whether the sequence has (player-colour, shadow) layers.
    pub fn layers(&self, sequence: usize) -> (bool, bool) {
        (
            self.player_start(sequence).is_some(),
            self.shadow_start(sequence).is_some(),
        )
    }

    /// Number of pictures of a settler sequence.
    pub fn frame_count(&self, sequence: usize) -> Result<usize> {
        Ok(self.settler_frames(sequence)?.len())
    }

    /// One picture of a settler sequence with its layers.
    pub fn settler(&self, sequence: usize, frame: usize) -> Result<LayeredPicture> {
        let pos = *self.settler_frames(sequence)?.get(frame).ok_or_else(|| {
            Error::NotFound(format!("picture {frame} of settler sequence {sequence}"))
        })?;
        let layer = |start: Option<u32>, storage| -> Result<Option<Picture>> {
            let Some(start) = start else { return Ok(None) };
            let Some(&pos) = self.frames(start)?.get(frame) else {
                return Ok(None); // layers may have fewer pictures
            };
            picture::read(&self.data, pos, storage).map(Some)
        };
        Ok(LayeredPicture {
            picture: picture::read(&self.data, pos, Storage::Settler(self.format))?,
            player: layer(self.player_start(sequence), Storage::Player)?,
            shadow: layer(self.shadow_start(sequence), Storage::Shadow)?,
        })
    }

    /// All pictures of a settler sequence.
    pub fn sequence(&self, sequence: usize) -> Result<Vec<LayeredPicture>> {
        (0..self.frame_count(sequence)?)
            .map(|frame| self.settler(sequence, frame))
            .collect()
    }

    /// A ground texture; see [`crate::contents::landscape`].
    pub fn landscape(&self, index: usize) -> Result<Picture> {
        let pos = self
            .landscape
            .get(index)
            .ok_or_else(|| Error::NotFound(format!("landscape picture {index}")))?;
        picture::read(&self.data, *pos as usize, Storage::Landscape(self.format))
    }

    /// A user interface picture.
    pub fn gui(&self, index: usize) -> Result<Picture> {
        let pos = self
            .mapping
            .map_or(Some(index), |m| m.gui(index))
            .and_then(|i| self.gui.get(i))
            .ok_or_else(|| Error::NotFound(format!("interface picture {index}")))?;
        picture::read(&self.data, *pos as usize, Storage::Gui(self.format))
    }

    /// Number of texts in each language.
    pub fn text_count(&self) -> usize {
        self.texts.len() / self.languages.max(1)
    }

    /// A text as stored, see [`Language::code_page`].
    pub fn text(&self, language: Language, index: usize) -> Result<&[u8]> {
        let missing = || Error::NotFound(format!("text {index} in {language:?}"));
        if index >= self.text_count() || language as usize >= self.languages {
            return Err(missing());
        }
        let start = self
            .texts
            .get(language as usize * self.text_count() + index);
        let start = *start.ok_or_else(missing)? as usize;
        let rest = self.data.get(start..).ok_or(Error::Eof(start))?;
        let end = rest.iter().position(|&b| b == 0);
        Ok(&rest[..end.ok_or(Error::Eof(self.data.len()))?])
    }

    /// Hashes of the first picture of every settler sequence.
    pub fn settler_hashes(&self) -> Hashes {
        let first = |start: &u32| {
            let pos = *self.frames(*start).ok()?.first()?;
            let picture = picture::read(&self.data, pos, Storage::Settler(self.format));
            Some(picture.ok()?.hash())
        };
        Hashes(self.settlers.iter().filter_map(first).collect())
    }

    /// Hashes of all interface pictures; unreadable ones count as one
    /// transparent pixel.
    pub fn gui_hashes(&self) -> Hashes {
        let hash = |&pos: &u32| {
            picture::read(&self.data, pos as usize, Storage::Gui(self.format)).map_or_else(
                |_| crate::version::hash_values([0].into_iter()),
                |p| p.hash(),
            )
        };
        Hashes(self.gui.iter().map(hash).collect())
    }
}

/// Negative positions mean "none".
fn optional(pointers: &[u32]) -> Vec<Option<u32>> {
    pointers
        .iter()
        .map(|&p| (p <= i32::MAX as u32).then_some(p))
        .collect()
}

/// A short player-colour table belongs to the last settler sequences.
fn align_player(settlers: usize, player: &[Option<u32>]) -> Vec<Option<u32>> {
    let mut out = vec![None; settlers.saturating_sub(player.len())];
    out.extend_from_slice(player);
    out
}

/// JSettlers' assignment of shadows to settler sequences, for files with other
/// table sizes than those in [`shadow_entry`]. The special cases are told apart
/// by the table sizes; [`shadow_sequence`] comes on top.
fn align_shadows(settlers: usize, shadows: &[Option<u32>]) -> Vec<Option<u32>> {
    let missing = settlers.saturating_sub(shadows.len());
    let mut out = shadows.to_vec();
    if missing == 7 || missing == 8 {
        out = vec![None; missing];
        out.extend_from_slice(shadows);
    } else {
        out.resize(settlers.max(shadows.len()), None);
    }
    let get = |list: &[Option<u32>], i: usize| list.get(i).copied().flatten();
    let old = out.clone();
    // ships (file 36)
    if missing == 28 {
        for (to, from) in [(4, Some(1)), (6, None), (2, None)] {
            if let Some(s) = out.get_mut(to) {
                *s = from.and_then(|from| get(&old, from));
            }
        }
    }
    out
}

/// Which entry of the shadow table belongs to a settler sequence, for files
/// with the table sizes of the full game. `None` for others (the demos).
///
/// Shadows are stored in the order of their sequences, except that a group at
/// the start is often stored at the end; sequences without a shadow are left
/// out. This was read off the frame counts and picture sizes in the History
/// Edition. JSettlers' own rules (see [`align_shadows`]) give a number of
/// buildings, workers, soldiers, animals and ships a shadow that belongs to
/// another sequence.
fn shadow_entry(
    file: Option<u8>,
    settlers: usize,
    shadows: usize,
) -> Option<fn(usize) -> Option<usize>> {
    /// Workers: 13 sequences without player colour come after the others.
    fn rotated<const END: usize>(i: usize) -> Option<usize> {
        Some(match i {
            0..13 => i + END - 13,
            _ if i < END => i - 13,
            _ => i,
        })
    }
    Some(match (file?, settlers, shadows) {
        // objects; without shadow: waves, ground, burning, effects
        (1, 140, 107) => |i| match i {
            0..=25 => Some(i),
            27..=31 => Some(i - 1),
            33..=105 => Some(i - 2),
            109..=111 => Some(i - 5),
            _ => None,
        },
        // animals; without shadow: fish, bees
        (6, 19, 12) => |i| match i {
            0..=6 => Some(i + 4),
            8 => Some(11),
            15..=18 => Some(i - 15),
            _ => None,
        },
        (11, 239, 239) => rotated::<172>,
        (21, 227, 227) => rotated::<176>,
        (31, 245, 245) => rotated::<194>,
        (41, 351, 351) => rotated::<179>,
        // soldiers
        (12 | 32, 34, 26) => |i| match i {
            0 => Some(19),
            2..=7 => Some(i + 18),
            9..=27 => Some(i - 9),
            _ => None,
        },
        (22, 39, 26) => |i| match i {
            0 => Some(19),
            2..=7 => Some(i + 18),
            14..=32 => Some(i - 14),
            _ => None,
        },
        (42, 32, 26) => |i| match i {
            0..=6 => Some(i + 19),
            7..=25 => Some(i - 7),
            _ => None,
        },
        // Buildings; the market place has its shadow in the picture, dockyard
        // and harbour come last, the Romans' file has flags and border post
        // first.
        (13, 66, 40) => |i| match i {
            0..=27 => Some(i + 3),
            29..=35 => Some(i + 2),
            44..=45 => Some(i - 6),
            63..=65 => Some(i - 63),
            _ => None,
        },
        (23, 48, 37) => |i| match i {
            0..=27 => Some(i),
            29..=35 => Some(i - 1),
            45..=46 => Some(i - 10),
            _ => None,
        },
        (33, 50, 39) => |i| match i {
            0..=30 => Some(i),
            32..=37 => Some(i - 1),
            47..=48 => Some(i - 10),
            _ => None,
        },
        (43, 66, 40) => |i| match i {
            0..=32 => Some(i),
            34..=38 => Some(i - 1),
            47..=48 => Some(i - 9),
            _ => None,
        },
        // ships: only the hulls, every fourth sequence; not the sails
        (36, 35, 7) => |i| (i % 4 == 0 && i < 28).then_some(i / 4),
        (46, 10, 2) => |i| (i % 4 == 0 && i < 8).then_some(i / 4),
        _ => return None,
    })
}

/// Which entry of the aligned shadow table belongs to a settler sequence.
fn shadow_sequence(file: Option<u8>, sequence: usize) -> Option<usize> {
    match (file, sequence) {
        (Some(1), 26 | 33) => None,
        (Some(1), 27..33) => Some(sequence - 1),
        (Some(1), 34..) => Some(sequence - 2),
        (Some(6), 15..) => Some(sequence - 8),
        (Some(22), 1 | 8..14) => None,
        (Some(22), 0) => Some(19),
        (Some(22), 2..8) => Some(sequence + 18),
        (Some(22), 14..) => Some(sequence - 14),
        (Some(42), 0..=6) => Some(sequence + 19),
        (Some(42), 7..) => Some(sequence - 6),
        _ => Some(sequence),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn table(out: &mut Vec<u8>, kind: u32, pointers: &[u32]) -> u32 {
        let start = out.len() as u32;
        out.extend(kind.to_le_bytes());
        out.extend((pointers.len() as u16 * 4 + 8).to_le_bytes());
        out.extend((pointers.len() as u16).to_le_bytes());
        out.extend(pointers.iter().flat_map(|p| p.to_le_bytes()));
        start
    }

    fn words(out: &mut Vec<u8>, words: &[u16]) -> u32 {
        let start = out.len() as u32;
        out.extend(words.iter().flat_map(|w| w.to_le_bytes()));
        start
    }

    fn sequence(out: &mut Vec<u8>, pictures: &[&[u16]]) -> u32 {
        let start = out.len() as u32;
        out.extend(SEQUENCE_START);
        out.push(pictures.len() as u8);
        let table = out.len();
        out.resize(table + pictures.len() * 4, 0);
        for (i, p) in pictures.iter().enumerate() {
            let offset = words(out, p) - start;
            out[table + i * 4..table + i * 4 + 4].copy_from_slice(&offset.to_le_bytes());
        }
        start
    }

    /// Two sequences; the second has a player layer; one texture, one button.
    pub(crate) fn sample() -> Vec<u8> {
        let mut d = START_1.to_vec();
        d.extend(ColorFormat::Rgb565.signature());
        d.extend(START_2);
        d.resize(84, 0);
        d.extend(TEXTS.to_le_bytes());
        d.extend([20, 0, 0, 0, 1, 0, 2, 0]); // one text in two languages
        d.extend([104u32, 106].iter().flat_map(|p| p.to_le_bytes()));
        d.extend(b"a\0bc\0\0");
        let red: &[u16] = &[12, 0, 1, 1, 0, 0, 0x8001, 0xf800];
        let green: &[u16] = &[12, 0, 1, 1, 0, 0, 0x8001, 0x07e0];
        let shadow: &[u16] = &[12, 0, 1, 1, 3, 4, 0x8001];
        let player: &[u16] = &[12, 0, 2, 1, 1, 0, 0x8002, 0x1f1f];
        let a = sequence(&mut d, &[red, green]);
        let b = sequence(&mut d, &[green]);
        let p = sequence(&mut d, &[player]);
        let s1 = sequence(&mut d, &[shadow]);
        let s2 = sequence(&mut d, &[shadow]);
        let land = words(&mut d, &[1, 1, 0, 0x8001, 0x001f]);
        let gui = words(&mut d, &[1, 1, 0, 0, 0x8001, 0xffff]);
        let tables = [
            table(&mut d, SETTLERS, &[a, b]),
            table(&mut d, PLAYER, &[p]),
            table(&mut d, SHADOWS, &[s1, s2]),
            table(&mut d, LANDSCAPE, &[land]),
            table(&mut d, GUI, &[gui]),
            table(&mut d, 0x21702, &[1, 2, 3]),
        ];
        let length = d.len() as u32;
        d[48..52].copy_from_slice(&length.to_le_bytes());
        for (i, t) in tables.iter().enumerate() {
            d[56 + i * 4..60 + i * 4].copy_from_slice(&t.to_le_bytes());
        }
        d
    }

    #[test]
    fn whole_file() {
        let f = DatFile::parse(sample(), None).unwrap();
        assert_eq!(f.format(), ColorFormat::Rgb565);
        assert_eq!(
            (f.settler_count(), f.landscape_count(), f.gui_count()),
            (2, 1, 1)
        );
        assert_eq!(f.unknown_tables(), [(0x21702, 3)]);
        assert_eq!(f.frame_count(0).unwrap(), 2);
        assert_eq!((f.layers(0), f.layers(1)), ((false, true), (true, true)));
        let p = f.settler(0, 0).unwrap();
        assert_eq!(p.picture.rgba, [255, 0, 0, 255]);
        assert!(p.player.is_none());
        assert_eq!(p.shadow.unwrap().offset_y, 4);
        assert!(f.settler(0, 1).unwrap().shadow.is_none());
        assert_eq!(f.settler(1, 0).unwrap().player.unwrap().width, 2);
        assert_eq!(f.sequence(0).unwrap().len(), 2);
        assert_eq!(f.landscape(0).unwrap().rgba, [0, 0, 255, 255]);
        assert_eq!(f.gui(0).unwrap().rgba, [255; 4]);
        assert_eq!(f.text_count(), 1);
        assert_eq!(f.text(Language::German, 0).unwrap(), b"a");
        assert_eq!(f.text(Language::English, 0).unwrap(), b"bc");
        assert!(f.text(Language::Italian, 0).is_err() && f.text(Language::German, 1).is_err());
        assert!(matches!(f.settler(2, 0), Err(Error::NotFound(_))));
        assert!(matches!(f.settler(1, 1), Err(Error::NotFound(_))));
        assert!(matches!(f.gui(1), Err(Error::NotFound(_))));
        assert_eq!((f.settler_hashes().0.len(), f.gui_hashes().0.len()), (2, 1));
    }

    #[test]
    fn damage_never_panics() {
        let good = sample();
        for n in 0..good.len() {
            assert!(DatFile::parse(good[..n].to_vec(), None).is_err());
        }
        for i in 0..good.len() {
            for v in [0, 1, 0x7f, 0x80, 0xff] {
                let mut bad = good.clone();
                bad[i] = v;
                let Ok(f) = DatFile::parse(bad, Some(13)) else {
                    continue;
                };
                for s in 0..f.settler_count() {
                    let _ = f.sequence(s);
                }
                let _ = f.text(Language::English, 0);
                let _ = (f.landscape(0), f.gui(0), f.settler_hashes(), f.gui_hashes());
            }
        }
    }

    #[test]
    fn numbers() {
        assert_eq!(
            file_number(Path::new("x/siedler3_08.f8007e01f.dat")),
            Some(8)
        );
        assert_eq!(
            file_number(Path::new("Siedler3_41.7c003e01f.DAT")),
            Some(41)
        );
        assert_eq!(file_number(Path::new("other.dat")), None);
    }

    #[test]
    fn shadow_rules() {
        // full game: every shadow is used exactly once
        for (file, settlers, shadows) in [
            (1, 140, 107),
            (6, 19, 12),
            (11, 239, 239),
            (12, 34, 26),
            (13, 66, 40),
            (21, 227, 227),
            (22, 39, 26),
            (23, 48, 37),
            (31, 245, 245),
            (32, 34, 26),
            (33, 50, 39),
            (36, 35, 7),
            (41, 351, 351),
            (42, 32, 26),
            (43, 66, 40),
            (46, 10, 2),
        ] {
            let entry = shadow_entry(Some(file), settlers, shadows).unwrap();
            let mut used: Vec<_> = (0..settlers).filter_map(entry).collect();
            used.sort();
            assert_eq!(used, (0..shadows).collect::<Vec<_>>(), "file {file}");
        }
        assert!(shadow_entry(Some(13), 20, 10).is_none() && shadow_entry(None, 66, 40).is_none());
        // JSettlers' rules for the rest
        let list = |n: u32| (0..n).map(Some).collect::<Vec<_>>();
        let a = align_shadows(34, &list(26));
        assert_eq!((a.len(), a[7], a[8]), (34, None, Some(0)));
        let a = align_shadows(48, &list(37));
        assert_eq!((a[36], a[37]), (Some(36), None));
        for settlers in 0..60 {
            for shadows in 0..60 {
                align_shadows(settlers, &list(shadows));
            }
        }
        assert_eq!(shadow_sequence(Some(1), 33), None);
        assert_eq!(shadow_sequence(Some(1), 34), Some(32));
        assert_eq!(shadow_sequence(Some(22), 14), Some(0));
        assert_eq!(shadow_sequence(Some(42), 7), Some(1));
        assert_eq!(shadow_sequence(Some(13), 7), Some(7));
    }
}

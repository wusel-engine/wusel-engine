// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from libsiedler2 (https://github.com/Return-To-The-Roots/libsiedler2), commit 62d848dfcfc9
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Maps (`.SWD`, `.WLD`): a header and 14 layers of one byte per node. The
//! meaning of the layers' values comes from s25client's map loader
//! (<https://github.com/Return-To-The-Roots/s25client>, commit ae98f3f488e6,
//! same authors and licence).

use crate::{Error, Result, content::MapPicture, invalid, reader::Reader, terrain::Landscape, text};
use std::path::Path;

const MAX_PLAYERS: usize = 7;
/// The last number of a player whose headquarters can stand on the land. The
/// maps of the game have up to seven; land made by this engine has more.
const MOST_ON_LAND: u8 = 249;
const AREAS: usize = 250;
const LAYERS: usize = 14;
/// Larger maps than this are refused as damaged: beyond it there are no numbers
/// for places.
const MAX_SIZE: u16 = i16::MAX as u16;
/// Set in the first terrain layer where a harbour can be built.
const HARBOR: u8 = 0x40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Height = 0,
    /// Triangle with its tip at the node and its base below.
    Terrain1 = 1,
    /// Triangle to the right of the first, with its tip below.
    Terrain2 = 2,
    Roads = 3,
    ObjectIndex = 4,
    ObjectType = 5,
    Animals = 6,
    Unknown7 = 7,
    /// What can be built, as computed by the map editor.
    BuildingQuality = 8,
    Unknown9 = 9,
    Unknown10 = 10,
    Resources = 11,
    /// Light, as computed by the map editor.
    Shadows = 12,
    /// Which connected area (sea) a node belongs to; for ships.
    Lakes = 13,
}

/// A connected area of land or water.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    /// 1 land, 2 water.
    pub kind: u8,
    /// One of its nodes.
    pub x: u16,
    pub y: u16,
    /// Number of nodes.
    pub size: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub title: String,
    pub author: String,
    pub width: u16,
    pub height: u16,
    /// Number of the landscape, see [`Landscape::from_map`].
    pub landscape: u8,
    pub players: u8,
    /// `None` for unused places.
    pub headquarters: [Option<(u16, u16)>; MAX_PLAYERS],
    /// The editor marked the map as unusable. Some editors forget to clear it.
    pub invalid: bool,
    pub faces: [u8; MAX_PLAYERS],
    pub areas: Vec<Area>,
    /// Two bytes too many, a fault of one original map.
    extra_word: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Animal {
    Rabbit,
    Fox,
    Stag,
    Deer,
    Duck,
    Sheep,
}

/// Animals listed after the layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraAnimal {
    pub id: u8,
    pub x: u16,
    pub y: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Resource {
    Water,
    Fish,
    Coal,
    Iron,
    Gold,
    Granite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Object {
    Headquarters { player: u8 },
    /// `kind` 0-8, see [`crate::content::tree`]; `phase` 0-13 is where its
    /// animation starts.
    Tree { kind: u8, phase: u8 },
    /// `kind` 0-1, `size` 0 (small) to 5.
    Granite { kind: u8, size: u8 },
    /// Stones, mushrooms, ruins, wrecks and so on.
    Decoration { picture: MapPicture, blocks: bool },
    Unknown { kind: u8, index: u8 },
}

impl Object {
    /// From the bytes of [`Layer::ObjectType`] and [`Layer::ObjectIndex`].
    pub fn read(kind: u8, index: u8) -> Option<Self> {
        let unknown = Self::Unknown { kind, index };
        Some(match (kind, index) {
            (0, _) => return None,
            (0x80, 0..=MOST_ON_LAND) => Self::Headquarters { player: index },
            (0xC4..=0xC6, _) => {
                let tree = (kind - 0xC4) * 4 + (index >> 6);
                let phase = index & 0x0F;
                if index & 0x30 != 0x30 || phase > 0xD || tree > 8 {
                    return Some(unknown);
                }
                Self::Tree { kind: tree, phase }
            }
            (0xCC | 0xCD, 1..=6) => Self::Granite {
                kind: kind - 0xCC,
                size: index - 1,
            },
            // 0xC9 was written by the random map generator by mistake
            (0xC8 | 0xC9, _) => match decoration(index) {
                Some((picture, blocks)) => Self::Decoration { picture, blocks },
                None => unknown,
            },
            _ => unknown,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub header: Header,
    /// Empty layers are missing in the file.
    layers: Vec<Option<Vec<u8>>>,
    pub extra_animals: Vec<ExtraAnimal>,
}

impl Header {
    pub fn read(r: &mut Reader) -> Result<Self> {
        if r.bytes(10)? != b"WORLD_V1.0" {
            return invalid("not a map");
        }
        let title = r.bytes(24)?;
        let landscape = r.u8()?;
        let players = r.u8()?;
        let author = text::fixed(r.bytes(20)?);
        let xs = r.u16s(MAX_PLAYERS)?;
        let ys = r.u16s(MAX_PLAYERS)?;
        let invalid_flag = r.u8()? != 0;
        let mut faces = [0; MAX_PLAYERS];
        faces.copy_from_slice(r.bytes(MAX_PLAYERS)?);
        let mut areas = Vec::new();
        for _ in 0..AREAS {
            let area = Area {
                kind: r.u8()?,
                x: r.u16()?,
                y: r.u16()?,
                size: r.u32()?,
            };
            if area.kind != 0 {
                areas.push(area);
            }
        }
        let mut signature = r.u16()?;
        let extra_word = signature == 0;
        if extra_word {
            signature = r.u16()?;
        }
        if signature != 0x2711 {
            return invalid("bad map header");
        }
        r.u32()?;
        let (width, height) = (r.u16()?, r.u16()?);
        if width == 0 || height == 0 || width > MAX_SIZE || height > MAX_SIZE {
            return invalid(format!("map of {width}x{height}"));
        }
        // The last four bytes of the title repeat the size, or belong to it.
        let mut size = Reader::at(title, 20);
        let title_len = if (size.u16()?, size.u16()?) == (width, height) {
            20
        } else {
            24
        };
        Ok(Self {
            title: text::fixed(&title[..title_len]),
            author,
            width,
            height,
            landscape,
            players,
            headquarters: std::array::from_fn(|i| {
                (xs[i] < width && ys[i] < height).then_some((xs[i], ys[i]))
            }),
            invalid: invalid_flag,
            faces,
            areas,
            extra_word,
        })
    }
}

impl Map {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        Self::read(&mut Reader::new(data))
    }

    pub fn read(r: &mut Reader) -> Result<Self> {
        let header = Header::read(r)?;
        let nodes = header.width as usize * header.height as usize;
        let mut layers = Vec::new();
        for n in 0..LAYERS {
            let ok = r.u16()? == 0x2710 && r.u32()? == 0;
            let size = (r.u16()?, r.u16()?);
            let used = r.u16()? != 0;
            let len = r.u32()? as usize;
            if !ok {
                return invalid(format!("bad header of map layer {n}"));
            }
            if !used {
                layers.push(None);
                continue;
            }
            if len != nodes || size != (header.width, header.height) {
                return invalid(format!("map layer {n} of wrong size"));
            }
            let mut data = r.bytes(len)?.to_vec();
            if n == 0 && header.extra_word && nodes > 2 {
                // Here the first layer lacks its first two bytes instead.
                r.seek(r.pos() - 2);
                data.rotate_right(2);
                let next = data[2];
                data[..2].fill(next);
            }
            layers.push(Some(data));
        }
        let mut extra_animals = Vec::new();
        loop {
            let id = r.u8()?;
            if id == 0xFF {
                break;
            }
            extra_animals.push(ExtraAnimal {
                id,
                x: r.u16()?,
                y: r.u16()?,
            });
        }
        Ok(Self {
            header,
            layers,
            extra_animals,
        })
    }

    pub fn landscape(&self) -> Result<Landscape> {
        Landscape::from_map(self.header.landscape).ok_or_else(|| {
            Error::Invalid(format!("unknown landscape {}", self.header.landscape))
        })
    }

    /// The bytes of a layer, row by row.
    pub fn layer(&self, layer: Layer) -> Option<&[u8]> {
        self.layers.get(layer as usize)?.as_deref()
    }

    /// The value at a node; 0 outside of the map and in missing layers.
    pub fn at(&self, layer: Layer, x: u16, y: u16) -> u8 {
        if x >= self.header.width || y >= self.header.height {
            return 0;
        }
        let i = y as usize * self.header.width as usize + x as usize;
        self.layer(layer).map_or(0, |l| l[i])
    }

    /// Terrain numbers of a node's two triangles, for [`Landscape::terrain`].
    pub fn terrains(&self, x: u16, y: u16) -> (u8, u8) {
        let id = |layer| self.at(layer, x, y) & 0x3F;
        (id(Layer::Terrain1), id(Layer::Terrain2))
    }

    pub fn is_harbor(&self, x: u16, y: u16) -> bool {
        self.at(Layer::Terrain1, x, y) & HARBOR != 0
    }

    /// Kind and amount (1-7) of what lies in the ground.
    pub fn resource(&self, x: u16, y: u16) -> Option<(Resource, u8)> {
        let v = self.at(Layer::Resources, x, y);
        Some(match v {
            0x20 | 0x21 => (Resource::Water, 7),
            0x41..=0x47 => (Resource::Coal, v - 0x40),
            0x49..=0x4F => (Resource::Iron, v - 0x48),
            0x51..=0x57 => (Resource::Gold, v - 0x50),
            0x59..=0x5F => (Resource::Granite, v - 0x58),
            0x81..=0x8F => (Resource::Fish, 4),
            _ => return None,
        })
    }

    /// Does a well find water here? The maps mark dry ground too, mostly around mountains.
    pub fn has_water(&self, x: u16, y: u16) -> bool {
        matches!(self.at(Layer::Resources, x, y), 0x21..=0x27)
    }

    pub fn animal(&self, x: u16, y: u16) -> Option<Animal> {
        Some(match self.at(Layer::Animals, x, y) {
            1 => Animal::Rabbit,
            2 => Animal::Fox,
            3 => Animal::Stag,
            4 => Animal::Deer,
            5 => Animal::Duck,
            6 => Animal::Sheep,
            _ => return None,
        })
    }

    pub fn object(&self, x: u16, y: u16) -> Option<Object> {
        Object::read(self.at(Layer::ObjectType, x, y), self.at(Layer::ObjectIndex, x, y))
    }

    /// Start positions by player number, from the objects on the map; the
    /// header has them too but is not used by Return to the Roots.
    pub fn start_positions(&self) -> Vec<Option<(u16, u16)>> {
        // (more only on land made by this engine)
        let most = MAX_PLAYERS.max(usize::from(self.header.players));
        let mut out = vec![None; most];
        for y in 0..self.header.height {
            for x in 0..self.header.width {
                if let Some(Object::Headquarters { player }) = self.object(x, y) {
                    if let Some(place) = out.get_mut(usize::from(player)) {
                        *place = Some((x, y));
                    }
                }
            }
        }
        while out.last() == Some(&None) {
            out.pop();
        }
        out
    }
}

/// Picture of an object of type 0xC8 and whether it is in the way.
fn decoration(index: u8) -> Option<(MapPicture, bool)> {
    let n = index as usize;
    let map = |i| MapPicture::Map(i);
    let mis = |file, i| MapPicture::Mission { file, index: i };
    Some(match index {
        0x0B => (map(500 + n), true),
        0..=0x0F => (map(500 + n), false),
        0x10..=0x14 => (map(542 + n - 0x10), false),
        0x15 => (mis(0, 0), false),
        0x16 => (map(560), true),
        0x17 => (map(561), true),
        0x18..=0x1E => (mis(1, (n - 0x18) * 2), true),
        0x1F..=0x20 => (mis(1, 20 + (n - 0x1F) * 2), true),
        0x21 => (mis(1, 30), true),
        0x22..=0x2B => (map(550 + n - 0x22), false),
        0x2C..=0x30 => (mis(2, (n - 0x2C) * 2), true),
        0x31 => (mis(3, 0), true),
        0x32 => (mis(4, 0), true),
        0x33..=0x35 => (mis(5, (n - 0x33) * 2), true),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(f: &mut [u8], at: usize, v: &[u8]) {
        f[at..at + v.len()].copy_from_slice(v);
    }

    /// A map of 4x2 nodes whose layer n is filled with n.
    fn file(extra_word: bool) -> Vec<u8> {
        let mut f = b"WORLD_V1.0".to_vec();
        f.extend([0; 2314 - 10]);
        put(&mut f, 10, b"Title");
        put(&mut f, 30, &[4, 0, 2, 0, 1, 2]);
        put(&mut f, 36, b"M\x81ller");
        put(&mut f, 56, &[0xFF; 28]);
        put(&mut f, 56, &[3, 0]);
        put(&mut f, 70, &[1, 0]);
        put(&mut f, 92, &[2, 1, 0, 1, 0, 8, 0, 0, 0]);
        f.truncate(92 + 2250);
        f.resize(92 + 2250, 0);
        if extra_word {
            f.extend([0, 0]);
        }
        f.extend([0x11, 0x27, 0, 0, 0, 0, 4, 0, 2, 0]);
        for n in 0..14u8 {
            f.extend([0x10, 0x27, 0, 0, 0, 0, 4, 0, 2, 0]);
            if n == 3 {
                f.extend([0; 6]);
                continue;
            }
            f.extend([1, 0, 8, 0, 0, 0]);
            let mut data = [n; 8];
            match n {
                0 => data = [9, 9, 9, 1, 2, 3, 4, 5],
                2 => data[1] = 0x45,
                4 => data = [0, 0x3D, 0x30, 6, 0x35, 0x36, 1, 9],
                5 => data = [0x80, 0xC4, 0xC6, 0xCD, 0xC8, 0xC8, 0, 0x77],
                11 => data = [0x21, 0x47, 0x49, 0x57, 0x59, 0x87, 0, 0x40],
                _ => {}
            }
            f.extend(&data[if extra_word && n == 0 { 2 } else { 0 }..]);
        }
        f.extend([2, 3, 0, 1, 0, 0xFF]);
        f
    }

    #[test]
    fn reads_everything() {
        for extra in [false, true] {
            let m = Map::parse(&file(extra)).unwrap();
            let h = &m.header;
            assert_eq!((h.title.as_str(), h.author.as_str()), ("Title", "Müller"));
            assert_eq!((h.width, h.height, h.landscape, h.players), (4, 2, 1, 2));
            assert_eq!(h.headquarters[..2], [Some((3, 1)), None]);
            let area = Area { kind: 2, x: 1, y: 1, size: 8 };
            assert_eq!(h.areas, [area]);
            assert_eq!(m.landscape().unwrap(), Landscape::Wasteland);
            assert_eq!(m.layer(Layer::Height), Some(&[9, 9, 9, 1, 2, 3, 4, 5][..]));
            assert!(m.layer(Layer::Roads).is_none());
            assert_eq!(m.at(Layer::Lakes, 3, 1), 13);
            assert_eq!(m.at(Layer::Lakes, 4, 1), 0);
            assert_eq!(m.terrains(1, 0), (1, 5));
            assert!(!m.is_harbor(1, 0));
            assert_eq!(m.animal(0, 0), Some(Animal::Sheep));
            assert_eq!(m.object(0, 0), Some(Object::Headquarters { player: 0 }));
            assert_eq!(m.object(1, 0), Some(Object::Tree { kind: 0, phase: 13 }));
            assert_eq!(m.object(2, 0), Some(Object::Tree { kind: 8, phase: 0 }));
            assert_eq!(m.object(3, 0), Some(Object::Granite { kind: 1, size: 5 }));
            let picture = MapPicture::Mission { file: 5, index: 4 };
            let blocks = true;
            assert_eq!(m.object(0, 1), Some(Object::Decoration { picture, blocks }));
            assert_eq!(m.object(1, 1), Some(Object::Unknown { kind: 0xC8, index: 0x36 }));
            assert_eq!(m.object(2, 1), None);
            assert_eq!(m.start_positions(), [Some((0, 0))]);
            let res: Vec<_> = (0..8).map(|i| m.resource(i % 4, i / 4)).collect();
            assert_eq!(res[1..3], [Some((Resource::Coal, 7)), Some((Resource::Iron, 1))]);
            assert_eq!(res[5..], [Some((Resource::Fish, 4)), None, None]);
            assert_eq!(m.extra_animals, [ExtraAnimal { id: 2, x: 3, y: 1 }]);
        }
    }

    #[test]
    fn damage() {
        let f = file(false);
        for n in 0..f.len() {
            assert!(Map::parse(&f[..n]).is_err(), "{n}");
            let mut g = f.clone();
            g[n] ^= 0xFF;
            if let Ok(m) = Map::parse(&g) {
                let _ = (m.start_positions(), m.terrains(3, 1), m.landscape());
            }
        }
    }
}

//! Map (`.map`, `.edm`) and savegame (`.exe`-prefixed) container: a file
//! header followed by chunks whose 24-byte headers are encrypted and whose
//! payloads are compressed. Container layout as documented by Settlers.ts
//! (MIT, Thomas Zeugner) — see NOTICE.md.

use crate::{Error, Result, checksum, compress, crypt::AraCrypt, reader::Reader};
use std::path::Path;

/// Savegames are prefixed by a small Windows executable of this size.
const SAVEGAME_PREFIX: usize = 6656;
const CHUNK_HEADER: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Map,
    SaveGame,
}

#[derive(Debug, Clone)]
pub struct Chunk {
    pub kind: u32,
    /// Setup index for team chunks (type 3), else 0.
    pub subtype: u16,
    /// Offset of the stored payload in the file.
    pub offset: usize,
    pub packed_len: usize,
    /// Size after decompression; `None` = stored uncompressed.
    pub unpacked_len: Option<usize>,
    pub checksum: u32,
    /// Chunk-specific count (map size, players, records).
    pub param: i32,
}

pub struct MapFile {
    pub data: Vec<u8>,
    pub source: Source,
    pub checksum: u32,
    pub version: u32,
    pub checksum_ok: bool,
    pub chunks: Vec<Chunk>,
}

impl MapFile {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(crate::read_file(path)?)
    }

    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < 100 {
            return Err(Error::Invalid("map file too small".into()));
        }
        let (source, start) = if data.starts_with(b"MZ") {
            (Source::SaveGame, SAVEGAME_PREFIX)
        } else {
            (Source::Map, 0)
        };
        let mut r = Reader::at(&data, start);
        let file_checksum = r.u32()?;
        let version = r.u32()?;
        let body = start + 8;
        let checksum_ok = checksum::checksum(&data[body..]) as u32 == file_checksum;

        let mut chunks = Vec::new();
        let mut off = body;
        while off + CHUNK_HEADER <= data.len() {
            let hdr = AraCrypt::decrypt_map(&data[off..off + CHUNK_HEADER]);
            let mut h = Reader::new(&hdr);
            let kind = h.u16()? as u32;
            let subtype = h.u16()?;
            let packed_len = h.u32()? as usize;
            if kind == 0 {
                break;
            }
            let unpacked = h.i32()?;
            let checksum = h.u32()?;
            let _reserved = h.u32()?;
            let chunk = Chunk {
                kind,
                subtype,
                offset: off + CHUNK_HEADER,
                packed_len,
                unpacked_len: (unpacked >= 0).then_some(unpacked as usize),
                checksum,
                param: h.i32()?,
            };
            if chunk.offset + packed_len > data.len() {
                return Err(Error::Invalid(format!(
                    "chunk {kind} runs past end of file"
                )));
            }
            off = chunk.offset + packed_len;
            chunks.push(chunk);
        }
        Ok(Self {
            data,
            source,
            checksum: file_checksum,
            version,
            checksum_ok,
            chunks,
        })
    }

    /// First chunk of `kind` (subtype 0).
    pub fn chunk(&self, kind: u32) -> Option<&Chunk> {
        self.chunks
            .iter()
            .find(|c| c.kind == kind && c.subtype == 0)
    }

    /// Filler chunks of random noise (types 512..2559) carry no data.
    pub fn is_filler(c: &Chunk) -> bool {
        c.kind >= 512
    }

    pub fn packed(&self, c: &Chunk) -> &[u8] {
        &self.data[c.offset..c.offset + c.packed_len]
    }

    pub fn unpack(&self, c: &Chunk) -> Result<Vec<u8>> {
        match c.unpacked_len {
            Some(n) => compress::decompress(self.packed(c), n),
            None => Ok(self.packed(c).to_vec()),
        }
    }

    pub fn chunk_checksum_ok(&self, c: &Chunk) -> bool {
        checksum::checksum(self.packed(c)) as u32 == c.checksum
    }
}

/// Chunk kinds of game maps (savegames use other numbers).
pub mod kind {
    pub const GENERAL: u32 = 1;
    pub const PLAYERS: u32 = 2;
    pub const TEAMS: u32 = 3;
    pub const PREVIEW: u32 = 4;
    pub const OBJECTS: u32 = 6;
    pub const SETTLERS: u32 = 7;
    pub const BUILDINGS: u32 = 8;
    pub const STACKS: u32 = 9;
    pub const QUEST_TEXT: u32 = 11;
    pub const QUEST_TIP: u32 = 12;
    pub const LANDSCAPE: u32 = 13;
    /// For every language but German.
    pub const QUEST_TEXT_ABROAD: u32 = 14;
}

#[derive(Debug, Clone)]
pub struct GeneralInfo {
    pub game_type: u32,
    pub player_count: u32,
    pub start_resources: u32,
    /// The width; the maps of the game are square.
    pub size: u32,
    /// Differs from the width only on land made by this engine; the maps of
    /// the game have 0 here.
    pub height: u32,
    /// Map flags; 0x200 = Mission CD 2 texture set.
    pub flags: u16,
}

impl GeneralInfo {
    pub fn mcd2_textures(&self) -> bool {
        self.flags & 0x200 != 0
    }
}

/// One landscape tile as stored in the map: height, terrain type,
/// shading/terrain flags (bits 0..3 brightness, 8 = neutral; 0x40 dark land;
/// 0x80 brightness 0) and runtime fog/render flags.
#[derive(Debug, Clone, Copy, Default)]
#[repr(C)]
pub struct Tile {
    pub height: u8,
    pub terrain: u8,
    pub sub: u8,
    pub flags: u8,
}

pub struct Landscape {
    pub w: u32,
    pub h: u32,
    pub tiles: Vec<Tile>,
}

impl Tile {
    pub fn brightness(&self) -> u8 {
        if self.sub & 0x80 != 0 {
            0
        } else {
            self.sub & 15
        }
    }

    pub fn dark_land(&self) -> bool {
        self.sub & 0x40 != 0
    }
}

impl Landscape {
    pub fn tile(&self, x: u32, y: u32) -> Tile {
        self.tiles[(y.min(self.h - 1) * self.w + x.min(self.w - 1)) as usize]
    }
}

impl MapFile {
    pub fn general(&self) -> Result<GeneralInfo> {
        let c = self
            .chunk(kind::GENERAL)
            .ok_or_else(|| Error::Invalid("no general chunk".into()))?;
        let d = self.unpack(c)?;
        let mut r = Reader::new(&d);
        let game_type = r.u32()?;
        let player_count = r.u32()?;
        let start_resources = r.u32()?;
        let size = r.u16()? as u32;
        let height = match r.u16()? {
            0 => size,
            h => h as u32,
        };
        r.seek(0x14);
        let flags = r.u16()?;
        Ok(GeneralInfo {
            game_type,
            player_count,
            start_resources,
            size,
            height,
            flags,
        })
    }

    pub fn landscape(&self) -> Result<Landscape> {
        let (w, h) = self.general().map(|g| (g.size, g.height))?;
        let c = self
            .chunk(kind::LANDSCAPE)
            .ok_or_else(|| Error::Invalid("no landscape chunk".into()))?;
        let d = self.unpack(c)?;
        let n = w as usize * h as usize;
        if n == 0 {
            return Err(Error::Invalid("a map without land".into()));
        }
        if d.len() < n * 4 {
            return Err(Error::Invalid(format!(
                "landscape chunk too small: {} < {}",
                d.len(),
                n * 4
            )));
        }
        let tiles = d
            .chunks_exact(4)
            .take(n)
            .map(|b| Tile {
                height: b[0],
                terrain: b[1],
                sub: b[2],
                flags: b[3],
            })
            .collect();
        Ok(Landscape { w, h, tiles })
    }
}

#[derive(Debug, Clone)]
pub struct PlayerInfo {
    /// 0 Roman, 1 Viking, 2 Maya, 3 Dark Tribe, 4 Trojan, 255 = chosen in the lobby.
    pub tribe: u32,
    pub start: (u32, u32),
    pub name: String,
}

/// A settler (type < 200) or vehicle (type − 200) placed by the map.
#[derive(Debug, Clone, Copy)]
pub struct MapSettler {
    pub x: u16,
    pub y: u16,
    pub kind: u8,
    /// 1-based owner.
    pub player: u8,
}

#[derive(Debug, Clone, Copy)]
pub struct MapBuilding {
    pub x: u16,
    pub y: u16,
    pub kind: u8,
    pub player: u8,
    pub manned: bool,
    /// Soldiers per kind (settler type 29 + k).
    pub soldiers: [u8; 9],
}

#[derive(Debug, Clone, Copy)]
pub struct MapPile {
    pub x: u16,
    pub y: u16,
    pub good: u8,
    pub amount: u8,
}

impl MapFile {
    fn records(&self, kind: u32, size: usize) -> Result<Vec<Vec<u8>>> {
        let Some(c) = self.chunk(kind) else {
            return Ok(Vec::new());
        };
        Ok(self
            .unpack(c)?
            .chunks_exact(size)
            .map(<[u8]>::to_vec)
            .collect())
    }

    pub fn players(&self) -> Result<Vec<PlayerInfo>> {
        Ok(self
            .records(kind::PLAYERS, 45)?
            .iter()
            .map(|r| {
                let u = |o: usize| u32::from_le_bytes(r[o..o + 4].try_into().unwrap());
                let name = r[12..45].split(|&b| b == 0).next().unwrap_or(&[]);
                PlayerInfo {
                    tribe: u(0),
                    start: (u(4), u(8)),
                    name: name.iter().map(|&b| b as char).collect(),
                }
            })
            .collect())
    }

    pub fn settlers(&self) -> Result<Vec<MapSettler>> {
        Ok(self
            .records(kind::SETTLERS, 6)?
            .iter()
            .map(|r| MapSettler {
                x: u16::from_le_bytes([r[0], r[1]]),
                y: u16::from_le_bytes([r[2], r[3]]),
                kind: r[4],
                player: r[5],
            })
            .collect())
    }

    pub fn buildings(&self) -> Result<Vec<MapBuilding>> {
        Ok(self
            .records(kind::BUILDINGS, 20)?
            .iter()
            .filter(|r| r[4] != 0)
            .map(|r| MapBuilding {
                x: u16::from_le_bytes([r[0], r[1]]),
                y: u16::from_le_bytes([r[2], r[3]]),
                kind: r[4],
                player: r[5],
                manned: r[6] != 0,
                soldiers: r[7..16].try_into().unwrap(),
            })
            .collect())
    }

    pub fn piles(&self) -> Result<Vec<MapPile>> {
        Ok(self
            .records(kind::STACKS, 8)?
            .iter()
            .map(|r| MapPile {
                x: u16::from_le_bytes([r[0], r[1]]),
                y: u16::from_le_bytes([r[2], r[3]]),
                good: r[4],
                amount: r[5],
            })
            .collect())
    }
}

/// Write a map file: file header, the chunks with encrypted headers and
/// stored (uncompressed) payloads, the end chunk. Only this engine
/// reads such files (the original menu reader needs compressed chunks).
/// `chunks`: (type, subtype, param, payload).
pub fn write_map(version: u32, chunks: &[(u32, u16, i32, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut put = |kind: u32, subtype: u16, param: i32, payload: &[u8]| {
        let mut h = Vec::with_capacity(CHUNK_HEADER);
        h.extend_from_slice(&(kind as u16).to_le_bytes());
        h.extend_from_slice(&subtype.to_le_bytes());
        h.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        h.extend_from_slice(&(-1i32).to_le_bytes());
        h.extend_from_slice(&(checksum::checksum(payload) as u32).to_le_bytes());
        h.extend_from_slice(&0u32.to_le_bytes());
        h.extend_from_slice(&param.to_le_bytes());
        body.extend_from_slice(&AraCrypt::decrypt_map(&h));
        body.extend_from_slice(payload);
    };
    for (kind, subtype, param, payload) in chunks {
        put(*kind, *subtype, *param, payload);
    }
    put(0, 0, 0, &[0; 4]);
    let mut out = Vec::with_capacity(body.len() + 8);
    out.extend_from_slice(&(checksum::checksum(&body) as u32).to_le_bytes());
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

#[cfg(test)]
mod write_tests {
    use super::*;

    #[test]
    fn written_map_reads_back() {
        let n = 16u16;
        let mut general = vec![0u8; 24];
        general[4] = 2;
        general[8] = 2;
        general[12..14].copy_from_slice(&n.to_le_bytes());
        let land: Vec<u8> = (0..n as usize * n as usize).flat_map(|i| [i as u8, 16, 8, 0x40]).collect();
        let data = write_map(31, &[(kind::GENERAL, 0, 0, general), (kind::LANDSCAPE, 0, n as i32, land)]);
        let m = MapFile::parse(data).unwrap();
        assert!(m.checksum_ok);
        assert!(m.chunks.iter().all(|c| m.chunk_checksum_ok(c)));
        assert_eq!(m.general().unwrap().size, 16);
        let l = m.landscape().unwrap();
        assert_eq!((l.tile(3, 0).height, l.tile(3, 0).terrain), (3, 16));
    }
}

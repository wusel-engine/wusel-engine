// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
// Copyright (c) 2015 - 2018
// The original is under the MIT License, see NOTICE.md.

//! Maps: `.map`, and `.edm` from the map editor (the same format).
//!
//! A checksum and a version are followed by parts with an 8-byte header (type,
//! number, length) and encrypted contents. Parts of types JSettlers does not
//! know are kept in [`MapFile::parts`]; many of them are just random filling.
//!
//! The original JSettlers classes are by Thomas Zeugner and codingberlin.
//! Three things are read differently here, because the real maps show it:
//! texts keep their last character, the type of a good to produce lies one
//! byte further, and the times to survive are minutes.

pub mod types;
pub mod write;

use crate::{
    Error, Result,
    color::ColorFormat,
    contents::{Landscape, People},
    invalid,
    picture::Picture,
    read_file,
    reader::Reader,
};
use std::path::Path;

/// Part types.
pub mod part {
    pub const MAP_INFO: u16 = 1;
    pub const PLAYERS: u16 = 2;
    /// Several parts, numbered. JSettlers does not know what is in them.
    pub const TEAMS: u16 = 3;
    pub const PREVIEW: u16 = 4;
    pub const AREA: u16 = 6;
    pub const SETTLERS: u16 = 7;
    pub const BUILDINGS: u16 = 8;
    pub const STACKS: u16 = 9;
    pub const WIN_CONDITIONS: u16 = 10;
    pub const QUEST_TEXT: u16 = 11;
    pub const QUEST_TIP: u16 = 12;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapVersion {
    /// 10: the original game.
    Original,
    /// 11: with the Amazons.
    Amazons,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    pub kind: u16,
    pub number: u16,
    /// Position of the contents in the file.
    pub offset: usize,
    pub len: usize,
}

pub struct MapFile {
    data: Vec<u8>,
    pub checksum: u32,
    /// JSettlers refuses maps with a wrong checksum.
    pub checksum_ok: bool,
    pub version: MapVersion,
    pub parts: Vec<Part>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartGoods {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapInfo {
    /// A mission for one player with its own win conditions.
    pub single_player: bool,
    pub player_count: u32,
    pub start_goods: StartGoods,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// `None` = free choice.
    pub people: Option<People>,
    /// A people that The Settlers III does not have, by the number this engine gives it (from 4);
    /// only in files that this engine writes for itself.
    pub guest: Option<u8>,
    pub start_x: u32,
    pub start_y: u32,
    pub name: String,
}

/// One point of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    /// 0–225.
    pub height: u8,
    /// See [`Landscape::from_map_id`].
    pub landscape: u8,
    /// See [`types::map_object`]; 0 = nothing.
    pub object: u8,
    /// `None` = nobody's land.
    pub owner: Option<u8>,
    /// Raw flags; JSettlers calls the byte "accessible". Seen: 0, 1, 8, 9.
    pub accessible: u8,
    /// See [`types::Resource::from_map_id`]; only counts if there is an amount.
    pub resource: u8,
    /// 0–15.
    pub resource_amount: u8,
}

impl Tile {
    /// `None` = a number JSettlers does not know (it then uses grass).
    pub fn landscape_type(&self) -> Option<Landscape> {
        Landscape::from_map_id(self.landscape)
    }
}

/// The ground. Maps are square; the axes are the game's skewed ones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    /// The width; the maps of the game are square.
    pub size: u32,
    /// Differs from the width only on land made by this engine.
    pub height: u32,
    /// Row by row.
    pub tiles: Vec<Tile>,
}

/// The first number of the area: the side of a square map. Land made by this
/// engine that is not square has the height in the upper half; no map of the
/// game is nearly that large.
fn sides(size: u32) -> (u32, u32) {
    match size >> 16 {
        0 => (size, size),
        height => (size & 0xFFFF, height),
    }
}

impl Area {
    pub fn tile(&self, x: u32, y: u32) -> Option<&Tile> {
        if x >= self.size {
            return None;
        }
        self.tiles.get(y as usize * self.size as usize + x as usize)
    }
}

/// Soldiers of the ranks 1 to 3.
pub type Ranks = [u8; 3];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapBuilding {
    pub player: u8,
    /// See [`types::building`].
    pub kind: u8,
    pub x: u16,
    pub y: u16,
    pub swordsmen: Ranks,
    pub bowmen: Ranks,
    pub pikemen: Ranks,
    /// Soldiers are inside from the start; only towers and castles have it.
    pub manned: bool,
    /// Half a byte without a known meaning, 0 in most.
    pub unknown: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapSettler {
    pub player: u8,
    /// See [`types::settler`].
    pub kind: u8,
    pub x: u16,
    pub y: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapStack {
    pub x: u16,
    pub y: u16,
    /// See [`types::good`].
    pub kind: u8,
    pub count: u8,
    /// Without a known meaning; [`MapStack::USUAL`] in most.
    pub unknown: [u8; 2],
}

impl MapStack {
    pub const USUAL: [u8; 2] = [254, 0];
}

/// One way to divide the players of a map into teams. Every map has at least
/// one, and maps for several players often have more to choose from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamSetup {
    /// For example "North vs. South"; may be empty.
    pub name: String,
    pub places: Vec<TeamPlace>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TeamPlace {
    pub team: u8,
    pub player: PlayerKind,
}

/// Who may take the place of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerKind {
    Anybody,
    Human,
    Computer,
}

/// What the player (number 0) has to do. Every group that is `Some` must be
/// fulfilled; if all are `None`, all enemies have to be defeated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WinConditions {
    /// Players to defeat.
    pub defeat: Option<Vec<u8>>,
    /// (player, building type): destroy all of them.
    pub destroy: Option<Vec<(u8, u8)>>,
    /// Points (x, y) to own.
    pub conquer: Option<Vec<(u16, u16)>>,
    /// (player, minutes): the player must not be defeated for that long.
    pub survive: Option<Vec<(u8, u16)>>,
    /// (type of good, amount).
    pub produce: Option<Vec<(u8, u16)>>,
}

/// Rolling XOR cipher; the key is the part's type.
fn decrypt(data: &[u8], key: u8) -> Vec<u8> {
    let mut key = key;
    data.iter()
        .map(|&b| {
            let plain = b ^ key;
            key = key << 1 ^ plain;
            plain
        })
        .collect()
}

/// Checksum over everything after the first 8 bytes.
pub fn checksum(data: &[u8]) -> u32 {
    data.get(8..)
        .unwrap_or_default()
        .as_chunks::<4>()
        .0
        .iter()
        .fold(0u32, |sum, b| {
            sum >> 31 | (sum << 1 ^ u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        })
}

fn text(bytes: &[u8]) -> String {
    // ISO 8859-1: every byte is the character of the same number
    let bytes = bytes.iter().take_while(|&&b| b != 0);
    bytes.map(|&b| b as char).collect()
}

fn flag(r: &mut Reader) -> Result<bool> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        v => invalid(format!("{v} is not a yes/no value")),
    }
}

/// Reads a flag and `count` entries; the entries only count if the flag is set.
fn group<T>(
    r: &mut Reader,
    count: usize,
    mut entry: impl FnMut(&mut Reader, u8) -> Result<Option<T>>,
) -> Result<Option<Vec<T>>> {
    let used = flag(r)?;
    let mut list = Vec::new();
    for i in 0..count {
        let e = entry(r, i as u8);
        if used {
            list.extend(e?);
        }
    }
    Ok(used.then_some(list))
}

impl MapFile {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(read_file(path)?)
    }

    /// Reads the list of parts. A wrong checksum is no error, see
    /// [`MapFile::checksum_ok`].
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        let mut r = Reader::new(&data);
        let stored = r.u32()?;
        let version = match r.u32()? {
            10 => MapVersion::Original,
            11 => MapVersion::Amazons,
            v => return invalid(format!("unknown map version {v}")),
        };
        let mut parts = Vec::new();
        while r.remaining() >= 8 {
            let start = r.pos();
            let (kind, number) = (r.u16()?, r.u16()?);
            let len = r.u32()? as usize;
            if (kind, number) == (0, 0) {
                break;
            }
            if len < 8 || len - 8 > r.remaining() {
                return invalid(format!(
                    "part of type {kind} at offset {start}: impossible length {len}"
                ));
            }
            parts.push(Part {
                kind,
                number,
                offset: r.pos(),
                len: len - 8,
            });
            r.bytes(len - 8)?;
        }
        if parts.is_empty() {
            return invalid("no map parts in this file (a saved game?)");
        }
        Ok(Self {
            checksum: stored,
            checksum_ok: checksum(&data) == stored,
            version,
            parts,
            data,
        })
    }

    /// The whole file as it is.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }

    /// Decrypted contents of a part.
    pub fn part_data(&self, part: &Part) -> Vec<u8> {
        let end = part.offset.saturating_add(part.len);
        let data = self.data.get(part.offset..end).unwrap_or_default();
        decrypt(data, part.kind as u8)
    }

    /// Decrypted contents of the last part of a type; `None` if missing or empty.
    pub fn section(&self, kind: u16) -> Option<Vec<u8>> {
        let part = self.parts.iter().rfind(|p| p.kind == kind)?;
        (part.len > 0).then(|| self.part_data(part))
    }

    fn required(&self, kind: u16, name: &str) -> Result<Vec<u8>> {
        self.section(kind)
            .ok_or_else(|| Error::NotFound(format!("map part {kind} ({name})")))
    }

    pub fn info(&self) -> Result<MapInfo> {
        let data = self.required(part::MAP_INFO, "map info")?;
        let mut r = Reader::new(&data);
        let single_player = match r.u32()? {
            0 => false,
            1 => true,
            v => return invalid(format!("map info: unknown kind of map {v}")),
        };
        let player_count = r.u32()?;
        let start_goods = match r.u32()? {
            1 => StartGoods::Low,
            2 => StartGoods::Medium,
            3 => StartGoods::High,
            v => return invalid(format!("map info: unknown start goods {v}")),
        };
        // 12 more bytes, meaning unknown
        Ok(MapInfo {
            single_player,
            player_count,
            start_goods,
        })
    }

    pub fn players(&self) -> Result<Vec<Player>> {
        let count = self.info()?.player_count;
        let data = self.required(part::PLAYERS, "players")?;
        let mut r = Reader::new(&data);
        (0..count)
            .map(|_| {
                let number = r.u32()?;
                let people = match number {
                    0 => Some(People::Roman),
                    1 => Some(People::Egyptian),
                    2 => Some(People::Asian),
                    3 => Some(People::Amazon),
                    4..=31 | 255 => None,
                    v => return invalid(format!("players: unknown people {v}")),
                };
                Ok(Player {
                    people,
                    guest: (4..=31).contains(&number).then_some(number as u8),
                    start_x: r.u32()?,
                    start_y: r.u32()?,
                    name: text(r.bytes(33)?),
                })
            })
            .collect()
    }

    /// The small overview picture stored in the map.
    pub fn preview(&self) -> Result<Option<Picture>> {
        let Some(data) = self.section(part::PREVIEW) else {
            return Ok(None);
        };
        let mut r = Reader::new(&data);
        let size = r.u16()? as usize;
        r.u16()?; // unknown
        let rgba = r
            .bytes(size * size * 2)?
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|b| ColorFormat::Rgb565.rgba(u16::from_le_bytes([b[0], b[1]])))
            .collect();
        Ok(Some(Picture {
            width: size as u32,
            height: size as u32,
            offset_x: 0,
            offset_y: 0,
            rgba,
        }))
    }

    /// The width without reading the whole ground.
    pub fn size(&self) -> Result<u32> {
        let wanted = |p: &&Part| p.kind == part::AREA;
        let part = self.parts.iter().rfind(wanted);
        let part = part.ok_or_else(|| Error::NotFound("map part 6 (area)".into()))?;
        let head = Part {
            len: part.len.min(4),
            ..*part
        };
        Reader::new(&self.part_data(&head)).u32().map(|s| sides(s).0)
    }

    /// Width and height without reading the whole ground.
    pub fn sides(&self) -> Result<(u32, u32)> {
        let wanted = |p: &&Part| p.kind == part::AREA;
        let part = self.parts.iter().rfind(wanted);
        let part = part.ok_or_else(|| Error::NotFound("map part 6 (area)".into()))?;
        let head = Part { len: part.len.min(4), ..*part };
        Reader::new(&self.part_data(&head)).u32().map(sides)
    }

    pub fn area(&self) -> Result<Area> {
        let data = self.required(part::AREA, "area")?;
        let mut r = Reader::new(&data);
        let (size, height) = sides(r.u32()?);
        let count = (size as usize)
            .checked_mul(height as usize)
            .filter(|&n| n <= r.remaining() / 6)
            .ok_or_else(|| Error::Invalid(format!("area: size {size} but too little data")))?;
        let tiles = r
            .bytes(count * 6)?
            .as_chunks::<6>()
            .0
            .iter()
            .map(|t| Tile {
                height: t[0],
                landscape: t[1],
                object: t[2],
                owner: (t[3] != 255).then_some(t[3]),
                accessible: t[4],
                resource: t[5] >> 4,
                resource_amount: t[5] & 15,
            })
            .collect();
        Ok(Area { size, height, tiles })
    }

    /// Records of `size` bytes after a count; none if the part is missing.
    fn records<T>(
        &self,
        kind: u16,
        name: &str,
        size: usize,
        read: impl Fn(&[u8]) -> T,
    ) -> Result<Vec<T>> {
        let Some(data) = self.section(kind) else {
            return Ok(Vec::new());
        };
        let mut r = Reader::new(&data);
        let count = r.u32()? as usize;
        if count > r.remaining() / size {
            return invalid(format!("{name}: {count} records but too little data"));
        }
        let records = r.bytes(count * size)?;
        Ok(records.chunks_exact(size).map(read).collect())
    }

    pub fn buildings(&self) -> Result<Vec<MapBuilding>> {
        self.records(part::BUILDINGS, "buildings", 12, |b| {
            let (high, low) = (|i: usize| b[i] >> 4, |i: usize| b[i] & 15);
            MapBuilding {
                player: b[0],
                kind: b[1],
                x: u16::from_le_bytes([b[2], b[3]]),
                y: u16::from_le_bytes([b[4], b[5]]),
                swordsmen: [high(7), low(7), high(9)],
                bowmen: [low(9), high(8), low(8)],
                pikemen: [high(11), low(11), high(10)],
                manned: b[6] != 0,
                unknown: low(10),
            }
        })
    }

    pub fn settlers(&self) -> Result<Vec<MapSettler>> {
        self.records(part::SETTLERS, "settlers", 6, |b| MapSettler {
            player: b[0],
            kind: b[1],
            x: u16::from_le_bytes([b[2], b[3]]),
            y: u16::from_le_bytes([b[4], b[5]]),
        })
    }

    /// Goods lying on the ground.
    pub fn stacks(&self) -> Result<Vec<MapStack>> {
        self.records(part::STACKS, "stacks", 8, |b| MapStack {
            x: u16::from_le_bytes([b[0], b[1]]),
            y: u16::from_le_bytes([b[2], b[3]]),
            kind: b[4],
            count: b[5],
            unknown: [b[6], b[7]],
        })
    }

    /// `None` if the map has none; only used in single-player maps. The
    /// missions of the original campaigns have none: their goals are not in
    /// the map.
    pub fn win_conditions(&self) -> Result<Option<WinConditions>> {
        let Some(data) = self.section(part::WIN_CONDITIONS) else {
            return Ok(None);
        };
        let r = &mut Reader::new(&data);
        Ok(Some(WinConditions {
            defeat: group(r, 20, |r, player| Ok(flag(r)?.then_some(player)))?,
            destroy: group(r, 10, |r, _| {
                let (player, kind) = (r.u8()?, r.u8()?);
                Ok((player != 255).then_some((player, kind)))
            })?,
            conquer: group(r, 5, |r, _| {
                let used = r.u8()?;
                let point = (r.u16()?, r.u16()?);
                match used {
                    0 => Ok(None),
                    1 => Ok(Some(point)),
                    v => invalid(format!("{v} is not a yes/no value")),
                }
            })?,
            survive: group(r, 20, |r, player| {
                let minutes = r.u16()?;
                Ok((minutes > 0).then_some((player, minutes)))
            })?,
            produce: group(r, 3, |r, _| {
                let (amount, kind) = (r.u16()?, r.u8()?);
                Ok((amount > 0).then_some((kind, amount)))
            })?,
        }))
    }

    /// The team setups of the map in the order of their numbers. Found out by
    /// comparing the maps of the game: 33 bytes for the name, then two bytes
    /// for each player.
    pub fn team_setups(&self) -> Result<Vec<TeamSetup>> {
        let mut parts: Vec<&Part> = self
            .parts
            .iter()
            .filter(|p| p.kind == part::TEAMS)
            .collect();
        parts.sort_by_key(|p| p.number);
        let setup = |part: &Part| {
            let data = self.part_data(part);
            let r = &mut Reader::new(&data);
            let name = text(r.bytes(33)?);
            let mut places = Vec::new();
            while r.remaining() > 0 {
                let (team, player) = (r.u8()?, r.u8()?);
                let player = match player {
                    1 => PlayerKind::Human,
                    2 => PlayerKind::Computer,
                    _ => PlayerKind::Anybody,
                };
                places.push(TeamPlace { team, player });
            }
            Ok(TeamSetup { name, places })
        };
        parts.into_iter().map(setup).collect()
    }

    /// Story and task of the map.
    pub fn quest_text(&self) -> Option<String> {
        self.section(part::QUEST_TEXT).map(|d| text(&d))
    }

    pub fn quest_tip(&self) -> Option<String> {
        self.section(part::QUEST_TIP).map(|d| text(&d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(version: u32, parts: &[(u16, Vec<u8>)]) -> Vec<u8> {
        let parts: Vec<_> = parts.iter().map(|p| (p.0, 0, p.1.clone())).collect();
        let mut d = write::file(MapVersion::Amazons, &parts);
        d[4..8].copy_from_slice(&version.to_le_bytes());
        d
    }

    fn ints(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    fn sample() -> Vec<u8> {
        let mut players = ints(&[3, 10, 20]);
        players.extend(b"Abc");
        players.resize(45, 0);
        players.extend(ints(&[255, 30, 40]));
        players.resize(90, 0);
        let mut area = ints(&[2]);
        area.extend([225, 16, 68, 255, 1, 0x13]);
        area.extend([0, 7, 0, 1, 0, 0].repeat(3));
        let mut buildings = ints(&[1]);
        buildings.extend([1, 15, 5, 0, 6, 1, 0, 0x12, 0x56, 0x34, 0x90, 0x78]);
        let mut settlers = ints(&[1]);
        settlers.extend([1, 5, 1, 0, 2, 0]);
        let mut stacks = ints(&[1]);
        stacks.extend([1, 0, 2, 0, 10, 8, 0, 0]);
        let mut win = vec![0; 119];
        (win[0], win[2]) = (1, 1);
        win[21] = 1;
        win[22..42].fill(255);
        win[22..24].copy_from_slice(&[1, 15]);
        win[42..48].copy_from_slice(&[1, 1, 7, 0, 9, 1]);
        win[68..71].copy_from_slice(&[1, 120, 0]);
        win[109..113].copy_from_slice(&[1, 0x2c, 1, 10]);
        let mut teams = b"1 on 1".to_vec();
        teams.resize(33, 0);
        teams.extend([0, 1, 1, 2]);
        build(
            11,
            &[
                (1555, vec![1, 2, 3]), // random filling
                (part::MAP_INFO, ints(&[1, 2, 3, 0, 0, 0])),
                (part::PLAYERS, players),
                (part::PREVIEW, vec![1, 0, 0, 0, 0, 0xf8]),
                (part::AREA, area),
                (part::SETTLERS, settlers),
                (part::BUILDINGS, buildings),
                (part::STACKS, stacks),
                (part::WIN_CONDITIONS, win),
                (part::TEAMS, teams),
                (part::QUEST_TEXT, b"Gr\xfc\xdfe.\0junk".to_vec()),
            ],
        )
    }

    fn read_all(m: &MapFile) -> Vec<Error> {
        [
            m.info().err(),
            m.players().err(),
            m.preview().err(),
            m.size().err(),
            m.area().err(),
            m.buildings().err(),
            m.settlers().err(),
            m.stacks().err(),
            m.win_conditions().err(),
            m.team_setups().err(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    #[test]
    fn whole_map() {
        let m = MapFile::parse(sample()).unwrap();
        assert!(m.checksum_ok);
        assert_eq!((m.version, m.parts.len()), (MapVersion::Amazons, 11));
        let info = m.info().unwrap();
        assert!(info.single_player);
        assert_eq!((info.player_count, info.start_goods), (2, StartGoods::High));
        let p = m.players().unwrap();
        assert_eq!(
            (p[0].people, p[0].name.as_str()),
            (Some(People::Amazon), "Abc")
        );
        assert_eq!((p[1].people, p[1].start_x, p[1].start_y), (None, 30, 40));
        assert_eq!(m.preview().unwrap().unwrap().rgba, [255, 0, 0, 255]);
        assert_eq!(m.size().unwrap(), 2);
        let area = m.area().unwrap();
        let t = area.tile(0, 0).unwrap();
        assert_eq!((t.height, t.object, t.owner), (225, 68, None));
        assert_eq!((t.resource, t.resource_amount), (1, 3));
        assert_eq!(t.landscape_type(), Some(Landscape::Grass));
        assert_eq!(area.tile(1, 1).unwrap().owner, Some(1));
        assert!(area.tile(2, 0).is_none() && area.tile(0, 2).is_none());
        let b = m.buildings().unwrap()[0];
        assert_eq!((b.player, b.kind, b.x, b.y), (1, 15, 5, 262));
        assert_eq!(
            (b.swordsmen, b.bowmen, b.pikemen),
            ([1, 2, 3], [4, 5, 6], [7, 8, 9])
        );
        assert_eq!(m.settlers().unwrap()[0].kind, 5);
        assert_eq!(m.stacks().unwrap()[0].count, 8);
        let w = m.win_conditions().unwrap().unwrap();
        assert_eq!(w.defeat, Some(vec![1]));
        assert_eq!(w.destroy, Some(vec![(1, 15)]));
        assert_eq!(w.conquer, Some(vec![(7, 265)]));
        assert_eq!(w.survive, Some(vec![(0, 120)]));
        assert_eq!(w.produce, Some(vec![(10, 300)]));
        let teams = &m.team_setups().unwrap()[0];
        assert_eq!(teams.name, "1 on 1");
        let place = |team, player| TeamPlace { team, player };
        assert_eq!(
            teams.places,
            [place(0, PlayerKind::Human), place(1, PlayerKind::Computer)]
        );
        assert_eq!(m.quest_text().unwrap(), "Grüße.");
        assert_eq!(m.quest_tip(), None);
    }

    #[test]
    fn written_as_read() {
        let m = MapFile::parse(sample()).unwrap();
        let same = |kind, data| assert_eq!(m.section(kind).unwrap(), data, "part {kind}");
        same(part::MAP_INFO, write::info(&m.info().unwrap()));
        same(part::PLAYERS, write::players(&m.players().unwrap()));
        same(part::PREVIEW, write::preview(1, &[[255, 0, 0]]));
        same(part::AREA, write::area(&m.area().unwrap()));
        same(part::SETTLERS, write::settlers(&m.settlers().unwrap()));
        same(part::BUILDINGS, write::buildings(&m.buildings().unwrap()));
        same(part::STACKS, write::stacks(&m.stacks().unwrap()));
        same(part::TEAMS, write::team_setup(&m.team_setups().unwrap()[0]));
        assert_eq!(write::text("Gr\u{fc}\u{df}e\u{2026}"), b"Gr\xfc\xdfe?\0");
    }

    #[test]
    fn unused_conditions_are_none() {
        let win = (part::WIN_CONDITIONS, vec![0; 119]);
        let m = MapFile::parse(build(10, &[win])).unwrap();
        assert_eq!(m.win_conditions().unwrap(), Some(WinConditions::default()));
    }

    #[test]
    fn bad_files() {
        let mut d = sample();
        d[21] ^= 0x10; // (a few single bits do go unnoticed)
        assert!(!MapFile::parse(d).unwrap().checksum_ok);
        assert!(MapFile::parse(build(9, &[])).is_err());
        assert!(MapFile::parse(build(10, &[])).is_err());
        // counts and sizes larger than the data
        for kind in [part::AREA, part::BUILDINGS, part::SETTLERS, part::STACKS] {
            let m = MapFile::parse(build(10, &[(kind, ints(&[u32::MAX, 0, 0, 0]))])).unwrap();
            assert!(!read_all(&m).is_empty());
        }
    }

    #[test]
    fn damage_never_panics() {
        let good = sample();
        for n in 0..good.len() {
            if let Ok(m) = MapFile::parse(good[..n].to_vec()) {
                read_all(&m);
            }
        }
        for i in 0..good.len() {
            for v in [0, 1, 0x7f, 0xff] {
                let mut bad = good.clone();
                bad[i] = v;
                if let Ok(m) = MapFile::parse(bad) {
                    read_all(&m);
                }
            }
        }
    }
}

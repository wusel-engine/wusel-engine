// SPDX-License-Identifier: GPL-3.0-or-later

//! Saved games (`SAVE0.DS` to `SAVE9.DS`) and the list of their names
//! (`ARCHIV.DS`). Read is what is understood: enough to show the world, its
//! parties and their buildings, not to go on playing.

use crate::{
    Error, Result, invalid,
    content::{Building, Job, object},
    map::{Cell, Map, MapNumber, Mineral, Size},
    reader::Reader,
};
use std::path::Path;

const HEADER: usize = 250;
const PLAYER: usize = 8628;
pub const PLAYERS: usize = 4;
const SLOTS: usize = 10;
const SLOT_NAME: usize = 14;

/// Names of the ten saved games, `None` for free ones.
pub fn slots(data: &[u8]) -> Result<[Option<String>; SLOTS]> {
    let mut r = Reader::new(data);
    let mut out = [const { None }; SLOTS];
    for slot in &mut out {
        let name = ascii(r.bytes(SLOT_NAME)?);
        r.u8()?;
        *slot = (r.u8()? != 0).then_some(name);
    }
    Ok(out)
}

fn ascii(bytes: &[u8]) -> String {
    let char = |&b: &u8| if b.is_ascii_graphic() { b as char } else { ' ' };
    bytes.iter().map(char).collect::<String>().trim().to_owned()
}

/// A party as chosen before the game. The values go from 0 to 40.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Party {
    pub face: u8,
    pub intelligence: u8,
    pub supplies: u8,
    pub growth: u8,
}

/// Settings and results of a party. Shares are 0 to 65535.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    pub is_computer: bool,
    pub plays: bool,
    pub has_castle: bool,
    /// Shovel, hammer, rod, cleaver, scythe, axe, saw, pick, pincers.
    pub tool_shares: [u16; 9],
    /// For each good its place, 26 is the first to be carried.
    pub transport_order: [u8; 26],
    pub evacuation_order: [u8; 26],
    /// By number of the [`Job`].
    pub settlers: [u16; 27],
    /// Garrison for each of the four threat levels: full in the high half of
    /// the byte, least in the low half.
    pub garrisons: [u8; 4],
    /// By building number - 1; the castle is not counted.
    pub finished: [u16; 23],
    pub unfinished: [u16; 23],
    pub building_score: u32,
    pub military_score: u32,
    /// Ticks from one new settler to the next.
    pub settler_interval: u16,
    pub knight_share: u16,
    /// Stone, coal, iron and gold mine.
    pub food_shares: [u16; 4],
    /// Building, boats, tools.
    pub plank_shares: [u16; 3],
    /// Tools, weapons.
    pub steel_shares: [u16; 2],
    /// Steel, gold, weapons.
    pub coal_shares: [u16; 3],
    /// Pigs, mill.
    pub wheat_shares: [u16; 2],
}

/// What parties have made of a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Land {
    pub owner: Option<u8>,
    /// Roads from here, one bit per [`crate::map::Direction`]. A house has a
    /// short one to its flag, down right.
    pub roads: u8,
    /// Number of the flag or building here; the cell's object says which.
    pub record: Option<u16>,
    /// Player whose carrier stands here without work.
    pub idle_carrier: Option<u8>,
    /// Number of the settler here, 0 for none.
    pub settler: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settler {
    pub player: u8,
    pub job: Job,
    pub animation: u8,
    /// Runs down to 0, see [`crate::animation`].
    pub counter: u16,
    pub cell: usize,
    pub activity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flag {
    pub player: u8,
    /// One bit per [`crate::map::Direction`], without the way to a house.
    pub roads: u8,
    /// Numbers of the goods that lie here, 0 for a free place.
    pub goods: [u8; 8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct House {
    pub player: u8,
    pub kind: Building,
    pub finished: bool,
    pub burning: bool,
    pub active: bool,
    pub threat: u8,
    pub cell: usize,
    pub flag: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stock {
    pub player: u8,
    pub flag: u16,
    pub building: u16,
    /// By number of the good - 1.
    pub goods: [u16; 26],
    /// Settlers without a job.
    pub free_settlers: u16,
    /// By number of the [`Job`].
    pub settlers: [u16; 27],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    /// Ticks since the start.
    pub time: u32,
    pub random: [u16; 3],
    /// Numbers of the training game and mission, as stored.
    pub training: u16,
    pub mission: u16,
    pub password: String,
    pub map_number: MapNumber,
    pub parties: [Party; PLAYERS],
    pub players: [Player; PLAYERS],
    pub map: Map,
    /// One per cell of the map.
    pub land: Vec<Land>,
    /// Records by number, `None` where one is not used.
    pub settlers: Vec<Option<Settler>>,
    pub flags: Vec<Option<Flag>>,
    pub buildings: Vec<Option<House>>,
    pub stocks: Vec<Option<Stock>>,
}

impl Save {
    pub fn open(path: &Path) -> Result<Self> {
        Self::parse(&crate::read_file(path)?)
    }

    pub fn parse(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let header = r.bytes(HEADER)?;
        let word = |at| Reader::at(header, at).u16();
        let size = Size::new(u8::try_from(word(190)?).unwrap_or(0))?;
        let choice = |at: usize| Party {
            face: header[at],
            intelligence: header[at + 4],
            supplies: header[at + 8],
            growth: header[at + 12],
        };
        let mut parties = std::array::from_fn(|i| choice(144 + i));
        let mut players = Vec::new();
        let mut humans = 0;
        for party in &mut parties {
            let player = player(r.bytes(PLAYER)?)?;
            if player.plays && !player.is_computer && humans < 2 {
                // these play with other values than the computer in their place
                party.supplies = header[160 + humans];
                party.growth = header[162 + humans];
                humans += 1;
            }
            players.push(player);
        }
        let players = players.try_into().map_err(|_| Error::Eof(r.pos()))?;
        let (map, land) = cells(&mut r, size)?;
        let save = Self {
            time: Reader::at(header, 68).u32()?,
            random: Reader::at(header, 84).u16s()?,
            training: word(122)?,
            mission: word(124)?,
            password: ascii(&header[128..136]),
            map_number: MapNumber(Reader::at(header, 138).u16s()?),
            parties,
            players,
            map,
            land,
            settlers: records(&mut r, 1, word(94)?, 16, |r| settler(r, size))?,
            flags: records(&mut r, 1, word(90)?, 70, flag)?,
            buildings: records(&mut r, 1, word(92)?, 18, |r| building(r, size))?,
            stocks: records(&mut r, 0, word(174)?, 120, stock)?,
        };
        if r.remaining() != 0 {
            return invalid("saved game is longer than it should be");
        }
        Ok(save)
    }
}

fn player(data: &[u8]) -> Result<Player> {
    let at = |offset| Reader::at(data, offset);
    let bits = at(130).u16()?;
    Ok(Player {
        is_computer: bits & 0x80 != 0,
        plays: bits & 0x40 != 0,
        has_castle: bits & 1 != 0,
        tool_shares: at(0).u16s()?,
        transport_order: at(44).array()?,
        evacuation_order: at(224).array()?,
        settlers: at(70).u16s()?,
        garrisons: at(124).array()?,
        finished: at(132).u16s()?,
        unfinished: at(178).u16s()?,
        building_score: at(406).u32()?,
        military_score: at(410).u32()?,
        settler_interval: at(418).u16()?,
        knight_share: at(420).u16()?,
        food_shares: at(448).u16s()?,
        plank_shares: at(456).u16s()?,
        steel_shares: at(462).u16s()?,
        coal_shares: at(466).u16s()?,
        wheat_shares: at(472).u16s()?,
    })
}

/// Each row is stored twice: first what the land is, then what is on it.
fn cells(r: &mut Reader, size: Size) -> Result<(Map, Vec<Land>)> {
    let row_size = size.columns() * 4;
    let mut data = Reader::new(r.bytes(size.rows() * row_size * 2)?);
    let mut cells = Vec::with_capacity(size.cells());
    let mut land = Vec::with_capacity(size.cells());
    for _ in 0..size.rows() {
        let ground = data.bytes(row_size)?.chunks_exact(4);
        let things = data.bytes(row_size)?.chunks_exact(4);
        for (g, t) in ground.zip(things) {
            let object = g[3] & 0x7F;
            let (up, down) = (g[2] >> 4, g[2] & 15);
            let has_record = (object::FLAG..=object::CASTLE).contains(&object);
            let mineral = if has_record { None } else { Mineral::from_number(t[0] >> 5) };
            cells.push(Cell {
                height: g[1] & 0x1F,
                up,
                down,
                object,
                mineral,
                amount: if has_record { 0 } else { t[0] & 0x1F },
            });
            land.push(Land {
                owner: (g[1] & 0x80 != 0).then_some(g[1] >> 5 & 3),
                roads: g[0] & 0x3F,
                record: has_record.then(|| u16::from_le_bytes([t[0], t[1]])),
                idle_carrier: (!has_record && t[1] & 0x80 != 0).then_some(t[1] & 3),
                settler: u16::from_le_bytes([t[2], t[3]]),
            });
        }
    }
    Ok((Map { size, cells }, land))
}

/// `count` records after a table with one bit for each that is used. Those
/// before `first` are only there because their number means "none".
fn records<T>(
    r: &mut Reader,
    first: usize,
    count: u16,
    size: usize,
    read: impl Fn(&mut Reader) -> Result<T>,
) -> Result<Vec<Option<T>>> {
    let count = count as usize;
    let used = r.bytes(count.div_ceil(32) * 4)?;
    let data = r.bytes(count * size)?;
    data.chunks_exact(size)
        .enumerate()
        .map(|(i, record)| {
            let is_used = i >= first && used[i / 8] << (i % 8) & 0x80 != 0;
            is_used.then(|| read(&mut Reader::new(record))).transpose()
        })
        .collect()
}

/// Places are stored as byte offsets into the map.
fn place(r: &mut Reader, size: Size) -> Result<usize> {
    let words = r.u32()? as usize / 4;
    let (column, row) = (words % (2 * size.columns()), words / (2 * size.columns()));
    Ok(size.index(column as i32, (row % size.rows()) as i32))
}

fn settler(r: &mut Reader, size: Size) -> Result<Settler> {
    let who = r.u8()?;
    let animation = r.u8()?;
    let counter = r.u16()?;
    let cell = place(r, size)?;
    r.u16()?;
    let job = (who >> 2 & 31) as usize;
    Ok(Settler {
        player: who & 3,
        job: Job::from_number(job)
            .ok_or_else(|| Error::Invalid(format!("settler with job {job}")))?,
        animation,
        counter,
        cell,
        activity: r.u8()?,
    })
}

fn flag(r: &mut Reader) -> Result<Flag> {
    r.bytes(3)?;
    let roads = r.u8()?;
    r.bytes(8)?;
    let goods: [u8; 8] = r.array()?;
    Ok(Flag { player: roads >> 6, roads: roads & 0x3F, goods: goods.map(|g| g & 31) })
}

fn building(r: &mut Reader, size: Size) -> Result<House> {
    let cell = place(r, size)?;
    let (what, state) = (r.u8()?, r.u8()?);
    let number = (what >> 2 & 31) as usize;
    let kind = Building::from_number(number)
        .ok_or_else(|| Error::Invalid(format!("building of type {number}")))?;
    Ok(House {
        player: what & 3,
        kind,
        finished: what & 0x80 == 0,
        burning: state & 0x20 != 0,
        active: state & 0x10 != 0,
        threat: state & 3,
        cell,
        flag: r.u16()?,
    })
}

fn stock(r: &mut Reader) -> Result<Stock> {
    let player = r.u8()? & 3;
    r.u8()?;
    let (flag, building) = (r.u16()?, r.u16()?);
    let goods = r.u16s()?;
    r.bytes(6)?;
    Ok(Stock { player, flag, building, goods, free_settlers: r.u16()?, settlers: r.u16s()? })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CELLS: usize = 1024;

    fn put(data: &mut [u8], at: usize, bytes: &[u8]) {
        data[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// Size 1; player 0 is human, with a hut at 3,2 and its flag at 4,3.
    fn sample() -> Vec<u8> {
        let mut f = vec![0; HEADER + PLAYERS * PLAYER + CELLS * 8];
        put(&mut f, 68, &6000u32.to_le_bytes());
        put(&mut f, 84, &[1, 0, 2, 0, 3, 0]);
        for (at, count) in [(90, 2), (92, 2), (94, 2), (174, 1), (124, 7), (190, 1)] {
            put(&mut f, at, &[count, 0]);
        }
        put(&mut f, 128, b"START   ");
        put(&mut f, 138, &[0xaa, 0x3e, 0x0e, 0x99, 0xd3, 0xfd]);
        put(&mut f, 144, &[12, 3, 0, 0, 40, 18, 0, 0, 1, 2, 0, 0, 4, 5, 0, 0, 30, 0, 31, 0]);
        for (player, bits) in [(0, 0x41), (1, 0xC1)] {
            let at = HEADER + player * PLAYER;
            put(&mut f, at + 130, &[bits]);
            put(&mut f, at + 132 + 2 * 10, &[1, 0]); // one hut
            put(&mut f, at + 418, &[0x0A, 0x05]);
            put(&mut f, at + 472, &[0xFF, 0xFF, 0x34, 0x12]);
        }
        let map = HEADER + PLAYERS * PLAYER;
        let row = |row: usize| map + row * 32 * 8;
        // coal, amount 9, below an idle carrier of player 2 and settler 1
        put(&mut f, row(0), &[0, 0x80 | 2 << 5 | 17, 0xB5, 8]);
        put(&mut f, row(0) + 32 * 4, &[3 << 5 | 9, 0x82, 1, 0]);
        put(&mut f, row(2) + 3 * 4, &[2, 0x85, 0x55, object::SMALL_BUILDING]);
        put(&mut f, row(2) + (32 + 3) * 4, &[1, 0, 0, 0]);
        put(&mut f, row(3) + 4 * 4, &[0x14, 0x85, 0x55, object::FLAG]);
        put(&mut f, row(3) + (32 + 4) * 4, &[1, 0, 0, 0]);
        // the last cell: water with 7 fish
        put(&mut f, row(31) + 31 * 4, &[0, 0, 0, 0x80]);
        put(&mut f, row(31) + 63 * 4, &[7, 0, 0, 0]);

        let two = [0xC0, 0, 0, 0]; // both records are used
        f.extend(two);
        f.extend([0; 16]);
        f.extend([2 << 2 | 1, 124, 0x10, 0, 0, 0, 0, 0, 5, 0, 9, 0, 0, 0, 0, 0]);
        f.extend(two);
        f.extend([0; 70]);
        let mut flag = [0; 70];
        flag[3] = 4;
        flag[12..14].copy_from_slice(&[7 | 2 << 5, 26]);
        f.extend(flag);
        f.extend(two);
        f.extend([0; 18]);
        let place = ((2 * 64 + 3) * 4u32).to_le_bytes();
        f.extend(place);
        f.extend([11 << 2 | 0x80, 0x12, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 1]);
        f.extend([0x80, 0, 0, 0]);
        let mut stock = [0; 120];
        stock[0] = 1;
        stock[6 + 25 * 2] = 8;
        stock[64] = 5;
        stock[118] = 6;
        f.extend(stock);
        f
    }

    #[test]
    fn everything() {
        let s = Save::parse(&sample()).unwrap();
        assert_eq!((s.time, s.random, s.mission, &s.password[..]), (6000, [1, 2, 3], 7, "START"));
        assert_eq!(s.map_number.to_string(), "3638454124726488");
        // the human has other supplies and growth than the computer would have
        assert_eq!(s.parties[0], Party { face: 12, intelligence: 40, supplies: 30, growth: 31 });
        assert_eq!(s.parties[1], Party { face: 3, intelligence: 18, supplies: 2, growth: 5 });
        assert!(s.players[0].plays && !s.players[0].is_computer && s.players[1].is_computer);
        assert!(!s.players[2].plays);
        assert_eq!(s.players[1].finished[Building::Hut.number() - 1], 1);
        assert_eq!(s.players[1].settler_interval, 1290);
        assert_eq!(s.players[1].wheat_shares, [0xFFFF, 0x1234]);

        let (cell, land) = (s.map.cells[0], s.land[0]);
        assert_eq!((cell.height, cell.up, cell.down, cell.object), (17, 11, 5, 8));
        assert_eq!((cell.mineral, cell.amount), (Some(Mineral::Coal), 9));
        assert_eq!((land.owner, land.idle_carrier, land.settler), (Some(2), Some(2), 1));
        assert_eq!((s.map.cell(-1, -1).amount, s.map.cell(-1, -1).mineral), (7, None));
        let house = s.buildings[1].unwrap();
        assert_eq!((house.kind, house.finished, house.threat), (Building::Hut, false, 2));
        assert_eq!((house.cell, house.active, house.burning), (2 * 32 + 3, true, false));
        assert_eq!(s.land[house.cell].record, Some(1));
        assert_eq!(s.map.cells[house.cell].amount, 0);
        let flag = s.flags[1].unwrap();
        assert_eq!((flag.roads, flag.goods[..3].to_vec()), (4, vec![7, 26, 0]));
        let settler = s.settlers[1].unwrap();
        assert_eq!((settler.player, settler.job, settler.animation), (1, Job::Digger, 124));
        assert_eq!((settler.counter, settler.activity), (16, 9));
        let stock = s.stocks[0].as_ref().unwrap();
        assert_eq!((stock.player, stock.goods[25], stock.free_settlers), (1, 8, 5));
        assert_eq!(stock.settlers[26], 6);
        assert!(s.settlers[0].is_none() && s.flags[0].is_none() && s.buildings[0].is_none());
    }

    #[test]
    fn damaged() {
        let f = sample();
        let map = HEADER + PLAYERS * PLAYER;
        let interesting = (0..HEADER + 500).chain(map..map + 300).chain(f.len() - 300..f.len());
        for n in interesting.clone().chain((0..f.len()).step_by(997)) {
            assert!(Save::parse(&f[..n]).is_err(), "{n}");
        }
        for n in interesting {
            for v in [0, 1, 0x7F, 0x80, 0xFF] {
                let mut f = f.clone();
                f[n] = v;
                let _ = Save::parse(&f);
            }
        }
        assert!(Save::parse(&[&f[..], &[0]].concat()).is_err());
        // a building that does not exist
        let mut f = f.clone();
        let at = f.len() - 124 - 18 + 4;
        f[at] = 25 << 2;
        assert!(Save::parse(&f).is_err());
    }

    #[test]
    fn names() {
        let mut f = Vec::new();
        for i in 0..10 {
            f.extend(b"MY GAME       \xFF");
            f.push((i % 2 == 0) as u8);
        }
        let s = slots(&f).unwrap();
        assert_eq!((s[0].as_deref(), s[1].as_deref()), (Some("MY GAME"), None));
        assert!(slots(&f[1..]).is_err());
    }
}

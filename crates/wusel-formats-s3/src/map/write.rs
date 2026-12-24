// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing maps: the parts from what [`MapFile`](super::MapFile) reads, and
//! the file from its parts. What nobody knows the meaning of is written as it
//! was read; for new maps it is what most of the game's own maps have.

use super::*;

/// Name of a player or a choice of teams, with the zero at its end.
const NAME: usize = 33;

/// The opposite of [`decrypt`].
fn encrypt(plain: &[u8], key: u8) -> Vec<u8> {
    let mut key = key;
    let one = |&b: &u8| {
        let c = b ^ key;
        key = key << 1 ^ b;
        c
    };
    plain.iter().map(one).collect()
}

/// A map file from its parts: type, number and contents.
pub fn file(version: MapVersion, parts: &[(u16, u16, Vec<u8>)]) -> Vec<u8> {
    let version: u32 = match version {
        MapVersion::Original => 10,
        MapVersion::Amazons => 11,
    };
    let mut out = vec![0; 4];
    out.extend(version.to_le_bytes());
    for (kind, number, plain) in parts {
        out.extend(kind.to_le_bytes());
        out.extend(number.to_le_bytes());
        out.extend((plain.len() as u32 + 8).to_le_bytes());
        out.extend(encrypt(plain, *kind as u8));
    }
    // the end of the list; the checksum counts whole groups of four bytes
    out.extend([0; 8]);
    out.resize(out.len().next_multiple_of(4), 0);
    let sum = checksum(&out);
    out[..4].copy_from_slice(&sum.to_le_bytes());
    out
}

fn ints(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// ISO 8859-1; what it does not have becomes a question mark.
fn bytes(s: &str) -> impl Iterator<Item = u8> {
    s.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).filter(|b| *b != 0)
}

/// Whether the game can show this letter.
pub fn has_letter(c: char) -> bool {
    u8::try_from(c).is_ok_and(|b| b != 0)
}

fn name(s: &str) -> Vec<u8> {
    let mut out: Vec<u8> = bytes(s).take(NAME - 1).collect();
    out.resize(NAME, 0);
    out
}

pub fn text(s: &str) -> Vec<u8> {
    bytes(s).chain([0]).collect()
}

pub fn info(i: &MapInfo) -> Vec<u8> {
    let goods = match i.start_goods {
        StartGoods::Low => 1,
        StartGoods::Medium => 2,
        StartGoods::High => 3,
    };
    ints(&[i.single_player.into(), i.player_count, goods, 0, 0, 0])
}

pub fn players(all: &[Player]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in all {
        let people = match p.people {
            Some(People::Roman) => 0,
            Some(People::Egyptian) => 1,
            Some(People::Asian) => 2,
            Some(People::Amazon) => 3,
            None => p.guest.map_or(255, u32::from),
        };
        out.extend(ints(&[people, p.start_x, p.start_y]));
        out.extend(name(&p.name));
    }
    out
}

pub fn team_setup(t: &TeamSetup) -> Vec<u8> {
    let mut out = name(&t.name);
    for p in &t.places {
        let player = match p.player {
            PlayerKind::Anybody => 0,
            PlayerKind::Human => 1,
            PlayerKind::Computer => 2,
        };
        out.extend([p.team, player]);
    }
    out
}

/// `rgb`: `side` rows of `side` pixels.
pub fn preview(side: u16, rgb: &[[u8; 3]]) -> Vec<u8> {
    let mut out = side.to_le_bytes().to_vec();
    out.extend([0, 0]);
    for [r, g, b] in rgb.iter().map(|c| c.map(u16::from)) {
        out.extend((r >> 3 << 11 | g >> 2 << 5 | b >> 3).to_le_bytes());
    }
    out
}

pub fn area(a: &Area) -> Vec<u8> {
    let mut out = ints(&[if a.height == a.size { a.size } else { a.height << 16 | a.size }]);
    out.reserve(a.tiles.len() * 6);
    for t in &a.tiles {
        let resource = t.resource << 4 | t.resource_amount & 15;
        out.extend([t.height, t.landscape, t.object, t.owner.unwrap_or(255), t.accessible, resource]);
    }
    out
}

fn records<T, const N: usize>(all: &[T], one: impl Fn(&T) -> [u8; N]) -> Vec<u8> {
    let mut out = ints(&[all.len() as u32]);
    out.extend(all.iter().flat_map(one));
    out
}

pub fn settlers(all: &[MapSettler]) -> Vec<u8> {
    records(all, |s| {
        let ([x, x2], [y, y2]) = (s.x.to_le_bytes(), s.y.to_le_bytes());
        [s.player, s.kind, x, x2, y, y2]
    })
}

pub fn buildings(all: &[MapBuilding]) -> Vec<u8> {
    records(all, |b| {
        let ([x, x2], [y, y2]) = (b.x.to_le_bytes(), b.y.to_le_bytes());
        // the numbers have half a byte each
        let pair = |high: u8, low: u8| high.min(15) << 4 | low.min(15);
        let (sword, bow, pike) = (b.swordsmen, b.bowmen, b.pikemen);
        [
            b.player, b.kind, x, x2, y, y2, b.manned.into(),
            pair(sword[0], sword[1]), pair(bow[1], bow[2]), pair(sword[2], bow[0]), pair(pike[2], b.unknown), pair(pike[0], pike[1]),
        ]
    })
}

pub fn stacks(all: &[MapStack]) -> Vec<u8> {
    records(all, |s| {
        let ([x, x2], [y, y2]) = (s.x.to_le_bytes(), s.y.to_le_bytes());
        [x, x2, y, y2, s.kind, s.count, s.unknown[0], s.unknown[1]]
    })
}

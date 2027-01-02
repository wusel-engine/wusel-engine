// SPDX-License-Identifier: GPL-3.0-or-later

//! The lands of the lessons: an island each, drawn by a few circles, always the same.

use super::{HOME, LESSONS, Need};
use wusel_formats_s2::Map;
use wusel_s2::data::BuildingType;
use wusel_s2::geometry::{Pt, Size};

/// The neighbour's only house besides the headquarters. So near to the pupil's border that all soldiers
/// of a house there can go.
pub(super) const BARRACKS: (u16, u16) = (47, 32);

/// Middle and radius.
type Circle = (u16, u16, u32);

struct Drawing {
    size: (u16, u16),
    starts: &'static [(u16, u16)],
    /// Everything else is sea.
    land: &'static [Circle],
    lakes: &'static [Circle],
    /// With coal and iron.
    mountains: &'static [Circle],
    hills: &'static [Circle],
    woods: &'static [Circle],
    rocks: &'static [Circle],
    /// Deer live here.
    game: &'static [Circle],
}

const USUAL: Drawing = Drawing {
    size: (64, 64),
    starts: &[HOME],
    land: &[(32, 32, 20)],
    lakes: &[],
    mountains: &[],
    hills: &[(22, 42, 5), (44, 42, 5)],
    woods: &[],
    rocks: &[],
    game: &[],
};

static DRAWINGS: [Drawing; LESSONS.len()] = [
    // a little of everything to look at
    Drawing {
        lakes: &[(25, 39, 3)],
        mountains: &[(42, 27, 4)],
        woods: &[(37, 38, 3), (22, 24, 4), (33, 18, 3)],
        rocks: &[(26, 27, 2)],
        game: &[(24, 26, 4)],
        ..USUAL
    },
    // wood
    Drawing { woods: &[(37, 26, 3), (20, 30, 4), (36, 46, 3)], game: &[(20, 30, 5)], ..USUAL },
    // stones and roads
    Drawing { woods: &[(44, 26, 4), (20, 38, 3)], rocks: &[(26, 27, 2), (41, 38, 2)], ..USUAL },
    // food
    Drawing { lakes: &[(26, 38, 3)], woods: &[(42, 24, 3), (22, 22, 3)], game: &[(40, 26, 4), (23, 24, 3)], ..USUAL },
    // mines
    Drawing { mountains: &[(39, 29, 4)], hills: &[(22, 42, 5)], woods: &[(22, 26, 3), (40, 44, 3)], ..USUAL },
    // soldiers
    Drawing {
        size: (96, 64),
        starts: &[(28, 32), (68, 32)],
        land: &[(28, 32, 16), (48, 32, 12), (68, 32, 14)],
        hills: &[(24, 43, 4), (70, 43, 4)],
        woods: &[(20, 26, 3), (47, 24, 3), (76, 27, 3)],
        rocks: &[(22, 38, 2)],
        ..USUAL
    },
    // stores, catapults, ships: the coast as near that a harbour has room within the borders
    Drawing {
        land: &[(25, 32, 14), (54, 32, 6)],
        hills: &[(18, 41, 4)],
        woods: &[(18, 24, 3), (54, 30, 2)],
        rocks: &[(20, 37, 2)],
        ..USUAL
    },
    // donkeys
    Drawing { woods: &[(44, 24, 3), (20, 24, 3)], rocks: &[(42, 41, 2)], ..USUAL },
];

// Numbers of the ground in the original's files, in its green land.
const WATER: u8 = 5;
const MEADOWS: [u8; 3] = [8, 9, 10];
const FLOWERS: u8 = 15;
const ROCK: [u8; 4] = [1, 11, 12, 13];
/// Added to the first ground where a harbour can be built.
const HARBOR: u8 = 0x40;

// What lies in the ground.
const WELL: u8 = 0x21;
const COAL: u8 = 0x47;
const IRON: u8 = 0x4F;
const FISH: u8 = 0x87;

const DEER: u8 = 4;
const LEVEL: u8 = 10;

/// Always the same number for the same place.
fn chance(p: Pt, of: u32) -> u32 {
    let mut n = u32::from(p.x).wrapping_mul(0x9E37_79B1) ^ u32::from(p.y).wrapping_mul(0x85EB_CA77);
    n ^= n >> 15;
    n = n.wrapping_mul(0x2C1B_3C6D);
    n ^= n >> 13;
    n % of
}

/// The land of a lesson, from 1.
pub(super) fn draw(number: usize) -> wusel_formats_s2::Result<Map> {
    let d = &DRAWINGS[number - 1];
    let size = Size::new(d.size.0, d.size.1);
    let far = |p: Pt, &(x, y, _): &Circle| size.distance(p, Pt::new(x, y));
    let within = |p: Pt, all: &[Circle]| all.iter().any(|c| far(p, c) <= c.2);
    // how high it is above everything else there, one step for each node
    let above = |p: Pt, all: &[Circle]| all.iter().map(|c| (c.2 + 1).saturating_sub(far(p, c)).min(3)).max().unwrap_or(0) as u8;
    let dry = |p: Pt| within(p, d.land) && !within(p, d.lakes);
    let to_start = |p: Pt| d.starts.iter().map(|&(x, y)| size.distance(p, Pt::new(x, y))).min().unwrap_or(0);

    let ground = |p: Pt| match () {
        _ if !dry(p) => WATER,
        _ if within(p, d.mountains) => ROCK[chance(p, 4) as usize],
        _ if chance(p, 9) == 0 => FLOWERS,
        _ => MEADOWS[chance(p, 3) as usize],
    };
    // one triangle of each place hangs below it and one lies to the right of that
    let wet = |p: Pt| {
        use wusel_s2::geometry::Dir;
        let [w, nw, ne] = [Dir::W, Dir::NW, Dir::NE].map(|to| size.neighbour(p, to));
        [p, w, nw, ne].map(|q| !dry(q))
    };
    let sea = |p: Pt| wet(p) == [true; 4];
    let shore = |p: Pt| !sea(p) && size.neighbours(p).into_iter().any(sea);

    let all: Vec<Pt> = size.points().collect();
    // the nearest good ones to the headquarters, where somebody shall build one
    let mut harbors: Vec<Pt> = Vec::new();
    if LESSONS[number - 1].iter().any(|t| t.need == Need::House(BuildingType::HarborBuilding)) {
        let good = |p: &Pt| wet(*p) == [false; 4] && size.neighbours(*p).into_iter().any(shore) && to_start(*p) > 3;
        let mut places: Vec<Pt> = all.iter().copied().filter(good).collect();
        places.sort_by_key(|&p| (to_start(p), p.y, p.x));
        for p in places {
            if harbors.len() < 2 && harbors.iter().all(|&h| size.distance(p, h) > 6) {
                harbors.push(p);
            }
        }
    }
    // kind and number of what stands there
    let object = |p: Pt| -> (u8, u8) {
        if let Some(player) = d.starts.iter().position(|&(x, y)| p == Pt::new(x, y)) {
            return (0x80, player as u8);
        }
        let bare = !dry(p) || to_start(p) <= 3 || within(p, d.mountains) || harbors.iter().any(|&h| size.distance(p, h) <= 3);
        // pines, birches, oaks, each at another moment of its swaying
        let tree = (0xC4, (chance(p, 3) as u8) << 6 | 0x30 | chance(p, 8) as u8);
        let lone = to_start(p) > 11 && size.distance(p, Pt::new(BARRACKS.0, BARRACKS.1)) > 5 && chance(p, 23) == 0;
        match () {
            _ if bare => (0, 0),
            _ if within(p, d.rocks) && chance(p, 4) != 0 => (0xCC + chance(p, 2) as u8, 6),
            _ if within(p, d.woods) && chance(p, 3) != 0 => tree,
            _ if lone && !within(p, d.rocks) => tree,
            _ => (0, 0),
        }
    };
    let layer = |n: usize, p: Pt| -> u8 {
        match n {
            0 if dry(p) => LEVEL + above(p, d.mountains).max(above(p, d.hills)),
            0 => LEVEL,
            1 => ground(p) | if harbors.contains(&p) { HARBOR } else { 0 },
            2 => ground(p),
            4 => object(p).1,
            5 => object(p).0,
            6 if dry(p) && within(p, d.game) && chance(p, 7) == 1 && object(p) == (0, 0) => DEER,
            11 if !dry(p) => FISH,
            11 if within(p, d.mountains) => [COAL, IRON][usize::from((p.x / 2 + p.y / 2) % 2)],
            11 => WELL,
            _ => 0,
        }
    };

    // Put together as the game's own files are, and read like one.
    const PLAYERS: usize = 7;
    const AREAS: usize = 250;
    const LAYERS: usize = 14;
    let (w, h) = d.size;
    let mut out = b"WORLD_V1.0".to_vec();
    let mut title = format!("Lesson {number}").into_bytes();
    title.resize(20, 0);
    out.extend(title);
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    out.extend([0, d.starts.len() as u8]);
    out.extend([0; 20]);
    for at in [|s: &(u16, u16)| s.0, |s: &(u16, u16)| s.1] {
        for player in 0..PLAYERS {
            out.extend(d.starts.get(player).map_or(0xFFFF, at).to_le_bytes());
        }
    }
    out.push(0);
    out.extend([0; PLAYERS]);
    out.extend([0; AREAS * 9]);
    out.extend(0x2711_u16.to_le_bytes());
    out.extend(0_u32.to_le_bytes());
    out.extend(w.to_le_bytes());
    out.extend(h.to_le_bytes());
    for n in 0..LAYERS {
        out.extend(0x2710_u16.to_le_bytes());
        out.extend(0_u32.to_le_bytes());
        out.extend(w.to_le_bytes());
        out.extend(h.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend((all.len() as u32).to_le_bytes());
        out.extend(all.iter().map(|&p| layer(n, p)));
    }
    out.push(0xFF);
    Map::parse(&out)
}

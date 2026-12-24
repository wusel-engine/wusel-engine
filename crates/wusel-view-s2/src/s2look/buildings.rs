// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Buildings with everything on and around them. Tables are by nation in the
//! order of [`Nation`].

use super::*;
use wusel_drawings::{self as drawings, Art, Manner};
use wusel_formats_s2::content::Job;

type Points<const N: usize> = [[[i8; 2]; N]; 4];

const DONKEYS: Points<3> = [
    [[2, -21], [15, -21], [29, -21]],
    [[7, -17], [18, -17], [30, -17]],
    [[3, -17], [16, -17], [30, -17]],
    [[13, -9], [26, -9], [39, -9]],
];
/// Frames of a waiting donkey.
#[rustfmt::skip]
const DONKEY_LOOP: [u8; 25] =
    [0, 1, 2, 3, 4, 5, 6, 7, 7, 7, 6, 5, 4, 4, 5, 6, 5, 7, 6, 5, 4, 3, 2, 1, 0];

/// The first is the large one.
const PIGS: Points<5> = [
    [[-15, 0], [-4, 9], [-22, 10], [2, 19], [-15, 20]],
    [[5, -5], [25, -12], [-7, 7], [-23, 11], [-10, 14]],
    [[-16, 0], [-37, 0], [-32, 8], [-16, 10], [-22, 18]],
    [[3, -8], [17, 3], [-12, 4], [-2, 10], [-22, 11]],
];
/// What a piglet does, one after another.
#[rustfmt::skip]
const PIG_LOOP: [u8; 63] = [
    0, 0, 3, 2, 0, 0, 1, 3, 0, 3, 1, 3, 2, 0, 0, 1, 0, 0, 1, 3, 2, 0, 1, 1, 0, 0, 2, 1, 0, 1, 0, 2,
    2, 0, 0, 2, 2, 0, 1, 0, 3, 1, 2, 0, 1, 2, 2, 0, 0, 0, 3, 0, 2, 0, 3, 0, 3, 0, 1, 1, 0, 3, 0,
];

/// Flags of the soldiers in barracks, guardhouse, watchtower, fortress and
/// headquarters.
const SOLDIERS: Points<5> = [
    [[-24, -36], [9, -62], [-2, -80], [23, -75], [-18, -112]],
    [[-5, -50], [-5, -51], [-9, -74], [-12, -58], [20, -54]],
    [[-9, -49], [14, -59], [16, -63], [0, -44], [-19, -94]],
    [[24, -41], [19, -41], [31, -88], [35, -67], [-12, -102]],
];
/// The same of our own drawings: at the top of the mast.
fn mast(art: &Art) -> Option<(f32, f32)> {
    Some(match (art.manner, art.kind) {
        (Manner::S2Romans, Own::Outpost) => (5.0, -57.0),
        (Manner::S2Romans, Own::Barrier) => (26.0, -57.0),
        (Manner::S2Romans, Own::Citadel) => (-36.0, -70.0),
        (Manner::S2Vikings, Own::Citadel) => (-17.0, -68.0),
        (Manner::S2Vikings, Own::Outpost) => (3.0, -51.0),
        (Manner::S2Vikings, Own::HighTower) => (-12.0, -79.0),
        (Manner::S2Vikings, Own::Sentry) => (-13.0, -72.0),
        (Manner::S2Nubians, Own::Citadel) => (-16.0, -90.0),
        (Manner::S2Nubians, Own::HighTower) => (-1.0, -98.0),
        (Manner::S2Nubians, Own::Sentry) => (-15.0, -70.0),
        (Manner::S2Japanese, Own::Outpost) => (8.0, -75.0),
        (Manner::S2Japanese, Own::HighTower) => (2.0, -107.0),
        _ => return None,
    })
}
/// Sign of the distance to the border, without headquarters.
const BORDER: Points<4> = [
    [[28, -19], [29, -18], [-27, -12], [-49, -62]],
    [[24, -19], [24, -19], [17, -52], [-37, -32]],
    [[17, -45], [-3, -49], [-30, -25], [22, -53]],
    [[-6, -36], [7, -48], [-18, -28], [-47, -64]],
];

/// Boards, stones and the builder of an expedition.
const EXPEDITION: Points<3> = [
    [[-55, -5], [-42, 10], [-20, 15]],
    [[-65, -5], [-52, 10], [-38, 17]],
    [[-60, -5], [-52, 10], [-28, 17]],
    [[-75, -5], [-65, 10], [-20, 18]],
];

fn offset([x, y]: [i8; 2]) -> (f32, f32) {
    (x as f32, y as f32)
}

/// Our own drawing of a building that the game does not have.
pub(super) fn own(what: &BuildingInfo) -> Option<&'static Art> {
    let manner = match what.nation {
        Nation::Romans => Manner::S2Romans,
        Nation::Vikings => Manner::S2Vikings,
        Nation::Africans => Manner::S2Nubians,
        Nation::Japanese => Manner::S2Japanese,
    };
    drawings::art(what.own?, manner)
}

fn own_id(art: &Art, picture: usize) -> PictureId {
    id(OWN, art.manner.number() << 12 | art.kind.number() << 4 | picture)
}

pub(super) fn own_image(number: usize) -> Option<Image> {
    let (manner, kind) = (*Manner::ALL.get(number >> 12)?, *Own::ALL.get(number >> 4 & 255)?);
    let picture = drawings::picture(kind, manner, number & 15)?;
    let p = picture.get();
    Some(Image {
        width: p.width,
        height: p.height,
        origin: picture.origin,
        rgba: p.rgba.clone(),
        player: None,
    })
}

/// Like [`building`], for one of our own.
fn drawn(look: &S2Look, art: &Art, what: &BuildingInfo, at: Moment, out: &mut Parts) {
    let snowy = look.landscape.is_winter() && art.snow;
    let house = if snowy { drawings::WINTER } else { drawings::HOUSE };
    let pair = |out: &mut Parts, shadow, picture, visible| {
        out.shadow(own_id(art, shadow)).visible(visible);
        out.push(own_id(art, picture)).visible(visible);
    };
    if let Stage::Construction { boards, stones, frame, walls } = what.stage {
        site(what, art.door_y as f32, boards, stones, out);
        if frame > 0 {
            pair(out, drawings::FRAME_SHADOW, drawings::FRAME, frame as f32 / 100.0);
        }
        if walls > 0 {
            pair(out, drawings::SHADOW, house, walls as f32 / 100.0);
        }
        return;
    }
    pair(out, drawings::SHADOW, house, 1.0);
    if what.door_open {
        let door = if snowy { drawings::WINTER_DOOR } else { drawings::DOOR };
        out.push(own_id(art, door));
    }
    if let Some((kind, [x, y])) = art.smoke.filter(|_| what.work.is_some()) {
        smoke(kind as usize, (x, y), at, out);
    }
    if let Some(mast) = mast(art) {
        soldiers(what, mast, at, out);
    }
    if what.stopped {
        // On the wall to the right of the door.
        let y = art.door_y as f32;
        out.push(map(content::map::STOP_SIGN)).at(y + 7.0, y - 14.0);
    }
}

/// The stone and the goods on a building site.
fn site(what: &BuildingInfo, door: f32, boards: u8, stones: u8, out: &mut Parts) {
    sprite(out, NATIONS + what.nation as u32, content::nation::SITE_STONE, 0.0, 0.0);
    let [x, y] = Door::OnWay { y: door }.place(what.flag);
    for i in 0..boards.min(20) {
        out.push(map(Good::Boards.at_flag())).at(x - 5.0, y - 10.0 - 4.0 * i as f32);
    }
    for i in 0..stones.min(20) {
        out.push(map(Good::Stones.at_flag())).at(x + 8.0, y - 12.0 - 4.0 * i as f32);
    }
}

fn smoke(kind: usize, (x, y): (i16, i16), at: Moment, out: &mut Parts) {
    let step = at.frame(8, 5 * LOOP / 2, (at.x as u32 + at.y as u32) * 100);
    out.push(id(SHAPE, content::map::smoke(kind, step as usize)))
        .at(x as f32, y as f32)
        .tint([0xEE; 3])
        .alpha(0.6);
}

pub(super) fn building(look: &S2Look, what: &BuildingInfo, at: Moment, out: &mut Parts) {
    if let Some(art) = own(what).filter(|_| !matches!(what.stage, Stage::Levelling | Stage::Tent)) {
        return drawn(look, art, what, at, out);
    }
    // Buildings of the addons: their own pictures, or another building with a good before it.
    let (mut what, mut sign) = (*what, None);
    let nations = NATIONS + what.nation as u32;
    let winter = look.landscape.is_winter();
    let (mut archive, mut own) = (nations, None);
    match extra::building(what.kind, what.nation) {
        Some(extra::House::Own(o)) => (archive, own) = (EXTRA, Some(o)),
        Some(extra::House::Like(like, good)) => (what.kind, sign) = (like, Some(good)),
        None => {}
    }
    let what = &what;
    let house = own.map_or(what.kind.sprite(), |o| o.sprite(winter));
    let skeleton = match own {
        None => what.kind.skeleton().map(|s| (nations, s)),
        Some(o) => match o.scaffold {
            Some(like) => like.skeleton().map(|s| (nations, s)),
            None => Some((EXTRA, o.skeleton(winter))),
        },
    };
    match what.stage {
        Stage::Finished => {}
        Stage::Tent => {
            return sprite(out, MISSIONS, content::HEADQUARTERS_SKELETON, 0.0, 0.0);
        }
        Stage::Levelling => {
            return sprite(out, nations, content::nation::SITE_SIGN, 0.0, 0.0);
        }
        Stage::Construction { boards, stones, frame, walls } => {
            site(what, what.kind.door_y(what.nation) as f32, boards, stones, out);
            let grown = [(skeleton, frame), (Some((archive, house)), walls)];
            for (s, percent) in grown {
                let Some((archive, s)) = s.filter(|_| percent > 0) else { continue };
                let visible = percent as f32 / 100.0;
                if let Some(shadow) = s.shadow {
                    out.shadow(id(archive, shadow)).visible(visible);
                }
                out.push(id(archive, s.picture)).visible(visible);
            }
            return;
        }
    }
    sprite(out, archive, house, 0.0, 0.0);
    if what.door_open {
        out.push(id(archive, own.map_or(what.kind.door(), |o| o.door(winter))));
    }
    if let Some(good) = sign {
        for (x, y) in heap(what) {
            ware(out, good, extra::Place::Flag, x, y);
        }
    }
    if what.work.is_some() {
        if let Some((kind, (x, y))) = what.kind.smoke(what.nation) {
            smoke(kind, (x.into(), y.into()), at, out);
        }
    }
    extras(look, what, at, out);
    if let Some(work) = what.work {
        worker(what, work, out);
    }
    if what.stopped {
        let (x, y) = what.kind.sign(what.nation);
        out.push(map(content::map::STOP_SIGN)).at(x as f32, y as f32);
    }
    military(look, what, at, out);
}

/// Where the goods lie that tell a stand-in from the building it looks like: to the right of the
/// door, the farthest first.
fn heap(what: &BuildingInfo) -> [(f32, f32); 3] {
    let y = what.kind.door_y(what.nation) as f32;
    let [x, y] = Door::OnWay { y }.place(what.flag);
    [(x + 16.0, y - 7.0), (x + 22.0, y - 2.0), (x + 12.0, y - 1.0)]
}

/// The wood of a catapult by nation: as it is, tarred, red lacquer, light.
const CATAPULT_WOOD: [[u8; 3]; 4] = [[255; 3], [150, 165, 190], [255, 165, 140], [255, 235, 150]];

/// What some buildings have even when nobody works.
fn extras(look: &S2Look, what: &BuildingInfo, at: Moment, out: &mut Parts) {
    let nation = what.nation as usize;
    let archive = NATIONS + what.nation as u32;
    let (x, y) = (at.x as u32, at.y as u32);
    match what.kind {
        Building::Mill if what.work.is_none() => {
            sprite(out, archive, content::nation::mill_sails(7), 0.0, 0.0)
        }
        Building::DonkeyBreeding => {
            for i in 0..(what.productivity / 30).min(3) as usize {
                let frame = at.frame(25, 5 * LOOP / 2, x * 3 + y * i as u32);
                let (dx, dy) = offset(DONKEYS[nation][i]);
                out.push(map(2180 + DONKEY_LOOP[frame as usize] as usize)).at(dx, dy);
            }
        }
        Building::PigFarm if what.staffed => {
            let pigs = (what.productivity as usize / 20 + 1).min(5);
            for (i, &place) in PIGS[nation][..pigs].iter().enumerate() {
                let (dx, dy) = offset(place);
                let picture = if i == 0 {
                    2100 + at.frame(12, 3 * LOOP, x + y)
                } else {
                    let i = i as u32;
                    let length = (63 * 4 - i * 5) * LOOP;
                    let frame = at.frame(63 * 12, length, 183 * i + x * 7 + y * i);
                    2112 + PIG_LOOP[frame as usize / 12] as u32 * 12 + frame % 12
                };
                out.shadow(map(2160)).at(dx, dy);
                out.push(map(picture as usize)).at(dx, dy);
            }
        }
        Building::Catapult => {
            // Pictures by direction; at rest it looks into direction 1.
            let turned = |steps: i32| (7 + steps).rem_euclid(6) as usize;
            let picture = match what.catapult {
                Catapult::Resting => 1776,
                Catapult::Aiming { steps, progress } => {
                    let steps = steps.clamp(-6, 6) as i32;
                    let done = progress.step(steps.unsigned_abs() + 1) as i32;
                    1781 + turned(done * steps.signum())
                }
                Catapult::Returning { steps, progress } => {
                    let steps = steps.clamp(-6, 6) as i32;
                    match progress.step((steps.unsigned_abs() + 3) * 2) {
                        // The arm swings,
                        step @ 0..6 => 1787 + (step as usize % 2) * 6 + turned(steps),
                        // then it turns back.
                        step => {
                            let back = (step as i32 - 6) / 2;
                            1775 + turned(steps - back * steps.signum())
                        }
                    }
                }
            };
            let part = out.push(work(picture)).at(-7.0, -19.0);
            if look.national_catapults.load(Ordering::Relaxed) {
                part.tint(CATAPULT_WOOD[nation]);
            }
        }
        Building::GraniteMine | Building::CoalMine | Building::IronMine | Building::GoldMine
            if what.work.is_some() && what.nation == Nation::Africans =>
        {
            let (dx, dy) = match what.kind {
                Building::GraniteMine => (31.0, -18.0),
                Building::CoalMine => (34.0, -10.0),
                Building::IronMine => (30.0, -11.0),
                _ => (32.0, -10.0),
            };
            let step = at.frame(8, 5 * LOOP / 2, x + y);
            out.push(map(content::map::harbor_light(step as usize))).at(dx, dy);
        }
        Building::Harbor => {
            let step = at.frame(8, 2 * LOOP, 0) as usize;
            if matches!(what.nation, Nation::Romans | Nation::Japanese) {
                out.push(id(archive, content::nation::harbor_fire(step)));
            }
            if let Some((dx, dy)) = what.nation.harbor_light() {
                out.push(map(content::map::harbor_light(step))).at(dx as f32, dy as f32);
            }
            if let Some(e) = what.expedition {
                expedition(what.nation, e, at, out);
            }
        }
        _ => {}
    }
}

fn expedition(nation: Nation, what: Expedition, at: Moment, out: &mut Parts) {
    let [boards, stones, builder] = EXPEDITION[nation as usize].map(offset);
    for i in 0..what.boards.min(20) {
        out.push(map(Good::Boards.at_flag())).at(boards.0, boards.1 - 4.0 * i as f32);
    }
    for i in 0..what.stones.min(20) {
        out.push(map(Good::Stones.at_flag())).at(stones.0, stones.1 - 4.0 * i as f32);
    }
    if what.builder {
        // Walks up and down.
        let n = at.frame(1000, 7 * LOOP, 0);
        let (dir, way) = if n < 500 { (Direction::West, n) } else { (Direction::East, 1000 - n) };
        let x = builder.0 - (way * 30 / 500) as f32;
        people::walker(out, Job::Builder, nation, dir, n as usize / 32, x, builder.1);
    }
}

/// A flag for each soldier, one below the other.
fn soldiers(what: &BuildingInfo, (x, y): (f32, f32), at: Moment, out: &mut Parts) {
    for i in 0..what.soldiers.min(4) as u32 {
        let step = at.frame(8, 2 * LOOP, at.x as u32 * at.y as u32 * i);
        out.push(map(3162 + step as usize)).at(x, y + 3.0 * i as f32);
    }
}

/// Flags for soldiers and border.
fn military(look: &S2Look, what: &BuildingInfo, at: Moment, out: &mut Parts) {
    let size = match what.kind {
        Building::Barracks => 0,
        Building::Guardhouse => 1,
        Building::Watchtower => 2,
        Building::Fortress => 3,
        Building::Headquarters => 4,
        _ => return,
    };
    let nation = what.nation as usize;
    let place = at.x as u32 * at.y as u32;
    let (x, y) = offset(SOLDIERS[nation][size]);
    let soldiers = what.soldiers.min(4) as u32;
    if size == 4 {
        for i in (1..=soldiers).rev() {
            let step = at.frame(8, 2 * LOOP, place * i);
            out.push(map(3162 + step as usize)).at(x, y + 3.0 * (i - 1) as f32);
        }
        return;
    }
    self::soldiers(what, (x, y), at, out);
    if let Some(border) = what.border {
        let kind = match border {
            BorderDistance::Far => 0,
            BorderDistance::Middle => 1,
            BorderDistance::Near | BorderDistance::Harbor => 2,
        };
        let picture = 3150 + kind * 4 + at.frame(4, LOOP, place) as usize;
        debug_assert!(look.picture(MAP, picture).is_some());
        let (x, y) = offset(BORDER[nation][size]);
        out.push(map(picture)).at(x, y);
    }
}

/// The worker at the house. The numbers of steps are the original's; how long
/// they take comes with `work`.
fn worker(what: &BuildingInfo, work: Progress, out: &mut Parts) {
    let nation = what.nation;
    let by_nation = |places: [[i8; 2]; 4]| offset(places[nation as usize]);
    let mut show = |picture: usize, (x, y): (f32, f32)| {
        out.push(super::work(picture)).at(x, y);
    };
    match what.kind {
        Building::Armory => {
            let n = work.step(280) as usize;
            if n < 200 {
                show(16 + n % 8, by_nation([[-14, 16], [-19, 1], [-11, 9], [-10, 15]]));
            }
        }
        Building::Brewery => {
            let n = work.step(128) as usize;
            if n < 16 {
                show(n, (10.0, 17.0));
            }
        }
        Building::Slaughterhouse => {
            let n = work.step(136) as usize;
            show(160 + n % 6, by_nation([[21, -1], [26, -5], [-3, 5], [38, 2]]));
        }
        Building::Sawmill => {
            let n = work.step(136) as usize;
            show(32 + n % 8, by_nation([[30, 8], [17, -2], [38, 3], [30, 3]]));
        }
        Building::IronSmelter => {
            let n = work.step(272) as usize;
            if n < 182 {
                show(100 + n % 8, by_nation([[-19, 8], [-18, 4], [-23, 3], [-22, 12]]));
            }
        }
        Building::Metalworks => {
            let n = work.step(230) as usize;
            show(190 + n % 23, by_nation([[32, 6], [30, 10], [31, 5], [-11, -13]]));
        }
        Building::Mint => {
            let n = work.step(136) as usize;
            if n < 91 {
                show(84 + n % 8, by_nation([[22, -12], [28, 1], [19, -11], [19, -20]]));
            }
        }
        Building::GraniteMine | Building::CoalMine | Building::IronMine | Building::GoldMine => {
            let n = work.step(160) as usize;
            let picture = if nation == Nation::Romans { 92 + n % 8 } else { 1799 + n % 4 };
            show(picture, by_nation([[9, 4], [10, 3], [4, 1], [5, 3]]));
        }
        Building::Mill => miller(nation, work, out),
        Building::Bakery => baker(nation, work, out),
        Building::Well => well(nation, work, out),
        Building::PigFarm => pig_breeder(nation, work, out),
        Building::DonkeyBreeding => donkey_breeder(nation, work, out),
        _ => {}
    }
}

fn door(out: &mut Parts, kind: Building, nation: Nation) {
    out.push(of(nation, kind.door()));
}

fn miller(nation: Nation, work: Progress, out: &mut Parts) {
    #[rustfmt::skip]
    const WAY: [[i8; 2]; 8] =
        [[8, 8], [10, 9], [12, 10], [14, 11], [16, 10], [18, 9], [20, 8], [22, 8]];
    let n = work.step(120) as usize;
    let turning = (4..116).contains(&n);
    let sails = content::nation::mill_sails(if turning { n + 4 } else { 7 });
    sprite(out, NATIONS + nation as u32, sails, 0.0, 0.0);
    if !turning {
        door(out, Building::Mill, nation);
    }
    let mut walk = |dir, way: usize| {
        let (x, y) = offset(WAY[way]);
        people::walker(out, Job::Miller, nation, dir, n, x, y);
    };
    match n {
        0..4 => walk(Direction::SouthEast, n),
        4..8 => walk(Direction::East, n),
        112..116 => walk(Direction::West, 7 - n % 8),
        116.. => walk(Direction::NorthWest, 7 - n % 8),
        // Sits down, sleeps, stands up.
        8..16 => {
            out.push(super::work(166 + n % 8)).at(23.0, 8.0);
        }
        16..104 => {
            out.push(super::work(174 + n % 8)).at(20.0, 8.0);
        }
        104..112 => {
            out.push(super::work(166 + 7 - n % 8)).at(23.0, 8.0);
        }
    }
}

/// Directions on the way out and back, for three parts of the way each.
type Ways = [Direction; 6];
const AROUND: Ways = [
    Direction::SouthEast,
    Direction::SouthWest,
    Direction::West,
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
];

fn baker(nation: Nation, work: Progress, out: &mut Parts) {
    const OVEN: Points<1> = [[[-5, 9]], [[-8, 7]], [[-16, 8]], [[40, -4]]];
    const WAY: Points<8> = [
        [[9, 9], [11, 11], [9, 13], [7, 15], [4, 13], [1, 11], [-2, 9], [-5, 9]],
        [[9, 11], [11, 13], [9, 15], [7, 17], [4, 15], [1, 13], [-2, 11], [-5, 9]],
        [[9, 11], [11, 13], [7, 17], [3, 20], [-1, 17], [-5, 14], [-9, 12], [-13, 10]],
        [[10, 10], [17, 12], [24, 14], [32, 14], [34, 9], [36, 4], [38, -1], [40, -4]],
    ];
    let ways = match nation {
        Nation::Africans => [
            Direction::East,
            Direction::East,
            Direction::NorthEast,
            Direction::SouthWest,
            Direction::West,
            Direction::West,
        ],
        _ => AROUND,
    };
    let n = work.step(120) as usize;
    if n < 4 || n >= 116 {
        door(out, Building::Bakery, nation);
    }
    let picture = match n {
        8..16 => 182 + n % 8,
        16..104 => 189,
        104..112 => 189 - n % 8,
        _ => {
            let (dir, way) = way(n, 112, ways);
            let (x, y) = offset(WAY[nation as usize][way]);
            return people::walker(out, Job::Baker, nation, dir, n, x, y);
        }
    };
    let (x, y) = offset(OVEN[nation as usize][0]);
    out.push(super::work(picture)).at(x, y);
}

/// Direction and place on the way for step `n`: out in the steps 0-7, back in
/// the eight steps from `back` on.
fn way(n: usize, back: usize, ways: Ways) -> (Direction, usize) {
    match n {
        0..2 => (ways[0], n),
        2..4 => (ways[1], n),
        4..8 => (ways[2], n),
        _ => match n - back {
            i @ 0..4 => (ways[3], 7 - i),
            i @ 4..6 => (ways[4], 7 - i),
            i => (ways[5], 7 - i.min(7)),
        },
    }
}

fn well(nation: Nation, work: Progress, out: &mut Parts) {
    const WELL: Points<1> = [[[-20, 13]], [[-20, 15]], [[-18, 17]], [[-20, 17]]];
    const WAY: Points<8> = [
        [[5, 5], [8, 8], [5, 10], [2, 13], [-1, 13], [-4, 13], [-7, 13], [-10, 13]],
        [[5, 5], [8, 8], [5, 10], [2, 13], [-1, 15], [-4, 15], [-7, 15], [-10, 15]],
        [[4, 4], [8, 8], [5, 12], [2, 14], [-1, 17], [-3, 19], [-6, 19], [-8, 19]],
        [[7, 7], [9, 9], [5, 12], [2, 14], [-1, 17], [-4, 17], [-7, 17], [-10, 17]],
    ];
    let n = work.step(112) as usize;
    if (n < 4 || n >= 108) && nation == Nation::Romans {
        door(out, Building::Well, nation);
    }
    let picture = match n {
        8 => 346,
        9..16 => 345 + n % 8,
        16..96 => 330 + n % 8,
        96..104 => 338 + n % 8,
        _ => {
            let bucket = if n < 8 { Good::WaterEmpty } else { Good::Water };
            let (dir, way) = way(n, 104, AROUND);
            let (x, y) = offset(WAY[nation as usize][way]);
            return people::carrier(out, Some(bucket), false, dir, n, x, y);
        }
    };
    let (x, y) = offset(WELL[nation as usize][0]);
    out.push(super::work(picture)).at(x, y);
}

fn pig_breeder(nation: Nation, work: Progress, out: &mut Parts) {
    let n = work.step(240) as usize;
    // From the door at -6, -6 to the trough at 10, 2.
    let walk = |out: &mut Parts, dir, way: usize| {
        let t = way as f32 / 16.0;
        let (x, y) = ((-6.0 + 16.0 * t).trunc(), (-6.0 + 8.0 * t).trunc());
        people::walker(out, Job::PigBreeder, nation, dir, n, x, y);
    };
    if n < 8 || (47..56).contains(&n) {
        door(out, Building::PigFarm, nation);
    }
    match n {
        0..16 => walk(out, Direction::SouthEast, n),
        16..40 => {
            out.push(super::work(148 + (n - 16) / 2)).at(10.0, 2.0);
        }
        40..56 => walk(out, Direction::NorthWest, 56 - n),
        _ => {}
    }
}

fn donkey_breeder(nation: Nation, work: Progress, out: &mut Parts) {
    let (start, length) = match nation {
        Nation::Romans => (-7.0, 19.0),
        Nation::Vikings => (-7.0, 23.0),
        Nation::Japanese => (-6.0, 19.0),
        Nation::Africans => (2.0, 22.0),
    };
    let n = work.step(9600) as usize;
    if n < 400 || (2800..3200).contains(&n) {
        door(out, Building::DonkeyBreeding, nation);
    }
    let mut walk = |dir, step: usize, x: f32, y: f32| {
        people::walker(out, Job::DonkeyBreeder, nation, dir, step / 70, start + x, start + y)
    };
    match n {
        0..400 => walk(Direction::SouthEast, n, (n / 100) as f32, (n / 100) as f32),
        400..1200 => {
            let x = (length * (n - 400) as f32 / 800.0).trunc();
            walk(Direction::East, n - 400, 4.0 + x, 4.0)
        }
        1200..2000 => {
            let picture = 291 + (n - 1200) / 100;
            out.push(super::work(picture)).at(start + length + 4.0, start + 4.0);
        }
        2000..2800 => {
            let x = (length * (2800 - n) as f32 / 800.0).trunc();
            walk(Direction::West, n - 2000, 4.0 + x, 4.0)
        }
        2800..3200 => {
            let way = ((3200 - n) / 100) as f32;
            walk(Direction::NorthWest, n - 2800, way, way)
        }
        _ => {}
    }
}

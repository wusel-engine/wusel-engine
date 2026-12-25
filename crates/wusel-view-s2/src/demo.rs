// SPDX-License-Identifier: GPL-3.0-or-later

//! Scenes made without a simulation: the things of a map file, and a settlement
//! that has everything the view can draw. For the program `s2-view` and the
//! tests.

use crate::look::*;
use crate::scene::*;
use wusel_drawings::{Manner, all};
use wusel_formats_s2::content::{Building, Job, MapPicture, Nation};
use wusel_formats_s2::map::{self, Map, Object, Resource};
use wusel_formats_s2::terrain::{Kind, Property, Terrain};

/// Size of the settlement in nodes.
pub const WIDTH: u16 = 68;
pub const HEIGHT: u16 = 76;
/// Rows from the start of one nation's houses to the next.
const TOWN: i32 = 24;

/// The land of a map with its trees, stones and animals.
pub fn from_map(map: &Map, time: u32) -> wusel_formats_s2::Result<Scene> {
    let land = Land::from_map(map)?;
    let mut things = Vec::new();
    for y in 0..land.height {
        for x in 0..land.width {
            let info = match map.object(x, y) {
                Some(Object::Tree { kind, phase }) => {
                    let phase = match phase {
                        8..=10 => TreePhase::Young { size: phase - 8, growing: None },
                        _ => TreePhase::Grown,
                    };
                    Some(NatureInfo::Tree { kind, phase })
                }
                Some(Object::Granite { kind, size }) => Some(NatureInfo::Granite { kind, size }),
                Some(Object::Decoration { picture, .. }) => Some(NatureInfo::Decoration(picture)),
                _ => None,
            };
            let place = |what| Thing { x, y, player: 0, what };
            things.extend(info.map(|i| place(What::Nature(i, None))));
            let species = match map.animal(x, y) {
                Some(map::Animal::Rabbit) => Species::GreyRabbit,
                Some(map::Animal::Fox) => Species::Fox,
                Some(map::Animal::Stag) => Species::Stag,
                Some(map::Animal::Deer) => Species::Deer,
                Some(map::Animal::Duck) => Species::Duck,
                Some(map::Animal::Sheep) => Species::Sheep,
                None => continue,
            };
            let direction = Direction::ALL[(x as usize + y as usize * 3) % 6];
            let walking = Way::ToNext((time % 1000) as f32 / 1000.0);
            let animal = NatureInfo::Animal {
                species,
                direction,
                pose: AnimalPose::Walk { cycle: 0.0 },
                fading: None,
            };
            things.push(place(What::Nature(animal, Some(walking))));
        }
    }
    Ok(Scene { things, time, ..Scene::new(land, Vec::new()) })
}

struct Builder<'a> {
    scene: &'a mut Scene,
    x: i32,
    y: i32,
}

impl Builder<'_> {
    fn node(&self, x: i32, y: i32) -> (u16, u16) {
        // Even rows only move even rows.
        self.scene.land.wrap(self.x + x, self.y + y)
    }

    fn put(&mut self, x: i32, y: i32, player: u8, what: What) {
        let (x, y) = self.node(x, y);
        self.scene.things.push(Thing { x, y, player, what });
    }

    fn road(&mut self, x: i32, y: i32, to: Direction, kind: RoadKind) {
        let (x, y) = self.node(x, y);
        self.scene.land.set_road(x, y, to, Some(kind));
    }

    /// Time of an action that is repeated without a pause.
    fn over(&self, length: u32) -> Progress {
        Progress::new(self.scene.time % length, length)
    }

    fn walking(&self) -> Option<Way> {
        Some(Way::ToNext((self.scene.time % 1000) as f32 / 1000.0))
    }

    fn settler(&mut self, x: i32, y: i32, player: u8, info: SettlerInfo, way: Option<Way>) {
        self.put(x, y, player, What::Settler(info, way));
    }
}

/// Changes the land beyond the settlement so that no cliff surrounds it.
fn smooth_around(land: &mut Land, inside: impl Fn(&Land, u16, u16) -> bool) {
    const STEEPEST: u8 = 3;
    for _ in 0..64 {
        let mut changed = false;
        for y in 0..land.height {
            for x in 0..land.width {
                if inside(land, x, y) {
                    continue;
                }
                let i = land.index(x, y);
                let before = land.heights[i];
                for direction in Direction::ALL {
                    let (nx, ny) = neighbour(x as i32, y as i32, direction);
                    let next = land.height_at(nx, ny) as u8;
                    let (low, high) = (next.saturating_sub(STEEPEST), next.saturating_add(STEEPEST));
                    land.heights[i] = land.heights[i].clamp(low, high);
                }
                changed |= land.heights[i] != before;
            }
        }
        if !changed {
            break;
        }
    }
}

/// How long the work in a building takes, in milliseconds.
fn work_length(kind: Building) -> u32 {
    match kind {
        Building::DonkeyBreeding => 60_000,
        Building::PigFarm => 24_000,
        _ => 20_000,
    }
}

/// Builds the settlement on a map: all buildings of all nations with flags,
/// roads and goods, people at every kind of work, nature in all stages. The
/// ground becomes meadow there; `x` and `y` are its upper left corner, `y` even.
pub fn settle(scene: &mut Scene, players: [Player; 4], x: i32, y: i32) {
    let y = y & !1;
    meadow(scene, players, x, y);
    let mut b = Builder { scene, x, y };
    for player in 0..4 {
        let nation = Nation::ALL[player as usize];
        town(&mut b, player, nation, &Building::ALL.map(|kind| (kind, None)));
    }
    people(&mut b, 0, 2 * TOWN);
    nature(&mut b, 0, 2 * TOWN + 16);
    owners(&mut b);
}

/// A town of each nation with the buildings of the addons, over and over, the last row of the fourth half built.
/// The charcoal burners bring coal.
pub fn addons(scene: &mut Scene, players: [Player; 4], x: i32, y: i32) {
    use Building as B;
    let y = y & !1;
    meadow(scene, players, x, y);
    let mut b = Builder { scene, x, y };
    let row = |other| B::EXTRA.into_iter().chain([other]).map(|kind| (kind, None));
    let kinds: Vec<_> = [B::Sawmill, B::Slaughterhouse, B::Armory, B::Brewery].into_iter().flat_map(row).collect();
    for player in 0..4 {
        let nation = Nation::ALL[player as usize];
        town(&mut b, player, nation, &kinds);
        let burner = SettlerInfo {
            person: Person::Worker(Job::CharBurner),
            nation,
            carrying: Some(Good::Coal),
            direction: Direction::SouthEast,
            pose: Pose::Walk { cycle: 0.0 },
            armored: false,
            clothes: None,
            load: None,
        };
        let (at, walking) = (B::EXTRA.iter().position(|&k| k == B::Charburner).unwrap() as i32, b.walking());
        b.settler(player as i32 % 2 * 34 + 2 + at * 4, player as i32 / 2 * TOWN + 5, player, burner, walking);
    }
    owners(&mut b);
}

/// A town of each nation in which our own buildings stand among the original ones, the last of them half built.
pub fn quarter(scene: &mut Scene, players: [Player; 4], x: i32, y: i32) {
    let y = y & !1;
    meadow(scene, players, x, y);
    let mut b = Builder { scene, x, y };
    town(&mut b, 0, Nation::Japanese, &drawn(Manner::S2Japanese));
    town(&mut b, 1, Nation::Vikings, &drawn(Manner::S2Vikings));
    town(&mut b, 2, Nation::Romans, &drawn(Manner::S2Romans));
    town(&mut b, 3, Nation::Africans, &drawn(Manner::S2Nubians));
    owners(&mut b);
}

/// Ours one after the other, the newest first if there are too many, every fifth place for an original if there is room; then some of
/// them again, half built.
fn drawn(manner: Manner) -> Vec<(Building, Option<Own>)> {
    use Building as B;
    let mut drawn: Vec<Own> = all().iter().filter(|a| a.manner == manner).map(|a| a.kind).collect();
    let gap = if drawn.len() > 20 { 24 } else { 5 };
    if drawn.len() > 23 {
        drawn.reverse();
    }
    let others = [B::Sawmill, B::Mill, B::Armory, B::Hunter];
    (0..32)
        .map(|i| match i {
            0..24 if i % gap < gap - 1 => drawn.get(i - i / gap).copied(),
            24.. => drawn.get((i - 24) * 2).copied(),
            _ => None,
        })
        .enumerate()
        .map(|(i, own)| (if own.is_some() { B::Woodcutter } else { others[i / 5 % 4] }, own))
        .collect()
}

fn owners(b: &mut Builder) {
    for player in 0..4u8 {
        let (tx, ty) = (player as i32 % 2 * 34, player as i32 / 2 * TOWN);
        for dy in 0..TOWN - 1 {
            for dx in 0..33 {
                let (nx, ny) = b.node(tx + dx, ty + dy);
                let i = b.scene.land.index(nx, ny);
                b.scene.land.owners[i] = player + 1;
            }
        }
    }
    b.scene.land.set_stones();
}

/// Makes room.
fn meadow(scene: &mut Scene, players: [Player; 4], x: i32, y: i32) {
    let buildable = |t: &&Terrain| t.kind == Kind::Land && t.property == Property::Buildable;
    let greenest = |t: &&Terrain| t.minimap[1] as i32 - t.minimap[0] as i32;
    let terrain = scene.land.landscape.terrains().iter().filter(buildable).max_by_key(greenest);
    let inside = |land: &Land, tx: u16, ty: u16| {
        let (dx, dy) = land.wrap(tx as i32 - x, ty as i32 - y);
        dx < WIDTH && dy < HEIGHT
    };
    for ny in 0..scene.land.height {
        for nx in 0..scene.land.width {
            if inside(&scene.land, nx, ny) {
                let i = scene.land.index(nx, ny);
                scene.land.terrains[i] = [terrain.map_or(8, |t| t.id); 2];
                // Low hills.
                let wave = (nx as f32 * 0.35).sin() + (ny as f32 * 0.25).sin();
                scene.land.heights[i] = (12.0 + wave * 1.6) as u8;
            }
        }
    }
    smooth_around(&mut scene.land, inside);
    scene.land.shade_all();
    let Scene { land, things, .. } = scene;
    things.retain(|t| !inside(land, t.x, t.y));
    scene.players = players.to_vec();
}

/// Buildings of a nation, eight in a row.
fn town(b: &mut Builder, player: u8, nation: Nation, kinds: &[(Building, Option<Own>)]) {
    let (x0, y0) = (player as i32 % 2 * 34 + 2, player as i32 / 2 * TOWN + 5);
    for (i, &(kind, own)) in kinds.iter().enumerate() {
        let (x, y) = (x0 + i as i32 % 8 * 4, y0 + i as i32 / 8 * 5);
        let mut info = BuildingInfo { own, ..BuildingInfo::new(kind, nation) };
        info.staffed = true;
        info.productivity = 100;
        info.soldiers = 1 + i as u8 % 4;
        info.border = Some(match i % 3 {
            0 => BorderDistance::Far,
            1 => BorderDistance::Middle,
            _ => BorderDistance::Near,
        });
        let work = b.over(work_length(kind));
        match kind {
            Building::Catapult => {
                let progress = Progress::new(work.done % 10_000, 10_000);
                info.catapult = if work.done < 10_000 {
                    Catapult::Aiming { steps: 3, progress }
                } else {
                    Catapult::Returning { steps: 3, progress }
                };
            }
            Building::Harbor => {
                info.expedition = Some(Expedition { boards: 4, stones: 6, builder: true })
            }
            Building::Quarry | Building::Watchtower => info.stopped = true,
            _ => info.work = Some(work),
        }
        // Some are still being built.
        let part = |from: u32, to: u32| {
            let now = (b.scene.time / 100 % 200).max(40);
            (now.saturating_sub(from) * 100 / (to - from)).min(100) as u8
        };
        if own.is_some() {
            if i >= [16, 24][player as usize % 2] {
                let walls = [0, 40][i / 2 % 2];
                info.stage = Stage::Construction { boards: 2, stones: 2, frame: 100, walls };
            }
        } else if player == 3 && i >= 24 {
            info.stage = match i {
                24 => Stage::Levelling,
                _ => Stage::Construction { boards: 3, stones: 2, frame: 100, walls: 60 },
            };
        } else if matches!(kind, Building::Storehouse | Building::Fortress) {
            info.stage = Stage::Construction {
                boards: 2,
                stones: 3,
                frame: part(0, 60),
                walls: part(60, 200),
            };
        }
        // Somebody comes out of some of the houses.
        let leaves = i % 5 == 1 && info.stage == Stage::Finished;
        info.door_open = leaves;
        b.put(x, y, player, What::Building(info));
        let (fx, fy) = neighbour(b.x + x, b.y + y, Direction::SouthEast);
        let (fx, fy) = (fx - b.x, fy - b.y);
        let road = match i / 8 {
            1 => RoadKind::Upgraded,
            3 if player == 1 => RoadKind::Boat,
            _ => RoadKind::Normal,
        };
        let mut goods = [None; 8];
        for (n, good) in goods.iter_mut().enumerate().take(i % 9) {
            *good = Some(Good::ALL[(i * 5 + n * 3) % Good::ALL.len()]);
        }
        let flag = match road {
            RoadKind::Normal => FlagKind::Normal,
            RoadKind::Upgraded => FlagKind::Large,
            RoadKind::Boat => FlagKind::Water,
        };
        b.put(fx, fy, player, What::Flag { kind: flag, goods });
        b.road(x, y, Direction::SouthEast, RoadKind::Normal);
        let walking = b.walking();
        let direction = if i % 2 == 0 { Direction::East } else { Direction::West };
        let mut who = SettlerInfo {
            person: Person::Carrier { fat: i % 3 == 0 },
            nation,
            carrying: Some(Good::ALL[(i + 8 * player as usize) % Good::ALL.len()]),
            direction,
            pose: Pose::Walk { cycle: 0.0 },
            armored: false,
            clothes: None,
            load: None,
        };
        if i % 8 < 7 {
            for step in 0..4 {
                b.road(fx + step, fy, Direction::East, road);
            }
            who.person = match road {
                RoadKind::Boat => Person::Boat,
                RoadKind::Upgraded if i % 2 == 0 => Person::Donkey,
                _ => who.person,
            };
            b.settler(fx + 2, fy, player, who, walking);
        }
        if leaves {
            let out = SettlerInfo {
                person: Person::Worker(Job::ALL[i % Job::ALL.len()]),
                carrying: None,
                direction: Direction::SouthEast,
                ..who
            };
            b.settler(x, y, player, out, walking);
        }
        if let Stage::Construction { walls, .. } = info.stage {
            let side = if walls < 30 { -1 } else { 1 };
            let build = SettlerInfo {
                person: Person::Worker(Job::Builder),
                carrying: None,
                pose: Pose::Work(Work::Build { side }, b.over(1400)),
                ..who
            };
            let place = Way::FromDoor([side as f32 * 20.0, 5.0]);
            b.settler(x, y, player, build, Some(place));
        }
    }
}

/// Every profession and good, every work.
fn people(b: &mut Builder, x0: i32, y0: i32) {
    let walking = b.walking();
    let walker = |person, player: usize, i: usize| SettlerInfo {
        person,
        nation: Nation::ALL[player],
        carrying: None,
        direction: Direction::ALL[i % 6],
        pose: Pose::Walk { cycle: 0.0 },
        armored: false,
        clothes: None,
        load: None,
    };
    for (i, job) in Job::ALL.into_iter().enumerate() {
        for player in 0..4 {
            let info = walker(Person::Worker(job), player, i + player);
            b.settler(x0 + 1 + i as i32, y0 + 1 + player as i32 * 2, player as u8, info, walking);
        }
    }
    for (i, good) in Good::ALL.into_iter().enumerate() {
        let carrying = Some(good);
        let x = x0 + 32 + i as i32;
        for (row, person) in [
            Person::Carrier { fat: false },
            Person::Carrier { fat: true },
            Person::Donkey,
            Person::Boat,
        ]
        .into_iter()
        .enumerate()
        {
            let info = SettlerInfo { carrying, ..walker(person, row, i + row) };
            b.settler(x, y0 + 1 + row as i32 * 2, row as u8, info, walking);
        }
    }
    let works = [
        (Job::Woodcutter, Work::Chop, 11_800),
        (Job::Stonemason, Work::Quarry, 6_400),
        (Job::Forester, Work::Plant, 3_600),
        (Job::Farmer, Work::Sow, 8_800),
        (Job::Farmer, Work::Harvest, 8_800),
        (Job::Fisher, Work::Fish { caught: true }, 23_200),
        (Job::Hunter, Work::Shoot, 1_300),
        (Job::Hunter, Work::Gut, 4_500),
        (Job::Geologist, Work::Dig, 8_400),
        (Job::Geologist, Work::Cheer, 1_600),
        (Job::Planer, Work::Level, 6_900),
        (Job::Builder, Work::Build { side: -1 }, 2_800),
        (Job::Builder, Work::Build { side: 0 }, 2_800),
        (Job::Builder, Work::Build { side: 1 }, 2_800),
        (Job::Shipwright, Work::BuildShip, 4_200),
    ];
    for (i, (job, work, length)) in works.into_iter().enumerate() {
        let pose = Pose::Work(work, b.over(length));
        let info = SettlerInfo { pose, ..walker(Person::Worker(job), 1, i) };
        b.settler(x0 + 2 + i as i32 * 2, y0 + 10, 1, info, None);
    }
    for i in 0..9 {
        let fat = i >= 5;
        let pose = Pose::Idle { number: i % 5, progress: b.over(5_000) };
        let info = SettlerInfo { pose, ..walker(Person::Carrier { fat }, 0, 0) };
        b.settler(x0 + 34 + i as i32, y0 + 10, 0, info, None);
    }
    let acts = [
        (Fight::StepApart, Fight::StepApart),
        (Fight::Attack, Fight::Parry(0)),
        (Fight::Attack, Fight::Parry(1)),
        (Fight::Parry(2), Fight::Attack),
        (Fight::Hit { by: 4 }, Fight::Attack),
    ];
    let soldiers =
        [Job::Private, Job::PrivateFirstClass, Job::Sergeant, Job::Officer, Job::General];
    for rank in 0..5 {
        for (i, &(left, right)) in acts.iter().enumerate() {
            let (px, py) = (x0 + 46 + i as i32 * 2 + rank * 11 % 22, y0 + 10 + rank / 2 * 2);
            for (is_left, act, player) in [(true, left, i % 4), (false, right, (i + 1) % 4)] {
                let person = Person::Worker(soldiers[rank as usize]);
                let pose = Pose::Fight { left: is_left, act, progress: b.over(800) };
                let info = SettlerInfo { pose, ..walker(person, player, 0) };
                b.settler(px, py, player as u8, info, None);
            }
        }
    }
}

fn nature(b: &mut Builder, x0: i32, y0: i32) {
    let time = b.scene.time;
    let grows = Some(b.over(8_000));
    let mut put = |x: i32, y: i32, info| b.put(x0 + x, y0 + y, 0, What::Nature(info, None));
    for kind in 0..9u8 {
        let phases = [
            TreePhase::Grown,
            TreePhase::Young { size: 0, growing: None },
            TreePhase::Young { size: 1, growing: grows },
            TreePhase::Young { size: 2, growing: None },
            TreePhase::Falling(Progress::new(time % 900, 900)),
            TreePhase::Lying,
        ];
        for (i, phase) in phases.into_iter().enumerate() {
            put(1 + i as i32 * 2, 1 + kind as i32, NatureInfo::Tree { kind, phase });
        }
    }
    for kind in 0..2u8 {
        for size in 0..6 {
            put(14 + size as i32, 1 + kind as i32 * 2, NatureInfo::Granite { kind, size });
        }
        for size in 0..4 {
            let growing = grows.filter(|_| size == 1);
            put(14 + size as i32, 5 + kind as i32, NatureInfo::Grain { kind, size, growing });
        }
        put(19, 5 + kind as i32, NatureInfo::Skeleton { kind });
    }
    let resources = [
        Some((Resource::Iron, 1)),
        Some((Resource::Iron, 7)),
        Some((Resource::Gold, 4)),
        Some((Resource::Coal, 7)),
        Some((Resource::Granite, 3)),
        Some((Resource::Water, 1)),
        None,
    ];
    for (i, found) in resources.into_iter().enumerate() {
        put(14 + i as i32, 8, NatureInfo::Sign { found, fading: None });
    }
    put(22, 1, NatureInfo::Decoration(MapPicture::Map(561)));
    let species = [
        Species::PolarBear,
        Species::WhiteRabbit,
        Species::GreyRabbit,
        Species::Fox,
        Species::Stag,
        Species::Deer,
        Species::Duck,
        Species::Sheep,
    ];
    let walking = b.walking();
    for (i, species) in species.into_iter().enumerate() {
        for (row, direction) in Direction::ALL.into_iter().enumerate() {
            let pose = AnimalPose::Walk { cycle: 0.0 };
            let info = NatureInfo::Animal { species, direction, pose, fading: None };
            b.put(x0 + 25 + i as i32, y0 + 1 + row as i32, 0, What::Nature(info, walking));
        }
        let pose = AnimalPose::Dead;
        let direction = Direction::East;
        let info = NatureInfo::Animal { species, direction, pose, fading: None };
        b.put(x0 + 25 + i as i32, y0 + 8, 0, What::Nature(info, None));
    }
    for (i, direction) in Direction::ALL.into_iter().enumerate() {
        for (row, sailing) in [(3, false), (7, true)] {
            let ship = ShipInfo {
                nation: Nation::ALL[i % 4],
                direction,
                sailing,
                loaded: i % 2 == 0,
                expedition: i % 3 == 0,
            };
            b.put(x0 + 35 + i as i32 * 3, y0 + row, i as u8 % 4, What::Ship(ship, None));
        }
    }
    for (i, percent) in [30, 55, 80, 100].into_iter().enumerate() {
        b.put(x0 + 54 + i as i32 * 3, y0 + 2, 0, What::ShipSite(percent));
    }
    for (i, (large, done)) in
        [(false, 0), (true, 0), (false, 40_000), (true, 40_000)].into_iter().enumerate()
    {
        let progress = Progress::new(done + time % 5_000, 50_000);
        b.put(x0 + 54 + i as i32 * 3, y0 + 6, 0, What::Fire(FireInfo { large, progress }));
    }
    let at = |b: &Builder, x, y| b.node(x0 + x, y0 + y);
    let (from, to) = (at(b, 54, 8), at(b, 62, 8));
    let flight = b.over(4_000);
    b.scene.shots.push(Shot { from, to, flight, bursting: None });
    let bursting = Some(b.over(800));
    b.scene.shots.push(Shot { from, to: at(b, 64, 8), flight, bursting });
    let sites = [Site::Flag, Site::Hut, Site::House, Site::Castle, Site::Mine, Site::Harbor];
    for (i, site) in sites.into_iter().enumerate() {
        let (x, y) = at(b, 14 + i as i32, 10);
        b.scene.marks.push(Mark::new(x, y, MarkInfo::Site(site)));
        let (x, y) = at(b, 21 + i as i32, 10);
        b.scene.marks.push(Mark::new(x, y, MarkInfo::Cursor(Some(site))));
    }
    let (x, y) = at(b, 28, 10);
    b.scene.marks.push(Mark::new(x, y, MarkInfo::Cursor(None)));
    let (x, y) = at(b, 31, 10);
    for d in [Direction::West, Direction::SouthWest] {
        b.scene.land.set_road(x, y, d, Some(RoadKind::Normal));
    }
    let next = [
        (Direction::East, false),
        (Direction::NorthEast, true),
        (Direction::SouthEast, false),
        (Direction::NorthWest, false),
    ];
    let marks = Mark::road(&b.scene.land, (x, y), &next, Some(Direction::SouthWest));
    b.scene.marks.extend(marks);
}

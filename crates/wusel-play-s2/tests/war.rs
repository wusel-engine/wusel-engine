// SPDX-License-Identifier: GPL-3.0-or-later

//! Soldiers, catapults and ships: what the rules do with them is drawn, in small
//! worlds without files; with the game's files, all of it has a picture.

use crate::common;
use common::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use wusel_formats_s2::terrain::Landscape;
use wusel_play_s2::Terrain;
use wusel_play_s2::doing::Now;
use wusel_play_s2::eyes::Eyes;
use wusel_play_s2::names;
use wusel_s2::State;
use wusel_s2::arena::ObjId;
use wusel_s2::commands::{Command, ShipOrder};
use wusel_s2::data::{BuildingType, Good, Job, MILITARY_SCALE, Nation, Quality};
use wusel_s2::geometry::Pt;
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::object::Kind;
use wusel_s2::opening::{build_near_headquarters, connect};
use wusel_s2::path::Finder;
use wusel_s2::rng::Rng;
use wusel_s2::seas::ShipDir;
use wusel_s2::settings::{PlayerSetup, Settings, StartWares};
use wusel_view_s2::look::*;
use wusel_view_s2::s2look::S2Look;
use wusel_view_s2::scene::{Player, What};
use wusel_view_s2::view::Window;

const WARRIORS: [Pt; 3] = [Pt { x: 12, y: 14 }, Pt { x: 32, y: 22 }, Pt { x: 50, y: 50 }];

/// Meadow, for sailors with two straits that cross each other.
fn world(seed: u64, sea: bool) -> State {
    let mut land = S2Ground::flat(SIZE, Surface::MEADOW);
    let wet = |p: &Pt| sea && ((21..=24).contains(&p.x) || (36..=40).contains(&p.y));
    SIZE.points().filter(wet).for_each(|p| land.set_around(p, Surface::WATER));
    let players = [Nation::Romans, Nation::Vikings, Nation::Japanese].map(PlayerSetup::human);
    let settings = Settings { seed, start_wares: StartWares::Alot, ..Settings::default() };
    let mut state = State::new(Land::S2(land), &players, settings).unwrap();
    if sea {
        let mut places: Vec<Pt> = Vec::new();
        for p in SIZE.points() {
            let coast = SIZE.neighbours(p).into_iter().any(|n| state.world.sea_from_coast(n) != 0);
            let near = places.iter().any(|&other| SIZE.distance(p, other) < 6);
            if coast && !near && state.calc_quality(p) == Quality::Castle {
                places.push(p);
            }
        }
        state.set_harbors(&places);
    }
    state.start(&WARRIORS.map(Some)).unwrap();
    for player in 0..3 {
        let hq = state.players[player as usize].warehouses[0];
        let goods = [(Good::Boards, 200), (Good::Stones, 200), (Good::Coins, 30)];
        let people = [(Job::Private, 60), (Job::Sergeant, 20), (Job::General, 20), (Job::Builder, 20), (Job::Scout, 9)];
        state.add_to_stock(hq, &goods, &people);
        state.command(player, &Command::Military { values: MILITARY_SCALE }).unwrap();
    }
    state
}

/// Military buildings towards the others, catapults, attacks on everything in reach.
fn fight(state: &mut State, dice: &mut Rng) {
    let player = dice.rand(3) as u8;
    let now = state.now();
    if now % 200 == 0 && now < 12_000 {
        let own: Vec<Pt> = SIZE.points().filter(|&p| state.world.owner(p) == player + 1).collect();
        let hq = |i: usize| WARRIORS[i];
        let others = |p: Pt| (0..3).filter(|&i| i != player as usize).map(|i| SIZE.distance(p, hq(i))).min();
        let good = own.into_iter().filter(|&p| state.quality(p, player) >= Quality::House);
        if let Some(at) = good.min_by_key(|&p| others(p)) {
            use BuildingType::*;
            let building = [Barracks, Watchtower, Catapult][dice.rand(3) as usize];
            if state.command(player, &Command::Build { building, at }).is_ok() {
                let flag = state.world.next(at, wusel_s2::geometry::Dir::SE);
                connect(state, player, flag);
            }
        }
    }
    if now % 60 == 30 {
        let enemy = |k: &Kind| {
            matches!(k, Kind::Building(b) if b.node.player != player && (b.typ.is_military() || b.typ.is_warehouse()))
        };
        let goals: Vec<Pt> = state.objects().filter(|(_, o)| enemy(&o.kind)).map(|(_, o)| o.pos).collect();
        for at in goals {
            let soldiers = state.attackers_for(&mut Finder::default(), player, at);
            if soldiers > 0 {
                let _ = state.command(player, &Command::Attack { at, soldiers, strong: dice.rand(2) == 0 });
                break;
            }
        }
    }
}

fn sail(state: &mut State, dice: &mut Rng) {
    let player = dice.rand(3) as u8;
    let now = state.now();
    if now == 0 {
        for player in 0..3 {
            build_near_headquarters(state, player, BuildingType::HarborBuilding);
            build_near_headquarters(state, player, BuildingType::Shipyard);
        }
    }
    if now == 7000 {
        for player in 0..3 {
            if let Some(&harbor) = state.players[player as usize].harbors.first() {
                let goods = [(Good::Boards, 30), (Good::Stones, 30)];
                state.add_to_stock(harbor, &goods, &[(Job::Builder, 4), (Job::Scout, 9)]);
            }
            let mut point = || SIZE.point(dice.rand(SIZE.count() as u32) as usize);
            assert!((0..200).any(|_| state.launch_ship(player, point()).is_some()));
        }
        let yards: Vec<(Pt, u8)> = state
            .objects()
            .filter_map(|(_, o)| match &o.kind {
                Kind::Building(b) if b.typ == BuildingType::Shipyard => Some((o.pos, b.node.player)),
                _ => None,
            })
            .collect();
        for (at, player) in yards {
            state.command(player, &Command::ShipyardMode { at, ships: true }).unwrap();
        }
    }
    if now > 7000 && now % 100 == 0 {
        if let Some(&harbor) = state.players[player as usize].harbors.first() {
            let harbor = state.pos(harbor);
            let _ = state.command(player, &match dice.rand(3) {
                0 => Command::Exploration { harbor, start: true },
                _ => Command::Expedition { harbor, start: true },
            });
        }
        let order = match dice.rand(8) {
            0 => ShipOrder::Settle,
            i => ShipOrder::Sail(ShipDir::ALL[i as usize % 6]),
        };
        let _ = state.command(player, &Command::Ship { ship: dice.rand(2), order });
    }
}

/// Plays a match and shows `look` every thing and every stone, a few times in a second.
fn play(seed: u64, sea: bool, frames: u32, mut look: impl FnMut(&State, &Eyes, Now)) {
    let mut state = world(seed, sea);
    let mut dice = Rng::new(seed);
    let colors = state.players.iter().map(|p| Player::new(names::nation(p.nation), [200, 0, 0])).collect();
    let mut eyes = Eyes::new(&state, &Terrain::guess(&state, Landscape::Greenland), colors, None);
    let whole = Window { x: 0, y: 0, columns: SIZE.w as u32, rows: SIZE.h as u32 };
    for frame in 0..frames {
        if sea { sail(&mut state, &mut dice) } else { fight(&mut state, &mut dice) }
        state.step();
        state.take_notes();
        // All of the pictures in some stretches, so that jumps show.
        if frame % 7 == 0 || frame % 1000 < 100 {
            eyes.look(&state, &[]);
            let now = Now::new(&state, 0.0);
            eyes.show(&state, now, &whole);
            look(&state, &eyes, now);
        }
    }
}

fn name_of(what: &What) -> Option<String> {
    Some(match what {
        What::Settler(SettlerInfo { pose: Pose::Fight { act, left, .. }, .. }, _) => {
            let act = format!("{act:?}");
            format!("{} {left}", act.split([' ', '(']).next().unwrap())
        }
        What::Ship(info, way) => format!("ship {} {} {}", info.sailing, info.loaded, way.is_some()),
        What::ShipSite(_) => "ship site".into(),
        What::Building(info) => match info.catapult {
            Catapult::Resting if info.expedition.is_some() => "quay".into(),
            Catapult::Resting => return None,
            Catapult::Aiming { .. } => "aims".into(),
            Catapult::Returning { .. } => "returns".into(),
        },
        _ => return None,
    })
}

fn all_matches<T: Send>(one: impl Fn(u64, bool) -> T + Sync) -> Vec<T> {
    std::thread::scope(|s| {
        let one = &one;
        let all = [(1, false), (2, false), (1, true), (2, true)].map(|(seed, sea)| s.spawn(move || one(seed, sea)));
        all.into_iter().map(|t| t.join().unwrap()).collect()
    })
}

#[test]
fn soldiers_stones_and_ships_are_drawn() {
    let seen = all_matches(|seed, sea| {
        let mut seen: BTreeMap<String, u32> = BTreeMap::new();
        let mut before: HashMap<ObjId, (u32, [f32; 2])> = HashMap::new();
        play(seed, sea, 24_000, |state, eyes, now| {
            for thing in &eyes.scene.things {
                if let Some(name) = name_of(&thing.what) {
                    *seen.entry(name).or_default() += 1;
                }
            }
            let count = |wanted: fn(&Kind) -> bool| state.objects().filter(|(_, o)| wanted(&o.kind)).count();
            let drawn = |wanted: fn(&What) -> bool| eyes.scene.things.iter().filter(|t| wanted(&t.what)).count();
            assert_eq!(count(|k| matches!(k, Kind::Stone(_))), eyes.scene.shots.len());
            assert_eq!(count(|k| matches!(k, Kind::Ship(_))), drawn(|w| matches!(w, What::Ship(..))));
            assert_eq!(count(|k| matches!(k, Kind::ShipSite(_))), drawn(|w| matches!(w, What::ShipSite(_))));
            for shot in &eyes.scene.shots {
                *seen.entry(format!("stone bursts: {}", shot.bursting.is_some())).or_default() += 1;
            }
            // Ships do not jump.
            for (id, object) in state.objects() {
                let Kind::Ship(ship) = &object.kind else { continue };
                let land = &eyes.scene.land;
                let (x, y) = (object.pos.x as i32, object.pos.y as i32);
                let done = if ship.walk.moving { now.timer(ship.walk.timer).fraction() } else { 0.0 };
                let (at, way) = (land.place(x, y), land.way(x, y, names::direction(ship.walk.dir)));
                let place = [0, 1].map(|i| at[i] + way[i] * done);
                if let Some((frame, last)) = before.insert(id, (state.now(), place))
                    && frame + 1 == state.now()
                {
                    let whole = land.size();
                    let far = [0, 1].map(|i| {
                        let d = (place[i] - last[i]).abs();
                        d.min(whole[i] - d)
                    });
                    assert!(far[0] < 6.0 && far[1] < 6.0, "{} {last:?} to {place:?}", state.now());
                }
            }
        });
        seen
    });
    let mut all = BTreeMap::new();
    seen.into_iter().flatten().for_each(|(name, n)| *all.entry(name).or_insert(0) += n);
    println!("{all:?}");
    let sides = |act| [true, false].map(|left| format!("{act} {left}"));
    let fights = ["StepApart", "Attack", "Parry", "Hit", "Die"].into_iter().flat_map(sides);
    let others = ["aims", "returns", "stone bursts: false", "stone bursts: true", "ship site", "quay"];
    for wanted in fights.chain(others.map(String::from)) {
        assert!(all.contains_key(&wanted), "never seen: {wanted}, only {all:?}");
    }
    assert!(all.contains_key("ship true true true") && all.contains_key("ship false false false"));
}

#[test]
fn soldiers_and_ships_have_pictures() {
    let folders = folders();
    let Some(folder) = folders.first() else { return };
    let missing = all_matches(|seed, sea| {
        let look = S2Look::open(folder, Landscape::Greenland).unwrap();
        let mut known: HashMap<PictureId, bool> = HashMap::new();
        let mut missing: BTreeSet<String> = BTreeSet::new();
        play(seed, sea, 24_000, |_, eyes, now| {
            for thing in &eyes.scene.things {
                let at = Moment { time: now.ms(), x: thing.x, y: thing.y };
                let mut parts = Parts::default();
                let there = match &thing.what {
                    What::Settler(info, _) => look.settler(info, at, &mut parts),
                    What::Ship(info, _) => look.ship(info, at, &mut parts),
                    What::ShipSite(percent) => look.ship_site(*percent, &mut parts),
                    What::Building(info) => look.building(info, at, &mut parts),
                    _ => continue,
                };
                let mut picture = |p: &Part| *known.entry(p.picture).or_insert_with(|| look.image(p.picture).is_some());
                let any = parts.list.iter().filter(|p| !p.shadow).fold(false, |any, p| picture(p) | any);
                if !there || !any {
                    missing.insert(format!("{:?}", thing.what));
                }
            }
            for shot in &eyes.scene.shots {
                let flying = ShotInfo::Flying { shadow: false, flight: shot.flight };
                let info = shot.bursting.map_or(flying, ShotInfo::Bursting);
                if !look.shot(&info, &mut Parts::default()) {
                    missing.insert(format!("{info:?}"));
                }
            }
        });
        missing
    });
    assert_eq!(missing.into_iter().flatten().take(5).collect::<Vec<_>>(), Vec::<String>::new());
}

/// Swords mark what the rules allow, and a ring what a building reaches.
#[test]
fn marks_for_the_military() {
    use wusel_play_s2::aid::{Targets, known, military_site, ring};
    let mut state = world(3, false);
    let mut dice = Rng::new(3);
    // (each seat has its own)
    let (targets, mut finder): ([Targets; 3], Finder) = Default::default();
    let (mut goals, mut sites, mut taken) = (0, 0, 0);
    for frame in 0..12_000 {
        fight(&mut state, &mut dice);
        state.step();
        // (what was found is kept for less time than this)
        if frame % 50 == 49 {
            let houses = state.objects().filter(|(_, o)| matches!(o.kind, Kind::Building(_)));
            let houses: Vec<Pt> = houses.map(|(_, o)| o.pos).collect();
            for (player, p) in (0..3).flat_map(|player| houses.iter().map(move |&p| (player, p))) {
                if targets[player as usize].attackable(&state, &mut finder, player, p) {
                    goals += 1;
                    assert!(state.attackers_for(&mut finder, player, p) > 0, "nobody can go to {p:?}");
                    assert!(known(&state, Some(player), p).is_some());
                }
            }
        }
        if frame % 500 != 499 {
            continue;
        }
        for player in 0..3 {
            for p in SIZE.points() {
                if military_site(&state, p, player) {
                    sites += 1;
                    let build = Command::Build { building: BuildingType::Barracks, at: p };
                    if sites % 50 == 0 {
                        state.clone().command(player, &build).unwrap();
                    }
                } else if state.quality(p, player) == Quality::Castle {
                    taken += 1;
                    let build = Command::Build { building: BuildingType::Fortress, at: p };
                    if taken % 50 == 0 {
                        state.clone().command(player, &build).unwrap_err();
                    }
                }
            }
        }
    }
    assert!(goals > 10 && sites > 100 && taken > 100, "{goals} goals, {sites} places, {taken} too near");

    let center = Pt::new(20, 20);
    let nodes = ring(&state, center, 6);
    assert_eq!(nodes.len(), 36);
    assert!(nodes.iter().all(|&p| SIZE.distance(center, p) == 6));
    // Around a small world the ring would meet itself.
    assert!(ring(&state, center, 32).is_empty() && ring(&state, center, 0).is_empty());
}

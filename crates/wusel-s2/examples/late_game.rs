// SPDX-License-Identifier: GPL-3.0-or-later

//! How fast is a late game? `late_game [players] [frames] [frame the war begins]`, without
//! game files: players with full stores fill their land with buildings, then everybody
//! attacks his neighbour. Prints how long a game frame takes on the way.

use std::time::{Duration, Instant};
use wusel_s2::State;
use wusel_s2::animals::Species;
use wusel_s2::data::{BuildingType, Good, Job, Nation};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Ground, LEVEL, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::object::Kind;
use wusel_s2::opening::{ECONOMY, Economy, Invasion};
use wusel_s2::path::Finder;
use wusel_s2::rng::Rng;
use wusel_s2::settings::{PlayerSetup, Settings, StartWares};

/// Land per player.
const CELL: u16 = 56;

fn world(count: u16) -> (S2Ground, Vec<Pt>) {
    let columns = (1..).find(|c| c * c >= count).unwrap_or(1);
    let size = Size { w: columns * CELL, h: count.div_ceil(columns) * CELL };
    let mut land = S2Ground::flat(size, Surface::MEADOW);
    let mut dice = Rng::new(3);
    for p in size.points() {
        land.set_resource(p, Resource::new(ResourceKind::Water, 7));
    }
    for _ in 0..size.count() / 40 {
        land.set_height(size.point(dice.rand(size.count() as u32) as usize), LEVEL + 1 + dice.rand(2) as u8);
    }
    let cells = (0..count).map(|i| Pt::new(i % columns * CELL + CELL / 2, i / columns * CELL + CELL / 2));
    let places: Vec<Pt> = cells.collect();
    for &hq in &places {
        let at = |x: i32, y: i32| size.wrap(i32::from(hq.x) + x, i32::from(hq.y) + y);
        let hills = [(-13, 0, ResourceKind::Coal), (0, -13, ResourceKind::Iron), (13, 0, ResourceKind::Gold)];
        for (x, y, kind) in hills {
            for p in std::iter::once(at(x, y)).chain(size.around(at(x, y), 4)) {
                land.set_around(p, Surface::MOUNTAIN);
                land.set_resource(p, Resource::new(kind, 7));
            }
        }
        for p in size.around(at(0, 15), 3) {
            land.set_around(p, Surface::WATER);
            land.set_resource(p, Resource::new(ResourceKind::Fish, 7));
        }
    }
    (land, places)
}

fn begin(count: u16) -> State {
    let nations = [Nation::Romans, Nation::Vikings, Nation::Africans, Nation::Japanese];
    let players: Vec<_> = (0..usize::from(count)).map(|i| PlayerSetup::human(nations[i % 4])).collect();
    let mut settings = Settings { start_wares: StartWares::Alot, ..Settings::default() };
    settings.options.peaceful = true;
    let (land, places) = world(count);
    let size = land.size();
    let mut state = State::new(Land::S2(land), &players, settings).expect("a world");
    state.start(&places.iter().copied().map(Some).collect::<Vec<_>>()).expect("room for everybody");
    let mut dice = Rng::new(5);
    for _ in 0..size.count() / 5 {
        let p = size.point(dice.rand(size.count() as u32) as usize);
        let near = places.iter().any(|&hq| size.distance(hq, p) < 6);
        if near || state.world.object(p).is_some() || state.world.is_water(p) {
            continue;
        }
        if dice.rand(20) == 0 {
            state.spawn_animal(p, Species::Deer);
        } else if dice.rand(15) == 0 {
            state.place_granite(p, 0, 5);
        } else {
            state.plant_tree(p, dice.rand(5) as u8, 3);
        }
    }
    for hq in places {
        let Some(hq) = state.building_at(hq) else { continue };
        let goods = [Good::Boards, Good::Stones, Good::Beer, Good::Sword, Good::ShieldRomans, Good::Bread, Good::Coins];
        let people = [(Job::Private, 250), (Job::Sergeant, 40), (Job::Builder, 20), (Job::Helper, 400), (Job::PackDonkey, 100)];
        state.add_to_stock(hq, &goods.map(|good| (good, 800)), &people);
    }
    state
}

/// What was going on at the end of an interval.
fn describe(state: &State) -> String {
    let number = |test: fn(&Kind) -> bool| state.objects().filter(|(_, o)| test(&o.kind)).count();
    format!(
        "{} buildings, {} roads, {} people, {} wares, {} fights, {} events",
        number(|k| matches!(k, Kind::Building(b) if b.typ != BuildingType::Unused)),
        number(|k| matches!(k, Kind::Road(_))),
        number(|k| matches!(k, Kind::Figure(_))),
        number(|k| matches!(k, Kind::Ware(_))),
        number(|k| matches!(k, Kind::Fight(_))),
        state.events.len(),
    )
}

/// How long the questions of computer players take, on average over all players.
fn questions(state: &State) {
    let mut finder = Finder::default();
    let players: Vec<u8> = (0..state.players.len() as u8).filter(|&i| !state.players[usize::from(i)].defeated).collect();
    let mut time = |what: &str, ask: &mut dyn FnMut(&mut Finder, u8) -> usize| {
        let begin = Instant::now();
        let found: usize = players.iter().map(|&player| ask(&mut finder, player)).sum();
        let ms = begin.elapsed().as_secs_f64() * 1000.0 / players.len() as f64;
        println!("    {what}: {ms:.3} ms, {} found", found / players.len());
    };
    let hq = |player: u8| state.players[usize::from(player)].hq.unwrap_or(Pt::new(0, 0));
    time("attack_targets", &mut |finder, player| state.attack_targets(finder, player).len());
    time("nodes_for_roads", &mut |_, player| state.nodes_for_roads(player).into_iter().filter(|&reached| reached).count());
    time("goods_wanted, all goods", &mut |_, player| {
        Good::ALL.into_iter().map(|good| state.goods_wanted(player, good).missing as usize).sum()
    });
    time("places_for a farm within 30", &mut |_, player| state.places_for(player, BuildingType::Farm, hq(player), 30).len());
    time("work_near for a woodcutter", &mut |_, player| {
        state.work_near(BuildingType::Woodcutter, player, hq(player)).ready as usize
    });
    time("a road with flags over 20 nodes", &mut |finder, player| {
        let from = state.world.next(hq(player), Dir::SE);
        let far = state.flags_near(player, from, 20).pop().map(|flag| state.pos(flag));
        far.and_then(|to| state.route_with_flags(finder, from, to, 100)).map_or(0, |route| route.len())
    });
    time("nearest_warehouse for 20 flags", &mut |finder, player| {
        let flags = state.flags_near(player, hq(player), 20).into_iter().rev().take(20);
        let any = |_: &State, _| true;
        flags.filter_map(|flag| state.nearest_warehouse(&mut finder.road, player, flag, any, true, false, None)).count()
    });
}

/// How long a frame took, and how many roads disappeared in it.
#[derive(Clone, Copy)]
struct Frame {
    time: Duration,
    roads_lost: usize,
}

/// The frames, the state of things after every tenth of them, and the hash.
fn play(count: u16, frames: u32, war: u32) -> (Vec<Frame>, Vec<String>, u64) {
    let mut state = begin(count);
    let mut economies: Vec<Economy> = (0..count as u8).map(Economy::new).collect();
    for economy in &mut economies {
        economy.sites = 12;
        economy.list = (0..8).flat_map(|_| ECONOMY).collect();
    }
    let (mut all, mut story) = (Vec::with_capacity(frames as usize), Vec::new());
    for frame in 1..=frames {
        let roads = |state: &State| state.players.iter().map(|p| p.roads.len()).sum::<usize>();
        let before = roads(&state);
        let begin = Instant::now();
        state.step();
        let time = begin.elapsed();
        all.push(Frame { time, roads_lost: before.saturating_sub(roads(&state)) });
        state.take_notes();
        if frame == war {
            state.settings.options.peaceful = false;
        }
        if frame % 100 == 0 {
            // One after the other: looking for places takes its time.
            let player = (frame / 100 % u32::from(count)) as u8;
            economies[usize::from(player)].go_on(&mut state);
            Invasion { player, enemy: (player + 1) % count as u8 }.go_on(&mut state);
        }
        if frame % (frames / 10).max(1) == 0 {
            story.push(describe(&state));
        }
    }
    questions(&state);
    (all, story, state.hash())
}

fn main() {
    let mut numbers = std::env::args().skip(1).map(|arg| arg.parse::<u32>().expect("a number"));
    let mut next = |usual| numbers.next().unwrap_or(usual);
    let (count, frames, war) = (next(4) as u16, next(100_000), next(70_000));
    let size = world(count).0.size();
    println!("{count} players, {} × {}", size.w, size.h);
    // Twice the same match. Of the two times of a frame the shorter one counts, so that other
    // programs on the machine disturb less.
    let [(first, story, hash), (second, _, again)] = [(); 2].map(|()| play(count, frames, war));
    assert_eq!(hash, again);
    let shorter = |(a, b): (Frame, Frame)| if a.time < b.time { a } else { b };
    let all: Vec<Frame> = first.into_iter().zip(second).map(shorter).collect();
    let interval = (frames as usize / 10).max(1);
    for (i, (all, story)) in all.chunks(interval).zip(story).enumerate() {
        let ms = |time: Duration| time.as_secs_f64() * 1000.0;
        let mean = ms(all.iter().map(|f| f.time).sum()) / all.len() as f64;
        println!(
            "{}: {mean:.4} ms per frame ({:.0} per second), {} over 2 ms; {story}",
            (i + 1) * interval,
            1000.0 / mean,
            all.iter().filter(|f| ms(f.time) > 2.0).count(),
        );
        let mut slowest = all.to_vec();
        slowest.sort_by_key(|f| std::cmp::Reverse(f.time));
        let slowest = slowest.iter().take(4).map(|f| format!("{:.2} ms ({} roads lost)", ms(f.time), f.roads_lost));
        println!("    slowest: {}", slowest.collect::<Vec<_>>().join(", "));
    }
    println!("hash {hash:016x}");
}

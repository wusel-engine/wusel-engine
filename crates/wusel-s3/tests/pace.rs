// SPDX-License-Identifier: GPL-3.0-or-later

//! How long things take at the beginning of a match, against what was seen in
//! the original on the same map with the same orders. Needs the game, see
//! `maps.rs`.

use std::path::Path;
use wusel_formats_s3::DATA_VARIABLE;
use wusel_formats_s3::map::{MapFile, StartGoods};
use wusel_s3::building::Phase;
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::ground::Ground as _;
use wusel_s3::kinds::{BuildingKind, Good, MovableKind, People};
use wusel_s3::load::{Setup, start};
use wusel_s3::movable::Job;
use wusel_s3::state::State;
use wusel_s3::timer::SLICE;

fn begin(people: People, goods: StartGoods) -> Option<State> {
    let Some(folder) = std::env::var_os(DATA_VARIABLE) else {
        eprintln!("skipped: {DATA_VARIABLE} is not set");
        return None;
    };
    let map = MapFile::open(&Path::new(&folder).join("Map/MULTI/384-2-Artokia.map")).expect("the map");
    let mut setup = Setup::of_map(&map).expect("a setup");
    setup.start_goods = Some(goods);
    setup.seats[0].as_mut().expect("a first player").people = people;
    let (mut state, _) = start(&map, &setup).expect("a match");
    state.options.fog = false;
    Some(state)
}

/// Seconds since the beginning.
fn time(s: &State) -> f32 {
    s.now as f32 / 1000.0
}

fn build(s: &mut State, kind: BuildingKind, offset: (i32, i32)) -> Pos {
    let near = s.players[0].start.plus(offset);
    let place = s.read().unwrap().sites(0, kind, near, 25).next().unwrap_or_else(|| panic!("no place for {kind:?}")).at;
    s.apply(0, &Command::Build { kind, at: place }).expect("room");
    place
}

fn stock(s: &State, good: Good) -> u32 {
    let (r, (width, height)) = (s.read().unwrap(), s.size());
    let places = (0..height).flat_map(|y| (0..width).map(move |x| Pos::new(x, y)));
    places.filter(|p| p.distance(s.players[0].start) < 45).map(|p| r.stack_size(p, good) as u32).sum()
}

/// A woodcutter's house beside the tower. In the original five diggers come,
/// the ground is level after 50 seconds and the house stands after 94.
#[test]
fn first_house() {
    let Some(mut s) = begin(People::Roman, StartGoods::Low) else { return };
    let from = time(&s);
    let place = build(&mut s, BuildingKind::Lumberjack, (10, -1));
    let mut seen: Vec<(Phase, f32)> = Vec::new();
    let mut most = (0, 0);
    while time(&s) < from + 300.0 {
        s.step();
        let Some(phase) = s.buildings.iter().find(|b| b.pos == place).map(|b| b.phase) else { panic!("it is gone") };
        if seen.last().is_none_or(|l| l.0 != phase) {
            seen.push((phase, time(&s) - from));
        }
        let count = |kind| s.movables.iter().filter(|m| m.kind == kind && m.player == 0).count();
        most = (most.0.max(count(MovableKind::Digger)), most.1.max(count(MovableKind::Bricklayer)));
        if phase == Phase::Finished {
            break;
        }
    }
    eprintln!("diggers and bricklayers {most:?}, phases {seen:?}");
    let when = |wanted: Phase| seen.iter().find(|s| s.0 == wanted).map_or(f32::MAX, |s| s.1);
    let level = when(Phase::WaitingForGoods).min(when(Phase::Bricklaying));
    assert!((35.0..65.0).contains(&level), "level after {level} seconds");
    let finished = when(Phase::Finished);
    assert!((75.0..115.0).contains(&finished), "finished after {finished} seconds");
}

/// Woodcutter, stonecutter, forester and sawmill of the Egyptians with many
/// goods. In the original all stand after a little more than two minutes; then
/// there are three stones and one trunk a minute, and one plank of each trunk.
/// (Here the sawmill finds no room where it stood there, but only on a slope on the other side of the
/// tower: its time says nothing.)
#[test]
fn first_production() {
    let Some(mut s) = begin(People::Egyptian, StartGoods::High) else { return };
    for (kind, offset) in [
        (BuildingKind::Lumberjack, (10, -1)),
        (BuildingKind::Stonecutter, (-4, 15)),
        (BuildingKind::Forester, (28, 13)),
        (BuildingKind::Sawmill, (10, 11)),
    ] {
        let at = build(&mut s, kind, offset);
        let from = s.players[0].start;
        eprintln!("{kind:?} at {},{} from the tower", at.x - from.x, at.y - from.y);
    }
    let mut finished = 0.0;
    let mut level = Vec::new();
    // what the diggers do
    let digging = |s: &State| {
        let land = s.land().unwrap();
        for b in s.buildings.iter().filter(|b| b.player == 0 && b.phase == Phase::Levelling) {
            let uneven = b.data().area_at(b.pos).filter(|&p| land.height(p) != b.height).count();
            let of_site = s.movables.iter().filter(|m| matches!(&m.job, Job::Digger(d) if d.site == Some(b.id)));
            let far: Vec<i32> = of_site.map(|m| m.pos.distance(b.pos)).collect();
            eprintln!("{:.0} s: {:?}, {uneven} of {} fields uneven, diggers so far away: {far:?}", time(s), b.kind, b.data().area.len());
        }
    };
    for minute in 1..=12 {
        for _ in 0..60 * 40 {
            s.step();
            if minute <= 2 && s.now % 10_000 < SLICE {
                digging(&s);
            }
            for b in s.buildings.iter().filter(|b| b.player == 0) {
                let step = (b.kind, b.phase);
                if matches!(b.phase, Phase::Bricklaying | Phase::Finished) && !level.contains(&step) {
                    level.push(step);
                    let count = |kind| s.movables.iter().filter(|m| m.kind == kind && m.player == 0).count();
                    let (diggers, layers) = (count(MovableKind::Digger), count(MovableKind::Bricklayer));
                    eprintln!("{:.0} s: {step:?}, {diggers} diggers, {layers} bricklayers", time(&s));
                }
            }
            let mut others = s.buildings.iter().filter(|b| b.player == 0 && b.kind != BuildingKind::Sawmill);
            if finished == 0.0 && others.all(|b| b.is_finished()) {
                finished = time(&s);
            }
        }
        let made = |g: Good| s.players[0].statistics.produced[g.index()];
        eprintln!(
            "minute {minute}: planks {} ({} made), stones {} ({}), trunks {} ({}), hammers {}, shovels {}",
            stock(&s, Good::Plank), made(Good::Plank), stock(&s, Good::Stone), made(Good::Stone),
            stock(&s, Good::Trunk), made(Good::Trunk), stock(&s, Good::Hammer), stock(&s, Good::Blade),
        );
    }
    eprintln!("all but the sawmill finished after {finished} seconds");
    assert!((100.0..160.0).contains(&finished), "all finished after {finished} seconds");
}

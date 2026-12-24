// SPDX-License-Identifier: GPL-3.0-or-later

//! Small worlds built here, without game files.

use wusel_s2::State;
use wusel_s2::commands::{Command, Refused};
use wusel_s2::data::{BuildingType, Good, Job, Nation};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::object::Kind;
use wusel_s2::settings::{PlayerSetup, Settings, StartWares};

const HQ: Pt = Pt { x: 16, y: 16 };

fn meadow(w: u16, h: u16) -> S2Ground {
    S2Ground::flat(Size::new(w, h), Surface::MEADOW)
}

/// One player with a headquarters in the middle of flat land.
fn world(ground: S2Ground, wares: StartWares) -> State {
    let settings = Settings { start_wares: wares, ..Settings::default() };
    let mut state = State::new(Land::S2(ground), &[PlayerSetup::human(Nation::Romans)], settings).unwrap();
    state.start(&[Some(HQ)]).unwrap();
    state
}

fn hq_flag(state: &State) -> Pt {
    state.world.next(HQ, Dir::SE)
}

fn run(state: &mut State, frames: u32) {
    for i in 0..frames {
        state.step();
        if i % 50 == 0 {
            sound(state);
        }
    }
}

/// Nothing contradicts itself.
#[track_caller]
fn sound(state: &State) {
    let faults = state.check();
    assert!(faults.is_empty(), "frame {}:\n{}", state.now(), faults.join("\n"));
}

fn people(state: &State, job: Job) -> usize {
    state.objects().filter(|(_, o)| matches!(&o.kind, Kind::Figure(f) if f.job == job)).count()
}

/// A building site with a road to the headquarters.
fn site_with_road(state: &mut State, typ: BuildingType, steps: usize) -> Pt {
    let flag = hq_flag(state);
    let end = (0..steps).fold(flag, |p, _| state.world.next(p, Dir::E));
    let at = state.world.next(end, Dir::NW);
    state.command(0, &Command::Build { building: typ, at }).unwrap();
    state.command(0, &Command::BuildRoad { from: flag, route: vec![Dir::E; steps], boats: false }).unwrap();
    at
}

#[test]
fn headquarters_stands_on_its_land() {
    let state = world(meadow(32, 32), StartWares::Normal);
    let hq = state.warehouse_at(HQ).unwrap();
    assert_eq!(state.warehouse(hq).goods(Good::Boards), 44);
    assert!(state.flag_at(hq_flag(&state)).is_some());
    for p in state.world.size().points() {
        let distance = state.world.size().distance(p, HQ);
        assert_eq!(state.world.owner(p), u8::from(distance <= 9), "{p:?}");
        assert_eq!(state.sees(p, 0), distance <= 9 + 3, "{p:?}");
    }
}

#[test]
fn carrier_comes_to_a_road() {
    let mut state = world(meadow(32, 32), StartWares::Normal);
    let flag = hq_flag(&state);
    state.command(0, &Command::BuildRoad { from: flag, route: vec![Dir::E; 4], boats: false }).unwrap();
    run(&mut state, 600);
    let road = state.players[0].roads[0];
    let carrier = state.road(road).carriers[0].expect("a carrier belongs to the road");
    // He waits in the middle.
    assert_eq!(state.pos(carrier), Pt::new(flag.x + 2, flag.y));
    assert_eq!(people(&state, Job::Helper), 1);
}

#[test]
fn woodcutter_is_built() {
    let mut state = world(meadow(32, 32), StartWares::Normal);
    let hq = state.warehouse_at(HQ).unwrap();
    let boards = state.warehouse(hq).goods(Good::Boards);
    let at = site_with_road(&mut state, BuildingType::Woodcutter, 4);
    let mut done = None;
    for frame in 0..10_000 {
        run(&mut state, 1);
        if state.building_at(at).is_some() {
            done = Some(frame);
            break;
        }
    }
    let done = done.expect("the woodcutter's hut is never finished");
    assert!((1000..6000).contains(&done), "finished after {done} frames");
    assert_eq!(state.warehouse(hq).goods(Good::Boards), boards - 2);
    run(&mut state, 2000);
    let hut = state.building_at(at).unwrap();
    assert!(state.building(hut).has_worker(), "the woodcutter has come");
    assert_eq!(people(&state, Job::Builder), 0, "the builder is back home");
}

/// Two sites on one long road with several carriers: every ware changes hands at the flags.
#[test]
fn wares_go_from_hand_to_hand() {
    let mut state = world(meadow(48, 48), StartWares::Normal);
    let flag = hq_flag(&state);
    let first = site_with_road(&mut state, BuildingType::Woodcutter, 3);
    let between = state.world.next(first, Dir::SE);
    let end = (0..3).fold(between, |p, _| state.world.next(p, Dir::E));
    let second = state.world.next(end, Dir::NW);
    state.command(0, &Command::Build { building: BuildingType::Forester, at: second }).unwrap();
    state.command(0, &Command::BuildRoad { from: between, route: vec![Dir::E; 3], boats: false }).unwrap();
    let mut waited = 0;
    for _ in 0..12_000 {
        run(&mut state, 1);
        let wares = state.flag(state.flag_at(between).unwrap()).wares.len();
        waited = waited.max(wares);
        assert!(wares <= 8);
    }
    assert!(waited > 0, "nothing was ever put down between the roads");
    for at in [first, second] {
        let id = state.building_at(at).expect("not finished");
        assert!(state.building(id).has_worker());
    }
    // (The woodcutter is at work already.)
    let material = |ware: &&wusel_s2::ObjId| state.ware(**ware).good != Good::Wood;
    assert_eq!(state.players[0].wares.iter().filter(material).count(), 0, "all wares are where they belong");
    // The flag goes, both roads and the second building with it.
    state.command(0, &Command::DestroyFlag { at: between }).unwrap();
    run(&mut state, 3000);
    assert_eq!(state.players[0].roads.len(), 0);
    assert!(state.building_at(first).is_none(), "a building does not stand without its flag");
    assert!(state.flag_at(flag).is_some());
}

/// Saved at any moment, the match goes on as if it had not been.
#[test]
fn saved_and_loaded_on_the_way() {
    let mut state = world(meadow(32, 32), StartWares::Low);
    let mut twin = world(meadow(32, 32), StartWares::Low);
    for state in [&mut state, &mut twin] {
        site_with_road(state, BuildingType::Sawmill, 4);
    }
    for _ in 0..60 {
        run(&mut state, 97);
        for _ in 0..97 {
            twin.step();
        }
        assert_eq!(state.hash(), twin.hash(), "frame {}", state.now());
        twin = State::load(&state.save().unwrap()).unwrap();
        assert_eq!(state.hash(), twin.hash(), "loading changes something");
    }
    assert!(state.objects().any(|(_, o)| matches!(&o.kind, Kind::Building(b) if b.typ == BuildingType::Sawmill)));
    // Another seed is another match, but not another opening.
    let settings = Settings { seed: 77, ..Settings::default() };
    let player = [PlayerSetup::human(Nation::Romans)];
    let other = State::new(Land::S2(meadow(32, 32)), &player, settings).unwrap();
    assert_ne!(other.hash(), world(meadow(32, 32), StartWares::Normal).hash());
}

/// Damaged saves are an error, not a crash.
#[test]
fn damaged_saves_are_refused() {
    let state = world(meadow(32, 32), StartWares::Normal);
    let saved = state.save().unwrap();
    assert!(State::load(&saved[..saved.len() / 2]).is_err());
    assert!(State::load(&[]).is_err());
    assert!(State::load(&[0xFF; 100]).is_err());
    for i in (0..saved.len()).step_by(saved.len() / 200) {
        let mut damaged = saved.clone();
        damaged[i] ^= 0x10;
        assert!(State::load(&damaged).is_err(), "byte {i} does not matter");
    }
}

/// What cannot be done is refused with a reason and changes nothing.
#[test]
fn senseless_orders_are_refused() {
    let mut state = world(meadow(32, 32), StartWares::Normal);
    let flag = hq_flag(&state);
    let free = Pt::new(20, 18);
    let before = state.hash();
    let build = |building, at| Command::Build { building, at };
    let road = |from, route| Command::BuildRoad { from, route, boats: false };
    for (command, reason) in [
        (build(BuildingType::Woodcutter, HQ), Refused::Place),
        (build(BuildingType::Woodcutter, Pt::new(1, 1)), Refused::Place),
        (build(BuildingType::Woodcutter, Pt::new(100, 1)), Refused::Value),
        (build(BuildingType::Headquarters, free), Refused::Forbidden),
        (build(BuildingType::Vineyard, free), Refused::Forbidden),
        (road(flag, vec![Dir::E]), Refused::Route),
        (road(flag, vec![]), Refused::Route),
        (road(free, vec![Dir::E; 3]), Refused::NothingThere),
        (Command::DestroyBuilding { at: free }, Refused::NothingThere),
        (Command::Distribution { shares: vec![1, 2] }, Refused::Value),
        (Command::OfferPact { to: 5, kind: wusel_s2::pacts::PactKind::Alliance, frames: None }, Refused::Player),
    ] {
        assert_eq!(state.command(0, &command), Err(reason), "{command:?}");
    }
    assert_eq!(state.command(3, &Command::Surrender), Err(Refused::Player));
    assert_eq!(state.hash(), before);
}

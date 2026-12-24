// SPDX-License-Identifier: GPL-3.0-or-later

//! Worlds and towns of the first game.

use wusel_formats_s1::map::{Map, MapNumber, Size as WorldSize};
use wusel_formats_s1::mission::MISSIONS;
use wusel_s2::State;
use wusel_s2::commands::{Command, Refused};
use wusel_s2::data::{BuildingType, Good, Job, Nation, Quality};
use wusel_s2::first::{self, Level};
use wusel_s2::first_land::{cell, node};
use wusel_s2::geometry::{Dir, Pt};
use wusel_s2::opening::{build_near_headquarters, connect};
use wusel_s2::settings::{Exploration, Options, PlayerSetup, Settings};
use wusel_stats::Changes;

fn settings() -> Settings {
    let options = Options { influence: true, ..Options::default() };
    Settings { exploration: Exploration::Disabled, options, ..Settings::default() }
}

fn party(supplies: u8, growth: u8) -> PlayerSetup {
    PlayerSetup { first: Some(Level { supplies, growth }), ..PlayerSetup::human(Nation::Romans) }
}

fn at(place: (u8, u8)) -> Pt {
    node(WorldSize::MISSION, place.0.into(), place.1.into())
}

fn world(number: MapNumber, castles: &[Option<Pt>], players: &[PlayerSetup]) -> State {
    let map = Map::generate(number, WorldSize::MISSION);
    let none = Changes::default();
    State::from_world(&map, castles, players, settings(), &none, &none).expect("a world")
}

fn steps(state: &mut State, frames: u32) {
    for _ in 0..frames {
        state.step();
        state.take_notes();
    }
}

#[test]
fn cells_are_nodes() {
    for number in 1..=8 {
        let size = WorldSize::new(number).expect("a size");
        let nodes = wusel_s2::first_land::size(size);
        for i in (0..size.cells()).step_by(7) {
            let (column, row) = size.position(i);
            let p = node(size, column as usize, row as usize);
            assert_eq!(cell(size, p), (column as usize, row as usize));
            use wusel_formats_s1::map::Direction as D;
            let same = [
                (D::Right, Dir::E),
                (D::DownRight, Dir::SE),
                (D::DownLeft, Dir::SW),
                (D::Left, Dir::W),
                (D::UpLeft, Dir::NW),
                (D::UpRight, Dir::NE),
            ];
            for (theirs, ours) in same {
                let (c, r) = size.position(size.neighbor(i, theirs));
                assert_eq!(nodes.neighbour(p, ours), node(size, c as usize, r as usize), "size {number}, {p:?} {ours:?}");
            }
        }
    }
}

/// The places the original gives its castles are good ones by our rules too.
#[test]
fn castles_of_the_missions() {
    let (mut good, mut all) = (0, 0);
    for mission in MISSIONS.iter().filter(|m| m.castle.is_some()) {
        let count = 1 + mission.opponents.len();
        let state = world(mission.map, &vec![None; count], &vec![party(20, 20); count]);
        for place in mission.castle.iter().chain(mission.opponents.iter().flat_map(|o| &o.castle)) {
            all += 1;
            good += usize::from(state.castle_possible(at(*place)));
        }
        assert!(state.best_castle().is_some());
    }
    assert_eq!((good, all), (56, 56));
}

/// What is kept about the land from one castle to the next does not change where they come.
#[test]
fn castles_one_after_the_other() {
    let mut state = world(MISSIONS[0].map, &vec![None; 4], &vec![party(20, 20); 4]);
    let mut places = wusel_s2::first_land::Places::new(&state);
    for player in 0..4 {
        let at = state.best_castle_of(&mut places).expect("a place");
        assert_eq!(state.best_castle(), Some(at));
        state.place_castle(player, at).expect("a good place");
    }
}

#[test]
fn a_castle_is_placed_once() {
    let mut state = world(MISSIONS[0].map, &[None, None], &[party(35, 30), party(5, 30)]);
    assert!(state.wants_castle(0) && state.wants_castle(1));
    steps(&mut state, 100);
    let place = state.best_castle().expect("a place");
    state.command(0, &Command::PlaceCastle { at: place }).expect("a good place");
    assert_eq!(state.command(0, &Command::PlaceCastle { at: place }), Err(Refused::Exists));
    assert_eq!(state.command(1, &Command::PlaceCastle { at: place }), Err(Refused::Place));
    assert_eq!(state.players[0].hq, Some(place));
    // Land in eight rings, less a corner here and there.
    let land = state.world.size().points().filter(|&p| state.world.owner(p) == 1).count();
    assert!((190..=217).contains(&land), "{land}");
    let goods = |good| state.goods_in_warehouses(0, good);
    assert_eq!((goods(Good::Boards), goods(Good::Sword)), (140, 147));
}

/// Level 7 as seen in a saved game of the original.
#[test]
fn supplies() {
    let start = first::start(7);
    let list = [
        (Good::Fish, 1),
        (Good::Grain, 2),
        (Good::Boards, 20),
        (Good::Stones, 6),
        (Good::IronOre, 3),
        (Good::Coal, 6),
        // Less those of the people the castle begins with.
        (Good::Hammer, 10 - 4),
        (Good::PickAxe, 4 - 3),
        (Good::Sword, 24 - 3),
    ];
    for (good, count) in list {
        assert_eq!(start.goods[good], count, "{good:?}");
    }
}

#[test]
fn settlers_come_by_themselves_and_some_are_knights() {
    let mission = &MISSIONS[15];
    let mut state = world(mission.map, &[mission.castle.map(at)], &[party(26, 40)]);
    let people = |state: &State, job| state.people_in_warehouses(0, job);
    let before = (people(&state, Job::Helper), people(&state, Job::Private));
    steps(&mut state, 200 * 20);
    let knights: u32 = wusel_s2::data::SOLDIERS.iter().map(|&j| state.players[0].stock.people[j]).sum();
    assert_eq!(people(&state, Job::Helper) - before.0, 14);
    assert_eq!(knights - 3, 6);
    // Weapons and helpers become knights at once.
    state.command(0, &Command::CallKnights { count: 5 }).expect("weapons");
    let now: u32 = wusel_s2::data::SOLDIERS.iter().map(|&j| state.players[0].stock.people[j]).sum();
    assert_eq!(now, knights + 5);
}

#[test]
fn a_town_of_the_first_game() {
    let mission = &MISSIONS[15];
    let mut state = world(mission.map, &[mission.castle.map(at)], &[party(40, 40)]);
    let refused = state.may_build(0, BuildingType::Well, mission.castle.map(at).expect("a castle"));
    assert_eq!(refused, Err(Refused::Forbidden));
    use BuildingType as B;
    let wanted = [B::Woodcutter, B::Sawmill, B::Quarry, B::Barracks, B::Metalworks, B::Armory];
    for typ in wanted {
        let place = build_near_headquarters(&mut state, 0, typ).unwrap_or_else(|| panic!("no place for {typ:?}"));
        connect(&mut state, 0, place);
    }
    steps(&mut state, 60_000);
    for typ in wanted {
        let own = &state.players[0];
        let built = own.usual[typ].len() + own.military.iter().filter(|&&b| state.building(b).typ == typ).count();
        assert_eq!(built, 1, "{typ:?}");
    }
    let stock = &state.players[0].stock.goods;
    // One piece of steel for a sword and a shield; the knights carry theirs.
    let start = first::start(40).goods;
    let knights: u32 = wusel_s2::data::SOLDIERS.iter().map(|&j| state.players[0].stock.people[j]).sum::<u32>() - 3;
    let new = |good| stock[good] + knights - start[good];
    assert!(new(Good::Sword) > 0 && new(Good::ShieldRomans).abs_diff(new(Good::Sword)) <= 1);
    let hut = state.players[0].military[0];
    assert_eq!(state.max_troops(hut), 3);
    assert!(!state.military(hut).troops.is_empty());
    // Saved and loaded it goes on in the same way.
    let mut again = State::load(&state.save().expect("a saved game")).expect("a saved game");
    steps(&mut state, 500);
    steps(&mut again, 500);
    assert_eq!(state.hash(), again.hash());
}

#[test]
fn small_houses_stand_on_any_grass() {
    let state = world(MISSIONS[11].map, &[None], &[party(20, 20)]);
    let count = |q: Quality| state.world.size().points().filter(|&p| state.calc_quality(p) == q).count();
    let (hut, castle, mine) = (count(Quality::Hut), count(Quality::Castle), count(Quality::Mine));
    assert!(hut > 300 && castle > 300 && mine > 50, "{hut} {castle} {mine}");
}

/// The training games end when the task is done.
#[test]
fn tasks_of_the_training_games() {
    use wusel_s2::settings::{Objective, Task};
    let made = |state: &mut State, goods: &[Good], n: u32| {
        goods.iter().for_each(|&g| state.players[0].statistics.made_of[g] = n);
        steps(state, 40);
        state.winners.len()
    };
    let cases: [(Task, &[Good], u32); 4] = [
        (Task::BoardsAndStones, &[Good::Boards, Good::Stones], 5),
        (Task::FishMeatAndBread, &[Good::Fish, Good::Meat, Good::Bread], 5),
        (Task::SteelAndGold, &[Good::Iron, Good::Coins], 5),
        (Task::WeaponsAndTools, &[Good::Sword, Good::Hammer], 10),
    ];
    for (task, goods, n) in cases {
        let mut state = world(MISSIONS[11].map, &[None], &[party(30, 30)]);
        state.settings.objective = Objective::Task(task);
        assert_eq!(made(&mut state, goods, n - 1), 0, "{task:?}");
        assert_eq!(made(&mut state, &goods[1..], n), 0, "{task:?}");
        assert_eq!(made(&mut state, goods, n), 1, "{task:?}");
    }
}

#[test]
fn goods_have_an_order() {
    let mut state = world(MISSIONS[11].map, &[None], &[party(20, 20)]);
    assert_eq!(state.transport_order(0), first::TRANSPORT_ORDER);
    let mut goods = first::TRANSPORT_ORDER.to_vec();
    goods.reverse();
    state.command(0, &Command::GoodsOrder { goods: goods.clone(), stores: false }).expect("an order");
    assert_eq!(state.transport_order(0).to_vec(), goods);
    state.command(0, &Command::GoodsOrder { goods: goods.clone(), stores: true }).expect("an order");
    assert_eq!(state.players[0].first.expect("the first game").evacuation.to_vec(), goods);
    goods[3] = goods[4];
    assert_eq!(state.command(0, &Command::GoodsOrder { goods, stores: true }), Err(Refused::Value));
}

#[test]
fn garrisons_follow_the_settings() {
    let mission = &MISSIONS[15];
    let mut state = world(mission.map, &[mission.castle.map(at)], &[party(40, 0)]);
    state.command(0, &Command::CallKnights { count: 5 }).expect("weapons");
    let place = build_near_headquarters(&mut state, 0, BuildingType::Barracks).expect("a place");
    connect(&mut state, 0, place);
    steps(&mut state, 12_000);
    let hut = state.players[0].military[0];
    let inside = |state: &State| state.military(hut).troops.len();
    assert_eq!(inside(&state), 1, "no enemy is near");
    let full = |castle| Command::Garrisons { steps: [[4, 0]; 4], castle };
    // The castle keeps its knights before the houses get any.
    state.command(0, &full(99)).expect("a setting");
    steps(&mut state, 2_000);
    assert_eq!(inside(&state), 1);
    state.command(0, &full(1)).expect("a setting");
    steps(&mut state, 2_000);
    assert_eq!(inside(&state), 3);
    // For a relief all but one go home, and others come.
    state.command(0, &Command::RelieveKnights).expect("a relief");
    steps(&mut state, 100);
    assert_eq!(inside(&state), 1);
    steps(&mut state, 3_000);
    assert_eq!(inside(&state), 3);
    let wrong = Command::Garrisons { steps: [[1, 2]; 4], castle: 3 };
    assert_eq!(state.command(0, &wrong), Err(Refused::Value));
}

#[test]
fn deposits_give_way_to_flags() {
    use wusel_s2::ground::{Ground, Resource, ResourceKind};
    let mission = &MISSIONS[15];
    let castle = mission.castle.map(at);
    let mut state = world(mission.map, &[castle], &[party(40, 0)]);
    let size = state.world.size();
    let mut places = size.around(castle.expect("a castle"), 6).filter(|&p| state.flag_fits(0, p));
    let place = places.next().expect("a place for a flag");
    let right = size.neighbour(place, Dir::E);
    let coal = |amount| Resource { kind: ResourceKind::Coal, amount };
    state.world.land.set_resource(place, coal(20));
    state.world.land.set_resource(right, coal(15));
    state.command(0, &Command::SetFlag { at: place }).expect("a flag");
    assert_eq!((state.world.land.resource(place), state.world.land.resource(right)), (Resource::NOTHING, coal(31)));
}

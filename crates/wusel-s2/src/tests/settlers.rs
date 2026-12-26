// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules and times of the first game at the pace of the original ([`FirstPace::Original`]).

use super::trades::{at_flag, clear_flag, produced, staff, supply};
use super::*;
use crate::buildings::military::Border;
use crate::buildings::warehouse::{Item, Orders};
use crate::data::{Good, Job, SOLDIERS};
use crate::figures::carrier::CarrierState;
use crate::first::Level;
use crate::ground::{Ground, Resource, ResourceKind};
use crate::nature::{FIELD_RIPE, FIELD_STAGES, TreeState};
use crate::object::Kind;
use crate::path::Finder;
use crate::settings::FirstPace;

/// Every node of a world is looked at once in so many frames.
const ROUND: u32 = 4096;

fn party(supplies: u8) -> PlayerSetup {
    PlayerSetup { first: Some(Level { supplies, growth: 0 }), ..PlayerSetup::human(Nation::Romans) }
}

/// Everybody has a castle and what belongs to a start.
fn castles(w: u16, h: u16, places: &[Pt], supplies: u8, pace: FirstPace) -> State {
    let land = Land::S2(S2Ground::flat(Size::new(w, h), Surface::MEADOW));
    let options = Options { first_pace: pace, ..roots() };
    let settings = Settings { options, ..Settings::default() };
    let mut state = State::new(land, &vec![party(supplies); places.len()], settings).unwrap();
    state.start(&places.iter().copied().map(Some).collect::<Vec<_>>()).unwrap();
    state
}

fn town(supplies: u8) -> (State, Pt) {
    let castle = Pt::new(20, 20);
    (castles(40, 40, &[castle], supplies, FirstPace::Original), castle)
}

/// A workshop with somebody in it; the castle helps nobody.
fn workshop(typ: BuildingType) -> (State, ObjId, ObjId) {
    let (mut state, castle) = town(0);
    let id = put(&mut state, 0, typ, right(castle, 5));
    let worker = staff(&mut state, id);
    (state, id, worker)
}

fn castle_of(state: &State, player: usize) -> ObjId {
    state.building_at(state.players[player].hq.unwrap()).unwrap()
}

fn knights(state: &State, player: usize) -> u32 {
    SOLDIERS.iter().map(|&job| state.players[player].stock.people[job]).sum()
}

fn steps(state: &mut State, frames: u32) {
    for _ in 0..frames {
        state.step();
    }
}

// Trees, fields and work

/// One sapling of four becomes a tree in a round, there is nothing between the two.
#[test]
fn saplings_become_trees_by_chance() {
    let (mut state, _) = town(0);
    let places: Vec<Pt> = (0..40).flat_map(|x| [2, 4, 6, 8, 32, 34, 36, 38].map(|y| Pt::new(x, y))).collect();
    for &p in &places {
        state.destroy_at(p);
        state.plant_sapling(p, 0);
    }
    let left = |state: &State| {
        let tree = |p: &&Pt| match &state.get(state.object_at(**p).unwrap()).kind {
            Kind::Tree(t) => {
                assert!(matches!((t.state, t.size), (TreeState::Sapling, 0) | (TreeState::Grown, 3)));
                t.state == TreeState::Sapling
            }
            _ => panic!("no tree"),
        };
        places.iter().filter(tree).count()
    };
    let mut before = places.len();
    for _ in 0..4 {
        steps(&mut state, ROUND);
        let now = left(&state);
        let grown = (before - now) * 100 / before;
        assert!((14..=37).contains(&grown), "{before} {now}");
        before = now;
    }
}

/// Corn is ripe five rounds after it was sown, can be cut again and again and is gone after the last stage.
#[test]
fn a_field_has_many_harvests() {
    let (mut state, castle) = town(0);
    let at = right(castle, 6);
    let field = state.sow_first_field(at);
    let stage = |state: &State| match state.obj(field).map(|o| &o.kind) {
        Some(Kind::Field(f)) => f.stage,
        _ => 0,
    };
    let ripe = run_until(&mut state, 6 * ROUND, |s| stage(s) == FIELD_RIPE);
    assert!((4 * ROUND..=5 * ROUND).contains(&ripe), "{ripe}");
    // (left alone)
    let gone = run_until(&mut state, 8 * ROUND, |s| stage(s) == 0);
    assert_eq!(gone, u32::from(FIELD_STAGES + 1 - FIELD_RIPE) * ROUND);
    assert!(!state.object_at(at).is_some_and(|o| matches!(state.get(o).kind, Kind::Field(_))));
}

/// One farm alone: the first corn comes after a quarter of an hour and more.
#[test]
fn a_farm_begins_slowly() {
    let (mut state, farm, _) = workshop(BuildingType::Farm);
    let first = run_until(&mut state, 9 * ROUND, |s| !at_flag(s, farm).is_empty());
    assert!((4 * ROUND..8 * ROUND).contains(&first), "{first}");
    assert_eq!(at_flag(&state, farm), [Good::Grain]);
}

/// With a forest around him a woodcutter finds a tree soon, with one tree he looks for it for a long time.
#[test]
fn work_is_found_by_luck() {
    let rounds = |trees: usize| {
        let (mut state, id, _) = workshop(BuildingType::Woodcutter);
        let pos = state.pos(id);
        let near: Vec<Pt> = state.world.size().around(pos, 6).filter(|&p| state.object_at(p).is_none()).collect();
        let free = near.into_iter().filter(|&p| state.world.size().distance(pos, p) > 2 && !state.world.on_road(p));
        for p in free.take(trees).collect::<Vec<_>>() {
            state.plant_tree(p, 0, 3);
        }
        for _ in 0..12 {
            steps(&mut state, 1000);
            clear_flag(&mut state, id);
        }
        produced(&state, Good::Wood)
    };
    let (many, few) = (rounds(60), rounds(3));
    assert!(many >= 9 && few <= 3, "{many} {few}");
}

/// A mine with ore all around it.
fn mine() -> (State, ObjId, ObjId) {
    let (mut state, mine, miner) = workshop(BuildingType::CoalMine);
    let pos = state.pos(mine);
    for p in state.world.size().around(pos, 6).collect::<Vec<_>>() {
        state.world.land.set_resource(p, Resource::new(ResourceKind::Coal, 15));
    }
    (state, mine, miner)
}

/// Miners eat in one round of eight.
#[test]
fn miners_eat_seldom() {
    let (mut state, mine, _) = mine();
    let mut eaten = 0;
    let meals = |state: &State| state.usual(mine).goods.iter().map(|&g| u32::from(g)).sum::<u32>();
    supply(&mut state, mine, Good::Bread, 8);
    let mut before = meals(&state);
    for _ in 0..200_000 / 50 {
        steps(&mut state, 50);
        clear_flag(&mut state, mine);
        let now = meals(&state);
        eaten += before - now;
        if now < 4 {
            supply(&mut state, mine, Good::Bread, 4);
        }
        before = meals(&state);
    }
    let coal = produced(&state, Good::Coal) as u32;
    assert!((200..=370).contains(&coal), "{coal} coal");
    assert!((5..=13).contains(&(coal / eaten.max(1))), "{eaten} meals for {coal} coal");
}

/// Without a meal he goes on for a while and then waits.
#[test]
fn a_hungry_miner_waits() {
    let (mut state, mine, _) = mine();
    for _ in 0..60 {
        steps(&mut state, 1000);
        clear_flag(&mut state, mine);
    }
    let before = produced(&state, Good::Coal);
    steps(&mut state, 20_000);
    assert_eq!(produced(&state, Good::Coal), before);
}

/// Pigs multiply: the more there are, the sooner there is another one, and they need little corn.
#[test]
fn pigs_multiply() {
    let (mut state, farm, _) = workshop(BuildingType::PigFarm);
    supply(&mut state, farm, Good::Grain, 8);
    let mut pigs = 0;
    for minute in 0..60 {
        steps(&mut state, 1200);
        pigs += at_flag(&state, farm).len();
        clear_flag(&mut state, farm);
        if minute == 9 {
            assert!(pigs <= 2, "{pigs} pigs in ten minutes");
        }
    }
    let grain: u8 = state.usual(farm).goods.iter().sum();
    assert!(pigs >= 6 && pigs > usize::from(8 - grain), "{pigs} pigs, {grain} corn left");
}

/// Stones behind a house are hewn too.
#[test]
fn stones_behind_houses() {
    let (mut state, id, _) = workshop(BuildingType::Quarry);
    let pos = state.pos(id);
    let at = state.world.size().follow(pos, &[Dir::NW; 3]);
    let house = put(&mut state, 0, BuildingType::Storehouse, at);
    let behind = state.world.next(state.pos(house), Dir::NW);
    let behind = state.world.next(behind, Dir::NW);
    state.destroy_at(behind);
    state.place_granite(behind, 0, 2);
    let stones = |s: &State| produced(s, Good::Stones);
    run_until(&mut state, 60_000, |s| stones(s) > 0);
}

// Settlers and knights

/// Where one rises others may have to go home at once; those do not learn any more, and do not count for the house.
#[test]
fn a_lesson_where_too_many_live() {
    for seed in 0..40 {
        let mut state = castles(60, 40, &[Pt::new(20, 20)], 0, FirstPace::Original);
        state.rng = crate::rng::Rng::new(seed);
        let flag = state.world.next(Pt::new(20, 20), Dir::SE);
        let place = state.world.next(right(flag, 8), Dir::NW);
        let mut war = super::war::War { state, hq: vec![Pt::new(20, 20)], tower: Vec::new() };
        let house = war.build(0, BuildingType::Fortress, place);
        war.station(house, 12, 0);
        let mut state = war.state;
        order(&mut state, Command::Garrisons { steps: [[4, 0]; 4], castle: 3 }).unwrap();
        road(&mut state, flag, Dir::E, 8).unwrap();
        assert_eq!(state.military(house).troops.len(), 12);
        // Three are enough now, but nobody has told the house.
        state.player_mut(0).first.as_mut().unwrap().garrisons = [[1, 0]; 4];
        for _ in 0..100 {
            state.train_knights(0);
            if state.military(house).troops.len() < 12 {
                break;
            }
        }
        assert_eq!(state.military(house).troops.len(), 3, "{seed}");
        steps(&mut state, 1500);
        assert!(state.military(house).troops.iter().all(|&knight| state.exists(knight)), "{seed}");
        assert!(state.check().is_empty(), "{seed}: {:?}", state.check());
    }
}

/// The three knights who stay in the castle are its weakest, and they learn more slowly the better they are.
#[test]
fn the_guards_of_the_castle_learn_slowly() {
    let learned = |count: u32, rank: usize| {
        let (mut state, _) = town(0);
        let castle = castle_of(&state, 0);
        let people: Vec<_> = SOLDIERS.iter().map(|&job| (job, state.warehouse(castle).people(job))).collect();
        for (job, n) in people {
            state.warehouse_mut(castle).change_people(job, -(n as i32));
            state.player_mut(0).change_people(job, -(n as i32));
        }
        state.add_to_stock(castle, &[], &[(SOLDIERS[rank], count)]);
        let mut all = 0;
        for _ in 0..400 {
            let before = state.warehouse(castle).people(SOLDIERS[rank]);
            state.train_knights(0);
            let left = state.warehouse(castle).people(SOLDIERS[rank]);
            all += before - left;
            state.warehouse_mut(castle).change_people(SOLDIERS[rank], (before - left) as i32);
            state.player_mut(0).change_people(SOLDIERS[rank], (before - left) as i32);
        }
        all
    };
    // (those who have learned add up, but the weakest are the guards)
    let (guards, more) = (learned(3, 2), learned(30, 2));
    // 1200 lessons at 250 of 65536, and 10800 more at 1000.
    assert!((0..=14).contains(&guards), "{guards}");
    assert!((110..=230).contains(&more), "{more}");
}

/// Two swords at most wait for their knights, and he comes to a store with weapons.
#[test]
fn owed_knights() {
    let (mut state, _) = town(0);
    let castle = castle_of(&state, 0);
    let before = knights(&state, 0);
    // Take all weapons away.
    for good in [Good::Sword, Good::ShieldRomans] {
        let n = state.warehouse(castle).goods(good) as i32;
        state.warehouse_mut(castle).change_goods(good, -n);
        state.player_mut(0).change_goods(good, -n);
    }
    let settlers = |state: &mut State, count: u32| (0..count).for_each(|_| state.next_settler(0));
    settlers(&mut state, 20);
    assert_eq!((knights(&state, 0), state.players[0].first.unwrap().owed), (before, 2));
    state.add_to_stock(castle, &[(Good::Sword, 10), (Good::ShieldRomans, 10)], &[]);
    settlers(&mut state, 2);
    assert_eq!(knights(&state, 0), before + 2);
}

/// A part of the settlers a world has room for is certain, the rest goes by land.
#[test]
fn more_land_has_room_for_more_settlers() {
    let state = castles(64, 64, &[Pt::new(16, 16), Pt::new(48, 48)], 0, FirstPace::Original);
    let (one, two) = (state.crowd(0), state.crowd(1));
    let all = 64 * 64 / 1024 * 500;
    assert!((all - 2..=all).contains(&(one + two)), "{one} {two}");
    assert!(one.abs_diff(two) < all / 20 && one > all / 8);
}

/// The players can agree on twice or four times as many, or on no limit at all.
#[test]
fn as_many_settlers_as_the_players_agree_on() {
    let mut state = castles(64, 64, &[Pt::new(16, 16), Pt::new(48, 48)], 0, FirstPace::Original);
    let mut both = |limit: u8| {
        state.settings.options.settler_limit = limit;
        [0, 1].map(|p| u64::from(state.crowd(p))).iter().sum::<u64>()
    };
    let [one, two, four, none] = [0, 1, 2, 3].map(&mut both);
    assert!(two.abs_diff(2 * one) <= 4 && four.abs_diff(4 * one) <= 8, "{one} {two} {four}");
    assert_eq!(none, 2 * u64::from(u32::MAX));
}

/// All gold counts for the morale, that in the ground too.
#[test]
fn morale_by_the_worlds_gold() {
    let mut state = castles(64, 64, &[Pt::new(16, 16), Pt::new(48, 48)], 0, FirstPace::Original);
    assert_eq!(state.morale(0), 100);
    let castle = castle_of(&state, 0);
    state.add_to_stock(castle, &[(Good::Coins, 10)], &[]);
    assert_eq!((state.morale(0), state.morale(1)), (25 + 500, 25));
    // Thirty pieces more in the ground.
    for x in 0..3 {
        state.world.land.set_resource(Pt::new(30 + x, 2), Resource::new(ResourceKind::Gold, 10));
    }
    state.world.gold = state.world.gold_in_the_ground();
    assert_eq!(state.morale(0), 25 + 125);
    // Every castle taken makes them braver; the loss of the own one counts once.
    state.castle_falls(0, 1);
    state.castle_falls(0, 1);
    assert_eq!((state.morale(0), state.morale(1)), (25 + 125 + 50, 1));
}

// War

/// How near the enemy is goes by his land.
#[test]
fn the_nearest_foreign_land_is_the_threat() {
    // Land ends eight nodes from the castles.
    for (between, threat) in [(17, Border::Near), (24, Border::Harbor), (33, Border::Mid), (34, Border::Far)] {
        let places = [Pt::new(20, 20), Pt::new(20 + between, 20)];
        let mut state = castles(100, 60, &places, 0, FirstPace::Original);
        steps(&mut state, 100);
        assert_eq!(state.nearest_enemy(castle_of(&state, 0)), threat, "{between}");
    }
}

/// The nearest houses send their knights first, the castle sends nobody, and those more than 32 nodes away do not come.
#[test]
fn who_attacks() {
    let places = [Pt::new(20, 30), Pt::new(64, 30)];
    let state = castles(100, 60, &places, 0, FirstPace::Original);
    let castle = castle_of(&state, 1);
    let mut war = super::war::War { state, hq: places.to_vec(), tower: Vec::new() };
    let near = war.build(0, BuildingType::Watchtower, Pt::new(50, 30));
    let middle = war.build(0, BuildingType::Fortress, Pt::new(40, 40));
    let far = war.build(0, BuildingType::Fortress, Pt::new(30, 30));
    for (house, count) in [(near, 4), (middle, 8), (far, 9)] {
        war.station(house, count, 0);
    }
    let mut state = war.state;
    super::war::show(&mut state, places[1]);
    order(&mut state, Command::Garrisons { steps: [[4, 0]; 4], castle: 3 }).unwrap();
    steps(&mut state, 70);
    let at = state.pos(castle);
    let mut finder = Finder::default();
    assert_eq!(state.nearest_enemy(castle), Border::Near);
    assert_eq!(state.attackers_by_distance(&mut finder, 0, at), [0, 3, 0, 7]);
    order(&mut state, Command::Attack { at, soldiers: 5, strong: false }).unwrap();
    let left = [near, middle, far].map(|house| state.military(house).troops.len());
    assert_eq!(left, [1, 6, 9]);
}

// Roads

/// A road with much to carry gets more carriers, and they leave when there is nothing to do.
#[test]
fn busy_roads_get_more_carriers() {
    let (mut state, castle) = town(0);
    let id = castle_of(&state, 0);
    state.add_to_stock(id, &[(Good::Coal, 60)], &[(Job::Helper, 10)]);
    let flag = state.world.next(castle, Dir::SE);
    let at = state.world.next(right(flag, 6), Dir::NW);
    let store = put(&mut state, 0, BuildingType::Storehouse, at);
    road(&mut state, flag, Dir::E, 6).unwrap();
    let road = state.node(state.object_at(flag).unwrap()).routes.iter().copied().flatten().find(|&r| state.road(r).len() == 6);
    let road = road.unwrap();
    let orders = Orders { collect: true, ..Default::default() };
    order(&mut state, Command::Inventory { at, item: Item::Good(Good::Coal), orders }).unwrap();
    let mut most = 0;
    for _ in 0..4000 {
        run(&mut state, 1);
        most = most.max(state.road(road).staff().count());
    }
    assert!((2..=3).contains(&most), "{most}");
    let coal = |s: &State| s.warehouse(store).goods(Good::Coal);
    run_until(&mut state, 40_000, |s| coal(s) == 60);
    run_until(&mut state, 4000, |s| s.road(road).staff().count() == 1);
    // He stands next to one end of the road.
    let carrier = state.road(road).staff().next().unwrap();
    run_until(&mut state, 1000, |s| s.carrier(carrier).state == CarrierState::WaitForWare);
    let place = state.pos(carrier);
    let size = state.world.size();
    assert!(size.distance(place, flag) == 1 || size.distance(place, right(flag, 6)) == 1, "{place:?}");
}

/// Two roads become one where the flag between them is taken away.
#[test]
fn roads_join() {
    let (mut state, castle) = town(0);
    let id = castle_of(&state, 0);
    state.add_to_stock(id, &[], &[(Job::Helper, 10)]);
    let flag = state.world.next(castle, Dir::SE);
    let (middle, end) = (right(flag, 2), right(flag, 6));
    road(&mut state, flag, Dir::E, 2).unwrap();
    road(&mut state, middle, Dir::E, 4).unwrap();
    run(&mut state, 600);
    let end_flag = state.object_at(end).unwrap();
    order(&mut state, Command::DestroyFlag { at: middle }).unwrap();
    let roads: Vec<ObjId> = state.node(end_flag).routes.iter().copied().flatten().collect();
    assert_eq!(roads.len(), 1);
    assert_eq!((state.road(roads[0]).len(), state.road(roads[0]).staff().count()), (6, 2));
    assert!(state.object_at(middle).is_none_or(|o| !state.is_flag(o)));
    // One of the two has nothing to do and leaves.
    run(&mut state, 3000);
    assert_eq!(state.road(roads[0]).staff().count(), 1);
    // The second game does it as ever.
    let (mut state, hq) = one_player(40, 40);
    let flag = state.world.next(hq, Dir::SE);
    road(&mut state, flag, Dir::E, 3).unwrap();
    road(&mut state, right(flag, 3), Dir::E, 4).unwrap();
    order(&mut state, Command::DestroyFlag { at: right(flag, 3) }).unwrap();
    let last = state.object_at(right(flag, 7)).unwrap();
    assert!(state.node(last).routes.iter().all(Option::is_none));
}

// Building

/// Another house in place of an own one, if it needs no more room.
#[test]
fn a_house_in_place_of_another() {
    let (mut state, castle) = town(20);
    let place = right(castle, 6);
    let (hut, large) = (BuildingType::Woodcutter, BuildingType::Farm);
    let build = |state: &mut State, building| state.command(0, &Command::Build { at: place, building });
    build(&mut state, hut).unwrap();
    assert_eq!(build(&mut state, large), Err(Refused::Place));
    build(&mut state, BuildingType::Forester).unwrap();
    let site = state.object_at(place).unwrap();
    assert!(matches!(&state.get(site).kind, Kind::Site(s) if s.typ == BuildingType::Forester));
    // Not the castle.
    let castles = state.command(0, &Command::Build { at: castle, building: hut });
    assert!(castles.is_err());
    assert!(state.building_at(castle).is_some());
    run(&mut state, 100);
}

/// Without boards only the first woodcutter, sawmill and stonecutter get what the castle has put aside.
#[test]
fn the_castle_helps_a_poor_town() {
    let (mut state, castle) = town(0);
    let id = castle_of(&state, 0);
    // Seven boards and two stones are all it has, and they are put aside.
    let goods = |state: &State| [Good::Boards, Good::Stones].map(|g| state.warehouse(id).goods(g));
    assert_eq!(goods(&state), [7, 2]);
    let flag = state.world.next(castle, Dir::SE);
    let place = |state: &State, by| state.world.next(right(flag, by), Dir::NW);
    let others = [(3, BuildingType::Barracks), (6, BuildingType::Forester)];
    let helpers = [(3, BuildingType::Woodcutter), (6, BuildingType::Quarry)];
    let mut sites = Vec::new();
    for (by, typ) in others {
        let at = place(&state, by);
        order(&mut state, Command::Build { at, building: typ }).unwrap();
        road(&mut state, right(flag, by - 3), Dir::E, 3).unwrap();
        sites.push(at);
    }
    for (by, typ) in helpers {
        let from = Pt::new(flag.x - by, flag.y);
        let at = state.world.next(from, Dir::NW);
        order(&mut state, Command::Build { at, building: typ }).unwrap();
        road(&mut state, from, Dir::E, 3).unwrap();
    }
    assert_eq!([Good::Boards, Good::Stones].map(|g| state.put_aside(id, g)), [7, 2]);
    run(&mut state, 300);
    assert!(state.players[0].emergency);
    let built = |s: &State, typ| !s.players[0].usual[typ].is_empty();
    run_until(&mut state, 20_000, |s| built(s, BuildingType::Woodcutter) && built(s, BuildingType::Quarry));
    // The hut has had nothing of it.
    let hut = state.object_at(sites[0]).unwrap();
    assert!(matches!(&state.get(hut).kind, Kind::Site(s) if s.boards + s.used_boards == 0));
    assert!(state.players[0].emergency);
    // With the sawmill it is over.
    let castle = castle_of(&state, 0);
    state.add_to_stock(castle, &[(Good::Boards, 20), (Good::Stones, 10)], &[]);
    let at = state.world.next(Pt::new(flag.x, flag.y + 4), Dir::NW);
    order(&mut state, Command::Build { at, building: BuildingType::Sawmill }).unwrap();
    let down = [Dir::SE, Dir::SW, Dir::SE, Dir::SW].to_vec();
    order(&mut state, Command::BuildRoad { from: flag, route: down, boats: false }).unwrap();
    run_until(&mut state, 20_000, |s| !s.players[0].emergency);
    run_until(&mut state, 20_000, |s| !s.players[0].military.is_empty());
}

// Older matches

/// Everything as it was with the quick pace, the one of matches that began before.
#[test]
fn the_quick_pace_is_the_old_one() {
    let (mut state, castle) = (castles(40, 40, &[Pt::new(20, 20)], 20, FirstPace::Quick), Pt::new(20, 20));
    let id = castle_of(&state, 0);
    assert_eq!(state.warehouse(id).goods(Good::Boards), 40);
    assert_eq!(state.crowd(0), 500);
    let place = right(castle, 6);
    order(&mut state, Command::Build { at: place, building: BuildingType::Woodcutter }).unwrap();
    let field = state.sow_field(right(castle, 8), crate::nature::Crop::Corn);
    assert!(matches!(&state.get(field).kind, Kind::Field(f) if f.stage == 0));
}

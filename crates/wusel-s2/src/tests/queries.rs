// SPDX-License-Identifier: GPL-3.0-or-later

//! What a computer player hears and asks. The answers are compared with what the rules then
//! really do.

use super::sea::{islands, place, ring};
use super::war::{War, plus, world};
use super::*;
use crate::animals::Species;
use crate::buildings::military::Border;
use crate::buildings::warehouse;
use crate::data::{Good, HIT_POINTS, Job, Quality};
use crate::ground::{Ground, Resource, ResourceKind};
use crate::nature::Granite;
use crate::notes::Note;
use crate::object::Kind;
use crate::path::{Finder, Traveller};
use crate::queries::{Force, Wanted, WorkNear};
use crate::settings::StartWares;
use crate::visibility::Fog;

fn stocked(w: u16, h: u16) -> (State, Pt, ObjId) {
    let (mut state, hq) = one_player(w, h);
    let id = state.warehouse_at(hq).unwrap();
    let (goods, people) = warehouse::start_stock(StartWares::Normal);
    state.add_to_stock(id, goods, people);
    (state, hq, id)
}

fn flag_of(state: &State, house: Pt) -> Pt {
    state.world.next(house, Dir::SE)
}

fn granite(state: &mut State, p: Pt) {
    state.place(p, Kind::Granite(Granite { kind: 0, size: 5 }));
    state.update_quality_around(p);
}

// Notes

#[test]
fn notes_of_roads_and_buildings() {
    let (mut state, hq, _) = stocked(40, 40);
    let (at, home) = (right(hq, 5), flag_of(&state, hq));
    let flag = flag_of(&state, at);
    order(&mut state, Command::Build { building: BuildingType::Woodcutter, at }).unwrap();
    let beside = state.world.next(flag, Dir::NE);
    granite(&mut state, beside);
    state.take_notes();

    let failed = |dir| Note::RoadFailed { player: 0, at: flag, dir };
    order(&mut state, Command::BuildRoad { from: flag, route: vec![], boats: false }).unwrap_err();
    order(&mut state, Command::BuildRoad { from: flag, route: vec![Dir::NE; 2], boats: false }).unwrap_err();
    assert_eq!(state.take_notes(), [failed(None), failed(Some(Dir::NE))]);
    road(&mut state, flag, Dir::W, 5).unwrap();
    assert_eq!(state.world.size().follow(flag, &[Dir::W; 5]), home);
    let notes = state.take_notes();
    assert!(notes.contains(&Note::RoadBuilt { player: 0, at: flag, dir: Dir::W }), "{notes:?}");

    let finished = Note::BuildingFinished { player: 0, at, building: BuildingType::Woodcutter };
    let destroyed = Note::BuildingDestroyed { player: 0, at, building: BuildingType::Woodcutter };
    assert_eq!((finished.player(), Note::Won { players: Players::one(0u8) }.player()), (Some(0), None));
    while state.building_at(at).is_none() {
        assert!(!state.take_notes().contains(&finished));
        run(&mut state, 1);
        assert!(state.now() < 10_000);
    }
    assert!(state.take_notes().contains(&finished));
    order(&mut state, Command::DestroyBuilding { at }).unwrap();
    let notes = state.take_notes();
    assert!(notes.contains(&destroyed) && !notes.contains(&finished));

    // A site that goes with its flag.
    let at = plus(&state, hq, -6, 0);
    order(&mut state, Command::Build { building: BuildingType::Storehouse, at }).unwrap();
    let flag = flag_of(&state, at);
    order(&mut state, Command::DestroyFlag { at: flag }).unwrap();
    let destroyed = Note::BuildingDestroyed { player: 0, at, building: BuildingType::Storehouse };
    assert_eq!(state.take_notes().into_iter().filter(|n| *n == destroyed).count(), 1);
}

#[test]
fn notes_when_an_enemy_comes_nearer() {
    let mut war = world(60, 20, 2);
    let own = plus(&war.state, war.hq[0], 8, 0);
    let own = war.build(0, BuildingType::Barracks, own);
    war.station(own, 1, 0);
    assert_eq!(war.state.military(own).border, Border::Far);
    war.state.take_notes();
    let at = plus(&war.state, war.hq[0], 22, 0);
    let enemy = war.build(1, BuildingType::Barracks, at);
    let changed = |state: &mut State| {
        let notes = state.take_notes().into_iter();
        let changed = notes.filter_map(|n| match n {
            Note::BorderChanged { player, building } => Some((player, building)),
            _ => None,
        });
        changed.collect::<Vec<_>>()
    };
    let mut both = changed(&mut war.state);
    both.sort_unstable();
    assert_eq!(both, [(0, own), (1, enemy)]);
    assert_eq!(war.state.military(own).border, Border::Near);
    war.state.look_for_enemies(own);
    assert_eq!(changed(&mut war.state), [], "nothing new");
    war.state.destroy_at(at);
    assert_eq!(changed(&mut war.state), [(0, own)]);
    assert_eq!(war.state.military(own).border, Border::Far);
}

// Roads

/// Flags on every other node, as the search promises.
fn check_flags(state: &mut State, from: Pt, route: &[Dir]) {
    order(state, Command::BuildRoad { from, route: route.to_vec(), boats: false }).unwrap();
    let size = state.world.size();
    // At the end there may be one odd step more.
    for steps in (2..route.len().saturating_sub(1)).step_by(2) {
        let at = size.follow(from, &route[..steps]);
        assert_eq!(order(state, Command::SetFlag { at }), Ok(()), "{steps} of {}", route.len());
    }
}

#[test]
fn roads_with_room_for_flags() {
    let mut finder = Finder::default();
    for dice in 0..40 {
        let (mut state, hq) = one_player(40, 40);
        state.rng = crate::rng::Rng::new(dice);
        let from = flag_of(&state, hq);
        // Stones all over the place.
        for _ in 0..25 {
            let [x, y] = [(); 2].map(|()| state.rng.rand(17) as i32 - 8);
            let p = plus(&state, hq, x, y);
            if state.calc_quality(p) > Quality::Flag && state.world.size().distance(p, from) > 2 {
                granite(&mut state, p);
            }
        }
        let near = state.world.size().around(from, 8);
        let goals: Vec<Pt> = near.filter(|&p| state.quality(p, 0) != Quality::Nothing).collect();
        let to = goals[state.rng.rand(goals.len() as u32) as usize];
        order(&mut state, Command::SetFlag { at: to }).unwrap();
        let plain = state.route_for_road(&mut finder, from, to, false, 100);
        let Some(route) = state.route_with_flags(&mut finder, from, to, 100) else { continue };
        let plain = plain.expect("a harder search has found something");
        assert!(route.len() >= plain.len() && route.len() >= 2);
        assert_eq!(state.world.size().follow(from, &route), to);
        assert_eq!(state.route_with_flags(&mut finder, from, to, route.len() as u32), Some(route.clone()));
        assert_eq!(state.route_with_flags(&mut finder, from, to, route.len() as u32 - 1), None);
        assert!(state.longest_gap(0, from, &route) <= 2);
        check_flags(&mut state, from, &route);
    }
    let (state, hq) = one_player(40, 40);
    assert_eq!(state.route_with_flags(&mut finder, hq, hq, 100), Some(vec![]));
}

#[test]
fn a_long_way_where_no_flag_fits() {
    let (mut state, hq) = one_player(40, 40);
    let (from, to) = (flag_of(&state, hq), plus(&state, flag_of(&state, hq), 7, 0));
    let route = [Dir::E; 7];
    assert_eq!(state.longest_gap(0, from, &route), 1);
    // Another road crosses the way: no flag can stand next to its own.
    let flag = plus(&state, from, 4, 1);
    order(&mut state, Command::SetFlag { at: flag }).unwrap();
    let gap = state.longest_gap(0, from, &route);
    let free = |i: u16| state.quality(right(from, i), 0) != Quality::Nothing;
    assert!(gap >= 2 && !free(4), "{gap}");
    assert_eq!(state.world.size().follow(from, &route), to);
}

/// The road network of a player: `far - store - hq`, and a flag without a road.
fn network() -> (State, [ObjId; 5]) {
    let (mut state, hq) = one_player(60, 30);
    let store = put(&mut state, 0, BuildingType::Storehouse, right(hq, 4));
    let flag = flag_of(&state, hq);
    road(&mut state, flag, Dir::E, 4).unwrap();
    let end = right(flag, 4);
    order(&mut state, Command::SetFlag { at: right(end, 2) }).unwrap();
    road(&mut state, end, Dir::E, 2).unwrap();
    let lonely = plus(&state, end, 1, 4);
    order(&mut state, Command::SetFlag { at: lonely }).unwrap();
    let flags = [flag, end, right(end, 2), lonely].map(|p| state.flag_at(p).unwrap());
    (state, [store, flags[0], flags[1], flags[2], flags[3]])
}

#[test]
fn the_nearest_warehouse_and_the_length_of_ways() {
    let (mut state, [store, home, middle, far, lonely]) = network();
    let hq = state.warehouse_at(state.players[0].hq.unwrap()).unwrap();
    let mut finder = Finder::default();
    let way = |finder: &mut Finder, a, b| state.way_length(finder, a, b, Traveller::Person);
    assert_eq!(way(&mut finder, home, far), Some(6));
    assert_eq!(way(&mut finder, far, home), Some(6));
    assert_eq!(way(&mut finder, home, home), Some(0));
    assert_eq!(way(&mut finder, home, lonely), None);
    let nearest = |finder: &mut Finder, place, fits: fn(&State, ObjId) -> bool| {
        state.nearest_warehouse(&mut finder.road, 0, place, fits, true, false, None)
    };
    let any: fn(&State, ObjId) -> bool = |_, _| true;
    // The step from the flag to the door counts.
    assert_eq!(nearest(&mut finder, far, any), Some((store, 3)));
    assert_eq!(nearest(&mut finder, middle, any), Some((store, 1)));
    assert_eq!(nearest(&mut finder, home, any), Some((hq, 1)));
    assert_eq!(nearest(&mut finder, store, any), Some((store, 0)));
    assert_eq!(nearest(&mut finder, lonely, any), None);
    let main: fn(&State, ObjId) -> bool = |s, w| s.building(w).typ == BuildingType::Headquarters;
    assert_eq!(nearest(&mut finder, far, main), Some((hq, 7)));
    let answers = [far, middle, home, lonely].map(|place| nearest(&mut finder, place, any));
    let own = [far, middle, home, lonely].map(|place| state.find_warehouse(0, place, any, true, false, None));
    assert_eq!(answers, own, "the same as the rules");
}

#[test]
fn flags_a_road_can_lead_to() {
    let (mut state, [store, home, middle, far, lonely]) = network();
    let mut finder = Finder::default();
    let at = state.pos(lonely);
    let size = state.world.size();
    let mut near = state.flags_near(0, at, 14);
    assert_eq!(near.len(), 3);
    assert!(near.is_sorted_by_key(|&f| size.distance(at, state.pos(f))));
    near.sort_unstable();
    let mut all = [home, middle, far];
    all.sort_unstable();
    assert_eq!(near, all);
    assert_eq!(state.flags_near(1, at, 14), []);

    let junctions = state.junctions(&mut finder, lonely, 14, 100);
    assert_eq!(junctions.len(), 3);
    let to = |flag| junctions.iter().find(|j| j.flag == flag).unwrap();
    assert_eq!(to(middle).to_warehouse, Some((store, 1)));
    assert_eq!(to(far).to_warehouse, Some((store, 3)));
    for junction in &junctions {
        assert_eq!(size.follow(at, &junction.route), state.pos(junction.flag));
        assert!(junction.gap <= 2);
    }
    // Every one of them can be built; afterwards all are connected.
    for junction in &junctions {
        let mut copy = state.clone();
        let route = junction.route.clone();
        order(&mut copy, Command::BuildRoad { from: at, route, boats: false }).unwrap();
        assert_eq!(copy.junctions(&mut finder, lonely, 14, 100), []);
    }
    // Rocks all around.
    for p in size.neighbours(at) {
        if state.object_at(p).is_none() {
            granite(&mut state, p);
        }
    }
    assert_eq!(state.junctions(&mut finder, lonely, 14, 100), []);
}

#[test]
fn nodes_new_roads_can_reach() {
    let (mut state, hq) = one_player(40, 40);
    let inside = right(hq, 5);
    let size = state.world.size();
    for p in size.neighbours(inside) {
        granite(&mut state, p);
    }
    let nodes = state.nodes_for_roads(0);
    let mut finder = Finder::default();
    let from = flag_of(&state, hq);
    assert!(nodes[size.index(from)] && !nodes[size.index(inside)] && !nodes[size.index(hq)]);
    for (i, reached) in nodes.into_iter().enumerate() {
        let p = size.point(i);
        if p != from {
            let way = state.road_node(p, false) && state.route_for_road(&mut finder, from, p, false, 1000).is_some();
            assert_eq!(reached, way, "{p:?}");
        }
    }
}

// Places and goods

#[test]
fn places_for_buildings() {
    let (mut state, hq) = one_player(40, 40);
    let places = state.places_for(0, BuildingType::Farm, hq, 6);
    let size = state.world.size();
    assert!(!places.is_empty() && places.is_sorted_by_key(|&p| size.distance(hq, p)));
    for p in size.around(hq, 6) {
        assert_eq!(places.contains(&p), state.may_build(0, BuildingType::Farm, p).is_ok());
    }
    let at = places[0];
    assert!(!state.has_near(0, BuildingType::Farm, hq, 40));
    order(&mut state, Command::Build { building: BuildingType::Farm, at }).unwrap();
    let distance = size.distance(hq, at);
    assert!(state.has_near(0, BuildingType::Farm, hq, distance), "sites count");
    assert!(!state.has_near(0, BuildingType::Farm, hq, distance - 1));
    let at = *state.places_for(0, BuildingType::Barracks, hq, 9).last().unwrap();
    put(&mut state, 0, BuildingType::Barracks, at);
    assert!(state.has_near(0, BuildingType::Barracks, at, 0));
    assert!(state.has_near(0, BuildingType::Headquarters, at, 12));

    let free = state.free_land_near(BuildingType::Barracks, right(hq, 9));
    let all = size.around(hq, 8).count() as u32;
    assert!(free > 0 && free < all);
    assert_eq!(state.free_land_near(BuildingType::Barracks, hq), 0);
    assert_eq!(state.free_land_near(BuildingType::Farm, right(hq, 9)), 0);
}

#[test]
fn work_near_a_place() {
    let (mut state, hq) = one_player(40, 40);
    let at = right(hq, 5);
    let near = |state: &State, typ| state.work_near(typ, 0, at);
    use BuildingType as B;
    for typ in [B::Woodcutter, B::Quarry, B::Fishery, B::Hunter, B::CoalMine, B::Bakery] {
        assert_eq!(near(&state, typ), WorkNear::default(), "{typ:?}");
    }
    assert!(near(&state, B::Forester).room > 50 && near(&state, B::Farm).room > 5);
    assert_eq!((near(&state, B::Forester).ready, near(&state, B::Farm).ready), (0, 0));
    for (i, dir) in [Dir::E, Dir::NE, Dir::SW].into_iter().enumerate() {
        let p = state.world.size().follow(at, &[dir, dir]);
        state.plant_tree(p, 0, 3 - (i as u8 % 2));
    }
    assert_eq!(near(&state, B::Woodcutter), WorkNear { ready: 2, room: 0 }, "small trees have to grow");
    granite(&mut state, right(at, 3));
    assert_eq!(near(&state, B::Quarry).ready, 1);
    state.spawn_animal(right(at, 4), Species::Deer);
    state.spawn_animal(right(at, 4), Species::Duck);
    assert_eq!(near(&state, B::Hunter).ready, 1);
    state.world.land.set_resource(right(at, 1), Resource::new(ResourceKind::Coal, 6));
    assert_eq!((near(&state, B::CoalMine).ready, near(&state, B::IronMine).ready), (6, 0));
}

#[test]
fn goods_in_stock_and_wanted() {
    let (mut state, hq, _) = stocked(40, 40);
    let boards = state.goods_in_warehouses(0, Good::Boards);
    assert_eq!(boards, state.players[0].stock.goods[Good::Boards]);
    assert!(state.people_in_warehouses(0, Job::Helper) > 0);
    let info = BuildingType::Sawmill.info();
    let at = plus(&state, hq, 6, 0);
    order(&mut state, Command::Build { building: BuildingType::Sawmill, at }).unwrap();
    let site = state.site_at(at).unwrap();
    let missing = |good| Wanted { missing: u32::from(good), coming: 0 };
    assert_eq!(state.goods_wanted(0, Good::Boards), missing(info.boards));
    assert_eq!(state.goods_wanted_by(site, Good::Stones), missing(info.stones));
    assert_eq!(state.goods_wanted_by(site, Good::Wood), Wanted::default());
    let flag = flag_of(&state, at);
    road(&mut state, flag, Dir::W, 6).unwrap();
    let ordered = |s: &State| s.goods_wanted(0, Good::Boards) == Wanted { missing: 0, coming: info.boards.into() };
    run_until(&mut state, 5000, ordered);
    assert_eq!(state.goods_in_warehouses(0, Good::Boards), boards - u32::from(info.boards));
    run_until(&mut state, 10_000, |s| s.building_at(at).is_some());
    assert_eq!(state.goods_wanted(0, Good::Boards), Wanted::default());
    let sawmill = state.building_at(at).unwrap();
    let wood = |s: &State| s.goods_wanted(0, Good::Wood);
    // The first piece is ordered as soon as the worker sets out.
    assert_eq!(wood(&state).coming + wood(&state).missing, u32::from(info.space));
    run_until(&mut state, 5000, |s| wood(s).coming > 0);
    assert_eq!(wood(&state).coming + wood(&state).missing, u32::from(info.space));
    order(&mut state, Command::Production { at, on: false }).unwrap();
    assert_eq!(state.goods_wanted_by(sawmill, Good::Wood).missing, 0);
}

#[test]
fn coins_wanted() {
    let mut war = world(40, 20, 1);
    let at = plus(&war.state, war.hq[0], 5, 0);
    let tower = war.build(0, BuildingType::Watchtower, at);
    let coins = |war: &War| war.state.goods_wanted(0, Good::Coins);
    assert_eq!(coins(&war), Wanted::default(), "nobody lives there yet");
    war.station(tower, 2, 0);
    let max = war.state.max_coins(tower);
    assert_eq!(coins(&war), Wanted { missing: max, coming: 0 });
    war.state.military_mut(tower).coins = 1;
    war.state.player_mut(0).change_goods(Good::Coins, 1);
    assert_eq!(coins(&war).missing, max - 1);
    war.state.command(0, &Command::CoinsAllowed { at, on: false }).unwrap();
    assert_eq!(coins(&war), Wanted::default());
}

// War

fn force(ranks: &[usize]) -> Force {
    let strength = ranks.iter().map(|&rank| u32::from(HIT_POINTS[rank])).sum();
    Force { soldiers: ranks.len() as u32, strength }
}

#[test]
fn whom_to_attack_and_how_strong_he_is() {
    let mut war = world(40, 24, 2);
    let mut towers = Vec::new();
    for player in 0..2 {
        let at = plus(&war.state, war.hq[player], 0, 5);
        towers.push(war.build(player as u8, BuildingType::Watchtower, at));
    }
    war.station(towers[0], 2, 4);
    war.station(towers[0], 3, 0);
    let mut finder = Finder::default();
    // The other tower is empty, so only the headquarters is there to be attacked.
    let targets = war.state.attack_targets(&mut finder, 0);
    let hq = war.state.building_at(war.hq[1]).unwrap();
    assert!(targets.iter().all(|t| t.building != towers[1]));
    assert!(targets.iter().any(|t| t.building == hq && t.inside == Force::default()));
    assert!(!war.state.defenders_available(hq) && !war.state.is_under_attack(hq));

    war.station(towers[1], 1, 2);
    let targets = war.state.attack_targets(&mut finder, 0);
    let target = *targets.iter().find(|t| t.building == towers[1]).expect("the tower");
    let at = war.state.pos(towers[1]);
    assert_eq!((target.at, target.owner, target.typ), (at, 1, BuildingType::Watchtower));
    assert_eq!((target.by_land, target.by_sea), (force(&[4, 4, 0, 0]), Force::default()), "one stays");
    assert_eq!(target.by_land.soldiers, war.state.attackers_for(&mut finder, 0, at));
    assert_eq!(target.inside, force(&[2]));
    // As many go as were promised.
    war.attack(0, towers[1], target.by_land.soldiers + 5, true).unwrap();
    assert_eq!(war.troops(towers[0]), 1);
    assert!(war.state.is_under_attack(towers[1]));
    assert_eq!(war.state.attack_targets(&mut finder, 0), []);

    // Nobody attacks what he does not see.
    let targets = |state: &State| state.attack_targets(&mut Finder::default(), 1).len();
    war.station(towers[1], 4, 1);
    assert!(targets(&war.state) > 0);
    war.state.world.fog[1].fill(Fog::Unseen);
    assert_eq!(targets(&war.state), 0);
}

#[test]
fn soldiers_in_a_warehouse() {
    let (mut state, _, hq) = stocked(40, 40);
    let before = state.soldiers_in(hq);
    state.add_to_stock(hq, &[], &[(Job::General, 2)]);
    let more = state.soldiers_in(hq);
    assert_eq!(more.soldiers, before.soldiers + 2);
    assert_eq!(more.strength, before.strength + 2 * u32::from(HIT_POINTS[4]));
    assert!(state.defenders_available(hq));
}

// Harbours

#[test]
fn places_for_harbors() {
    let mut state = islands(2);
    let own = place(&state, 1);
    assert_eq!(state.harbor_places_near(own, 0), [0]);
    assert!(state.has_sea_routes(0) && !state.has_sea_routes(99));
    // The other player's island is not for him.
    assert_eq!(state.free_harbor_places(0), [0, 1, 2, 3]);
    assert_eq!(state.free_harbor_places(1), [4, 5, 6, 7]);
    let harbor = put(&mut state, 0, BuildingType::HarborBuilding, own);
    assert_eq!(state.free_harbor_places(0), [1, 2, 3]);
    let colonies = state.colonies_from(harbor);
    assert_eq!(colonies.len(), 3);
    assert!(colonies.is_sorted_by_key(|&to| state.shortest_voyage(0, to)));
    let hq = state.building_at(state.players[0].hq.unwrap()).unwrap();
    assert!(state.colonies_from(hq).is_empty());

    // The places on the lake are at another sea.
    let mut state = ring(62, 64, 2);
    let outside = place(&state, 3);
    let harbor = put(&mut state, 1, BuildingType::HarborBuilding, outside);
    let colonies = state.colonies_from(harbor);
    assert!(!colonies.is_empty());
    for place in colonies {
        assert!(state.harbor_place_is_free(place, 1) && state.shortest_voyage(2, place).is_some());
        assert!(![1, 3, 4, 6].contains(&place), "{place}");
    }
}

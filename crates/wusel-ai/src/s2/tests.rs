// SPDX-License-Identifier: GPL-3.0-or-later

use super::roads::{Distances, RoadFinder};
use super::worth::{Worth, worth};
use super::{Known, Stands, View};
use wusel_s2::State;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, Job, Nation, Quality};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::{Ground, Land, Resource, ResourceKind, S2Ground, Surface};
use wusel_s2::settings::{Exploration, PlayerSetup, Settings};

const HQS: [Pt; 2] = [Pt { x: 16, y: 16 }, Pt { x: 48, y: 16 }];

fn world(change: impl Fn(&mut S2Ground)) -> State {
    let mut ground = S2Ground::flat(Size { w: 64, h: 32 }, Surface::MEADOW);
    change(&mut ground);
    let players = [PlayerSetup::human(Nation::Romans), PlayerSetup::human(Nation::Vikings)];
    let settings = Settings { exploration: Exploration::FogOfWar, ..Settings::default() };
    let mut state = State::new(Land::S2(ground), &players, settings).unwrap();
    state.start(&HQS.map(Some)).unwrap();
    state
}

#[test]
fn answers_about_the_own_things() {
    let state = world(|_| ());
    let known = Known::default();
    let view = View::new(&state, 0, false, &known);
    assert_eq!(view.in_stock(Good::Boards), view.goods(Good::Boards));
    assert!(view.in_stock(Good::Boards) > 0 && view.people(Job::Helper) > 0);
    assert_eq!(view.soldiers(), view.soldiers_in_stock() + 1, "one stays to defend the headquarters");
    assert_eq!(view.finished(BuildingType::Headquarters), 1);
    assert!(view.own_near(BuildingType::Headquarters, Pt::new(18, 16), 2));
    assert!(!view.own_near(BuildingType::Headquarters, Pt::new(19, 16), 2));
    assert!(view.land() > 100 && view.is_own(HQS[0]) && !view.is_own(HQS[1]));
    assert_eq!(view.behind_flag(Pt::new(16, 17)), Some(BuildingType::Headquarters));
}

/// Without the cheat a computer player knows what a person would know, with it everything.
#[test]
fn hidden_things_are_hidden() {
    let ore = Pt::new(20, 12);
    let state = world(|g| g.set_resource(ore, Resource::new(ResourceKind::Gold, 9)));
    let known = Known::default();
    let (fair, cheat) = (View::new(&state, 0, false, &known), View::new(&state, 0, true, &known));
    assert!(cheat.is_enemy_near(HQS[0], 40) && !fair.is_enemy_near(HQS[0], 40));
    assert_eq!((cheat.owner(HQS[1]), fair.owner(HQS[1])), (2, 0));
    assert_eq!(cheat.stands(HQS[1]), Stands::Other);
    assert!(cheat.strength_near(HQS[0], 40).theirs > 0 && fair.strength_near(HQS[0], 40).theirs == 0);
    assert!(fair.strength_near(HQS[0], 40).ours > 0);
    assert_eq!((worth(cheat, Worth::Gold, ore), worth(fair, Worth::Gold, ore)), (2, 0));
}

#[test]
fn signs_are_remembered() {
    let ore = Pt::new(20, 12);
    let mut state = world(|g| g.set_resource(ore, Resource::new(ResourceKind::Gold, 9)));
    state.put_sign(ore, Resource::new(ResourceKind::Gold, 9));
    let mut known = Known::default();
    known.look(&state, 0, usize::MAX);
    assert_eq!(worth(View::new(&state, 0, false, &known), Worth::Gold, ore), 2);
    let (ores, dry) = known.to_numbers();
    assert_eq!(Known::from_numbers(state.world.size(), &ores, &dry).to_numbers(), known.to_numbers());
    assert_eq!(Known::from_numbers(Size { w: 8, h: 8 }, &ores, &dry), Known::default());
    known.mined_out(state.world.size(), Pt::new(20, 13), ResourceKind::Gold);
    assert_eq!(worth(View::new(&state, 0, false, &known), Worth::Gold, ore), 0);
}

#[test]
fn worth_of_nodes() {
    let (tree, stone, sea) = (Pt::new(20, 12), Pt::new(20, 20), Pt::new(12, 12));
    let mut state = world(|g| {
        g.set_around(sea, Surface::WATER);
        g.set_resource(sea, Resource::new(ResourceKind::Fish, 4));
    });
    state.plant_tree(tree, 0, 3);
    let known = Known::default();
    let view = View::new(&state, 0, false, &known);
    assert_eq!((worth(view, Worth::Wood, tree), worth(view, Worth::Fields, tree)), (8, 0));
    assert_eq!((worth(view, Worth::Stones, stone), worth(view, Worth::Fields, stone)), (0, 3));
    assert_eq!((worth(view, Worth::Fish, sea), worth(view, Worth::Fields, sea)), (5, 0));
    assert_eq!((worth(view, Worth::Frontier, tree), worth(view, Worth::Frontier, Pt::new(30, 30))), (0, 5));
    let mut known = Known::default();
    known.fished_out(state.world.size(), Pt::new(14, 12));
    assert_eq!(worth(View::new(&state, 0, false, &known), Worth::Fish, sea), 0);
}

fn site(state: &mut State, at: Pt) -> Pt {
    state.command(0, &Command::Build { building: BuildingType::Woodcutter, at }).unwrap();
    state.world.next(at, Dir::SE)
}

/// The roads it plans can be built, have room for flags, and lead home the short way.
#[test]
fn plans_roads() {
    let mut state = world(|_| ());
    let home = state.world.next(HQS[0], Dir::SE);
    let known = Known::default();
    let mut finder = RoadFinder::default();
    for (i, at) in [Pt::new(21, 13), Pt::new(12, 20), Pt::new(22, 18)].into_iter().enumerate() {
        let flag = site(&mut state, at);
        let view = View::new(&state, 0, false, &known);
        let roads = Distances::from(view, state.flag_at(home).unwrap());
        assert_eq!(roads.to(state.flag_at(flag).unwrap()), None);
        let onwards = |p| roads.to(state.flag_at(p)?);
        let plan = finder.best(view, flag, 14, onwards, |new, old| 2 * new + old).unwrap();
        assert_eq!((plan.from, view.size().follow(plan.from, &plan.route)), (flag, plan.to));
        let mut p = flag;
        for (i, &dir) in plan.route[..plan.route.len() - 1].iter().enumerate() {
            p = view.size().neighbour(p, dir);
            assert!(i % 2 == 0 || view.quality(p) != Quality::Nothing, "no room for a flag at {p:?}");
        }
        state.command(0, &Command::BuildRoad { from: flag, route: plan.route.clone(), boats: false }).unwrap();
        let view = View::new(&state, 0, false, &known);
        let roads = Distances::from(view, state.flag_at(home).unwrap());
        assert!(roads.to(state.flag_at(flag).unwrap()).unwrap() >= plan.route.len() as u32);
        assert_eq!(roads.looked_at, i + 2);
    }
}

#[test]
fn a_road_can_take_the_place_of_another() {
    let mut state = world(|_| ());
    let home = state.world.next(HQS[0], Dir::SE);
    let from = state.world.size().follow(home, &[Dir::E; 6]);
    state.command(0, &Command::BuildRoad { from: home, route: vec![Dir::E; 6], boats: false }).unwrap();
    let old: Vec<Pt> = (1..6).map(|n| state.world.size().follow(home, &[Dir::E; 6][..n])).collect();
    let known = Known::default();
    let view = View::new(&state, 0, false, &known);
    let mut finder = RoadFinder::default();
    let mut lengths = Vec::new();
    for replaced in [&[][..], &old] {
        finder.spread(view, from, 20, replaced, |flag, length| {
            lengths.push(length);
            flag == home
        });
    }
    assert_eq!(lengths, [7, 6], "around it, or in its place");
}

//! Small mistakes of the original that can be put right (`Tweaks::small_repairs`,
//! `Tweaks::sites_first`), each with the original's behaviour beside it; they skip silently when
//! the game data is not installed.

use std::sync::{Arc, OnceLock};
use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Id, Kind, PileRole, Site};
use wusel_game::game::{Command, Game, Tweaks};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::bt as house;
use wusel_game::nature::{RES_WOOD, Search, is_tree, stone_size};
use wusel_game::notices::Notice;
use wusel_game::vehicle::{Order, vt};
use wusel_game::world::flag;

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap()))
        .clone()
}

/// A match with the repairs or without them.
fn game(map: &str, repairs: bool) -> Option<Game> {
    let map = MapFile::open(&install::find()?.join(map)).ok()?;
    let mut g = Game::from_map(&map, rules()).unwrap();
    g.tweaks = Tweaks { small_repairs: repairs, sites_first: repairs, ..Tweaks::default() };
    Some(g)
}

const ARENA: &str = "Map/Multiplayer/Arena.map";

fn bt(name: &str) -> u16 {
    rules().names().g(&format!("BUILDING_{name}")) as u16
}

fn gd(name: &str) -> u8 {
    rules().names().g(&format!("GOOD_{name}")) as u8
}

fn around(p: Pos, r: usize) -> impl Iterator<Item = Pos> {
    Spiral::get().up_to(r).iter().map(move |e| p.offset(e.dx as i32, e.dy as i32))
}

fn run_until(g: &mut Game, max: u32, mut cond: impl FnMut(&Game) -> bool) -> Option<u32> {
    (0..max).find(|_| {
        g.step(&[]);
        cond(g)
    })
}

/// A new site of player 1 where `fits` says so.
fn site_where(g: &mut Game, name: &str, fits: impl Fn(&Game, Pos, u32) -> bool) -> (Id, Pos) {
    let (t, start) = (bt(name), g.players[0].start);
    let at = around(start, 40)
        .find(|&p| g.check_build(1, t, p).is_some_and(|c| fits(g, p, c.cost)))
        .unwrap_or_else(|| panic!("no place for {name}"));
    g.step(&[(1, Command::Build { player: 1, btype: t, at })]);
    (g.world.map_obj[g.world.idx(at)], at)
}

fn site(g: &Game, id: Id) -> Option<&Site> {
    g.entities.building(id).unwrap().site.as_ref()
}

fn units(s: &Site) -> [u32; 2] {
    [s.consumed, s.cost].map(|l| l.iter().map(|&n| u32::from(n)).sum())
}

fn carriers(g: &mut Game, n: usize) {
    let start = g.players[0].start;
    for _ in 0..n {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 1, p);
    }
}

/// Every pile of `good` is gone.
fn without(g: &mut Game, good: u8) {
    for id in g.entities.ids() {
        if g.entities.pile(id).is_some_and(|p| p.good == good && p.role != PileRole::Site) {
            g.remove_pile(id);
        }
    }
}

/// `n` units of a good on free land of player 1.
fn give(g: &mut Game, good: u8, n: u8) {
    let start = g.players[0].start;
    let free = |g: &Game, p: Pos| {
        let i = g.world.idx(p);
        g.world.free(p) && g.world.pile[i] == 0 && g.world.flags[i] & 0x7F == 0 && g.world.owner[i] == 1 && g.eco_of(p) != 0
    };
    let p = around(start, 40).find(|&p| g.world.inside(p) && free(g, p)).unwrap();
    g.create_pile(p, good, n, PileRole::Storage, 0);
}

/// Stopped when all of the material was taken but not all of it built in.
#[test]
fn a_site_that_was_stopped_at_the_very_end_is_finished() {
    let finished = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (id, _) = site_where(&mut g, "SAWMILL", |_, _, _| true);
        run_until(&mut g, 20_000, |g| site(g, id).is_none_or(|s| units(s)[0] == units(s)[1])).expect("all material taken");
        let s = site(&g, id).expect("not finished yet");
        assert!(s.work_done < s.work_total);
        g.step(&[(1, Command::SetWorking { id, on: false })]);
        g.step(&[(1, Command::SetWorking { id, on: true })]);
        Some(run_until(&mut g, 4000, |g| site(g, id).is_none()).is_some())
    };
    let Some(original) = finished(false) else { return };
    assert_eq!((original, finished(true)), (false, Some(true)));
}

/// A computer player stops a site: what the carriers have in their hands still gets there (the
/// original lets it fall).
#[test]
fn what_is_on_its_way_to_a_stopped_site_of_a_computer_player_gets_there() {
    let brought = |sturdy| {
        let mut g = game(ARENA, false)?;
        g.tweaks.sturdy_computers = sturdy;
        let (id, _) = site_where(&mut g, "SAWMILL", |_, _, _| true);
        let goods = |g: &Game| {
            let s = site(g, id).expect("not finished yet");
            units(s)[0] + s.piles.iter().filter_map(|&p| g.entities.pile(p)).map(|p| u32::from(p.amount)).sum::<u32>()
        };
        let in_hand = |g: &Game| {
            let piles = site(g, id).expect("not finished yet").piles;
            let on_the_way = |a: &Activity| matches!(a, Activity::Job(run) if run.return_to.is_some() && run.dest != 0 && piles.contains(&run.dest));
            g.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Settler(s) if s.carrying != 0 && on_the_way(&s.activity))).count() as u32
        };
        run_until(&mut g, 9000, |g| in_hand(g) > 1).expect("two carriers on their way");
        let expected = goods(&g) + in_hand(&g);
        g.set_ai(1, 1);
        g.step(&[(1, Command::SetWorking { id, on: false })]);
        for _ in 0..900 {
            g.step(&[]);
        }
        Some((goods(&g), expected))
    };
    let Some((there, expected)) = brought(true) else { return };
    assert_eq!(there, expected);
    let (there, expected) = brought(false).unwrap();
    assert!(there < expected, "{there} of {expected}");
}

/// The material a builder was called for is gone before he is there.
#[test]
fn builders_turn_back_when_nothing_is_left_to_do() {
    let hammers = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (id, _) = site_where(&mut g, "SAWMILL", |_, _, _| true);
        run_until(&mut g, 20_000, |g| site(g, id).is_some_and(|s| !s.builders.is_empty())).expect("a builder");
        let builder = site(&g, id).unwrap().builders[0].1;
        assert_eq!(units(site(&g, id).unwrap())[0], 0);
        for good in ["BOARD", "STONE"] {
            without(&mut g, gd(good));
        }
        // (nobody brings anything any more, and nobody asks)
        for p in site(&g, id).unwrap().piles.into_iter().filter(|&p| p != 0) {
            let p = g.entities.pile_mut(p).unwrap();
            (p.amount, p.leaving, p.coming) = (0, 0, 0);
        }
        // does he strike before he is free again?
        let mut strikes = false;
        run_until(&mut g, 2000, |g| {
            let Some(s) = g.entities.settler(builder) else { return true };
            let Activity::Build { until, .. } = s.activity else { return true };
            strikes |= until != 0;
            false
        })
        .expect("he is free again");
        Some(strikes)
    };
    let Some(original) = hammers(false) else { return };
    assert_eq!((original, hammers(true)), (true, Some(false)));
}

/// A geologist was at work where a site has come in the meantime, and puts up his sign there.
#[test]
fn signs_do_not_keep_anybody_from_building() {
    let begins = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (id, at) = site_where(&mut g, "SAWMILL", |_, _, cost| cost == 1);
        around(at, 3).for_each(|c| g.place_sign(c));
        assert!(site(&g, id).unwrap().stage < 5);
        Some(run_until(&mut g, 200, |g| site(g, id).unwrap().stage == 5).is_some())
    };
    let Some(original) = begins(false) else { return };
    assert_eq!((original, begins(true)), (false, Some(true)));
}

/// Somebody else has something to do on a cell when the last digger looks for work.
#[test]
fn the_ground_is_flat_after_the_levelling() {
    let left = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (id, _) = site_where(&mut g, "SAWMILL", |_, _, cost| cost > 8);
        let dig = site(&g, id).unwrap().dig.clone();
        let (cell, target) = *dig.iter().find(|&&(c, t)| g.world.height[g.world.idx(c)] != t).unwrap();
        let i = g.world.idx(cell);
        g.world.flags[i] |= flag::WORK;
        run_until(&mut g, 20_000, |g| site(g, id).is_none_or(|s| s.stage >= 4)).expect("levelled");
        let wrong = dig.iter().filter(|&&(c, t)| g.world.height[g.world.idx(c)] != t).count();
        assert!(dig.iter().all(|&(c, _)| g.world.flags[g.world.idx(c)] & flag::DIG == 0));
        Some((wrong, g.world.height[i] == target))
    };
    let Some(original) = left(false) else { return };
    assert_eq!(original, (1, false));
    assert_eq!(left(true), Some((0, true)));
}

/// No mistake of the original: once the ground is flat, whoever stands about there leaves, and
/// those on their way go round it. So a crowd cannot hold a site up.
#[test]
fn a_crowd_leaves_a_site() {
    for repairs in [false, true] {
        let Some(mut g) = game(ARENA, repairs) else { return };
        let (id, at) = site_where(&mut g, "WATERWORKHUT", |_, _, cost| cost == 1);
        let info = g.building_info(g.players[0].tribe, bt("WATERWORKHUT")).unwrap();
        let block: Vec<Pos> = info.block.cells(info.hotspot).map(|(x, y)| at.offset(x, y)).collect();
        let inside = |g: &Game| block.iter().filter(|&&c| ![0, id].contains(&g.world.map_obj[g.world.idx(c)])).count();
        for &c in &block {
            if g.world.map_obj[g.world.idx(c)] == 0 {
                g.spawn_settler(1, 1, c);
            }
        }
        assert!(inside(&g) > 15, "{}", inside(&g));
        // (in the original 7 of them were gone after 63 ticks)
        let after = run_until(&mut g, 200, |g| site(g, id).is_some_and(|s| s.stage == 5));
        assert!(after.is_some(), "{} are still there", inside(&g));
        assert_eq!(inside(&g), 0);
    }
}

/// Ground that is off by one step at a single cell needs no digger, and nothing remembers one:
/// it can be built on again (with and without the option).
#[test]
fn a_single_step_leaves_no_marks() {
    let Some(mut g) = game(ARENA, false) else { return };
    let (t, start) = (bt("SAWMILL"), g.players[0].start);
    // the ground as it is, or with one cell a step higher
    let found = around(start, 40).find_map(|at| {
        g.check_build(1, t, at).filter(|c| c.cost == 1 && c.dig.is_empty())?;
        around(at, 4).find_map(|c| {
            let i = g.world.idx(c);
            g.world.height[i] += 1;
            if let Some(b) = g.check_build(1, t, at).filter(|b| b.cost == 1 && b.dig.len() == 1) {
                return Some((at, b.dig[0].0));
            }
            g.world.height[i] -= 1;
            None
        })
    });
    let (at, cell) = found.expect("nearly flat ground");
    g.step(&[(1, Command::Build { player: 1, btype: t, at })]);
    let id = g.world.map_obj[g.world.idx(at)];
    assert!(site(&g, id).unwrap().dig.is_empty());
    g.step(&[(1, Command::Demolish { id })]);
    let i = g.world.idx(cell);
    assert_eq!(g.world.flags[i] & flag::DIG, 0);
    assert!(g.check_build(1, t, at).is_some());
    // those an older release left behind go when its match is loaded, those of a site stay
    let (other, _) = site_where(&mut g, "SAWMILL", |_, p, cost| cost > 1 && p.dist(at) > 15);
    let marks: Vec<usize> = site(&g, other).unwrap().dig.iter().map(|d| g.world.idx(d.0)).collect();
    g.world.flags[i] |= flag::DIG;
    wusel_game::save_layout::upgrade(&mut g, 10);
    assert_eq!(g.world.flags[i] & flag::DIG, 0);
    assert!(!marks.is_empty() && marks.iter().all(|&m| g.world.flags[m] & flag::DIG != 0));
}

/// What remains of a house does not lie where it stood.
#[test]
fn a_house_can_be_built_again_where_one_was_torn_down() {
    let again = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (t, start) = (bt("SAWMILL"), g.players[0].start);
        let at = around(start, 40).find(|&p| g.check_build(1, t, p).is_some_and(|c| c.cost == 1)).unwrap();
        let id = g.place_finished_building(1, t, at).unwrap();
        let piles = g.entities.building(id).unwrap().piles.clone();
        for p in &piles {
            g.entities.pile_mut(*p).unwrap().amount = 3;
        }
        let lying = |g: &Game| {
            let all = g.entities.iter().filter(|e| e.alive).filter_map(|e| match &e.kind {
                Kind::Pile(p) => Some(u32::from(p.amount)),
                _ => None,
            });
            all.sum::<u32>()
        };
        let before = lying(&g);
        g.step(&[(1, Command::Demolish { id })]);
        let info = g.building_info(g.tribe_of(1), t).unwrap();
        let refund = (info.boards / 2 + info.stone / 2) as u32;
        assert_eq!(lying(&g), before + refund, "nothing is lost");
        Some(g.check_build(1, t, at).is_some())
    };
    let Some(original) = again(false) else { return };
    assert_eq!((original, again(true)), (false, Some(true)));
}

#[test]
fn priority_makes_a_stopped_site_go_on() {
    let goes_on = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (id, _) = site_where(&mut g, "SAWMILL", |_, _, _| true);
        g.step(&[(1, Command::SetWorking { id, on: false })]);
        g.step(&[(1, Command::SitePriority { id })]);
        let b = g.entities.building(id).unwrap();
        assert!(b.priority);
        Some(b.working)
    };
    let Some(original) = goes_on(false) else { return };
    assert_eq!((original, goes_on(true)), (false, Some(true)));
}

/// Two carriers, one near the middle of the barracks and one near its door.
#[test]
fn barracks_take_the_carrier_at_their_door() {
    let from_the_door = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let start = g.players[0].start;
        let at = around(start, 40).find(|&p| g.check_build(1, house::BARRACKS, p).is_some()).unwrap();
        let id = g.place_finished_building(1, house::BARRACKS, at).unwrap();
        g.players[0].min_carriers = 0;
        // (nobody lays down his work for a bed)
        g.players[0].beds = 100;
        run_until(&mut g, 40, |_| false);
        // (nobody else is a carrier)
        for x in g.entities.ids() {
            if g.entities.get(x).is_some_and(|e| e.owner == 1) {
                if let Some(s) = g.entities.settler_mut(x).filter(|s| s.stype == 1) {
                    s.stype = 2;
                }
            }
        }
        for p in g.entities.building(id).unwrap().piles.clone() {
            g.entities.pile_mut(p).unwrap().amount = 8;
        }
        let info = g.building_info(g.tribe_of(1), house::BARRACKS).unwrap();
        let door = at.offset(info.door.0, info.door.1);
        let eco = g.entity_eco(id);
        assert_ne!(eco, 0);
        let open: Vec<Pos> = around(at, 14).filter(|&c| g.world.inside(c) && g.world.free(c) && g.eco_of(c) == eco).collect();
        let pairs = open.iter().flat_map(|&a| open.iter().map(move |&b| (a, b)));
        let (middle, near) = pairs
            .filter(|&(a, b)| a.dist(at) + 2 < b.dist(at) && b.dist(door) + 2 < a.dist(door))
            .max_by_key(|&(a, b)| (b.dist(at) - a.dist(at)).min(a.dist(door) - b.dist(door)))
            .expect("places on both sides");
        let [a, b] = [middle, near].map(|p| g.spawn_settler(1, 1, p).unwrap());
        g.step(&[(1, Command::RecruitOrder { id, slot: 0, delta: 1 })]);
        let mut chosen = None;
        let when = run_until(&mut g, 100, |g| {
            chosen = g.mil.units.iter().find(|(_, u)| u.recruit.is_some()).map(|(&id, _)| id);
            chosen.is_some()
        });
        if when.is_none() {
            let both = [a, b].map(|x| (g.entities.get(x).map(|e| (e.alive, e.pos, g.eco_of(e.pos))), g.entities.settler(x).cloned()));
            let piles: Vec<_> = g.entities.building(id).unwrap().piles.iter().filter_map(|&p| g.entities.pile(p)).map(|p| (p.good, p.amount, p.leaving)).collect();
            panic!("no recruit: orders {:?}, land {eco} now {}, carriers {both:?}, piles {piles:?}", g.mil.players[0].recruit, g.entity_eco(id));
        }
        Some(chosen == Some(b))
    };
    let Some(original) = from_the_door(false) else { return };
    assert_eq!((original, from_the_door(true)), (false, Some(true)));
}

/// The target of a war machine is gone when the missile would leave.
#[test]
fn no_shot_is_lost_on_what_is_gone() {
    let used = |repairs| {
        let mut g = game("Map/Campaign/roman01.map", repairs)?;
        g.ensure_water();
        let start = g.players[0].start;
        let fits = |g: &Game, c: Pos| g.world.inside(c) && g.wheeler_fits(c, 0) && g.wheeler_passable(c);
        let a = around(start, 40).find(|&c| fits(&g, c)).unwrap();
        let own = g.add_vehicle(1, vt::WARMACHINE, a, -1).unwrap();
        let b = around(a, 14).filter(|c| c.dist(a) >= 8).find(|&c| fits(&g, c)).unwrap();
        let other = g.add_vehicle(2, vt::WARMACHINE, b, -1).unwrap();
        g.entities.vehicle_mut(own).unwrap().ammo = 32;
        run_until(&mut g, 2000, |g| g.entities.vehicle(own).unwrap().ammo < 32).expect("a shot");
        assert!(g.entities.vehicle(own).unwrap().fire_at > g.tick, "it has not left yet");
        g.kill_entity(other, 0);
        run_until(&mut g, 60, |g| g.entities.vehicle(own).unwrap().fire_at == 0).expect("the shot is over");
        Some(32 - g.entities.vehicle(own).unwrap().ammo)
    };
    let Some(original) = used(false) else { return };
    assert_eq!((original, used(true)), (1, Some(0)));
}

/// An order that points at the edge of a big house.
#[test]
fn machines_attack_a_house_wherever_it_is_clicked() {
    let attacks = |repairs| {
        let mut g = game("Map/Campaign/roman01.map", repairs)?;
        g.ensure_water();
        let towers: Vec<Id> = g.mil.towers.keys().copied().collect();
        // a tower of player 2 and a cell of it that is far from its middle
        let (tower, edge) = towers
            .into_iter()
            .filter(|&t| g.entities.get(t).is_some_and(|e| e.alive && e.owner == 2))
            .flat_map(|t| {
                let (e, b) = (g.entities.get(t).unwrap(), g.entities.building(t).unwrap());
                let info = g.building_info(e.tribe, b.btype).unwrap();
                info.footprint.cells(info.hotspot).map(|(x, y)| (t, e.pos.offset(x, y))).collect::<Vec<_>>()
            })
            .find(|&(t, c)| {
                let nothing = around(c, 2).all(|p| g.entities.get(g.world.map_obj[g.world.idx(p)]).is_none_or(|e| e.owner != 2));
                nothing && g.entities.get(t).unwrap().pos.dist(c) > 2
            })
            .expect("a big tower");
        let near = g.entities.get(tower).unwrap().pos;
        let cell = around(near, 40).filter(|c| c.dist(near) > 25).find(|&c| g.world.inside(c) && g.wheeler_fits(c, 0) && g.wheeler_passable(c)).unwrap();
        let own = g.add_vehicle(1, vt::WARMACHINE, cell, -1).unwrap();
        g.entities.vehicle_mut(own).unwrap().ammo = 32;
        g.step(&[(1, Command::VehicleAttack { player: 1, ids: vec![own], at: edge })]);
        Some(matches!(g.entities.vehicle(own).unwrap().order, Order::Attack { target, .. } if target == tower))
    };
    let Some(original) = attacks(false) else { return };
    assert_eq!((original, attacks(true)), (false, Some(true)));
}

/// A war machine of the enemy comes near a lookout tower, with nobody beside it.
#[test]
fn lookout_towers_report_machines() {
    let reports = |repairs| {
        let mut g = game(ARENA, repairs)?;
        g.ensure_water();
        let start = g.players[0].start;
        g.players[0].beds = 100;
        carriers(&mut g, 8);
        let at = around(start, 40).find(|&p| g.check_build(1, house::LOOKOUT, p).is_some()).unwrap();
        let id = g.place_finished_building(1, house::LOOKOUT, at).unwrap();
        run_until(&mut g, 3000, |g| g.entities.building(id).unwrap().worker_inside).expect("somebody on the tower");
        assert!(!g.enemy_fighter_within(at, 1, 34), "no soldiers there");
        let cell = around(at, 24).find(|&c| c.dist(at) > 10 && g.world.inside(c) && g.wheeler_fits(c, 0) && g.wheeler_passable(c)).unwrap();
        g.add_vehicle(2, vt::WARMACHINE, cell, -1).unwrap();
        Some(run_until(&mut g, 100, |g| g.notices.iter().any(|n| n.0 == 1 && n.2 == Notice::Alarm)).is_some())
    };
    let Some(original) = reports(false) else { return };
    assert_eq!((original, reports(true)), (false, Some(true)));
}

/// A carrier moves into a lookout tower, and it warns when soldiers of the enemy come near (with
/// and without the option, and in a match an older release has saved).
#[test]
fn lookout_towers_are_manned_and_warn() {
    for older in [false, true] {
        let Some(mut g) = game(ARENA, false) else { return };
        let start = g.players[0].start;
        g.players[0].beds = 100;
        carriers(&mut g, 8);
        let at = around(start, 40).find(|&p| g.check_build(1, house::LOOKOUT, p).is_some()).unwrap();
        let id = g.place_finished_building(1, house::LOOKOUT, at).unwrap();
        if older {
            // as it was left there: waiting, but not on the schedule
            g.sched.unregister(id);
            run_until(&mut g, 200, |_| false);
            assert_eq!(g.entities.building(id).unwrap().worker, 0);
            wusel_game::save_layout::upgrade(&mut g, 10);
        }
        run_until(&mut g, 3000, |g| g.entities.building(id).unwrap().worker_inside).expect("somebody on the tower");
        run_until(&mut g, 200, |_| false);
        assert!(g.entities.building(id).unwrap().worker_inside, "he stays there");
        let warns = |g: &Game| g.notices.iter().any(|n| n.0 == 1 && n.2 == Notice::Alarm);
        assert!(!g.enemy_fighter_within(at, 1, 34) && run_until(&mut g, 100, warns).is_none(), "nobody is near");
        let near = around(at, 24).find(|&c| c.dist(at) > 10 && g.world.inside(c) && g.world.free(c)).unwrap();
        let soldier = g.spawn_settler(2, 29, near).unwrap();
        g.make_unit(soldier);
        run_until(&mut g, 100, warns).expect("the alarm");
    }
}

/// Every house of a tribe is built to its end, and every place of its builders can be reached
/// (those on the shore and in the mountains only where the map has room for them).
fn all_houses(tribe: u8) {
    let Some(mut g) = game(ARENA, true) else { return };
    let start = g.players[0].start;
    g.players[0].tribe = tribe;
    for good in ["BOARD", "STONE", "GOLDBAR"] {
        without(&mut g, gd(good));
    }
    for _ in 0..8 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(1, 3, p);
    }
    let (mut built, mut left, mut never, mut no_room) = (0, Vec::new(), Vec::new(), Vec::new());
    for &(t, name) in wusel_formats::defines::BUILDING_TYPES {
        let Some(info) = u16::try_from(t).ok().and_then(|t| g.building_info(tribe, t)) else { continue };
        let units = (info.boards + info.stone + info.gold).max(0) as u32;
        if units == 0 || info.footprint.cells(info.hotspot).next().is_none() {
            continue;
        }
        let t = t as u16;
        let Some(at) = around(start, 60).find(|&p| g.world.inside(p) && g.check_build(1, t, p).is_some_and(|c| c.cost == 1)) else {
            no_room.push(name);
            continue;
        };
        let Some(id) = g.place_site(1, t, at) else { continue };
        let mut reached = vec![false; info.builders.len().max(1)];
        let mut done = false;
        for _ in 0..200 * units + 2500 {
            g.step(&[]);
            let Some(s) = site(&g, id).cloned() else {
                done = true;
                break;
            };
            for &(slot, b) in &s.builders {
                if matches!(g.entities.settler(b).map(|s| &s.activity), Some(Activity::Build { until, .. }) if *until != 0) {
                    reached[usize::from(slot)] = true;
                }
            }
            // what is needed lies there
            for k in (0..3).filter(|&k| s.piles[k] != 0) {
                g.entities.pile_mut(s.piles[k]).unwrap().amount = (s.cost[k] - s.consumed[k]).min(8);
            }
        }
        if done {
            built += 1;
        } else {
            left.push(name);
        }
        if reached.contains(&false) {
            never.push(format!("{name} {reached:?}"));
        }
        g.step(&[(1, Command::Demolish { id })]);
        for good in ["BOARD", "STONE", "GOLDBAR"] {
            without(&mut g, gd(good));
        }
        run_until(&mut g, 40, |_| false);
    }
    eprintln!("tribe {tribe}: {built} built; not finished: {left:?}; places nobody came to: {never:?}; no room: {no_room:?}");
    assert!(built > 25 && left.is_empty(), "{built} built, not {left:?}");
}

#[test]
fn every_house_of_the_romans_is_built() {
    all_houses(0);
}

#[test]
fn every_house_of_the_vikings_is_built() {
    all_houses(1);
}

#[test]
fn every_house_of_the_mayans_is_built() {
    all_houses(2);
}

#[test]
fn every_house_of_the_trojans_is_built() {
    all_houses(4);
}

/// Somebody moves into the small temple of every tribe.
#[test]
fn small_temples_find_their_people() {
    for tribe in [0, 1, 2, 4] {
        let Some(mut g) = game(ARENA, false) else { return };
        let start = g.players[0].start;
        g.players[0].tribe = tribe;
        g.players[0].beds = 100;
        carriers(&mut g, 8);
        let t = bt("SMALLTEMPLE");
        let at = around(start, 40).find(|&p| g.check_build(1, t, p).is_some()).unwrap();
        let id = g.place_finished_building(1, t, at).unwrap();
        run_until(&mut g, 2000, |g| g.entities.building(id).unwrap().worker_inside).unwrap_or_else(|| panic!("tribe {tribe}: nobody came"));
    }
}

/// Somebody stands on the door of a big temple and cannot step away: he is frozen.
#[test]
fn priests_step_out_beside_a_crowded_door() {
    let priests = |repairs| {
        let mut g = game(ARENA, repairs)?;
        let (start, tribe, t) = (g.players[0].start, g.players[0].tribe, bt("BIGTEMPLE"));
        let at = around(start, 40).find(|&p| g.check_build(1, t, p).is_some()).unwrap();
        let id = g.place_finished_building(1, t, at).unwrap();
        let (dx, dy) = g.building_info(tribe, t).unwrap().door;
        let door = at.offset(dx, dy);
        assert!(g.world.free(door));
        let guard = g.spawn_settler(1, 29, door).unwrap();
        g.make_unit(guard);
        g.mil.units.get_mut(&guard).unwrap().frozen_until = 100_000;
        let before = g.count_settlers(1, 45);
        for _ in 0..1200 {
            g.step(&[]);
        }
        assert_eq!(g.entities.get(guard).unwrap().pos, door, "he stays");
        let out = g.count_settlers(1, 45) - before;
        let near = g.entities.iter().filter(|e| e.alive && g.entities.settler(e.id).is_some_and(|s| s.stype == 45) && e.pos.dist(door) <= 6).count();
        assert!(near >= out, "{out} priests, {near} of them at the door");
        eprintln!("{repairs}: {out} priests, {} wait", g.entities.building(id).unwrap().to_release);
        Some(out)
    };
    let Some(original) = priests(false) else { return };
    assert_eq!(original, 0, "he keeps them in");
    assert!(priests(true).unwrap() > 0);
}

/// One bar of gold, wanted by a barracks and by a site.
#[test]
fn a_site_gets_the_gold_before_the_barracks() {
    let for_the_site = |repairs, transport_plus, transport_order| {
        let mut g = game(ARENA, repairs)?;
        g.tweaks = Tweaks { transport_plus, transport_order, ..g.tweaks };
        let gold = gd("GOLDBAR");
        let start = g.players[0].start;
        without(&mut g, gold);
        carriers(&mut g, 10);
        let names = ["SMALLTEMPLE", "BIGTEMPLE", "CASTLE", "GUARDTOWERBIG"];
        let costly = names.into_iter().find(|n| g.building_info(g.tribe_of(1), bt(n)).is_some_and(|i| i.gold > 0)).expect("a house that costs gold");
        let (id, _) = site_where(&mut g, costly, |_, _, _| true);
        let at = around(start, 50).find(|&p| g.check_build(1, house::BARRACKS, p).is_some()).expect("room for barracks");
        let barracks = g.place_finished_building(1, house::BARRACKS, at).unwrap();
        // (they ask from time to time, not always at once)
        let both = |g: &Game| [id, barracks].iter().all(|b| g.requests[usize::from(gold)].contains(b));
        run_until(&mut g, 20_000, both).expect("both ask for gold");
        give(&mut g, gold, 1);
        let of_site = site(&g, id).unwrap().piles;
        let of_barracks = g.entities.building(barracks).unwrap().piles.clone();
        let mut to_site = None;
        run_until(&mut g, 2000, |g| {
            let gets = |piles: &[Id]| piles.iter().filter_map(|&p| g.entities.pile(p)).any(|p| p.good == gold && p.amount + p.coming > 0);
            to_site = if gets(&of_site) { Some(true) } else { gets(&of_barracks).then_some(false) };
            to_site.is_some()
        })
        .expect("somebody gets it");
        to_site
    };
    let Some(original) = for_the_site(false, false, 0) else { return };
    assert!(!original);
    // whatever the order of the transports is
    for (plus, order) in [(false, 0), (true, 0), (false, 1)] {
        assert_eq!(for_the_site(true, plus, order), Some(true), "Transport+ {plus}, order {order}");
    }
}

/// Whoever fells a tree does not finish it when his hut is torn down.
#[test]
fn a_tree_left_half_felled_stands_again() {
    let left = |repairs| {
        let mut g = game("Map/Campaign/roman01.map", repairs)?;
        let (t, start) = (bt("WOODCUTTERHUT"), g.players[0].start);
        let trees = |g: &Game, p: Pos| around(p, 12).filter(|&c| g.search_target_ok(Search::Tree, c, g.eco_of(p))).count();
        let at = around(start, 60).find(|&p| g.check_build(1, t, p).is_some() && trees(&g, p) >= 8).expect("room near trees");
        give(&mut g, gd("AXE"), 1);
        carriers(&mut g, 4);
        let id = g.place_finished_building(1, t, at).unwrap();
        let begun = |g: &Game| {
            around(at, 20).filter(|&c| g.world.inside(c)).find(|&c| {
                let i = g.world.idx(c);
                is_tree(g.world.deco[i]) && (4..9).contains(&g.world.deco_stage[i])
            })
        };
        assert_eq!(begun(&g), None);
        run_until(&mut g, 20_000, |g| begun(g).is_some()).expect("nobody fells a tree");
        let i = g.world.idx(begun(&g).unwrap());
        g.step(&[(1, Command::Demolish { id })]);
        let first = (g.world.deco_stage[i], g.world.resource[i]);
        for _ in 0..3000 {
            g.step(&[]);
        }
        Some((first, (g.world.deco_stage[i], g.world.resource[i])))
    };
    let Some((first, later)) = left(false) else { return };
    assert!((4..9).contains(&first.0) && first.1 == 0, "{first:?}");
    assert_eq!(later, first, "nobody comes back for it");
    assert_eq!(left(true).unwrap().0, (3, RES_WOOD | 1));
}

/// Land of a person that no tower holds stays theirs when a computer player on their side mans a
/// tower beside it.
#[test]
fn computers_leave_the_land_of_their_allies() {
    use wusel_game::script::Slot;
    let taken = |repairs, team, kind| {
        let mut g = game(ARENA, repairs)?;
        g.script.setup.slots = vec![Slot { team: 1, kind: 1 }, Slot { team, kind }];
        for (p, team) in g.mil.players.iter_mut().zip([1, team]) {
            p.alliance = team;
        }
        let start = g.players[1].start;
        let at = around(start, 40).find(|&p| g.check_build(2, house::SMALL_TOWER, p).is_some()).expect("room for a tower");
        let tower = g.place_finished_building(2, house::SMALL_TOWER, at).unwrap();
        // the first player has land there that nothing holds
        let theirs: Vec<Pos> = around(at, 12).filter(|&c| c.dist(at) > 9 && g.world.inside(c)).collect();
        for &c in &theirs {
            let i = g.world.idx(c);
            g.world.owner[i] = 1;
        }
        g.script_man(tower, 29).expect("a soldier in the tower");
        g.territory_update(at, 0);
        Some(theirs.iter().filter(|&&c| g.world.owner_at(c) != 1).count())
    };
    let Some(original) = taken(false, 1, 2) else { return };
    assert!(original > 50, "{original} cells");
    assert_eq!(taken(true, 1, 2), Some(0), "an ally");
    assert_eq!(taken(true, 2, 2), Some(original), "an enemy");
    assert_eq!(taken(true, 1, 1), Some(original), "another person");
}

/// In the original a tree or a heap of stones above ore stands for ever.
#[test]
fn trees_and_stones_above_ore_can_be_cut_and_the_ore_stays() {
    const COAL: u8 = 0x1A;
    let felled = |repairs| {
        let mut g = game("Map/Campaign/roman01.map", repairs)?;
        // coal below every tree and every stone, as if the map had it there
        for i in 0..g.world.cells() {
            if is_tree(g.world.deco[i]) || stone_size(g.world.deco[i]).is_some() {
                g.world.resource[i] = COAL;
            }
        }
        g.init_nature();
        let heap = (0..g.world.cells()).find(|&i| stone_size(g.world.deco[i]).is_some()).expect("a heap of stones");
        let (size, p) = (stone_size(g.world.deco[heap]).unwrap(), g.world.pos(heap));
        assert_eq!(g.world.resource[heap], COAL);
        let stones = (0..40).take_while(|_| g.gather_from(p)).count();
        assert_eq!(stones, if repairs { usize::from(size) + 1 } else { 0 });
        assert_eq!(g.world.deco[heap] == 0, repairs);
        assert_eq!(g.world.resource[heap], COAL);

        let (t, start) = (bt("WOODCUTTERHUT"), g.players[0].start);
        let near = |g: &Game, p: Pos| around(p, 12).filter(|&c| g.world.inside(c) && is_tree(g.world.deco[g.world.idx(c)])).count();
        let at = around(start, 60).find(|&p| g.check_build(1, t, p).is_some() && near(&g, p) >= 8).expect("room near trees");
        let trees: Vec<usize> = around(at, 30).filter(|&c| g.world.inside(c)).map(|c| g.world.idx(c)).filter(|&i| is_tree(g.world.deco[i])).collect();
        give(&mut g, gd("AXE"), 1);
        carriers(&mut g, 4);
        g.place_finished_building(1, t, at).unwrap();
        let gone = |g: &Game| trees.iter().copied().find(|&i| g.world.deco[i] == 0);
        run_until(&mut g, if repairs { 20_000 } else { 5_000 }, |g| gone(g).is_some());
        assert!(trees.iter().all(|&i| g.world.resource[i] == COAL), "the coal stays");
        Some(gone(&g).is_some())
    };
    let Some(original) = felled(false) else { return };
    assert!(!original, "nobody can fell them");
    assert_eq!(felled(true), Some(true));
}

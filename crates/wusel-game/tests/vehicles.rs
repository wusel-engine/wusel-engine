//! Vehicles, ships, ferries and trade (vehicle.rs, ferry.rs, workshop.rs,
//! trade.rs) on real maps from the user's installation.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Id, Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::vehicle::{Order, vt};
use std::collections::{BTreeSet, VecDeque};
use std::sync::{Arc, OnceLock};

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| {
        Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())
    })
    .clone()
}

fn game(map: &str) -> Option<Game> {
    let d = install::find()?;
    let map = MapFile::open(&d.join(map)).inspect_err(|e| eprintln!("skipped: {map}: {e}")).ok()?;
    let mut g = Game::from_map(&map, rules()).unwrap();
    for (i, mp) in g.mil.players.iter_mut().enumerate() {
        mp.alliance = i as u8 + 1;
    }
    Some(g)
}

fn bt(name: &str) -> u16 {
    rules().names().g(&format!("BUILDING_{name}")) as u16
}

fn gd(name: &str) -> u8 {
    rules().names().g(&format!("GOOD_{name}")) as u8
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

fn cmd(g: &mut Game, issuer: u8, c: Command) {
    g.step(&[(issuer, c)]);
}

fn run_until(g: &mut Game, max: u32, mut cond: impl FnMut(&Game) -> bool) -> Option<u32> {
    for t in 0..max {
        g.step(&[]);
        if cond(g) {
            return Some(t + 1);
        }
    }
    None
}

/// "A port" and "a shipyard": the shore decides which.
const PORT: u16 = 32;
const SHIPYARD: u16 = 31;

/// Finished building `btype` at the first valid site near `around` (spiral).
fn place_near(g: &mut Game, player: u8, btype: u16, around: Pos, radius: usize) -> Option<Id> {
    let near = Spiral::get().up_to(radius).iter().map(|e| around.offset(e.dx as i32, e.dy as i32));
    let (at, btype) = near.into_iter().find_map(|p| Some((p, g.check_build(player, btype, p)?.btype)))?;
    g.place_finished_building(player, btype, at)
}

/// Hand out `n` units of `good` as storage piles near `around`.
fn give(g: &mut Game, player: u8, around: Pos, good: u8, mut n: u32) {
    let sp = Spiral::get();
    for e in &sp.entries[sp.first(4)..sp.last(30)] {
        if n == 0 {
            return;
        }
        let p = around.offset(e.dx as i32, e.dy as i32);
        if !g.world.inside(p) {
            continue;
        }
        let i = g.world.idx(p);
        if g.world.free(p)
            && g.world.pile[i] == 0
            && g.world.deco[i] == 0
            && g.world.flags[i] & 0x7F == 0
            && g.world.owner[i] == player
            && g.eco_of(p) != 0
            && wusel_game::grid::DIRS
                .iter()
                .all(|&(dx, dy)| g.world.pile[g.world.idx(p.offset(dx, dy))] == 0)
        {
            let k = n.min(8);
            g.create_pile(p, good, k as u8, PileRole::Storage, 0);
            n -= k;
        }
    }
    panic!("no room for goods");
}

fn vehicle(g: &Game, id: Id) -> &wusel_game::vehicle::Vehicle {
    g.entities.vehicle(id).expect("vehicle")
}

/// Cell where a wheeled vehicle fits, near `p`, in the land sector of `p`.
fn wheeler_cell(g: &Game, p: Pos) -> Pos {
    // (nobody walks through a building in the middle)
    let sector = g.tiling().sector(&g.world, g.free_cell_near(p).expect("free ground"));
    Spiral::get()
        .up_to(25)
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .find(|&c| {
            g.world.inside(c)
                && g.tiling().sector(&g.world, c) == sector
                && g.wheeler_fits(c, 0)
                && g.wheeler_passable(c)
        })
        .expect("room for a vehicle")
}

#[test]
fn vehicle_hall_builds_war_machine_and_cart() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let hall = place_near(&mut g, 1, bt("VEHICLEHALL"), start, 40).expect("vehicle hall site");
    let at = g.entities.get(hall).unwrap().pos;
    give(&mut g, 1, at, gd("BOARD"), 16);
    give(&mut g, 1, at, gd("IRONBAR"), 8);
    give(&mut g, 1, at, gd("HAMMER"), 2);
    cmd(
        &mut g,
        1,
        Command::WorkshopOrder {
            id: hall,
            vtype: vt::WARMACHINE,
            delta: 1,
        },
    );
    cmd(
        &mut g,
        1,
        Command::WorkshopOrder {
            id: hall,
            vtype: vt::CART,
            delta: 1,
        },
    );
    // a foreign player's order is ignored
    cmd(
        &mut g,
        2,
        Command::WorkshopOrder {
            id: hall,
            vtype: vt::CART,
            delta: 5,
        },
    );
    assert_eq!(g.workshop(hall).unwrap().orders[vt::CART as usize], 1);
    let t = run_until(&mut g, 20_000, |g| {
        g.vehicle_amount(1, vt::WARMACHINE, 2) == 1
    });
    let t = t.unwrap_or_else(|| {
        panic!(
            "no war machine; hall {:?}, vehicles {:?}",
            g.entities
                .building(hall)
                .map(|b| (b.role, b.worker, b.worker_inside)),
            g.vehicles_of(1)
                .iter()
                .map(|&v| (vehicle(&g, v).vtype, vehicle(&g, v).need))
                .collect::<Vec<_>>()
        )
    });
    eprintln!("war machine ready after {t} ticks");
    let wm = g
        .vehicles_of(1)
        .into_iter()
        .find(|&v| vehicle(&g, v).vtype == vt::WARMACHINE)
        .unwrap();
    // seven cells: centre id and six markers
    let p = g.entities.get(wm).unwrap().pos;
    assert_eq!(g.world.map_obj[g.world.idx(p)], wm);
    for d in 0..6u8 {
        assert_eq!(g.world.map_obj[g.world.idx(p.step(d))], d as u32 + 1);
    }
    let hp = g.entities.get(wm).unwrap().health;
    assert_eq!(hp, 125, "Roman war machine: 250 (file) / 2");
    // it was built on the yard of the hall and leaves it for the next one
    let info = g.building_info(0, bt("VEHICLEHALL")).unwrap();
    let yard = at.offset(info.working_pos.0.into(), info.working_pos.1.into());
    assert_eq!((p, vehicle(&g, wm).dir), (yard, 2));
    run_until(&mut g, 400, |g| g.vehicles_of(1).iter().any(|&v| vehicle(g, v).vtype == vt::CART)).expect("the yard is free again");
    let cart = g.vehicles_of(1).into_iter().find(|&v| vehicle(&g, v).vtype == vt::CART).unwrap();
    assert_eq!(g.entities.get(cart).unwrap().pos, yard);
    run(&mut g, 200);
    let parked = g.entities.get(wm).unwrap().pos;
    assert!((3..15).contains(&parked.dist(yard)), "{parked:?} {yard:?}");
    run(&mut g, 200);
    assert_eq!(g.entities.get(wm).unwrap().pos, parked, "it stays there");
    // the cart is built, but needs a donkey
    let told = |g: &Game| g.notices.iter().any(|n| n.0 == 1 && n.2 == wusel_game::notices::Notice::NoDonkey);
    run_until(&mut g, 20_000, |g| told(g)).expect("no donkey for the cart");
    run(&mut g, 500);
    assert_eq!(g.vehicle_amount(1, vt::CART, 2), 0);
    let donkeys = |g: &Game| g.count_settlers(1, 60);
    let near = wheeler_cell(&g, at);
    g.spawn_settler(1, 60, near).expect("a donkey");
    let before = donkeys(&g);
    run_until(&mut g, 1000, |g| g.vehicle_amount(1, vt::CART, 2) == 1).expect("cart built");
    assert_eq!(donkeys(&g), before - 1, "the donkey draws the cart now");
    let st = g.vehicle_stats(1);
    assert_eq!(st.produced[vt::WARMACHINE as usize], 1);
    assert_eq!(st.produced[vt::CART as usize], 1);
    // the war machine drives somewhere when ordered
    let to = wheeler_cell(&g, p.offset(8, 4));
    cmd(
        &mut g,
        1,
        Command::MoveVehicles {
            player: 1,
            ids: vec![wm],
            to,
        },
    );
    run_until(&mut g, 2000, |g| {
        g.entities.get(wm).unwrap().pos.dist(to) <= 2
    })
    .expect("war machine reached its goal");
}

/// A navigable cell near land of `sector` (a landing).
fn landing_near(g: &Game, around: Pos, sector: u32, r: usize) -> Option<(Pos, Pos)> {
    for e in Spiral::get().up_to(r) {
        let f = around.offset(e.dx as i32, e.dy as i32);
        if !g.world.inside(f) || g.ship_nav(f) == 0 || g.world.map_obj[g.world.idx(f)] != 0 {
            continue;
        }
        let shore = Spiral::get()
            .up_to(5)
            .iter()
            .map(|s| f.offset(s.dx as i32, s.dy as i32))
            .find(|&c| {
                g.world.inside(c)
                    && !g.world.blocked(c)
                    && !g.is_water(c)
                    && g.tiling().sector(&g.world, c) == sector
            });
        if let Some(s) = shore {
            return Some((f, s));
        }
    }
    None
}

/// Breadth-first over navigable water from `from`: the first landing cell
/// next to land of another land sector than `not`.
fn other_landing(g: &Game, from: Pos, not: u32) -> Option<(Pos, u32)> {
    let mut seen = BTreeSet::new();
    let mut q = VecDeque::new();
    q.push_back(from);
    seen.insert(from);
    while let Some(c) = q.pop_front() {
        if seen.len() > 400_000 {
            break;
        }
        if c.dist(from) > 30 && g.at_landing(c) {
            // all walkable land within 14 cells belongs to one other sector
            let secs: BTreeSet<u32> = Spiral::get()
                .up_to(14)
                .iter()
                .map(|s| c.offset(s.dx as i32, s.dy as i32))
                .filter(|&l| g.world.inside(l) && !g.world.blocked(l) && !g.is_water(l))
                .map(|l| g.tiling().sector(&g.world, l))
                .collect();
            if secs.len() == 1 && !secs.contains(&not) && !secs.contains(&0) {
                return Some((c, *secs.iter().next().unwrap()));
            }
        }
        for d in 0..6u8 {
            let n = c.step(d);
            if g.ship_nav(n) > 0 && seen.insert(n) {
                q.push_back(n);
            }
        }
    }
    None
}

#[test]
fn ferry_carries_soldiers_across_water() {
    for map in [
        "Map/Campaign/viking02.map",
        "Map/Campaign/roman01.map",
        "Map/Campaign/MCD2_viking1.map",
    ] {
        let Some(mut g) = game(map) else {
            return;
        };
        g.ensure_water();
        let start = g.players[0].start;
        let home = g.tiling().sector(&g.world, start);
        let Some((f, shore)) = landing_near(&g, start, home, 70) else {
            eprintln!("{map}: no landing near player 1");
            continue;
        };
        let Some((goal, sector)) = other_landing(&g, f, home) else {
            eprintln!("{map}: no other land reachable by ship");
            continue;
        };
        eprintln!("{map}: ferry {f:?} shore {shore:?} → {goal:?} (sector {home} → {sector})");
        let ferry = g.add_vehicle(1, vt::FERRY, f, -1).expect("ferry");
        assert_eq!(vehicle(&g, ferry).vtype, vt::FERRY);
        let soldiers: Vec<Id> = (0..3)
            .map(|_| {
                let p = g.free_cell_near(shore).unwrap();
                let id = g.spawn_settler(1, 29, p).unwrap();
                g.make_unit(id);
                id
            })
            .collect();
        let before = g.count_settlers(1, 29);
        cmd(
            &mut g,
            1,
            Command::BoardFerry {
                player: 1,
                ferry,
                ids: soldiers.clone(),
            },
        );
        run_until(&mut g, 3000, |g| g.ferry_load(ferry) == 3).expect("all three aboard");
        assert_eq!(
            g.count_settlers(1, 29),
            before,
            "passengers still count as settlers"
        );
        let cargo = g.ferry_cargo_in_area(1, g.entities.get(ferry).unwrap().pos, 5);
        assert_eq!(cargo[0], 3);
        assert_eq!(cargo[1], 3, "level-1 swordsmen");
        for &s in &soldiers {
            assert!(!g.on_map(s));
        }
        cmd(
            &mut g,
            1,
            Command::MoveVehicles {
                player: 1,
                ids: vec![ferry],
                to: goal,
            },
        );
        run_until(&mut g, 30_000, |g| {
            let p = g.entities.get(ferry).unwrap().pos;
            p.dist(goal) <= 2 && matches!(vehicle(g, ferry).order, wusel_game::vehicle::Order::None)
        })
        .expect("ferry arrived");
        assert!(g.at_landing(g.entities.get(ferry).unwrap().pos));
        cmd(&mut g, 1, Command::UnloadFerry { id: ferry });
        assert_eq!(g.ferry_load(ferry), 0);
        for &s in &soldiers {
            assert!(g.on_map(s), "unloaded");
            let p = g.entities.get(s).unwrap().pos;
            assert_eq!(g.tiling().sector(&g.world, p), sector, "on the far shore");
            assert!(g.unit(s).is_some(), "back under military control");
        }
        run(&mut g, 100);
        return;
    }
    panic!("no ferry scenario found");
}

/// Of a large group only as many go as the ferry has seats, the nearest; the others stay units that
/// can be ordered. Whoever still waits when the ferry leaves the shore is one again, too.
#[test]
fn a_ferry_takes_only_as_many_as_it_has_seats() {
    let mut found = None;
    for map in ["Map/Campaign/viking02.map", "Map/Campaign/roman01.map", "Map/Campaign/MCD2_viking1.map"] {
        let Some(mut g) = game(map) else {
            return;
        };
        g.ensure_water();
        let start = g.players[0].start;
        let home = g.tiling().sector(&g.world, start);
        let Some((f, shore)) = landing_near(&g, start, home, 70) else { continue };
        if let Some((goal, _)) = other_landing(&g, f, home) {
            found = Some((g, start, f, shore, goal));
            break;
        }
    }
    let (mut g, start, f, shore, goal) = found.expect("a map with two shores");
    let ferry = g.add_vehicle(1, vt::FERRY, f, -1).unwrap();
    let ids: Vec<Id> = (0..40)
        .map(|_| {
            let p = g.free_cell_near(shore).unwrap();
            let id = g.spawn_settler(1, 29, p).unwrap();
            g.make_unit(id);
            id
        })
        .collect();
    let units = |g: &Game| ids.iter().filter(|&&id| g.unit(id).is_some()).count();
    let board = Command::BoardFerry { player: 1, ferry, ids: ids.clone() };
    cmd(&mut g, 1, board.clone());
    assert_eq!(units(&g), 25);
    // all seats are taken by those who are on the way
    cmd(&mut g, 1, board.clone());
    assert_eq!(units(&g), 25);
    run_until(&mut g, 3000, |g| g.ferry_load(ferry) == 15).expect("full");
    assert_eq!(units(&g), 25);

    // a second one leaves before they are there
    let second = g.add_vehicle(1, vt::FERRY, f, -1).unwrap();
    let far = g.free_cell_near(start).unwrap();
    let late = g.spawn_settler(1, 29, far).unwrap();
    g.make_unit(late);
    cmd(&mut g, 1, Command::BoardFerry { player: 1, ferry: second, ids: vec![late] });
    assert!(g.unit(late).is_none(), "on the way");
    cmd(&mut g, 1, Command::MoveVehicles { player: 1, ids: vec![second], to: goal });
    run_until(&mut g, 1000, |g| g.unit(late).is_some()).expect("free again");
    assert_eq!(g.ferry_load(second), 0);
}

#[test]
fn shipyard_builds_ferry() {
    // shipyard: viking02 player 1 has coast near the start
    let Some(mut g) = game("Map/Campaign/viking02.map") else {
        return;
    };
    let start = g.players[0].start;
    let yard = place_near(&mut g, 1, SHIPYARD, start, 60).expect("shipyard site");
    let at = g.entities.get(yard).unwrap().pos;
    give(&mut g, 1, at, gd("BOARD"), 8);
    give(&mut g, 1, at, gd("IRONBAR"), 4);
    give(&mut g, 1, at, gd("HAMMER"), 1);
    cmd(
        &mut g,
        1,
        Command::WorkshopOrder {
            id: yard,
            vtype: vt::FERRY,
            delta: 1,
        },
    );
    cmd(
        &mut g,
        1,
        Command::WorkshopOrder {
            id: yard,
            vtype: vt::CART,
            delta: 1,
        },
    ); // not a ship: ignored
    assert_eq!(g.workshop(yard).unwrap().orders[vt::CART as usize], 0);
    run_until(&mut g, 30_000, |g| g.vehicle_amount(1, vt::FERRY, 2) == 1).unwrap_or_else(|| {
        panic!(
            "no ferry; yard {:?}, vehicles {:?}",
            g.entities
                .building(yard)
                .map(|b| (b.role, b.worker, b.worker_inside)),
            g.vehicles_of(1)
                .iter()
                .map(|&v| (vehicle(&g, v).vtype, vehicle(&g, v).need))
                .collect::<Vec<_>>()
        )
    });
    let ferry = g
        .vehicles_of(1)
        .into_iter()
        .find(|&v| vehicle(&g, v).vtype == vt::FERRY)
        .unwrap();
    assert!(
        g.is_water(g.entities.get(ferry).unwrap().pos),
        "built in the water"
    );
}

#[test]
fn war_machine_damages_tower_and_vehicles() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    g.ensure_water();
    // an enemy tower of player 2
    let tower = g
        .mil
        .towers
        .keys()
        .copied()
        .find(|&id| g.entities.get(id).is_some_and(|e| e.alive && e.owner == 2))
        .expect("player 2 tower");
    let tp = g.entities.get(tower).unwrap().pos;
    // a Roman war machine of player 1 at ~12 cells
    let cell = Spiral::get()
        .entries
        .iter()
        .map(|e| tp.offset(e.dx as i32, e.dy as i32))
        .filter(|c| (10..=16).contains(&c.dist(tp)))
        .find(|&c| g.wheeler_fits(c, 0) && g.wheeler_passable(c))
        .expect("room near the tower");
    let wm = g.add_vehicle(1, vt::WARMACHINE, cell, -1).unwrap();
    g.entities.vehicle_mut(wm).unwrap().ammo = 32;
    let hp0 = g.entities.get(tower).unwrap().health;
    let mut missiles = 0;
    let t = run_until(&mut g, 3000, |g| {
        missiles += g
            .mil
            .events
            .iter()
            .filter(|e| matches!(e, wusel_game::military::MilEvent::Missile { kind: 8, .. }))
            .count();
        g.entities
            .get(tower)
            .is_none_or(|e| !e.alive || e.health < hp0)
    })
    .expect("tower hit");
    assert!(missiles >= 1);
    assert!(vehicle(&g, wm).ammo < 32, "a shot used ammunition");
    eprintln!(
        "tower hit after {t} ticks ({hp0} → {:?})",
        g.entities.get(tower).map(|e| e.health)
    );
    // per-shot damage on a building: (S·55+127>>8 − 5) / 2
    // an enemy war machine nearby is preferred (priority 8 vs 3)
    let p = g.entities.get(wm).unwrap().pos;
    let other = Spiral::get()
        .entries
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .filter(|c| (6..=12).contains(&c.dist(p)))
        .find(|&c| g.wheeler_fits(c, 0) && g.wheeler_passable(c))
        .unwrap();
    let enemy = g.add_vehicle(2, vt::WARMACHINE, other, -1).unwrap();
    let ehp = g.entities.get(enemy).unwrap().health;
    run_until(&mut g, 2000, |g| {
        g.entities
            .get(enemy)
            .is_none_or(|e| !e.alive || e.health < ehp)
    })
    .expect("enemy war machine hit");
    // soldiers hit war machines too (melee through the marker ring)
    let hp = g.entities.get(wm).unwrap().health;
    let sw = {
        let c = Spiral::get()
            .entries
            .iter()
            .map(|e| p.offset(e.dx as i32, e.dy as i32))
            .find(|&c| c.dist(p) == 2 && g.world.free(c))
            .unwrap();
        let id = g.spawn_settler(2, 29, c).unwrap();
        g.make_unit(id);
        id
    };
    run_until(&mut g, 2000, |g| {
        g.entities.get(wm).is_none_or(|e| !e.alive || e.health < hp)
    })
    .expect("swordsman damages the war machine");
    let _ = sw;
    // destroying an own vehicle
    if g.entities.get(wm).is_some_and(|e| e.alive) {
        cmd(&mut g, 1, Command::DestroyVehicle { id: wm });
        assert!(!g.entities.get(wm).unwrap().alive);
        let p = g.entities.get(wm).unwrap().pos;
        assert_eq!(g.world.map_obj[g.world.idx(p)], 0);
        for d in 0..6u8 {
            assert!(
                g.world.map_obj[g.world.idx(p.step(d))] > 6
                    || g.world.map_obj[g.world.idx(p.step(d))] == 0
            );
        }
    }
}

/// Nobody goes around a machine before he strikes at it: one diagonal step after the other, up to
/// two cells from its middle.
#[test]
fn a_swordsman_walks_straight_up_to_a_machine() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let open = |g: &Game, c: Pos| {
        let all = |r: i32| (-r..=r).flat_map(move |y| (-r..=r).map(move |x| c.offset(x, y)));
        g.wheeler_fits(c, 0) && g.wheeler_passable(c) && all(8).all(|p| g.world.inside(p) && g.world.free(p))
    };
    let Some(c) = (Spiral::get().entries.iter())
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&c| c.dist(start) > 25 && open(&g, c))
    else {
        return;
    };
    g.add_vehicle(1, vt::WARMACHINE, c, 0).unwrap();
    let id = g.spawn_settler(2, 29, c.offset(6, 6)).unwrap();
    g.make_unit(id);
    let mut way = vec![6];
    run_until(&mut g, 60, |g| {
        let p = g.entities.get(id).unwrap().pos;
        let d = p.dist(c);
        assert_eq!(p, c.offset(d, d), "he left the straight way: {way:?}");
        if way.last() != Some(&d) {
            way.push(d);
        }
        d == 2
    })
    .expect("he reaches the machine");
    assert_eq!(way, [6, 5, 4, 3, 2]);
}

/// A machine that stands in the way does not hold anybody up.
#[test]
fn soldiers_walk_around_a_parked_machine() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let open = |g: &Game, c: Pos| {
        let all = |r: i32| (-r..=r).flat_map(move |y| (-r..=r).map(move |x| c.offset(x, y)));
        g.wheeler_fits(c, 0) && g.wheeler_passable(c) && all(8).all(|p| g.world.inside(p) && g.world.free(p))
    };
    let Some(c) = (Spiral::get().entries.iter())
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&c| c.dist(start) > 25 && open(&g, c))
    else {
        return;
    };
    g.add_vehicle(1, vt::WARMACHINE, c, 0).unwrap();
    let id = g.spawn_settler(1, 29, c.offset(-6, -6)).unwrap();
    g.make_unit(id);
    let to = c.offset(6, 6);
    cmd(&mut g, 1, Command::MoveUnits { player: 1, ids: vec![id], to, flags: 0 });
    let t = run_until(&mut g, 400, |g| g.entities.get(id).unwrap().pos.dist(to) <= 1);
    assert!(t.is_some(), "he is stuck at {:?}, the machine stands at {c:?}", g.entities.get(id).unwrap().pos);
}

#[test]
fn war_machine_takes_ammo_from_nearby_pile() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let c = wheeler_cell(&g, start.offset(6, 6));
    let wm = g.add_vehicle(1, vt::WARMACHINE, c, -1).unwrap();
    assert_eq!(vehicle(&g, wm).ammo, 0);
    // two units of ammunition right next to it
    let pc = Spiral::get()
        .up_to(4)
        .iter()
        .map(|e| c.offset(e.dx as i32, e.dy as i32))
        .find(|&q| q.dist(c) >= 2 && g.world.free(q) && g.world.pile[g.world.idx(q)] == 0)
        .unwrap();
    g.create_pile(pc, gd("AMMO"), 2, PileRole::Storage, 0);
    run(&mut g, 100);
    assert_eq!(vehicle(&g, wm).ammo, 8, "2 units × 4 shots");
    // requested ammunition is brought by carriers
    give(&mut g, 1, start, gd("AMMO"), 4);
    cmd(&mut g, 1, Command::RequestAmmo { id: wm });
    run_until(&mut g, 4000, |g| vehicle(g, wm).ammo >= 24).expect("carriers brought ammunition");
}

#[test]
fn trade_route_moves_goods_between_market_places() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(14, 10), 40).expect("market B");
    give(&mut g, 1, ap, gd("BOARD"), 12);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(
        &mut g,
        1,
        Command::SetTradeOrder {
            id: a,
            good: gd("BOARD"),
            count: 10,
        },
    );
    assert_eq!(g.trade_target(a), b);
    // two donkeys wait at market A
    for _ in 0..2 {
        let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
        g.spawn_settler(1, 60, p);
    }
    let imported = |g: &Game| -> u32 {
        g.trade_state(b).map_or(0, |t| {
            t.imports
                .iter()
                .filter_map(|&p| g.entities.pile(p))
                .filter(|p| p.good == gd("BOARD"))
                .map(|p| p.amount as u32)
                .sum()
        })
    };
    let mut donkey_seen = false;
    run_until(&mut g, 12_000, |g| {
        donkey_seen |= g.veh.couriers.iter().any(|(&id, c)| {
            matches!(c, wusel_game::trade::Courier::Trade { .. })
                && g.entities.settler(id).is_some_and(|s| s.stype == 60)
        });
        imported(g) >= 10
    })
    .unwrap_or_else(|| panic!("imported only {}", imported(&g)));
    assert!(donkey_seen, "10 units go by donkey");
    let t = g.trade_state(a).unwrap();
    let i = gd("BOARD") as usize;
    assert_eq!((t.orders[i], t.leave[i]), (0, 0), "order used up");
    assert!(t.wanted.values().all(|&n| n == 0));
    // imports are offered to the economy, exports are not
    let imp = g.trade_state(b).unwrap().imports[0];
    assert!(
        g.nearest_offered_pile(
            g.entities.get(imp).unwrap().owner,
            g.eco_of(g.entities.get(imp).unwrap().pos),
            gd("BOARD"),
            ap,
            0
        )
        .is_some()
    );
}

/// A donkey stands at the market place until his two bags are full; on the way
/// a soldier's hit makes him drop them. Without goods nobody attacks him.
#[test]
fn donkeys_wait_until_they_are_full() {
    use wusel_game::trade::{ALWAYS, Courier, leg};
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(14, 10), 40).expect("market B");
    give(&mut g, 1, ap, gd("BOARD"), 20);
    let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
    let donkey = g.spawn_settler(1, 60, p).unwrap();
    let attackable = |g: &Game| {
        let (_, f) = g.target_props(donkey).unwrap();
        f & (wusel_game::military::tf::MELEE | wusel_game::military::tf::RANGED) != 0
    };
    assert!(!attackable(&g), "an idle donkey is no target");
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: gd("BOARD"), count: ALWAYS });
    let trip = |g: &Game| match g.veh.couriers.get(&donkey) {
        Some(Courier::Trade { phase, load, .. }) => Some((*phase, load.iter().map(|x| x.1).sum::<u8>())),
        _ => None,
    };
    run_until(&mut g, 3000, |g| trip(g).is_some_and(|t| t.0 == leg::LOADING)).expect("donkey called");
    let mut last = 0;
    run_until(&mut g, 6000, |g| {
        let (l, n) = trip(g).unwrap();
        last = n;
        l != leg::LOADING
    })
    .expect("donkey leaves");
    assert_eq!((trip(&g), last), (Some((leg::TO_TARGET, 16)), 16), "two bags of eight");
    let t = g.trade_state(a).unwrap();
    assert_eq!(t.leave[gd("BOARD") as usize], ALWAYS, "a continuous order stays");
    assert!(attackable(&g));
    run(&mut g, 60);
    let health = g.entities.get(donkey).unwrap().health;
    let at = g.entities.get(donkey).unwrap().pos;
    g.decrease(donkey, 30, 2);
    let e = g.entities.get(donkey).unwrap();
    assert!(e.alive && e.health == health, "he is not hurt");
    assert!(trip(&g).is_none() && !attackable(&g));
    let lying: u32 = (g.entities.iter())
        .filter(|e| e.alive && e.pos.dist(at) <= 12)
        .filter_map(|e| match &e.kind {
            Kind::Pile(p) if p.good == gd("BOARD") && p.role == PileRole::Anywhere => Some(p.amount as u32),
            _ => None,
        })
        .sum();
    assert_eq!(lying, 16, "all his goods lie there");
}

#[test]
fn transport_ship_carries_goods_between_ports() {
    for (map, player) in [("Map/Multiplayer/Choices.map", 1u8), ("Map/Multiplayer/Countdown.map", 1), ("Map/Campaign/viking02.map", 2)] {
        let Some(mut g) = game(map) else {
            return;
        };
        g.ensure_water();
        let start = g.players[player as usize - 1].start;
        let Some(a) = place_near(&mut g, player, PORT, start, 70) else {
            continue;
        };
        let ap = g.entities.get(a).unwrap().pos;
        // a second port at least 20 cells away
        let near = Spiral::get().up_to(70).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
        let site = near.into_iter().filter(|p| p.dist(ap) >= 20).find_map(|p| Some((g.check_build(player, PORT, p)?.btype, p)));
        let Some((t, bp)) = site else {
            eprintln!("{map} p{player}: one port site only");
            continue;
        };
        let b = g.place_finished_building(player, t, bp).unwrap();
        eprintln!("{map} p{player}: ports at {ap:?} and {bp:?}");
        give(&mut g, player, ap, gd("STONE"), 8);
        // somebody must work there
        for at in [ap, bp] {
            // (more than the carriers that are kept back)
            for _ in 0..8 {
                let c = g.free_cell_near(at).unwrap();
                g.spawn_settler(player, 1, c).unwrap();
            }
        }
        let inside = |g: &Game| [a, b].map(|p| g.entities.building(p).unwrap().worker_inside);
        if run_until(&mut g, 6000, |g| inside(g) == [true; 2]).is_none() {
            let workers = [a, b].map(|p| {
                let w = g.entities.building(p).unwrap().worker;
                (w, g.entities.get(w).map(|e| (e.pos, g.entities.settler(w).map(|s| (s.stype, format!("{:?}", s.activity))))))
            });
            panic!("{map} p{player}: no workers in the ports: {:?}, {workers:?}", inside(&g));
        }
        let dock = g.dock_of(a).unwrap();
        let ship = g
            .add_vehicle(player, vt::TRANSPORT, dock, -1)
            .expect("transport ship");
        cmd(&mut g, player, Command::SetTradeTarget { id: a, target: b });
        cmd(
            &mut g,
            player,
            Command::SetTradeOrder {
                id: a,
                good: gd("STONE"),
                count: 6,
            },
        );
        let mut loaded = false;
        run_until(&mut g, 20_000, |g| {
            loaded |= !vehicle(g, ship).goods.is_empty();
            g.trade_state(b).is_some_and(|t| {
                t.imports
                    .iter()
                    .filter_map(|&p| g.entities.pile(p))
                    .any(|p| p.good == gd("STONE") && p.amount >= 6)
            })
        })
        .unwrap_or_else(|| {
            panic!(
                "stone not shipped: ship at {:?} order {:?}, waiting {:?}",
                g.entities.get(ship).unwrap().pos,
                vehicle(&g, ship).order,
                g.storage_contents(a)
            )
        });
        assert!(loaded);
        return;
    }
    panic!("no map with two port sites for one player");
}

/// A carrier works in every port, a market place needs nobody. Ports of older
/// saves had none: they call one after loading.
#[test]
fn ports_call_a_carrier() {
    let Some(mut g) = game("Map/Multiplayer/Choices.map") else {
        return;
    };
    g.ensure_water();
    let start = g.players[1].start;
    let port = place_near(&mut g, 2, PORT, start, 70).expect("port");
    let market = place_near(&mut g, 2, bt("MARKETPLACE"), start, 40).expect("market place");
    let at = g.entities.get(port).unwrap().pos;
    for _ in 0..3 {
        let c = g.free_cell_near(at).unwrap();
        g.spawn_settler(2, 1, c).unwrap();
    }
    // as an older release left it: waiting, but not on the schedule
    g.sched.unregister(port);
    let worker = |g: &Game, id: Id| {
        let b = g.entities.building(id).unwrap();
        (b.worker != 0, b.worker_inside)
    };
    run(&mut g, 100);
    assert_eq!(worker(&g, port), (false, false));
    wusel_game::save_layout::upgrade(&mut g, 5);
    run_until(&mut g, 3000, |g| worker(g, port) == (true, true)).expect("the port's worker");
    run(&mut g, 200);
    assert_eq!(worker(&g, port), (true, true), "he stays there");
    assert_eq!(worker(&g, market), (false, false));
}

/// Deterministic with snapshot resume while vehicles fight, ferry and trade.
#[test]
fn vehicles_deterministic_and_resumable() {
    let Some(mut a) = game("Map/Campaign/roman01.map") else {
        return;
    };
    a.ensure_water();
    let start = a.players[0].start;
    // war machines of both players face each other
    let c1 = wheeler_cell(&a, start.offset(8, 8));
    let w1 = a.add_vehicle(1, vt::WARMACHINE, c1, -1).unwrap();
    a.entities.vehicle_mut(w1).unwrap().ammo = 32;
    let c2 = Spiral::get()
        .entries
        .iter()
        .map(|e| c1.offset(e.dx as i32, e.dy as i32))
        .filter(|c| (8..=14).contains(&c.dist(c1)))
        .find(|&c| a.wheeler_fits(c, 0) && a.wheeler_passable(c))
        .unwrap();
    let w2 = a.add_vehicle(2, vt::WARMACHINE, c2, -1).unwrap();
    a.entities.vehicle_mut(w2).unwrap().ammo = 32;
    // a vehicle hall producing a cart, a trade route
    let hall = place_near(&mut a, 1, bt("VEHICLEHALL"), start, 40).unwrap();
    let m1 = place_near(&mut a, 1, bt("MARKETPLACE"), start.offset(-10, 0), 40).unwrap();
    let m2 = place_near(&mut a, 1, bt("MARKETPLACE"), start.offset(10, 10), 40).unwrap();
    give(&mut a, 1, start, gd("BOARD"), 16);
    give(&mut a, 1, start, gd("IRONBAR"), 4);
    give(&mut a, 1, start, gd("HAMMER"), 1);
    let p = a.free_cell_near(start.offset(-13, 3)).unwrap();
    a.spawn_settler(1, 60, p);
    let cmds = vec![
        (
            5u32,
            1u8,
            Command::WorkshopOrder {
                id: hall,
                vtype: vt::CART,
                delta: 1,
            },
        ),
        (6, 1, Command::SetTradeTarget { id: m1, target: m2 }),
        (
            7,
            1,
            Command::SetTradeOrder {
                id: m1,
                good: gd("BOARD"),
                count: wusel_game::trade::ALWAYS,
            },
        ),
        (
            300,
            1,
            Command::MoveVehicles {
                player: 1,
                ids: vec![w1],
                to: c1.offset(3, 0),
            },
        ),
    ];
    let runner = |g: &mut Game, from: u32, to: u32| {
        for t in from..to {
            let c: Vec<(u8, Command)> = cmds
                .iter()
                .filter(|c| c.0 == t)
                .map(|c| (c.1, c.2.clone()))
                .collect();
            g.step(&c);
        }
    };
    let mut b = a.clone();
    runner(&mut a, 0, 3000);
    runner(&mut b, 0, 1300);
    assert!(!b.veh.couriers.is_empty(), "saved while a donkey is under way");
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    runner(&mut c, 1300, 3000);
    assert_eq!(a.state_hash(), c.state_hash());
    let vehicles: Vec<_> = a
        .entities
        .iter()
        .filter(|e| matches!(e.kind, Kind::Vehicle(_)))
        .map(|e| (e.id, e.owner, vehicle(&a, e.id).vtype, e.alive, e.health))
        .collect();
    eprintln!(
        "p2 tribe {} w1 {w1} w2 {w2} stats {:?} {:?}",
        a.tribe_of(2),
        a.vehicle_stats(1),
        a.vehicle_stats(2)
    );
    eprintln!("vehicles at the end: {vehicles:?}");
}

#[test]
fn script_vehicle_functions() {
    // MCD2_viking1 loads ferries with settlers and carts by script
    let d = match install::find() {
        Some(d) => d,
        None => return,
    };
    let path = d.join("Map/Campaign/MCD2_viking1.map");
    let Ok(map) = MapFile::open(&path) else {
        eprintln!("skipped: no {}", path.display());
        return;
    };
    let mut g = Game::from_map_path(&map, &path, rules()).unwrap();
    run(&mut g, 400);
    let ferries = g.vehicle_amount(1, vt::FERRY, 0);
    eprintln!(
        "MCD2_viking1: player 1 ferries {ferries}, carts {}, errors {:?}",
        g.vehicle_amount(1, vt::CART, 0),
        g.script.errors
    );
    let loaded: Vec<u8> = g
        .vehicles_of(1)
        .into_iter()
        .filter(|&v| vehicle(&g, v).vtype == vt::FERRY)
        .map(|v| g.ferry_load(v))
        .collect();
    eprintln!("ferry loads {loaded:?}");
    if ferries > 0 {
        assert!(loaded.iter().all(|&l| l <= 15));
        assert!(loaded.iter().any(|&l| l > 0), "script loaded the ferries");
    }
}

#[test]
fn warships_fight_at_sea() {
    let Some(mut g) = game("Map/Campaign/viking02.map") else {
        return;
    };
    g.ensure_water();
    let start = g.players[0].start;
    // two open-water cells 12 apart
    let a = Spiral::get()
        .entries
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&c| g.ship_nav(c) == 1 && g.ship_nav(c.offset(12, 0)) == 1)
        .expect("open water");
    let b = a.offset(12, 0);
    let s1 = g.add_vehicle(1, vt::WARSHIP, a, -1).unwrap();
    let s2 = g.add_vehicle(2, vt::WARSHIP, b, -1).unwrap();
    assert_eq!(g.entities.get(s1).unwrap().health, 250);
    for (p, s) in [(1u8, s1), (2, s2)] {
        if g.tribe_of(p) == 1 {
            g.players[p as usize - 1].mana = 600;
        } else {
            g.entities.vehicle_mut(s).unwrap().ammo = 90;
        }
    }
    let mana0: Vec<u32> = g.players.iter().map(|p| p.mana).collect();
    run_until(&mut g, 3000, |g| {
        [s1, s2]
            .iter()
            .all(|&s| g.entities.get(s).is_none_or(|e| !e.alive || e.health < 250))
    })
    .expect("both warships hit");
    for (p, s) in [(1u8, s1), (2, s2)] {
        if g.tribe_of(p) == 1 {
            assert!(
                g.players[p as usize - 1].mana < mana0[p as usize - 1],
                "Viking shots cost mana"
            );
        } else {
            assert!(vehicle(&g, s).ammo < 90);
        }
    }
    // the fight ends with a sunk ship
    run_until(&mut g, 20_000, |g| {
        [s1, s2]
            .iter()
            .any(|&s| g.entities.get(s).is_none_or(|e| !e.alive))
    })
    .expect("a warship sank");
    let kills: u32 = (1..=2u8)
        .map(|p| g.vehicle_stats(p).kills.iter().sum::<u32>())
        .sum();
    assert_eq!(kills, 1);
}

/// A script's ship needs open water on the very cell it names; idle ships keep
/// ten cells between them.
#[test]
fn idle_ships_drift_apart() {
    let Some(mut g) = game("Map/Campaign/viking02.map") else { return };
    g.ensure_water();
    let start = g.players[0].start;
    let mut all: Vec<Pos> = (0..g.world.cells()).map(|i| g.world.pos(i)).collect();
    all.sort_by_key(|c| c.dist(start));
    let cells = || all.iter().copied();
    let shore = cells().find(|&c| g.is_water(c) && g.ship_nav(c) != 1).expect("shallow water");
    let open = |c: Pos| Spiral::get().up_to(12).iter().all(|e| g.ship_nav(c.offset(e.dx as i32, e.dy as i32)) == 1);
    let a = cells().find(|&c| open(c) && open(c.offset(14, 0))).expect("open water");
    assert!(!g.vehicle_fits_at(vt::FERRY, shore));
    assert!(!g.vehicle_fits_at(vt::FERRY, start));
    assert!(g.vehicle_fits_at(vt::FERRY, a));
    let near = g.add_vehicle(1, vt::FERRY, a, -1).unwrap();
    assert!(!g.vehicle_fits_at(vt::FERRY, a), "there is a ship already");
    let far = g.add_vehicle(1, vt::FERRY, a.offset(14, 0), -1).unwrap();
    let at = |g: &Game, s| g.entities.get(s).unwrap().pos;
    run(&mut g, 300);
    assert_eq!((at(&g, near), at(&g, far)), (a, a.offset(14, 0)), "far enough apart");
    let new = g.add_vehicle(1, vt::FERRY, a.offset(3, 0), -1).unwrap();
    run(&mut g, 600);
    let ships = [near, far, new].map(|s| at(&g, s));
    for (i, x) in ships.iter().enumerate() {
        for y in &ships[i + 1..] {
            assert!(x.dist(*y) >= 9, "{ships:?}");
        }
    }
}

/// The ship water map is kept up to date incrementally (only cells whose
/// ground changed are re-checked): after a game full of roads, levelling and
/// footprints it equals a fresh full-map rebuild.
#[test]
fn water_map_incremental() {
    let Some(d) = install::find() else { return };
    let path = d.join("Map/User/CM_Pagodeninsel_Viking.map");
    let Ok(map) = MapFile::open(&path) else { return };
    let mut g = Game::from_map_path(&map, &path, rules()).unwrap();
    assert!(!g.veh.ids.is_empty(), "the map starts with ships");
    let v0 = g.world.ground_version;
    run(&mut g, 1500);
    assert!(g.world.ground_version > v0, "the ground changed");
    g.ensure_water();
    let kept = g.veh.water.as_ref().unwrap().nav.clone();
    g.veh.water = None;
    g.ensure_water();
    assert!(kept == g.veh.water.as_ref().unwrap().nav, "incremental water map differs");
}

/// turns go through the 16 sub-directions, one per tick.
#[test]
fn vehicle_turn_sub_directions() {
    use wusel_game::vehicle::Vehicle;
    let mut v = Vehicle::new(wusel_game::vehicle::vt::FERRY);
    v.dir = 0;
    // E → SE: one intermediate sub-direction, one tick
    assert_eq!(v.turn_to(1, 100), 1);
    assert_eq!(v.turn_sub_at(100), Some(1));
    assert_eq!(v.turn_sub_at(101), None);
    // SE → SW through south: 3 ticks, subs 3, 4, 5
    assert_eq!(v.turn_to(2, 200), 3);
    let subs: Vec<_> = (200..204).map(|t| v.turn_sub_at(t)).collect();
    assert_eq!(subs, [Some(3), Some(4), Some(5), None]);
    // SW → SE (δ = −1): counter-clockwise, 5, 4, 3
    assert_eq!(v.turn_to(1, 300), 3);
    assert_eq!(v.turn_sub_at(300), Some(5));
    assert_eq!(v.turn_sub_at(302), Some(3));
    // E → W (δ = +3): clockwise, 7 ticks
    v.dir = 0;
    assert_eq!(v.turn_to(3, 0), 7);
    assert_eq!(v.turn_sub_at(0), Some(1));
    // W → E (δ = −3): counter-clockwise from 8 down
    assert_eq!(v.turn_to(0, 10), 7);
    assert_eq!(v.turn_sub_at(10), Some(7));
    assert_eq!(v.turn_to(0, 20), 0);
}

/// Foundation-cart morph: an ordinary cart on own land is refused while
/// goods are missing, then morphs, its pioneers, carriers and the 14 goods
/// come aboard, it may drive and found a settlement.
#[test]
fn cart_morphs_into_foundation_cart_and_loads() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let c = wheeler_cell(&g, start.offset(6, 6));
    let cart = g.add_vehicle(1, vt::CART, c, -1).unwrap();
    run(&mut g, 20);
    // count what the start already offers; the check needs 4 boards, 8 stones, 2 hammers
    let eco = g.eco_of(c);
    for (good, n) in [("BOARD", 4u32), ("STONE", 8), ("HAMMER", 2)] {
        let have = g.eco_goods(eco, gd(good));
        if have < n {
            give(&mut g, 1, start, gd(good), n - have);
        }
    }
    assert!(g.foundation_morph_check(cart).is_ok(), "{:?}", g.foundation_morph_check(cart));
    // a foreign player cannot morph it
    cmd(&mut g, 2, Command::MorphFoundationCart { id: cart });
    assert!(!vehicle(&g, cart).foundation);
    let sector = g.tiling().sector(&g.world, c);
    let cells: Vec<Pos> = Spiral::get()
        .up_to(20)
        .iter()
        .map(|e| start.offset(e.dx as i32 - 6, e.dy as i32 + 2))
        .filter(|&p| {
            g.world.inside(p) && g.world.free(p) && g.tiling().sector(&g.world, p) == sector
        })
        .take(8)
        .collect();
    for p in cells {
        g.spawn_settler(1, 47, p).expect("pioneer");
    }
    cmd(&mut g, 1, Command::MorphFoundationCart { id: cart });
    assert!(vehicle(&g, cart).foundation);
    assert!(!g.foundation_loaded(cart));
    // a move order is parked while loading
    let to = wheeler_cell(&g, c.offset(10, 0));
    cmd(&mut g, 1, Command::MoveVehicles { player: 1, ids: vec![cart], to });
    run(&mut g, 40);
    assert_eq!(g.entities.get(cart).unwrap().pos, c, "loading cart stays");
    let t = run_until(&mut g, 6000, |g| g.foundation_loaded(cart)).unwrap_or_else(|| {
        panic!(
            "not loaded: cargo {:?}, aboard {}",
            vehicle(&g, cart).cargo,
            vehicle(&g, cart).passengers.len()
        )
    });
    eprintln!("foundation cart loaded after {t} ticks");
    let goods: u32 = vehicle(&g, cart).cargo.iter().map(|c| c.1 as u32).sum();
    assert_eq!(goods, 14);
    run_until(&mut g, 3000, |g| g.entities.get(cart).unwrap().pos.dist(to) <= 2)
        .expect("loaded cart drives to its parked goal");
    // pioneers and (eventually) the 2 carriers are aboard
    run_until(&mut g, 2000, |g| vehicle(g, cart).passengers.len() >= 10);
    assert!(vehicle(&g, cart).passengers.len() >= 8);
    // founding on own land works too (the land test only counts free own/unowned cells)
    if g.can_found(cart) {
        cmd(&mut g, 1, Command::FoundSettlement { id: cart });
        assert!(g.entities.get(cart).is_none_or(|e| !e.alive));
    }
}

/// The morph is refused (with a warning event) while the eco-sector lacks goods.
#[test]
fn cart_morph_needs_goods() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let c = wheeler_cell(&g, start.offset(6, 6));
    let cart = g.add_vehicle(1, vt::CART, c, -1).unwrap();
    let eco = g.eco_of(c);
    for (good, n) in [("BOARD", 4u32), ("STONE", 8)] {
        let have = g.eco_goods(eco, gd(good));
        if have < n {
            give(&mut g, 1, start, gd(good), n - have);
        }
    }
    // every hammer of the sector promised elsewhere
    let hammers: Vec<Id> = g
        .entities
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Pile(p) if p.good == gd("HAMMER")))
        .map(|e| e.id)
        .collect();
    for h in hammers {
        let p = g.entities.pile_mut(h).unwrap();
        p.leaving = p.amount;
    }
    assert_eq!(g.foundation_morph_check(cart), Err(Some(gd("HAMMER"))));
    g.step(&[(1, Command::MorphFoundationCart { id: cart })]);
    assert!(!vehicle(&g, cart).foundation);
}

/// Makes land under water, or water land again.
fn flood(g: &mut Game, cells: &[Pos], wet: bool) {
    use wusel_game::world::{flag, ground};
    for &c in cells {
        let i = g.world.idx(c);
        g.world.deco[i] = 0;
        g.world.ground[i] = if wet { 0 } else { 0x10 };
        if wet {
            g.world.flags[i] |= flag::BLOCKED;
        } else {
            g.world.flags[i] &= !flag::BLOCKED;
        }
        assert_eq!(ground::is_water(g.world.ground[i]), wet);
    }
    g.world.ground_dirty = None;
    g.world.ground_version += 1;
    g.ensure_water();
}

/// Cells within `r` of the straight line from `a` to `b`.
fn strip(g: &Game, a: Pos, b: Pos, r: usize) -> Vec<Pos> {
    let n = a.dist(b).max(1);
    let mut out = BTreeSet::new();
    for i in 0..=n {
        let c = Pos::new(a.x + (b.x - a.x) * i / n, a.y + (b.y - a.y) * i / n);
        let near = Spiral::get().up_to(r).iter().map(|e| c.offset(e.dx as i32, e.dy as i32));
        out.extend(near.filter(|&c| g.world.inside(c)).map(|c| (c.y, c.x)));
    }
    out.into_iter().map(|(y, x)| Pos::new(x, y)).collect()
}

/// Two ports of player 1, each at its own pond, with somebody at work in them.
struct Ponds {
    g: Game,
    ports: [Id; 2],
    /// Between the ponds: under water they are one.
    canal: Vec<Pos>,
}

fn two_ponds() -> Option<Ponds> {
    let mut g = game("Map/Campaign/roman01.map")?;
    let port = bt("PORTA");
    let info = g.building_info(g.players[0].tribe, port).expect("a port");
    // far from everybody: nobody minds the water
    let (w, h) = (g.world.w as i32, g.world.h as i32);
    let around: Vec<Pos> = g.players.iter().map(|p| p.start).collect();
    let free = |p: Pos| {
        Spiral::get().up_to(16).iter().map(|e| p.offset(e.dx as i32, e.dy as i32)).all(|c| {
            g.world.inside(c) && g.world.map_obj[g.world.idx(c)] == 0 && !g.is_water(c)
        })
    };
    let mut all = (20..h - 50).step_by(4).flat_map(|y| (20..w - 70).step_by(4).map(move |x| Pos::new(x, y)));
    let room = [(0, 0), (40, 0), (0, 20), (20, 24), (40, 20)];
    let a = all
        .find(|&p| room.iter().all(|&(dx, dy)| free(p.offset(dx, dy))) && around.iter().all(|s| s.dist(p) > 40))
        .expect("room for two ponds");
    let at = [a, a.offset(40, 0)];
    let berths = at.map(|p| p.offset(info.working_pos.0.into(), info.working_pos.1.into()));
    for c in berths {
        let pond = strip(&g, c, c, 9);
        flood(&mut g, &pond, true);
    }
    let ports = at.map(|p| g.place_finished_building(1, port, p).expect("a port"));
    g.ensure_water();
    let ponds: BTreeSet<(i32, i32)> = berths.iter().flat_map(|&c| strip(&g, c, c, 9)).map(|c| (c.x, c.y)).collect();
    // (round their basins, where no ship goes)
    let bends = berths.map(|c| c.offset(0, 14));
    let legs = [(berths[0], bends[0]), (bends[0], bends[1]), (bends[1], berths[1])];
    let canal: BTreeSet<(i32, i32)> = legs.iter().flat_map(|&(p, q)| strip(&g, p, q, 5)).map(|c| (c.x, c.y)).collect();
    let canal: Vec<Pos> = canal.difference(&ponds).map(|&(x, y)| Pos::new(x, y)).collect();
    for p in ports {
        let b = g.entities.building_mut(p).unwrap();
        (b.working, b.worker_inside) = (true, true);
    }
    Some(Ponds { g, ports, canal })
}

/// How much of `good` the first player has in piles and on ships, with what lies on the shore and
/// is nobody's.
fn all_of(g: &Game, good: u8) -> u32 {
    (g.entities.iter())
        .filter(|e| e.alive && e.owner < 2)
        .map(|e| match &e.kind {
            Kind::Pile(p) if p.good == good => u32::from(p.amount),
            Kind::Vehicle(v) => v.goods.iter().filter(|x| x.0 == good).map(|x| u32::from(x.1)).sum(),
            _ => 0,
        })
        .sum()
}

/// Where the goods of a port or market place lie, and how many of `good`.
fn lying(g: &Game, b: Id, good: u8) -> u32 {
    let piles = &g.entities.building(b).unwrap().piles;
    piles.iter().filter_map(|&p| g.entities.pile(p)).filter(|p| p.good == good).map(|p| u32::from(p.amount)).sum()
}

/// A port on another water cannot be chosen, and the game says why; with a way there it can.
#[test]
fn ports_on_two_waters() {
    use wusel_game::trade::NoTrade;
    let Some(Ponds { mut g, ports: [a, b], canal }) = two_ponds() else { return };
    let (da, db) = (g.dock_of(a).unwrap(), g.dock_of(b).unwrap());
    assert!(g.ship_nav(da) > 0 && g.ship_nav(db) > 0 && g.sea(da) != g.sea(db));
    assert_eq!(g.no_trade(a, b), Some(NoTrade::Water));
    assert_eq!(g.no_trade(a, a), Some(NoTrade::Building));
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    assert_eq!(g.trade_target(a), 0);
    flood(&mut g, &canal, true);
    assert_eq!(g.sea(da), g.sea(db));
    assert_eq!(g.no_trade(a, b), None);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    assert_eq!(g.trade_target(a), b);
}

/// The way to a port chosen before is gone: a ship with goods turns back, the others are not
/// even loaded. Nothing gets lost.
#[test]
fn a_port_that_ships_no_longer_reach() {
    use wusel_game::trade::{ALWAYS, leg};
    use wusel_game::vehicle::Order;
    let Some(Ponds { mut g, ports: [a, b], canal }) = two_ponds() else { return };
    flood(&mut g, &canal, true);
    // (of these there are none on the map: nobody brings more of them)
    let bars = gd("GOLDBAR");
    assert_eq!(all_of(&g, bars), 0);
    let dock = g.dock_of(a).unwrap();
    let ship = g.add_vehicle(1, vt::TRANSPORT, dock, 0).expect("a ship");
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: bars, count: ALWAYS });
    let store = |g: &mut Game| {
        let slot = g.entities.building(a).unwrap().piles.iter().copied().find(|&p| g.entities.pile(p).is_some_and(|s| s.good == 0));
        let s = g.entities.pile_mut(slot.expect("a free slot")).unwrap();
        (s.good, s.amount) = (bars, 8);
    };
    store(&mut g);
    store(&mut g);
    let phase = |g: &Game| match &vehicle(g, ship).order {
        Order::Trade(r) => Some(r.phase),
        _ => None,
    };
    run_until(&mut g, 4000, |g| phase(g) == Some(leg::TO_TARGET)).expect("it leaves with the gold");
    let all = all_of(&g, bars);
    assert!(all == 16 && !vehicle(&g, ship).goods.is_empty());
    // the canal silts up before the ship is there
    run_until(&mut g, 60, |g| g.entities.get(ship).unwrap().pos != dock).expect("on its way");
    flood(&mut g, &canal, false);
    let at = g.entities.get(ship).unwrap().pos;
    assert!(g.sea(at) != 0 && g.sea(at) == g.sea(dock), "still in the pond, {at:?}");
    run_until(&mut g, 6000, |g| vehicle(g, ship).goods.is_empty()).expect("it unloads somewhere");
    assert_eq!((lying(&g, a, bars), all_of(&g, bars)), (16, all), "at home");
    // new ones wait: nobody sets out with them again and again
    store(&mut g);
    for _ in 0..4000 {
        g.step(&[]);
        assert!(vehicle(&g, ship).goods.is_empty(), "nothing is loaded for a port nobody reaches");
    }
    assert_eq!((g.trade_target(a), lying(&g, a, bars), all_of(&g, bars)), (b, 24, all + 8));
    // and leave when there is a way again
    flood(&mut g, &canal, true);
    run_until(&mut g, 12_000, |g| lying(g, b, bars) >= 8).expect("there they are");
}

/// Two market places that send to each other without end, with so many donkeys: how often
/// goods came to the first and to the second, in the first and the second half of the time.
fn both_ways(option: bool, donkeys: usize, goods: [&[&str]; 2]) -> Option<[[u32; 2]; 2]> {
    use wusel_game::trade::ALWAYS;
    use wusel_game::vehicle::VehEvent;
    let mut g = game("Map/Campaign/roman01.map")?;
    g.tweaks.trade_both_ways = option;
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(14, 10), 40).expect("market B");
    for (from, to, goods) in [(a, b, goods[0]), (b, a, goods[1])] {
        cmd(&mut g, 1, Command::SetTradeTarget { id: from, target: to });
        for &good in goods {
            give(&mut g, 1, ap, gd(good), 24);
            cmd(&mut g, 1, Command::SetTradeOrder { id: from, good: gd(good), count: ALWAYS });
        }
    }
    for _ in 0..donkeys {
        let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
        g.spawn_settler(1, 60, p);
    }
    let mut came = [[0; 2]; 2];
    for half in &mut came {
        for _ in 0..12_000 {
            g.step(&[]);
            for e in &g.veh.events {
                if let VehEvent::TradeArrived { building, .. } = *e {
                    half[usize::from(building == b)] += 1;
                }
            }
        }
    }
    Some(came)
}

/// In the original a place calls nobody while others bring it something, so one direction can
/// stand still for ever. With the option both go on.
#[test]
fn two_market_places_send_to_each_other() {
    let goods: [&[&str]; 2] = [&["BOARD"], &["STONE"]];
    for donkeys in [1, 6] {
        let (Some(original), Some(both)) = (both_ways(false, donkeys, goods), both_ways(true, donkeys, goods)) else { return };
        eprintln!("{donkeys} donkeys, came to A and B: original {original:?}, both ways {both:?}");
        // a single donkey only ever serves one direction for a long time there (which one, and
        // when that changes, is chance)
        if donkeys == 1 {
            assert!(original.iter().any(|h| h[0].min(h[1]) * 5 < h[0].max(h[1])), "as in the original: {original:?}");
        }
        for half in both {
            assert!(half.iter().all(|&n| n > 0), "{donkeys} donkeys: {both:?}");
            assert!(half[0] * 3 >= half[1] && half[1] * 3 >= half[0], "about as many: {both:?}");
        }
    }
}

/// Three places of a market place hold two boards each, and more lie around it: how many are there a
/// while later, with nobody to take them away.
fn begun_places(option: bool) -> Option<u32> {
    let mut g = game("Map/Campaign/roman01.map")?;
    g.tweaks.trade_both_ways = option;
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(14, 10), 40).expect("market B");
    let board = gd("BOARD");
    give(&mut g, 1, ap, board, 48);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: board, count: wusel_game::trade::ALWAYS });
    run_until(&mut g, 20_000, |g| lying(g, a, board) == 24).expect("three full places");
    for p in g.entities.building(a).unwrap().piles.clone() {
        if let Some(s) = g.entities.pile_mut(p).filter(|s| s.good == board) {
            s.amount = 2;
        }
    }
    run(&mut g, 6_000);
    Some(lying(&g, a, board))
}

/// In the original a good that has three places gets no more of it before one of them is empty. When
/// the other place has no room either, nothing moves any more. With the option they are filled up.
#[test]
fn begun_places_are_filled_up() {
    let (Some(original), Some(filled)) = (begun_places(false), begun_places(true)) else { return };
    assert_eq!((original, filled), (6, 24));
}

/// Two places full of what is to leave have no room for what the other sends.
#[test]
fn full_market_places_do_not_block_each_other() {
    let goods: [&[&str]; 2] = [&["BOARD", "LOG", "COAL"], &["STONE", "IRONORE", "GOLDORE"]];
    let (Some(original), Some(both)) = (both_ways(false, 6, goods), both_ways(true, 6, goods)) else { return };
    eprintln!("three goods each, came to A and B: original {original:?}, both ways {both:?}");
    assert_eq!(original, [[0; 2]; 2], "as in the original, both wait for ever");
    for half in both {
        assert!(half.iter().all(|&n| n > 0), "{both:?}");
    }
}

/// A market place gets eight piles of stones that nobody needs, then boards are to come. Slots with
/// stones for export at once at most, boards that came, stones beside the place in the end, and
/// whether all goods are still there.
fn a_full_market(repairs: bool) -> Option<(usize, u32, u32, bool)> {
    let mut g = game("Map/Campaign/roman01.map")?;
    g.tweaks.small_repairs = repairs;
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(24, 16), 40).expect("market B");
    let bp = g.entities.get(b).unwrap().pos;
    let (stone, board) = (gd("STONE"), gd("BOARD"));
    let piles = |g: &Game| g.entities.building(a).unwrap().piles.iter().filter(|&&p| g.entities.pile(p).is_some_and(|p| p.good == stone)).count();
    give(&mut g, 1, ap, stone, 64);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: stone, count: 64 });
    for _ in 0..6 {
        let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
        g.spawn_settler(1, 60, p);
    }
    let mut most = 0;
    run_until(&mut g, 40_000, |g| {
        most = most.max(piles(g));
        lying(g, b, stone) == 64
    })
    .expect("all stones are there");
    give(&mut g, 1, ap, board, 24);
    let all = all_of(&g, stone);
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: board, count: 24 });
    // (some of what comes is fetched from there again)
    let (mut came, mut before) = (0, 0);
    for _ in 0..25_000 {
        g.step(&[]);
        let now = lying(&g, b, board);
        came += now.saturating_sub(before);
        before = now;
        if came == 24 {
            break;
        }
    }
    let left = (lying(&g, a, board), g.veh.trade[&a].leave[usize::from(board)], g.veh.trade[&a].orders[usize::from(board)]);
    eprintln!("room {repairs}: {came} boards came, {before} lie there; at the first place {left:?}; stones {}", lying(&g, b, stone));
    let beside = |good: u8| -> u32 {
        (g.entities.iter().filter(|e| e.alive && e.pos.dist(bp) < 16))
            .filter_map(|e| g.entities.pile(e.id).filter(|p| p.role == wusel_game::entity::PileRole::Anywhere && p.good == good))
            .map(|p| u32::from(p.amount))
            .sum()
    };
    eprintln!("beside the second place: {} stones, {} boards; boards in all: {}", beside(stone), beside(board), all_of(&g, board));
    let beside = beside(stone);
    // (somebody may carry some)
    let kept = all_of(&g, stone) + 8 >= all;
    Some((most, came, beside, kept))
}

/// Boards are on their way to another market place when they are called back: how many lie there,
/// how many at home and how many are left in all, a long time later.
fn called_back(option: bool) -> Option<[u32; 3]> {
    let mut g = game("Map/Campaign/roman01.map")?;
    g.tweaks.trade_both_ways = option;
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(24, 16), 40).expect("market B");
    let board = gd("BOARD");
    give(&mut g, 1, ap, board, 8);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: board, count: 8 });
    for _ in 0..4 {
        let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
        g.spawn_settler(1, 60, p);
    }
    // (somebody has loaded and is on the way)
    let loaded = |g: &Game| g.veh.couriers.values().any(|c| matches!(c, wusel_game::trade::Courier::Trade { load, phase: wusel_game::trade::leg::TO_TARGET, .. } if !load.is_empty()));
    run_until(&mut g, 20_000, |g| loaded(g)).expect("a donkey sets out");
    let all = all_of(&g, board);
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: board, count: 0 });
    assert_eq!(g.trade_under_way(a) > 0, option);
    cmd(&mut g, 1, Command::CallBack { id: a });
    assert_eq!(g.trade_under_way(a), 0);
    run(&mut g, 6_000);
    let left = all_of(&g, board);
    // (then somebody carried some, who are not counted)
    assert!(left >= all, "{left} of {all} boards are left");
    Some([lying(&g, b, board), lying(&g, a, board), left])
}

#[test]
fn traders_can_be_called_back() {
    let (Some(original), Some(back)) = (called_back(false), called_back(true)) else { return };
    eprintln!("boards there, at home, in all: original {original:?}, called back {back:?}");
    assert!(original[0] > 0, "they go on");
    assert_eq!(back[0], 0, "nothing arrives");
    assert!(back[2] >= original[2], "nothing is lost");
}

/// Whoever waits at a market place for more goods sets out with what he has.
#[test]
fn a_waiting_trader_can_be_sent_off() {
    use wusel_game::trade::{ALWAYS, Courier, leg};
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    g.tweaks.trade_both_ways = true;
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(24, 16), 40).expect("market B");
    let board = gd("BOARD");
    let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
    let donkey = g.spawn_settler(1, 60, p).expect("a donkey");
    give(&mut g, 1, ap, board, 24);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: board, count: ALWAYS });
    let on_him = |g: &Game| match g.veh.couriers.get(&donkey) {
        Some(Courier::Trade { phase, load, .. }) => (*phase, load.iter().map(|x| u32::from(x.1)).sum::<u32>()),
        _ => (leg::HOME, 0),
    };
    run_until(&mut g, 10_000, |g| g.trade_loaded_so_far(a).is_some()).expect("somebody waits there with a part of his load");
    let (has, room) = g.trade_loaded_so_far(a).unwrap();
    assert!((1..room).contains(&has) && on_him(&g) == (leg::LOADING, has), "{has} of {room}");
    // (without the option it does nothing)
    g.tweaks.trade_both_ways = false;
    g.step(&[(1, Command::SendOff { id: a })]);
    assert_eq!((on_him(&g).0, g.trade_loaded_so_far(a)), (leg::LOADING, None));
    g.tweaks.trade_both_ways = true;
    let has = on_him(&g).1;
    g.step(&[(1, Command::SendOff { id: a })]);
    let now = on_him(&g);
    assert!(now.0 == leg::TO_TARGET && now.1 >= has && g.trade_loaded_so_far(a).is_none(), "{now:?} instead of {has}");
    eprintln!("sent off with {} of {room}", now.1);
    run_until(&mut g, 10_000, |g| lying(g, b, board) >= now.1).expect("they come there");
}

/// A market place shall send eight trunks, and a sawmill next to it wants them, too: how many the
/// market gets in a minute, of eight that lie there.
fn trunks_for_trade(trade_first: bool, count: u8) -> Option<u32> {
    let mut g = game("Map/Campaign/roman01.map")?;
    g.tweaks.trade_first = trade_first;
    let start = g.players[0].start;
    let a = place_near(&mut g, 1, bt("MARKETPLACE"), start, 40).expect("market A");
    let ap = g.entities.get(a).unwrap().pos;
    let b = place_near(&mut g, 1, bt("MARKETPLACE"), ap.offset(24, 16), 40).expect("market B");
    place_near(&mut g, 1, bt("SAWMILL"), ap, 30).expect("sawmill");
    run(&mut g, 1_500);
    let log = gd("LOG");
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: log, count });
    run(&mut g, 60);
    give(&mut g, 1, ap, log, 8);
    let (mut came, mut before) = (0, 0);
    for _ in 0..1_000 {
        g.step(&[]);
        let now = lying(&g, a, log);
        came += now.saturating_sub(before);
        before = now;
    }
    Some(came)
}

#[test]
fn goods_for_trade_go_first() {
    let all = [(false, 8), (true, 8), (false, 100), (true, 100)].map(|(first, count)| trunks_for_trade(first, count));
    let [Some(usual), Some(first), Some(endless), Some(endless_first)] = all else { return };
    eprintln!("trunks at the market: usual {usual}, first {first}; without end {endless}, {endless_first}");
    assert!(first > usual, "{first} instead of {usual}");
    assert_eq!(endless, endless_first, "what is sent without end waits");
}

/// In the original a market place full of what nobody needs takes in nothing else for ever, and one
/// good gets three of the eight places of the one that sends it.
#[test]
fn a_full_market_place_makes_room() {
    let (Some(original), Some(room)) = (a_full_market(false), a_full_market(true)) else { return };
    eprintln!("slots, boards that came, stones beside: original {original:?}, with room {room:?}");
    assert_eq!((original.1, original.2), (0, 0), "nothing comes any more");
    assert!(original.0 <= 3 && room.0 > 3, "{} and {} slots", original.0, room.0);
    assert!((16..=24).contains(&room.1), "{} of 24 boards came", room.1);
    assert!((8..=24).contains(&room.2), "{} stones beside it", room.2);
    assert!(original.3 && room.3, "nothing is lost");
}

/// `trade.outside` for a match that has begun.
fn outside(g: &mut Game) {
    let changes = wusel_stats::Changes([("trade.outside".to_owned(), 1)].into());
    g.rules = Some(std::sync::Arc::new(rules().with_changes(&changes)));
}

/// Units of `good` that lie on the ground up to `r` cells from `at`.
fn on_the_ground(g: &Game, at: Pos, r: i32, good: u8) -> u32 {
    let piles = g.entities.iter().filter(|e| e.alive && e.pos.dist(at) <= r);
    piles
        .filter_map(|e| match &e.kind {
            Kind::Pile(p) if p.good == good && p.role == PileRole::Anywhere => Some(u32::from(p.amount)),
            _ => None,
        })
        .sum()
}

/// Every slot of the trade building is full of coal.
fn fill(g: &mut Game, b: Id) {
    for p in g.entities.building(b).unwrap().piles.clone() {
        let s = g.entities.pile_mut(p).unwrap();
        if s.role == PileRole::Trade {
            (s.good, s.amount) = (gd("COAL"), 8);
        }
    }
}

/// A full market place gets nothing in the original. With the number, donkeys come all the same,
/// have a place of their own and put everything down there.
#[test]
fn donkeys_put_goods_down_beside_a_full_market_place() {
    use wusel_game::trade::{Courier, leg};
    let trade = |beside: bool| {
        let mut g = game("Map/Campaign/roman01.map")?;
        if beside {
            outside(&mut g);
        }
        let start = g.players[0].start;
        let bars = gd("GOLDBAR");
        let market = bt("MARKETPLACE");
        let a = place_near(&mut g, 1, market, start, 40).expect("market A");
        let ap = g.entities.get(a).unwrap().pos;
        let b = place_near(&mut g, 1, market, ap.offset(14, 10), 40).expect("market B");
        let bp = g.entities.get(b).unwrap().pos;
        fill(&mut g, b);
        give(&mut g, 1, ap, bars, 12);
        cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
        cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: bars, count: 10 });
        for _ in 0..2 {
            let p = g.free_cell_near(ap.offset(-3, 3)).unwrap();
            g.spawn_settler(1, 60, p);
        }
        let info = g.building_info(g.players[0].tribe, market).unwrap();
        let flag = bp.offset(info.flag.0, info.flag.1);
        let mut stood = None;
        run_until(&mut g, 8_000, |g| {
            for (&id, c) in &g.veh.couriers {
                if matches!(c, Courier::Trade { phase: leg::UNLOADING, .. }) {
                    stood = g.entities.get(id).map(|e| e.pos);
                }
            }
            g.trade_state(a).is_some_and(|t| t.leave[usize::from(bars)] == 0) && stood.is_some() && g.veh.couriers.is_empty()
        });
        Some((stood.map(|p| p.dist(flag.offset(-3, 0))), on_the_ground(&g, bp, 14, bars), lying(&g, b, bars)))
    };
    let Some(original) = trade(false) else { return };
    assert_eq!(original.0, None, "nobody sets out");
    let (stood, ground, inside) = trade(true).unwrap();
    assert!(stood.is_some_and(|d| d <= 1), "{stood:?} from his place, {ground} on the ground, {inside} inside");
    assert_eq!((ground, inside), (10, 0));
}

/// The same for ships and ports.
#[test]
fn ships_put_goods_down_beside_a_full_port() {
    let Some(Ponds { mut g, ports: [a, b], canal }) = two_ponds() else { return };
    outside(&mut g);
    flood(&mut g, &canal, true);
    let bars = gd("GOLDBAR");
    let dock = g.dock_of(a).unwrap();
    g.add_vehicle(1, vt::TRANSPORT, dock, 0).expect("a ship");
    fill(&mut g, b);
    cmd(&mut g, 1, Command::SetTradeTarget { id: a, target: b });
    cmd(&mut g, 1, Command::SetTradeOrder { id: a, good: bars, count: 8 });
    let slot = g.entities.building(a).unwrap().piles.iter().copied().find(|&p| g.entities.pile(p).is_some_and(|s| s.good == 0));
    let s = g.entities.pile_mut(slot.expect("a free slot")).unwrap();
    (s.good, s.amount) = (bars, 8);
    let at = g.entities.get(b).unwrap().pos;
    // (goods only lie on somebody's land)
    for c in Spiral::get().up_to(14).iter().map(|e| at.offset(e.dx as i32, e.dy as i32)) {
        let i = g.world.idx(c);
        g.world.owner[i] = 1;
    }
    g.rebuild_tiling();
    assert!(Spiral::get().up_to(14).iter().any(|e| g.eco_of(at.offset(e.dx as i32, e.dy as i32)) != 0), "own land");
    let all = |g: &Game| on_the_ground(g, at, 20, bars);
    run_until(&mut g, 12_000, |g| all(g) == 8).unwrap_or_else(|| {
        let ships: Vec<_> = g.vehicles_of(1).into_iter().map(|v| (g.entities.get(v).unwrap().pos, vehicle(&g, v).order.clone(), vehicle(&g, v).goods.clone())).collect();
        panic!("{} beside the port at {at:?}, {} in the other, {} in all, {:?}, {ships:?}", all(&g), lying(&g, a, bars), all_of(&g, bars), g.trade_state(a))
    });
    assert_eq!(lying(&g, b, bars), 0);
}

/// A ferry that rests on the water too far away for anybody to step aboard keeps nobody waiting: they
/// go to the shore as units. If it comes to the shore somewhere else, those who wait go there.
#[test]
fn nobody_waits_for_a_ferry_out_of_reach() {
    let Some(mut g) = game("Map/Campaign/viking02.map") else {
        return;
    };
    g.ensure_water();
    let start = g.players[0].start;
    let home = g.tiling().sector(&g.world, start);
    let land = |g: &Game, f: Pos| {
        let dry = |c: &Pos| g.world.inside(*c) && !g.world.blocked(*c) && !g.is_water(*c) && g.tiling().sector(&g.world, *c) == home;
        Spiral::get().up_to(12).iter().map(|s| f.offset(s.dx as i32, s.dy as i32)).find(dry).map(|c| c.dist(f))
    };
    let at = |g: &Game, dist: i32, from: Pos| {
        let all = Spiral::get().up_to(74).iter().map(|s| from.offset(s.dx as i32, s.dy as i32));
        all.filter(|&f| g.world.inside(f) && g.ship_nav(f) != 0).find(|&f| land(g, f) == Some(dist)).expect("such a place")
    };
    let far = at(&g, 9, start);
    let ferry = g.add_vehicle(1, vt::FERRY, far, -1).unwrap();
    let ids: Vec<Id> = (0..5)
        .map(|_| {
            let p = g.free_cell_near(start).unwrap();
            let id = g.spawn_settler(1, 29, p).unwrap();
            g.make_unit(id);
            id
        })
        .collect();
    let units = |g: &Game| ids.iter().filter(|&&id| g.unit(id).is_some()).count();
    let board = Command::BoardFerry { player: 1, ferry, ids: ids.clone() };
    cmd(&mut g, 1, board.clone());
    assert_eq!(units(&g), 5);
    run(&mut g, 1500);
    assert!(units(&g) == 5 && g.ferry_load(ferry) == 0);
    assert!(ids.iter().all(|&id| g.entities.get(id).unwrap().pos.dist(far) < 16), "at the shore");

    // on its way to the shore it is boarded there, wherever that is
    let near = at(&g, 3, far.offset(20, 0));
    cmd(&mut g, 1, Command::MoveVehicles { player: 1, ids: vec![ferry], to: near });
    cmd(&mut g, 1, board);
    assert_eq!(units(&g), 0);
    run_until(&mut g, 4000, |g| units(g) + usize::from(g.ferry_load(ferry)) == 5).expect("nobody hangs between");
}

/// With the rule `seats_count` only as many go to a ferry out of reach as have a seat there, the
/// nearest, and [`Game::ride`] says who. In matches from before everybody goes.
#[test]
fn a_ferry_out_of_reach_calls_as_many_as_it_has_seats() {
    let Some(mut g) = game("Map/Campaign/viking02.map") else {
        return;
    };
    g.ensure_water();
    let start = g.players[0].start;
    let home = g.tiling().sector(&g.world, start);
    let round = |at: Pos, n: usize| Spiral::get().up_to(n).iter().map(move |s| at.offset(s.dx as i32, s.dy as i32));
    let shore = |f: Pos| {
        let dry = |c: &Pos| g.world.inside(*c) && !g.world.blocked(*c) && !g.is_water(*c) && g.tiling().sector(&g.world, *c) == home;
        round(f, 12).find(dry).map(|c| c.dist(f))
    };
    let far = round(start, 74).find(|&f| g.world.inside(f) && g.ship_nav(f) != 0 && shore(f) == Some(9)).expect("such a place");
    let ferry = g.add_vehicle(1, vt::FERRY, far, -1).unwrap();
    let ids: Vec<Id> = (0..40)
        .map(|_| {
            let p = g.free_cell_near(start).unwrap();
            let id = g.spawn_settler(1, 29, p).unwrap();
            g.make_unit(id);
            id
        })
        .collect();
    let board = Command::BoardFerry { player: 1, ferry, ids: ids.clone() };
    let goes = |g: &Game, id: Id| g.unit(id).is_some_and(|u| u.dest.is_some());
    let sent = |g: &Game| ids.iter().copied().filter(|&id| goes(g, id)).collect::<BTreeSet<Id>>();
    let mut old = g.clone();
    cmd(&mut old, 1, board.clone());
    assert_eq!(sent(&old).len(), 40, "as it was");

    g.tweaks.seats_count = true;
    let ride = g.ride(1, ferry, &ids).expect("an own ferry");
    assert_eq!((ride.seats, ride.free, ride.who.len()), (15, 15, 15));
    assert_eq!(g.ride(2, ferry, &ids), None, "another player's");
    // (the second order reaches the same ones)
    g.step(&[(1, board.clone()), (1, board)]);
    assert_eq!(sent(&g), ride.who.iter().copied().collect::<BTreeSet<Id>>());
    let d = |id: Id| g.entities.get(id).unwrap().pos.dist(far);
    let (nearest, others): (Vec<Id>, Vec<Id>) = ids.iter().partition(|&id| ride.who.contains(id));
    assert!(nearest.iter().map(|&id| d(id)).max() <= others.iter().map(|&id| d(id) + 1).min(), "the nearest");
    // a wheeled vehicle needs more room than one
    let near = g.free_cell_near(ids.iter().map(|&id| g.entities.get(id).unwrap().pos).min_by_key(|p| p.dist(far)).unwrap()).unwrap();
    let cart = g.add_vehicle(1, vt::CART, wheeler_cell(&g, near), -1).unwrap();
    let all: Vec<Id> = ids.iter().copied().chain([cart]).collect();
    let with = g.ride(1, ferry, &all).unwrap().who;
    assert!(with.len() <= 15 && (!with.contains(&cart) || with.len() < 15));
    // whoever drives there already is still one of those who come along, in a seat that is free for it
    let at = g.entities.get(cart).unwrap().pos;
    let uid = g.entities.get(ferry).unwrap().uid;
    g.entities.vehicle_mut(cart).unwrap().order = Order::Board { ferry, uid, at };
    let ride = g.ride(1, ferry, &[cart]).unwrap();
    assert_eq!((ride.free, ride.who), (15, vec![cart]));
    assert_eq!(g.ride(1, ferry, &[]).unwrap().free, 10, "for the others");
}

/// A map with two shores: the water of a landing at the land of the first player, that of a landing at
/// another land, and the numbers of both lands.
fn two_shores() -> Option<(Game, [Pos; 2], [u32; 2])> {
    for map in ["Map/Campaign/viking02.map", "Map/Campaign/roman01.map", "Map/Campaign/MCD2_viking1.map"] {
        let mut g = game(map)?;
        g.ensure_water();
        let start = g.players[0].start;
        let home = g.tiling().sector(&g.world, start);
        let Some((here, _)) = landing_near(&g, start, home, 70) else { continue };
        if let Some((there, land)) = other_landing(&g, here, home) {
            return Some((g, [here, there], [home, land]));
        }
    }
    panic!("no map with two shores");
}

/// A cell of a land near a place, where people can stand.
fn dry_near(g: &Game, at: Pos, land: u32) -> Pos {
    let mut near = Spiral::get().up_to(14).iter().map(|s| at.offset(s.dx as i32, s.dy as i32));
    near.find(|&c| g.world.inside(c) && !g.world.blocked(c) && !g.is_water(c) && g.tiling().sector(&g.world, c) == land).expect("land")
}

fn aboard(g: &Game, ferry: Id) -> Vec<Id> {
    vehicle(g, ferry).passengers.iter().map(|p| p.0).collect()
}

/// With the rule `unload_there` a ferry sails to the place it is told, lands and lets everybody out on
/// that land, with one order. Without the rule, and for anybody else, nothing happens.
#[test]
fn a_ferry_sails_to_where_it_lets_people_out() {
    let Some((mut g, [here, there], [_, land])) = two_shores() else {
        return;
    };
    let to = dry_near(&g, there, land);
    let ferry = g.add_vehicle(1, vt::FERRY, here, -1).unwrap();
    assert_eq!(g.add_settlers_to_ferry(ferry, 29, 5), 5);
    let all = aboard(&g, ferry);
    let order = |player: u8, ids: &[Id]| Command::UnloadAt { player, ids: ids.to_vec(), to };

    // (as in matches from before the rule)
    cmd(&mut g, 1, order(1, &[ferry]));
    assert_eq!(vehicle(&g, ferry).order, Order::None);
    g.tweaks.unload_there = true;
    cmd(&mut g, 2, order(2, &[ferry]));
    assert_eq!(vehicle(&g, ferry).order, Order::None, "another player's");

    let at = g.landing_for(ferry, to, &[]).expect("a landing there");
    cmd(&mut g, 1, order(1, &[ferry]));
    assert_eq!(vehicle(&g, ferry).order, Order::Unload { at, to });
    run_until(&mut g, 30_000, |g| vehicle(g, ferry).order == Order::None).expect("it arrives");
    assert!(aboard(&g, ferry).is_empty(), "everybody got off");
    for id in all {
        let at = g.entities.get(id).unwrap().pos;
        assert_eq!(g.tiling().sector(&g.world, at), land, "{id} on that land");
        assert!(g.unit(id).is_some(), "a unit again");
    }
    run(&mut g, 100);

    // somebody gets off where it lies, too, and an empty ferry stays there
    let lies = g.entities.get(ferry).unwrap().pos;
    cmd(&mut g, 1, order(1, &[ferry]));
    assert_eq!(vehicle(&g, ferry).order, Order::None, "nobody aboard");
    assert_eq!(g.add_settlers_to_ferry(ferry, 29, 1), 1);
    let last = aboard(&g, ferry)[0];
    cmd(&mut g, 1, order(1, &[ferry]));
    run_until(&mut g, 2_000, |g| aboard(g, ferry).is_empty()).expect("off again");
    assert_eq!(g.tiling().sector(&g.world, g.entities.get(last).unwrap().pos), land);
    assert!(g.entities.get(ferry).unwrap().pos.dist(lies) < 20);
}

/// Several ferries get a place each. The old order still lets people out at once, where the ferry is.
#[test]
fn ferries_land_side_by_side() {
    let Some((mut g, [here, there], [home, land])) = two_shores() else {
        return;
    };
    g.tweaks.unload_there = true;
    let to = dry_near(&g, there, land);
    let ferries: Vec<Id> = (0..3)
        .map(|_| {
            let mut near = Spiral::get().up_to(30).iter().map(|s| here.offset(s.dx as i32, s.dy as i32));
            let at = near.find(|&c| g.ship_nav(c) > 0 && g.sea(c) == g.sea(here) && g.veh.ids.keys().all(|&o| g.entities.get(o).unwrap().pos.dist(c) > 4));
            let id = g.add_vehicle(1, vt::FERRY, at.expect("water"), -1).unwrap();
            assert_eq!(g.add_settlers_to_ferry(id, 29, 3), 3);
            id
        })
        .collect();
    let all: Vec<Id> = ferries.iter().flat_map(|&f| aboard(&g, f)).collect();
    cmd(&mut g, 1, Command::UnloadAt { player: 1, ids: ferries.clone(), to });
    let goals = |g: &Game| {
        let goal = |&f: &Id| match vehicle(g, f).order {
            Order::Unload { at, .. } => Some(at),
            _ => None,
        };
        ferries.iter().filter_map(goal).collect::<BTreeSet<Pos>>()
    };
    assert_eq!(goals(&g).len(), 3, "a place for each");
    run_until(&mut g, 30_000, |g| ferries.iter().all(|&f| vehicle(g, f).order == Order::None)).expect("they arrive");
    let out = all.iter().filter(|&&id| g.on_map(id)).count();
    assert_eq!(out, 9, "everybody got off");
    assert!(all.iter().all(|&id| g.tiling().sector(&g.world, g.entities.get(id).unwrap().pos) == land));

    let mut h = two_shores().unwrap().0;
    h.tweaks.unload_there = true;
    let ferry = h.add_vehicle(1, vt::FERRY, here, -1).unwrap();
    assert_eq!(h.add_settlers_to_ferry(ferry, 29, 2), 2);
    let two = aboard(&h, ferry);
    cmd(&mut h, 1, Command::UnloadFerry { id: ferry });
    assert!(aboard(&h, ferry).is_empty());
    assert!(two.iter().all(|&id| h.tiling().sector(&h.world, h.entities.get(id).unwrap().pos) == home));
}

/// Where no ferry comes near no order is given, and one that is stopped or sent elsewhere on the way
/// keeps everybody aboard. If it sinks, nobody waits for it.
#[test]
fn a_ferry_that_does_not_land_keeps_its_people() {
    let Some((mut g, [here, there], [home, land])) = two_shores() else {
        return;
    };
    g.tweaks.unload_there = true;
    let to = dry_near(&g, there, land);
    let ferry = g.add_vehicle(1, vt::FERRY, here, -1).unwrap();
    assert_eq!(g.add_settlers_to_ferry(ferry, 29, 4), 4);
    let order = Command::UnloadAt { player: 1, ids: vec![ferry], to };

    let out = Pos::new(-5, -5);
    assert_eq!(g.landing_for(ferry, out, &[]), None, "outside");
    // (the middle of a land, as far from every shore as there is a place)
    let (w, h) = (g.world.w, g.world.h);
    let inland = (0..h).step_by(8).flat_map(|y| (0..w).step_by(8).map(move |x| Pos::new(x, y))).find(|&c| {
        let wet = |s: &wusel_game::grid::SpiralEntry| g.ship_nav(c.offset(s.dx as i32, s.dy as i32)) > 0;
        g.tiling().sector(&g.world, c) == home && !Spiral::get().up_to(66).iter().any(wet)
    });
    for to in [Some(out), inland].into_iter().flatten() {
        assert_eq!(g.landing_for(ferry, to, &[]), None);
        cmd(&mut g, 1, Command::UnloadAt { player: 1, ids: vec![ferry], to });
        assert_eq!((&vehicle(&g, ferry).order, g.ferry_load(ferry)), (&Order::None, 4));
    }

    let sails = |g: &mut Game| {
        cmd(g, 1, order.clone());
        run(g, 30);
        assert!(matches!(vehicle(g, ferry).order, Order::Unload { .. }), "on its way");
    };
    sails(&mut g);
    cmd(&mut g, 1, Command::StopVehicles { player: 1, ids: vec![ferry] });
    run(&mut g, 200);
    assert_eq!((&vehicle(&g, ferry).order, g.ferry_load(ferry)), (&Order::None, 4), "stopped");
    sails(&mut g);
    cmd(&mut g, 1, Command::MoveVehicles { player: 1, ids: vec![ferry], to: here });
    run_until(&mut g, 4_000, |g| vehicle(g, ferry).order == Order::None).expect("back");
    assert_eq!(g.ferry_load(ferry), 4, "sent back");
    sails(&mut g);
    assert_eq!(g.passengers_of(1, 29), 4);
    cmd(&mut g, 1, Command::DestroyVehicle { id: ferry });
    run(&mut g, 10);
    assert_eq!(g.passengers_of(1, 29), 0, "sunk");

    // one that gets no further than to the shore it came from lets nobody out there
    let dry = |c: Pos| !Spiral::get().up_to(16).iter().any(|s| g.ship_nav(c.offset(s.dx as i32, s.dy as i32)) > 0);
    let mut cells = (0..h).step_by(4).flat_map(|y| (0..w).step_by(4).map(move |x| Pos::new(x, y)));
    let at = cells.find(|&c| g.tiling().sector(&g.world, c) == home && dry(c)).expect("a place without water");
    let to = dry_near(&g, here, home);
    let ferry = g.add_vehicle(1, vt::FERRY, here, -1).unwrap();
    assert_eq!(g.add_settlers_to_ferry(ferry, 29, 4), 4);
    g.entities.vehicle_mut(ferry).unwrap().order = Order::Unload { at, to };
    run_until(&mut g, 30_000, |g| vehicle(g, ferry).order == Order::None).expect("it gives up");
    assert_eq!(g.ferry_load(ferry), 4, "everybody stays aboard");
}

/// To a ferry out of reach specialists go like the soldiers, and an own tower at that shore calls
/// nobody in.
#[test]
fn specialists_and_soldiers_go_to_a_ferry_out_of_reach() {
    use wusel_game::military::bt;
    use wusel_game::specialists::{GEOLOGIST, PIONEER};
    let Some(mut g) = game("Map/Campaign/viking02.map") else {
        return;
    };
    g.ensure_water();
    let start = g.players[0].start;
    let home = g.tiling().sector(&g.world, start);
    let round = |at: Pos, n: usize| Spiral::get().up_to(n).iter().map(move |s| at.offset(s.dx as i32, s.dy as i32));
    let shore = |g: &Game, f: Pos| {
        let dry = |c: &Pos| g.world.inside(*c) && !g.world.blocked(*c) && !g.is_water(*c) && g.tiling().sector(&g.world, *c) == home;
        round(f, 12).find(dry).filter(|c| c.dist(f) == 9)
    };
    // a place on the water with room for a tower beside its shore
    let mut found = None;
    for far in round(start, 74) {
        if !g.world.inside(far) || g.ship_nav(far) == 0 {
            continue;
        }
        let Some(to) = shore(&g, far) else { continue };
        let places: Vec<Pos> = round(to, 4).filter(|c| g.world.inside(*c)).collect();
        let tower = places.into_iter().find_map(|c| g.place_finished_building(1, bt::SMALL_TOWER, c));
        if let Some(tower) = tower {
            found = Some((far, tower));
            break;
        }
    }
    let (far, tower) = found.expect("a shore with room for a tower");
    let ferry = g.add_vehicle(1, vt::FERRY, far, -1).unwrap();
    let ids: Vec<Id> = [29, 29, PIONEER, PIONEER, GEOLOGIST]
        .into_iter()
        .map(|stype| {
            let p = g.free_cell_near(start).unwrap();
            let id = g.spawn_settler(1, stype, p).unwrap();
            if stype == 29 {
                g.make_unit(id);
            }
            id
        })
        .collect();
    cmd(&mut g, 1, Command::BoardFerry { player: 1, ferry, ids: ids.clone() });
    // (later on the empty tower asks for soldiers by itself, so only their order counts)
    let sent = |&id: &Id| g.unit(id).is_some_and(|u| u.building == 0 && u.dest.is_some_and(|d| d.dist(far) < 14));
    assert!(ids[..2].iter().all(sent), "sent into the tower {tower}");
    // (specialists begin their work there, so they are looked for on the way, too)
    let mut near: BTreeSet<Id> = BTreeSet::new();
    for _ in 0..1500 {
        run(&mut g, 1);
        near.extend(ids[2..].iter().filter(|&&id| g.entities.get(id).unwrap().pos.dist(far) < 18));
    }
    assert_eq!(near.len(), 3, "at the shore");
}

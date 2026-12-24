//! Military tests on real maps; they skip silently when the game data is
//! not installed.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Id, Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::{TowerOp, bt};
use std::sync::{Arc, OnceLock};

const ISSOS: &str = "Map/Multiplayer/Issos Brawl.map";

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| {
        Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())
    })
    .clone()
}

fn game(map: &str) -> Option<Game> {
    let d = install::find()?;
    let map = MapFile::open(&d.join(map)).ok()?;
    let mut g = Game::from_map(&map, rules()).unwrap();
    // These tests assume free-for-all; the maps' team setup 0 (used by
    // default) pairs e.g. Issos Brawl's players 1+2 vs 3+4.
    for (i, mp) in g.mil.players.iter_mut().enumerate() {
        mp.alliance = i as u8 + 1;
    }
    Some(g)
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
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

/// Create a unit of `stype` for `player` on the first free cell near `at`.
fn spawn(g: &mut Game, player: u8, stype: u16, at: Pos) -> Id {
    let p = g.free_cell_near(at).expect("free cell");
    let id = g.spawn_settler(player, stype, p).unwrap();
    g.make_unit(id);
    id
}

fn units_of(g: &Game, player: u8) -> Vec<Id> {
    g.mil
        .units
        .keys()
        .copied()
        .filter(|&id| g.unit(id).is_some() && g.entities.get(id).is_some_and(|e| e.owner == player))
        .collect()
}

fn free_units_of(g: &Game, player: u8) -> usize {
    units_of(g, player)
        .into_iter()
        .filter(|&id| g.unit(id).is_some_and(|u| !u.inside))
        .count()
}

fn towers_of(g: &Game, player: u8) -> Vec<Id> {
    g.mil
        .towers
        .keys()
        .copied()
        .filter(|&id| {
            g.entities
                .get(id)
                .is_some_and(|e| e.alive && e.owner == player)
        })
        .collect()
}

fn owned_cells(g: &Game, player: u8) -> usize {
    g.world.owner.iter().filter(|&&o| o == player).count()
}

/// An open cell (free, land, flat surroundings) near `p` in `p`'s sector.
fn open_cell(g: &Game, p: Pos) -> Pos {
    let sector = g.tiling().sector(&g.world, p);
    Spiral::get()
        .up_to(30)
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .find(|&c| {
            g.world.inside(c)
                && g.tiling().sector(&g.world, c) == sector
                && Spiral::get().up_to(3).iter().all(|e| {
                    let n = c.offset(e.dx as i32, e.dy as i32);
                    g.world.free(n) && g.world.flags[g.world.idx(n)] & 0x0A == 0
                })
        })
        .expect("open cell")
}

/// Remove all free units within `r` of `p` (isolates a test scenario).
fn clear_units_near(g: &mut Game, p: Pos, r: i32) {
    let ids: Vec<Id> = g
        .mil
        .units
        .keys()
        .copied()
        .filter(|&id| {
            g.unit(id).is_some_and(|u| !u.inside)
                && g.entities.get(id).is_some_and(|e| e.pos.dist(p) <= r)
        })
        .collect();
    for id in ids {
        g.remove_from_map(id);
    }
}

#[test]
fn map_towers_are_manned_and_claim_land() {
    let Some(g) = game(ISSOS) else { return };
    assert!(!g.mil.towers.is_empty());
    for (&id, t) in &g.mil.towers {
        let e = g.entities.get(id).unwrap();
        assert!(t.occupied, "tower {id} at {:?} occupied", e.pos);
        assert!(t.slots.iter().any(|&s| s != 0));
        assert_eq!(g.world.owner_at(e.pos), e.owner, "hotspot owned");
        // the door pseudo-settler stands on the door cell
        assert!(
            g.entities.get(t.door).is_some_and(|d| d.alive),
            "door of {id}"
        );
        assert!(g.world.flag(e.pos, wusel_game::world::flag::MILITARY));
    }
    for p in 1..=4 {
        assert!(owned_cells(&g, p) > 1000, "player {p} has land");
        assert!(!g.defeated(p));
    }
    // fighting strength: 4 players → base 96, plus material
    for p in 1..=4u8 {
        let m = &g.mil.players[p as usize - 1];
        assert!(m.offence >= 96 && m.offence <= 384, "offence {}", m.offence);
        assert!(m.defence >= 256);
    }
    // border stones exist on owned cells next to foreign land
    let borders = (0..g.world.cells()).filter(|&i| g.mil.border[i]).count();
    assert!(borders > 100);
}

/// Whose the land is at the start, the map says; its towers only hold it. (They used to
/// claim everything in reach, also the water and what the map gives to a neighbour.)
#[test]
fn towers_of_the_map_hold_what_it_gives_them() {
    for name in ["Map/Campaign/AO_maya2.map", "Map/Campaign/roman03.map", "Map/Singleplayer/Fortress.map"] {
        let Some(d) = install::find() else { return };
        let Ok(map) = MapFile::open(&d.join(name)) else { continue };
        let stored = wusel_game::world::World::from_map(&map).unwrap().owner;
        let g = Game::from_map(&map, rules()).unwrap();
        assert!(g.mil.towers.values().any(|t| t.occupied), "{name}");
        let moved = (0..stored.len()).filter(|&i| stored[i] != g.world.owner[i]).count();
        assert_eq!(moved, 0, "{name}");
        for (&id, _) in g.mil.towers.iter().filter(|(_, t)| t.occupied) {
            let e = g.entities.get(id).unwrap();
            assert!(g.land_is_held(e.pos), "{name}: tower at {:?}", e.pos);
        }
    }
}

#[test]
fn soldiers_fight_until_one_side_is_dead() {
    let Some(mut g) = game(ISSOS) else { return };
    // an open field near player 1's start, away from the towers
    let start = g.players[0].start;
    let a = open_cell(&g, start.offset(0, 0));
    let b = open_cell(&g, a.offset(8, 4));
    clear_units_near(&mut g, a, 40);
    let mut red = Vec::new();
    let mut blue = Vec::new();
    for _ in 0..4 {
        red.push(spawn(&mut g, 1, 29, a)); // swordsman L1
        blue.push(spawn(&mut g, 2, 31, b)); // swordsman L3
    }
    blue.push(spawn(&mut g, 2, 32, b)); // bowman L1
    let hp0: i32 = red.iter().map(|&i| g.entities.get(i).unwrap().health).sum();
    assert_eq!(hp0, 4 * 100);
    let alive = |g: &Game, ids: &[Id]| ids.iter().filter(|&&i| g.unit(i).is_some()).count();
    let t = run_until(&mut g, 3000, |g| {
        alive(g, &red) == 0 || alive(g, &blue) == 0
    });
    eprintln!(
        "fight ended after {t:?} ticks: red {} blue {}; kills {} / {}",
        alive(&g, &red),
        alive(&g, &blue),
        g.mil.players[0].kills,
        g.mil.players[1].kills
    );
    assert!(t.is_some(), "the fight ends");
    // stronger L3 swordsmen with a bowman win
    assert_eq!(alive(&g, &red), 0);
    assert!(alive(&g, &blue) > 0);
    // (blue may go on to storm player 1's nearby tower: guards count too)
    assert!(g.mil.players[1].kills >= 4);
    assert!(g.mil.players[0].losses >= 4);
}

/// A swordsman next to an archer: the ticks of the archer's first step and of
/// the swordsman's second one after a blow, and how far apart they are when the
/// archer has gone six steps.
fn archer_and_swordsman(retreat: bool) -> Option<(u32, i32)> {
    let mut g = game(ISSOS)?;
    g.tweaks.archers_retreat = retreat;
    let a = open_cell(&g, g.players[0].start);
    clear_units_near(&mut g, a, 40);
    let archer = spawn(&mut g, 2, 32, a);
    let sword = spawn(&mut g, 1, 31, a.offset(-7, 0));
    let mut at = g.entities.get(archer)?.pos;
    let (mut first, mut steps, mut gone) = (0, 0, 0);
    for t in 1..400 {
        g.step(&[]);
        let (e, s) = (g.entities.get(archer)?, g.entities.get(sword)?);
        if e.pos != at {
            (at, steps) = (e.pos, steps + 1);
            if first == 0 {
                first = t;
            }
            gone = gone.max(e.pos.dist(s.pos));
            if steps == 6 {
                return Some((first, gone));
            }
        }
    }
    None
}

#[test]
fn archers_leave_who_comes_too_close() {
    let (Some(original), Some(retreat)) = (archer_and_swordsman(false), archer_and_swordsman(true)) else { return };
    eprintln!("first step, widest gap: original {original:?}, retreat {retreat:?}");
    // he goes with the end of a shot (every 20 ticks), not at the next look
    // around 30 ticks after the last one
    assert_eq!((original.0 % 20, retreat.0 % 20), (2, 2));
    // the enemy comes from the left, and that is where the original's archers
    // always run to; the option's run away from him
    assert!(original.1 < retreat.1, "{original:?} {retreat:?}");
}

/// Soldiers and specialists with nothing to do keep a cell apart; one who stands alone stays.
#[test]
fn who_stands_about_steps_apart() {
    let Some(mut g) = game(ISSOS) else { return };
    let c = open_cell(&g, g.players[0].start.offset(12, 0));
    clear_units_near(&mut g, c, 12);
    for (first, second) in [(29, 29), (30, 47)] {
        let a = g.spawn_settler(1, first, c).unwrap();
        let b = g.spawn_settler(1, second, c.step(0)).unwrap();
        g.make_unit(a);
        if second == 29 {
            g.make_unit(b);
        }
        let at = |g: &Game, id: Id| g.entities.get(id).unwrap().pos;
        run_until(&mut g, 60, |g| at(g, a).dist(at(g, b)) == 2).expect("they step apart");
        run(&mut g, 20);
        let stand = (at(&g, a), at(&g, b));
        assert!(stand.0.dist(stand.1) >= 2, "{stand:?}");
        run(&mut g, 200);
        assert_eq!((at(&g, a), at(&g, b)), stand, "they stay");
        g.remove_from_map(a);
        g.remove_from_map(b);
    }
}

#[test]
fn soldiers_ignore_civilians() {
    let Some(mut g) = game(ISSOS) else { return };
    let start = g.players[0].start;
    let a = open_cell(&g, start);
    clear_units_near(&mut g, a, 40);
    // a player-1 swordsman next to player-2 carriers
    let s = spawn(&mut g, 1, 31, a);
    let civ: Vec<Id> = (0..3)
        .map(|_| {
            let p = g.free_cell_near(a).unwrap();
            g.spawn_settler(2, 1, p).unwrap()
        })
        .collect();
    run(&mut g, 400);
    assert!(g.unit(s).is_some());
    for c in civ {
        // never hit (they may flee from foreign land, or vanish when they cannot)
        if let Some(e) = g.entities.get(c).filter(|e| e.alive) {
            assert_eq!(e.health, 0, "civilian untouched");
        }
    }
    assert_eq!(g.mil.players[0].kills, 0);
}

#[test]
fn tower_is_captured_and_territory_changes() {
    let Some(mut g) = game(ISSOS) else { return };
    // player 4's lone tower in the north-west (one soldier)
    let target = *towers_of(&g, 4)
        .iter()
        .min_by_key(|&&t| {
            let e = g.entities.get(t).unwrap();
            e.pos.dist(Pos::new(134, 159))
        })
        .unwrap();
    let tpos = g.entities.get(target).unwrap().pos;
    let land4 = owned_cells(&g, 4);
    let land1 = owned_cells(&g, 1);
    let near = open_cell(&g, tpos.offset(6, 10));
    let army: Vec<Id> = (0..8).map(|_| spawn(&mut g, 1, 31, near)).collect();
    g.step(&[(
        1,
        Command::MoveUnits {
            player: 1,
            ids: army.clone(),
            to: tpos.offset(1, 4),
            flags: 0,
        },
    )]);
    let t = run_until(&mut g, 6000, |g| {
        g.entities.get(target).is_some_and(|e| e.owner == 1)
            && g.mil.towers.get(&target).is_some_and(|t| t.occupied)
    });
    eprintln!(
        "captured after {t:?}; units left {}; land p1 {land1} → {}, p4 {land4} → {}",
        free_units_of(&g, 1),
        owned_cells(&g, 1),
        owned_cells(&g, 4)
    );
    assert!(t.is_some(), "tower captured");
    assert_eq!(g.world.owner_at(tpos), 1);
    assert!(owned_cells(&g, 1) > land1 + 1000, "conqueror gains land");
    assert!(owned_cells(&g, 4) < land4, "loser loses land");
    assert_eq!(g.mil.players[0].towers_captured, 1);
    let tw = &g.mil.towers[&target];
    assert!(
        tw.slots
            .iter()
            .any(|&s| s != 0 && g.entities.get(s).unwrap().owner == 1)
    );
}

#[test]
fn barracks_produce_soldiers() {
    let Some(mut g) = game(ISSOS) else { return };
    let player = 1;
    let start = g.players[0].start;
    let at = Spiral::get()
        .up_to(40)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&p| g.check_build(player, bt::BARRACKS, p).is_some())
        .expect("barracks site");
    let b = g.place_finished_building(player, bt::BARRACKS, at).unwrap();
    // give carriers and weapons
    for _ in 0..12 {
        let p = g.free_cell_near(start).unwrap();
        g.spawn_settler(player, 1, p);
    }
    let piles = g.entities.building(b).unwrap().piles.clone();
    for p in piles {
        let pl = g.entities.pile_mut(p).unwrap();
        if pl.role == PileRole::Deliver {
            pl.amount = 8;
        }
    }
    let before = units_of(&g, player).len();
    // 2 L1 swordsmen, 1 L2 bowman (needs a gold bar), 1 squad leader
    for (slot, n) in [(0u8, 2i16), (4, 1), (9, 1)] {
        g.step(&[(
            player,
            Command::RecruitOrder {
                id: b,
                slot,
                delta: n,
            },
        )]);
    }
    let t = run_until(&mut g, 3000, |g| {
        g.mil.players[0].soldiers_produced >= 4
            && units_of(g, player)
                .iter()
                .all(|&u| g.unit(u).is_some_and(|x| x.recruit.is_none()))
    });
    let types: Vec<u16> = units_of(&g, player)
        .iter()
        .filter_map(|&u| g.entities.settler(u).map(|s| s.stype))
        .collect();
    eprintln!("recruited after {t:?}: {types:?}");
    assert!(t.is_some());
    assert_eq!(units_of(&g, player).len(), before + 4);
    assert_eq!(types.iter().filter(|&&s| s == 29).count() >= 2, true);
    assert!(types.contains(&33));
    assert!(types.contains(&44));
    assert_eq!(g.mil.players[0].recruit, [0; 10]);
    // goods were consumed: 2 swords + 1 bow + 1 sword for the leader, 1 + 3 gold
    let left = |g: &Game, good: u8| -> u8 {
        g.entities
            .building(b)
            .unwrap()
            .piles
            .iter()
            .filter_map(|&p| g.entities.pile(p))
            .filter(|p| p.good == good)
            .map(|p| p.amount)
            .sum()
    };
    assert_eq!(left(&g, 14), 8 - 4);
}

#[test]
fn soldiers_garrison_and_tower_wishes() {
    let Some(mut g) = game(ISSOS) else { return };
    // a tower with a free slot of kind k (0 swordsman, 1 bowman)
    let (tower, kind) = towers_of(&g, 1)
        .iter()
        .find_map(|&t| {
            let tw = &g.mil.towers[&t];
            (0..tw.slots.len())
                .find(|&i| tw.slots[i] == 0)
                .map(|i| (t, tw.top[i] as u8))
        })
        .unwrap();
    let tpos = g.entities.get(tower).unwrap().pos;
    let near = open_cell(&g, g.players[0].start);
    let s = spawn(&mut g, 1, if kind == 0 { 30 } else { 33 }, near);
    let before = g.tower_soldiers(tower).len();
    g.step(&[(
        1,
        Command::TowerCommand {
            id: tower,
            op: TowerOp::More { kind },
        },
    )]);
    let ok = run_until(&mut g, 3000, |g| g.tower_soldiers(tower).len() > before);
    assert!(ok.is_some(), "a soldier ordered into tower at {tpos:?}");
    let _ = s;
    assert_eq!(g.tower_soldiers(tower).len(), before + 1);
    // releasing all but one throws soldiers out (no enemy near)
    g.step(&[(
        1,
        Command::TowerCommand {
            id: tower,
            op: TowerOp::ReleaseAllButOne,
        },
    )]);
    run_until(&mut g, 2000, |g| g.tower_soldiers(tower).len() == 1);
    assert_eq!(g.tower_soldiers(tower).len(), 1);
}

#[test]
fn group_move_spreads_on_every_other_cell() {
    let Some(mut g) = game(ISSOS) else { return };
    let a = open_cell(&g, g.players[0].start);
    let ids: Vec<Id> = (0..7).map(|_| spawn(&mut g, 1, 29, a)).collect();
    let to = open_cell(&g, a.offset(-6, 6));
    let slots = g.group_slots(to, 7);
    assert_eq!(slots[0], to);
    for s in &slots[1..] {
        assert_eq!((s.x - to.x) % 2, 0);
        assert_eq!((s.y - to.y) % 2, 0);
    }
    g.step(&[(
        1,
        Command::MoveUnits {
            player: 1,
            ids: ids.clone(),
            to,
            flags: 4,
        },
    )]);
    run(&mut g, 600);
    let at: Vec<Pos> = ids
        .iter()
        .map(|&i| g.entities.get(i).unwrap().pos)
        .collect();
    let arrived = at
        .iter()
        .filter(|p| slots.iter().any(|s| s.dist(**p) <= 1))
        .count();
    assert!(arrived >= 6, "units at their slots: {at:?} vs {slots:?}");
}

/// Where somebody is drawn at the end of a tick, in fields.
fn drawn(g: &Game, id: Id) -> [f64; 2] {
    let e = g.entities.get(id).unwrap();
    let (from, start, ticks) = match &e.kind {
        Kind::Settler(s) => (s.from, s.step_start, s.step_ticks),
        Kind::Vehicle(v) => (v.from, v.step_start, v.step_ticks),
        _ => panic!("neither a settler nor a vehicle"),
    };
    let t = ((g.tick as f64 - start as f64) / ticks.max(1) as f64).clamp(0.0, 1.0);
    let part = |a: i32, b: i32| a as f64 + (b - a) as f64 * t;
    [part(from.x, e.pos.x), part(from.y, e.pos.y)]
}

/// Sends `ids` once (`every` 0) or again every `every` ticks and gives how far each of them is
/// from `to` after `ticks`. Nobody may be drawn further along than a step allows.
fn sent_again(g: &Game, ids: &[Id], to: Pos, every: u32, ticks: u32, order: &dyn Fn(Pos) -> Command) -> Vec<i32> {
    let mut g = g.clone();
    let fastest = |g: &Game, id: Id| match &g.entities.get(id).unwrap().kind {
        Kind::Settler(s) => g.numbers().step_ticks(s.stype, true) as f64,
        Kind::Vehicle(v) => g.numbers().vehicle_step[v.vtype as usize] as f64,
        _ => unreachable!(),
    };
    let mut at: Vec<[f64; 2]> = ids.iter().map(|&id| drawn(&g, id)).collect();
    for t in 0..ticks {
        // (now to the field itself, now to the one beside it)
        let orders: Vec<(u8, Command)> = match t {
            0 => vec![(1, order(to))],
            t if every > 0 && t % every == 0 => vec![(1, order(to.offset((t / every % 2) as i32, 0)))],
            _ => Vec::new(),
        };
        g.step(&orders);
        for (at, &id) in at.iter_mut().zip(ids) {
            let now = drawn(&g, id);
            let way = (now[0] - at[0]).abs().max((now[1] - at[1]).abs());
            assert!(way <= 1.0 / fastest(&g, id) + 1e-6, "{id} jumps {way} fields at tick {t} (order every {every})");
            *at = now;
        }
    }
    ids.iter().map(|&id| g.entities.get(id).unwrap().pos.dist(to)).collect()
}

#[test]
fn orders_again_and_again_make_nobody_faster_or_slower() {
    let Some(mut g) = game(ISSOS) else { return };
    let a = open_cell(&g, g.players[0].start);
    let sector = g.tiling().sector(&g.world, a);
    let far = [(32, 0), (-32, 0), (0, 32), (0, -32), (32, 32), (-32, -32)].map(|(x, y)| a.offset(x, y));
    let to = far.into_iter().find(|&p| g.world.inside(p) && g.tiling().sector(&g.world, p) == sector);
    let to = open_cell(&g, to.expect("a way of 32 fields"));
    clear_units_near(&mut g, a, 40);
    let soldiers: Vec<Id> = [29, 29, 31, 29, 30, 29, 31, 29].map(|t| spawn(&mut g, 1, t, a)).to_vec();
    let one_of_each = [29, 32, 35, 44, 45].map(|t| vec![spawn(&mut g, 1, t, a)]);
    let specialists = [47, 48, 49].map(|t| {
        let p = g.free_cell_near(a).unwrap();
        vec![g.spawn_settler(1, t, p).unwrap()]
    });
    let machine = g.add_vehicle(1, wusel_game::vehicle::vt::WARMACHINE, a.offset(6, 6), 0).expect("room");
    run(&mut g, 60);
    let groups = one_of_each.into_iter().chain([soldiers]);
    let groups = groups.map(|ids| (ids, 0)).chain(specialists.into_iter().map(|ids| (ids, 1))).chain([(vec![machine], 2)]);
    for (ids, kind) in groups {
        let order = |to: Pos| match (ids.clone(), kind) {
            (ids, 0) => Command::MoveUnits { player: 1, ids, to, flags: 0 },
            (ids, 1) => Command::MoveSpecialists { player: 1, ids, to },
            (ids, _) => Command::MoveVehicles { player: 1, ids, to },
        };
        let ticks = 150;
        let once = sent_again(&g, &ids, to, 0, ticks, &order);
        let mean = |d: &[i32]| d.iter().sum::<i32>() as f64 / d.len() as f64;
        let way = g.entities.get(ids[0]).unwrap().pos.dist(to) as f64 - mean(&once);
        assert!(way > 8.0, "they went {way} fields");
        for every in [1, 2, 3, 5, 11] {
            let again = sent_again(&g, &ids, to, every, ticks, &order);
            println!("{ids:?} every {every}: {once:?} {again:?}");
            assert!((mean(&again) - mean(&once)).abs() <= 1.5, "{ids:?} every {every}: {once:?} {again:?}");
        }
    }
}

#[test]
fn defeat_and_victory() {
    let Some(mut g) = game(ISSOS) else { return };
    // players 2..4 are allies
    for p in 2..=4 {
        g.step(&[(
            0,
            Command::SetAlliance {
                player: p,
                alliance: 2,
            },
        )]);
    }
    run(&mut g, 20);
    assert!(!g.defeated(1));
    for t in towers_of(&g, 1) {
        g.step(&[(1, Command::Demolish { id: t })]);
    }
    // the default victory check runs every 8 ticks after tick 140
    run(&mut g, 200);
    assert!(towers_of(&g, 1).is_empty(), "all towers demolished");
    assert!(g.defeated(1));
    assert_eq!(g.winner(), Some(2));
}

#[test]
fn military_is_deterministic_and_resumable() {
    let Some(mut a) = game(ISSOS) else { return };
    let start = a.players[0].start;
    let p = open_cell(&a, start);
    let q = open_cell(&a, p.offset(6, 0));
    for _ in 0..3 {
        spawn(&mut a, 1, 30, p);
        spawn(&mut a, 2, 33, q);
    }
    run(&mut a, 50);
    let mut b = a.clone();
    run(&mut a, 600);
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    run(&mut b, 600);
    run(&mut c, 600);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.state_hash(), c.state_hash());
    let _ = Kind::Pile;
}

#[test]
fn roman_priest_casts_lightning() {
    let Some(mut g) = game(ISSOS) else { return };
    g.players[0].tribe = 0; // Roman
    let a = open_cell(&g, g.players[0].start);
    clear_units_near(&mut g, a, 40);
    let priest = spawn(&mut g, 1, 45, a);
    let target = open_cell(&g, a.offset(8, 0));
    let weak: Vec<Id> = (0..3).map(|_| spawn(&mut g, 2, 29, target)).collect();
    let strong = spawn(&mut g, 2, 31, target);
    // freeze the enemies so they stay put
    for &u in weak.iter().chain([&strong]) {
        g.mil.units.get_mut(&u).unwrap().frozen_until = 10_000;
    }
    g.players[0].mana = 100;
    let cost = g.spell_cost(1, 5);
    g.step(&[(
        1,
        Command::CastSpell {
            priest,
            spell: 5,
            at: target,
        },
    )]);
    run(&mut g, 200);
    assert_eq!(g.players[0].mana, 100 - cost as u32);
    assert!(g.spell_cost(1, 5) > cost, "cost rises");
    for u in weak {
        assert!(g.unit(u).is_none(), "L1 swordsman killed by lightning");
    }
    let hp = g.entities.get(strong).unwrap().health;
    assert!(hp < 210 && hp > 0, "L3 swordsman hurt: {hp}");
}

#[test]
fn shield_halves_damage() {
    let Some(mut g) = game(ISSOS) else { return };
    let a = open_cell(&g, g.players[0].start);
    clear_units_near(&mut g, a, 40);
    let x = spawn(&mut g, 1, 29, a);
    let before = g.entities.get(x).unwrap().health;
    g.decrease(x, 20, 2);
    let plain = before - g.entities.get(x).unwrap().health;
    g.mil.units.get_mut(&x).unwrap().shield_until = g.tick + 100;
    let before = g.entities.get(x).unwrap().health;
    g.decrease(x, 20, 2);
    let shielded = before - g.entities.get(x).unwrap().health;
    assert_eq!(plain, 20);
    assert_eq!(shielded, 10);
}

#[test]
fn fog_of_war_layer() {
    let Some(mut g) = game(ISSOS) else { return };
    let mut fog = wusel_game::fog::Fog::new(&g, 1);
    let own = towers_of(&g, 1)[0];
    let own_pos = g.entities.get(own).unwrap().pos;
    assert!(fog.visible(own_pos));
    // far corner of player 3's land: never explored
    let far = towers_of(&g, 3)
        .iter()
        .map(|&t| g.entities.get(t).unwrap().pos)
        .max_by_key(|p| p.dist(own_pos))
        .unwrap();
    assert_eq!(fog.value(far), 7);
    // a scout of player 1 next to it reveals the area within a cycle
    let s = spawn(&mut g, 1, 29, far.offset(0, 6));
    g.mil.units.get_mut(&s).unwrap().frozen_until = 10_000;
    for _ in 0..40 {
        g.step(&[]);
        fog.update(&g);
    }
    let sp = g.entities.get(s).unwrap().pos;
    assert!(fog.visible(sp));
    assert!(fog.value(sp.offset(0, 30)) >= 3);
}

#[test]
#[ignore]
fn perf_big_map() {
    let Some(mut g) = game("Map/Multiplayer/Roemerberg.map") else {
        return;
    };
    let t0 = std::time::Instant::now();
    run(&mut g, 2000);
    let kills: Vec<u32> = g.mil.players.iter().map(|p| p.kills).collect();
    eprintln!(
        "2000 ticks: {:?}, {} units, {} towers, kills {kills:?}",
        t0.elapsed(),
        g.mil.units.len(),
        g.mil.towers.len()
    );
}

#[test]
#[ignore]
fn diag_roman01_sites() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    eprintln!(
        "towers {} units {} fleeing {}",
        g.mil.towers.len(),
        g.mil.units.len(),
        g.mil.fleeing.len()
    );
    let start = g.players[0].start;
    {
        let d = install::find().unwrap();
        let m = MapFile::open(&d.join("Map/Campaign/roman01.map")).unwrap();
        let w = wusel_game::world::World::from_map(&m).unwrap();
        let diff: Vec<(usize, u8, u8)> = (0..w.cells())
            .filter(|&i| w.owner[i] != g.world.owner[i])
            .map(|i| (i, w.owner[i], g.world.owner[i]))
            .collect();
        let near = diff
            .iter()
            .filter(|d| {
                let p = w.pos(d.0);
                p.dist(start) < 30
            })
            .count();
        eprintln!(
            "owner diffs {} ({} within 30 of start {:?})",
            diff.len(),
            near,
            start
        );
        let mut kinds = std::collections::BTreeMap::new();
        for d in &diff {
            let water = wusel_game::world::ground::is_water(w.ground[d.0]);
            let blocked = w.flags[d.0] & 1 != 0;
            *kinds.entry((d.1, d.2, water, blocked)).or_insert(0) += 1;
        }
        eprintln!("{kinds:?}");
    }
    let mut sites = Vec::new();
    for name in ["BUILDING_WOODCUTTERHUT", "BUILDING_SAWMILL"] {
        let btype = rules().names().g(name) as u16;
        let at = Spiral::get()
            .up_to(30)
            .iter()
            .map(|e| start.offset(e.dx as i32, e.dy as i32))
            .find(|&p| g.check_build(1, btype, p).is_some())
            .unwrap();
        g.apply(
            1,
            &Command::Build {
                player: 1,
                btype,
                at,
            },
        );
        sites.push(g.world.map_obj[g.world.idx(at)]);
    }
    for t in 0..30 {
        run(&mut g, 100);
        let line: Vec<String> = sites
            .iter()
            .map(|&s| {
                g.entities
                    .building(s)
                    .map_or("gone".into(), |b| match &b.site {
                        Some(x) => format!(
                            "st{} lvl {}/{} dig{} bld{} work {}/{} piles {:?}",
                            x.stage,
                            x.level_left,
                            x.level_total,
                            x.diggers.len(),
                            x.builders.len(),
                            x.work_done,
                            x.work_total,
                            x.piles
                                .iter()
                                .map(|&p| g.entities.pile(p).map_or(0, |p| p.amount))
                                .collect::<Vec<_>>()
                        ),
                        None => "done".into(),
                    })
            })
            .collect();
        eprintln!("t{} {}", (t + 1) * 100, line.join(" | "));
    }
}

#[test]
#[ignore]
fn explore_maps() {
    let d = install::find().unwrap();
    let mut names: Vec<_> = std::fs::read_dir(d.join("Map/Multiplayer"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    for p in names {
        let Ok(m) = MapFile::open(&p) else { continue };
        let Ok(g) = Game::from_map(&m, rules()) else {
            continue;
        };
        eprintln!(
            "{:?} size {}×{} players {} units {} towers {}",
            p.file_name().unwrap(),
            g.world.w,
            g.world.h,
            g.players.len(),
            g.mil.units.len(),
            g.mil.towers.len()
        );
    }
}

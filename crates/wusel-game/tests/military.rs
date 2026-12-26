//! Military tests on real maps; they skip silently when the game data is
//! not installed.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Id, Kind, PileRole};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::good;
use wusel_game::military::{SQUAD_LEADER, TowerOp, bt};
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
    let door = g.building_info(g.players[0].tribe, bt::BARRACKS).unwrap().door;
    let door = at.offset(door.0, door.1);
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
    // where they become soldiers: at the door, or close to it when somebody stands there
    let (mut coming, mut armed) = (Vec::new(), Vec::new());
    let t = run_until(&mut g, 3000, |g| {
        let now: Vec<Id> = units_of(g, player).into_iter().filter(|&u| g.unit(u).is_some_and(|x| x.recruit.is_some())).collect();
        armed.extend(coming.iter().filter(|u| !now.contains(u)).filter_map(|&u| g.entities.get(u)).map(|e| e.pos.dist(door)));
        coming = now;
        g.mil.players[0].soldiers_produced >= 4
            && units_of(g, player)
                .iter()
                .all(|&u| g.unit(u).is_some_and(|x| x.recruit.is_none()))
    });
    let all = units_of(&g, player);
    let types: Vec<u16> = all
        .iter()
        .filter_map(|&u| g.entities.settler(u).map(|s| s.stype))
        .collect();
    eprintln!("recruited after {t:?}: {types:?}, {armed:?} cells from the door");
    assert!(t.is_some());
    assert_eq!((armed.len(), armed.first()), (4, Some(&0)));
    // (how many find somebody on the door depends on how close together they come)
    assert!(armed.iter().all(|d| *d <= 3), "{armed:?}");
    assert_eq!(units_of(&g, player).len(), before + 4);
    assert_eq!(types.iter().filter(|&&s| s == 29).count() >= 2, true);
    assert!(types.contains(&33));
    assert!(types.contains(&44));
    assert_eq!(g.mil.players[0].recruit, [0; 10]);
    // they gather at the flag, not around the middle of the house
    let flag = g.building_info(g.players[0].tribe, bt::BARRACKS).unwrap().flag;
    let flag = at.offset(flag.0, flag.1);
    let going: Vec<i32> = all.iter().filter_map(|&u| g.unit(u)?.dest).map(|d| d.dist(flag)).collect();
    assert!(!going.is_empty() && going.iter().all(|d| *d <= 4), "{going:?} cells from the flag");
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

/// Bowmen on a tower are seen shooting: at the enemy at the door the one above it throws stones and
/// keeps looking where his place looks, the others turn to their target; what flies begins where
/// they stand.
#[test]
fn bowmen_on_a_tower_move_while_they_shoot() {
    let Some(mut g) = game(ISSOS) else { return };
    let tower = *towers_of(&g, 4).iter().min_by_key(|&&t| g.entities.get(t).unwrap().pos.dist(Pos::new(134, 159))).unwrap();
    for _ in 0..2 {
        g.add_soldier_to_start_tower(tower, 32);
    }
    let e = g.entities.get(tower).unwrap();
    let Kind::Building(b) = &e.kind else { panic!() };
    let spots = g.building_info(e.tribe, b.btype).unwrap().soldiers.clone();
    let names = g.rules().names().clone();
    let (throw, shoot) = (names.g("BML01_THROW_STONE") as u16, names.g("BML01_SHOOT") as u16);
    let door = g.entities.get(g.mil.towers[&tower].door).unwrap().pos;
    clear_units_near(&mut g, door, 25);
    let foe = spawn(&mut g, 1, 31, door.offset(1, 1));
    let (mut stones, mut arrows, mut flying) = (0, 0, 0);
    for _ in 0..400 {
        g.entities.get_mut(foe).unwrap().health = 10_000;
        g.step(&[]);
        let t = &g.mil.towers[&tower];
        for (i, &id) in t.slots.iter().enumerate().filter(|(_, id)| **id != 0) {
            let Some(Kind::Settler(s)) = g.entities.get(id).map(|e| &e.kind) else { panic!() };
            let shot = &t.shots[i];
            assert_eq!(s.anim > 0, shot.until != 0, "slot {i} at tick {}", g.tick);
            if shot.until == 0 {
                continue;
            }
            assert!(spots[i].top && s.anim_start < shot.until);
            if shot.stone {
                assert_eq!((s.anim, i32::from(s.dir)), (throw, spots[i].direction));
                stones += 1;
            } else {
                assert_eq!(s.anim, shoot);
                arrows += 1;
            }
        }
        for ev in &g.mil.events {
            if let wusel_game::military::MilEvent::Missile { from, lift, .. } = ev
                && *from == g.entities.get(tower).unwrap().pos
            {
                assert!(spots.iter().any(|s| s.top && s.offset == *lift), "{lift:?}");
                flying += 1;
            }
        }
    }
    assert!(stones > 20 && arrows > 20 && flying > 4, "{stones} {arrows} {flying}");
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
    // Whoever is there steps aside for those who come after him and does not go back. In the
    // original (13 groups of 5 to 9 soldiers) one or two of them end further off, and nobody
    // stands next to another.
    assert!(arrived >= 5, "units at their slots: {at:?} vs {slots:?}");
    for (i, a) in at.iter().enumerate() {
        assert!(at[..i].iter().all(|b| a.dist(*b) >= 2), "somebody stands next to another: {at:?}");
        assert!(slots.iter().any(|s| s.dist(*a) <= 4), "{a:?} is far from {slots:?}");
    }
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

/// Sends `ids` once (`every` 0) or again every `every` ticks. For each of them: the fields
/// walked in the first 150 ticks, and the tick in which `to` is `near`. Nobody may be drawn
/// further along than a step allows.
fn sent_again(g: &Game, ids: &[Id], to: Pos, near: i32, every: u32, order: &dyn Fn(Pos) -> Command) -> Vec<(i32, u32)> {
    const LONGEST: u32 = 1200;
    let mut g = g.clone();
    let fastest = |g: &Game, id: Id| match &g.entities.get(id).unwrap().kind {
        Kind::Settler(s) => g.numbers().step_ticks(s.stype, true) as f64,
        Kind::Vehicle(v) => g.numbers().vehicle_step[v.vtype as usize] as f64,
        _ => unreachable!(),
    };
    let mut at: Vec<([f64; 2], Pos)> = ids.iter().map(|&id| (drawn(&g, id), g.entities.get(id).unwrap().pos)).collect();
    let mut made = vec![(0, LONGEST); ids.len()];
    for t in 0..LONGEST {
        // (now to the field itself, now to the one beside it)
        let orders: Vec<(u8, Command)> = match t {
            0 => vec![(1, order(to))],
            t if every > 0 && t % every == 0 => vec![(1, order(to.offset((t / every % 2) as i32, 0)))],
            _ => Vec::new(),
        };
        g.step(&orders);
        for ((at, made), &id) in at.iter_mut().zip(&mut made).zip(ids) {
            let now = drawn(&g, id);
            let way = (now[0] - at.0[0]).abs().max((now[1] - at.0[1]).abs());
            assert!(way <= 1.0 / fastest(&g, id) + 1e-6, "{id} jumps {way} fields at tick {t} (order every {every})");
            let pos = g.entities.get(id).unwrap().pos;
            if t < 150 {
                made.0 += pos.dist(at.1);
            }
            if made.1 == LONGEST && pos.dist(to) <= near {
                made.1 = t;
            }
            *at = (now, pos);
        }
        if t >= 150 && made.iter().all(|m| m.1 < LONGEST) {
            break;
        }
    }
    made
}

/// The means of what [`sent_again`] tells.
fn means(made: &[(i32, u32)]) -> (f64, f64) {
    let n = made.len() as f64;
    (made.iter().map(|m| m.0 as f64).sum::<f64>() / n, made.iter().map(|m| m.1 as f64).sum::<f64>() / n)
}

/// An open field 32 fields away that can be walked to.
fn far_from(g: &Game, a: Pos) -> Pos {
    let sector = g.tiling().sector(&g.world, a);
    let far = [(32, 0), (-32, 0), (0, 32), (0, -32), (32, 32), (-32, -32)].map(|(x, y)| a.offset(x, y));
    let to = far.into_iter().find(|&p| g.world.inside(p) && g.tiling().sector(&g.world, p) == sector);
    open_cell(g, to.expect("a way of 32 fields"))
}

#[test]
fn orders_again_and_again_make_nobody_faster_or_slower() {
    let Some(mut g) = game(ISSOS) else { return };
    let a = open_cell(&g, g.players[0].start);
    let to = far_from(&g, a);
    clear_units_near(&mut g, a, 40);
    // everybody alone, so that nobody has to look for a way round the others
    let alone = |put: &dyn Fn(&mut Game) -> Vec<Id>, kind| {
        let mut g = g.clone();
        let ids = put(&mut g);
        run(&mut g, 60);
        (g, ids, kind)
    };
    let mut groups = vec![alone(&|g| [29, 29, 31, 29, 30, 29, 31, 29].map(|t| spawn(g, 1, t, a)).to_vec(), 0)];
    groups.extend([29, 32, 35, 44, 45].map(|t| alone(&|g| vec![spawn(g, 1, t, a)], 0)));
    groups.extend([47, 48, 49].map(|t| {
        alone(
            &|g| {
                let p = g.free_cell_near(a).unwrap();
                vec![g.spawn_settler(1, t, p).unwrap()]
            },
            1,
        )
    }));
    let machine = wusel_game::vehicle::vt::WARMACHINE;
    groups.push(alone(&|g| vec![g.add_vehicle(1, machine, a.offset(6, 6), 0).expect("room")], 2));
    // (everybody first, then what went wrong: which of them says why)
    let mut wrong = Vec::new();
    for (g, ids, kind) in groups {
        let order = |to: Pos| match (ids.clone(), kind) {
            (ids, 0) => Command::MoveUnits { player: 1, ids, to, flags: 0 },
            (ids, 1) => Command::MoveSpecialists { player: 1, ids, to },
            (ids, _) => Command::MoveVehicles { player: 1, ids, to },
        };
        let near = if ids.len() > 1 { 6 } else { 4 };
        let once = means(&sent_again(&g, &ids, to, near, 0, &order));
        assert!(once.0 > 8.0, "they went {} fields", once.0);
        for every in [1, 2, 3, 5, 11] {
            let again = means(&sent_again(&g, &ids, to, near, every, &order));
            // (there is more than one shortest way: which of them it is may depend on the order)
            let line = format!("{ids:?} every {every}: fields in 150 ticks {} {}, there at {} {}", once.0, again.0, once.1, again.1);
            println!("{line}");
            if (again.0 - once.0).abs() > 1.5 || (again.1 - once.1).abs() > once.1 * 0.1 {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Somebody in the middle of a crowd that stands, and a crowd that is sent away as a whole.
#[test]
fn orders_again_and_again_in_a_crowd() {
    let Some(mut g) = game(ISSOS) else { return };
    let a = open_cell(&g, g.players[0].start);
    let to = far_from(&g, a);
    clear_units_near(&mut g, a, 40);
    let crowd: Vec<Id> = (0..60).map(|i| spawn(&mut g, 1, if i % 3 == 0 { 32 } else { 29 }, a)).collect();
    run(&mut g, 60);
    let mut wrong = Vec::new();
    for (name, ids) in [("the first", &crowd[..1]), ("the fourth", &crowd[3..4]), ("twelve", &crowd[..12]), ("everybody", &crowd[..])] {
        let order = |to: Pos| Command::MoveUnits { player: 1, ids: ids.to_vec(), to, flags: 0 };
        let near = if ids.len() > 1 { 12 } else { 4 };
        let once = means(&sent_again(&g, ids, to, near, 0, &order));
        for every in [1, 3, 11] {
            let again = means(&sent_again(&g, ids, to, near, every, &order));
            let line = format!("{name} every {every}: fields in 150 ticks {:.1} {:.1}, there at {:.0} {:.0}", once.0, again.0, once.1, again.1);
            println!("{line}");
            if again.1 > once.1 * 1.25 || again.1 < once.1 * 0.85 {
                wrong.push(line);
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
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

/// The Trojans' peace: a soldier leaves his weapon, a squad leader nothing at all; the Dark
/// Tribe's swordsmen die, and not one of them counts for the five.
#[test]
fn peace_leaves_the_weapons() {
    let Some(mut g) = game(ISSOS) else { return };
    let a = open_cell(&g, g.players[0].start);
    clear_units_near(&mut g, a, 40);
    let priest = spawn(&mut g, 1, 45, a);
    g.entities.get_mut(priest).unwrap().tribe = 4;
    g.players[0].tribe = 4;
    g.players[1].tribe = 0;
    let target = open_cell(&g, a.offset(8, 0));
    let mut put = |kind: u16, tribe: u8| {
        let u = spawn(&mut g, 2, kind, target);
        g.entities.get_mut(u).unwrap().tribe = tribe;
        g.mil.units.get_mut(&u).unwrap().frozen_until = 10_000;
        u
    };
    let dark: Vec<Id> = (0..3).map(|_| put(29, 3)).collect();
    let others = [put(29, 0), put(32, 0), put(44, 0)];
    let lying = |g: &Game, good: u8| -> u32 {
        let near = |p: &wusel_game::entity::Pile| p.good == good;
        g.entities.iter().filter(|e| e.pos.dist(target) <= 6).filter_map(|e| g.entities.pile(e.id)).filter(|p| near(p)).map(|p| p.amount as u32).sum()
    };
    let before = [lying(&g, good::SWORD), lying(&g, good::BOW), lying(&g, good::ARMOR)];
    g.players[0].mana = 100;
    g.step(&[(1, Command::CastSpell { priest, spell: 6, at: target })]);
    run(&mut g, 100);
    for u in dark {
        assert!(g.unit(u).is_none(), "a dark swordsman lives");
    }
    for u in others {
        assert!(g.unit(u).is_none(), "still a soldier");
    }
    let after = [lying(&g, good::SWORD), lying(&g, good::BOW), lying(&g, good::ARMOR)];
    assert_eq!([after[0] - before[0], after[1] - before[1], after[2] - before[2]], [1, 1, 0], "a sword and a bow");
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

/// Strength, health and people of a house as the host wants them; nothing for the others.
#[test]
fn a_handicap() {
    use wusel_players::Handicap;
    let Some(mut g) = game(ISSOS) else { return };
    let house = g.building_info(g.tribe_of(1), 41); // a medium residence
    let of = |g: &Game| {
        [1, 2].map(|p: u8| {
            let units = units_of(g, p);
            let health: i32 = units.iter().map(|id| g.entities.get(*id).unwrap().health).sum();
            (g.offence(p), g.defence(p), health, house.as_ref().map_or(0, |h| g.residents(p, h)))
        })
    };
    run(&mut g, 1);
    let before = of(&g);
    assert!(before[0].2 > 0, "nobody to look at");
    g.set_handicap(1, Handicap::HARDCORE);
    let after = of(&g);
    assert_eq!(after[1], before[1], "the others have none");
    assert_eq!((after[0].0, after[0].1), (before[0].0 + 26, before[0].1 + 26));
    assert!((after[0].2 * 100 - before[0].2 * 120).abs() <= 100 * units_of(&g, 1).len() as i32, "{before:?} {after:?}");
    assert_eq!(after[0].3, (before[0].3 * 13 + 5) / 10);
    // it stays, and new soldiers have it
    run(&mut g, 200);
    assert_eq!(of(&g)[0].0, after[0].0);
    let at = open_cell(&g, g.entities.get(units_of(&g, 1)[0]).unwrap().pos);
    let new = spawn(&mut g, 1, 29, at);
    let e = g.entities.get(new).unwrap();
    assert_eq!(e.health, g.full_hp(1, e.tribe, 29));
    assert!(e.health > g.max_hp(e.tribe, 29));
}

/// What a soldier hears in the middle of his blow.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Midway {
    Nothing,
    Go,
    /// A place for afterwards, added to those he has.
    GoThen,
    IntoTower,
}

/// An open cell on the same land, at least `far` cells from both.
fn open_away(g: &Game, a: Pos, b: Pos, far: i32) -> Pos {
    let sector = g.tiling().sector(&g.world, a);
    let around = Spiral::get().up_to(60).iter().map(|e| a.offset(e.dx as i32, e.dy as i32));
    let free = |c: Pos| g.world.inside(c) && g.world.free(c) && g.tiling().sector(&g.world, c) == sector;
    around.filter(|&c| c.dist(a) >= far && c.dist(b) >= far).find(|&c| free(c)).expect("an open cell far away")
}

/// The damage of the blow in which a swordsman gets this order, and how far he has gone 60
/// ticks after it.
fn blow(counts: bool, order: Midway) -> Option<(i32, i32)> {
    let mut g = game(ISSOS)?;
    g.tweaks.blow_counts = counts;
    let a = open_cell(&g, g.players[0].start);
    clear_units_near(&mut g, a, 40);
    let sword = spawn(&mut g, 1, 31, a);
    let enemy = spawn(&mut g, 2, 31, a.offset(3, 0));
    g.mil.units.get_mut(&enemy).unwrap().frozen_until = 10_000;
    g.entities.get_mut(enemy).unwrap().health = 10_000;
    let far = open_away(&g, a, a, 14);
    let go = |to, flags| Command::MoveUnits { player: 1, ids: vec![sword], to, flags };
    // he is on his way past the enemy, so there is something to add a place to
    let past = open_away(&g, a, far, 12);
    g.step(&[(1, go(past, 0))]);
    let busy = |g: &Game| g.unit(sword).unwrap().attack_until;
    run_until(&mut g, 300, |g| busy(g) > g.tick + 3).expect("he strikes");
    let (until, at) = (busy(&g), g.entities.get(sword).unwrap().pos);
    let before = g.entities.get(enemy).unwrap().health;
    match order {
        Midway::Nothing => {}
        Midway::Go => g.step(&[(1, go(far, wusel_game::orders::mv::FORCED))]),
        Midway::GoThen => g.step(&[(1, go(far, wusel_game::orders::mv::APPEND))]),
        Midway::IntoTower => {
            let tower = towers_of(&g, 1)[0];
            g.order_into(sword, tower);
        }
    }
    while g.tick < until {
        assert_eq!(busy(&g), until, "{order:?}: the blow goes on");
        assert_eq!(g.entities.get(sword).unwrap().pos, at, "{order:?}: he stands until it is over");
        g.step(&[]);
    }
    g.step(&[]);
    let hurt = before - g.entities.get(enemy).unwrap().health;
    run(&mut g, 60);
    Some((hurt, g.entities.get(sword).unwrap().pos.dist(at)))
}

/// A blow that has begun is always played to its end. In the original nothing comes of it when
/// the soldier has got something else to do; an order for afterwards does not matter.
#[test]
fn an_order_in_the_middle_of_a_blow() {
    if install::find().is_none() {
        return;
    }
    for counts in [false, true] {
        let of = |order| blow(counts, order).unwrap();
        let (plain, stays) = of(Midway::Nothing);
        assert!(plain > 0 && stays == 0, "{counts}: {plain} {stays}");
        let (then, stays) = of(Midway::GoThen);
        assert!(then == plain && stays == 0, "{counts}, added: {then} {stays}");
        for order in [Midway::Go, Midway::IntoTower] {
            let (hurt, gone) = of(order);
            assert_eq!(hurt, if counts { plain } else { 0 }, "{counts}, {order:?}");
            assert!(gone >= 5, "{counts}, {order:?}: he goes at once, {gone}");
        }
    }
}

/// The same for a medic: in the original he heals nobody then, and keeps his charge.
#[test]
fn an_order_in_the_middle_of_healing() {
    for counts in [false, true] {
        let Some(mut g) = game(ISSOS) else { return };
        g.tweaks.blow_counts = counts;
        let a = open_cell(&g, g.players[0].start);
        clear_units_near(&mut g, a, 40);
        let medic = spawn(&mut g, 1, 35, a);
        let friend = spawn(&mut g, 1, 31, a.offset(1, 0));
        g.entities.get_mut(friend).unwrap().health = 10;
        run_until(&mut g, 300, |g| g.unit(medic).unwrap().attack_until > g.tick + 3).expect("he heals");
        let u = g.unit(medic).unwrap();
        assert!(u.attack_heal);
        let (until, charges) = (u.attack_until, u.heal_charges);
        let before = g.entities.get(friend).unwrap().health;
        let far = open_away(&g, a, a, 14);
        g.step(&[(1, Command::MoveUnits { player: 1, ids: vec![medic], to: far, flags: 0 })]);
        while g.tick <= until {
            g.step(&[]);
        }
        let healed = g.entities.get(friend).unwrap().health - before;
        assert_eq!(healed > 0, counts, "{healed}");
        if !counts {
            assert!(g.unit(medic).unwrap().heal_charges >= charges, "nothing used up");
        }
    }
}

/// Whoever has lost gives no more orders. His houses stop, but the towers that are being built
/// are finished, as in the original.
#[test]
fn after_a_defeat() {
    let Some(mut g) = game(ISSOS) else { return };
    run(&mut g, 20);
    let start = g.players[0].start;
    let site = |g: &Game, btype: u16, not: Pos| {
        (Spiral::get().up_to(40).iter())
            .map(|e| start.offset(e.dx as i32, e.dy as i32))
            .find(|&p| p.dist(not) > 12 && g.check_build(1, btype, p).is_some())
            .expect("a site")
    };
    let build = |g: &mut Game, issuer: u8, btype: u16, at: Pos| {
        g.step(&[(issuer, Command::Build { player: 1, btype, at })]);
        Some(g.world.map_obj[g.world.idx(at)]).filter(|&id| g.entities.building(id).is_some())
    };
    let small = 46;
    let house = rules().names().g("BUILDING_SAWMILL") as u16;
    let at = site(&g, small, Pos::new(-99, -99));
    let tower = build(&mut g, 1, small, at).expect("a tower");
    let mill_at = site(&g, house, at);
    let mill = build(&mut g, 1, house, mill_at).expect("a sawmill");
    // (all it needs lies there)
    for good in [wusel_game::ids::good::BOARD, wusel_game::ids::good::STONE] {
        for _ in 0..3 {
            g.drop_goods(at.offset(4, 4), good, 8);
        }
    }
    g.mark_player_lost(1);
    assert!(g.defeated(1));
    let free = site(&g, house, at);
    assert_eq!(build(&mut g, 1, house, free), None, "he orders nothing any more");
    let soldier = spawn(&mut g, 1, 29, start);
    let stands = g.unit(soldier).unwrap().dest;
    let go = Command::MoveUnits { player: 1, ids: vec![soldier], to: open_cell(&g, start.offset(12, 0)), flags: 0 };
    g.step(&[(1, go.clone())]);
    assert_eq!(g.unit(soldier).unwrap().dest, stands);
    g.step(&[(0, go)]);
    assert_ne!(g.unit(soldier).unwrap().dest, stands, "scripts still do");
    run_until(&mut g, 12_000, |g| g.entities.building(tower).is_none_or(|b| b.site.is_none())).expect("the tower is finished");
    assert!(g.entities.building(tower).is_some_and(|b| b.site.is_none() && b.btype == small));
    let b = g.entities.building(mill).unwrap();
    assert!(b.site.is_some() && !b.working, "the sawmill is not");
    // matches from before this rule go on as they were
    g.tweaks.beaten_command = true;
    let free = site(&g, house, at);
    assert!(build(&mut g, 1, house, free).is_some());
}

/// A squad leader in the middle of his group: those who came before him fight better, with the
/// option everybody does, and nobody any more once he has left.
#[test]
fn a_leader_and_his_group() {
    for all in [false, true] {
        let Some(mut g) = game(ISSOS) else { return };
        g.tweaks.agreed.leader_for_all = all;
        let at = g.players[0].start;
        let first = spawn(&mut g, 1, 29, at);
        let leader = spawn(&mut g, 1, SQUAD_LEADER, at);
        let last = spawn(&mut g, 1, 29, at);
        let group = |ids: &[Id]| Command::SetGroup { player: 1, group: 1, ids: ids.to_vec() };
        let better = |g: &Game| [first, leader, last].map(|id| g.unit(id).expect("a soldier").squad);
        g.step(&[(1, group(&[first, leader, last]))]);
        assert_eq!(better(&g), [true, false, all]);
        g.step(&[(1, group(&[first, last]))]);
        assert_eq!(better(&g), [false; 3], "without him");
    }
}

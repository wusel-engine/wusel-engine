//! Economy scenarios on real campaign maps. Buildings are placed
//! finished (construction is covered by determinism.rs) and stock is
//! handed out as map storage piles, so each chain runs quickly.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::{Activity, Id, JobRun, Kind, PileRole, RoleState};
use wusel_game::game::{Command, Game, PriorityMove};
use wusel_game::grid::{Pos, Spiral};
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
    let map = MapFile::open(&d.join(map)).ok()?;
    Some(Game::from_map(&map, rules()).unwrap())
}

fn bt(name: &str) -> u16 {
    rules().names().g(&format!("BUILDING_{name}")) as u16
}

fn gd(name: &str) -> u8 {
    rules().names().g(&format!("GOOD_{name}")) as u8
}

/// Runs on, and whoever goes into his house meanwhile does so at its door.
fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        let outside: Vec<Id> = g
            .entities
            .iter()
            .filter(|e| e.alive && matches!(&e.kind, Kind::Settler(s) if s.visible && s.home != 0))
            .map(|e| e.id)
            .collect();
        g.step(&[]);
        for id in outside {
            let Some(e) = g.entities.get(id).filter(|e| e.alive) else { continue };
            let Kind::Settler(s) = &e.kind else { continue };
            let Some(house) = g.entities.get(s.home).filter(|h| h.alive) else { continue };
            let Kind::Building(b) = &house.kind else { continue };
            if s.visible || b.worker != id || !matches!(s.activity, Activity::Idle) {
                continue;
            }
            let door = g.building_info(house.tribe, b.btype).unwrap().door;
            assert_eq!(e.pos, house.pos.offset(door.0, door.1), "the worker of house {} at {:?}", b.btype, house.pos);
        }
    }
}

fn cmd(g: &mut Game, c: Command) {
    g.step(&[(1, c)]);
}

/// Place a finished building of `name` at the first valid site (spiral
/// around the player's start, up to `radius`) that satisfies `pred`.
fn place_where(
    g: &mut Game,
    player: u8,
    name: &str,
    radius: usize,
    pred: impl Fn(&Game, Pos) -> bool,
) -> Option<Id> {
    let t = bt(name);
    let start = g.players[player as usize - 1].start;
    let at = Spiral::get()
        .up_to(radius)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&p| g.check_build(player, t, p).is_some() && pred(g, p))?;
    g.place_finished_building(player, t, at)
}

fn place(g: &mut Game, player: u8, name: &str) -> Id {
    place_where(g, player, name, 40, |_, _| true).unwrap_or_else(|| panic!("no site for {name}"))
}

/// Hand out `n` units of `good` as storage piles near the player's start.
fn give(g: &mut Game, player: u8, good: u8, mut n: u32) {
    let start = g.players[player as usize - 1].start;
    let sp = Spiral::get();
    for e in &sp.entries[sp.first(5)..sp.last(25)] {
        if n == 0 {
            return;
        }
        let p = start.offset(e.dx as i32, e.dy as i32);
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

fn produced(g: &Game, player: u8, good: u8) -> u32 {
    g.players[player as usize - 1].produced[good as usize]
}

/// Run until `cond` holds (checked every 50 ticks); returns the tick count.
fn run_until(g: &mut Game, max: u32, mut cond: impl FnMut(&Game) -> bool) -> Option<u32> {
    let mut t = 0;
    while t < max {
        run(g, 50);
        t += 50;
        if cond(g) {
            return Some(t);
        }
    }
    None
}

/// Number of cells within `r` of `p` satisfying `f`.
fn count_near(g: &Game, p: Pos, r: usize, f: impl Fn(&Game, usize) -> bool) -> usize {
    Spiral::get()
        .up_to(r)
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .filter(|&c| g.world.inside(c) && f(g, g.world.idx(c)))
        .count()
}

/// Cells in the working area of a `name` building at `p` satisfying `f`.
fn in_area(g: &Game, name: &str, p: Pos, f: impl Fn(&Game, usize) -> bool) -> usize {
    let info = g.building_info(g.players[0].tribe, bt(name)).unwrap();
    let (x, y) = g.first_work_center(1, bt(name)).unwrap();
    let c = p.offset(x, y);
    count_near(g, c, info.working_area_radius.max(1) as usize, f)
}

/// Debug line for a building: role, worker activity, piles.
fn describe(g: &Game, b: Id) -> String {
    let Some(x) = g.entities.building(b) else {
        return "gone".into();
    };
    let w = g.entities.settler(x.worker).map(|s| {
        let pos = g.entities.get(x.worker).unwrap().pos;
        let a = match &s.activity {
            wusel_game::entity::Activity::Job(r) => {
                format!("job {} node {} tgt {:?}", r.list, r.node, r.target)
            }
            a => format!("{a:?}"),
        };
        let occ = s.walker.next.map(|n| {
            let o = g.world.map_obj[g.world.idx(n)];
            (
                n,
                o,
                g.world.flags[g.world.idx(n)],
                g.entities.settler(o).map(|x| format!("{:?}", x.activity)),
            )
        });
        format!(
            "{a} at {pos:?} walker {:?} next {occ:?} sched {}",
            s.walker.state,
            g.sched.is_registered(x.worker)
        )
    });
    let piles: Vec<String> = x
        .piles
        .iter()
        .filter_map(|&p| g.entities.pile(p))
        .map(|p| {
            format!(
                "{:?}:{}={}+{}-{}",
                p.role, p.good, p.amount, p.coming, p.leaving
            )
        })
        .collect();
    format!(
        "type {} role {:?} worker {} inside {} {:?} counter {} piles {:?}",
        x.btype, x.role, x.worker, x.worker_inside, w, x.counter, piles
    )
}

#[test]
fn storage_area_collects_goods() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let store = place(&mut g, 1, "STORAGEAREA");
    let cutter = place_where(&mut g, 1, "STONECUTTERHUT", 60, |g, p| {
        in_area(g, "STONECUTTERHUT", p, |g, i| {
            g.world.resource[i] >> 4 == 6 && g.world.owner[i] == 1
        }) >= 2
    })
    .expect("stonecutter site near stones");
    let stone = gd("STONE");
    // all switches start off: the stone stays at the stonecutter
    // (the map's own stonecutter works too: count this hut's output)
    let t = run_until(&mut g, 6000, |g| g.output_total(cutter) >= 3);
    eprintln!("3 stone after {t:?}: {}", describe(&g, cutter));
    assert!(t.is_some(), "stonecutter produces");
    assert!(g.storage_contents(store).iter().all(|s| s.1 == 0));
    assert_eq!(g.output_total(cutter), 3);
    cmd(
        &mut g,
        Command::SetStorageAccept {
            id: store,
            good: stone,
            on: true,
        },
    );
    let t = run_until(&mut g, 3000, |g| {
        g.storage_contents(store)
            .iter()
            .any(|s| s.0 == stone && s.1 > 0)
    });
    eprintln!(
        "first stone stored after {t:?}: {:?}",
        g.storage_contents(store)
    );
    assert!(t.is_some(), "stone hauled to storage");
    // the producer keeps at most one unit (hauling starts at 2 available)
    run(&mut g, 2000);
    eprintln!(
        "stonecutter output {}, storage {:?}",
        g.output_total(cutter),
        g.storage_contents(store)
    );
    assert!(g.output_total(cutter) <= 2);
    // goods on the ground are hauled too, into a second slot
    let sword = gd("SWORD");
    let start = g.players[0].start;
    g.drop_goods(start, sword, 3);
    cmd(
        &mut g,
        Command::SetStorageAccept {
            id: store,
            good: sword,
            on: true,
        },
    );
    let t = run_until(&mut g, 3000, |g| {
        g.storage_contents(store)
            .iter()
            .filter(|s| s.0 == sword)
            .map(|s| s.1 as u32)
            .sum::<u32>()
            >= 3
    });
    eprintln!("swords stored after {t:?}: {:?}", g.storage_contents(store));
    assert!(t.is_some(), "ground piles hauled to storage");
    // empty ground piles disappear
    run(&mut g, 100);
    let anywhere = g
        .entities
        .iter()
        .filter(|e| e.alive && matches!(&e.kind, Kind::Pile(p) if p.role == PileRole::Anywhere))
        .count();
    assert_eq!(anywhere, 0);
    // switching a good off keeps what is stored (still offered)
    cmd(
        &mut g,
        Command::SetStorageAccept {
            id: store,
            good: sword,
            on: false,
        },
    );
    assert!(
        g.storage_contents(store)
            .iter()
            .any(|s| s.0 == sword && s.1 == 3)
    );
}

/// Who looks at a building means the land around it: at the first tower of a new match, too.
#[test]
fn a_building_is_on_the_land_around_it() {
    let Some(mut g) = game("Map/Multiplayer/Borderline.map") else { return };
    g.step(&[]);
    let mut under = 0;
    let houses: Vec<(Id, u8, Pos)> = g.entities.iter().filter(|e| e.alive && matches!(e.kind, Kind::Building(_))).map(|e| (e.id, e.owner, e.pos)).collect();
    assert!(!houses.is_empty());
    for (id, owner, at) in houses {
        let near = g.ground_meant(owner, at);
        assert!(g.entity_eco(id) != 0 && g.eco_of(near) == g.entity_eco(id), "{at:?} {near:?}");
        under += u32::from(g.eco_of(at) == 0);
        // (somebody else's land stays what it is)
        assert_eq!(g.ground_meant(owner + 1, at), at);
    }
    assert!(under > 0);
}

#[test]
fn grain_mill_bakery_chain() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let farm = place_where(&mut g, 1, "GRAINFARM", 60, |g, p| {
        in_area(g, "GRAINFARM", p, |g, i| {
            g.world.ground[i] >> 4 == 1 && g.world.flags[i] & 0x7F == 0 && g.world.owner[i] == 1
        }) >= 60
    })
    .expect("grain farm site");
    let mill = place(&mut g, 1, "MILL");
    let bakery = place(&mut g, 1, "BAKERY");
    give(&mut g, 1, gd("SCYTHE"), 1);
    give(&mut g, 1, gd("WATER"), 8);
    let (grain, flour, bread) = (gd("GRAIN"), gd("FLOUR"), gd("BREAD"));
    let mut stirs = [Vec::new(), Vec::new()];
    let t = (0..20_000).find(|_| {
        run(&mut g, 1);
        for (house, what) in &g.stirs {
            if let Some(i) = [mill, bakery].iter().position(|h| h == house) {
                stirs[i].push(*what);
            }
        }
        produced(&g, 1, bread) >= 2
    });
    eprintln!(
        "bread after {t:?}: grain {} flour {} bread {}\n  farm {}\n  mill {}\n  bakery {}",
        produced(&g, 1, grain),
        produced(&g, 1, flour),
        produced(&g, 1, bread),
        describe(&g, farm),
        describe(&g, mill),
        describe(&g, bakery)
    );
    let crops = g
        .entities
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Deco(d) if d.obj == 209 || d.obj == 210))
        .count();
    eprintln!("growing wheat entities {crops}");
    assert!(t.is_some(), "bread produced from grain the farm grew");
    // the wheel turns while the miller works, the baker heats his oven and opens it twice
    let [wheel, oven] = stirs;
    assert!(wheel.len() >= 4 && wheel.chunks(2).all(|c| [22, 32].starts_with(c)), "{wheel:?}");
    let round = [23, 4, 43, 17, 23, 27, 5, 43];
    assert!(oven.len() > round.len() && oven.chunks(round.len()).all(|c| round.starts_with(c)), "{oven:?}");
}

#[test]
fn water_works_draw_from_river() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let Some(ww) = place_where(&mut g, 1, "WATERWORKHUT", 74, |g, p| {
        in_area(g, "WATERWORKHUT", p, |g, i| g.world.ground[i] >> 4 == 6) >= 1
    }) else {
        eprintln!("no river in reach on this map");
        return;
    };
    let water = gd("WATER");
    let t = run_until(&mut g, 6000, |g| produced(g, 1, water) >= 2);
    eprintln!("water after {t:?}: {}", describe(&g, ww));
    assert!(t.is_some());
}

/// A new working area lies around the flag, and water counts where the worker can get to it.
#[test]
fn working_area_at_the_flag() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    for name in ["WATERWORKHUT", "FISHERHUT", "HUNTERHUT", "WOODCUTTERHUT", "STONECUTTERHUT", "FORESTERHUT", "GRAINFARM"] {
        let flag = g.building_info(g.players[0].tribe, bt(name)).unwrap().flag;
        assert_eq!(g.first_work_center(1, bt(name)), Some((flag.0 as i32, flag.1 as i32)), "{name}");
    }
    run(&mut g, 1);
    let start = g.players[0].start;
    let eco = g.eco_of(start);
    let water = |g: &mut Game, own: bool| {
        let near = Spiral::get().up_to(70).iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
        let c = near.into_iter().find(|&c| g.world.inside(c) && (g.eco_of(c) == eco) == own && g.world.deco[g.world.idx(c)] == 0).unwrap();
        let i = g.world.idx(c);
        g.world.ground[i] = 0x60;
        g.search_target_ok(wusel_game::nature::Search::Water, c, eco)
    };
    assert_eq!([water(&mut g, true), water(&mut g, false)], [true, false]);
}

/// Sum of resource amounts of `kind` within 4 cells of `p`.
fn deposit(g: &Game, p: Pos, kind: u8) -> u32 {
    Spiral::get()
        .up_to(5)
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .filter(|&c| g.world.inside(c))
        .map(|c| g.world.resource[g.world.idx(c)])
        .filter(|r| r >> 4 == kind)
        .map(|r| (r & 15) as u32)
        .sum()
}

/// A mine on a deposit produces while fed; deposits deplete.
fn mine_test(map: &str, mine: &str, kind: u8, out: &str) {
    let Some(mut g) = game(map) else {
        return;
    };
    // the richest site near the start
    let start = g.players[0].start;
    let best = Spiral::get()
        .up_to(74)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .filter(|&p| g.check_build(1, bt(mine), p).is_some())
        .map(|p| (deposit(&g, p, kind), p))
        .max_by_key(|x| (x.0, std::cmp::Reverse((x.1.y, x.1.x))));
    let Some((_, at)) = best.filter(|b| b.0 >= 30) else {
        eprintln!("{map}: no {mine} site with a deposit");
        return;
    };
    let m = g.place_finished_building(1, bt(mine), at).unwrap();
    let at = g.entities.get(m).unwrap().pos;
    let before = deposit(&g, at, kind);
    give(&mut g, 1, gd("PICKAXE"), 1);
    for f in ["BREAD", "FISH", "MEAT"] {
        give(&mut g, 1, gd(f), 8);
    }
    let og = gd(out);
    let t = run_until(&mut g, 12_000, |g| produced(g, 1, og) >= 4);
    let after = deposit(&g, at, kind);
    eprintln!(
        "{mine}: 4 {out} after {t:?}, deposit {before} -> {after}, productivity {}%\n  {}",
        g.mine_productivity(m),
        describe(&g, m)
    );
    assert!(t.is_some(), "{mine} produces {out}");
    assert!(after <= before - 4, "deposit depleted");
    let b = g.entities.building(m).unwrap();
    assert!(b.history_len > 0);
}

#[test]
fn coal_mine() {
    mine_test("Map/Campaign/viking01.map", "COALMINE", 1, "COAL");
}

#[test]
fn iron_mine() {
    mine_test("Map/Campaign/viking01.map", "IRONMINE", 2, "IRONORE");
}

#[test]
fn stone_mine() {
    mine_test("Map/Campaign/viking01.map", "STONEMINE", 5, "STONE");
}

/// A map with no stone in its rock or too few for everybody gets some below the rock, where nothing
/// else is; others stay.
#[test]
fn poor_maps_get_stones_below_the_rock() {
    use wusel_game::granite::STONES;
    for map in ["Map/Multiplayer/Treasure Island.map", "Map/Singleplayer/Fortress.map"] {
        let Some(mut g) = game(map) else { return };
        let before = g.world.resource.clone();
        // (two have enough on Treasure Island, but nothing is in the rock)
        for few in [1, 2] {
            let mut g = game(map).unwrap();
            let there = g.stones();
            assert!(g.enrich_rock(few) >= 4 && g.stones() > there, "{map}");
        }
        let players = (g.stones() / STONES + 1).max(2);
        let amount = g.enrich_rock(players);
        assert!((4..=12).contains(&amount), "{map}: {amount}");
        let changed = (0..before.len()).filter(|&i| g.world.resource[i] != before[i]);
        let is_right = |i: usize| before[i] & 15 == 0 && g.world.ground[i] == 0x20 && g.world.resource[i] == 0x50 | amount;
        assert!(changed.clone().all(is_right) && changed.count() > 100, "{map}");
        println!("{map}: {} stones for {players} now, {amount} each", g.stones());
        // the same again on any machine, and no more than once
        let mut again = game(map).unwrap();
        again.enrich_rock(players);
        assert_eq!(again.world.resource, g.world.resource);
        assert!(g.stones() < players * STONES || g.enrich_rock(players) == 0);
    }
    let Some(mut g) = game("Map/Multiplayer/Rush Me.map") else { return };
    let (before, players) = (g.world.resource.clone(), g.stones() / STONES);
    assert_eq!((g.enrich_rock(players), g.world.resource == before), (0, true));
}

#[test]
fn gold_mine() {
    mine_test("Map/Campaign/maya01.map", "GOLDMINE", 3, "GOLDORE");
}

#[test]
fn smelter_and_smiths() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let smelt = place(&mut g, 1, "SMELTIRON");
    let tools = place(&mut g, 1, "TOOLSMITH");
    let weapons = place(&mut g, 1, "WEAPONSMITH");
    give(&mut g, 1, gd("HAMMER"), 2);
    give(&mut g, 1, gd("COAL"), 32);
    give(&mut g, 1, gd("IRONORE"), 16);
    let (bar, saw, sword, bow) = (gd("IRONBAR"), gd("SAW"), gd("SWORD"), gd("BOW"));
    // weapons go to a storage so the smith's piles never fill up
    let store = place(&mut g, 1, "STORAGEAREA");
    for w in [sword, bow, gd("ARMOR")] {
        cmd(
            &mut g,
            Command::SetStorageAccept {
                id: store,
                good: w,
                on: true,
            },
        );
    }
    // no tool orders: the toolsmith idles; the weaponsmith makes swords and bows
    let t = run_until(&mut g, 15_000, |g| {
        produced(g, 1, sword) + produced(g, 1, bow) >= 4
    });
    eprintln!(
        "4 weapons after {t:?}: bars {} swords {} bows {}\n  smelter {}\n  toolsmith {}\n  weaponsmith {}",
        produced(&g, 1, bar),
        produced(&g, 1, sword),
        produced(&g, 1, bow),
        describe(&g, smelt),
        describe(&g, tools),
        describe(&g, weapons)
    );
    assert!(t.is_some(), "weapons made from smelted iron");
    assert_eq!(g.output_total(tools), 0, "no tools without orders");
    let (s, b) = (produced(&g, 1, sword), produced(&g, 1, bow));
    assert!(
        s.abs_diff(b) <= 1,
        "50/50 automatic shares: {s} swords, {b} bows"
    );
    // two saws ordered: exactly two are made
    cmd(
        &mut g,
        Command::SetToolOrder {
            player: 1,
            good: saw,
            count: 2,
        },
    );
    give(&mut g, 1, gd("IRONBAR"), 8);
    let t = run_until(&mut g, 8000, |g| produced(g, 1, saw) >= 2);
    run(&mut g, 2000);
    eprintln!("saws after {t:?}: {}", produced(&g, 1, saw));
    assert_eq!(produced(&g, 1, saw), 2);
    assert_eq!(g.players[0].tool_orders[saw as usize], 0);
    // an explicit weapon order beats the automatic shares
    let armor = gd("ARMOR");
    cmd(
        &mut g,
        Command::SetWeaponOrder {
            player: 1,
            good: armor,
            count: 1,
        },
    );
    let t = run_until(&mut g, 8000, |g| produced(g, 1, armor) >= 1);
    assert!(t.is_some(), "ordered armor made");
}

/// A work-up building turns its inputs into its product.
fn workup(map: &str, building: &str, inputs: &[&str], out: &str) {
    let Some(mut g) = game(map) else {
        return;
    };
    let b = place(&mut g, 1, building);
    for i in inputs {
        give(&mut g, 1, gd(i), 4);
    }
    let o = gd(out);
    let t = run_until(&mut g, 6000, |g| produced(g, 1, o) >= 2);
    eprintln!("{map} {building}: 2 {out} after {t:?}: {}", describe(&g, b));
    assert!(t.is_some(), "{building} makes {out}");
}

#[test]
fn workup_buildings() {
    workup(
        "Map/Campaign/roman01.map",
        "SMELTGOLD",
        &["COAL", "GOLDORE"],
        "GOLDBAR",
    );
    workup(
        "Map/Campaign/roman01.map",
        "AMMOMAKERHUT",
        &["STONE"],
        "AMMO",
    );
    workup(
        "Map/Campaign/maya01.map",
        "AMMOMAKERHUT",
        &["COAL", "SULFUR"],
        "GUNPOWDER",
    );
    // two steps of the Trojan's work have no name in the game's files: walks in the house
    workup(
        "Map/Campaign/AO_trojan01.map",
        "AMMOMAKERHUT",
        &["SULFUR", "LOG", "COAL"],
        "EXPLOSIVEARROW",
    );
    workup(
        "Map/Campaign/viking01.map",
        "SAWMILL",
        &["LOG", "SAW"],
        "BOARD",
    );
}

#[test]
fn charcoal_maker_burns_six_logs_per_coal() {
    let Some(mut g) = game("Map/Campaign/viking01.map") else {
        return;
    };
    let cm = place(&mut g, 1, "CHARCOALMAKER");
    let log = gd("LOG");
    let logs = |g: &Game| g.stock(1)[log as usize] + g.count_carrying(1, log);
    let before = logs(&g);
    give(&mut g, 1, log, 16);
    let coal = gd("COAL");
    let t = run_until(&mut g, 15_000, |g| produced(g, 1, coal) >= 2);
    let used = before + 16 - logs(&g);
    eprintln!("2 coal after {t:?}, {used} logs used: {}", describe(&g, cm));
    assert!(t.is_some(), "charcoal made");
    // 6 logs per coal (the next cycle may have taken one more)
    assert!((12..=13).contains(&used), "{used} logs for 2 coal");
}

#[test]
fn animal_ranch_and_slaughterhouse() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let ranch = place(&mut g, 1, "ANIMALRANCH");
    assert_eq!(g.entities.building(ranch).unwrap().counter, 1, "one is there from the start");
    let sl = place(&mut g, 1, "SLAUGHTERHOUSE");
    give(&mut g, 1, gd("AXE"), 1);
    give(&mut g, 1, gd("GRAIN"), 24);
    give(&mut g, 1, gd("WATER"), 24);
    let (sheep, meat) = (gd("SHEEP"), gd("MEAT"));
    let mut herd = 1;
    let t = run_until(&mut g, 20_000, |g| {
        let b = g.entities.building(ranch).unwrap();
        // a new one is there as soon as they begin to feed them, not when they are done
        assert!(b.counter <= herd || b.role == RoleState::Working, "{} after {herd}", b.counter);
        herd = b.counter;
        produced(g, 1, meat) >= 1
    });
    eprintln!(
        "meat after {t:?}: sheep {}\n  ranch {}\n  slaughter {}",
        produced(&g, 1, sheep),
        describe(&g, ranch),
        describe(&g, sl)
    );
    assert!(t.is_some(), "sheep raised and slaughtered");
}

#[test]
fn donkey_ranch_breeds_donkeys() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let ranch = place(&mut g, 1, "DONKEYRANCH");
    give(&mut g, 1, gd("GRAIN"), 32);
    give(&mut g, 1, gd("WATER"), 32);
    let t = run_until(&mut g, 25_000, |g| g.count_settlers(1, 60) >= 1);
    eprintln!("donkey after {t:?}: {}", describe(&g, ranch));
    assert!(t.is_some(), "a donkey walked out");
}

#[test]
fn temples_give_mana() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let small = place(&mut g, 1, "SMALLTEMPLE");
    give(&mut g, 1, gd("WINE"), 3);
    let t = run_until(&mut g, 8000, |g| g.players[0].mana >= 3);
    eprintln!("3 mana after {t:?}: {}", describe(&g, small));
    assert!(t.is_some(), "offerings give mana");
    let before = g.players[0].mana;
    let big = place(&mut g, 1, "BIGTEMPLE");
    let per_big = rules().config.int("MAGIC", "ManaPerBigTemple", 8) as u32;
    assert_eq!(g.players[0].mana, before + per_big);
    assert_eq!(g.players[0].mana_total, before + per_big);
    let t = run_until(&mut g, 400, |g| g.count_settlers(1, 45) >= 1);
    eprintln!("priest after {t:?}: {}", describe(&g, big));
    assert!(t.is_some(), "the big temple releases a priest");
    // everybody who comes out obeys
    run_until(&mut g, 2000, |g| g.entities.building(big).unwrap().to_release == 0);
    let priests: Vec<Id> = g.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Settler(s) if s.stype == 45)).map(|e| e.id).collect();
    assert!(!priests.is_empty() && priests.iter().all(|id| g.mil.units.contains_key(id)), "{} priests", priests.len());
    // (also those of a savegame from when they did not)
    g.mil.units.remove(&priests[0]);
    g.entities.settler_mut(priests[0]).unwrap().activity = Activity::Idle;
    run(&mut g, 20);
    assert!(g.mil.units.contains_key(&priests[0]));
}

fn rawness(g: &Game, p: Pos) -> i32 {
    let h = |q: Pos| g.world.height[g.world.idx(q)] as i32;
    [((1, 0), (-1, 0)), ((1, 1), (-1, -1)), ((0, 1), (0, -1))]
        .iter()
        .map(|&((ax, ay), (bx, by))| (h(p.offset(ax, ay)) - h(p.offset(bx, by))).abs())
        .max()
        .unwrap()
}

/// A farm grows and harvests its crop, the work-up building turns it into
/// the temple offering.
fn crop_chain(
    map: &str,
    farm: &str,
    seed_ok: fn(&Game, Pos) -> bool,
    crop: &str,
    maker: &str,
    drink: &str,
) {
    let Some(mut g) = game(map) else {
        return;
    };
    let Some(f) = place_where(&mut g, 1, farm, 74, |g, p| {
        let info = g.building_info(g.players[0].tribe, bt(farm)).unwrap();
        let (x, y) = g.first_work_center(1, bt(farm)).unwrap();
        let c = p.offset(x, y);
        Spiral::get()
            .up_to(info.working_area_radius as usize)
            .iter()
            .map(|e| c.offset(e.dx as i32, e.dy as i32))
            .filter(|&q| {
                let i = g.world.idx(q);
                g.world.owner[i] == 1 && g.world.flags[i] & 0x7F == 0 && seed_ok(g, q)
            })
            .count()
            >= 12
    }) else {
        eprintln!("{map}: no {farm} site");
        return;
    };
    let m = place(&mut g, 1, maker);
    give(&mut g, 1, gd("WATER"), 16);
    let (c, d) = (gd(crop), gd(drink));
    let t = run_until(&mut g, 25_000, |g| produced(g, 1, d) >= 1);
    eprintln!(
        "{map}: {drink} after {t:?}, {crop} {}\n  farm {}\n  maker {}",
        produced(&g, 1, c),
        describe(&g, f),
        describe(&g, m)
    );
    assert!(t.is_some(), "{farm} → {maker} chain");
}

#[test]
fn maya_agave_tequila() {
    crop_chain(
        "Map/Campaign/maya01.map",
        "AGAVEFARMERHUT",
        |g, q| g.world.ground[g.world.idx(q)] >> 4 == 4 && rawness(g, q) <= 7,
        "AGAVE",
        "TEQUILAMAKERHUT",
        "TEQUILA",
    );
}

#[test]
fn trojan_sunflower_oil() {
    crop_chain(
        "Map/Campaign/AO_trojan01.map",
        "SUNFLOWERFARMERHUT",
        |g, q| g.world.ground[g.world.idx(q)] >> 4 == 1 && rawness(g, q) <= 7,
        "SUNFLOWER",
        "SUNFLOWEROILMAKERHUT",
        "SUNFLOWEROIL",
    );
}

#[test]
fn viking_beekeeper_mead() {
    crop_chain(
        "Map/Campaign/viking01.map",
        "BEEKEEPERHUT",
        |_, _| true,
        "HONEY",
        "MEADMAKERHUT",
        "MEAD",
    );
}

#[test]
fn roman_vineyard() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let ok = |g: &Game, q: Pos| {
        let i = g.world.idx(q);
        g.world.ground[i] >> 4 == 1 && rawness(g, q) > 7 && g.world.shade[i] & 15 >= 8
    };
    let Some(v) = place_where(&mut g, 1, "VINYARD", 74, |g, p| {
        in_area(g, "VINYARD", p, |g, i| {
            let q = g.world.pos(i);
            g.world.owner[i] == 1 && g.world.flags[i] & 0x7F == 0 && ok(g, q)
        }) >= 3
    }) else {
        eprintln!("roman01: no vineyard slope");
        return;
    };
    let wine = gd("WINE");
    let t = run_until(&mut g, 15_000, |g| produced(g, 1, wine) >= 1);
    eprintln!("wine after {t:?}: {}", describe(&g, v));
    assert!(t.is_some(), "vines planted and harvested");
}

#[test]
fn fisher_catches_and_depletes() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let fishy = |g: &Game, i: usize| {
        let r = g.world.resource[i];
        let fam = g.world.ground[i] >> 4;
        (fam == 0 || fam == 6) && r >> 4 == 0 && r & 15 > 0
    };
    // a shore cell of our land within 2 cells of fish, in the working area
    let shore = |g: &Game, i: usize| {
        let q = g.world.pos(i);
        g.world.owner[i] == 1 && g.world.flags[i] & 1 == 0 && g.fish_cell(q).is_some()
    };
    // the map's own fisher hut of player 1, else a new one at the shore
    let existing = g
        .entities
        .iter()
        .find(|e| {
            e.owner == 1 && matches!(&e.kind, Kind::Building(b) if b.btype == bt("FISHERHUT"))
        })
        .map(|e| e.id);
    let Some(f) = existing.or_else(|| {
        place_where(&mut g, 1, "FISHERHUT", 74, |g, p| {
            in_area(g, "FISHERHUT", p, shore) >= 3
        })
    }) else {
        eprintln!("roman01: no fishing water");
        return;
    };
    // (of all waters: they swim from one cell to the next)
    let fish_total = |g: &Game| -> u32 { (0..g.world.cells()).filter(|&i| fishy(g, i)).map(|i| u32::from(g.world.resource[i] & 15)).sum() };
    let before = fish_total(&g);
    give(&mut g, 1, gd("ROD"), 1);
    // the map has its own fisher: count this hut's catches
    let caught = |g: &Game| {
        g.entities.building(f).map_or(0, |b| {
            b.piles
                .iter()
                .filter_map(|&p| g.entities.pile(p))
                .map(|p| (p.amount + p.leaving) as u32)
                .sum::<u32>()
        })
    };
    let t = run_until(&mut g, 12_000, |g| caught(g) >= 3);
    eprintln!(
        "3 fish after {t:?}, water fish {before} -> {}: {}",
        fish_total(&g),
        describe(&g, f)
    );
    assert!(t.is_some(), "fisher catches fish");
    assert!(fish_total(&g) <= before - 3, "fish removed from the water");
}

#[test]
fn strikes_without_beds() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let strikers = |g: &Game| {
        g.entities
            .iter()
            .filter(|e| matches!(&e.kind, Kind::Settler(s) if s.strike))
            .count()
    };
    run(&mut g, 1000); // initial digger/builder conversions
    assert_eq!(strikers(&g), 0);
    let carriers = g.count_settlers(1, 1) as u32;
    g.players[0].beds = carriers - 3;
    run(&mut g, 32);
    eprintln!(
        "carriers {carriers} -> {}, beds {}, strikers {}",
        g.count_settlers(1, 1),
        g.players[0].beds,
        strikers(&g)
    );
    assert_eq!(strikers(&g), 3, "everybody without a bed, at once");
    let signs = |g: &Game, anim: &str| {
        let part = g.rules().names().g(anim) as u16;
        g.entities.iter().filter(|e| matches!(&e.kind, Kind::Settler(s) if s.strike && s.anim == part)).count()
    };
    assert_eq!(signs(&g, "C_STRIKE1"), 3, "they raise their signs");
    run(&mut g, 100);
    assert_eq!(signs(&g, "C_STRIKE2"), 3, "and wave them");
    // strikers are never chosen for a job
    let busy_striker = g
        .entities
        .iter()
        .any(|e| matches!(&e.kind, Kind::Settler(s) if s.strike && !s.is_idle()));
    assert!(!busy_striker);
    g.players[0].beds = carriers + 100;
    run(&mut g, 32);
    assert_eq!(strikers(&g), 0);
}

#[test]
fn demolish_refunds_half_the_cost() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let b = place(&mut g, 1, "SAWMILL"); // Roman: 4 stone, 3 boards
    run(&mut g, 10);
    let ground = |g: &Game, good: u8| -> u32 {
        g.entities
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Pile(p) if p.role == PileRole::Anywhere && p.good == good && e.alive => {
                    Some(p.amount as u32)
                }
                _ => None,
            })
            .sum()
    };
    cmd(&mut g, Command::Demolish { id: b });
    assert_eq!(ground(&g, gd("STONE")), 2);
    assert_eq!(ground(&g, gd("BOARD")), 1);
}

#[test]
fn specialist_wishes() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    give(&mut g, 1, gd("HAMMER"), 1);
    run(&mut g, 200);
    let geologists = |g: &Game| g.count_settlers(1, 49);
    cmd(
        &mut g,
        Command::WantSpecialists {
            player: 1,
            stype: 49,
            delta: 1,
        },
    );
    let t = run_until(&mut g, 3000, |g| geologists(g) == 1);
    assert!(t.is_some(), "a carrier became a geologist");
    let t = run_until(&mut g, 600, |g| {
        g.entities
            .iter()
            .any(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == 49 && s.is_idle()))
    });
    assert!(t.is_some());
    cmd(
        &mut g,
        Command::WantSpecialists {
            player: 1,
            stype: 49,
            delta: -1,
        },
    );
    run(&mut g, 40);
    assert_eq!(geologists(&g), 0, "back to carrier");
    assert_eq!(g.players[0].want_special[3], 0);
}

/// Place a mine of `name` on the richest deposit near the start.
fn place_mine(g: &mut Game, name: &str, kind: u8) -> Option<Id> {
    let start = g.players[0].start;
    let (_, at) = Spiral::get()
        .up_to(74)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .filter(|&p| g.check_build(1, bt(name), p).is_some())
        .map(|p| (deposit(g, p, kind), p))
        .max_by_key(|x| (x.0, std::cmp::Reverse((x.1.y, x.1.x))))?;
    g.place_finished_building(1, bt(name), at)
}

/// A click means the nearest house that fits, up to five steps from its own place.
#[test]
fn the_nearest_house_around_a_click() {
    let Some(mut g) = game("Map/Campaign/viking01.map") else { return };
    let mine = place_mine(&mut g, "COALMINE", 1).unwrap();
    let at = g.entities.get(mine).unwrap().pos;
    let only = |id: Id| id == mine;
    for (roof, found) in [(at, true), (at.offset(-2, -5), true), (at.offset(0, 5), true), (at.offset(-3, -6), false)] {
        assert_eq!(g.nearest_house(roof, 5, only).is_some(), found, "{roof:?}, mine {at:?}");
    }
    assert_eq!(g.nearest_house(at, 5, |_| true), Some(mine));
    assert_eq!(g.nearest_house(at, 5, |_| false), None);
}

/// The Romans' ore carts are painted where they come out of the house; the other peoples' miners
/// walk out of the door.
#[test]
fn ore_carts_come_out_of_the_mine() {
    for (tribe, from_the_house) in [(0, true), (1, false)] {
        let Some(mut g) = game("Map/Campaign/viking01.map") else { return };
        g.players[0].tribe = tribe;
        for id in g.entities.iter().map(|e| e.id).collect::<Vec<_>>() {
            g.entities.get_mut(id).unwrap().tribe = tribe;
        }
        let mine = place_mine(&mut g, "COALMINE", 1).unwrap();
        give(&mut g, 1, gd("PICKAXE"), 1);
        give(&mut g, 1, gd("BREAD"), 8);
        let working = |g: &Game| matches!(g.entities.building(mine).unwrap().role, RoleState::Working);
        // (the houses of the map itself keep doors that are not this people's)
        let works = (0..4000).any(|_| {
            g.step(&[]);
            working(&g)
        });
        assert!(works, "the miner works");
        let house = g.entities.get(mine).unwrap().pos;
        let miner = g.entities.building(mine).unwrap().worker;
        let miner = g.entities.settler(miner).unwrap();
        let begin = if from_the_house { miner.vpos.unwrap() } else { miner.from };
        assert_eq!(begin == house, from_the_house, "people {tribe}: {begin:?}, house {house:?}");
    }
}

#[test]
fn supply_distribution_shares_bread() {
    let Some(mut g) = game("Map/Campaign/viking01.map") else {
        return;
    };
    let coal = place_mine(&mut g, "COALMINE", 1).unwrap();
    let stone = place_mine(&mut g, "STONEMINE", 5).unwrap();
    give(&mut g, 1, gd("PICKAXE"), 2);
    give(&mut g, 1, gd("BREAD"), 24);
    let (ct, st) = (bt("COALMINE") as usize, bt("STONEMINE") as usize);
    let d0 = (g.players[0].delivered[ct], g.players[0].delivered[st]);
    let t = run_until(&mut g, 8000, |g| {
        g.players[0].delivered[ct] + g.players[0].delivered[st] - d0.0 - d0.1 >= 10
    });
    let (c, s) = (
        g.players[0].delivered[ct] - d0.0,
        g.players[0].delivered[st] - d0.1,
    );
    eprintln!(
        "after {t:?}: coal mine {c}, stone mine {s}\n  {}\n  {}",
        describe(&g, coal),
        describe(&g, stone)
    );
    assert!(t.is_some());
    // both are served (the 80: 20 ratio only decides between requests
    // that meet in the same pass)
    assert!(c > 0 && s > 0, "{c} : {s}");
    // weight 0: the stone mine gets nothing more
    cmd(
        &mut g,
        Command::SetSupplyWeight {
            player: 1,
            btype: st as u16,
            good: gd("BREAD"),
            weight: 0,
        },
    );
    let before = g.players[0].delivered[st];
    run(&mut g, 4000);
    assert_eq!(g.players[0].delivered[st], before);
}

/// Only what the sliders gave out counts for the shares: iron ore, which nobody shares out, does
/// not use up a smelter's coal.
#[test]
fn goods_without_shares_do_not_count() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let smelter = place(&mut g, 1, "SMELTIRON");
    let kind = bt("SMELTIRON") as usize;
    let holds = |g: &Game, good: u8| {
        let piles = &g.entities.building(smelter).unwrap().piles;
        piles.iter().filter_map(|&p| g.entities.pile(p)).filter(|p| p.good == good).map(|p| p.amount).sum::<u8>()
    };
    let (ore, coal) = (gd("IRONORE"), gd("COAL"));
    give(&mut g, 1, ore, 8);
    run_until(&mut g, 4000, |g| holds(g, ore) >= 3).expect("ore is brought");
    // (some coal may lie on the map from the start: each unit counts once, when its carrier sets off)
    let brought = g.players[0].delivered[kind];
    let piles = g.entities.building(smelter).unwrap().piles.clone();
    let coming: u32 = (piles.iter().filter_map(|&p| g.entities.pile(p)))
        .filter(|p| p.good == coal)
        .map(|p| u32::from(p.coming))
        .sum();
    let had = u32::from(holds(&g, coal)) + coming + 1 + produced(&g, 1, gd("IRONBAR"));
    assert!(u32::from(brought) <= had, "{brought} of {had}");
    give(&mut g, 1, coal, 8);
    run_until(&mut g, 4000, |g| g.players[0].delivered[kind] >= brought + 3).expect("coal counts");
}

#[test]
fn ripe_crops_rot() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let start = g.players[0].start;
    let mut cells = Vec::new();
    for e in Spiral::get().up_to(40) {
        let p = start.offset(e.dx as i32, e.dy as i32);
        let i = g.world.idx(p);
        if cells.len() < 200
            && g.world.free(p)
            && g.world.deco[i] == 0
            && g.world.pile[i] == 0
            && g.world.flags[i] & 0x7F == 0
            && (p.x + p.y) % 3 == 0
        {
            g.world.deco[i] = 209; // a ripe (static) wheat, as placed by a map
            g.world.deco_stage[i] = 3;
            cells.push(i);
        }
    }
    let ripe = |g: &Game| {
        cells
            .iter()
            .filter(|&&i| g.world.deco[i] == 209 && g.world.deco_stage[i] == 3)
            .count()
    };
    run(&mut g, 2000); // one full cursor sweep: 12 % rot
    let left = ripe(&g);
    eprintln!("ripe wheat {} -> {left}", cells.len());
    assert!(left < cells.len() * 95 / 100 && left > cells.len() * 75 / 100);
    run(&mut g, 31 * 32);
    let gone = cells.iter().filter(|&&i| g.world.deco[i] == 0).count();
    assert!(gone > 0, "rotten wheat disappears");
}

#[test]
fn min_carriers_command() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let n = g.count_settlers(1, 1) as u16;
    cmd(
        &mut g,
        Command::SetMinCarriers {
            player: 1,
            count: 2,
        },
    );
    assert_eq!(g.players[0].min_carriers, 5);
    cmd(
        &mut g,
        Command::SetMinCarriers {
            player: 1,
            count: 999,
        },
    );
    assert_eq!(g.players[0].min_carriers, n.max(5));
}

/// A mixed economy (storage, farm chain, mine, smiths) is deterministic
/// and resumes identically from a snapshot.
#[test]
fn economy_deterministic_and_resumable() {
    let Some(mut a) = game("Map/Campaign/viking01.map") else {
        return;
    };
    let store = place(&mut a, 1, "STORAGEAREA");
    place(&mut a, 1, "GRAINFARM");
    place(&mut a, 1, "MILL");
    place(&mut a, 1, "CHARCOALMAKER");
    place(&mut a, 1, "WEAPONSMITH");
    place_mine(&mut a, "COALMINE", 1);
    give(&mut a, 1, gd("SCYTHE"), 1);
    give(&mut a, 1, gd("PICKAXE"), 1);
    give(&mut a, 1, gd("HAMMER"), 1);
    give(&mut a, 1, gd("BREAD"), 8);
    give(&mut a, 1, gd("IRONBAR"), 8);
    give(&mut a, 1, gd("LOG"), 16);
    for good in ["FLOUR", "COAL", "SWORD", "BOW"] {
        a.apply(
            1,
            &Command::SetStorageAccept {
                id: store,
                good: gd(good),
                on: true,
            },
        );
    }
    let mut b = a.clone();
    run(&mut a, 6000);
    run(&mut b, 3000);
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    // the incrementally updated tiling equals a fresh one
    let (ta, tb) = (b.tiling.as_ref().unwrap(), c.tiling.as_ref().unwrap());
    assert!(ta.tile_of == tb.tile_of && ta.tiles.len() == tb.tiles.len());
    run(&mut c, 3000);
    let p = &a.players[0];
    eprintln!(
        "produced: flour {} coal {} swords {} bows {}; stored {:?}",
        p.produced[gd("FLOUR") as usize],
        p.produced[gd("COAL") as usize],
        p.produced[gd("SWORD") as usize],
        p.produced[gd("BOW") as usize],
        a.storage_contents(store)
    );
    assert!(p.produced[gd("COAL") as usize] > 0);
    assert_eq!(a.state_hash(), c.state_hash());
}

#[test]
fn transport_priority_and_supply_defaults() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else {
        return;
    };
    let p = &g.players[0];
    let s = |b: &str, good: &str| p.supply.get(&(bt(b), gd(good))).copied();
    assert_eq!(s("COALMINE", "BREAD"), Some(80));
    assert_eq!(s("STONEMINE", "BREAD"), Some(20));
    assert_eq!(s("GOLDMINE", "FISH"), Some(100));
    assert_eq!(s("IRONMINE", "MEAT"), Some(50));
    assert_eq!(s("MILL", "GRAIN"), Some(40));
    assert_eq!(s("WEAPONSMITH", "IRONBAR"), Some(40));
    assert_eq!(s("SMELTIRON", "COAL"), Some(25));
    let board = gd("BOARD");
    let wine = gd("WINE");
    assert_eq!(g.players[0].transport[0], board);
    cmd(
        &mut g,
        Command::MoveTransportPriority {
            player: 1,
            good: wine,
            to: PriorityMove::Top,
        },
    );
    assert_eq!(g.players[0].transport[0], wine);
    assert_eq!(g.players[0].transport[1], board);
    cmd(
        &mut g,
        Command::MoveTransportPriority {
            player: 1,
            good: wine,
            to: PriorityMove::Down,
        },
    );
    assert_eq!(&g.players[0].transport[..2], &[board, wine]);
    cmd(
        &mut g,
        Command::MoveTransportPriority {
            player: 1,
            good: board,
            to: PriorityMove::Bottom,
        },
    );
    assert_eq!(*g.players[0].transport.last().unwrap(), board);
    assert_eq!(g.players[0].transport.len(), 28);
}

/// What somebody has set in one match is set again in another by ordinary orders.
#[test]
fn habits_go_along() {
    use wusel_game::habits::{Habits, PARTS, Part, Weapons};
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    let fresh = g.habits_of(1).unwrap();
    assert!(PARTS.iter().all(|p| *p == Part::Trades || fresh.is_usual(*p)), "{fresh:?}");
    assert!(g.orders_for(1, &fresh, &PARTS).is_empty());
    let (wine, saw, bow, sword) = (gd("WINE"), gd("SAW"), gd("BOW"), gd("SWORD"));
    let (mill, builder) = (bt("MILL"), wusel_game::ids::settler::BUILDER);
    // (the first ones may still be on their way to the trade)
    let there = fresh.trades.iter().find(|t| t.0 == builder).map_or(0, |t| t.1);
    let orders = [
        Command::MoveTransportPriority { player: 1, good: wine, to: PriorityMove::Top },
        Command::MoveTransportPriority { player: 1, good: saw, to: PriorityMove::Up },
        Command::SetSupplyWeight { player: 1, btype: mill, good: gd("GRAIN"), weight: 90 },
        Command::SetWeaponPercent { player: 1, good: bow, percent: 80 },
        Command::SetWeaponOrder { player: 1, good: sword, count: 100 },
        Command::SetAutoWeapons { player: 1, on: false },
        Command::SetToolOrder { player: 1, good: saw, count: 2 },
        Command::SetMinCarriers { player: 1, count: 9 },
        Command::WantSpecialists { player: 1, stype: builder, delta: 3 },
    ];
    let mut set = g.clone();
    orders.into_iter().for_each(|c| set.apply(1, &c));
    let habits = set.habits_of(1).unwrap();
    assert_eq!(habits.shares, [(mill, gd("GRAIN"), 90)]);
    assert_eq!(habits.weapons, Weapons { by_shares: Some(false), shares: vec![(bow, 80), (sword, 50)], orders: vec![(sword, 100)] });
    assert_eq!((habits.tools.as_slice(), habits.carriers), ([(saw, 2)].as_slice(), Some(9)));
    assert!(habits.trades.contains(&(builder, there + 3)));
    // kept in a file, and one part of it left out
    let kept: Habits = serde_json::from_str(&serde_json::to_string(&habits).unwrap()).unwrap();
    let some: Vec<Part> = PARTS.into_iter().filter(|p| *p != Part::Tools).collect();
    let mut without = g.clone();
    without.orders_for(1, &kept, &some).iter().for_each(|c| without.apply(1, c));
    assert_eq!(without.habits_of(1).unwrap(), Habits { tools: Vec::new(), ..habits.clone() });
    // all of it, as in a match: all orders in its first tick
    let all: Vec<(u8, Command)> = g.orders_for(1, &kept, &PARTS).into_iter().map(|c| (1, c)).collect();
    // (each good is moved at most once, everything else takes one order)
    let moves = all.iter().filter(|c| matches!(c.1, Command::MoveTransportPriority { .. })).count();
    assert!(moves < set.players[0].transport.len() && all.len() - moves <= 9, "{moves} moves of {} orders", all.len());
    g.step(&all);
    assert_eq!(g.players[0].transport, set.players[0].transport);
    assert!(g.orders_for(1, &kept, &PARTS).iter().all(|c| !matches!(c, Command::MoveTransportPriority { .. } | Command::SetSupplyWeight { .. } | Command::SetAutoWeapons { .. })));
}

/// Random maps (randmap.rs): every start has its own territory with
/// trees, quarry rocks and places for a woodcutter and a stonecutter,
/// and a mountain with coal and iron for mines nearby.
#[test]
fn random_map_start_areas() {
    let Some(d) = wusel_formats::install::find() else { return };
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    for p in [
        wusel_game::randmap::Params { seed: 4711, size: 320, land: 70, minerals: 10, mirror: 0, players: 2 },
        wusel_game::randmap::Params { seed: 12, size: 512, land: 30, minerals: 5, mirror: 3, players: 8 },
    ] {
        let map = wusel_formats::map::MapFile::parse(wusel_game::randmap::generate(&p)).unwrap();
        let g = wusel_game::game::Game::from_map(&map, rules.clone()).unwrap();
        for pl in 1..=p.players as u8 {
            let s = g.players[pl as usize - 1].start;
            let (mut trees, mut stones, mut wc, mut sc, mut coal, mut iron) = (0, 0, 0, 0, 0, 0);
            for e in wusel_game::grid::Spiral::get().up_to(40) {
                let c = s.offset(e.dx as i32, e.dy as i32);
                if !g.world.inside(c) {
                    continue;
                }
                let i = g.world.idx(c);
                let r = g.world.resource[i];
                let own = g.world.owner[i] == pl;
                match r >> 4 {
                    7 if own => trees += 1,
                    6 if own => stones += 1,
                    1 => coal += 1,
                    2 => iron += 1,
                    _ => {}
                }
                if own && g.check_build(pl, 1, c).is_some() {
                    wc += 1;
                }
                if own && g.check_build(pl, 3, c).is_some() {
                    sc += 1;
                }
            }
            let what = format!("{p:?} player {pl}: trees {trees} stones {stones} woodcutter spots {wc} stonecutter spots {sc} coal {coal} iron {iron}");
            eprintln!("{what}");
            assert!(trees >= 20 && stones >= 2 && wc >= 20 && sc >= 20 && coal >= 8 && iron >= 8, "{what}");
        }
    }
}

/// At game start the eco-sector orders up to 5 diggers and 5 builders. The
/// carriers come from the head of the carrier offer list, which the map's
/// settlers enter in map order as they are created: the last carriers the
/// map placed are the first to fetch shovel and hammer, not the first ones
/// (dark01: a group at the south-east edge of the settlement walks off to
/// the tool piles). Whoever a lookout tower has called before is not among them.
#[test]
fn startup_diggers_and_builders_are_the_last_placed_carriers() {
    use wusel_game::entity::Activity;
    let Some(mut g) = game("Map/Campaign/dark01.map") else { return };
    let want = (g.players[0].want_diggers + g.players[0].want_builders) as usize;
    assert!(want >= 4, "dark01 orders diggers/builders at start ({want})");
    let mut carriers: Vec<(u32, Id)> = g
        .entities
        .iter()
        .filter(|e| e.alive && e.owner == 1)
        .filter_map(|e| match &e.kind {
            Kind::Settler(s) if s.stype == 1 => Some((e.uid, e.id)),
            _ => None,
        })
        .collect();
    carriers.sort();
    let carrier_ids: Vec<Id> = carriers.iter().map(|c| c.1).collect();
    // two economy passes (every 16 ticks): one digger and one builder each
    run(&mut g, 33);
    let converting: Vec<Id> = g
        .entities
        .iter()
        .filter(|e| e.alive && e.owner == 1 && carrier_ids.contains(&e.id))
        .filter_map(|e| match &e.kind {
            Kind::Settler(s)
                if matches!(s.activity, Activity::Convert { profession: 2 | 3, .. })
                    || s.stype == 2
                    || s.stype == 3 =>
            {
                Some(e.id)
            }
            _ => None,
        })
        .collect();
    let posted: Vec<Id> = g
        .entities
        .iter()
        .filter(|e| e.alive && e.owner == 1)
        .filter_map(|e| match &e.kind {
            Kind::Building(b) if b.btype == wusel_game::military::bt::LOOKOUT => Some(b.worker),
            _ => None,
        })
        .collect();
    let last: Vec<Id> = carriers.iter().rev().map(|c| c.1).filter(|c| !posted.contains(c)).take(converting.len()).collect();
    assert!(converting.len() >= 2, "{converting:?}");
    for c in &converting {
        assert!(last.contains(c), "converted {converting:?}, last placed carriers {last:?}");
    }
}

/// Whoever works at a site goes when it is stopped, whatever is on its way there is left to
/// others, and it goes on where it was.
#[test]
fn a_stopped_site_lets_its_people_go() {
    let Some(mut g) = game("Map/Multiplayer/Arena.map") else { return };
    let t = bt("SAWMILL");
    let start = g.players[0].start;
    let at = Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx as i32, e.dy as i32)).find(|&p| g.check_build(1, t, p).is_some()).unwrap();
    cmd(&mut g, Command::Build { player: 1, btype: t, at });
    let id = g.world.map_obj[g.world.idx(at)];
    let site = |g: &Game| g.entities.building(id).unwrap().site.clone();
    let coming = |g: &Game| site(g).unwrap().piles.iter().filter_map(|p| g.entities.pile(*p)).map(|p| u32::from(p.coming)).sum::<u32>();
    let at_work = |g: &Game| {
        let of_site = |a: &wusel_game::entity::Activity| {
            use wusel_game::entity::Activity::{Build, Dig};
            matches!(a, Dig { site, .. } | Build { site, .. } if *site == id)
        };
        g.entities.iter().filter(|e| e.alive && matches!(&e.kind, Kind::Settler(s) if of_site(&s.activity))).count()
    };
    let stops = |g: &mut Game, what: &str| {
        assert!(at_work(g) > 0, "nobody works: {what}");
        let done = site(g).unwrap();
        cmd(g, Command::SetWorking { id, on: false });
        let s = site(g).unwrap();
        assert_eq!((s.diggers.len(), s.builders.len(), at_work(g), coming(g)), (0, 0, 0, 0), "{what}");
        run(g, 700);
        let s = site(g).unwrap();
        assert_eq!((s.level_left, s.work_done, at_work(g)), (done.level_left, done.work_done, 0), "{what}");
        cmd(g, Command::SetWorking { id, on: true });
    };
    run_until(&mut g, 4000, |g| site(g).is_some_and(|s| s.diggers.len() > 1 && coming(g) > 0)).expect("diggers and goods");
    stops(&mut g, "while the ground is levelled");
    run_until(&mut g, 9000, |g| site(g).is_some_and(|s| !s.builders.is_empty() && s.work_done > 0)).expect("builders");
    stops(&mut g, "while it is built");
    run_until(&mut g, 9000, |g| site(g).is_none()).expect("it is finished after all");
}

/// A carrier on his way for one of some piles: who, what he carries, where he is, where he was
/// when he was asked.
type OnTheWay = (Id, u8, Pos, Pos);

fn on_the_way(g: &Game, piles: &[Id]) -> Vec<OnTheWay> {
    let mut found = Vec::new();
    for e in g.entities.iter().filter(|e| e.alive) {
        let Kind::Settler(s) = &e.kind else { continue };
        let Activity::Job(run) = &s.activity else { continue };
        let Some(from) = run.return_to else { continue };
        if piles.contains(&run.dest) || s.carrying == 0 && piles.contains(&run.source) {
            found.push((e.id, s.carrying, e.pos, from));
        }
    }
    found
}

fn piles_of(g: &Game, house: Id) -> Vec<Id> {
    let b = g.entities.building(house).unwrap();
    let own = b.site.iter().flat_map(|s| s.piles).chain(b.piles.iter().copied());
    own.filter(|&p| p != 0).collect()
}

/// A place for a house of player 1 that is at least 16 cells away from where his people begin.
fn away(g: &Game, name: &str) -> Pos {
    let start = g.players[0].start;
    let sp = Spiral::get();
    let mut cells = sp.entries[sp.first(16)..sp.last(45)].iter().map(|e| start.offset(e.dx as i32, e.dy as i32));
    cells.find(|&p| g.check_build(1, bt(name), p).is_some()).unwrap_or_else(|| panic!("no place for {name}"))
}

/// When somebody like `who` is on his way for `house`, `order` is given: everybody on the way for
/// it is free at once and stays where he is, what he carried lies beside him, and no pile waits
/// for him.
fn all_free_where_they_are(g: &mut Game, house: Id, who: impl Fn(&OnTheWay) -> bool, order: Command, what: &str) {
    let there = (0..9000).any(|_| {
        g.step(&[]);
        on_the_way(g, &piles_of(g, house)).iter().any(&who)
    });
    assert!(there, "nobody is on the way: {what}");
    let piles = piles_of(g, house);
    let people = on_the_way(g, &piles);
    cmd(g, order);
    assert!(on_the_way(g, &piles).is_empty(), "{what}");
    for &(id, good, at, _) in &people {
        let s = g.entities.settler(id).unwrap();
        assert!(s.is_idle() && s.carrying == 0, "{what}: {:?}", s.activity);
        let beside = |e: &wusel_game::entity::Entity| e.alive && e.pos.dist(at) <= 6 && matches!(&e.kind, Kind::Pile(p) if p.good == good && p.amount > 0);
        assert!(good == 0 || g.entities.iter().any(beside), "{what}: good {good} lies near {at:?}");
    }
    let mut locked = 0;
    let mut asked = 0;
    for e in g.entities.iter().filter(|e| e.alive) {
        match &e.kind {
            Kind::Pile(p) => locked += usize::from(p.leaving),
            Kind::Settler(s) => match &s.activity {
                Activity::Job(run) if run.return_to.is_some() => asked += usize::from(s.carrying == 0 && run.source != 0),
                Activity::Convert { .. } => asked += 1,
                _ => {}
            },
            _ => {}
        }
    }
    assert_eq!(locked, asked, "{what}: units kept for somebody");
    (0..120).for_each(|_| g.step(&[]));
    for (id, _, at, from) in people {
        let e = g.entities.get(id).unwrap();
        let free = g.entities.settler(id).is_some_and(|s| s.is_idle());
        assert!(!free || e.pos.dist(at) <= 5, "{what}: was at {at:?}, came from {from:?}, is at {:?}", e.pos);
    }
}

/// Who has something and has come a good way with it.
fn far_with_a_good(c: &OnTheWay) -> bool {
    c.1 != 0 && c.2.dist(c.3) > 8
}

/// A site is pulled down: carriers with boards and stones for it and those who were still to
/// fetch some are free where they are.
#[test]
fn nobody_goes_on_to_a_site_that_is_gone() {
    let whom: [(&str, fn(&OnTheWay) -> bool); 2] = [("with a good", far_with_a_good), ("still to fetch it", |c| c.1 == 0)];
    for (what, who) in whom {
        let Some(mut g) = game("Map/Multiplayer/Arena.map") else { return };
        let at = away(&g, "SAWMILL");
        cmd(&mut g, Command::Build { player: 1, btype: bt("SAWMILL"), at });
        let site = g.world.map_obj[g.world.idx(at)];
        all_free_where_they_are(&mut g, site, who, Command::Demolish { id: site }, what);
    }
}

/// A finished house: those who bring logs, and those who were to fetch its boards.
#[test]
fn nobody_goes_on_to_a_house_that_is_gone() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    let mill = |g: &mut Game| {
        let at = away(g, "SAWMILL");
        give(g, 1, gd("SAW"), 1);
        give(g, 1, gd("LOG"), 32);
        g.place_finished_building(1, bt("SAWMILL"), at).unwrap()
    };
    let first = mill(&mut g);
    all_free_where_they_are(&mut g, first, far_with_a_good, Command::SetWorking { id: first, on: false }, "a house is stopped");
    cmd(&mut g, Command::SetWorking { id: first, on: true });
    all_free_where_they_are(&mut g, first, far_with_a_good, Command::Demolish { id: first }, "a house is pulled down");

    let second = mill(&mut g);
    let store = place(&mut g, 1, "STORAGEAREA");
    let accept = |on| Command::SetStorageAccept { id: store, good: gd("BOARD"), on };
    cmd(&mut g, accept(true));
    let boards = piles_of(&g, second).into_iter().find(|&p| g.entities.pile(p).unwrap().good == gd("BOARD")).unwrap();
    g.entities.pile_mut(boards).unwrap().amount = 8;
    all_free_where_they_are(&mut g, store, far_with_a_good, accept(false), "a storage takes no more boards");
    cmd(&mut g, accept(true));
    let fetches = |c: &OnTheWay| c.1 == 0;
    all_free_where_they_are(&mut g, second, fetches, Command::Demolish { id: second }, "somebody fetches boards");
}

/// Those who look on hear of every house that falls, once: a big or a small one, pulled down or
/// destroyed.
#[test]
fn a_falling_house_is_seen_once() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    for (name, big) in [("SAWMILL", true), ("WOODCUTTERHUT", false)] {
        for destroyed in [false, true] {
            let id = place(&mut g, 1, name);
            let at = g.entities.get(id).unwrap().pos;
            g.step(&[]);
            assert!(g.falls.is_empty());
            if destroyed {
                g.burn_building(id);
            } else {
                cmd(&mut g, Command::Demolish { id });
            }
            assert_eq!(g.falls, [wusel_game::game::Fall { at, btype: bt(name), big, destroyed }]);
            g.step(&[]);
            assert!(g.falls.is_empty());
        }
    }
}

/// The carrier who was to fetch the tool for a house stays a carrier, and the tool is there for
/// others.
#[test]
fn no_tool_for_a_house_that_is_gone() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    give(&mut g, 1, gd("SAW"), 1);
    // (others may be on the way to a saw of their own: only those nobody goes for count)
    let free_saws = |g: &Game| -> i32 {
        let of = |e: &wusel_game::entity::Entity| match &e.kind {
            Kind::Pile(p) if e.alive && p.good == gd("SAW") => Some(i32::from(p.amount) - i32::from(p.leaving)),
            _ => None,
        };
        g.entities.iter().filter_map(of).sum()
    };
    let mill = place(&mut g, 1, "SAWMILL");
    let goes = |g: &Game| {
        let w = g.entities.building(mill).unwrap().worker;
        g.entities.settler(w).is_some_and(|s| matches!(s.activity, Activity::Convert { .. })).then_some(w)
    };
    let who = (0..500).find_map(|_| {
        g.step(&[]);
        goes(&g)
    });
    let who = who.expect("somebody goes for the saw");
    let at = g.entities.get(who).unwrap().pos;
    let before = free_saws(&g);
    cmd(&mut g, Command::Demolish { id: mill });
    // (somebody free may get other work at once, here as a digger)
    let s = g.entities.settler(who).unwrap();
    assert!(s.stype == wusel_game::ids::settler::CARRIER && !matches!(s.activity, Activity::Convert { then, .. } if then == mill), "{:?}", s.activity);
    assert!(g.entities.get(who).unwrap().pos.dist(at) <= 1);
    assert_eq!(free_saws(&g), before + 1);
    (0..200).for_each(|_| g.step(&[]));
    assert_eq!(free_saws(&g), before + 1);
}

/// Builders who have hammered at a site step aside when it is pulled down, as when it is
/// finished; the others stay where they are.
#[test]
fn builders_step_aside_from_a_site_that_is_gone() {
    let Some(mut g) = game("Map/Multiplayer/Arena.map") else { return };
    let at = away(&g, "SAWMILL");
    cmd(&mut g, Command::Build { player: 1, btype: bt("SAWMILL"), at });
    let site = g.world.map_obj[g.world.idx(at)];
    let builders = |g: &Game| -> Vec<(Id, bool, Pos)> {
        let b = g.entities.building(site).unwrap();
        let all = b.site.iter().flat_map(|s| s.builders.iter().map(|b| b.1));
        all.map(|id| (id, matches!(g.entities.settler(id).unwrap().activity, Activity::Build { until, .. } if until != 0), g.entities.get(id).unwrap().pos)).collect()
    };
    let hammers = (0..12_000).any(|_| {
        g.step(&[]);
        builders(&g).iter().any(|b| b.1)
    });
    assert!(hammers, "nobody builds");
    let people = builders(&g);
    cmd(&mut g, Command::Demolish { id: site });
    (0..80).for_each(|_| g.step(&[]));
    for (id, worked, at) in people {
        let way = g.entities.get(id).unwrap().pos.dist(at);
        assert!(g.entities.settler(id).unwrap().is_idle());
        assert!(if worked { (1..=5).contains(&way) } else { way <= 3 }, "worked: {worked}, went {way} cells");
    }
}

/// A house is stopped while a carrier is on his way to it: he lets go of what he has, and no pile
/// stays locked for him.
#[test]
fn stopping_a_house_locks_no_pile() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    let mill = place(&mut g, 1, "SAWMILL");
    give(&mut g, 1, gd("LOG"), 24);
    let piles = g.entities.building(mill).unwrap().piles.clone();
    // who is on the way to it: with a log already, or still to fetch one
    let on_the_way = |g: &Game| -> Vec<bool> {
        (g.entities.iter())
            .filter(|e| e.alive)
            .filter_map(|e| match &e.kind {
                Kind::Settler(s) => match &s.activity {
                    Activity::Job(run) if piles.contains(&run.dest) => Some(s.carrying != 0),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    };
    run_until(&mut g, 2000, |g| [true, false].iter().all(|x| on_the_way(g).contains(x))).expect("carriers");
    cmd(&mut g, Command::SetWorking { id: mill, on: false });
    run(&mut g, 1500);
    let left: Vec<_> = piles.iter().filter_map(|&p| g.entities.pile(p)).map(|p| (p.leaving, p.coming)).collect();
    assert!(left.iter().all(|&p| p == (0, 0)), "{left:?}, {}", describe(&g, mill));
    // the piles of the others wait for no more than what somebody brings or fetches
    for e in g.entities.iter().filter(|e| e.alive) {
        let Kind::Pile(p) = &e.kind else { continue };
        if p.good != gd("LOG") {
            continue;
        }
        let runs = |of: fn(&JobRun) -> Id| {
            let on_the_way = g.entities.iter().filter(|c| c.alive).filter(|c| match &c.kind {
                Kind::Settler(s) => matches!(&s.activity, Activity::Job(run) if of(run) == e.id),
                _ => false,
            });
            on_the_way.count()
        };
        assert!(usize::from(p.coming) <= runs(|r| r.dest), "{p:?} at {:?}", e.pos);
        assert!(usize::from(p.leaving) <= runs(|r| r.source), "{p:?} at {:?}", e.pos);
    }
    assert!(g.requests[gd("LOG") as usize].iter().all(|&b| b != mill));
    // somebody else gets the logs, also those that lie in the stopped house
    let lying = |g: &Game| piles.iter().filter_map(|&p| g.entities.pile(p)).filter(|p| p.good == gd("LOG")).map(|p| p.amount).sum::<u8>();
    let before = produced(&g, 1, gd("BOARD"));
    give(&mut g, 1, gd("SAW"), 1);
    let other = place_where(&mut g, 1, "SAWMILL", 60, |_, _| true).expect("another sawmill");
    // (until its pile of boards is full: nobody needs them)
    run_until(&mut g, 30_000, |g| lying(g) == 0 && produced(g, 1, gd("BOARD")) - before >= 8)
        .unwrap_or_else(|| panic!("{} logs in the stopped one; {}", lying(&g), describe(&g, other)));
}

/// Sites that are torn down while their ground is levelled count no longer: the next one always
/// has a place, however many there were.
#[test]
fn torn_down_sites_leave_their_place() {
    let Some(mut g) = game("Map/Multiplayer/Arena.map") else { return };
    let most = rules().numbers.levelling_sites as usize;
    let (t, start) = (bt("SAWMILL"), g.players[0].start);
    let mut levelled = 0;
    for n in 0..=most {
        let at = (Spiral::get().up_to(40).iter())
            .map(|e| start.offset(e.dx as i32, e.dy as i32))
            .find(|&p| g.check_build(1, t, p).is_some_and(|c| c.cost > 1))
            .expect("ground to level");
        cmd(&mut g, Command::Build { player: 1, btype: t, at });
        let id = g.world.map_obj[g.world.idx(at)];
        assert!(g.entities.building(id).is_some_and(|b| b.site.is_some()), "site {n} of {most}");
        assert_eq!(g.players[0].levelling_sites, 1);
        // some of them with people at work
        if n % 8 == 0 {
            run_until(&mut g, 2000, |g| g.entities.building(id).unwrap().site.as_ref().is_none_or(|s| !s.diggers.is_empty()));
            levelled += 1;
        }
        cmd(&mut g, Command::Demolish { id });
        assert_eq!(g.players[0].levelling_sites, 0, "site {n}");
    }
    assert!(levelled > 1);
}

/// Something near the players' goods that takes `n` pieces of a good away.
fn take_away(g: &mut Game, eco: u32, good: u8, n: u32) {
    let left = g.free_stock(1, eco, good) - n;
    for id in g.entities.ids() {
        while g.entities.pile(id).is_some_and(|p| p.good == good && p.available() > 0) {
            let before = g.free_stock(1, eco, good);
            if before == left {
                return;
            }
            g.entities.pile_mut(id).unwrap().amount -= 1;
            if g.free_stock(1, eco, good) == before {
                // (this one does not count: a building site has it, or another part of the land)
                g.entities.pile_mut(id).unwrap().amount += 1;
                break;
            }
        }
    }
    assert_eq!(g.free_stock(1, eco, good), left);
}

/// What makes only one good pauses at the target stock and goes on after the gap.
fn pauses_at_target(map: &str, building: &str, inputs: &[&str], out: &str) {
    let Some(mut g) = game(map) else { return };
    // (on land of the player's, or nobody can fell them)
    let trees = |g: &Game, p: Pos| {
        let near = Spiral::get().up_to(12).iter().map(|e| p.offset(e.dx as i32, e.dy as i32));
        near.filter(|&at| g.search_target_ok(wusel_game::nature::Search::Tree, at, g.eco_of(p))).count()
    };
    // (whoever fells trees lives where most of them are)
    let fewest: &[usize] = if building == "WOODCUTTERHUT" { &[30, 20, 15, 10, 8] } else { &[0] };
    let b = fewest.iter().find_map(|&n| place_where(&mut g, 1, building, 60, |g, p| trees(g, p) >= n)).expect("a site");
    for i in inputs {
        give(&mut g, 1, gd(i), 24);
    }
    let good = gd(out);
    run(&mut g, 20);
    let stock = |g: &Game| g.free_stock(1, g.entity_eco(b), good);
    let target = |amount| Command::SetTarget { player: 1, good, amount };
    // nothing without the option
    cmd(&mut g, target(9));
    assert_eq!((g.target(1, good), g.players[0].targets[good as usize]), (0, 0));
    g.tweaks.stock_targets = true;
    let want = stock(&g) as u8 + 5;
    cmd(&mut g, target(want));
    let paused = |g: &Game| g.entities.building(b).unwrap().enough.contains(&good);
    let t = run_until(&mut g, 20_000, paused);
    assert!(t.is_some(), "{building}: never enough: {} of {want}, {}", stock(&g), describe(&g, b));
    run(&mut g, 500);
    let (made, there) = (produced(&g, 1, good), stock(&g));
    assert!((want.into()..=u32::from(want) + 1).contains(&there), "{building}: {there} of {want}");
    run(&mut g, 2000);
    assert_eq!(produced(&g, 1, good), made, "{building} goes on");
    // a little less is still enough, much less is not
    let gap = wusel_game::targets::gap(want);
    let less = there - u32::from(want) + gap;
    let eco = g.entity_eco(b);
    take_away(&mut g, eco, good, less - 1);
    run(&mut g, 1500);
    assert_eq!(produced(&g, 1, good), made, "{building} flutters");
    take_away(&mut g, eco, good, 1);
    let t = run_until(&mut g, 12_000, |g| stock(g) >= want.into());
    assert!(t.is_some(), "{building} goes on: {} of {want}, {}", stock(&g), describe(&g, b));
    // no target, no pause
    cmd(&mut g, target(0));
    let made = produced(&g, 1, good);
    assert!(run_until(&mut g, 8000, |g| produced(g, 1, good) > made + 1).is_some());
    assert!(!paused(&g));
}

#[test]
fn sawmill_pauses_at_the_target() {
    pauses_at_target("Map/Campaign/roman01.map", "SAWMILL", &["LOG"], "BOARD");
}

#[test]
fn woodcutter_pauses_at_the_target() {
    pauses_at_target("Map/Campaign/roman01.map", "WOODCUTTERHUT", &[], "LOG");
}

/// Trunks, stones and grain that are made in some minutes, alone and with a crowd about the house
/// and its pile who have nothing to do: they step out of the way of whoever brings and fetches, and
/// off the fields.
#[test]
fn a_crowd_keeps_nobody_from_work() {
    for (name, good, ticks) in [("STONECUTTERHUT", gd("STONE"), 9_000), ("WOODCUTTERHUT", gd("LOG"), 9_000), ("GRAINFARM", gd("GRAIN"), 25_000)] {
        let made = |crowd: usize| {
            let mut g = game("Map/Campaign/roman01.map")?;
            let near = |g: &Game, p: Pos| {
                let cells = Spiral::get().up_to(12).iter().map(|e| p.offset(e.dx as i32, e.dy as i32)).filter(|&at| g.world.inside(at));
                if name == "WOODCUTTERHUT" {
                    cells.filter(|&at| g.search_target_ok(wusel_game::nature::Search::Tree, at, g.eco_of(p))).count() >= 10
                } else {
                    name == "GRAINFARM" || cells.map(|at| g.world.idx(at)).filter(|&i| g.world.resource[i] >> 4 == 6 && g.world.owner[i] == 1).count() >= 2
                }
            };
            let hut = place_where(&mut g, 1, name, 60, near)?;
            let at = g.entities.get(hut).unwrap().pos;
            let before = produced(&g, 1, good);
            for _ in 0..crowd {
                let p = g.free_cell_near(at.offset(1, 3)).unwrap();
                g.spawn_settler(1, 1, p);
            }
            run(&mut g, ticks);
            Some(produced(&g, 1, good) - before)
        };
        let (Some(alone), Some(crowd)) = (made(0), made(70)) else { return };
        eprintln!("{name}: {alone} alone, {crowd} in a crowd");
        assert!(alone >= 4 && crowd * 10 >= alone * 8, "{name}: {alone} alone, {crowd} in a crowd");
    }
}

/// A smith goes on with what there is not enough of, and makes what is ordered in any case.
#[test]
fn smith_goes_on_with_the_other_weapons() {
    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    g.tweaks.stock_targets = true;
    let smith = place(&mut g, 1, "WEAPONSMITH");
    let store = place(&mut g, 1, "STORAGEAREA");
    let (sword, bow, armor) = (gd("SWORD"), gd("BOW"), gd("ARMOR"));
    for good in [sword, bow, armor] {
        cmd(&mut g, Command::SetStorageAccept { id: store, good, on: true });
    }
    for good in ["HAMMER", "COAL", "IRONBAR"] {
        give(&mut g, 1, gd(good), if good == "HAMMER" { 1 } else { 32 });
    }
    let eco = g.entity_eco(smith);
    let (swords, bows) = (g.free_stock(1, eco, sword), g.free_stock(1, eco, bow));
    cmd(&mut g, Command::SetTarget { player: 1, good: sword, amount: swords as u8 + 1 });
    let t = run_until(&mut g, 20_000, |g| produced(g, 1, bow) >= 5);
    assert!(t.is_some(), "{} swords, {} bows", produced(&g, 1, sword), produced(&g, 1, bow));
    assert!((1..=2).contains(&produced(&g, 1, sword)), "{} swords", produced(&g, 1, sword));
    // enough of both: it rests
    cmd(&mut g, Command::SetTarget { player: 1, good: bow, amount: bows as u8 + 1 });
    run(&mut g, 1500);
    let made = |g: &Game| [sword, bow, armor].map(|w| produced(g, 1, w));
    let before = made(&g);
    run(&mut g, 3000);
    assert_eq!(made(&g), before);
    // as many as ordered, no matter what
    cmd(&mut g, Command::SetWeaponOrder { player: 1, good: sword, count: 2 });
    assert!(run_until(&mut g, 8000, |g| produced(g, 1, sword) == before[0] + 2).is_some());
    run(&mut g, 3000);
    assert_eq!(made(&g), [before[0] + 2, before[1], before[2]]);
}

/// Without a number, the option changes nothing.
#[test]
fn no_target_no_change() {
    let play = |on: bool| {
        let mut g = game("Map/Campaign/roman01.map")?;
        g.tweaks.stock_targets = on;
        g.set_ai(1, 2);
        run(&mut g, 6000);
        g.tweaks.stock_targets = false;
        Some(g.state_hash())
    };
    assert_eq!(play(false), play(true));
}

/// The window of a workshop says why it stands still, and how the last tries went.
#[test]
fn workshops_say_why_they_stand_still() {
    use wusel_game::idle::Idle;
    let Some(mut g) = game("Map/Campaign/viking01.map") else { return };
    // nobody can become a miner without a pickaxe
    for good in ["PICKAXE", "BREAD", "FISH", "MEAT", "GRAIN"] {
        for id in g.entities.ids() {
            if let Some(p) = g.entities.pile_mut(id).filter(|p| p.good == gd(good)) {
                p.amount = 0;
            }
        }
    }
    let mine = place_mine(&mut g, "COALMINE", 1).unwrap();
    let mill = place(&mut g, 1, "MILL");
    // (the map has some miners)
    let miner = rules().names().g("SETTLER_MINEWORKER") as u16;
    assert!(miner > 0);
    for id in g.entities.ids() {
        if matches!(&g.entities.get(id).unwrap().kind, Kind::Settler(s) if s.stype == miner) {
            g.kill_entity(id, 0);
        }
    }
    run(&mut g, 400);
    assert_eq!(g.why_idle(mine), Some(Idle::NoTool(gd("PICKAXE"))), "{}", describe(&g, mine));
    assert!(g.last_runs(mine).is_empty());
    assert_eq!(g.why_idle(mill), Some(Idle::NoGoods(vec![gd("GRAIN")])), "{}", describe(&g, mill));
    cmd(&mut g, Command::SetWorking { id: mill, on: false });
    assert_eq!(g.why_idle(mill), Some(Idle::Stopped));
    cmd(&mut g, Command::SetMinCarriers { player: 1, count: 500 });
    run(&mut g, 100);
    assert_eq!(g.why_idle(mine), Some(Idle::NoCarrier));
    cmd(&mut g, Command::SetMinCarriers { player: 1, count: 0 });
    give(&mut g, 1, gd("PICKAXE"), 1);
    // (somebody takes the coal away, or there is no room for more)
    let until = |g: &mut Game, ticks: u32, is_so: &dyn Fn(&Game) -> bool| {
        (0..ticks / 50).any(|_| {
            for id in g.entities.building(mine).unwrap().piles.clone() {
                if let Some(p) = g.entities.pile_mut(id).filter(|p| p.good == gd("COAL")) {
                    p.amount = 0;
                }
            }
            run(g, 50);
            is_so(g)
        })
    };
    let hungry = until(&mut g, 8000, &|g| g.why_idle(mine) == Some(Idle::Hungry));
    assert!(hungry, "{:?} {}", g.why_idle(mine), describe(&g, mine));
    give(&mut g, 1, gd("BREAD"), 16);
    let done = until(&mut g, 12_000, &|g| g.last_runs(mine).len() == 15);
    assert!(done, "{:?} {}", g.last_runs(mine), describe(&g, mine));
    let made = g.last_runs(mine).iter().filter(|&&made| made).count() as u32;
    assert_eq!(g.mine_productivity(mine), made * 100 / 15);
    // the mountain is empty
    let at = g.entities.get(mine).unwrap().pos;
    for e in &Spiral::get().entries[..64] {
        let i = g.world.idx(at.offset(e.dx as i32, e.dy as i32));
        g.world.resource[i] = 0;
    }
    let t = run_until(&mut g, 4000, |g| g.why_idle(mine) == Some(Idle::Empty));
    assert!(t.is_some(), "{:?} {}", g.why_idle(mine), describe(&g, mine));

    let Some(mut g) = game("Map/Campaign/roman01.map") else { return };
    let [cutter, smith] = ["WOODCUTTERHUT", "TOOLSMITH"].map(|name| place(&mut g, 1, name));
    for good in ["AXE", "HAMMER"] {
        give(&mut g, 1, gd(good), 1);
    }
    for good in ["COAL", "IRONBAR"] {
        give(&mut g, 1, gd(good), 8);
    }
    let t = run_until(&mut g, 4000, |g| g.why_idle(smith) == Some(Idle::NoOrders));
    assert!(t.is_some(), "{:?} {}", g.why_idle(smith), describe(&g, smith));
    assert!(run_until(&mut g, 2000, |g| g.entities.building(cutter).unwrap().worker_inside).is_some());
    // (in the sea, or wherever no tree is)
    let far = Spiral::get().up_to(70).iter().map(|e| g.players[0].start.offset(e.dx as i32, e.dy as i32));
    let far: Vec<Pos> = far.filter(|&p| g.world.inside(p)).collect();
    let bare = far.into_iter().find(|&p| {
        cmd(&mut g, Command::SetWorkArea { id: cutter, at: p });
        run(&mut g, 1);
        let b = g.entities.building(cutter).unwrap();
        b.role == RoleState::WorkCheck && g.why_idle(cutter) == Some(Idle::NothingFound)
    });
    if bare.is_some() {
        run(&mut g, 1000);
        assert_eq!(g.why_idle(cutter), Some(Idle::NothingFound));
    }
}

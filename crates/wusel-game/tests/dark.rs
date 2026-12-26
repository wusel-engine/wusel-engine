//! The Dark Tribe: campaign maps load and the Dark Tribe works its economy,
//! gardeners turn dark land green and make Dark buildings collapse, shamans
//! enslave, the temple strikes, manakopters fly and get shot, placement,
//! script functions, determinism with snapshot resume.

use wusel_formats::{install, map::MapFile};
use wusel_game::dark::{self, bt};
use wusel_game::entity::{Id, Kind};
use wusel_game::fog::Fog;
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use std::sync::{Arc, OnceLock};

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| {
        Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())
    })
    .clone()
}

fn game(rel: &str) -> Option<Game> {
    let d = install::find()?;
    let p = d.join(rel);
    let map = MapFile::open(&p).ok()?;
    Some(Game::from_map_path(&map, &p, rules()).unwrap())
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

/// Settlers of `player` of type `stype` standing on the map.
fn settlers(g: &Game, player: u8, stype: u16) -> Vec<Id> {
    g.entities
        .iter()
        .filter(|e| {
            e.alive
                && e.owner == player
                && matches!(&e.kind, Kind::Settler(s) if s.stype == stype)
                && g.on_map(e.id)
        })
        .map(|e| e.id)
        .collect()
}

fn pos(g: &Game, id: Id) -> Pos {
    g.entities.get(id).unwrap().pos
}

/// Free cells in spiral order around `at` between rings `a` and `b`.
fn free_cells(g: &Game, at: Pos, a: usize, b: usize) -> Vec<Pos> {
    let sp = Spiral::get();
    sp.entries[sp.first(a)..=sp.last(b)]
        .iter()
        .map(|e| at.offset(e.dx as i32, e.dy as i32))
        .filter(|&c| g.world.inside(c) && g.world.free(c))
        .collect()
}

fn dark_cells(g: &Game) -> usize {
    g.world.flags.iter().filter(|f| **f & 4 != 0).count()
}

fn temple(g: &Game, player: u8) -> Id {
    g.dark_buildings_of(player, &[bt::DARK_TEMPLE, bt::FORTRESS])[0]
}

#[test]
fn campaign_dark_tribe_works_its_economy() {
    let Some(mut g) = game("Map/Campaign/MD_roman1.map") else {
        return;
    };
    // players 4 and 5 are the Dark Tribe: no territory, but a standing
    // temple counts as occupied (they do not lose at once)
    for p in [4, 5] {
        assert_eq!(g.tribe_of(p), 3);
        assert!(g.mushroom_farms(p) >= 1);
    }
    let dark0 = dark_cells(&g);
    let mush0 = g
        .world
        .deco
        .iter()
        .filter(|&&d| (212..=214).contains(&d))
        .count();
    // (the first mushrooms are ripe after nine minutes)
    run(&mut g, 12_000);
    for p in [4, 5] {
        assert!(!g.defeated(p), "Dark player {p} lost");
    }
    let spheres: u32 = [4u8, 5]
        .iter()
        .map(|&p| g.dark_player_ref(p).unwrap().mana_spheres)
        .sum();
    assert!(spheres >= 1, "no mana sphere delivered");
    let mush = g
        .world
        .deco
        .iter()
        .filter(|&&d| (212..=214).contains(&d))
        .count();
    assert!(
        mush > mush0,
        "farmers planted no mushrooms ({mush0} → {mush})"
    );
    // dark gardeners spread the dark land
    assert!(dark_cells(&g) > dark0 + 50, "{dark0} → {}", dark_cells(&g));
    assert!(g.script.errors.is_empty(), "{:?}", g.script.errors);
}

#[test]
fn dark_placement_and_temple_production() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let t = temple(&g, 2);
    let tp = pos(&g, t);
    // a farm fits on dark land near the temple, not on the Vikings' green land
    let site = Spiral::get()
        .up_to(40)
        .iter()
        .map(|e| tp.offset(e.dx as i32, e.dy as i32))
        .find(|&p| g.check_build(2, bt::MUSHROOM_FARM, p).is_some())
        .expect("a mushroom farm site");
    let green = g.players[0].start;
    assert!(!g.is_dark(green));
    assert!(g.check_build(2, bt::MUSHROOM_FARM, green).is_none());
    let farms = g.mushroom_farms(2);
    g.step(&[(
        2,
        Command::Build {
            player: 2,
            btype: bt::MUSHROOM_FARM,
            at: site,
        },
    )]);
    assert_eq!(g.mushroom_farms(2), farms + 1, "placed finished at once");
    let farm = g.world.map_obj[g.world.idx(site)];
    assert!(g.entities.building(farm).unwrap().site.is_none());
    // with mana the temple produces farmers (implicit order) and ordered units
    g.players[1].mana = 200;
    g.step(&[(
        2,
        Command::DarkTempleOrder {
            player: 2,
            slot: 2, // shaman
            count: 2,
        },
    )]);
    let shamans0 = settlers(&g, 2, dark::SHAMAN).len();
    run(&mut g, 400);
    assert!(
        g.entities.building(farm).unwrap().worker != 0,
        "farm got a farmer"
    );
    assert_eq!(settlers(&g, 2, dark::SHAMAN).len(), shamans0 + 2);
    assert!(g.players[1].mana < 200, "units cost mana");
    assert_eq!(g.dark_player_ref(2).unwrap().orders[2], 0);
}

/// The farm takes the ripe mushrooms itself; with a full sphere its farmer goes to the temple, is
/// gone, and a new one comes.
#[test]
fn farms_grow_spheres() {
    let Some(mut g) = game("Map/Campaign/dark05.map") else { return };
    let mana = g.players[2].mana_total;
    let farms: Vec<_> = {
        let ours = g.entities.iter().filter(|e| e.owner == 3 && g.entities.building(e.id).is_some_and(|b| b.btype == bt::MUSHROOM_FARM));
        ours.map(|e| e.id).collect()
    };
    assert!(farms.len() >= 4);
    run(&mut g, 100);
    let worker = |g: &Game, f| g.entities.building(f).unwrap().worker;
    let first: Vec<_> = farms.iter().map(|&f| worker(&g, f)).collect();
    assert!(first.iter().all(|&w| w != 0), "every farm gets a farmer at once: {first:?}");
    assert_eq!(g.players[2].mana_total, mana, "and he costs nothing");
    let mut spheres = std::collections::BTreeSet::new();
    for _ in 0..8000 {
        g.step(&[]);
        spheres.extend(g.dark.farms.values().map(|f| f.sphere));
    }
    assert_eq!(spheres.into_iter().collect::<Vec<_>>(), (0..=dark::SPHERE).collect::<Vec<_>>());
    assert!(g.dark_player_ref(3).unwrap().mana_spheres >= 1);
    let changed = farms.iter().zip(&first).filter(|(f, w)| worker(&g, **f) != **w).count();
    assert!(changed >= 1, "nobody left with his sphere");
}

#[test]
fn gardeners_green_dark_land_and_farms_collapse() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let tp = pos(&g, temple(&g, 2));
    // a farm far from the temple (out of reach of its strike)
    let farm = g
        .dark_buildings_of(2, &[bt::MUSHROOM_FARM])
        .into_iter()
        .max_by_key(|&f| (pos(&g, f).dist(tp), f))
        .unwrap();
    let fp = pos(&g, farm);
    assert!(fp.dist(tp) > 30);
    // a Viking carrier enslaved and sent to that farm
    let carrier = settlers(&g, 1, 1)[0];
    g.enslave(carrier, 2);
    assert_eq!(g.entities.get(carrier).unwrap().owner, 2);
    assert_eq!(g.entities.settler(carrier).unwrap().stype, dark::SLAVE);
    {
        let w = g.dark.workers.get_mut(&carrier).unwrap();
        w.task = dark::Task::GoFarm;
        w.building = farm;
        w.target = fp.offset(3, 0);
    }
    // (dark warriors attack gardeners who come near)
    let warriors: Vec<Id> = (g.mil.units.keys().copied())
        .filter(|&id| g.entities.get(id).is_some_and(|e| e.owner == 2 && e.pos.dist(fp) < 60) && g.on_map(id))
        .collect();
    warriors.into_iter().for_each(|id| g.remove_from_map(id));
    // eight Viking gardeners sent to the farm (specialist order)
    let cells: Vec<Pos> = free_cells(&g, fp, 6, 9).into_iter().take(8).collect();
    let ids: Vec<Id> = cells
        .into_iter()
        .filter_map(|c| g.spawn_settler(1, dark::GARDENER, c))
        .collect();
    g.step(&[(
        1,
        Command::MoveSpecialists {
            player: 1,
            ids: ids.clone(),
            to: fp,
        },
    )]);
    let near_dark = |g: &Game| {
        Spiral::get()
            .up_to(8)
            .iter()
            .filter(|e| g.is_dark(fp.offset(e.dx as i32, e.dy as i32)))
            .count()
    };
    let d0 = near_dark(&g);
    let mut collapsed = false;
    for _ in 0..60 {
        run(&mut g, 100);
        if !g.entities.get(farm).is_some_and(|e| e.alive) {
            collapsed = true;
            break;
        }
        // gardeners whose work area (around the reachable cell nearest the
        // order) has no dark land left are sent to the farm's remaining dark
        // land, as a player would
        let idle: Vec<Id> = ids
            .iter()
            .copied()
            .filter(|&s| g.entities.settler(s).is_some_and(|s| s.is_idle()))
            .collect();
        let dark_left = Spiral::get()
            .up_to(5)
            .iter()
            .map(|e| fp.offset(e.dx as i32, e.dy as i32))
            .find(|&c| g.is_dark(c) && g.world.inside(c) && !g.world.blocked(c));
        if let (false, Some(to)) = (idle.is_empty(), dark_left) {
            g.step(&[(
                1,
                Command::MoveSpecialists {
                    player: 1,
                    ids: idle,
                    to,
                },
            )]);
        }
        if !g.entities.get(farm).is_some_and(|e| e.alive) {
            collapsed = true;
            break;
        }
    }
    assert!(near_dark(&g) < d0, "gardeners turned no land green");
    assert!(collapsed, "the farm did not collapse");
    assert_eq!(g.farms_destroyed(1), 1);
    // the slave working there is free again: a Viking carrier
    assert_eq!(g.servants_freed(1), 1);
    let e = g.entities.get(carrier).unwrap();
    assert_eq!((e.owner, e.tribe), (1, 1));
    assert_eq!(g.entities.settler(carrier).unwrap().stype, 1);
}

#[test]
fn shaman_enslaves_civilians() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let carriers = settlers(&g, 1, 1);
    let c = carriers[carriers.len() / 2];
    let at = free_cells(&g, pos(&g, c), 2, 3)[0];
    let s = g.spawn_settler(2, dark::SHAMAN, at).unwrap();
    g.make_unit(s);
    let mana0 = g.ai_cfg("DTShamanManaPool", 10);
    let slaves0 = settlers(&g, 2, dark::SLAVE).len();
    run(&mut g, 60);
    let slaves = g
        .entities
        .iter()
        .filter(|e| {
            e.alive && e.owner == 2 && matches!(&e.kind, Kind::Settler(x) if x.stype == dark::SLAVE)
        })
        .count();
    assert!(slaves > slaves0, "nobody enslaved");
    assert!(
        g.shaman_mana(s).unwrap_or(mana0) < mana0,
        "enslaving costs shaman mana"
    );
    assert_eq!(
        g.players[1].mana, 0,
        "shaman spells are free of player mana"
    );
}

/// A mission with three dark temples: only their own side knows where they lie.
#[test]
fn nobody_sees_the_temple_of_others() {
    let Some(mut g) = game("Map/Campaign/MD_roman5.map") else {
        return;
    };
    let all: Vec<(u8, Pos)> = (1..=g.players.len() as u8)
        .flat_map(|p| g.dark_buildings_of(p, &[bt::DARK_TEMPLE, bt::FORTRESS]).into_iter().map(move |t| (p, t)))
        .map(|(p, t)| (p, pos(&g, t)))
        .collect();
    assert_eq!(all.len(), 3);
    let mut fogs: Vec<Fog> = (1..=g.players.len() as u8).map(|p| Fog::new(&g, p)).collect();
    for step in 0..2 {
        for f in &fogs {
            for &(owner, at) in &all {
                if f.player == owner {
                    assert!(f.visible(at), "player {owner} and their own temple at {at:?}, step {step}");
                } else if g.alliance(f.player) != g.alliance(owner) {
                    assert_eq!(f.value(at), 7, "player {} and the temple of {owner} at {at:?}, step {step}", f.player);
                }
            }
        }
        for _ in 0..400 {
            g.step(&[]);
            fogs.iter_mut().for_each(|f| f.update(&g));
        }
    }
}

#[test]
fn temple_strikes_enemies_on_green_land() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let tp = pos(&g, temple(&g, 2));
    // a green patch 10..12 cells from the temple with three Viking swordsmen
    let spot = free_cells(&g, tp, 10, 12)[0];
    for e in Spiral::get().up_to(3) {
        g.set_land_dark(spot.offset(e.dx as i32, e.dy as i32), false);
    }
    let mut ids = Vec::new();
    let cells: Vec<Pos> = free_cells(&g, spot, 0, 2)
        .into_iter()
        .filter(|&c| !g.is_dark(c))
        .take(3)
        .collect();
    for c in cells {
        let id = g.spawn_settler(1, 29, c).unwrap();
        g.make_unit(id);
        ids.push(id);
    }
    assert_eq!(ids.len(), 3);
    let shown = |g: &Game| g.revealed.iter().filter(|r| r.at == tp && r.until > g.tick).map(|r| r.player).collect::<Vec<_>>();
    assert!(shown(&g).is_empty());
    let uids: Vec<u32> = ids
        .iter()
        .map(|&i| g.entities.get(i).unwrap().uid)
        .collect();
    let mut strikes = 0;
    for _ in 0..80 {
        g.step(&[]);
        strikes += g
            .dark
            .events
            .iter()
            .filter(|e| matches!(e, dark::DarkEvent::Strike { .. }))
            .count();
    }
    assert!(strikes >= 2);
    // units that walked onto dark land are safe (only "on green land" counts)
    let dead = ids
        .iter()
        .zip(uids)
        .filter(|(i, u)| !g.entities.get(**i).is_some_and(|e| e.alive && e.uid == *u))
        .count();
    assert!(dead >= 2, "only {dead} of 3 swordsmen died");

    // whoever is struck sees the temple, also when nobody is left there, and only for a moment
    for &i in &ids {
        if g.entities.get(i).is_some_and(|e| e.alive && e.owner == 1) {
            g.kill(i);
        }
    }
    let ends = g.revealed.iter().filter(|r| r.at == tp).map(|r| r.until).max().unwrap();
    assert_eq!(g.revealed.iter().filter(|r| r.at == tp).map(|r| r.player).collect::<Vec<_>>(), [1]);
    assert!(ends <= g.tick + 62, "{ends} at {}", g.tick);
    let struck_at = g.tick;
    g.revealed.iter_mut().filter(|r| r.at == tp).for_each(|r| r.until = struck_at + 5);
    assert!(Fog::new(&g, 1).visible(tp));
    run(&mut g, 5);
    assert!(shown(&g).is_empty());
    assert_eq!(Fog::new(&g, 1).value(tp), 7);
    assert!(Fog::new(&g, 2).visible(tp), "its own player");
}
#[test]
fn manakopter_transports_and_bowmen_shoot_it() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let tp = pos(&g, temple(&g, 2));
    let at = free_cells(&g, tp, 6, 8)[0];
    let k = g.create_kopter(2, at, 0).unwrap();
    let crew: Vec<Id> = free_cells(&g, at, 1, 2)
        .into_iter()
        .take(3)
        .map(|c| {
            let id = g.spawn_settler(2, 29, c).unwrap();
            g.make_unit(id);
            id
        })
        .collect();
    g.step(&[(
        2,
        Command::DarkBoard {
            player: 2,
            kopter: k,
            ids: crew.clone(),
        },
    )]);
    assert_eq!(g.kopter_passengers(k).len(), 3);
    assert!(crew.iter().all(|&c| !g.on_map(c)));
    let to = at.offset(25, 10);
    g.step(&[(2, Command::DarkFly { kopter: k, to })]);
    run(&mut g, 300);
    assert_eq!(pos(&g, k), to, "the manakopter arrived");
    g.step(&[(2, Command::DarkUnload { kopter: k })]);
    assert!(g.kopter_passengers(k).is_empty());
    for &c in &crew {
        assert!(g.on_map(c) && pos(&g, c).dist(to) <= 6);
    }
    // it flies to the Vikings' green land, where a bowman shoots it (it
    // only heals on dark land)
    let target = free_cells(&g, g.players[0].start, 8, 10)
        .into_iter()
        .find(|&c| !g.is_dark(c))
        .unwrap();
    g.step(&[(
        2,
        Command::DarkFly {
            kopter: k,
            to: target,
        },
    )]);
    for _ in 0..40 {
        run(&mut g, 100);
        if pos(&g, k) == target {
            break;
        }
    }
    assert_eq!(pos(&g, k), target);
    let hp0 = g.entities.get(k).unwrap().health;
    assert_eq!(hp0, g.kopter_max_hp());
    // (there are soldiers of the Dark Tribe about, too)
    for c in free_cells(&g, target, 6, 7).into_iter().step_by(3).take(6) {
        let bow = g.spawn_settler(1, 32, c).unwrap();
        g.make_unit(bow);
    }
    let hit = (0..600).any(|_| {
        g.step(&[]);
        g.entities.get(k).filter(|e| e.alive).is_none_or(|e| e.health < hp0)
    });
    assert!(hit, "bowmen did not hit the manakopter");
}

#[test]
fn dark_soldiers_destroy_instead_of_capturing() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    // an empty Viking small tower and a Dark swordsman ordered into it
    let start = g.players[0].start;
    let info = g.building_info(1, 46).unwrap();
    let at = Spiral::get()
        .up_to(60)
        .iter()
        .map(|e| start.offset(e.dx as i32, e.dy as i32))
        .find(|&p| {
            p.dist(start) > 12
                && info
                    .footprint
                    .cells(info.hotspot)
                    .all(|(dx, dy)| g.world.free(p.offset(dx, dy)) && !g.is_dark(p.offset(dx, dy)))
        })
        .expect("a tower site");
    let tower = g.place_finished_building(1, 46, at).unwrap();
    assert!(g.ensure_tower(tower));
    let sw = g.spawn_settler(2, 29, free_cells(&g, at, 3, 5)[0]).unwrap();
    g.make_unit(sw);
    g.order_into(sw, tower);
    for _ in 0..40 {
        run(&mut g, 20);
        if !g.entities.get(tower).is_some_and(|e| e.alive) {
            break;
        }
    }
    assert!(
        !g.entities.get(tower).is_some_and(|e| e.alive),
        "tower stands"
    );
    assert!(
        !g.entities.get(sw).is_some_and(|e| e.alive),
        "the swordsman is deleted"
    );
}

#[test]
fn darktribe_script_functions() {
    let Some(d) = install::find() else {
        return;
    };
    let p = d.join("Map/Campaign/dark03.map");
    let Ok(map) = MapFile::open(&p) else {
        return;
    };
    let mut setup = wusel_game::script::GameSetup::for_map_path(&map, &p, &d);
    setup.script = Some(
        b"function new_game()
            DarkTribe.AddManakopter(330, 290, 2)
            DarkTribe.FlyTo(340, 280)
            AI.DarkTribeUseShamans(2, 0)
            Debug.MakeGreen(330, 300, 2)
          end
          function register_functions() end"
            .to_vec(),
    );
    let mut g = Game::from_map_with(&map, rules(), setup).unwrap();
    assert!(!g.is_dark(Pos::new(330, 300)));
    run(&mut g, 120);
    assert!(g.script.errors.is_empty(), "{:?}", g.script.errors);
    let k = g.dark.current_kopter;
    assert!(dark::is_kopter(&g, k));
    assert_eq!(g.entities.get(k).unwrap().owner, 2);
    assert_eq!(pos(&g, k), Pos::new(340, 280));
    assert!(g.dark_player_ref(2).unwrap().no_shamans);
}

#[test]
fn dark_tribe_deterministic_and_resumable() {
    let Some(mut a) = game("Map/Campaign/MD_roman1.map") else {
        return;
    };
    // a gardener of player 1 at the edge of dark land, a manakopter, orders
    let tp = pos(&a, temple(&a, 4));
    let k = a.create_kopter(4, free_cells(&a, tp, 5, 14)[0], 0).unwrap();
    let edge = free_cells(&a, tp, 15, 20)[0];
    for e in Spiral::get().up_to(2) {
        a.set_land_dark(edge.offset(e.dx as i32, e.dy as i32), false);
    }
    let gardener = a.spawn_settler(1, dark::GARDENER, edge).unwrap();
    a.players[3].mana = 300;
    let cmds: Vec<(u32, u8, Command)> = vec![
        (
            3,
            1,
            Command::MoveSpecialists {
                player: 1,
                ids: vec![gardener],
                to: edge.offset(2, 0),
            },
        ),
        (
            5,
            4,
            Command::DarkTempleOrder {
                player: 4,
                slot: 2,
                count: 3,
            },
        ),
        (
            9,
            4,
            Command::DarkTempleOrder {
                player: 4,
                slot: 3,
                count: 2,
            },
        ),
        (
            50,
            4,
            Command::DarkFly {
                kopter: k,
                to: tp.offset(-20, -10),
            },
        ),
    ];
    let step = |g: &mut Game, from: u32, to: u32| {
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
    step(&mut a, 0, 1800);
    step(&mut b, 0, 800);
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    step(&mut c, 800, 1800);
    assert_eq!(a.state_hash(), c.state_hash());
    assert!(a.dark_player_ref(4).unwrap().produced > 0);
}

/// Every shipped map with a Dark Tribe player runs (slow; `--ignored`).
#[test]
#[ignore]
fn all_dark_maps_run() {
    let Some(d) = install::find() else {
        return;
    };
    let mut maps = Vec::new();
    for sub in [
        "Map/Campaign",
        "Map/Multiplayer",
        "Map/Singleplayer",
        "Map/User",
    ] {
        if let Ok(rd) = std::fs::read_dir(d.join(sub)) {
            maps.extend(rd.flatten().map(|e| e.path()));
        }
    }
    maps.sort();
    for p in maps {
        let Ok(map) = MapFile::open(&p) else { continue };
        let Ok(players) = map.players() else { continue };
        if !players.iter().any(|x| x.tribe == 3) {
            continue;
        }
        let mut g = Game::from_map_path(&map, &p, rules()).unwrap();
        run(&mut g, 3000);
        let dark: Vec<u8> = (1..=g.players.len() as u8)
            .filter(|&q| g.tribe_of(q) == 3)
            .collect();
        eprintln!(
            "{}: dark players {:?} lost {:?} spheres {:?} produced {:?}",
            p.file_name().unwrap().to_string_lossy(),
            dark,
            dark.iter().map(|&q| g.defeated(q)).collect::<Vec<_>>(),
            dark.iter()
                .map(|&q| g.dark_player_ref(q).unwrap().mana_spheres)
                .collect::<Vec<_>>(),
            dark.iter()
                .map(|&q| g.dark_player_ref(q).unwrap().produced)
                .collect::<Vec<_>>(),
        );
    }
}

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
    // They go on where they are and so away from the walls. Now and then each of them is sent to
    // another cell there that is still dark, as a player would.
    let left = |g: &Game| -> Vec<Pos> { g.ground_around(farm).into_iter().filter(|&c| g.is_dark(c)).collect() };
    // (its number soon belongs to somebody else)
    let uid = g.entities.get(farm).unwrap().uid;
    let stands = |g: &Game| g.entities.get(farm).is_some_and(|e| e.alive && e.uid == uid);
    let mut collapsed = false;
    for _ in 0..40 {
        run(&mut g, 100);
        if !stands(&g) {
            collapsed = true;
            break;
        }
        let orders: Vec<_> = ids.iter().zip(left(&g)).map(|(&id, to)| (1, Command::MoveSpecialists { player: 1, ids: vec![id], to })).collect();
        g.step(&orders);
    }
    assert!(near_dark(&g) < d0, "gardeners turned no land green");
    assert!(collapsed, "the farm still stands, {} cells beside it, dark: {:?}, gardeners: {:?}", g.ground_around(farm).len(), left(&g), ids.iter().map(|&i| g.entities.get(i).map(|e| e.pos)).collect::<Vec<_>>());
    assert_eq!(g.farms_destroyed(1), 1);
    // the slave working there is free again: a Viking carrier
    assert_eq!(g.servants_freed(1), 1);
    let e = g.entities.get(carrier).unwrap();
    assert_eq!((e.owner, e.tribe), (1, 1));
    assert_eq!(g.entities.settler(carrier).unwrap().stype, 1);
}

/// The farm of the third mission that is farthest from the temple, and the ground around its walls.
fn far_farm(g: &Game) -> (Id, Vec<Pos>) {
    let tp = pos(g, temple(g, 2));
    let farm = g.dark_buildings_of(2, &[bt::MUSHROOM_FARM]).into_iter().max_by_key(|&f| (pos(g, f).dist(tp), f)).unwrap();
    (farm, g.ground_around(farm))
}

#[test]
fn a_gardener_turns_one_cell_and_closed_holes() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let near: Vec<(i32, i32)> = Spiral::get().up_to(2).iter().map(|e| (e.dx as i32, e.dy as i32)).collect();
    let whole = |g: &Game, p: Pos| near.iter().all(|&(x, y)| g.is_dark(p.offset(x, y)));
    let middle = pos(&g, far_farm(&g).0);
    let at = Spiral::get().up_to(30).iter().map(|e| middle.offset(e.dx as i32, e.dy as i32)).find(|&p| whole(&g, p)).unwrap();
    let dark = |g: &Game| near.iter().filter(|&&(x, y)| g.is_dark(at.offset(x, y))).count();
    // the six around the middle, one by one: only the last one closes the hole
    for k in 1..7 {
        assert_eq!(dark(&g), 19 - (k - 1));
        g.gardener_heals(at.offset(near[k].0, near[k].1), 1);
    }
    assert_eq!(dark(&g), 12);
    assert!(!g.is_dark(at));
}

#[test]
fn a_farm_falls_with_the_last_dark_cell_around_its_walls() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let (farm, around) = far_farm(&g);
    assert_eq!(around.len(), 24);
    let stands = |g: &Game| g.entities.get(farm).is_some_and(|e| e.alive);
    let at = pos(&g, farm);
    // all land far and wide is green, but one cell at the walls (nobody gets below those)
    for e in Spiral::get().up_to(14) {
        let c = at.offset(e.dx as i32, e.dy as i32);
        if c != around[0] && !g.world.blocked(c) {
            g.gardener_heals(c, 1);
        }
    }
    assert!(g.is_dark(around[0]) && stands(&g));
    g.gardener_heals(around[0], 1);
    assert!(!stands(&g));
    assert_eq!(g.farms_destroyed(1), 1);
}

#[test]
fn a_green_ring_is_enough_for_a_farm_to_fall() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let (farm, around) = far_farm(&g);
    let at = pos(&g, farm);
    let dark = |g: &Game| Spiral::get().up_to(12).iter().filter(|e| g.is_dark(at.offset(e.dx as i32, e.dy as i32))).count();
    let before = dark(&g);
    around.iter().for_each(|&c| g.gardener_heals(c, 1));
    assert!(!g.entities.get(farm).is_some_and(|e| e.alive));
    assert!(dark(&g) * 2 > before, "the land beyond is as dark as before");
}

#[test]
fn a_gardener_beats_down_a_mushroom_first() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let from = free_cells(&g, pos(&g, far_farm(&g).0), 16, 26)[0];
    for e in Spiral::get().up_to(8) {
        g.set_land_dark(from.offset(e.dx as i32, e.dy as i32), true);
    }
    let m = free_cells(&g, from, 2, 4).into_iter().find(|&m| !g.world.blocked(m.offset(-1, 1))).unwrap();
    let i = g.world.idx(m);
    (g.world.deco[i], g.world.deco_stage[i]) = (wusel_game::ids::object::MUSHROOM_DARK1, 3);
    let gardener = g.spawn_settler(1, dark::GARDENER, from).unwrap();
    // (sent to where he stands, on green land)
    g.set_land_dark(from, false);
    g.step(&[(1, Command::MoveSpecialists { player: 1, ids: vec![gardener], to: from })]);
    let greens = |g: &Game| Spiral::get().up_to(8).iter().filter(|e| !g.is_dark(from.offset(e.dx as i32, e.dy as i32))).count();
    let green = greens(&g);
    let beaten = (0..400).find(|_| {
        g.step(&[]);
        !g.mushroom_at(m)
    });
    assert!(beaten.is_some(), "the mushroom still stands");
    assert_eq!(greens(&g), green, "he worked on the land first");
    run(&mut g, 300);
    assert!(greens(&g) > green, "he did not go on with the land");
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

/// The third mission of the Dark Tribe: its temple strikes whoever stands on its dark land. On the
/// green land that gardeners have made beside it nobody is harmed.
#[test]
fn temple_strikes_enemies_on_dark_land() {
    let Some(mut g) = game("Map/Campaign/dark03.map") else {
        return;
    };
    let tp = pos(&g, temple(&g, 2));
    assert!(g.mushroom_farms(2) > 0);
    let spots = free_cells(&g, tp, 9, 14);
    let dark = *spots.iter().find(|&&c| Spiral::get().up_to(2).iter().all(|e| g.is_dark(c.offset(e.dx.into(), e.dy.into())))).expect("dark land");
    let green = *spots.iter().rev().find(|c| c.dist(dark) > 9).expect("room for a green patch");
    for e in Spiral::get().up_to(4) {
        g.set_land_dark(green.offset(e.dx as i32, e.dy as i32), false);
    }
    // three Viking swordsmen on each
    let mut group = |at: Pos| -> Vec<(Id, u32)> {
        let kind = g.is_dark(at);
        let cells: Vec<Pos> = free_cells(&g, at, 0, 2).into_iter().filter(|&c| g.is_dark(c) == kind).take(3).collect();
        let ids: Vec<Id> = cells.into_iter().map(|c| g.spawn_settler(1, 29, c).unwrap()).collect();
        assert_eq!(ids.len(), 3);
        ids.into_iter()
            .map(|id| {
                g.make_unit(id);
                (id, g.entities.get(id).unwrap().uid)
            })
            .collect()
    };
    let (on_dark, on_green) = (group(dark), group(green));
    let shown = |g: &Game| g.revealed.iter().filter(|r| r.at == tp && r.until > g.tick).map(|r| r.player).collect::<Vec<_>>();
    assert!(shown(&g).is_empty());
    let mut struck: Vec<Pos> = Vec::new();
    for _ in 0..80 {
        g.step(&[]);
        for e in &g.dark.events {
            if let dark::DarkEvent::Strike { from, to } = e {
                assert!(*from != tp || g.is_dark(*to), "{to:?} is green");
                struck.push(*to);
            }
        }
    }
    let left = |g: &Game, all: &[(Id, u32)]| all.iter().filter(|(i, u)| g.entities.get(*i).is_some_and(|e| e.alive && e.uid == *u)).count();
    assert!(struck.len() >= 2 && left(&g, &on_dark) <= 1, "{struck:?}, {} of 3 left", left(&g, &on_dark));
    assert!(!struck.iter().any(|c| c.dist(green) <= 3), "{struck:?} beside {green:?}");

    // whoever is struck sees the temple, also when nobody is left there, and only for a moment
    for (i, u) in on_dark.into_iter().chain(on_green) {
        if g.entities.get(i).is_some_and(|e| e.alive && e.uid == u) {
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

/// Dark03 with a manakopter of the Dark Tribe's beside its temple. Its computer player rests: it would
/// take soldiers who are on their way to the manakopter along for squads of its own.
fn kopter_waits() -> Option<(Game, Id, Pos)> {
    let mut g = game("Map/Campaign/dark03.map")?;
    g.rest_computer(2, true);
    let tp = pos(&g, temple(&g, 2));
    let at = free_cells(&g, tp, 6, 8)[0];
    let k = g.create_kopter(2, at, 0).unwrap();
    Some((g, k, at))
}

/// Swordsmen of the Dark Tribe on the first `n` of these cells.
fn dark_swordsmen(g: &mut Game, cells: Vec<Pos>, n: usize) -> Vec<Id> {
    let mut all = Vec::new();
    for c in cells.into_iter().take(n) {
        let id = g.spawn_settler(2, 29, c).unwrap();
        g.make_unit(id);
        all.push(id);
    }
    all
}

/// Who of `ids` is not in the manakopter once all are in or 2000 ticks are over: where he is, where he
/// goes, what he does.
fn left_outside(g: &mut Game, k: Id, ids: &[Id]) -> Vec<String> {
    for _ in 0..2000 {
        g.step(&[]);
        if ids.iter().all(|id| g.kopter_passengers(k).contains(id)) {
            break;
        }
    }
    let inside = g.kopter_passengers(k);
    let tell = |id: &Id| format!("{:?} {:?}", pos(g, *id), g.unit(*id).map(|u| (u.dest, u.mode, u.building)));
    ids.iter().filter(|id| !inside.contains(id)).map(tell).collect()
}

/// With the rule `seats_count` only as many go to a manakopter as it has room for, the same ones
/// when they are sent again, and all of them get in. In matches from before everybody goes.
#[test]
fn a_manakopter_calls_as_many_as_it_has_seats() {
    let Some((mut g, k, at)) = kopter_waits() else {
        return;
    };
    let cells = free_cells(&g, at, 4, 14);
    let crew = dark_swordsmen(&mut g, cells, 30);
    let board = Command::DarkBoard { player: 2, kopter: k, ids: crew.clone() };
    let sent = |g: &Game| crew.iter().copied().filter(|&id| g.unit(id).is_some_and(|u| u.dest.is_some() || u.inside)).collect::<Vec<Id>>();
    let mut old = g.clone();
    old.step(&[(2, board.clone())]);
    assert_eq!(sent(&old).len(), 30, "as it was");

    g.tweaks.seats_count = true;
    let ride = g.ride(2, k, &crew).expect("an own one");
    assert_eq!((ride.seats, ride.free, ride.who.len()), (20, 20, 20));
    let mut who = ride.who.clone();
    who.sort_by_key(|id| crew.iter().position(|c| c == id));
    g.step(&[(2, board.clone())]);
    assert_eq!(sent(&g), who);
    g.step(&[(2, board.clone())]);
    assert_eq!(sent(&g), who, "sent again");
    // those who are on the way have their seats
    let rest: Vec<Id> = crew.iter().copied().filter(|id| !who.contains(id)).collect();
    let left = g.ride(2, k, &rest).unwrap();
    assert_eq!((left.free, left.who), (0, Vec::new()));
    // somebody who gets another order is not fetched back, and his seat is free
    let mut other = g.clone();
    let gone = who[0];
    let to = free_cells(&g, at, 7, 7).into_iter().max_by_key(|c| c.dist(pos(&g, gone))).unwrap();
    other.step(&[(2, Command::MoveUnits { player: 2, ids: vec![gone], to, flags: 0 })]);
    assert_eq!(other.ride(2, k, &rest).unwrap().free, 1);
    for (g, all) in [(&mut g, &who[..]), (&mut other, &who[1..])] {
        assert_eq!(left_outside(g, k, all), Vec::<String>::new());
        run(g, 200);
        assert_eq!(g.kopter_passengers(k).len(), all.len());
    }
}

/// All who are called get in, also if they come in one crowd from the same side and stand in each
/// other's way. In matches from before some of them stop in the crowd and stay outside.
#[test]
fn a_crowd_from_one_side_gets_into_a_manakopter() {
    let Some((g, k, at)) = kopter_waits() else {
        return;
    };
    let land = |c: Pos| g.tiling().sector(&g.world, c);
    let near: Vec<Pos> = free_cells(&g, at, 4, 14).into_iter().filter(|&c| land(c) == land(at)).collect();
    let (mut now, mut before) = (Vec::new(), Vec::new());
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let mut g = g.clone();
        let side = near.iter().copied().filter(|c| (c.x - at.x) * dx + (c.y - at.y) * dy > 2).collect();
        let crew = dark_swordsmen(&mut g, side, 20);
        for (rule, outside) in [(true, &mut now), (false, &mut before)] {
            let mut g = g.clone();
            g.tweaks.seats_count = rule;
            g.step(&[(2, Command::DarkBoard { player: 2, kopter: k, ids: crew.clone() })]);
            outside.push((crew.len(), left_outside(&mut g, k, &crew)));
        }
    }
    assert!(now.iter().all(|x| x.0 == 20 && x.1.is_empty()), "manakopter at {at:?}: {now:#?}");
    assert!(before.iter().any(|x| !x.1.is_empty()), "everybody got in before, too");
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

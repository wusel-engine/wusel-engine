//! The Dark Tribe as a tribe of its own (`Tweaks::dark_full`): the temple it
//! must not lose, farms, slaves, gardeners, its fighters and its manakopter.

use crate::numbers::{changed, rules};
use std::sync::Arc;
use wusel_formats::install;
use wusel_game::dark::{self, bt, full, play, set};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};
use wusel_game::world::flag;

const DARK: u8 = 1;
const ROMANS: u8 = 2;

/// A free game of these tribes on a map for several, everybody of `kind`
/// (1 people, 2 and 3 computers).
fn free_game(rules: Arc<Rules>, tribes: &[u8], kind: u8, full: bool) -> Option<Game> {
    let map = wusel_game::randmap::open_map(&install::find()?.join("Map/Multiplayer/Rush Me.map")).ok()?;
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 2;
    setup.dark_full = full;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    Some(Game::from_map_with(&map, rules, setup).unwrap())
}

fn houses(g: &Game, player: u8, btype: u16) -> Vec<Id> {
    let is = |k: &Kind| matches!(k, Kind::Building(b) if b.btype == btype);
    g.entities.iter().filter(|e| e.alive && e.owner == player && is(&e.kind)).map(|e| e.id).collect()
}

#[test]
fn what_it_costs_can_be_changed() {
    let Some(rules) = rules() else { return };
    let rules = changed(&rules, &[("3/slave.played.mana", 7), ("3/mushroomfarm.played.mana", 31), ("3/manacopter.played.mana", 200)]);
    let Some(g) = free_game(rules, &[3, 0], 1, true) else { return };
    assert!(g.dark_full(DARK) && g.dark_playable(DARK) && !g.dark_full(ROMANS));
    assert_eq!(g.dark_unit_price(DARK, dark::SLAVE), Some((7, 28)));
    assert_eq!(g.dark_unit_price(DARK, dark::DARK_GARDENER), Some((100, 42)));
    assert_eq!((g.dark_price(DARK, bt::MUSHROOM_FARM), g.dark_price(DARK, bt::KOPTER_HALL), g.dark_price(DARK, bt::FORTRESS)), (31, 100, 150));
    assert_eq!(g.kopter_requirements(DARK), (0, 0, 200));
    assert!(full::UNITS.iter().all(|&u| g.dark_makes(DARK, u, bt::DARK_TEMPLE) && g.dark_makes(DARK, u, bt::FORTRESS)));
    assert_eq!(g.dark_menu(DARK), set::FULL_MENU);
}

#[test]
fn matches_from_before_keep_their_towers() {
    let Some(rules) = rules() else { return };
    let Some(g) = free_game(rules, &[3, 0], 1, false) else { return };
    assert!(g.dark_playable(DARK) && !g.dark_full(DARK));
    assert_eq!((houses(&g, DARK, set::TEMPLE).len(), houses(&g, DARK, bt::DARK_TEMPLE).len()), (1, 0));
    assert_eq!(g.dark_unit_price(DARK, dark::BOWMAN), play::unit_price(dark::BOWMAN));
    assert_eq!(g.dark_price(DARK, set::TOWER), set::house(set::TOWER).unwrap().mana);
    assert!(g.dark_may_build(DARK, set::CAMP) && !g.dark_may_build(DARK, bt::DARK_TEMPLE));
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

fn people(g: &Game, player: u8, stype: u16) -> Vec<Id> {
    let is = |k: &Kind| matches!(k, Kind::Settler(s) if s.stype == stype);
    g.entities.iter().filter(|e| e.alive && e.owner == player && is(&e.kind)).map(|e| e.id).collect()
}

fn pos(g: &Game, id: Id) -> Pos {
    g.entities.get(id).unwrap().pos
}

fn temple(g: &Game) -> Id {
    houses(g, DARK, bt::DARK_TEMPLE)[0]
}

/// The nearest place to the temple for a house.
fn place(g: &Game, btype: u16) -> Pos {
    let at = pos(g, temple(g));
    let mut cells = Spiral::get().entries.iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
    cells.find(|&c| g.world.inside(c) && g.check_build(DARK, btype, c).is_some()).expect("no place")
}

/// Everything he has is dark but what nobody can walk on.
fn land(g: &Game, player: u8) -> (usize, usize) {
    let own = (0..g.world.cells()).filter(|&i| g.world.owner[i] == player);
    own.fold((0, 0), |n, i| if g.world.flags[i] & flag::DARK != 0 { (n.0 + 1, n.1) } else { (n.0, n.1 + 1) })
}

#[test]
fn it_begins_with_a_temple() {
    let Some(rules) = rules() else { return };
    let Some(g) = free_game(rules, &[3, 0], 1, true) else { return };
    assert_eq!((houses(&g, DARK, bt::DARK_TEMPLE).len(), houses(&g, DARK, bt::MUSHROOM_FARM).len()), (1, 1));
    assert!([set::TOWER, set::FORTRESS, set::TEMPLE, set::CAMP].iter().all(|&h| houses(&g, DARK, h).is_empty()));
    let n = |t| people(&g, DARK, t).len();
    assert_eq!((n(dark::SLAVE), n(dark::DARK_GARDENER), n(dark::SWORDSMAN), n(dark::BOWMAN)), (12, 3, 10, 4));
    assert_eq!(g.players[0].mana, 130);
    let (dark, green) = land(&g, DARK);
    assert!(dark > 1500 && green * 10 < dark, "{dark} dark, {green} green");
    assert_eq!(land(&g, ROMANS).0, 0);
    assert!(!g.loss_rule(DARK.into()) && !g.loss_rule(ROMANS.into()));
}

/// At every starting place of some maps there is room for the temple and a farm. (`examples/temples.rs` looks at all maps.)
#[test]
fn the_temple_has_a_place() {
    let (Some(rules), Some(folder)) = (rules(), install::find()) else { return };
    let mut maps: Vec<_> = std::fs::read_dir(folder.join("Map/Multiplayer")).unwrap().flatten().map(|e| e.path()).collect();
    maps.retain(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")));
    maps.sort();
    let mut looked = 0;
    for path in maps.iter().step_by(9) {
        let map = wusel_game::randmap::open_map(path).unwrap();
        for n in 0..map.players().unwrap().len() {
            let mut setup = GameSetup::from_map(&map);
            setup.start_resources = 2;
            setup.dark_full = true;
            setup.tribes.resize(setup.slots.len(), 0);
            setup.tribes[n] = 3;
            setup.slots.iter_mut().enumerate().for_each(|(k, s)| *s = Slot { team: k as u8 + 1, kind: 1 });
            let g = Game::from_map_with(&map, rules.clone(), setup).unwrap();
            let player = n as u8 + 1;
            if !g.dark_full(player) {
                continue;
            }
            let (temple, farms) = (houses(&g, player, bt::DARK_TEMPLE), houses(&g, player, bt::MUSHROOM_FARM).len());
            assert_eq!((temple.len(), farms), (1, 1), "{}, player {player}", path.display());
            let start = map.players().unwrap()[n].start;
            let far = pos(&g, temple[0]).dist(Pos::new(start.0 as i32, start.1 as i32));
            // (whoever has his temple further away begins there)
            assert!(far <= 40 || g.players[n].start == pos(&g, temple[0]), "{}, player {player}: {far} cells away", path.display());
            looked += 1;
        }
    }
    assert!(looked > 5);
}

#[test]
fn the_temple_trains_all_kinds_side_by_side() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    g.players[0].mana = 1000;
    let before: Vec<usize> = full::UNITS.iter().map(|&u| people(&g, DARK, u).len()).collect();
    let orders: Vec<_> = (0..5).map(|slot| (DARK, Command::DarkTempleOrder { player: DARK, slot, count: 1 })).collect();
    g.step(&orders);
    // (the slowest takes eight seconds, and who waits at the temple may have gone in)
    run(&mut g, 14 * 10);
    let after: Vec<usize> = full::UNITS.iter().map(|&u| people(&g, DARK, u).len()).collect();
    for (k, (a, b)) in after.iter().zip(&before).enumerate().take(4) {
        assert_eq!(*a, b + 1, "unit {k}");
    }
    assert!(g.players[0].mana <= 1000 - (5 + 100 + 25 + 30 + 45) + 30, "{}", g.players[0].mana);
    assert_eq!(g.dark_player_ref(DARK).unwrap().orders, [0; 6]);
    // nobody gets a temple or a second fortress, and his own stays
    let id = temple(&g);
    let at = place(&g, bt::FORTRESS);
    g.players[0].mana = 1000;
    g.step(&[(DARK, Command::Demolish { id }), (DARK, Command::Build { player: DARK, btype: bt::FORTRESS, at })]);
    assert_eq!((houses(&g, DARK, bt::DARK_TEMPLE), houses(&g, DARK, bt::FORTRESS).len()), (vec![id], 1));
    assert!(g.players[0].mana < 1000 - 150 + 20);
    let anywhere = |g: &Game, btype| (0..g.world.cells()).step_by(7).any(|i| g.check_build(DARK, btype, g.world.pos(i)).is_some());
    assert!(!anywhere(&g, bt::FORTRESS) && !anywhere(&g, bt::DARK_TEMPLE) && anywhere(&g, bt::MUSHROOM_FARM));
}

#[test]
fn who_is_done_goes_where_he_is_told() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let seat = temple(&g);
    assert_eq!(g.dark_rally(seat), None);
    let home = pos(&g, seat);
    let sector = |g: &mut Game, c| {
        g.rebuild_tiling();
        g.free_cell_near(c)
    };
    let to = sector(&mut g, home.offset(0, 18)).unwrap();
    let old = people(&g, DARK, dark::SWORDSMAN);
    g.step(&[(DARK, Command::SetWorkArea { id: seat, at: to }), (DARK, Command::DarkTempleOrder { player: DARK, slot: 0, count: 2 })]);
    assert_eq!(g.dark_rally(seat), Some(to));
    run(&mut g, 14 * 60);
    let new: Vec<Id> = people(&g, DARK, dark::SWORDSMAN).into_iter().filter(|id| !old.contains(id)).collect();
    assert_eq!(new.len(), 2);
    for id in new {
        assert!(pos(&g, id).dist(to) < 10, "{:?} is not at {to:?}", pos(&g, id));
    }
}

#[test]
fn without_the_temple_all_is_lost() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    g.players[0].mana = 1000;
    let at = place(&g, bt::FORTRESS);
    g.step(&[(DARK, Command::Build { player: DARK, btype: bt::FORTRESS, at })]);
    run(&mut g, 14 * 70);
    let fortress = houses(&g, DARK, bt::FORTRESS)[0];
    assert!(g.dark_trains(fortress));
    let id = temple(&g);
    g.collapse_dark_building(fortress, ROMANS);
    assert!(!g.loss_rule(DARK.into()) && g.dark_may_build(DARK, bt::FORTRESS));
    g.collapse_dark_building(id, ROMANS);
    assert!(g.loss_rule(DARK.into()));
}

#[test]
fn three_slaves_make_fifteen_mana_a_minute() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let farm = houses(&g, DARK, bt::MUSHROOM_FARM)[0];
    let minute = 14 * 60;
    run(&mut g, 2 * minute);
    assert_eq!((g.slaves_at(farm), g.dark_farm_minute(farm)), (play::FARM_SLAVES, 15));
    // six wait at the temple, the others have gone in
    assert_eq!(people(&g, DARK, dark::SLAVE).len(), play::FARM_SLAVES + 6);
    assert!(people(&g, DARK, dark::MUSHROOM_FARMER).is_empty());
    let before = g.players[0].mana_total;
    run(&mut g, 4 * minute);
    let made = g.players[0].mana_total - before;
    assert!((50..=70).contains(&made), "{made} in four minutes");
    // they come back to their farm
    assert_eq!(g.slaves_at(farm), play::FARM_SLAVES);
    assert!(g.dark_player_ref(DARK).unwrap().mana_spheres > 8);
}

#[test]
fn slaves_carry_the_mana_to_the_nearest_of_both() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let farm = houses(&g, DARK, bt::MUSHROOM_FARM)[0];
    let carries = |g: &Game| g.dark.workers.values().find(|w| w.task == dark::Task::GoTemple).map(|w| (w.building, w.building2, w.mana));
    for _ in 0..14 * 120 {
        g.step(&[]);
        if carries(&g).is_some() {
            break;
        }
    }
    let (from, to, mana) = carries(&g).expect("nobody carries mana");
    assert_eq!((from, to), (farm, temple(&g)));
    assert!(mana >= full::LOAD);
}

/// The open ground around the walls of a house turns green, by a gardener of the Romans.
fn heal_around(g: &mut Game, id: Id) {
    for c in g.ground_around(id) {
        g.gardener_heals(c, ROMANS);
    }
}

#[test]
fn gardeners_stay_in_their_circle() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let home = pos(&g, temple(&g));
    let all = people(&g, DARK, dark::DARK_GARDENER);
    let mut cells = Spiral::get().entries.iter().map(|e| home.offset(e.dx.into(), e.dy.into()));
    let at = cells.find(|&c| g.world.inside(c) && g.world.free(c) && !g.is_dark(c) && g.world.owner_at(c) == 0 && home.dist(c) > 20).unwrap();
    let before: Vec<bool> = g.world.flags.iter().map(|f| f & flag::DARK != 0).collect();
    g.step(&[(DARK, Command::DarkWork { player: DARK, ids: all.clone(), at })]);
    let circle = (at, g.dark_circle_radius());
    assert!(all.iter().all(|&id| g.dark_circle(id) == Some(circle)));
    run(&mut g, 14 * 180);
    let new: Vec<Pos> = (0..g.world.cells()).filter(|&i| g.world.flags[i] & flag::DARK != 0 && !before[i]).map(|i| g.world.pos(i)).collect();
    assert!(new.len() > 30, "only {} cells", new.len());
    assert!(new.iter().all(|&c| g.world.owner_at(c) == DARK && c.dist(at) <= circle.1 + 2));
    assert!(all.iter().all(|&id| g.dark_circle(id) == Some(circle)));
    // somebody else's gardeners cannot be sent, one's own look for work themselves if they are told to
    g.step(&[(DARK, Command::DarkRoam { player: ROMANS, ids: all.clone() })]);
    assert!(all.iter().all(|&id| g.dark_circle(id).is_some()));
    g.step(&[(DARK, Command::DarkRoam { player: DARK, ids: all.clone() })]);
    assert!(all.iter().all(|&id| g.dark_circle(id).is_none()));
}

#[test]
fn land_that_turns_green_is_lost_and_the_temple_falls_with_it() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let id = temple(&g);
    let around = g.ground_around(id);
    assert!(around.iter().any(|&c| g.is_dark(c)));
    heal_around(&mut g, id);
    assert!(around.iter().all(|&c| !g.is_dark(c) && g.world.owner_at(c) != DARK));
    assert!(houses(&g, DARK, bt::DARK_TEMPLE).is_empty());
    // who has lost has nothing left: no house, no land
    run(&mut g, 14 * 30);
    assert!(g.defeated(DARK) && houses(&g, DARK, bt::MUSHROOM_FARM).is_empty());
    assert_eq!(land(&g, DARK), (0, 0));
}

#[test]
fn a_site_falls_with_its_land() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    g.players[0].mana = 1000;
    let at = place(&g, bt::KOPTER_HALL);
    g.step(&[(DARK, Command::Build { player: DARK, btype: bt::KOPTER_HALL, at })]);
    let site = houses(&g, DARK, bt::KOPTER_HALL)[0];
    heal_around(&mut g, site);
    assert!(houses(&g, DARK, bt::KOPTER_HALL).is_empty());
    assert!(!houses(&g, DARK, bt::DARK_TEMPLE).is_empty());
}

#[test]
fn dark_land_is_seen_but_that_of_another_dark_tribe() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 3, 0], 1, true) else { return };
    let far = pos(&g, houses(&g, 2, bt::DARK_TEMPLE)[0]);
    // somewhere near the other temple there is dark land of nobody
    let cells: Vec<Pos> = Spiral::get().up_to(6).iter().map(|e| far.offset(e.dx.into(), e.dy.into())).filter(|&c| g.is_dark(c)).collect();
    let fog = |g: &Game, who: u8| wusel_game::fog::Fog::new(g, who);
    assert!(cells.iter().all(|&c| !fog(&g, 1).visible(c)));
    for &c in &cells {
        let i = g.world.idx(c);
        g.world.owner[i] = 0;
    }
    let (dark, other) = (fog(&g, 1), fog(&g, 3));
    assert!(cells.iter().all(|&c| dark.visible(c) && !other.visible(c)));
}

#[test]
fn fighters_learn_once_for_all() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    g.players[0].mana = 1500;
    let (sword, bow) = (people(&g, DARK, dark::SWORDSMAN)[0], people(&g, DARK, dark::BOWMAN)[0]);
    let health = |g: &Game, id| g.settler_hp(id).unwrap();
    let full = health(&g, sword).1;
    g.entities.get_mut(sword).unwrap().health -= 20;
    // neither somebody else nor for a kind there is not
    g.step(&[(DARK, Command::DarkUpgrade { player: ROMANS, slot: 0 }), (DARK, Command::DarkUpgrade { player: DARK, slot: 2 })]);
    assert_eq!((g.dark_level(DARK, dark::SWORDSMAN), g.dark_level(ROMANS, dark::SWORDSMAN)), (1, 1));
    assert_eq!(g.dark_upgrade_price(DARK, 0), Some(300));
    let before = g.players[0].mana;
    g.step(&[(DARK, Command::DarkUpgrade { player: DARK, slot: 0 })]);
    assert_eq!((g.dark_level(DARK, dark::SWORDSMAN), g.dark_level(DARK, dark::BOWMAN)), (2, 1));
    assert!(g.players[0].mana <= before - 300 + 5);
    assert_eq!(health(&g, sword), (full * 3 / 2 - 20, full * 3 / 2));
    assert_eq!(health(&g, bow).0, health(&g, bow).1);
    // the third level is dearer than what is left, and there is no fourth
    g.players[0].mana = 899;
    g.step(&[(DARK, Command::DarkUpgrade { player: DARK, slot: 0 })]);
    assert_eq!(g.dark_level(DARK, dark::SWORDSMAN), 2);
    g.players[0].mana = 900;
    g.step(&[(DARK, Command::DarkUpgrade { player: DARK, slot: 0 })]);
    assert_eq!((g.dark_level(DARK, dark::SWORDSMAN), g.dark_upgrade_price(DARK, 0)), (3, None));
    assert!(health(&g, sword).1 > full * 2);
}

#[test]
fn its_fighters_pull_towers_down() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let tower = *g.mil.towers.iter().find(|(id, t)| t.occupied && g.entities.get(**id).is_some_and(|e| e.owner == ROMANS)).unwrap().0;
    let at = pos(&g, tower);
    assert_eq!(g.world.owner_at(at), ROMANS);
    let t = g.mil.towers.get_mut(&tower).unwrap();
    (t.occupied, t.guard) = (false, 0);
    t.slots.fill(0);
    let sword = people(&g, DARK, dark::SWORDSMAN)[0];
    g.enter_building(sword, tower);
    assert!(!g.entities.get(tower).is_some_and(|e| e.alive && e.pos == at && matches!(e.kind, Kind::Building(_))));
    assert!(g.entities.get(sword).is_some_and(|e| e.alive) && g.on_map(sword));
    // the land is free: gardeners can have it now
    assert_eq!(g.world.owner_at(at), 0);
    assert_eq!((0..g.world.cells()).filter(|&i| g.world.owner[i] == DARK && g.world.pos(i).dist(at) < 20).count(), 0);
}

#[test]
fn another_dark_tribe_falls_to_gardeners_who_are_sent_there() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 3], 1, true) else { return };
    let farm = houses(&g, 2, bt::MUSHROOM_FARM)[0];
    let at = pos(&g, farm);
    let gardener = people(&g, DARK, dark::DARK_GARDENER)[0];
    let door = g.free_cell_near(at.offset(0, 8)).unwrap();
    // (he has come a long way)
    let i = g.world.idx(pos(&g, gardener));
    g.world.map_obj[i] = 0;
    g.entities.get_mut(gardener).unwrap().pos = door;
    let i = g.world.idx(door);
    g.world.map_obj[i] = gardener;
    g.step(&[(DARK, Command::DarkWork { player: DARK, ids: vec![gardener], at })]);
    run(&mut g, 14 * 60);
    let won = (0..g.world.cells()).filter(|&i| g.world.owner[i] == DARK && g.world.pos(i).dist(at) < 30).count();
    assert!(won > 10, "only {won} cells");
}

/// Free cells around a place, so many cells away from it, the nearest first.
fn cells_around(g: &Game, at: Pos, from: i32, to: usize) -> Vec<Pos> {
    let around = Spiral::get().up_to(to).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
    around.filter(|&c| g.world.free(c) && c.dist(at) >= from && g.tiling().sector(&g.world, c) == g.tiling().sector(&g.world, at)).collect()
}

/// New ones of a kind, somewhere on the map.
fn put(g: &mut Game, stype: u16, cells: &[Pos]) -> Vec<Id> {
    let one = |&c: &Pos| {
        let id = g.spawn_settler(DARK, stype, c).unwrap();
        if stype == dark::SWORDSMAN {
            g.make_unit(id);
        }
        id
    };
    cells.iter().map(one).collect()
}

/// A manakopter of the tribe near its temple.
fn kopter(g: &mut Game) -> Id {
    let at = g.free_cell_near(pos(g, temple(g)).offset(0, 10)).unwrap();
    g.create_kopter(DARK, at, 0).unwrap()
}

fn until(g: &mut Game, ticks: u32, mut done: impl FnMut(&Game) -> bool) -> bool {
    (0..ticks).any(|_| {
        g.step(&[]);
        done(g)
    })
}

#[test]
fn the_manakopter_comes_to_those_who_get_in() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let k = kopter(&mut g);
    let home = pos(&g, k);
    let there = cells_around(&g, home, 30, 34)[0];
    let cells: Vec<Pos> = cells_around(&g, there, 0, 7).into_iter().take(25).collect();
    assert_eq!(cells.len(), 25);
    let crew = put(&mut g, dark::SWORDSMAN, &cells);
    let ride = g.ride(DARK, k, &crew).expect("his own one");
    assert_eq!((ride.seats, ride.free, ride.who.len()), (20, 20, 20));
    let board = Command::DarkBoard { player: DARK, kopter: k, ids: crew.clone() };
    g.step(&[(DARK, board.clone())]);
    assert!(!g.dark.kopters[&k].landed || g.dark.kopters[&k].dest.is_some_and(|d| d.dist(there) < 10));
    // ordered once more nobody else comes along
    run(&mut g, 20);
    g.step(&[(DARK, board)]);
    assert_eq!(g.ride(DARK, k, &[]).unwrap().free, 0);
    let full = until(&mut g, 14 * 90, |g| g.kopter_passengers(k).len() == 20);
    assert!(full, "{} are in", g.kopter_passengers(k).len());
    assert!(pos(&g, k).dist(there) < 10, "they have gone to it");
    assert_eq!(crew.iter().filter(|&&id| g.on_map(id)).count(), 5);
    assert!(g.dark.kopters[&k].boarding.is_empty() || until(&mut g, 60, |g| g.dark.kopters[&k].boarding.is_empty()));
}

/// Somebody who stands near it, but with water all around him, is not waited for; the others get in.
#[test]
fn the_manakopter_waits_for_nobody_who_cannot_get_there() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let k = kopter(&mut g);
    let home = pos(&g, k);
    let island = cells_around(&g, home, 8, 8)[0];
    let near: Vec<Pos> = cells_around(&g, home, 5, 6).into_iter().filter(|c| c.dist(island) > 4).take(3).collect();
    for c in cells_around(&g, island, 2, 3) {
        let i = g.world.idx(c);
        g.world.ground[i] = 5;
        g.world.flags[i] |= flag::BLOCKED;
    }
    g.rebuild_tiling();
    let lonely = put(&mut g, dark::SWORDSMAN, &[island])[0];
    let crew = put(&mut g, dark::SWORDSMAN, &near);
    let ids = crew.iter().copied().chain([lonely]).collect();
    g.step(&[(DARK, Command::DarkBoard { player: DARK, kopter: k, ids })]);
    assert!(g.dark.kopters[&k].boarding.iter().any(|b| b.0 == lonely) && g.dark.kopters[&k].dest.is_none());
    let done = until(&mut g, 14 * 60, |g| g.kopter_passengers(k).len() == 3 && g.dark.kopters[&k].boarding.is_empty());
    assert!(done, "{} are in, it waits for {:?}", g.kopter_passengers(k).len(), g.dark.kopters[&k].boarding);
    assert!(g.on_map(lonely) && pos(&g, lonely).dist(island) <= 2);
    assert_eq!(g.ride(DARK, k, &[]).unwrap().free, 17);
}

/// It is sent onto a lake, docks at the shore and lets them out there. Whoever gives it another order on
/// the way keeps them aboard.
#[test]
fn the_manakopter_docks_on_land_and_lets_them_out_there() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let k = kopter(&mut g);
    let home = pos(&g, k);
    let cells = cells_around(&g, home, 1, 2);
    let crew = put(&mut g, dark::SWORDSMAN, &cells[..3]);
    let all = [people(&g, DARK, dark::DARK_GARDENER)[0], people(&g, DARK, dark::SLAVE)[0]];
    let ids: Vec<Id> = crew.iter().copied().chain(all).collect();
    g.step(&[(DARK, Command::DarkBoard { player: DARK, kopter: k, ids: ids.clone() })]);
    assert!(until(&mut g, 14 * 60, |g| g.kopter_passengers(k).len() == 5), "{} are in", g.kopter_passengers(k).len());
    let lake = cells_around(&g, pos(&g, k), 32, 36)[0];
    for e in Spiral::get().up_to(8) {
        let c = lake.offset(e.dx.into(), e.dy.into());
        if g.world.inside(c) {
            let i = g.world.idx(c);
            g.world.ground[i] = 5;
            g.world.flags[i] |= flag::BLOCKED;
        }
    }
    let unload = Command::UnloadAt { player: DARK, ids: vec![k, k], to: lake };
    // somebody else has nothing to say here
    g.step(&[(ROMANS, Command::UnloadAt { player: ROMANS, ids: vec![k], to: lake })]);
    assert_eq!(g.dark.kopters[&k].dest, None);
    g.step(&[(DARK, unload.clone())]);
    run(&mut g, 20);
    g.step(&[(DARK, Command::DarkFly { kopter: k, to: lake })]);
    let docked = |g: &Game| g.dark.kopters[&k].landed && g.dark.kopters[&k].dest.is_none();
    assert!(until(&mut g, 14 * 60, docked));
    let shore = pos(&g, k);
    let dry = |g: &Game, c: Pos| !g.is_water(c);
    assert!(dry(&g, shore) && (9..18).contains(&shore.dist(lake)), "{shore:?} at {lake:?}");
    assert_eq!(g.kopter_passengers(k).len(), 5, "only flown there");
    // one of them gets out, and nobody who is not aboard
    g.step(&[(DARK, Command::DarkLeave { kopter: k, id: crew[0] }), (DARK, Command::DarkLeave { kopter: k, id: temple(&g) })]);
    assert!(g.on_map(crew[0]) && g.kopter_passengers(k).len() == 4);
    g.step(&[(DARK, unload)]);
    assert!(until(&mut g, 14 * 60, |g| g.kopter_passengers(k).is_empty()));
    let at = pos(&g, k);
    assert!(ids.iter().all(|&id| g.on_map(id) && dry(&g, pos(&g, id)) && pos(&g, id).dist(at) <= 8));
    // the gardener begins his work here
    assert!(g.dark_circle(all[0]).is_some_and(|(c, _)| c.dist(at) <= 6));
    assert!(!g.dark.kopters[&k].unload);
}

#[test]
fn a_hall_has_one_manakopter() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let at = place(&g, bt::KOPTER_HALL);
    g.players[0].mana = 100;
    g.step(&[(DARK, Command::Build { player: DARK, btype: bt::KOPTER_HALL, at })]);
    let hall = houses(&g, DARK, bt::KOPTER_HALL)[0];
    assert!(until(&mut g, 14 * 180, |g| g.entities.building(hall).is_some_and(|b| b.site.is_none())));
    g.players[0].mana = 200;
    run(&mut g, 14 * 10);
    assert!(g.kopters_of(DARK).is_empty());
    g.players[0].mana = 600;
    assert!(until(&mut g, 14 * 30, |g| !g.kopters_of(DARK).is_empty()));
    assert!((350..390).contains(&g.players[0].mana), "{}", g.players[0].mana);
    run(&mut g, 14 * 30);
    let k = g.kopters_of(DARK);
    assert_eq!(k.len(), 1);
    // it is shot down: a new one, for the same price
    g.kopter_destroyed(k[0], ROMANS);
    assert!(until(&mut g, 14 * 30, |g| !g.kopters_of(DARK).is_empty()));
    assert!(g.players[0].mana < 200);
}

/// How far the gardeners around a house are.
fn siege(g: &Game, house: Id) -> String {
    let who = |c: Pos| (c, g.entities.get(g.world.map_obj[g.world.idx(c)]).map(|e| (e.owner, g.entities.settler(e.id).map(|s| s.stype))));
    let dark: Vec<_> = g.ground_around(house).into_iter().filter(|&c| g.is_dark(c)).map(who).collect();
    let who = people(g, ROMANS, dark::GARDENER).into_iter().map(|id| format!("{:?} {:?}", pos(g, id), g.specialist(id).map(|s| (s.phase, s.cell))));
    format!("{} cells are dark: {dark:?}, gardeners {:?}", dark.len(), who.collect::<Vec<_>>())
}

/// The whole way to beat it: gardeners bring its farm down, temple and fortress have no fire any more, and
/// gardeners make the land at the temple green. Soldiers alone cannot do it.
#[test]
fn the_others_win_with_gardeners() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    // (nobody defends it)
    for id in [dark::SWORDSMAN, dark::BOWMAN, dark::DARK_GARDENER].into_iter().flat_map(|t| people(&g, DARK, t)).collect::<Vec<Id>>() {
        g.remove_from_map(id);
    }
    let (seat, farm) = (temple(&g), houses(&g, DARK, bt::MUSHROOM_FARM)[0]);
    let uid = |g: &Game, id| g.entities.get(id).unwrap().uid;
    let stands = |id: Id, uid: u32| move |g: &Game| g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid);
    let (seat_stands, farm_stands) = (stands(seat, uid(&g, seat)), stands(farm, uid(&g, farm)));
    run(&mut g, 14 * 30);
    assert_eq!((g.slaves_at(farm), g.dark_farms_near(DARK, pos(&g, seat))), (play::FARM_SLAVES, 1));
    let soldier = |g: &mut Game| {
        let at = cells_around(g, g.free_cell_near(pos(g, seat).offset(0, 9)).unwrap(), 0, 6);
        let at = at.into_iter().find(|&c| g.is_dark(c)).unwrap();
        let id = g.spawn_settler(ROMANS, 29, at).unwrap();
        g.make_unit(id);
        id
    };
    let hurt = |g: &Game, id: Id| !g.entities.get(id).is_some_and(|e| e.alive) || g.settler_hp(id).is_some_and(|(hp, full)| hp < full);
    let one = soldier(&mut g);
    assert!(until(&mut g, 14 * 120, |g| hurt(g, one)), "no flames");
    // he can do nothing to the temple, whatever he is told
    g.step(&[(ROMANS, Command::MoveUnits { player: ROMANS, ids: vec![one], to: pos(&g, seat), flags: 0 })]);
    run(&mut g, 14 * 20);
    assert!(seat_stands(&g));

    let gardeners = |g: &mut Game, at: Pos| -> Vec<Id> {
        let door = g.free_cell_near(at.offset(0, 8)).unwrap();
        let cells: Vec<Pos> = cells_around(g, door, 0, 4).into_iter().take(6).collect();
        cells.iter().filter_map(|&c| g.spawn_settler(ROMANS, dark::GARDENER, c)).collect()
    };
    let at = pos(&g, farm);
    let ids = gardeners(&mut g, at);
    g.step(&[(ROMANS, Command::MoveSpecialists { player: ROMANS, ids, to: at })]);
    assert!(until(&mut g, 14 * 240, |g| !farm_stands(g)), "the farm stands, {}", siege(&g, farm));
    // (flames are for soldiers)
    assert_eq!(people(&g, ROMANS, dark::GARDENER).len(), 6);
    assert!(g.servants_freed(ROMANS) > 0 && g.farms_destroyed(ROMANS) == 1);
    assert_eq!(g.dark_farms_near(DARK, pos(&g, seat)), 0);
    run(&mut g, 60);
    let other = soldier(&mut g);
    run(&mut g, 14 * 60);
    assert!(!hurt(&g, other), "flames without a farm");
    // (he stays there, right at the walls, and steps aside when a gardener comes)

    let at = pos(&g, seat);
    let ids = gardeners(&mut g, at);
    g.step(&[(ROMANS, Command::MoveSpecialists { player: ROMANS, ids, to: at })]);
    assert!(until(&mut g, 14 * 400, |g| !seat_stands(g)), "the temple stands, {}", siege(&g, seat));
    run(&mut g, 60);
    assert!(g.defeated(DARK) && !g.defeated(ROMANS));
}

/// A computer plays it as a tribe of its own: farms with slaves, more land and an army, and none of the houses of before.
#[test]
fn a_computer_plays_it() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 3, true) else { return };
    let before = g.dark_player_ref(DARK).unwrap().land;
    run(&mut g, 14 * 60 * 25);
    let n = |t| people(&g, DARK, t).len();
    let farms = houses(&g, DARK, bt::MUSHROOM_FARM).into_iter().filter(|&f| g.entities.building(f).is_some_and(|b| b.site.is_none())).count();
    let (slaves, gardeners, fighters) = (n(dark::SLAVE), n(dark::DARK_GARDENER), n(dark::SWORDSMAN) + n(dark::BOWMAN));
    let land = g.dark_player_ref(DARK).unwrap().land;
    let all = format!("{farms} farms, {slaves} slaves, {gardeners} gardeners, {fighters} fighters, land {before} then {land}");
    println!("{all}");
    assert!(farms >= 4 && slaves >= 2 * farms && gardeners >= 2 && fighters > 25 && land > before, "{all}");
    assert!([set::TOWER, set::FORTRESS, set::TEMPLE, set::CAMP].iter().all(|&h| houses(&g, DARK, h).is_empty()));
}

/// A computer of another tribe knows how to beat it: its army comes, and then its gardeners, who make the land at its farms and
/// at its temple green.
#[test]
fn a_computer_beats_it_with_gardeners() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let home = g.free_cell_near(g.players[usize::from(ROMANS) - 1].start).unwrap();
    // (one group always stays at home, and each has a tower of its own)
    for _ in 0..2 {
        let at = cells_around(&g, home, 8, 40).into_iter().find(|&c| g.check_build(ROMANS, 46, c).is_some()).expect("a place for a tower");
        let tower = g.place_finished_building(ROMANS, 46, at).unwrap();
        assert!(g.ensure_tower(tower));
        g.add_soldier_to_start_tower(tower, 29);
    }
    let cells = cells_around(&g, home, 10, 24);
    for (k, &c) in cells.iter().step_by((cells.len() / 66).max(1)).take(66).enumerate() {
        let stype = if k < 6 { dark::GARDENER } else { [31, 31, 34][k % 3] };
        let id = g.spawn_settler(ROMANS, stype, c).unwrap();
        if k >= 6 {
            g.make_unit(id);
        }
    }
    g.set_ai(ROMANS, 3);
    // (after one minute, and with fewer than it would want)
    g.ai_set_var(ROMANS, "AttackDelay", [1; 3]);
    g.ai_set_var(ROMANS, "AttackThresholdPartial", [50; 3]);
    g.ai_set_var(ROMANS, "AttackThresholdTotal", [50; 3]);
    let farm = houses(&g, DARK, bt::MUSHROOM_FARM)[0];
    let how = |g: &Game| {
        let mil = g.ai.players[usize::from(ROMANS) - 1].mil.as_ref().unwrap();
        let fighters = |p: u8| [29, 30, 31, 32, 33, 34].map(|t| people(g, p, t).len());
        let first = |m: &[(Id, u32)]| m.first().and_then(|m| g.unit(m.0).map(|u| (pos(g, m.0), u.mode, u.target, u.building, u.inside)));
        let squads: Vec<_> = mil.squads.iter().map(|s| (s.kind, s.status, s.members.len(), first(&s.members), s.dest)).collect();
        format!("attacks {}, {:?}, fighters {:?} against {:?}, squads {squads:?}, {}", mil.attacks, mil.attack, fighters(ROMANS), fighters(DARK), siege(g, farm))
    };
    let mut story = Vec::new();
    let mut look = |g: &Game, done: bool| {
        if !done && g.tick % (14 * 60) == 0 {
            story.push(how(g));
        }
        done
    };
    // (which of its houses falls first is a matter of the land)
    let wins = until(&mut g, 14 * 60 * 40, |g| look(g, g.defeated(DARK)));
    assert!(wins && !g.defeated(ROMANS), "the temple stands: {}", story.join("\n"));
    // afterwards they all go home
    run(&mut g, 14 * 60 * 5);
    let army = |g: &Game| [31, 34].into_iter().flat_map(|t| people(g, ROMANS, t)).filter(|&id| !g.unit(id).is_some_and(|u| u.inside)).collect::<Vec<Id>>();
    let away: Vec<_> = army(&g).into_iter().filter(|&id| pos(&g, id).dist(home) > 90).map(|id| (pos(&g, id), g.unit(id).cloned())).collect();
    assert!(away.is_empty(), "they stay there: {away:?}, {}", how(&g));
}

/// An ally's gardeners leave its land as it is.
#[test]
fn allies_do_not_make_its_land_green() {
    let Some(rules) = rules() else { return };
    let Some(mut g) = free_game(rules, &[3, 0], 1, true) else { return };
    let at = g.ground_around(temple(&g)).into_iter().find(|&c| g.is_dark(c)).unwrap();
    let (enemy, team) = (g.mil.players[1].alliance, g.mil.players[0].alliance);
    g.mil.players[1].alliance = team;
    g.gardener_heals(at, ROMANS);
    assert!(g.is_dark(at));
    g.mil.players[1].alliance = enemy;
    g.gardener_heals(at, ROMANS);
    assert!(!g.is_dark(at));
}

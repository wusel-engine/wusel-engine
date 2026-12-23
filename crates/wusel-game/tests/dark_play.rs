//! The Dark Tribe as somebody plays it: the start, mana, houses that rise,
//! dark land, slaves, the temple's people, and that nobody else notices.

use std::sync::{Arc, OnceLock};
use wusel_formats::install;
use wusel_game::dark::{self, play, set};
use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::military::DARK_TRIBE;
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const DARK: u8 = 1;
const ROMANS: u8 = 2;
const SECOND: u32 = 14;

fn rules() -> Arc<Rules> {
    static R: OnceLock<Arc<Rules>> = OnceLock::new();
    R.get_or_init(|| Arc::new(Rules::load(&install::find().unwrap(), false).unwrap())).clone()
}

/// A free game of these tribes on a map for several, everybody of `kind`
/// (1 people, 2 and 3 computers).
fn free_game(tribes: &[u8], kind: u8) -> Option<Game> {
    let map = wusel_game::randmap::open_map(&install::find()?.join("Map/Multiplayer/Rush Me.map")).ok()?;
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 2;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < tribes.len() { Slot { team: n as u8 + 1, kind } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    Some(Game::from_map_with(&map, rules(), setup).unwrap())
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

fn houses(g: &Game, player: u8, btype: u16) -> Vec<Id> {
    let is = |k: &Kind| matches!(k, Kind::Building(b) if b.btype == btype);
    g.entities.iter().filter(|e| e.alive && e.owner == player && is(&e.kind)).map(|e| e.id).collect()
}

fn people(g: &Game, player: u8, stype: u16) -> Vec<Id> {
    let is = |k: &Kind| matches!(k, Kind::Settler(s) if s.stype == stype);
    g.entities.iter().filter(|e| e.alive && e.owner == player && is(&e.kind)).map(|e| e.id).collect()
}

fn mana(g: &Game) -> u32 {
    g.players[usize::from(DARK) - 1].mana
}

fn pos(g: &Game, id: Id) -> Pos {
    g.entities.get(id).unwrap().pos
}

/// The nearest place to `at` for a house.
fn place(g: &Game, btype: u16, at: Pos, from: usize) -> Pos {
    let sp = Spiral::get();
    let mut cells = sp.entries[sp.first(from)..].iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
    cells.find(|&c| g.world.inside(c) && g.check_build(DARK, btype, c).is_some()).expect("no place")
}

fn build(g: &mut Game, btype: u16) -> Id {
    let temple = pos(g, houses(g, DARK, set::TEMPLE)[0]);
    let at = place(g, btype, temple, 5);
    let before = houses(g, DARK, btype);
    g.step(&[(DARK, Command::Build { player: DARK, btype, at })]);
    let new = houses(g, DARK, btype).into_iter().find(|id| !before.contains(id));
    new.expect("not built")
}

fn is_site(g: &Game, id: Id) -> bool {
    g.entities.building(id).is_some_and(|b| b.site.is_some())
}

#[test]
fn it_starts_like_everybody_else() {
    let Some(g) = free_game(&[3, 0], 1) else { return };
    assert!(g.dark_playable(DARK) && !g.dark_playable(ROMANS));
    assert_eq!((houses(&g, DARK, set::TEMPLE).len(), houses(&g, DARK, set::FARM).len()), (1, 1));
    assert_eq!((mana(&g), people(&g, DARK, dark::SLAVE).len(), people(&g, DARK, dark::DARK_GARDENER).len()), (130, 9, 2));
    // nobody has land or soldiers for nothing
    let soldiers = |p| people(&g, p, dark::SWORDSMAN).len() + people(&g, p, dark::BOWMAN).len();
    assert!(soldiers(DARK) > 5 && soldiers(DARK) <= soldiers(ROMANS) + 5, "{} {}", soldiers(DARK), soldiers(ROMANS));
    // nothing of the economy it does not have
    assert!(people(&g, DARK, 1).is_empty(), "carriers");
    assert!(g.entities.iter().all(|e| e.owner != DARK || !matches!(e.kind, Kind::Pile(_))), "goods");
    let dark = |p: u8| (0..g.world.cells()).filter(|&i| g.world.owner[i] == p && g.world.flags[i] & 4 != 0).count();
    assert!(dark(DARK) > 500 && dark(ROMANS) == 0);
    assert!(!g.loss_rule(DARK.into()) && !g.loss_rule(ROMANS.into()));
}

#[test]
fn houses_cost_mana_and_rise_by_themselves() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let slaves = people(&g, DARK, dark::SLAVE);
    let mut alone = g.clone();
    for id in &slaves {
        alone.kill_entity(*id, 0);
    }
    let rise = |g: &mut Game| {
        let before = mana(g);
        let id = build(g, set::TOWER);
        assert!(is_site(g, id));
        let price = set::house(set::TOWER).unwrap();
        assert!(mana(g) + price.mana <= before + 8, "{before} {}", mana(g));
        (0..4 * price.rise).step_by(10).find(|_| {
            run(g, 10);
            !is_site(g, id)
        })
    };
    let (with, without) = (rise(&mut g).expect("never ready"), rise(&mut alone).expect("never ready"));
    let usual = set::house(set::TOWER).unwrap().rise;
    assert!((usual * 9 / 10..=usual * 12 / 10).contains(&without), "{without} of {usual}");
    assert!(with * 10 < without * 9, "slaves help: {with} {without}");
    // soldiers move in: more land
    run(&mut g, 60 * SECOND);
    let tower = houses(&g, DARK, set::TOWER)[0];
    assert!(g.mil.towers.get(&tower).is_some_and(|t| t.occupied));

    // no mana, no house; and half of it comes back
    g.players[0].mana = 20;
    let at = place(&g, set::FARM, pos(&g, houses(&g, DARK, set::TEMPLE)[0]), 5);
    g.step(&[(DARK, Command::Build { player: DARK, btype: set::FARM, at })]);
    assert_eq!(houses(&g, DARK, set::FARM).len(), 1);
    let before = mana(&g);
    g.step(&[(DARK, Command::Demolish { id: tower })]);
    assert_eq!(mana(&g), before + set::house(set::TOWER).unwrap().mana / 2);
    assert!(houses(&g, DARK, set::TOWER).is_empty());
}

#[test]
fn only_its_own_houses() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let temple = pos(&g, houses(&g, DARK, set::TEMPLE)[0]);
    for e in Spiral::get().up_to(35) {
        let c = temple.offset(e.dx.into(), e.dy.into());
        if g.world.inside(c) && g.world.owner[g.world.idx(c)] == DARK {
            g.set_land_dark(c, true);
        }
    }
    let g = g;
    let anywhere = |player, btype| {
        Spiral::get().up_to(35).iter().any(|e| g.check_build(player, btype, temple.offset(e.dx.into(), e.dy.into())).is_some())
    };
    for h in &set::HOUSES {
        assert!(anywhere(DARK, h.id) || matches!(h.id, set::TEMPLE | set::FORTRESS | set::HALL), "{}", h.id);
    }
    // a sawmill, a big residence, the tribe's houses of the campaigns
    for btype in [3, 42, dark::bt::DARK_TEMPLE, dark::bt::FORTRESS] {
        assert!(!anywhere(DARK, btype), "{btype}");
    }
    // the others cannot build on dark land, and have none of its houses
    let romans = g.players[1].start;
    assert!(Spiral::get().up_to(35).iter().all(|e| g.check_build(ROMANS, set::FARM, romans.offset(e.dx.into(), e.dy.into())).is_none()));
}

#[test]
fn farms_bring_mana_and_slaves_more_of_it() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let farm = houses(&g, DARK, set::FARM)[0];
    run(&mut g, 60 * SECOND);
    assert_eq!(g.slaves_at(farm), play::FARM_SLAVES);
    assert_eq!(g.sphere_mana(farm), play::SPHERE_MANA + 3 * play::SLAVE_MANA);
    let before = mana(&g);
    run(&mut g, 14 * 60 * SECOND);
    let spheres = g.dark_player_ref(DARK).unwrap().mana_spheres;
    assert!(spheres >= 3, "{spheres} spheres");
    assert_eq!(mana(&g), before + spheres * g.sphere_mana(farm));
}

/// Soldiers stand all around the temple: the farmer brings his mana all the same.
#[test]
fn a_crowd_at_the_door_is_no_obstacle() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let temple = pos(&g, houses(&g, DARK, set::TEMPLE)[0]);
    for _ in 0..40 {
        let c = g.free_cell_near(temple).unwrap();
        let id = g.spawn_settler(DARK, dark::SWORDSMAN, c).unwrap();
        g.make_unit(id);
    }
    let before = mana(&g);
    run(&mut g, 10 * 60 * SECOND);
    assert!(g.dark_player_ref(DARK).unwrap().mana_spheres >= 1);
    assert!(mana(&g) > before);
}

#[test]
fn dark_land_spreads_at_home_only() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let count = |g: &Game, p: u8| (0..g.world.cells()).filter(|&i| g.world.owner[i] == p && g.world.flags[i] & 4 != 0).count();
    let start = count(&g, DARK);
    // some of it in other hands
    let romans = g.players[1].start;
    for e in Spiral::get().up_to(9) {
        g.set_land_dark(romans.offset(e.dx.into(), e.dy.into()), true);
    }
    assert!(count(&g, ROMANS) > 100);
    run(&mut g, 4 * 60 * SECOND);
    assert!(count(&g, DARK) > 2 * start, "{start} {}", count(&g, DARK));
    assert_eq!(count(&g, ROMANS), 0, "it heals");
    let nobody = (0..g.world.cells()).filter(|&i| g.world.owner[i] == 0 && g.world.flags[i] & 4 != 0).count();
    assert_eq!(nobody, 0);
    // the strength away from home comes from it
    let land = g.dark_player_ref(DARK).unwrap().land;
    assert!(land.abs_diff(count(&g, DARK) as u32) < 400, "{land}");
}

#[test]
fn a_farm_falls_on_green_land() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    run(&mut g, 5 * SECOND);
    let farm = houses(&g, DARK, set::FARM)[0];
    let at = pos(&g, farm);
    // (the work of a gardener of the enemy)
    for e in Spiral::get().up_to(12) {
        let c = at.offset(e.dx.into(), e.dy.into());
        if g.is_dark(c) {
            g.gardener_heals(c, ROMANS);
        }
    }
    g.step(&[]);
    assert!(!houses(&g, DARK, set::FARM).contains(&farm));
    assert!(!houses(&g, DARK, set::TEMPLE).is_empty(), "the temple stands anywhere");
}

#[test]
fn the_temple_makes_what_is_ordered() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    g.players[0].mana = 140;
    let before: Vec<usize> = dark::ORDER_SLOTS.iter().map(|t| people(&g, DARK, *t).len()).collect();
    let order = |slot, count| (DARK, Command::DarkTempleOrder { player: DARK, slot, count });
    // two swordsmen, a bowman, a shaman (needs a fortress), a gardener
    g.step(&[order(0, 2), order(1, 1), order(2, 1), order(3, 1)]);
    run(&mut g, 90 * SECOND);
    let now: Vec<usize> = dark::ORDER_SLOTS.iter().map(|t| people(&g, DARK, *t).len()).collect();
    assert_eq!([0, 1, 2, 3].map(|s: usize| now[s] - before[s]), [2, 1, 0, 1]);
    let orders = g.dark_player_ref(DARK).unwrap().orders;
    assert_eq!(orders[..4], [0, 0, 1, 0]);
    assert_eq!(g.mil.players[0].soldiers_produced, 3);
}

#[test]
fn slaves_too_many_go_into_the_temple() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let door = g.free_cell_near(pos(&g, houses(&g, DARK, set::TEMPLE)[0]).offset(14, 14)).unwrap();
    for _ in 0..20 {
        let c = g.free_cell_near(door).unwrap();
        g.spawn_settler(DARK, dark::SLAVE, c).unwrap();
    }
    let total = g.players[0].mana_total;
    run(&mut g, 4 * 60 * SECOND);
    // three at the farm, six wait
    let left = people(&g, DARK, dark::SLAVE).len();
    assert!((6..=12).contains(&left), "{left} of 29");
    assert!(g.players[0].mana_total >= total + 17 * 3);
}

#[test]
fn enslaved_people_work_for_it() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    // carriers of the Romans on land that becomes the Dark Tribe's
    let temple = pos(&g, houses(&g, DARK, set::TEMPLE)[0]);
    let mut caught = 0;
    for _ in 0..30 {
        let c = g.free_cell_near(temple.offset(16, 12)).unwrap();
        let id = g.spawn_settler(ROMANS, 1, c).unwrap();
        g.enslave(id, DARK);
        caught += usize::from(g.entities.get(id).is_none_or(|e| e.owner == DARK));
    }
    assert_eq!(caught, 30, "enslaved people change sides");
    assert!(people(&g, DARK, dark::SLAVE).len() >= 30);
}

/// Trees are no obstacle to its houses: they go down, further around a farm.
#[test]
fn its_houses_swallow_trees() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let tree = |g: &Game, c: Pos| wusel_game::nature::is_tree(g.world.deco[g.world.idx(c)]);
    let temple = pos(&g, houses(&g, DARK, set::TEMPLE)[0]);
    let around = |c: Pos, r: usize| Spiral::get().up_to(r).iter().map(move |e| c.offset(e.dx.into(), e.dy.into()));
    // the place with the fewest things around it (rocks do not go down)
    let things = |g: &Game, c: Pos| around(c, 9).filter(|&q| g.world.inside(q) && g.world.deco[g.world.idx(q)] != 0).count();
    let at = around(temple, 35)
        .filter(|&c| g.world.inside(c) && g.check_build(DARK, set::FARM, c).is_some())
        .min_by_key(|&c| things(&g, c))
        .expect("no place");
    let mut planted = Vec::new();
    for e in Spiral::get().up_to(4).iter().step_by(3) {
        let c = at.offset(e.dx.into(), e.dy.into());
        g.plant_tree(c);
        if tree(&g, c) {
            planted.push(c);
        }
    }
    g.rebuild_tiling();
    assert!(planted.len() > 5 && planted.iter().all(|&c| tree(&g, c)));
    let near = || around(at, 9).map(|c| (c, g.world.idx(c))).filter(|&(_, i)| g.world.deco[i] != 0);
    let rest: Vec<_> = near().filter(|&(c, _)| !tree(&g, c)).map(|(c, i)| (c, g.world.deco[i], g.world.flags[i])).collect();
    assert!(g.check_build(DARK, set::FARM, at).is_some(), "at {at:?}, trees {planted:?}, others {rest:?}");
    g.step(&[(DARK, Command::Build { player: DARK, btype: set::FARM, at })]);
    assert_eq!(houses(&g, DARK, set::FARM).len(), 2);
    assert!(planted.iter().all(|&c| !tree(&g, c)));
}

/// Where there is no room for a temple a tower does its work, and without a
/// farm the tribe gets the mana for one.
#[test]
fn a_tower_stands_in_for_the_temple() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    let tower = build(&mut g, set::TOWER);
    run(&mut g, 120 * SECOND);
    let temple = houses(&g, DARK, set::TEMPLE)[0];
    assert_eq!((g.dark_seat(temple), g.dark_seat(tower)), (Some(set::TEMPLE), None));
    g.step(&[(DARK, Command::Demolish { id: temple })]);
    for id in houses(&g, DARK, set::FARM) {
        g.step(&[(DARK, Command::Demolish { id })]);
    }
    assert_eq!(g.dark_seat(tower), Some(set::TEMPLE));
    assert!(!g.loss_rule(DARK.into()));
    g.players[0].mana = 0;
    run(&mut g, 110 * SECOND);
    assert_eq!(mana(&g), set::house(set::FARM).unwrap().mana);
    let soldiers = people(&g, DARK, dark::SWORDSMAN).len();
    g.players[0].mana = 50;
    g.step(&[(DARK, Command::DarkTempleOrder { player: DARK, slot: 0, count: 1 })]);
    run(&mut g, 20 * SECOND);
    assert_eq!(people(&g, DARK, dark::SWORDSMAN).len(), soldiers + 1);
}

/// Every start has a farm and somebody who takes its mana in.
#[test]
fn it_can_start_anywhere() {
    let Some(d) = install::find() else { return };
    for name in ["Rush Me", "Arena", "Deadsimple"] {
        let map = wusel_game::randmap::open_map(&d.join(format!("Map/Multiplayer/{name}.map"))).unwrap();
        let mut setup = GameSetup::from_map(&map);
        setup.start_resources = 1;
        setup.tribes = vec![DARK_TRIBE; setup.slots.len()];
        let seats = setup.slots.len();
        for (n, s) in setup.slots.iter_mut().enumerate() {
            *s = Slot { team: n as u8 + 1, kind: 1 };
        }
        let g = Game::from_map_with(&map, rules(), setup).unwrap();
        for p in 1..=seats.min(g.players.len()) as u8 {
            assert_eq!(houses(&g, p, set::FARM).len(), 1, "{name}: farm of {p}");
            assert_eq!(g.dark_seats(p).len(), 1, "{name}: temple of {p}");
        }
    }
}

/// Who loses the last tower has lost, as with every tribe.
#[test]
fn it_can_be_defeated() {
    let Some(mut g) = free_game(&[3, 0], 1) else { return };
    run(&mut g, SECOND);
    for id in houses(&g, DARK, set::TEMPLE) {
        g.step(&[(DARK, Command::Demolish { id })]);
    }
    run(&mut g, 5 * SECOND);
    assert!(g.loss_rule(DARK.into()));
}

/// The one of the campaigns knows nothing of all this.
#[test]
fn a_dark_tribe_of_the_map_keeps_its_rules() {
    let Some(d) = install::find() else { return };
    let path = d.join("Map/Campaign/dark03.map");
    let Ok(map) = wusel_formats::map::MapFile::open(&path) else { return };
    let mut g = Game::from_map_path(&map, &path, rules()).unwrap();
    assert!((1..=g.players.len() as u8).any(|p| g.tribe_of(p) == DARK_TRIBE));
    assert!(!g.any_dark_playable());
    run(&mut g, 60 * SECOND);
    assert!(g.dark.works.is_empty() && g.dark.players.iter().all(|p| !p.playable && p.land == 0));
    assert!(g.building_info(DARK_TRIBE, set::TEMPLE).is_none() && g.building_info(DARK_TRIBE, set::CAMP).is_none());
}

/// Two machines compute the same match, one of them from a savegame.
#[test]
fn the_same_everywhere() {
    let Some(mut a) = free_game(&[3, 0, 3], 3) else { return };
    let mut b = free_game(&[3, 0, 3], 3).unwrap();
    for minute in 0..12 {
        for _ in 0..60 * SECOND {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!(a.state_hash(), b.state_hash(), "minute {minute}");
        if minute == 5 {
            let save = bincode::serialize(&a).unwrap();
            b = bincode::deserialize(&save).unwrap();
            b.rebuild_derived(rules());
        }
    }
    assert!(houses(&a, DARK, set::FARM).len() > 1, "the computer builds");
}

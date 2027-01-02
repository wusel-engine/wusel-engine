// SPDX-License-Identifier: GPL-3.0-or-later

//! What a house of Settlers IV could make at best, held against what comes out of one in a running match where nothing is
//! ever missing. Without the game's files nothing is looked at.

use std::sync::Arc;
use wusel_formats::install;
use wusel_game::entity::{Id, PileRole};
use wusel_game::game::{BEAT, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const ROMANS: u8 = 0;
const CARRIER: u16 = 1;

fn a_match(rules: Arc<Rules>) -> Game {
    let map = map_for_path(std::path::Path::new(&name_of(&Params { seed: 7, size: 256, players: 2, ..Params::default() }))).expect("a random map");
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 3;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = vec![ROMANS; setup.slots.len()];
    Game::from_map_with(&map, rules, setup).expect("a match")
}

/// A finished house near the start of player 1, with people and a tool for its worker.
fn with_house(g: &mut Game, btype: u16) -> Id {
    let start = g.players[0].start;
    let places: Vec<Pos> = Spiral::get().up_to(70).iter().map(|e| start.offset(e.dx.into(), e.dy.into())).collect();
    let at = places.into_iter().find(|&p| g.check_build(1, btype, p).is_some()).expect("a place");
    let id = g.place_finished_building(1, btype, at).expect("a house");
    let info = g.building_info(ROMANS, btype).expect("a house of this tribe");
    let door = at.offset(info.door.0, info.door.1);
    for _ in 0..4 {
        let c = g.free_cell_near(door).expect("room for a carrier");
        g.spawn_settler(1, CARRIER, c);
    }
    if info.tool > 0 {
        let around = Spiral::get().up_to(12).iter().map(|e| door.offset(e.dx.into(), e.dy.into()));
        let free = |c: &Pos| g.world.free(*c) && g.world.pile[g.world.idx(*c)] == 0 && g.world.deco[g.world.idx(*c)] == 0;
        let c = around.skip(20).find(free).expect("room for a tool");
        g.create_pile(c, info.tool as u8, 2, PileRole::Storage, 0);
    }
    id
}

/// One tick, after which all it needs is there and what it made is gone: so many pieces.
fn step(g: &mut Game, id: Id) -> u32 {
    g.step(&[]);
    let mut made = 0;
    for p in g.entities.building(id).expect("the house").piles.clone() {
        let Some(p) = g.entities.pile_mut(p) else { continue };
        match p.role {
            PileRole::Production => made += u32::from(std::mem::take(&mut p.amount)),
            PileRole::Deliver => p.amount = 8,
            _ => {}
        }
    }
    made
}

#[test]
fn the_best_is_what_comes_out_if_nothing_is_missing() {
    let Some(dir) = install::find() else { return };
    let rules = Arc::new(Rules::load(&dir, false).expect("the game's files"));
    let base = a_match(rules.clone());
    for name in ["SAWMILL", "BAKERY", "SMELTIRON"] {
        let btype = rules.names().g(&format!("BUILDING_{name}")) as u16;
        let best = wusel_chains::s4::at_best(&rules, ROMANS, btype).expect("it makes something");
        let mut g = base.clone();
        let id = with_house(&mut g, btype);
        assert!((0..BEAT.minutes(10)).any(|_| step(&mut g, id) > 0), "{name}: nobody works");
        let counted: u32 = (0..BEAT.minutes(10)).map(|_| step(&mut g, id)).sum();
        println!("{name}: {best} reckoned, {counted} counted in ten minutes");
        assert!(counted.abs_diff(best) <= 1, "{name}: {best} reckoned, {counted} counted");
    }
}

/// Houses that make nothing have no best, and a double output counts twice.
#[test]
fn the_best_follows_the_rules_in_force() {
    let Some(dir) = install::find() else { return };
    let mut rules = Rules::load(&dir, false).expect("the game's files");
    let of = |rules: &Rules, name: &str| wusel_chains::s4::at_best(rules, ROMANS, rules.names().g(&format!("BUILDING_{name}")) as u16);
    for name in ["RESIDENCESMALL", "STORAGEAREA", "HEALERHUT", "BIGTEMPLE"] {
        assert_eq!(of(&rules, name), None, "{name}");
    }
    let once = of(&rules, "SAWMILL").unwrap();
    let mill = rules.names().g("BUILDING_SAWMILL") as usize;
    rules.numbers.output[mill] = 2;
    assert!(of(&rules, "SAWMILL").unwrap().abs_diff(2 * once) <= 1);
}

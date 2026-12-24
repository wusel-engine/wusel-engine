// SPDX-License-Identifier: GPL-3.0-or-later

//! What priests and war machines are told, in a match with the files of Settlers IV; skipped
//! without them.

use super::*;
use std::sync::{Arc, OnceLock};
use wusel_game::entity::Kind;
use wusel_game::grid::Spiral;
use wusel_game::ids::{good, settler};
use wusel_game::military::bt;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};
use wusel_game::vehicle::vt;

const SWORDSMAN: u16 = 29;

/// Two players, the first with this tribe and its computer player at work.
fn game(tribe: u8) -> Option<Game> {
    static RULES: OnceLock<Option<Arc<Rules>>> = OnceLock::new();
    let rules = RULES.get_or_init(|| Rules::load(&wusel_formats::install::find()?, false).ok().map(Arc::new)).clone();
    let Some(rules) = rules else {
        eprintln!("skipped: no files of Settlers IV");
        return None;
    };
    let map = map_for_path(std::path::Path::new(&name_of(&Params { seed: 3, size: 256, players: 2, ..Params::default() }))).unwrap();
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = 3;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 1 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = vec![0; setup.slots.len()];
    setup.tribes[0] = tribe;
    let mut g = Game::from_map_with(&map, rules, setup).unwrap();
    g.step(&[(0, Command::SteerAi { player: 1, level: 2, steer: Steer::default() })]);
    Some(g)
}

fn spawn(g: &mut Game, stype: u16, n: usize) {
    for _ in 0..n {
        let at = g.free_cell_near(g.players[0].start).unwrap();
        let id = g.spawn_settler(1, stype, at).unwrap();
        g.make_unit(id);
    }
}

fn build(g: &mut Game, btype: u16) -> Id {
    let start = g.players[0].start;
    let near = Spiral::get().up_to(60).iter().map(|e| start.offset(e.dx.into(), e.dy.into()));
    let at = near.into_iter().find(|&p| g.world.inside(p) && g.check_build(1, btype, p).is_some()).expect("no place");
    g.place_finished_building(1, btype, at).unwrap()
}

fn aims(of: &[(Trait, i32)]) -> Aims {
    let mut a = Aims::default();
    for &(t, v) in of {
        a.character[t as usize] = v;
    }
    a
}

/// So many seconds; returns what was ordered on the way.
fn play(g: &mut Game, body: &mut Body, seconds: u32, mut tell: impl FnMut(&mut Body, &Game)) -> Vec<Command> {
    let mut all = Vec::new();
    for _ in 0..seconds {
        let now = g.tick / 14;
        body.look(g, now);
        tell(body, g);
        let orders: Vec<(u8, Command)> = body
            .take_orders()
            .into_iter()
            .filter_map(|o| match o {
                Order::S4(c) => Some((1, c)),
                _ => None,
            })
            .collect();
        all.extend(orders.iter().map(|o| o.1.clone()));
        g.step(&orders);
        for _ in 1..14 {
            g.step(&[]);
        }
    }
    all
}

/// Priests bring goods when there is mana, and none when it shall keep it.
#[test]
fn priests_bring_something() {
    for tribe in [0, 1, 2, 4, folk::EGYPTIANS, folk::ASIANS, folk::AMAZONS, folk::ROMANS_3] {
        let Some(mut g) = game(tribe) else { return };
        spawn(&mut g, settler::PRIEST, 2);
        g.players[0].mana = 200;
        let mut body = Body::new(1, 2, false, &[]);
        let mut thrifty = g.clone();
        let none = play(&mut thrifty, &mut Body::new(1, 2, false, &[]), 40, |b, g| b.bless(g, 10));
        assert!(none.is_empty(), "{tribe}: {none:?}");
        let told = play(&mut g, &mut body, 60, |b, g| b.bless(g, 60));
        let spells = told.iter().filter(|c| matches!(c, Command::CastSpell { .. })).count();
        assert!((1..=5).contains(&spells), "{tribe}: {told:?}");
        assert!(g.players[0].mana < thrifty.players[0].mana, "{tribe}: nobody did it");
    }
}

/// It orders a war machine only for soldiers who go along, one after the other; each waits at
/// the border.
#[test]
fn war_machines_are_ordered_and_sent() {
    let Some(mut g) = game(0) else { return };
    build(&mut g, building::VEHICLEHALL);
    let warlike = aims(&[(Trait::Attack, 100)]);
    let orders = |all: &[Command]| all.iter().filter(|c| matches!(c, Command::WorkshopOrder { .. })).count();
    let mut body = Body::new(1, 2, false, &[]);
    assert_eq!(orders(&play(&mut g, &mut body, 20, |b, g| b.machines(g, &warlike))), 0, "nobody to go with it");
    spawn(&mut g, SWORDSMAN, 30);
    let mut calm = g.clone();
    let peaceful = Aims { peace: true, ..aims(&[(Trait::Attack, 100)]) };
    assert_eq!(orders(&play(&mut calm, &mut Body::new(1, 2, false, &[]), 20, |b, g| b.machines(g, &peaceful))), 0);
    assert!(g.entities.iter().any(|e| e.owner == 1 && matches!(&e.kind, Kind::Pile(p) if p.good == good::IRONBAR && p.amount > 0)));
    assert_eq!(orders(&play(&mut g, &mut body, 20, |b, g| b.machines(g, &warlike))), 1);

    let tower = build(&mut g, bt::SMALL_TOWER);
    let far = g.entities.get(tower).unwrap().pos;
    let near = |g: &Game| g.entities.get(tower).map(|e| e.pos).unwrap_or(far);
    let start = g.players[0].start;
    let at = Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx.into(), e.dy.into()));
    let machine = at.into_iter().filter(|p| g.world.inside(*p) && p.dist(near(&g)) > 12).find_map(|p| g.add_vehicle(1, vt::WARMACHINE, p, -1)).unwrap();
    let told = play(&mut g, &mut body, 30, |b, g| b.machines(g, &warlike));
    assert!(told.iter().any(|c| matches!(c, Command::MoveVehicles { ids, .. } if ids.contains(&machine))), "{told:?}");
}

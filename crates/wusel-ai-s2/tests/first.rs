// SPDX-License-Identifier: GPL-3.0-or-later

//! The first mission of The Settlers I, played to its end by the computer player: with the goods of
//! the original it can be won, and the match notices it. Its world is made from a number, so no
//! files are needed.

use crate::common;
use common::{MINUTE, Table};
use wusel_match::ai::Computer;
use wusel_match::setup::{Device, MapData, Setup, Wish};
use wusel_match::{GameId, Rulebook};
use wusel_s2::data::{BuildingType, Good, Job, SOLDIERS};
use wusel_s2::first::Level;

/// The first mission, with a computer player of this level in the player's place.
fn mission(level: u8, seed: u64) -> Table {
    wusel_ai_s2::register();
    let world = wusel_formats_s1::map::World { number: wusel_formats_s1::mission::MISSIONS[0].map, size: wusel_formats_s1::map::Size::MISSION }.path();
    let map = MapData::open(GameId::S1, &world).unwrap();
    let mut setup = Setup::for_map(&map, "START", "Test", vec![GameId::S1]).unwrap();
    setup.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    setup.set_mission(&map, "s1:missions", "1", 0).unwrap();
    assert_eq!(setup.places.len(), 2);
    assert!(setup.places[1].computer.is_some(), "somebody to beat");
    setup.places[0].computer = Some(Computer::new("aijh", level));
    Table::new(setup.begin(&map, Some(&world), &Rulebook::default(), seed).unwrap())
}

fn say(t: &Table, minute: u32) {
    let g = t.m.s2().unwrap();
    for (n, p) in (1..).zip(&g.players) {
        let goods = |list: &[Good]| list.iter().map(|&x| g.goods_in_warehouses(n - 1, x)).collect::<Vec<_>>();
        let knights: u32 = SOLDIERS.iter().map(|&j| p.stock.people[j]).sum();
        eprintln!(
            "{minute:3} player {n}: land {:4} houses {:3} sites {:2} knights {knights:3} free {:3}; boards, stones, wood {:?}; meals {:?}; ore, coal, steel, gold {:?}",
            t.land(n),
            t.buildings(n),
            p.sites.len(),
            g.people_in_warehouses(n - 1, Job::Helper),
            goods(&[Good::Boards, Good::Stones, Good::Wood]),
            goods(&[Good::Fish, Good::Meat, Good::Bread]),
            goods(&[Good::IronOre, Good::Coal, Good::Iron, Good::Coins]),
        );
    }
}

/// Everything the castle of the mission holds, people included.
fn castle(t: &Table, player: u8) -> (Vec<(Good, u32)>, u32) {
    let g = t.m.s2().unwrap();
    let goods = Good::ALL.into_iter().map(|x| (x, g.goods_in_warehouses(player, x))).filter(|x| x.1 > 0).collect();
    (goods, Job::ALL.into_iter().map(|j| g.people_in_warehouses(player, j)).sum())
}

#[test]
fn the_first_mission_can_be_won() {
    let mut t = mission(3, 1);
    // the computer players choose at once where their castles stand
    let g = t.m.s2().unwrap();
    let level = |n: usize| g.players[n].first.map(|f| f.level);
    assert_eq!(level(0), Some(Level { supplies: 35, growth: 30 }));
    assert_eq!(level(1), Some(Level { supplies: 5, growth: 30 }));
    eprintln!("{:?}\n{:?}", castle(&t, 0), castle(&t, 1));
    let mut end = None;
    for minute in (10..=240).step_by(10) {
        t.play(10 * MINUTE);
        say(&t, minute);
        if t.m.s2().unwrap().decided {
            end = Some(minute);
            break;
        }
    }
    let g = t.m.s2().unwrap();
    let built = |n: u8| BuildingType::ALL.into_iter().map(|b| (b, g.count_buildings(n, b))).filter(|b| b.1 != (0, 0)).collect::<Vec<_>>();
    eprintln!("{end:?} minutes; {:?}\n{:?}\nrefused {:?}", built(0), built(1), t.refused);
    assert!(end.is_some() && g.winners.contains(0usize) && !g.winners.contains(1usize), "nobody has won: {end:?}");
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! A match for a best list is the same for everybody, and its chronicle has what the army was worth. Needs the files
//! of Settlers IV.

use std::sync::Arc;
use wusel_game::rules::Rules;
use wusel_match::season::{Contest, List, MAPS, TRIBES, forbids, might};
use wusel_match::setup::MapData;
use wusel_match::{GameId, Match, Order, Rulebook, cheats, figures, files};

/// The map of the season, and the rules.
fn ground() -> Option<(MapData, Rulebook)> {
    let folder = files::folder(GameId::S4)?;
    let map = MapData::open(GameId::S4, &Contest::new(List::Hghg, MAPS[0], 0, 1).file()).unwrap();
    Some((map, Arc::new(Rules::load(&folder, false).unwrap()).into()))
}

fn begin(c: &Contest, map: &MapData, book: &Rulebook) -> (Match, u8) {
    let s = c.setup(map, "Test", "Ann").unwrap();
    let mut m = s.begin(map, Some(&c.file()), book, c.number).unwrap();
    m.play_alone(true);
    (m, s.players_of(0)[0])
}

fn value(of: &[(String, i64)], key: &str) -> i64 {
    of.iter().find(|o| o.0 == key).map_or(0, |o| o.1)
}

#[test]
fn it_is_the_same_for_everybody() {
    let Some((map, book)) = ground() else { return };
    let mut places = std::collections::BTreeSet::new();
    for list in List::ALL {
        for tribe in TRIBES {
            let c = Contest::new(list, MAPS[0], tribe, 11);
            let s = c.setup(&map, "Test", "Ann").unwrap();
            let me = s.players_of(0)[0];
            places.insert(me);
            for (n, p) in (1..).zip(&s.places) {
                assert_eq!((p.closed, p.computer.is_some()), (n != me, false), "place {n}");
            }
            assert_eq!(s.place(me).unwrap().tribe.unwrap().number, tribe);
            for (key, v) in [("peaceful", 1), ("peace_axis", 1), ("peace_time", 0), ("cheats", 0)] {
                assert_eq!(value(&s.options, key), v, "{key}");
            }
        }
    }
    assert_eq!(places.len(), 1, "always the same place");
    let c = Contest::new(List::Hghg, MAPS[0], 0, 11);
    assert_eq!(begin(&c, &map, &book).0.state_hash(), begin(&c, &map, &book).0.state_hash());
    // whoever plays another season, map or tribe has to wait for another version
    for other in [Contest { season: "another".into(), ..c.clone() }, Contest { map: "AAAAAAA0".into(), ..c.clone() }, Contest { tribe: 3, ..c }] {
        assert!(other.setup(&map, "Test", "Ann").is_none(), "{other:?}");
    }
}

#[test]
fn the_army_is_measured_by_the_minute() {
    let Some((map, book)) = ground() else { return };
    let c = Contest::new(List::Hghg, MAPS[0], 1, 3);
    let (mut m, me) = begin(&c, &map, &book);
    assert_eq!(m.army_at(me, 2), None, "it is not so late yet");
    while m.seconds() < 121 {
        m.step(&[]);
    }
    let army = m.army_at(me, 2).unwrap();
    let [one, two, three] = army.soldiers;
    assert!(one + two + three > 0, "there are soldiers from the beginning");
    assert_eq!(army.might, might([one, two, three, 0], army.strength, army.mana));
    // (nothing happens to them in these few ticks)
    assert_eq!(army.might, figures::might(m.s4().unwrap(), me));
    assert_eq!(m.army_at(me, 3), None);
    assert_eq!(c.score(&m, me), None);
    // what was measured stays in a savegame
    let back = Match::from_bytes(&m.to_bytes(), &book).unwrap();
    assert_eq!(back.army_at(me, 2), Some(army));
}

#[test]
fn what_nobody_may_do() {
    use wusel_game::game::Command;
    let plain = Order::S4(Command::GiveUp { player: 2 });
    assert!(!forbids(2, 2, &plain));
    assert!(forbids(2, 1, &plain) && forbids(2, 0, &plain), "nobody else is there");
    assert!(forbids(2, 2, &Order::Cheat(cheats::Trick::Switch(true))));
    assert!(forbids(2, 2, &Order::Computer { player: 2, computer: None }));
}

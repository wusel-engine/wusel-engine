// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses, people, wares and land put in by hand.

use crate::common::{data, headquarters, minutes, stock};
use crate::ground::Pt;
use crate::sweep::plain;
use crate::{Seat, State};
use wusel_formats_wl::model::Item;

fn alone() -> Option<State> {
    let data = data()?;
    let mut map = plain(&data, 96, 64);
    map.starting_positions = vec![Some((28, 32))];
    let tribe = data.tribes.iter().position(|t| t.name == "barbarians").unwrap();
    let start = data.tribes[tribe].starting_conditions.iter().position(|c| c.script.contains("headquarters")).unwrap();
    Some(State::new(data, &map, &[Some(Seat { tribe: tribe as u16, start: start as u16, team: 0 })], 3).unwrap())
}

#[test]
fn everything_by_hand() {
    let Some(mut s) = alone() else { return };
    let house = |s: &State, name: &str| s.data.building(name).unwrap();
    let home = headquarters(&s, 1);
    let far = Pt::new(70, 32);
    assert_eq!(s.ground[far].owner, 0);

    // a tower in nobody's land brings its own, with a soldier inside
    let sentry = house(&s, "barbarians_sentry");
    assert!(s.put_house(1, sentry, far, false));
    let tower = s.ground[far].standing.unwrap().id;
    assert_eq!(s.stationed_soldiers(tower).len(), 1);
    assert_eq!(s.ground[Pt::new(73, 32)].owner, 1);
    assert!(!s.put_house(1, sentry, far, false), "there is one already");
    let soldier = s.tribe(1).soldier;
    let before = s.as_building(home).unwrap().warehouse().unwrap().stock(Item::Worker(soldier));
    assert!(s.put_people(1, soldier, far, 10));
    assert_eq!(s.stationed_soldiers(tower).len(), 2, "as many as there is room for");
    let after = s.as_building(home).unwrap().warehouse().unwrap().stock(Item::Worker(soldier));
    assert_eq!(after, before + 9);

    let logs = stock(&s, 1, "log");
    let log = s.data.ware("log").unwrap();
    assert!(s.put_goods(1, log, far, 30));
    assert_eq!(stock(&s, 1, "log"), logs + 30);

    // an enhanced one as a site, on land that was given before
    let there = Pt::new(70, 52);
    assert!(s.put_land(1, there, 5));
    assert_eq!(s.ground[there].owner, 1);
    let inn = house(&s, "barbarians_inn");
    assert!(s.put_house(1, inn, there, true));
    let site = s.ground[there].standing.unwrap().id;
    assert!(s.as_building(site).unwrap().site().is_some());
    minutes(&mut s, 1);

    assert!(s.take_away(far) && s.ground[far].standing.is_none());
    assert!(!s.take_away(far));
    minutes(&mut s, 1);
}

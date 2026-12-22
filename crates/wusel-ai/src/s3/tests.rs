// SPDX-License-Identifier: GPL-3.0-or-later

use super::raster::FAR;
use super::*;
use crate::chance::Chance;
use wusel_s3::command::Command;
use wusel_s3::geo::{at, rings};
use wusel_s3::land::Tile;
use wusel_s3::state::Options;

fn some_places(count: usize, size: usize) -> Vec<Pos> {
    let mut chance = Chance(3);
    (0..count).map(|_| at(chance.below(size) as i32, chance.below(size) as i32)).collect()
}

#[test]
fn the_nearest_place_is_found() {
    let list = some_places(60, 80);
    let places: Places = list.iter().copied().collect();
    let odd = |p: Pos| p.x % 2 == 1;
    for center in some_places(200, 100) {
        for radius in [5, 40, 1000] {
            let near = list.iter().filter(|p| odd(**p)).map(|p| p.distance(center)).filter(|&d| d < radius).min();
            assert_eq!(places.nearest(center, radius, odd).map(|p| p.distance(center)), near);
        }
    }
    let mut again = Places::default();
    places.iter().for_each(|p| again.push(p));
    again.push(at(0, 0));
    assert_eq!(again, places);
}

#[test]
fn rasters_agree_with_counting() {
    let list = some_places(20, 60);
    let area = Area::from_to((-5, 10), (70, 49), (60, 60));
    assert_eq!((area.x, area.width, area.y, area.height), (0, 60, 10, 40));
    let inside = |p: &&Pos| area.index(**p).is_some();
    let distances = Raster::distances(area, list.iter().copied());
    for p in area.places() {
        let nearest = list.iter().filter(inside).map(|q| q.distance(p)).min().unwrap();
        assert_eq!(distances.get(p), Some(nearest as u16), "{p:?}");
    }
    assert_eq!(Raster::distances(area, std::iter::empty()).get(at(3, 12)), Some(FAR));

    let is = |p: Pos| (p.x + p.y) % 3 == 0;
    let rows = Raster::counted_rows(area, is);
    for center in [at(20, 30), at(0, 10), at(58, 48), at(80, 80)] {
        let in_circle = |p: &Pos| (p.x - center.x).pow(2) + (p.y - center.y).pow(2) <= 49;
        let count = area.places().filter(in_circle).filter(|&p| is(p)).count();
        assert_eq!(rows.count_in_circle(center, 7), count as u32, "{center:?}");
    }
}

/// Mountains with coal, water in the west, a player in the middle.
fn state() -> State {
    let land = S3Ground::new(120, 120, 1, |p| match p.x {
        ..10 => Tile { landscape: Landscape::Water1, resource: Resource::Fish, amount: 5, height: 0 },
        ..60 => Tile { landscape: Landscape::Mountain, resource: Resource::Coal, amount: 9, height: 0 },
        _ => Tile::default(),
    });
    let players = vec![Player::new(People::Roman, 0), Player::new(People::Asian, 1), Player::new(People::Asian, 0)];
    State::new(land, players, Options { players_lose: false, ..Default::default() }, 7)
}

#[test]
fn only_the_cheat_sees_through_the_fog() {
    let mut state = state();
    let known = Known::default();
    assert!(View::new(&state, 7, true, &known).is_none());
    let coal = at(40, 60);
    let all = View::new(&state, 0, true, &known).unwrap();
    assert!(all.knows(coal) && all.sees(coal) && !all.is_unexamined(coal));
    assert_eq!((all.ore(coal), all.ore(at(5, 5))), (Some((Resource::Coal, 9)), Some((Resource::Fish, 5))));
    assert_eq!(all.enemies().collect::<Vec<_>>(), [1]);

    let fair = View::new(&state, 0, false, &known).unwrap();
    assert!(!fair.knows(coal) && !fair.sees(coal) && fair.is_unexamined(coal));
    assert_eq!((fair.ore(coal), fair.ore(at(5, 5))), (None, None));

    // a sign is remembered when it is gone
    state.with(|w| w.put_sign(coal));
    let mut known = Known::default();
    known.look(&state, 0);
    assert_eq!(known.ore(coal), None, "in the fog");
    state.players[0].sees_all = true;
    known.look(&state, 0);
    state.with(|w| w.remove_signs(coal));
    state.players[0].sees_all = false;
    let fair = View::new(&state, 0, false, &known).unwrap();
    assert_eq!(fair.ore(coal), Some((Resource::Coal, 9)));
    known.mined_out(rings(coal, 0, 2), Resource::Coal);
    assert_eq!(known.ore(coal), Some((Resource::Nothing, 0)));
    // asking has changed nothing that an order would need
    assert!(state.apply(0, &Command::Move { movables: Vec::new(), to: coal }).is_err());
}

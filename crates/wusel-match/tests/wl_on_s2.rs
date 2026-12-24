// SPDX-License-Identifier: GPL-3.0-or-later

//! Widelands' tribes on maps of Settlers II. The choice needs no files, the matches need those of
//! both games.

use std::path::PathBuf;
use wusel_match::ai::{self, About, Ai, Brain, Computer, Seat};
use wusel_match::setup::{Device, Map, MapData, Setup, Tribe, WlGame, Wish};
use wusel_match::starts::{Kind, Spots};
use wusel_match::{GameId, Match, Order, Rulebook, files};

const S2: fn(u8) -> Tribe = |number| Tribe { game: GameId::S2, number };
const WL: fn(u8) -> Tribe = |number| Tribe { game: GameId::Wl, number };

struct Dummy(About);
struct Idle;

impl Ai for Dummy {
    fn about(&self) -> &About {
        &self.0
    }
    fn begin(&self, _seat: Seat, _m: &Match, _memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Idle)
    }
}

impl Brain for Idle {
    fn think(&mut self, _m: &Match) -> Vec<Order> {
        Vec::new()
    }
}

fn register() {
    for (game, count) in [(GameId::S2, 4), (GameId::Wl, 5)] {
        let id = format!("idle-{game:?}");
        let tribes = (0..count).map(|number| Tribe { game, number }).collect();
        let levels = ["easy", "normal", "hard"].map(str::to_string).to_vec();
        let about = About { name: id.clone(), author: id.clone(), text: id.clone(), id, tribes, levels, cheats: vec![], choices: vec![], original: false };
        ai::register(Dummy(about));
    }
}

fn setup(game: GameId, have: Vec<GameId>) -> Setup {
    Setup::new(Map { game, name: "Test".into(), checksum: 0 }, vec![None; 4], "Host", have)
}

fn who(s: &Setup, place: u8) -> Option<(String, u8)> {
    s.place(place)?.computer.as_ref().map(|c| (c.ai.clone(), c.level))
}

#[test]
fn whose_tribes_play_is_one_choice() {
    register();
    let mut s = setup(GameId::S2, GameId::ALL.to_vec());
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    assert_eq!((s.rules(), s.all_rules(), s.wl), (GameId::S2, &[GameId::S2, GameId::Wl][..], None));
    assert!(s.apply(0, Wish::Tribe { local: 0, tribe: Some(S2(1)) }));
    assert!(s.set_computer(2, Some(Computer::new("idle-S2", 3))) && s.set_computer(3, Some(Computer::new("idle-S2", 1))));
    assert!(s.set_tribe(2, Some(S2(0))));
    assert!(!s.apply(0, Wish::Tribe { local: 0, tribe: Some(WL(0)) }), "nobody mixes the two");

    assert!(s.set_rules(GameId::Wl) && !s.set_rules(GameId::S4));
    assert_eq!((s.rules(), s.map.game, s.games()), (GameId::Wl, GameId::S2, vec![GameId::Wl]));
    assert_eq!(s.wl, Some(WlGame::default()));
    // Vikings are Barbarians now, Romans the Empire; whoever left it to chance still does
    assert_eq!([1, 2, 3].map(|n| s.place(n).unwrap().tribe), [Some(WL(0)), Some(WL(1)), None]);
    let idle = |level| Some(("idle-Wl".to_string(), level));
    assert_eq!([1, 2, 3].map(|n| who(&s, n)), [None, idle(3), idle(1)]);
    assert_eq!(s.tribes(1), (0..5).map(WL).collect::<Vec<_>>());
    assert!(!s.apply(0, Wish::Tribe { local: 0, tribe: Some(S2(0)) }) && s.apply(0, Wish::Tribe { local: 0, tribe: Some(WL(3)) }));
    let mut drawn = s.clone();
    drawn.draw_tribes(&[S2(0), WL(2), WL(4)], 3);
    assert!(drawn.place(3).unwrap().tribe.is_some_and(|t| t.game == GameId::Wl));

    // another map of the same game is played like that, too; one of another game is not
    let map = |game| Map { game, name: "Other".into(), checksum: 0 };
    s.set_map(map(GameId::S2), vec![None; 2]);
    assert_eq!((s.rules(), s.place(1).unwrap().tribe, who(&s, 2)), (GameId::Wl, Some(WL(3)), idle(3)));
    let mut other = s.clone();
    other.set_map(map(GameId::Wl), vec![None; 2]);
    assert_eq!((other.rules, other.rules(), other.place(1).unwrap().tribe), (None, GameId::Wl, Some(WL(3))));
    other.set_map(map(GameId::S2), vec![None; 2]);
    assert_eq!((other.rules(), other.wl), (GameId::S2, None));

    // and back: nobody in Settlers II is like the Frisians
    assert!(s.set_rules(GameId::S2));
    assert_eq!((s.rules, s.wl, s.place(1).unwrap().tribe, s.place(2).unwrap().tribe), (None, None, None, Some(S2(0))));
    assert_eq!(who(&s, 2), Some(("idle-S2".to_string(), 3)));
}

/// Maps of Return to the Roots are free, and so is Widelands.
#[test]
fn whoever_has_only_widelands_plays_with_it() {
    assert_eq!(setup(GameId::S2, vec![GameId::Wl]).rules(), GameId::Wl);
    assert_eq!(setup(GameId::S2, vec![GameId::S4, GameId::Wl]).rules(), GameId::Wl);
    for have in [vec![], vec![GameId::S2], vec![GameId::S2, GameId::Wl], vec![GameId::S4]] {
        assert_eq!(setup(GameId::S2, have).rules(), GameId::S2);
    }
}

/// A small map of each landscape, if the files of both games are there.
fn maps() -> Vec<PathBuf> {
    let (Some(folder), Some(_)) = (files::folder(GameId::S2), files::folder(GameId::Wl)) else {
        eprintln!("skipped: no files of both games");
        return Vec::new();
    };
    let names = ["DATA/MAPS4/KARTE10.WLD", "DATA/MAPS4/KARTE08.WLD", "DATA/MAPS4/KARTE02.WLD"];
    let maps: Vec<PathBuf> = names.iter().map(|n| wusel_formats_s2::resolve(&folder, n)).filter(|p| p.is_file()).collect();
    assert!(!maps.is_empty(), "none of the maps is in {folder:?}");
    maps
}

fn begin(path: &PathBuf, options: &[(&str, i32)]) -> (MapData, Setup, Match) {
    let map = MapData::open(GameId::S2, path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    assert!(s.set_rules(GameId::Wl));
    for local in 0..2 {
        s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        s.apply(0, Wish::Tribe { local, tribe: Some(WL(local + 1)) });
    }
    s.set_options(options.iter().map(|(k, v)| (k.to_string(), *v)).collect());
    assert_eq!(s.problems(), []);
    let m = s.begin(&map, Some(path), &Rulebook::default(), 7).unwrap();
    (map, s, m)
}

#[test]
fn a_match_goes_on_after_loading() {
    let book = Rulebook::default();
    for path in maps() {
        let (map, s, mut a) = begin(&path, &[]);
        assert_eq!((a.games(), a.wl().unwrap().tribe(1).name.as_str()), (vec![GameId::Wl], "empire"), "{path:?}");
        assert_eq!(usize::from(a.players()), s.places.len());
        // how the land looks in Settlers II is known
        let MapData::S2(file) = &map else { panic!() };
        let nodes = a.wl().unwrap().ground.size.count();
        let look = |m: &Match| (m.scenery().landscape(), m.scenery().triangles(nodes).map(<[_]>::to_vec));
        assert_eq!(look(&a).0, file.landscape().unwrap());
        assert_eq!(look(&a).1.unwrap()[0], <[u8; 2]>::from(file.terrains(0, 0)));
        for _ in 0..200 {
            a.step(&[]);
        }
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        assert_eq!(look(&b), look(&a));
        for _ in 0..200 {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!(a.state_hash(), b.state_hash());
        assert!(!a.defeated(1) && !a.defeated(2));
        // the same setup on another machine
        assert_eq!(begin(&path, &[]).2.state_hash(), begin(&path, &[]).2.state_hash());
    }
}

/// The option for more stone changes the ground of maps that have too little, and nothing else.
#[test]
fn more_stone_is_an_option() {
    for path in maps() {
        let ground = |on: i32| {
            let m = begin(&path, &[("mountain_stone", on)]).2;
            let s = m.wl().unwrap();
            let stones = s.data.resource("resource_stones");
            let nodes = s.ground.size.points().map(|p| &s.ground[p]).filter(|n| n.resource == stones && n.amount > 0);
            (nodes.map(|n| u32::from(n.amount)).sum::<u32>(), s.things().count())
        };
        let (without, with) = (ground(0), ground(1));
        println!("{path:?}: {} -> {}", without.0, with.0);
        assert!(without.0 == 0 && with.0 > 400 && without.1 == with.1);
    }
}

/// Places to choose are looked for with the rules that will count.
#[test]
fn places_to_begin() {
    let book = Rulebook::default();
    for path in maps() {
        let (map, mut s, _) = begin(&path, &[]);
        let own = Spots::of(&map, &book).unwrap();
        let spots = Spots::with_rules(&map, GameId::Wl, &book).unwrap();
        assert_eq!((own.game, spots.game, own.own.len()), (GameId::S2, GameId::Wl, spots.own.len()));
        let there = spots.own.iter().flatten().filter(|at| spots.room_within(**at, 3)).count();
        println!("{path:?}: room on {} nodes (Settlers II {}), {there} of {} places", spots.room.iter().filter(|r| **r).count(), own.room.iter().filter(|r| **r).count(), spots.own.len());
        assert!(there * 4 >= spots.own.iter().flatten().count() * 3, "{path:?}: {there}");
        let land = s.empty_land(&map, &book).unwrap();
        assert!(land.wl().is_some_and(|g| land.scenery().triangles(g.ground.size.count()).is_some()));
        s.starts.kind = Kind::Free;
        let m = s.begin(&map, Some(&path), &book, 3).unwrap();
        assert_eq!(m.games(), [GameId::Wl]);
        // and on the map twice side by side
        let mut s = begin(&path, &[]).1;
        assert!(s.set_repeat(2, 1, false));
        let large = map.repeated(&s.repeat).unwrap();
        let m = s.begin(&large, None, &book, 3).unwrap();
        assert_eq!(m.wl().unwrap().ground.size.count(), 2 * land.wl().unwrap().ground.size.count());
    }
}

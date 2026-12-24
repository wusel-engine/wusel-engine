// SPDX-License-Identifier: GPL-3.0-or-later

//! Beginning anywhere on real maps of every game. A game without files is skipped.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use wusel_match::ai::{self, Crew};
use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish, WlGame};
use wusel_match::starts::{Kind, Node, Spots};
use wusel_match::{GameId, Match, Rulebook, files};

const TICKS: u32 = 2000;

fn book() -> Rulebook {
    let s4 = files::folder(GameId::S4).map(|f| Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    Rulebook { s4, wl: None }
}

/// The maps in the folder, sorted.
fn maps(game: GameId) -> Vec<PathBuf> {
    let Some(folder) = files::folder(game) else {
        eprintln!("skipped: no {}", game.title());
        return Vec::new();
    };
    let (place, ending) = match game {
        GameId::S1 => return vec!["8667715887436237-3.s1world".into()],
        GameId::S2 => ("DATA/MAPS3", "wld"),
        GameId::S3 => ("Map/MULTI", "map"),
        GameId::S4 => ("Map/Multiplayer", "map"),
        GameId::Wl => ("maps", "wmf"),
    };
    let (mut maps, mut folders) = (Vec::new(), vec![folder.join(place)]);
    while let Some(f) = folders.pop() {
        for p in std::fs::read_dir(&f).unwrap().flatten().map(|e| e.path()) {
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending)) {
                maps.push(p);
            } else if p.is_dir() {
                folders.push(p);
            }
        }
    }
    maps.sort();
    maps
}

fn computers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        wusel_ai_s2::register();
        wusel_ai_s3::register();
        wusel_ai_wl::register();
    });
}

/// A computer player on every place.
fn setup(game: GameId, map: &MapData) -> Setup {
    let mut s = Setup::for_map(map, "Test", "Host", files::installed()).unwrap();
    s.starts.kind = Kind::Free;
    fill(&mut s, game);
    s
}

fn fill(s: &mut Setup, game: GameId) {
    computers();
    for (i, p) in s.places.iter_mut().enumerate() {
        p.tribe = Some(p.tribe.filter(|_| p.fixed).unwrap_or(Tribe { game, number: if game == GameId::S1 { 0 } else { i as u8 % 3 } }));
        p.computer = p.tribe.and_then(ai::stand_in);
        assert!(p.computer.is_some(), "nobody plays {:?}", p.tribe);
        p.closed = false;
    }
}

/// Everybody at a place that somebody could have pointed at.
fn anywhere(s: &mut Setup, spots: &Spots, mut random: u64) {
    let mut next = || {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (random >> 40) as u16
    };
    for n in s.players() {
        let at = (next() % spots.width, next() % spots.height);
        let at = s.nearest_start(spots, n, at).unwrap();
        assert_eq!(s.may_start(spots, n, at), Ok(()));
        s.places[usize::from(n) - 1].at = Some(at);
    }
}

/// Where the first building of the player stands.
fn first_house(m: &Match, player: u8) -> Option<Node> {
    if let Some(g) = m.s2() {
        return g.players[usize::from(player) - 1].hq.map(|p| (p.x, p.y));
    }
    if let Some(g) = m.wl() {
        let (id, _) = g.things().find(|(id, t)| t.owner == player && g.as_building(*id).is_some())?;
        return g.as_building(id).map(|b| (b.at.x, b.at.y));
    }
    if let Some(g) = m.s3() {
        let (x, y) = g.buildings.iter().find(|b| b.player == player - 1)?.pos.xy();
        return Some((x as u16, y as u16));
    }
    let b = m.s4()?.entities.iter().find(|e| e.alive && e.owner == player && matches!(e.kind, wusel_game::entity::Kind::Building(_)))?;
    Some((b.pos.x as u16, b.pos.y as u16))
}

/// The computer players think on one machine, and both run the same orders. The second loads
/// the match in between. Returns how many orders there were.
fn go_on(a: &mut Match, b: &mut Match, book: &Rulebook) -> usize {
    let (mut crew, mut count) = (Crew::default(), 0);
    for tick in 0..TICKS {
        let orders = crew.think(a);
        count += orders.len();
        a.step(&orders);
        b.step(&orders);
        if tick == TICKS / 2 {
            *b = Match::from_bytes(&b.to_bytes(), book).unwrap();
        }
    }
    count
}

fn play(map: &MapData, path: &Path, s: &Setup, spots: &Spots, book: &Rulebook, seed: u64) {
    let name = path.display();
    let mut a = s.begin(map, Some(path), book, seed).unwrap_or_else(|e| panic!("{name}: {e}"));
    let mut b = s.begin(map, Some(path), book, seed).unwrap();
    assert_eq!(a.state_hash(), b.state_hash());
    for n in s.players() {
        let at = s.place(n).unwrap().at.unwrap();
        let house = first_house(&a, n).unwrap_or_else(|| panic!("{name}: player {n} has nothing at {at:?}"));
        let close = if matches!(map.game(), GameId::S3 | GameId::S4) { 6 } else { 0 };
        assert!(spots.distance(at, house) <= close, "{name}: player {n} chose {at:?} and is at {house:?}");
    }
    let orders = go_on(&mut a, &mut b, book);
    println!("  {orders} orders of computer players");
    assert_eq!(a.state_hash(), b.state_hash(), "{name}");
    let all = s.players().into_iter().filter(|n| !a.defeated(*n)).count();
    assert_eq!(all, s.players().len(), "{name}: somebody has lost");
}

fn five_starts(game: GameId) {
    let book = book();
    let maps = maps(game);
    // five maps from the whole list
    let step = (maps.len() / 5).max(1);
    for round in 0..if maps.is_empty() { 0 } else { 5 } {
        let path = &maps[round * step % maps.len()];
        let map = MapData::open(game, path).unwrap();
        let mut s = setup(game, &map);
        let spots = Spots::of(&map, &book).unwrap();
        anywhere(&mut s, &spots, 77 + round as u64);
        println!("{}: {:?}", path.display(), s.places.iter().map(|p| p.at).collect::<Vec<_>>());
        play(&map, path, &s, &spots, &book, round as u64);
    }
}

#[test]
fn settlers_1_anywhere() {
    five_starts(GameId::S1);
}

#[test]
fn settlers_2_anywhere() {
    five_starts(GameId::S2);
}

#[test]
fn settlers_3_anywhere() {
    five_starts(GameId::S3);
}

#[test]
fn settlers_4_anywhere() {
    five_starts(GameId::S4);
}

#[test]
fn widelands_anywhere() {
    five_starts(GameId::Wl);
}

/// The Dark Tribe begins with its temple, dark land, a farm and slaves near where it chose to.
#[test]
fn the_dark_tribe_anywhere() {
    use wusel_game::dark::{SLAVE, set};
    let (book, mut played) = (book(), 0);
    for path in maps(GameId::S4).iter().step_by(9) {
        let map = MapData::open(GameId::S4, path).unwrap();
        let mut s = setup(GameId::S4, &map);
        s.set_options(vec![("dark_tribe".to_string(), 1)]);
        fill(&mut s, GameId::S4);
        let Some(n) = s.players().into_iter().find(|&n| !s.place(n).unwrap().fixed) else { continue };
        let place = &mut s.places[usize::from(n) - 1];
        place.tribe = Some(Tribe { game: GameId::S4, number: 3 });
        place.computer = place.tribe.and_then(ai::stand_in);
        let spots = Spots::of(&map, &book).unwrap();
        anywhere(&mut s, &spots, 5 + played);
        let (name, at) = (path.display(), s.place(n).unwrap().at.unwrap());
        let mut m = s.begin(&map, Some(path), &book, 3).unwrap_or_else(|e| panic!("{name}: {e}"));
        let look = |m: &Match| {
            let g = m.s4().unwrap();
            let farms = g.dark_houses(n).iter().filter(|h| h.1 == set::FARM).count();
            (g.dark_seats(n).len(), g.dark.players[usize::from(n) - 1].land, farms, g.count_settlers(n, SLAVE))
        };
        let house = first_house(&m, n).unwrap_or_else(|| panic!("{name}: nothing at {at:?}"));
        let begun = look(&m);
        println!("{name}: player {n} chose {at:?}, is at {house:?}: {begun:?}");
        // (the temple wants more room than the towers of the others)
        assert!(spots.distance(at, house) <= 40, "{name}: chose {at:?}, is at {house:?}");
        assert!(begun.0 == 1 && begun.1 > 100 && begun.2 == 1 && begun.3 > 0, "{name}: {begun:?}");
        for _ in 0..TICKS {
            m.step(&[]);
        }
        let after = look(&m);
        // (the computer player may have built more farms by now)
        assert!(!m.defeated(n) && after.1 > 0 && after.2 >= 1, "{name}: {begun:?}, later {after:?}");
        played += 1;
    }
    assert!(played > 2 || files::folder(GameId::S4).is_none());
}

/// Settlers II and IV on one map.
#[test]
fn both_anywhere() {
    let book = book();
    if files::folder(GameId::S2).is_none() {
        return;
    }
    let (all, mut played) = (maps(GameId::S4), 0);
    for (round, path) in all.iter().step_by(4).enumerate() {
        if played == 3 {
            break;
        }
        let map = MapData::open(GameId::S4, path).unwrap();
        let mut s = setup(GameId::S4, &map);
        for p in s.places.iter_mut().step_by(2).filter(|p| !p.fixed) {
            let tribe = Tribe { game: GameId::S2, number: 1 };
            (p.tribe, p.computer) = (Some(tribe), ai::stand_in(tribe));
        }
        if s.games().len() < 2 {
            continue;
        }
        played += 1;
        let spots = Spots::of(&map, &book).unwrap();
        anywhere(&mut s, &spots, round as u64);
        let mut a = s.begin(&map, Some(path), &book, 3).unwrap();
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        println!("{}: {:?}, {} orders", path.display(), s.places.iter().map(|p| p.at).collect::<Vec<_>>(), go_on(&mut a, &mut b, &book));
        assert_eq!(a.state_hash(), b.state_hash());
        for n in s.players() {
            assert!(!a.defeated(n), "{}: {n} at {:?}", path.display(), s.place(n).unwrap().at);
        }
    }
    assert!(played > 0 || all.is_empty(), "no map for both");
}

/// Two more than the map has places for.
#[test]
fn more_players() {
    let book = book();
    for game in GameId::ALL {
        let Some(path) = maps(game).into_iter().next() else { continue };
        let map = MapData::open(game, &path).unwrap();
        let mut s = setup(game, &map);
        let many = s.places.len() + 2;
        s.set_places(many);
        fill(&mut s, game);
        let spots = Spots::of(&map, &book).unwrap();
        s.settle(&spots, 4).unwrap();
        let mut a = s.begin(&map, Some(&path), &book, 4).unwrap_or_else(|e| panic!("{game:?}: {e}"));
        assert_eq!(usize::from(a.players()), many, "{game:?}");
        let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        for n in 1..=many as u8 {
            assert!(first_house(&a, n).is_some(), "{game:?}: player {n} has nothing at {:?}", s.place(n).unwrap().at);
        }
        let orders = go_on(&mut a, &mut b, &book);
        println!("{game:?}: {many} players, {orders} orders");
        assert_eq!(a.state_hash(), b.state_hash(), "{game:?}");
        assert!((1..=many as u8).all(|n| !a.defeated(n)), "{game:?}");
    }
}

/// Whatever people of Widelands begin with, it stands where they wanted.
#[test]
fn widelands_starts_anywhere() {
    let book = book();
    let Some(path) = maps(GameId::Wl).into_iter().next() else { return };
    let map = MapData::open(GameId::Wl, &path).unwrap();
    let mut s = setup(GameId::Wl, &map);
    let spots = Spots::of(&map, &book).unwrap();
    s.settle(&spots, 11).unwrap();
    for start in s.wl.unwrap_or_default().starts() {
        s.wl = Some(WlGame { start, ..s.wl.unwrap_or_default() });
        let m = s.begin(&map, Some(&path), &book, 2).unwrap();
        for n in s.players() {
            let house = first_house(&m, n).unwrap_or_else(|| panic!("start {start}: player {n} has nothing"));
            assert!(spots.distance(house, s.place(n).unwrap().at.unwrap()) <= 12, "start {start}: player {n} at {house:?}");
        }
    }
}

/// Nobody has chosen, or some have no tower of the map any more: `begin` finds
/// places, and with `Kind::Map` everything is as before.
#[test]
fn begin_finds_places() {
    let book = book();
    for game in GameId::ALL {
        let Some(path) = maps(game).into_iter().next() else { continue };
        let map = MapData::open(game, &path).unwrap();
        let mut s = setup(game, &map);
        let chosen = s.begin(&map, Some(&path), &book, 9).unwrap();
        s.starts.kind = Kind::Map;
        let usual = s.begin(&map, Some(&path), &book, 9).unwrap();
        s.places[0].at = Some((1, 1));
        let same = s.begin(&map, Some(&path), &book, 9).unwrap();
        assert_eq!(usual.state_hash(), same.state_hash(), "{game:?}: no place without the rule");
        assert!(chosen.state_hash() != usual.state_hash() || game == GameId::S1, "{game:?}");
    }
}

/// People look at the empty land; nothing of anybody is on it.
#[test]
fn the_empty_land() {
    let book = book();
    for game in GameId::ALL {
        let Some(path) = maps(game).into_iter().next() else { continue };
        let map = MapData::open(game, &path).unwrap();
        let mut s = setup(game, &map);
        s.apply(0, Wish::Join { local: 0, name: "Host".into(), device: Device::Mouse });
        let land = s.empty_land(&map, &book).unwrap();
        for n in 1..=s.places.len() as u8 {
            assert_eq!(first_house(&land, n), None, "{game:?}");
        }
        let sent = Match::from_bytes(&land.to_bytes(), &book).unwrap();
        assert_eq!(land.state_hash(), sent.state_hash(), "{game:?}: guests see the same");
        println!("{game:?}: {} bytes", land.to_bytes().len());
    }
}

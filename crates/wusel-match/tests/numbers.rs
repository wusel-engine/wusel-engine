//! Matches with changed numbers of buildings and units: they stay with the
//! match, whatever happens to it.

use std::sync::Arc;
use wusel_formats::map::MapFile;
use wusel_game::game::{Command, Game};
use wusel_game::randmap;
use wusel_game::rules::Rules;
use wusel_match::setup::{Device, Map, MapData, Setup, Wish};
use wusel_match::stats::stats;
use wusel_match::{Changes, GameId, Match, Order, Rulebook, files};
use wusel_s2::ground::{Land, S2Ground, Surface};
use wusel_s2::{data as s2, settings as s2_settings};
use wusel_s3::kinds as s3;

fn book() -> Option<Rulebook> {
    let Some(folder) = files::folder(GameId::S4) else {
        eprintln!("skipped: no files of Settlers IV");
        return None;
    };
    Some(Arc::new(Rules::load(&folder, true).unwrap()).into())
}

fn changes() -> Changes {
    let list = [("woodcutter.cost.boards", 7), ("0/woodcutter.cost.boards", 1), ("carrier.step.path", 9 * 71), ("a.number.of.tomorrow", 5)];
    Changes(list.into_iter().map(|(n, v)| (n.to_owned(), v)).collect())
}

/// A free game for two on a small random map.
fn setup() -> (MapData, Setup) {
    let p = randmap::Params { seed: 3, size: 256, land: 60, players: 2, ..Default::default() };
    let map = MapFile::parse(randmap::generate(&p)).unwrap();
    let mut s = Setup::for_s4(&map, "Test", "Host", vec![GameId::S4]).unwrap();
    s.map = Map { game: GameId::S4, name: "Test".into(), checksum: 0 };
    for local in 0..2 {
        s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
    }
    (MapData::S4(Box::new(map)), s)
}

/// Something to do with the changed numbers: everybody walks about, and player
/// 1 builds woodcutters.
fn orders(m: &Match) -> Vec<(u8, Order)> {
    let g = m.s4().unwrap();
    match m.tick() {
        5 => vec![(1, Command::Wander { player: 1, on: true }.into()), (2, Command::Wander { player: 2, on: true }.into())],
        t if t % 200 == 10 => {
            let start = g.players[0].start;
            let free = |c: &wusel_game::grid::Pos| g.world.inside(*c) && g.check_build(1, 1, *c).is_some();
            let at = wusel_game::grid::Spiral::get().up_to(30).iter().map(|e| start.offset(e.dx as i32, e.dy as i32)).find(free);
            at.map(|at| (1, Command::Build { player: 1, btype: 1, at }.into())).into_iter().collect()
        }
        _ => Vec::new(),
    }
}

fn run(m: &mut Match, ticks: u32) -> Vec<Vec<(u8, Order)>> {
    let one = |_| {
        let o = orders(m);
        m.step(&o);
        o
    };
    (0..ticks).map(one).collect()
}

fn boards(m: &Match, tribe: u8) -> i32 {
    m.s4().unwrap().building_info(tribe, 1).unwrap().boards
}

#[test]
fn a_match_keeps_its_changes() {
    let Some(book) = book() else { return };
    let (map, mut s) = setup();
    let plain = s.begin(&map, None, &book, 1).unwrap();
    assert!(plain.changes(GameId::S4).is_empty());
    s.set_changes(GameId::S4, changes());
    s.set_changes(GameId::S2, Changes::default());
    assert_eq!(s.changes.len(), 1, "no changes are none");
    // everybody in the lobby gets the setup as bytes
    let s: Setup = bincode::deserialize(&bincode::serialize(&s).unwrap()).unwrap();
    let mut a = s.begin(&map, None, &book, 1).unwrap();
    assert_eq!((boards(&a, 0), boards(&a, 1), boards(&plain, 1)), (1, 7, 3));
    assert_eq!(a.changes(GameId::S4), &changes(), "also those this version does not know");
    run(&mut a, 400);

    // for another machine, whose book has the original numbers, those of another
    // match, or none at all
    let rules = book.s4.clone().unwrap();
    let elsewhere = Changes([("woodcutter.cost.boards".to_owned(), 3)].into());
    let others: Rulebook = Arc::new(rules.with_changes(&elsewhere)).into();
    let bytes = a.to_bytes();
    let mut copies = vec![Match::from_bytes(&bytes, &book).unwrap(), Match::from_bytes(&bytes, &others).unwrap()];
    assert!(Match::from_bytes(&bytes, &Rulebook::default()).is_err());
    // as a savegame of Settlers IV does it: the state, then the rest
    let mut g: Game = bincode::deserialize(&bincode::serialize(a.s4().unwrap()).unwrap()).unwrap();
    g.rebuild_derived(rules.clone());
    let mut loaded = Match::from(g);
    loaded.set_extras(&a.extras()).unwrap();
    copies.push(loaded);

    run(&mut a, 600);
    for (i, mut b) in copies.into_iter().enumerate() {
        assert_eq!(b.changes(GameId::S4), &changes(), "{i}");
        run(&mut b, 600);
        assert_eq!((b.tick(), b.state_hash()), (a.tick(), a.state_hash()), "{i}");
        assert_eq!(b.s4().unwrap().rules().hash, a.s4().unwrap().rules().hash, "{i}");
        assert_eq!(b.to_bytes(), a.to_bytes(), "{i}");
    }
    // and the changes matter
    let mut plain = plain;
    run(&mut plain, 1000);
    assert_ne!(plain.state_hash(), a.state_hash());

    // a match without changes read with the book of one with changes
    let mut b = Match::from_bytes(&plain.to_bytes(), &others).unwrap();
    assert_eq!((boards(&b, 1), b.s4().unwrap().rules().hash), (3, rules.hash));
    assert!(b.changes(GameId::S4).is_empty());
    run(&mut plain, 200);
    run(&mut b, 200);
    assert_eq!(b.state_hash(), plain.state_hash());
}

/// What a replay does: the first state and the orders of every tick, a state
/// in between to jump to, and playing on from there.
#[test]
fn a_replay_with_changes() {
    let Some(book) = book() else { return };
    let (map, mut s) = setup();
    s.set_changes(GameId::S4, changes());
    let mut a = s.begin(&map, None, &book, 1).unwrap();
    let first = a.to_bytes();
    let mut ticks = run(&mut a, 300);
    let middle = a.to_bytes();
    ticks.extend(run(&mut a, 500));

    let mut b = Match::from_bytes(&first, &book).unwrap();
    for t in &ticks[..300] {
        b.step(t);
    }
    assert_eq!(b.to_bytes(), middle);
    let mut c = Match::from_bytes(&middle, &book).unwrap();
    for t in &ticks[300..] {
        b.step(t);
        c.step(t);
    }
    assert_eq!((b.state_hash(), c.state_hash()), (a.state_hash(), a.state_hash()));
    // played on, it is still the same match
    let mut on = Match::from_bytes(&c.to_bytes(), &book).unwrap();
    run(&mut on, 300);
    run(&mut a, 300);
    assert_eq!(on.state_hash(), a.state_hash());
    assert_eq!((boards(&on, 1), on.changes(GameId::S4)), (7, &changes()));
}

/// The balance a match began with goes along by its number: in the lobby, in a save, in a replay.
/// Whatever version is the newest by then, it is played on with the same one.
#[test]
fn a_match_keeps_its_balance() {
    let Some(book) = book() else { return };
    let (map, s) = setup();
    let begin = |number: i32| {
        let mut s = s.clone();
        s.set_changes(GameId::S4, Changes([(wusel_balance::KEY.to_owned(), number)].into()));
        let s: Setup = bincode::deserialize(&bincode::serialize(&s).unwrap()).unwrap();
        s.begin(&map, None, &book, 1)
    };
    let all = wusel_balance::all("s4");
    let of = |f: wusel_balance::Family| all.iter().filter(move |b| b.family == f).map(|b| b.number);
    let (oldest, newest) = (of(wusel_balance::Family::Ubo).next().unwrap(), of(wusel_balance::Family::Ubo).last().unwrap());
    let mut hashes = Vec::new();
    for number in [oldest, newest] {
        let mut a = begin(number).unwrap();
        let first = a.to_bytes();
        let mut ticks = run(&mut a, 300);
        let mut saved = Match::from_bytes(&a.to_bytes(), &book).unwrap();
        ticks.extend(run(&mut a, 300));
        run(&mut saved, 300);
        let mut again = Match::from_bytes(&first, &book).unwrap();
        ticks.iter().for_each(|t| again.step(t));
        for m in [&a, &saved, &again] {
            assert_eq!(m.changes(GameId::S4).0.get(wusel_balance::KEY), Some(&number));
            assert_eq!(m.s4().unwrap().rules().numbers.balance, number);
            assert_eq!((m.tick(), m.state_hash()), (a.tick(), a.state_hash()));
        }
        hashes.push(a.state_hash());
    }
    assert_ne!(hashes[0], hashes[1], "two versions are two different matches");
    // one that comes with a later version of the engine is not played with other rules in silence
    assert!(begin(9999).err().is_some_and(|e| e.contains("9999")), "nobody says that it is unknown");
}

/// A campaign mission is played with the original numbers.
#[test]
fn campaigns_stay_as_they_are() {
    let Some(book) = book() else { return };
    let path = files::folder(GameId::S4).unwrap().join("Map/Campaign/roman01.map");
    let map = MapData::open(GameId::S4, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", vec![GameId::S4]).unwrap();
    let MapData::S4(file) = &map else { unreachable!() };
    s.set_campaign(file);
    s.set_changes(GameId::S4, changes());
    s.apply(0, Wish::Join { local: 0, name: "P".into(), device: Device::Mouse });
    assert_eq!(s.changes_for(GameId::S4), None);
    let m = s.begin(&map, Some(&path), &book, 1).unwrap();
    assert!(m.changes(GameId::S4).is_empty());
    assert_eq!(m.s4().unwrap().rules().hash, book.s4.unwrap().hash);
}

/// The first map of a game that can be read; Settlers II has them in one
/// folder, Settlers III in several.
fn some_map(game: GameId, place: &str, ending: &str) -> Option<(std::path::PathBuf, MapData)> {
    let Some(folder) = files::folder(game) else {
        eprintln!("skipped: no files of {}", game.title());
        return None;
    };
    let files = std::fs::read_dir(folder.join(place)).ok()?.flatten().map(|e| e.path());
    let mut maps: Vec<_> = files.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ending))).collect();
    maps.sort();
    maps.into_iter().find_map(|p| MapData::open(game, &p).ok().map(|m| (p, m)))
}

/// Settlers II and III have their numbers in the state: from the setup of the
/// lobby to every other machine, savegame and replay.
fn goes_along(game: GameId, map: &MapData, changes: &Changes, arrived: impl Fn(&Match) -> bool) {
    let book = Rulebook::default();
    let mut s = Setup::for_map(map, "Test", "Host", vec![game]).unwrap();
    for local in 0..2 {
        s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
    }
    let plain = s.begin(map, None, &book, 1).unwrap();
    assert!(plain.changes(game).is_empty() && !arrived(&plain));
    s.set_changes(game, changes.clone());
    // those of another game do not matter
    s.set_changes(GameId::S4, self::changes());
    let s: Setup = bincode::deserialize(&bincode::serialize(&s).unwrap()).unwrap();
    let mut a = s.begin(map, None, &book, 1).unwrap();
    assert!(arrived(&a), "{game:?}");
    assert_eq!((a.changes(game), a.changes(GameId::S4)), (changes, &Changes::default()));
    let run = |m: &mut Match| (0..400).for_each(|_| m.step(&[]));
    run(&mut a);
    let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
    assert!(arrived(&b) && b.changes(game) == changes);
    run(&mut a);
    run(&mut b);
    assert_eq!((b.tick(), b.state_hash()), (a.tick(), a.state_hash()));
    assert_eq!(b.to_bytes(), a.to_bytes());
    // the state counts, not what came with it
    b.set_extras(&plain.extras()).unwrap();
    assert_eq!(b.changes(game), changes);
}

fn some(game: GameId, list: &[(&str, i32)]) -> Changes {
    let known = stats(game, &Rulebook::default());
    let is_known = |n: &str| known.iter().any(|s| s.name == n.rsplit('/').next().unwrap());
    assert!(list.iter().all(|(n, _)| is_known(n)), "{list:?}");
    let list = list.iter().map(|&(n, v)| (n.to_owned(), v));
    Changes(list.chain([("a.number.of.tomorrow".to_owned(), 5)]).collect())
}

#[test]
fn settlers_ii_keeps_them() {
    let changes = some(GameId::S2, &[("woodcutter.cost.boards", 7), ("private.health", 9)]);
    let arrived = |m: &Match| {
        let n = m.s2().unwrap().numbers();
        n.house(s2::BuildingType::Woodcutter).boards == 7 && n.rank(0).health == 9
    };
    if let Some((_, map)) = some_map(GameId::S2, "DATA/MAPS3", "wld") {
        goes_along(GameId::S2, &map, &changes, arrived);
    }
    // a match of a state that was made without a setup
    let players = [s2_settings::PlayerSetup::human(s2::Nation::Romans)];
    let land = Land::S2(S2Ground::flat(wusel_s2::geometry::Size::new(32, 32), Surface::MEADOW));
    let mut state = wusel_s2::State::new(land, &players, Default::default()).unwrap();
    state.set_numbers(&changes);
    state.start(&[Some(wusel_s2::geometry::Pt::new(16, 16))]).unwrap();
    let m = Match::from(state);
    assert!(arrived(&m) && m.changes(GameId::S2) == &changes);
    let again = Match::from_bytes(&m.to_bytes(), &Rulebook::default()).unwrap();
    assert!(arrived(&again) && again.changes(GameId::S2) == &changes);
}

#[test]
fn settlers_iii_keeps_them() {
    let changes = some(GameId::S3, &[("lumberjack.cost.boards", 7), ("1/lumberjack.cost.boards", 2), ("swordsmanl1.health", 900)]);
    let arrived = |m: &Match| {
        let n = m.s3().unwrap().numbers();
        let boards = |people| n.cost(people, s3::BuildingKind::Lumberjack, s3::Good::Plank);
        (boards(s3::People::Roman), boards(s3::People::Egyptian)) == (7, 2)
            && n.health(s3::People::Roman, s3::MovableKind::Swordsman1) == 900 * s3::HEALTH_UNIT
    };
    if let Some((_, map)) = some_map(GameId::S3, "Map/MULTI", "map") {
        goes_along(GameId::S3, &map, &changes, arrived);
    }
}

/// The missions of Settlers II are played as they are, too.
#[test]
fn missions_of_settlers_ii_stay_as_they_are() {
    let Some((_, map)) = some_map(GameId::S2, "DATA/MAPS", "wld") else { return };
    let mut s = Setup::for_map(&map, "Test", "Host", vec![GameId::S2]).unwrap();
    s.campaign = true;
    s.set_changes(GameId::S2, some(GameId::S2, &[("woodcutter.cost.boards", 7)]));
    assert_eq!(s.changes_for(GameId::S2), None);
}

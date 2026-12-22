//! Matches with changed numbers of buildings and units: they stay with the
//! match, whatever happens to it.

use std::sync::Arc;
use wusel_formats::map::MapFile;
use wusel_game::game::{Command, Game};
use wusel_game::randmap;
use wusel_game::rules::Rules;
use wusel_match::setup::{Device, Map, MapData, Setup, Wish};
use wusel_match::{Changes, GameId, Match, Order, Rulebook, files};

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

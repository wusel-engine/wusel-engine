// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of the generator and of the editor, written as files, in real matches: against the
//! computer, over the network, saved and loaded in between, and several times side by side.
//! Settlers I needs no files for that; another game without files is skipped.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use wusel_map::doc::{Document, Game, Layer};
use wusel_map::edit::Editor;
use wusel_map::formats;
use wusel_mapgen::Recipe;
use wusel_match::ai::{self, Crew};
use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Rulebook, files};
use wusel_net::lockstep::{GuestSession, Host};
use wusel_net::transport::loopback::{Endpoint, Hub};

fn computers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        wusel_ai_s2::register();
        wusel_ai_s3::register();
        wusel_ai_wl::register();
    });
}

fn id(game: Game) -> GameId {
    match game {
        Game::S1 => GameId::S1,
        Game::S2 => GameId::S2,
        Game::S3 => GameId::S3,
        Game::S4 => GameId::S4,
        Game::Widelands => GameId::Wl,
    }
}

/// `None` if the game is not installed.
fn book(game: Game) -> Option<Rulebook> {
    computers();
    let folder = files::folder(id(game));
    if game != Game::S1 && folder.is_none() {
        eprintln!("skipped: no {}", id(game).title());
        return None;
    }
    let s4 = (game == Game::S4).then(|| Arc::new(wusel_game::rules::Rules::load(folder.as_ref().unwrap(), true).unwrap()));
    Some(Rulebook { s4, wl: None })
}

fn made(game: Game, name: &str, settings: &[(&str, &str)]) -> Document {
    let mut r = Recipe::new(game, name);
    for (key, value) in settings {
        r.set_text(key, value).unwrap_or_else(|e| panic!("{game:?}: {key} = {value}: {e}"));
    }
    wusel_mapgen::generate(&r).unwrap_or_else(|e| panic!("{game:?}: {e}")).doc
}

/// The file somebody would give to others.
fn file(doc: &Document, name: &str) -> PathBuf {
    let format = formats::Format::for_game(doc.ground()).unwrap_or(formats::Format::Own);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("written-maps");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{name}-{}.{}", doc.ground().prefix(), format.extension()));
    std::fs::write(&path, formats::write(doc, format).unwrap()).unwrap();
    path
}

/// Everybody is a computer player. How many there are.
fn fill(s: &mut Setup) -> usize {
    let game = s.map.game;
    for p in s.places.iter_mut().filter(|p| !p.closed) {
        let tribe = p.tribe.filter(|_| p.fixed).unwrap_or(Tribe { game, number: game.tribes()[0] });
        (p.tribe, p.computer) = (Some(tribe), ai::stand_in(tribe));
        assert!(p.computer.is_some(), "nobody plays {tribe:?}");
    }
    s.places.iter().filter(|p| !p.closed).count()
}

fn begin(path: &Path, game: Game, book: &Rulebook) -> (Match, usize) {
    let map = MapData::open(id(game), path).unwrap();
    let mut s = Setup::for_map(&map, "Written", "Host", files::installed()).unwrap();
    let players = fill(&mut s);
    (s.begin(&map, Some(path), book, 5).unwrap(), players)
}

/// The teams of a random map in the lobby are the first, the second and so on, whichever version
/// has made it.
#[test]
fn teams_begin_with_the_first() {
    for (generator, first) in [(1, 1), (wusel_mapgen::GENERATOR, 0)] {
        for (teams, wanted) in [("2", [1, 1, 2, 2]), ("0", [1, 2, 3, 4])] {
            let mut r = Recipe::new(Game::S4, "teams");
            for (key, value) in [("size", "192"), ("players", "4"), ("teams", teams)] {
                r.set_text(key, value).unwrap();
            }
            r.generator = generator;
            let doc = wusel_mapgen::generate(&r).unwrap().doc;
            assert_eq!(doc.info().setups[0].places.iter().map(|p| p.0).min(), Some(first));
            let path = file(&doc, &format!("teams-{generator}-{teams}"));
            let map = MapData::open(GameId::S4, &path).unwrap();
            let s = Setup::for_map(&map, "Teams", "Host", Vec::new()).unwrap();
            let mut all: Vec<u8> = s.places.iter().map(|p| p.team).collect();
            all.sort_unstable();
            assert_eq!(all, wanted, "generator {generator}, {teams} teams");
        }
    }
}

/// How many have a first building.
fn at_home(m: &Match) -> usize {
    (1..=m.players()).filter(|&n| m.samples()[usize::from(n) - 1][wusel_match::chronicle::Number::Land as usize] > 0).count()
}

/// The computer players play on the written map, on two machines; one of them loads the match
/// in between.
fn play(game: Game, name: &str, settings: &[(&str, &str)], ticks: u32) {
    let Some(book) = book(game) else { return };
    let path = file(&made(game, name, settings), &name.replace(' ', "-"));
    let (mut a, players) = begin(&path, game, &book);
    let mut b = Match::from_bytes(&a.to_bytes(), &book).unwrap();
    let (mut crew, mut orders) = (Crew::default(), 0);
    for tick in 0..ticks {
        let now = crew.think(&a);
        orders += now.len();
        a.step(&now);
        b.step(&now);
        if tick == ticks / 2 {
            assert_eq!(a.state_hash(), b.state_hash(), "{game:?}: tick {tick}");
            b = Match::from_bytes(&b.to_bytes(), &book).unwrap();
        }
    }
    assert_eq!(a.state_hash(), b.state_hash(), "{game:?}");
    assert_eq!(at_home(&a), players, "{game:?}: everybody has land");
    assert!(orders > 4 * players, "{game:?}: {orders} orders");
    println!("{game:?} {name}: {players} players, {orders} orders, {} ticks", a.tick());
}

#[test]
fn against_the_computer_on_settlers_1() {
    play(Game::S1, "first castle", &[("players", "3")], 2400);
    play(Game::S1, "second castle", &[("players", "2"), ("style", "islands"), ("symmetry", "half_turn")], 1200);
}

#[test]
fn against_the_computer_on_widelands() {
    play(Game::Widelands, "first castle", &[("players", "3")], 2400);
    play(Game::Widelands, "second castle", &[("players", "2"), ("style", "valleys"), ("symmetry", "half_turn")], 1200);
}

/// Whoever saves a map in the editor can play it as it is: it is the same match as with the file
/// written for the original game.
#[test]
fn the_editors_own_file() {
    for game in [Game::S1, Game::S2, Game::S3, Game::S4, Game::Widelands] {
        let Some(book) = book(game) else { continue };
        let doc = made(game, "as it is", &[("players", "2")]);
        let written = file(&doc, "as-it-is");
        let own = written.with_extension("wuselmap");
        wusel_map::file::save(&doc, &own).unwrap();
        let (mut a, players) = begin(&own, game, &book);
        let (mut b, _) = begin(&written, game, &book);
        assert_eq!(a.state_hash(), b.state_hash(), "{game:?}: at the beginning");
        for _ in 0..200 {
            a.step(&[]);
            b.step(&[]);
        }
        assert_eq!((a.state_hash(), at_home(&a)), (b.state_hash(), players), "{game:?}");
        for other in [GameId::S2, GameId::S3].into_iter().filter(|g| *g != id(game)) {
            assert!(MapData::open(other, &own).is_err(), "{game:?} as {other:?}");
        }
    }
}

/// A guest who has nothing but the match the host sends sees the same.
fn network(game: Game) {
    let Some(book) = book(game) else { return };
    let path = file(&made(game, "far friends", &[("players", "2")]), "network");
    let (m, _) = begin(&path, game, &book);
    let tick_ms = m.tick_ms();
    let hub = Hub::new(60);
    let mut host = Host::new(Endpoint { id: 1, hub: hub.clone() }, m, 1, vec![2]);
    hub.borrow_mut().join(1, 2);
    let mut guest = GuestSession::new(Endpoint { id: 2, hub: hub.clone() }, 1, "test", book);
    let (mut acc, mut crew) = (0, Crew::default());
    for ms in (0..40_000u32).step_by(10) {
        hub.borrow_mut().advance(10);
        host.poll();
        guest.poll();
        acc += 10;
        while acc >= tick_ms && host.can_tick() {
            acc -= tick_ms;
            host.tick();
        }
        while guest.try_tick() {}
        if ms % 500 == 0 {
            for (player, order) in crew.think(&host.game) {
                match player {
                    1 => host.command(order),
                    _ => guest.command(order),
                }
            }
        }
    }
    let to = guest.game.as_ref().unwrap().tick();
    while host.game.tick() < to {
        host.tick();
    }
    let theirs = guest.game.as_ref().unwrap();
    assert!(to > 300, "{game:?}: stuck at {to}");
    assert_eq!((theirs.tick(), theirs.state_hash()), (host.game.tick(), host.game.state_hash()), "{game:?}");
    assert_eq!((host.desyncs, guest.resyncs), (0, 1), "{game:?}: one snapshot to join");
    println!("{game:?} over the network: tick {to}, {:016x}", theirs.state_hash());
}

#[test]
fn over_the_network_on_settlers_1() {
    network(Game::S1);
}

#[test]
fn over_the_network_on_widelands() {
    network(Game::Widelands);
}

/// The same land two times beside itself, played by twice as many.
#[test]
fn side_by_side() {
    for game in [Game::S1, Game::Widelands] {
        let Some(book) = book(game) else { continue };
        let path = file(&made(game, "two lands", &[("players", "2")]), "twice");
        let map = MapData::open(id(game), &path).unwrap();
        let mut s = Setup::for_map(&map, "Written", "Host", files::installed()).unwrap();
        assert!(s.can_repeat() && s.set_repeat(2, 1, false), "{game:?}");
        assert_eq!(fill(&mut s), 4, "{game:?}");
        let large = map.repeated(&s.repeat).unwrap();
        assert_eq!(large.sides(), (map.sides().0 * 2, map.sides().1), "{game:?}");
        let mut m = s.begin(&large, Some(&path), &book, 5).unwrap();
        (0..100).for_each(|_| m.step(&[]));
        assert_eq!(at_home(&m), 4, "{game:?}");
    }
}

/// A world somebody has drawn and nobody has a place on yet: everybody chooses where the castle
/// stands, as on a numbered one.
#[test]
fn a_world_without_castles() {
    let book = book(Game::S1).unwrap();
    let mut e = Editor::new(Document::new(Game::S1, 0, 64, 64).unwrap());
    e.edit_info("players", |i| i.players.resize_with(2, Default::default));
    let at = e.grid().index(10, 10).unwrap();
    e.begin("a hill");
    e.set(Layer::Height, at, 3);
    e.commit();
    let path = file(e.doc(), "drawn");
    let map = MapData::open(GameId::S1, &path).unwrap();
    let mut s = Setup::for_map(&map, "Drawn", "Host", files::installed()).unwrap();
    // (computer players would choose at once)
    for local in 0..2 {
        s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        s.apply(0, Wish::Tribe { local, tribe: Some(Tribe { game: GameId::S1, number: 0 }) });
    }
    let mut m = s.begin(&map, Some(&path), &book, 5).unwrap();
    assert_eq!((m.players(), at_home(&m)), (2, 0));
    for player in 1..=2 {
        let at = m.s2().unwrap().best_castle().unwrap();
        m.step(&[(player, wusel_s2::commands::Command::PlaceCastle { at }.into())]);
    }
    (0..50).for_each(|_| m.step(&[]));
    assert_eq!(at_home(&m), 2);
    assert_eq!(Match::from_bytes(&m.to_bytes(), &book).unwrap().state_hash(), m.state_hash());
}

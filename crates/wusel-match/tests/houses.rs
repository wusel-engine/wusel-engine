// SPDX-License-Identifier: GPL-3.0-or-later

//! Buildings that the map editor has put down: what it says about a place is what a match says,
//! and every building of every tribe stands and works in a match on the written map. A game
//! without files is skipped.

use std::path::Path;
use std::sync::Arc;
use wusel_formats_s3::map::types;
use wusel_game::entity::Kind;
use wusel_game::rules::Rules;
use wusel_map::check::{self, Fault};
use wusel_map::doc::{Document, Game, Player, Thing, ThingKind};
use wusel_map::edit::Editor;
use wusel_map::houses::{self, Houses, Obstacle, Wish};
use wusel_map::rings::Grow;
use wusel_map::terrain::Table;
use wusel_map::tools::Tool;
use wusel_map::{formats, names};
use wusel_match::houses::Rulers;
use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish as Ask};
use wusel_match::{GameId, Match, Rulebook, files};
use wusel_s3::kinds::BuildingKind;

const SIDE: u16 = 192;
/// On a map of that size, seen from its middle.
const COAST: i32 = 62;

struct Bench {
    game: Game,
    book: Rulebook,
    rulers: Rulers,
}

/// `None` if the game is not installed.
fn bench(game: Game) -> Option<Bench> {
    let id = if game == Game::S3 { GameId::S3 } else { GameId::S4 };
    let Some(folder) = files::folder(id) else {
        eprintln!("skipped: no {}", id.title());
        return None;
    };
    let s4 = (game == Game::S4).then(|| Arc::new(Rules::load(&folder, true).unwrap()));
    let rules = s4.clone();
    Some(Bench { game, book: Rulebook { s4, wl: None }, rulers: Rulers::new(move || rules) })
}

fn terrain(game: Game, key: &str) -> u16 {
    Table::of(game).unwrap().terrains.iter().find(|t| t.key == key).unwrap().id
}

/// An island with a mountain for one player of every tribe that is named.
fn island(game: Game, tribes: &[&str]) -> Editor {
    let mut e = Editor::new(Document::new(game, 0, SIDE, SIDE).unwrap());
    let grid = *e.grid();
    let middle = grid.index(SIDE / 2, SIDE / 2).unwrap();
    for (key, at, r) in [("grass", middle, COAST), ("rock", grid.index(SIDE / 2 + 34, SIDE / 2 + 8).unwrap(), 14)] {
        e.fill(&Tool::Ground { mix: vec![(terrain(game, key), 1)], grow: Grow::Auto }, &grid.around(at, r), 100, 1).unwrap();
    }
    e.edit_info("players", |i| i.players = tribes.iter().map(|t| Player { tribe: t.to_string(), ..Player::default() }).collect());
    e
}

/// The names people choose from.
fn all_buildings(game: Game) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    for n in (0..200).map(|id| names::thing(game, ThingKind::Building, id)) {
        let name = houses::family(&n).to_string();
        if !all.contains(&name) {
            all.push(name);
        }
    }
    all
}

impl Bench {
    fn plan(&self, tribe: &str, name: &str) -> Option<Arc<houses::Plan>> {
        self.rulers.plan(self.game, tribe, &houses::turned(name)[0])
    }

    fn build(&self, e: &mut Editor, name: &str, owner: u8, at: usize) -> Result<usize, Obstacle> {
        let tribe = e.doc().info().players[usize::from(owner) - 1].tribe.clone();
        let mut garrison = Vec::new();
        if let Some(p) = self.plan(&tribe, name).filter(|p| p.places != (0, 0)) {
            let kind = houses::soldiers(self.game).into_iter().find(|s| s.1 == (p.places.0 == 0)).unwrap().0;
            garrison.push((e.name(&kind).unwrap(), 1));
        }
        let thing = Thing { kind: ThingKind::Building, name: 0, x: 0, y: 0, owner, amount: 1, garrison, marks: 0 };
        let state = e.state();
        e.build(&self.rulers, state, &Wish { name, owner, at, instead: None }, &thing)
    }

    /// Guard houses that hold the whole island for the first player.
    fn hold(&self, e: &mut Editor) {
        let grid = *e.grid();
        let tower = if self.game == Game::S3 { "s3:tower" } else { "s4:guardtowersmall" };
        for (dx, dy) in [(0, 0), (30, 0), (-30, 0), (0, 30), (0, -30), (30, 30), (-30, -30)] {
            let near = grid.index((i32::from(SIDE) / 2 + dx) as u16, (i32::from(SIDE) / 2 + dy) as u16).unwrap();
            let mut places = grid.around(near, 12);
            places.sort_by_key(|i| grid.distance(near, *i));
            let done = places.into_iter().any(|at| self.build(e, tower, 1, at).is_ok());
            assert!(done, "a tower at {dx},{dy}");
        }
    }

    fn begin(&self, doc: &Document, name: &str) -> Match {
        let format = formats::Format::for_game(self.game).unwrap();
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("houses");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(format!("{name}.{}", format.extension()));
        std::fs::write(&path, formats::write(doc, format).unwrap()).unwrap();
        let id = if self.game == Game::S3 { GameId::S3 } else { GameId::S4 };
        let map = MapData::open(id, &path).unwrap();
        let mut s = Setup::for_map(&map, "Houses", "Somebody", files::installed()).unwrap();
        for n in 1..=s.places.len() as u8 {
            s.set_computer(n, None);
            let who = n - 1;
            s.apply(0, Ask::Join { local: who, name: format!("Player {n}"), device: Device::Mouse });
            s.apply(0, Ask::Sit { local: who, place: Some(n) });
            let named = &doc.info().players[usize::from(who)].tribe;
            let number = names::tribe_number(self.game, named).unwrap() as u8;
            let tribe = Tribe { game: id, number };
            if s.places[usize::from(who)].fixed {
                assert_eq!(s.places[usize::from(who)].tribe, Some(tribe), "{name}");
            } else {
                s.apply(0, Ask::Tribe { local: who, tribe: Some(tribe) });
            }
        }
        s.begin(&map, Some(&path), &self.book, 5).unwrap()
    }

    /// Everything of the first player that is built, as in the map: number and place.
    fn standing(&self, m: &Match) -> Vec<(u16, (u16, u16), u8)> {
        let mut all = Vec::new();
        if let Some(g) = m.s4() {
            for e in g.entities.iter() {
                if let Kind::Building(b) = &e.kind
                    && b.site.is_none()
                    && e.alive
                {
                    all.push((b.btype, (e.pos.x as u16, e.pos.y as u16), e.owner));
                }
            }
        } else if let Some(g) = m.s3() {
            for b in g.buildings.iter().filter(|b| b.is_finished()) {
                // (several numbers in the maps mean the same building)
                let number = (0..200u16).find(|n| s3_kind(*n) == Some(b.kind)).unwrap();
                all.push((number, (b.pos.x as u16, b.pos.y as u16), b.player + 1));
            }
        }
        all.sort_unstable();
        all
    }

    /// The same from the document.
    fn wanted(&self, doc: &Document) -> Vec<(u16, (u16, u16), u8)> {
        let number = |t: &Thing| {
            let n = names::thing_number(self.game, t.kind, doc.names().get(t.name)).unwrap();
            if self.game == Game::S3 { (0..200u16).find(|o| s3_kind(*o) == s3_kind(n)).unwrap() } else { n }
        };
        let mut all: Vec<_> = doc.things().iter().filter(|t| t.kind == ThingKind::Building).map(|t| (number(t), (t.x, t.y), t.owner)).collect();
        all.sort_unstable();
        all
    }
}

fn s3_kind(number: u16) -> Option<BuildingKind> {
    let number = u8::try_from(number).ok()?;
    match number {
        _ if types::MACHINE_HALLS.contains(&number) => Some(BuildingKind::MachineHall),
        types::POWDER_WORKS => Some(BuildingKind::PowderMaker),
        _ => BuildingKind::from_name(types::building(number)?.name()),
    }
}

/// Every building of a tribe on one map: put down, written, begun, and five minutes later still
/// there, also in a match that was saved and loaded in between.
fn everything_stands(game: Game, tribe: &str) {
    let Some(b) = bench(game) else { return };
    let mut e = island(game, &[tribe]);
    b.hold(&mut e);
    let grid = *e.grid();
    let middle = grid.index(SIDE / 2, SIDE / 2).unwrap();
    // piece by piece of the map, as the rules keep them
    let mut places = grid.around(middle, COAST + 6);
    let piece = |i: usize| (grid.xy(i).0 / 32, grid.xy(i).1 / 32);
    let far = |i: usize| grid.distance(middle, i);
    places.sort_by_key(|i| (((i32::from(piece(*i).0) - 3).abs() + (i32::from(piece(*i).1) - 3).abs()), piece(*i), far(*i)));
    let (mut done, mut homeless) = (Vec::new(), Vec::new());
    for name in all_buildings(game) {
        if b.plan(tribe, &name).is_none() {
            continue;
        }
        let state = e.state();
        let fits = |at: &&usize| e.house_for(&b.rulers, state, &Wish { name: &name, owner: 1, at: **at, instead: None }).is_ok();
        match places.iter().find(fits).copied() {
            Some(at) => {
                b.build(&mut e, &name, 1, at).unwrap();
                done.push(name);
            }
            None => homeless.push(name),
        }
    }
    println!("{tribe}: {} buildings: {}", done.len(), done.join(" "));
    assert!(homeless.is_empty(), "{tribe}: nowhere for {homeless:?}");
    let faults: Vec<_> = check::check_with(e.doc(), Some(&b.rulers));
    let of_houses = |f: &Fault| matches!(f, Fault::HousesMisplaced | Fault::HousesHomeless | Fault::HousesEmpty | Fault::HousesStrange);
    assert!(faults.iter().all(|p| !of_houses(&p.fault)), "{tribe}: {faults:?}");
    // the editor's own file and that of the game say the same
    let own = wusel_map::file::read(&wusel_map::file::write(e.doc())).unwrap();
    assert_eq!(b.wanted(&own), b.wanted(e.doc()));
    let format = formats::Format::for_game(game).unwrap();
    let again = formats::read(formats::write(e.doc(), format).unwrap()).unwrap();
    assert_eq!(b.wanted(&again), b.wanted(e.doc()));

    let mut m = b.begin(e.doc(), &tribe.replace(':', "-"));
    let wanted = b.wanted(e.doc());
    assert_eq!(b.standing(&m), wanted, "{tribe}: at the beginning");
    let ticks = 5 * 60 * 1000 / m.tick_ms();
    let mut loaded = None;
    for tick in 0..ticks {
        if tick == ticks / 2 {
            loaded = Some(Match::from_bytes(&m.to_bytes(), &b.book).unwrap());
        }
        m.step(&[]);
        if let Some(l) = &mut loaded {
            l.step(&[]);
        }
    }
    assert_eq!(loaded.unwrap().state_hash(), m.state_hash(), "{tribe}");
    assert_eq!(b.standing(&m), wanted, "{tribe}: after five minutes");
    assert!(!m.defeated(1), "{tribe}");
}

#[test]
fn all_of_the_romans_of_iv() {
    everything_stands(Game::S4, "s4:roman");
}

#[test]
fn all_of_the_vikings_of_iv() {
    everything_stands(Game::S4, "s4:viking");
}

#[test]
fn all_of_the_maya() {
    everything_stands(Game::S4, "s4:maya");
}

#[test]
fn all_of_the_trojans() {
    everything_stands(Game::S4, "s4:trojan");
}

#[test]
fn all_of_the_romans_of_iii() {
    everything_stands(Game::S3, "s3:roman");
}

#[test]
fn all_of_the_egyptians() {
    everything_stands(Game::S3, "s3:egyptian");
}

#[test]
fn all_of_the_asians() {
    everything_stands(Game::S3, "s3:asian");
}

#[test]
fn all_of_the_amazons() {
    everything_stands(Game::S3, "s3:amazon");
}

/// The editor asks a small match about a piece of the map. The match on the whole map says the
/// same, about land that belongs to the player.
fn same_answers(game: Game, tribe: &str) {
    let Some(b) = bench(game) else { return };
    let mut e = island(game, &[tribe]);
    b.hold(&mut e);
    let grid = *e.grid();
    let m = b.begin(e.doc(), &format!("answers-{}", tribe.replace(':', "-")));
    let (doc, state) = (e.doc(), e.state());
    let (mut yes, mut no, mut other) = (0, 0, Vec::new());
    // (a new piece of the map means another small match: people should not feel it)
    let mut times = Vec::new();
    for id in 0..200u16 {
        let name = names::thing(game, ThingKind::Building, id);
        let Some(plan) = b.rulers.plan(game, tribe, &name) else { continue };
        // (another tribe's number for the same building)
        if houses::builder(&name).is_some_and(|of| of != tribe) {
            continue;
        }
        // every few points, others for every building
        for i in (usize::from(id * 7)..grid.len()).step_by(37) {
            let (x, y) = grid.xy(i);
            let begin = std::time::Instant::now();
            let look = b.rulers.look(doc, state, &Wish { name: &name, owner: 1, at: i, instead: None });
            times.push(begin.elapsed().as_micros());
            let really = match (m.s4(), m.s3()) {
                (Some(g), _) => {
                    let found = g.check_build(1, wusel_game::ids::building::plain(id), wusel_game::grid::Pos::new(x.into(), y.into()));
                    found.is_some_and(|f| f.btype == id)
                }
                (_, Some(g)) => g.read().unwrap().can_build(0, s3_kind(id).unwrap(), wusel_s3::geo::at(x.into(), y.into())),
                _ => unreachable!(),
            };
            // a guard house may stand on the land of nobody, too
            let foreign = !plan.land.is_empty() && grid.around(i, 8).iter().any(|c| doc.get(wusel_map::doc::Layer::Owner, *c) == 0);
            match look.is_ok() {
                ok if ok != really && !(ok && foreign) => other.push((name.clone(), (x, y), look, really)),
                true => yes += 1,
                false => no += 1,
            }
        }
    }
    println!("{tribe}: {yes} places, {no} refused, {} others", other.len());
    times.sort_unstable();
    let share = |n: usize| times[(times.len() - 1) * n / 1000];
    println!("{tribe}: an answer takes {} µs, one of a hundred {}, one of a thousand {}", share(500), share(990), share(999));
    assert!(yes > 200 && no > 200, "{yes} {no}");
    assert!(other.is_empty(), "{tribe}: {} differ, as {:?}", other.len(), &other[..other.len().min(12)]);
}

#[test]
fn the_same_answers_as_a_match_of_iv() {
    same_answers(Game::S4, "s4:viking");
}

#[test]
fn the_same_answers_as_a_match_of_iii() {
    same_answers(Game::S3, "s3:amazon");
}

/// Small trees look as if there was room beside them: people hear what is in the way.
#[test]
fn a_tree_in_the_way() {
    for (game, tribe, tower, hut, tree) in [
        (Game::S3, "s3:roman", "s3:tower", "s3:lumberjack", "s3:tree_1"),
        (Game::S4, "s4:roman", "s4:guardtowersmall", "s4:woodcutterhut", "s4:tree01a"),
    ] {
        let Some(b) = bench(game) else { continue };
        let mut e = island(game, &[tribe]);
        let grid = *e.grid();
        let at = |x: u16| grid.index(x, 96).unwrap();
        b.build(&mut e, tower, 1, at(70)).unwrap();
        assert_eq!(b.build(&mut e, hut, 1, at(70)), Err(Obstacle::Taken), "{game:?}");
        let grow = Tool::Objects { mix: vec![(tree.into(), 1)], spacing: 1, fitting: true, replace: false };
        e.fill(&grow, &[at(84)], 100, 1).unwrap();
        assert!(!e.doc().object(at(84)).is_empty(), "{game:?}");
        assert_eq!(b.build(&mut e, hut, 1, at(84)), Err(Obstacle::Grown), "{game:?}");
        e.undo();
        b.build(&mut e, hut, 1, at(84)).unwrap();
    }
}

/// Two players next to each other: nobody builds on the land of the other one, and a guard house
/// that goes away leaves its land to the other one.
#[test]
fn borders() {
    for (game, tribes, tower, hut) in [
        (Game::S3, ["s3:roman", "s3:asian"], "s3:tower", "s3:lumberjack"),
        (Game::S4, ["s4:roman", "s4:maya"], "s4:guardtowersmall", "s4:woodcutterhut"),
    ] {
        let Some(b) = bench(game) else { continue };
        let mut e = island(game, &tribes);
        let grid = *e.grid();
        let at = |x: u16| grid.index(x, 96).unwrap();
        let owner = |e: &Editor, i: usize| e.doc().get(wusel_map::doc::Layer::Owner, i);
        assert_eq!(b.build(&mut e, hut, 1, at(70)), Err(Obstacle::Nobody), "{game:?}");
        b.build(&mut e, tower, 1, at(70)).unwrap();
        assert_eq!(owner(&e, at(90)), 1);
        assert_eq!(b.build(&mut e, tower, 2, at(80)), Err(Obstacle::Foreign), "{game:?}");
        let free = (90..150).find(|x| b.build(&mut e, tower, 2, at(*x)).is_ok()).expect("room for the second player");
        assert!(free > 100, "{game:?}: {free}");
        b.build(&mut e, hut, 1, at(80)).unwrap();
        assert_eq!(b.build(&mut e, hut, 2, at(76)), Err(Obstacle::Foreign), "{game:?}");
        // the match gives the land to the same players
        let m = b.begin(e.doc(), &format!("borders-{}", game.prefix()));
        assert_eq!(b.standing(&m), b.wanted(e.doc()), "{game:?}");
        let between: Vec<usize> = (60..free + 8).map(at).collect();
        for i in (0..grid.len()).filter(|i| !e.doc().is_water(*i)) {
            let (x, y) = grid.xy(i);
            let theirs = match (m.s4(), m.s3()) {
                (Some(g), _) => u16::from(g.world.owner[g.world.idx(wusel_game::grid::Pos::new(x.into(), y.into()))]),
                (_, Some(g)) => {
                    let r = g.read().unwrap();
                    r.partition(r.partition_at(wusel_s3::geo::at(x.into(), y.into()))).and_then(|p| p.player).map_or(0, |p| u16::from(p) + 1)
                }
                _ => unreachable!(),
            };
            assert_eq!(theirs, owner(&e, i), "{game:?}: {x},{y}");
            // the map says whose it is, and the guard houses hold just that
            if let Some(g) = m.s4() {
                assert_eq!(g.land_is_held(wusel_game::grid::Pos::new(x.into(), y.into())), theirs != 0, "{game:?}: {x},{y}");
            }
        }
        // without the first tower
        let before = e.doc().clone();
        e.pull_down(&b.rulers, 0);
        assert!(between.iter().all(|i| owner(&e, *i) != 1), "{game:?}");
        assert!(check::check_with(e.doc(), Some(&b.rulers)).iter().any(|p| p.fault == Fault::HousesHomeless), "{game:?}");
        e.undo();
        assert_eq!(e.doc().things(), before.things());
        assert!(between.iter().all(|i| owner(&e, *i) == before.get(wusel_map::doc::Layer::Owner, *i)));
    }
}

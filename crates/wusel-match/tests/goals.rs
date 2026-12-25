// SPDX-License-Identifier: GPL-3.0-or-later

//! Other ways to win on maps of Settlers III and IV. A game without files is skipped.

use std::path::PathBuf;
use wusel_match::race::{Goal, MINUTES};
use wusel_match::setup::{Device, MapData, Setup, Tribe, Wish};
use wusel_match::{GameId, Match, Order, Rulebook, files};

fn book() -> Rulebook {
    let s4 = files::folder(GameId::S4).map(|f| std::sync::Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    Rulebook { s4, wl: None }
}

fn some_map(game: GameId) -> Option<PathBuf> {
    let folder = files::folder(game).or_else(|| {
        eprintln!("skipped: no {}", game.title());
        None
    })?;
    let place = folder.join(if game == GameId::S3 { "Map/MULTI" } else { "Map/Multiplayer" });
    let mut maps: Vec<PathBuf> = std::fs::read_dir(place).ok()?.flatten().map(|e| e.path()).collect();
    maps.sort();
    maps.into_iter().find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("map")) && MapData::open(game, p).is_ok())
}

/// Two people on a map of `game`; the second one's tribe is of `other`.
fn begin(game: GameId, other: GameId, book: &Rulebook, goal: Goal, minutes: u16) -> Option<Match> {
    if files::folder(other).is_none() {
        eprintln!("skipped: no {}", other.title());
        return None;
    }
    let path = some_map(game)?;
    let map = MapData::open(game, &path).unwrap();
    let mut s = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
    for (local, game) in [(0, game), (1, other)] {
        s.apply(0, Wish::Join { local, name: format!("P{local}"), device: Device::Mouse });
        assert!(s.apply(0, Wish::Tribe { local, tribe: Some(Tribe { game, number: 0 }) }));
    }
    let at = |n: Option<usize>| n.unwrap() as i32;
    s.options.push(("goal".into(), at(Goal::ALL.iter().position(|g| *g == goal))));
    s.options.push(("goal_time".into(), at(MINUTES.iter().position(|m| *m == minutes))));
    let m = s.begin(&map, Some(&path), book, 7).unwrap();
    println!("{}: {:?}", path.display(), m.games());
    Some(m)
}

const PAIRS: [(GameId, GameId); 3] = [(GameId::S3, GameId::S3), (GameId::S4, GameId::S4), (GameId::S4, GameId::S3)];

fn run(m: &mut Match, seconds: u32) {
    for _ in 0..seconds * 1000 / m.tick_ms() + 2 {
        m.step(&[]);
    }
}

fn store(m: &Match, book: &Rulebook) -> Match {
    let again = Match::from_bytes(&m.to_bytes(), book).unwrap();
    assert_eq!((again.race(), again.state_hash()), (m.race(), m.state_hash()));
    again
}

/// All towers of a player.
fn tear_down(m: &Match, player: u8) -> Vec<(u8, Order)> {
    if m.game_of(player) == GameId::S3 {
        let s = m.s3().unwrap();
        let towers = s.buildings.iter().filter(|b| b.player == player - 1 && b.kind.is_military());
        return towers.map(|b| (player, wusel_s3::command::Command::DestroyBuilding { building: b.id }.into())).collect();
    }
    let g = m.s4().unwrap();
    let is_tower = |e: &&wusel_game::entity::Entity| {
        e.alive && e.owner == player && matches!(&e.kind, wusel_game::entity::Kind::Building(b) if matches!(b.btype, 46..=48))
    };
    g.entities.iter().filter(is_tower).map(|e| (player, wusel_game::game::Command::Demolish { id: e.id }.into())).collect()
}

/// A site of a woodcutter, which takes boards and stones from the stock.
fn build_something(m: &Match, player: u8) -> Vec<(u8, Order)> {
    if m.game_of(player) == GameId::S3 {
        let kind = wusel_s3::kinds::BuildingKind::Lumberjack;
        let at = m.s3().unwrap().read().and_then(|w| wusel_s3::opening::best_site(w, player - 1, kind)).unwrap();
        return vec![(player, wusel_s3::command::Command::Build { kind, at }.into())];
    }
    let g = m.s4().unwrap();
    let btype = g.rules().names().g("BUILDING_WOODCUTTERHUT") as u16;
    let start = g.players[usize::from(player) - 1].start;
    let near = wusel_game::grid::Spiral::get().up_to(40).iter().map(|e| start.offset(e.dx.into(), e.dy.into()));
    let at = near.into_iter().find(|&at| g.check_build(player, btype, at).is_some()).unwrap();
    vec![(player, wusel_game::game::Command::Build { player, btype, at }.into())]
}

/// Every goal on every pair of games begins and is stored; half an hour until somebody has won is
/// played for each goal and each pair once, with `WUSEL_DEEP=1` for all nine of them.
#[test]
fn the_time_decides() {
    let (book, deep) = (book(), std::env::var_os("WUSEL_DEEP").is_some());
    let goals = [Goal::Collectors, Goal::MostSettlers, Goal::TerritorialTime];
    std::thread::scope(|scope| {
        for (n, (game, other)) in PAIRS.into_iter().enumerate() {
            let book = &book;
            scope.spawn(move || {
                for (k, goal) in goals.into_iter().enumerate() {
                    half_an_hour(game, other, book, goal, deep || k == n);
                }
            });
        }
    });
}

fn half_an_hour(game: GameId, other: GameId, book: &Rulebook, goal: Goal, to_the_end: bool) {
    let Some(mut m) = begin(game, other, book, goal, 30) else { return };
    run(&mut m, 6);
    let race = m.race().unwrap();
    assert_eq!((race.goal, race.minutes, race.teams.len()), (goal, 30, 2));
    assert!(race.teams.iter().all(|t| t.number > 0) && race.teams[0].number >= race.teams[1].number, "{race:?}");
    assert_eq!(goal.is_about_land(), race.land > 0);
    // (two who have the same in the beginning: one of them uses some of the goods)
    if race.teams[0].number == race.teams[1].number {
        let loser = race.teams[1].players[0];
        m.step(&build_something(&m, loser));
    }
    run(&mut m, 60);
    let mut m = store(&m, book);
    let left = m.race().unwrap().left(m.race_time()).unwrap();
    assert!((1700..1740).contains(&left), "{left}");
    if !to_the_end {
        return;
    }
    run(&mut m, left - 5);
    assert!(m.race().unwrap().winners.is_empty());
    run(&mut m, 11);
    let race = m.race().unwrap();
    let [first, second] = &race.teams[..] else { panic!("{race:?}") };
    println!("{goal:?}: {} to {}", first.number, second.number);
    if first.number == second.number {
        assert!(race.winners.is_empty(), "it goes on until somebody is ahead");
        return;
    }
    assert_eq!(race.winners, first.players);
    let (winner, loser) = (first.players[0], second.players[0]);
    if let Some(g) = m.s4() {
        assert_eq!(g.winner(), Some(g.alliance(winner)));
    }
    if let Some(g) = m.s3().filter(|_| m.s4().is_none()) {
        let of = |p: u8| &g.players[usize::from(p) - 1];
        assert!(of(winner).won && !of(winner).lost && of(loser).lost && !of(loser).won);
    }
    let m = store(&m, book);
    assert_eq!(m.race().unwrap().left(m.race_time()), None);
}

/// With the usual goal whoever has no tower is out at once; with this one there is
/// some time.
#[test]
fn the_last_one_standing() {
    let book = book();
    for (game, other) in PAIRS {
        for (goal, out_at_once) in [(Goal::Usual, true), (Goal::LastSoldier, false)] {
            let Some(mut m) = begin(game, other, &book, goal, 120) else { continue };
            assert_eq!(m.race().is_some(), goal != Goal::Usual);
            run(&mut m, 6);
            let towers = tear_down(&m, 2);
            assert!(!towers.is_empty() && !m.defeated(2));
            m.step(&towers);
            run(&mut m, 60);
            assert_eq!(m.defeated(2), out_at_once, "{game:?}, {other:?}, {goal:?}");
            if out_at_once {
                continue;
            }
            let mut m = store(&m, &book);
            let left = m.race().unwrap().homeless(2, m.race_time()).unwrap();
            assert!((530..=600).contains(&left), "{left}");
            assert_eq!(m.race().unwrap().homeless(1, m.race_time()), None);
            run(&mut m, left - 10);
            assert!(!m.defeated(2) && !m.defeated(1));
            run(&mut m, 30);
            assert!(m.defeated(2) && !m.defeated(1), "{game:?}, {other:?}");
            if let Some(g) = m.s4() {
                assert_eq!(g.winner(), Some(g.alliance(1)));
            } else {
                assert!(m.won(1));
            }
        }
    }
}

/// What the stored layout says is what a match with a goal writes.
#[test]
fn the_layout_knows_goals() {
    let book = book();
    for goal in [Goal::TerritorialLord, Goal::LastSoldier] {
        let Some(mut m) = begin(GameId::S3, GameId::S3, &book, goal, 120) else { continue };
        run(&mut m, 6);
        m.step(&tear_down(&m, 2));
        run(&mut m, 30);
        println!("{:?}", m.race());
        let extras = m.extras();
        let body = &extras[4..extras.len() - 8];
        let history = &wusel_match::save_layout::BESIDE;
        let layout = history.current().registry();
        assert_eq!(history.convert(body, &layout, &layout).unwrap(), body);
    }
}

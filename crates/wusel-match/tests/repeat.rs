// SPDX-License-Identifier: GPL-3.0-or-later

//! Real maps of every game, several times side by side: everybody begins, and as well as on the
//! map itself. A game without files is skipped. `WUSEL_DEEP=1`: every map there is.

use std::path::PathBuf;
use std::sync::{Arc, Once};
use wusel_match::ai::{self, Crew};
use wusel_match::repeat::Repeat;
use wusel_match::setup::{MapData, Setup, Tribe};
use wusel_match::starts::{Node, Spots};
use wusel_match::{GameId, Match, Rulebook, files};

const GAMES: [GameId; 5] = [GameId::S1, GameId::S2, GameId::S3, GameId::S4, GameId::Wl];

fn book() -> Rulebook {
    let s4 = files::folder(GameId::S4).map(|f| Arc::new(wusel_game::rules::Rules::load(&f, true).unwrap()));
    Rulebook { s4, wl: None }
}

/// The maps in the folders of the game, sorted.
fn maps(game: GameId) -> Vec<PathBuf> {
    let (place, ending) = match game {
        GameId::S1 => return (1..=8).map(|n| format!("8667715887436237-{n}.s1world").into()).collect(),
        GameId::S2 => ("DATA", "wld"),
        GameId::S3 => ("Map", "map"),
        GameId::S4 => ("Map", "map"),
        GameId::Wl => ("maps", "wmf"),
    };
    let Some(folder) = files::folder(game) else {
        eprintln!("skipped: no {}", game.title());
        return Vec::new();
    };
    let (mut maps, mut folders) = (Vec::new(), vec![folder.join(place)]);
    while let Some(f) = folders.pop() {
        for p in std::fs::read_dir(&f).into_iter().flatten().flatten().map(|e| e.path()) {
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

/// A computer player on every open place.
fn fill(s: &mut Setup) {
    computers();
    let game = s.map.game;
    for p in s.places.iter_mut().filter(|p| !p.closed) {
        let tribe = p.tribe.filter(|_| p.fixed).unwrap_or(Tribe { game, number: game.tribes()[0] });
        (p.tribe, p.computer) = (Some(tribe), ai::stand_in(tribe));
        assert!(p.computer.is_some(), "nobody plays {tribe:?}");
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

fn all() -> bool {
    std::env::var_os("WUSEL_DEEP").is_some()
}

/// Begins the map and the repeated map. What is wrong with it.
fn try_out(game: GameId, path: &PathBuf, (across, down, mirrored): (u16, u16, bool), book: &Rulebook) -> Result<String, String> {
    let map = MapData::open(game, path)?;
    let mut s = Setup::for_map(&map, "Test", "Host", files::installed())?;
    if !s.can_repeat() || s.places.is_empty() {
        return Ok("not for this".into());
    }
    let of_map = s.places.len();
    fill(&mut s);
    let once = s.begin(&map, None, book, 1).map_err(|e| format!("not even once: {e}"));
    // (nobody can play that one at all)
    let Ok(once) = once else { return Ok(once.err().unwrap_or_default()) };
    let there: Vec<bool> = (1..=of_map as u8).map(|n| first_house(&once, n).is_some()).collect();
    let script = s.repeat.script;
    assert!(s.set_repeat(across, down, mirrored));
    fill(&mut s);
    let clock = std::time::Instant::now();
    let large = map.repeated(&s.repeat)?;
    let made = clock.elapsed().as_millis();
    let spots = Spots::of(&map, book)?;
    let many = Spots::of(&large, book)?;
    let m = s.begin(&large, Some(path), book, 1)?;
    let mut wrong = Vec::new();
    // (maps with an edge have less: the sea there is left out)
    let edge = matches!(game, GameId::S3 | GameId::S4);
    let fits = |want: u16, is: u16| is == want || edge && (want / 2..want).contains(&is);
    let (want, is) = (s.repeat.sides().unwrap(), large.sides());
    if !fits(want.0, is.0) || !fits(want.1, is.1) {
        wrong.push(format!("the land is to be {want:?}"));
    }
    for n in 0..s.places.len() {
        let house = first_house(&m, n as u8 + 1);
        if there[n % of_map] && house.is_none() {
            wrong.push(format!("player {} has nothing", n + 1));
        }
        // the land around is as good as it was: only at a seam a little may be missing
        let room = |spots: &Spots, at: Option<Node>| -> usize {
            let Some((x, y)) = at else { return 0 };
            let near = (-24..=24).flat_map(|dy| (-24..=24).map(move |dx| (i32::from(x) + dx, i32::from(y) + dy)));
            let (w, h) = (i32::from(spots.width), i32::from(spots.height));
            near.filter_map(|(x, y)| match spots.wraps {
                true => Some((x.rem_euclid(w) as u16, y.rem_euclid(h) as u16)),
                false => ((0..w).contains(&x) && (0..h).contains(&y)).then_some((x as u16, y as u16)),
            })
            .filter(|p| spots.has_room(*p))
            .count()
        };
        let own = |s: &Spots, n: usize| s.own.get(n).copied().flatten();
        let (a, b) = (room(&spots, own(&spots, n % of_map)), room(&many, own(&many, n)));
        if b * 10 < a * 9 && a > 20 && !mirrored {
            wrong.push(format!("player {}: room {a} → {b}", n + 1));
        }
    }
    let sides = large.sides();
    let said = format!("{} × {}, {} players, {made} ms{}", sides.0, sides.1, m.players(), if script { ", script" } else { "" });
    if wrong.is_empty() { Ok(said) } else { Err(format!("{said}: {}", wrong.join("; "))) }
}

fn everywhere(game: GameId, how: &[(u16, u16, bool)]) {
    let (book, maps) = (book(), maps(game));
    // (a few of all sizes, else)
    let step = if all() { 1 } else { maps.len().div_ceil(5).max(1) };
    let maps: Vec<&PathBuf> = maps.iter().step_by(step).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(path) = maps.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    for how in how {
                        let name = format!("{} {}×{}{}", path.display(), how.0, how.1, if how.2 { " mirrored" } else { "" });
                        match try_out(game, path, *how, &book) {
                            Ok(said) => println!("{name}: {said}"),
                            Err(why) => wrong.lock().unwrap().push(format!("{name}: {why}")),
                        }
                    }
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} of {} maps:\n{}", wrong.len(), maps.len() * how.len(), wrong.join("\n"));
}

#[test]
fn settlers_1() {
    everywhere(GameId::S1, &[(2, 1, false), (3, 2, false)]);
}

#[test]
fn settlers_2() {
    everywhere(GameId::S2, &[(2, 2, false), (3, 2, true)]);
}

#[test]
fn settlers_3() {
    everywhere(GameId::S3, &[(2, 2, false)]);
}

#[test]
fn settlers_4() {
    everywhere(GameId::S4, &[(2, 2, false)]);
}

#[test]
fn widelands() {
    everywhere(GameId::Wl, &[(2, 2, false), (3, 1, true)]);
}

/// Two machines with the same land play the same match; one of them loads it in between.
#[test]
fn the_same_everywhere() {
    for game in GAMES {
        let Some(path) = maps(game).into_iter().find(|p| {
            MapData::open(game, p).ok().and_then(|m| Setup::for_map(&m, "Test", "Host", files::installed()).ok()).is_some_and(|s| s.places.len() > 1 && s.can_repeat())
        }) else {
            continue;
        };
        let book = book();
        let map = MapData::open(game, &path).unwrap();
        let mut s = Setup::for_map(&map, "Test", "Host", files::installed()).unwrap();
        assert!(s.set_repeat(2, 1, Repeat::can_mirror(game)));
        fill(&mut s);
        let begin = || s.begin(&map.repeated(&s.repeat).unwrap(), Some(&path), &book, 5).unwrap();
        let (mut a, mut b) = (begin(), begin());
        assert_eq!(a.state_hash(), b.state_hash(), "{game:?}");
        let mut crew = Crew::default();
        for tick in 0..600 {
            let orders = crew.think(&a);
            a.step(&orders);
            b.step(&orders);
            if tick == 300 {
                b = Match::from_bytes(&b.to_bytes(), &book).unwrap();
            }
        }
        assert_eq!(a.state_hash(), b.state_hash(), "{game:?} {}", path.display());
    }
}

//! Campaign maps whose scripts need real game queries.
use wusel_formats::{install, map::MapFile};
use std::sync::Arc;
use wusel_game::rules::Rules;

/// With either table of soldiers: missions have their own in Original, and that of all other matches in Wusel.
fn both_tables() -> Option<[Arc<Rules>; 2]> {
    let d = install::find()?;
    Some([false, true].map(|network| Arc::new(Rules::load(&d, network).unwrap())))
}

#[test]
fn dark07_nobody_loses_at_start() {
    both_tables().into_iter().flatten().for_each(dark07_nobody_loses_at_start_with);
}

fn dark07_nobody_loses_at_start_with(rules: Arc<Rules>) {
    let d = rules.game_dir.clone();
    let path = d.join("Map/Campaign/dark07.map");
    let Ok(map) = MapFile::open(&path) else {
        return;
    };
    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules).unwrap();
    for _ in 0..400 {
        g.step(&[]);
    }
    let lost: Vec<u8> = (1..=g.players.len() as u8)
        .filter(|&p| g.defeated(p))
        .collect();
    eprintln!("lost after 400 ticks: {lost:?}, winner {:?}", g.winner());
    assert!(lost.is_empty(), "{lost:?}");
}

/// dark10 is won by exploring (Game.IsAlmostAllLandExplored): not at the
/// start, but once player 1's fog shows the whole map as explored.
#[test]
fn dark10_won_by_exploring() {
    both_tables().into_iter().flatten().for_each(dark10_won_by_exploring_with);
}

fn dark10_won_by_exploring_with(rules: Arc<Rules>) {
    let d = rules.game_dir.clone();
    let path = d.join("Map/Campaign/dark10.map");
    let Ok(map) = MapFile::open(&path) else {
        return;
    };
    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules).unwrap();
    for _ in 0..600 {
        g.step(&[]);
    }
    assert!(g.explore.is_some(), "explore check not switched on");
    assert_eq!(g.winner(), None);
    for v in g.explore.as_mut().unwrap().shown.iter_mut() {
        *v = 3;
    }
    for _ in 0..600 {
        g.step(&[]);
    }
    let ex = g.explore.as_ref().unwrap().almost_all_explored(&g);
    let dk = g.explore.as_ref().unwrap().shown.iter().filter(|&&v| v > 3).count();
    eprintln!("dark cells {dk} of {}", g.world.cells());
    let st: Vec<_> = (1..=g.players.len() as u8).map(|p| (p, g.alliance(p), g.defeated(p))).collect();
    assert_eq!(g.winner(), Some(g.alliance(1)), "explored {ex} players {st:?} errors {:?}", g.script.errors);
}

/// maya02 lands Viking raiders by ship and sends them on a suicide mission
/// (AI.NewSquad CMD_SUICIDE_MISSION): they must head for player 1's towers.
#[test]
fn maya02_raiders_attack() {
    both_tables().into_iter().flatten().for_each(maya02_raiders_attack_with);
}

fn maya02_raiders_attack_with(rules: Arc<Rules>) {
    let d = rules.game_dir.clone();
    let path = d.join("Map/Campaign/maya02.map");
    let Ok(map) = MapFile::open(&path) else {
        return;
    };
    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules).unwrap();
    let mut first = None;
    let mut best = i32::MAX;
    let mut ship_seen = false;
    for _ in 0..14 * 60 * 35 {
        g.step(&[]);
        if std::env::var_os("TRACE").is_some() && g.tick % 20 == 0 {
            for e in g.entities.iter().filter(|e| e.owner == 2 && e.alive) {
                if let wusel_game::entity::Kind::Vehicle(v) = &e.kind {
                    if wusel_game::vehicle::is_ship(v.vtype) {
                        eprintln!("t{} ship {} at {:?}", g.tick, e.id, e.pos);
                    }
                }
            }
        }
        ship_seen |= !g.ai.script.ships.is_empty();
        let s = &g.ai.script.suicide;
        if first.is_none() && !s.is_empty() {
            first = Some((g.tick, s[0].members.len()));
        }
        if g.tick % 50 == 0 {
            for s in &g.ai.script.suicide {
                if std::env::var_os("TRACE").is_some() && g.tick % 200 == 0 {
                    let tp = g.entities.get(s.target).map(|e| (e.pos, e.owner));
                    let ms: Vec<_> = s.members.iter().filter_map(|m| g.entities.get(m.0).map(|e| e.pos)).collect();
                    eprintln!("t{} squad target {} {tp:?} members {ms:?}", g.tick, s.target);
                }
                for m in &s.members {
                    let Some(p) = g.entities.get(m.0).map(|e| e.pos) else { continue };
                    for (&id, _) in &g.mil.towers {
                        if let Some(t) = g.entities.get(id).filter(|e| e.owner == 1 && e.alive) {
                            best = best.min(t.pos.dist(p));
                        }
                    }
                }
            }
            // they are there
            if ship_seen && best <= 20 {
                break;
            }
        }
    }
    eprintln!("first squad {first:?}, closest approach {best}, ship order {ship_seen}");
    assert!(ship_seen, "no ship order");
    assert!(first.is_some(), "no suicide squad");
    assert!(best <= 20, "raiders never reached player 1 (closest {best})");
}

/// MD_settle1 starts landless with script foundation carts: founding a
/// settlement takes land and unloads pioneers and goods.
#[test]
fn md_settle1_foundation_cart() {
    use wusel_game::entity::Kind;
    let Some(d) = install::find() else { return };
    let rules = Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let path = d.join("Map/Campaign/MD_settle1.map");
    let Ok(map) = MapFile::open(&path) else {
        return;
    };
    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules).unwrap();
    for _ in 0..20 {
        g.step(&[]);
    }
    let carts: Vec<_> = g
        .entities
        .iter()
        .filter(|e| e.owner == 1 && e.alive && g.is_foundation_cart(e.id))
        .map(|e| e.id)
        .collect();
    assert!(!carts.is_empty(), "no foundation carts");
    let land = |g: &wusel_game::game::Game| g.world.owner.iter().filter(|&&o| o == 1).count();
    let visible_pioneers = |g: &wusel_game::game::Game| {
        g.entities
            .iter()
            .filter(|e| e.owner == 1 && e.alive)
            .filter(|e| matches!(&e.kind, Kind::Settler(s) if s.stype == 47 && s.visible))
            .count()
    };
    for &c in &carts {
        eprintln!("cart {c} at {:?} can found {}", g.entities.get(c).unwrap().pos, g.can_found(c));
    }
    let cart = *carts.iter().find(|&&c| g.can_found(c)).expect("no cart can found here");
    let (l0, p0) = (land(&g), visible_pioneers(&g));
    g.step(&[(1, wusel_game::game::Command::FoundSettlement { id: cart })]);
    g.step(&[]);
    let (l1, p1) = (land(&g), visible_pioneers(&g));
    eprintln!("land {l0} → {l1}, pioneers {p0} → {p1}, carts {}", carts.len());
    assert!(l1 >= l0 + 28, "land {l0} → {l1}");
    assert_eq!(p1, p0 + 10);
    assert!(!g.entities.get(cart).is_some_and(|e| e.alive), "cart still there");
    let stock = g.stock(1);
    assert!(stock[7] >= 9 && stock[32] >= 8 && stock[18] >= 2, "boards {} stones {} hammers {}", stock[7], stock[32], stock[18]);
}

/// No map of the game is decided, no player beaten and no script broken half
/// a minute after the start: every fourth of them, with `WUSEL_DEEP=1` all.
#[test]
fn no_map_ends_at_once() {
    both_tables().into_iter().flatten().for_each(no_map_ends_at_once_with);
}

fn no_map_ends_at_once_with(rules: Arc<Rules>) {
    let d = rules.game_dir.clone();
    let mut maps = Vec::new();
    for folder in ["Campaign", "Singleplayer", "Multiplayer", "Tutorial"] {
        let Some(at) = wusel_formats::text::find_ci(&d.join("Map"), folder) else { continue };
        let files = std::fs::read_dir(at).unwrap().flatten().map(|e| e.path());
        maps.extend(files.filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map"))));
    }
    maps.sort();
    if std::env::var_os("WUSEL_DEEP").is_none() {
        maps = maps.into_iter().step_by(4).collect();
    }
    let next = std::sync::atomic::AtomicUsize::new(0);
    let wrong = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get().min(8)) {
            s.spawn(|| {
                while let Some(path) = maps.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let Ok(map) = MapFile::open(path) else { continue };
                    let mut g = match wusel_game::game::Game::from_map_path(&map, path, rules.clone()) {
                        Ok(g) => g,
                        Err(e) => {
                            wrong.lock().unwrap().push(format!("{name}: {e:#}"));
                            continue;
                        }
                    };
                    for _ in 0..450 {
                        g.step(&[]);
                    }
                    let lost: Vec<u8> = (1..=g.players.len() as u8).filter(|&p| g.defeated(p)).collect();
                    if g.winner().is_some() || !lost.is_empty() || !g.script.errors.is_empty() {
                        let errors = &g.script.errors;
                        wrong.lock().unwrap().push(format!("{name}: winner {:?}, beaten {lost:?}, {errors:?}", g.winner()));
                    }
                }
            });
        }
    });
    let mut wrong = wrong.into_inner().unwrap();
    wrong.sort();
    assert!(wrong.is_empty(), "{} maps, wrong:\n{}", maps.len(), wrong.join("\n"));
}

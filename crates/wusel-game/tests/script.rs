//! Map scripts in the game: every shipped script runs without interpreter
//! errors, start resources of empty maps, campaign scripts over thousands
//! of ticks, determinism and snapshot resume.

use wusel_formats::{install, map::MapFile};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::script::{GameSetup, ScriptOutput, ScriptState};
use wusel_script::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

fn rules() -> Arc<wusel_game::rules::Rules> {
    static R: OnceLock<Arc<wusel_game::rules::Rules>> = OnceLock::new();
    R.get_or_init(|| {
        Arc::new(wusel_game::rules::Rules::load(&install::find().unwrap(), false).unwrap())
    })
    .clone()
}

fn open(rel: &str) -> Option<(MapFile, PathBuf)> {
    let d = install::find()?;
    let p = d.join(rel);
    Some((MapFile::open(&p).ok()?, p))
}

fn game(rel: &str) -> Option<Game> {
    let (m, p) = open(rel)?;
    Some(Game::from_map_path(&m, &p, rules()).unwrap())
}

fn run(g: &mut Game, ticks: u32) {
    for _ in 0..ticks {
        g.step(&[]);
    }
}

fn maps(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            maps(&p, out);
        } else if p
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("map") || e.eq_ignore_ascii_case("edm"))
        {
            out.push(p);
        }
    }
}

/// Errors the shipped data is known to produce.
fn known_error(e: &str) -> bool {
    e.contains("init_GetUserPosition")
}

/// The functions of the engine a script calls: every `Word.word(` in it that it does not write itself.
fn calls(script: &[u8]) -> std::collections::BTreeSet<String> {
    let text = String::from_utf8_lossy(script);
    // (without the comments)
    let text: String = text.lines().flat_map(|line| [line.split("--").next().unwrap_or(""), "\n"]).collect();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut found = std::collections::BTreeSet::new();
    for (at, _) in text.match_indices('.') {
        let table = text[..at].rsplit(|c| !word(c)).next().unwrap_or("");
        let name = text[at + 1..].split(|c| !word(c)).next().unwrap_or("");
        let called = text[at + 1 + name.len()..].trim_start().starts_with('(');
        let f = format!("{table}.{name}");
        if called && !name.is_empty() && table.starts_with(|c: char| c.is_ascii_uppercase()) && !text.contains(&format!("function {f}")) {
            found.insert(f);
        }
    }
    found
}

/// Every function that any map calls exists. Every fourth map, others than those of
/// `no_map_ends_at_once`, which looks for errors as well, and each that calls a function none of
/// them calls runs without errors; with `WUSEL_DEEP=1` all of them.
#[test]
fn all_map_scripts_run_without_errors() {
    let Some(d) = install::find() else {
        eprintln!("no game data; skipped");
        return;
    };
    let mut list = Vec::new();
    maps(&d.join("Map"), &mut list);
    let rules = rules();
    let called: Vec<_> = list
        .iter()
        .map(|p| {
            let map = MapFile::open(p).ok()?;
            GameSetup::for_map_path(&map, p, &rules.game_dir).script
        })
        .map(|script| calls(&script.unwrap_or_default()))
        .collect();
    let lua = ScriptState::new(GameSetup::default()).lua.unwrap();
    let missing = |f: &str| {
        let (table, name) = f.split_once('.').unwrap();
        !matches!(lua.get_field(&lua.get_global(table), name), Value::Host(_))
    };
    for (p, called) in list.iter().zip(&called) {
        let missing: Vec<_> = called.iter().filter(|f| missing(f)).collect();
        assert!(missing.is_empty(), "{} calls what does not exist: {missing:?}", p.display());
    }
    if std::env::var_os("WUSEL_DEEP").is_none() {
        let mut known: std::collections::BTreeSet<&String> = called.iter().skip(2).step_by(4).flatten().collect();
        let mut some = Vec::new();
        for (i, p) in list.iter().enumerate() {
            let new = called[i].iter().any(|f| !known.contains(f));
            known.extend(&called[i]);
            if i % 4 == 2 || new {
                some.push(p.clone());
            }
        }
        eprintln!("{} maps call {} functions", some.len(), known.len());
        list = some;
    }
    let ticks: u32 = std::env::var("WUSEL_SCRIPT_TICKS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(200);
    let queue = Mutex::new(list.clone());
    let failures = Mutex::new(Vec::new());
    let ran = Mutex::new((0usize, std::collections::BTreeSet::new()));
    let threads = std::thread::available_parallelism()
        .map_or(4, |n| n.get())
        .min(8);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let Some(p) = queue.lock().unwrap().pop() else {
                        break;
                    };
                    let Ok(m) = MapFile::open(&p) else { continue };
                    let setup = GameSetup::for_map_path(&m, &p, &rules.game_dir);
                    if setup.script.is_none() {
                        continue;
                    }
                    let name = setup.script_name.clone();
                    let mut g = match Game::from_map_with(&m, rules.clone(), setup) {
                        Ok(g) => g,
                        Err(e) => {
                            failures
                                .lock()
                                .unwrap()
                                .push(format!("{}: {e}", p.display()));
                            continue;
                        }
                    };
                    run(&mut g, ticks);
                    let errs: Vec<String> = g
                        .script
                        .errors
                        .iter()
                        .filter(|e| !known_error(e))
                        .cloned()
                        .collect();
                    if !errs.is_empty() {
                        failures.lock().unwrap().push(format!(
                            "{} ({name}):\n  {}",
                            p.display(),
                            errs.join("\n  ")
                        ));
                    }
                    let mut r = ran.lock().unwrap();
                    r.0 += 1;
                    r.1.insert(name.to_ascii_lowercase());
                }
            });
        }
    });
    let (count, names) = ran.into_inner().unwrap();
    eprintln!(
        "ran {count} map scripts ({} distinct) for {ticks} ticks",
        names.len()
    );
    // Every external script file belongs to a map that ran it.
    let mut scripts = Vec::new();
    fn txt(dir: &Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                txt(&p, out);
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt")) {
                out.push(p);
            }
        }
    }
    txt(&d.join("Script"), &mut scripts);
    let script_root = d.join("Script");
    let unused: Vec<String> = scripts
        .iter()
        .filter(|p| !p.to_string_lossy().contains("Internal"))
        .map(|p| {
            format!(
                "script/{}",
                p.strip_prefix(&script_root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/")
            )
            .to_ascii_lowercase()
        })
        .filter(|n| !names.contains(n))
        .collect();
    eprintln!("script files without a map: {unused:?}");
    assert!(count > if std::env::var_os("WUSEL_DEEP").is_some() { 200 } else { 40 }, "only {count} scripts ran");
    let f = failures.into_inner().unwrap();
    assert!(
        f.is_empty(),
        "{} maps with script errors:\n{}",
        f.len(),
        f.join("\n")
    );
}

#[test]
fn start_resources_on_empty_multiplayer_map() {
    let Some(mut g) = game("Map/Multiplayer/4 Isles.map") else {
        return;
    };
    assert!(g.script.errors.is_empty(), "{:?}", g.script.errors);
    let n = g.players.len() as u8;
    assert!(n >= 2);
    for p in 1..=n {
        let towers = g
            .entities
            .iter()
            .filter(|e| {
                e.owner == p
                    && matches!(&e.kind, Kind::Building(b) if b.btype == 46 && b.site.is_none())
            })
            .count();
        let settlers = g
            .entities
            .iter()
            .filter(|e| e.owner == p && matches!(e.kind, Kind::Settler(_)))
            .count();
        let stock = g.stock(p);
        let boards = stock[7];
        let stone = stock[32];
        eprintln!(
            "player {p}: tribe {} towers {towers} settlers {settlers} boards {boards} stone {stone}",
            g.tribe_of(p)
        );
        assert_eq!(towers, 1, "player {p} tower");
        assert!(settlers >= 30, "player {p} settlers {settlers}");
        assert!(boards >= 10 && stone >= 10, "player {p} goods");
        // The tower claimed land around the start position.
        let s = g.players[p as usize - 1].start;
        assert_eq!(g.world.owner_at(s), p);
    }
    // The economy runs on it.
    run(&mut g, 2000);
    assert!(
        g.winner().is_none(),
        "nobody should win early: {:?}",
        g.winner()
    );
    assert!(g.script.errors.is_empty(), "{:?}", g.script.errors);
}

#[test]
fn start_resources_levels_differ() {
    let Some((m, _)) = open("Map/Multiplayer/4 Isles.map") else {
        return;
    };
    let count = |level: u8| {
        let mut s = GameSetup::from_map(&m);
        s.start_resources = level;
        let g = Game::from_map_with(&m, rules(), s).unwrap();
        g.entities
            .iter()
            .filter(|e| e.owner == 1 && matches!(e.kind, Kind::Settler(_)))
            .count()
    };
    let (few, medium, many) = (count(1), count(2), count(3));
    eprintln!("settlers few {few} medium {medium} many {many}");
    assert!(few < medium && medium < many);
}

#[test]
fn top_level_runs_twice() {
    // zz_test_magie: four top-level `Magic.IncreaseMana(p, 1000)` → 2000 each.
    let Some(g) = game("Map/Singleplayer/zz_test_magie.map") else {
        return;
    };
    let src =
        String::from_utf8_lossy(g.script.setup.script.as_deref().unwrap_or_default()).to_string();
    if !src.contains("IncreaseMana") {
        eprintln!("unexpected script: {src}");
        return;
    }
    let (m, p) = open("Map/Singleplayer/zz_test_magie.map").unwrap();
    let mut setup = GameSetup::for_map_path(&m, &p, &rules().game_dir);
    setup.script = None;
    let base = Game::from_map_with(&m, rules(), setup).unwrap();
    assert_eq!(g.players[0].mana - base.players[0].mana, 2000);
}

#[test]
fn campaign_script_runs_for_thousands_of_ticks() {
    let Some(mut g) = game("Map/Campaign/MCD2_trojan4.map") else {
        return;
    };
    assert!(g.script.setup.campaign);
    assert!(
        g.script
            .setup
            .script_name
            .to_ascii_lowercase()
            .contains("mcd2_trojan4")
    );
    let registered = g.script.lua.as_ref().unwrap().registry.len();
    assert!(registered > 0, "register_functions registered nothing");
    run(&mut g, 4000);
    let errs: Vec<_> = g.script.errors.iter().filter(|e| !known_error(e)).collect();
    assert!(errs.is_empty(), "{errs:?}");
    let texts = g
        .script
        .outbox
        .iter()
        .filter(|o| matches!(o, ScriptOutput::Text { .. }))
        .count();
    eprintln!(
        "MCD2_trojan4: {registered} functions, {} outputs ({texts} texts), winner {:?}",
        g.script.outbox.len(),
        g.winner()
    );
}

#[test]
fn deterministic_and_snapshot_resumable() {
    let Some(mut a) =
        game("Map/Campaign/MCD2_trojan4.map").or_else(|| game("Map/Campaign/roman01.map"))
    else {
        return;
    };
    let mut b = a.clone();
    run(&mut a, 600);
    run(&mut b, 300);
    // Snapshot b mid-way (as a resync/savegame would) and continue.
    let bytes = bincode::serialize(&b).unwrap();
    let mut c: Game = bincode::deserialize(&bytes).unwrap();
    c.rebuild_derived(rules());
    run(&mut b, 300);
    run(&mut c, 300);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.state_hash(), c.state_hash());
    assert_eq!(a.rng.calls, c.rng.calls);
}

#[test]
fn default_victory_on_map_without_script() {
    // Two players, no script: nobody loses while both have their tower.
    let Some(mut g) = game("Map/Multiplayer/4 Isles.map") else {
        return;
    };
    // the map's computer slot would build more towers: play it as a human
    g.set_ai(2, 0);
    run(&mut g, 400);
    assert!(!g.defeated(1) && !g.defeated(2));
    // Remove player 2's tower: the default check marks it lost and team 1 wins.
    let tower = g
        .entities
        .iter()
        .find(|e| e.owner == 2 && matches!(&e.kind, Kind::Building(b) if b.btype == 46))
        .map(|e| e.id)
        .unwrap();
    g.demolish(tower, false);
    run(&mut g, 40);
    assert!(g.defeated(2));
    assert_eq!(g.winner(), Some(g.alliance(1)));
    assert!(
        g.script
            .outbox
            .iter()
            .any(|o| matches!(o, ScriptOutput::PlayerLost(2)))
    );
}

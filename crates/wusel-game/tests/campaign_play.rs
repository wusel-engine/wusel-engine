//! Campaign play-through (ignored): every campaign mission is started like
//! the client does, the human seat (player 1) is handed to the computer
//! (level 2), and the game runs until a team has won or WUSEL_PLAY_TICKS
//! (default 14 ticks/s × 90 min). Reports per map: outcome, tick, script
//! errors, panics. WUSEL_PLAY_FILTER picks maps by substring.
//! WUSEL_PLAY_MODE=conquer|lose: after the AI phase, every military building
//! (towers, castle, dark temple/fortress) of the enemies (conquer) or of
//! player 1 (lose) is destroyed, repeatedly for up to 5 minutes, to check
//! that the mission script ends the game the right way.
//! `cargo test --release -p wusel-game --test all campaign_play:: -- --ignored --nocapture`
use wusel_formats::{install, map::MapFile};
use std::sync::{Arc, Mutex};

#[test]
#[ignore]
fn campaigns_play_through() {
    let Some(d) = install::find() else { return };
    // WUSEL_PLAY_MODERN=1: with the soldiers that missions have in Wusel
    let modern = std::env::var_os("WUSEL_PLAY_MODERN").is_some();
    let rules = Arc::new(wusel_game::rules::Rules::load(&d, modern).unwrap());
    let ticks: u32 = std::env::var("WUSEL_PLAY_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(14 * 60 * 90);
    let mode = std::env::var("WUSEL_PLAY_MODE").unwrap_or_default();
    let only = std::env::var("WUSEL_PLAY_FILTER").unwrap_or_default();
    let mut maps: Vec<_> = std::fs::read_dir(d.join("Map/Campaign"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")))
        .filter(|p| p.to_string_lossy().contains(&only))
        .collect();
    maps.sort();
    maps.reverse();
    let queue = Mutex::new(maps);
    let lines = Mutex::new(Vec::new());
    // WUSEL_PLAY_THREADS: so many maps at once, for whoever needs the machine for something else, too
    let asked = std::env::var("WUSEL_PLAY_THREADS").ok().and_then(|v| v.parse().ok());
    let n = asked.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |n| n.get()));
    std::panic::set_hook(Box::new(|i| {
        eprintln!("panic: {i}");
    }));
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| loop {
                let Some(path) = queue.lock().unwrap().pop() else { break };
                let name = path.file_stem().unwrap().to_string_lossy().to_string();
                let rules = rules.clone();
                let t0 = std::time::Instant::now();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let map = MapFile::open(&path).map_err(|e| format!("open: {e}"))?;
                    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules)
                        .map_err(|e| format!("start: {e}"))?;
                    g.set_ai(1, 2);
                    let mut end = None;
                    let trace: u32 = std::env::var("WUSEL_PLAY_TRACE")
                        .ok()
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                    for _ in 0..ticks {
                        if trace > 0 && g.tick % trace == 0 {
                            eprintln!("{name} t{}: {}", g.tick, summary(&g, 1));
                        }
                        g.step(&[]);
                        if g.winner().is_some() || g.defeated(1) {
                            end = Some(g.tick);
                            break;
                        }
                    }
                    if end.is_none() && !mode.is_empty() {
                        let lose = mode == "lose";
                        for i in 0..14 * 60 * 5 {
                            if i % 14 == 0 {
                                let a1 = g.alliance(1);
                                let ids: Vec<_> = g
                                    .entities
                                    .iter()
                                    .filter(|e| {
                                        e.alive
                                            && e.owner != 0
                                            && (if lose { e.owner == 1 } else { g.alliance(e.owner) != a1 })
                                            && matches!(&e.kind,
                                                wusel_game::entity::Kind::Building(b)
                                                    if matches!(b.btype, 46 | 47 | 48 | 50 | 51)
                                                        || g.is_military_type(e.tribe, b.btype))
                                    })
                                    .map(|e| e.id)
                                    .collect();
                                for id in ids {
                                    g.kill_entity(id, if lose { 2 } else { 1 });
                                }
                            }
                            g.step(&[]);
                            if g.winner().is_some() || g.defeated(1) {
                                end = Some(g.tick);
                                break;
                            }
                        }
                    }
                    let outcome = match (g.winner(), g.defeated(1)) {
                        (Some(1), _) => "WON".to_string(),
                        (Some(t), _) => format!("lost (team {t} won)"),
                        (None, true) => "lost (defeated)".to_string(),
                        _ => "open".to_string(),
                    };
                    let errs = &g.script.errors;
                    Ok::<_, String>(format!(
                        "{outcome:<22} tick {:>6}  towers {:>3}  errors {}{}",
                        end.unwrap_or(g.tick),
                        g.occupied_towers(1),
                        errs.len(),
                        errs.first().map(|e| format!(": {e}")).unwrap_or_default()
                    ))
                }));
                let line = match r {
                    Ok(Ok(l)) => l,
                    Ok(Err(e)) => format!("FAIL {e}"),
                    Err(p) => format!(
                        "PANIC {}",
                        p.downcast_ref::<String>()
                            .cloned()
                            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_default()
                    ),
                };
                let line = format!("{name:<16} {line}  ({:.0}s)", t0.elapsed().as_secs_f32());
                eprintln!("{line}");
                lines.lock().unwrap().push(line);
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    eprintln!("\n{}", lines.join("\n"));
    assert!(!lines.iter().any(|l| l.contains("PANIC")), "panics");
}

/// Player summary for WUSEL_PLAY_TRACE: land, buildings by type, sites,
/// settlers; vehicles as 1000 + type.
fn summary(g: &wusel_game::game::Game, p: u8) -> String {
    use wusel_game::entity::Kind;
    let mut b = std::collections::BTreeMap::new();
    let (mut sites, mut settlers) = (0, 0);
    for e in g.entities.iter().filter(|e| e.owner == p && e.alive) {
        match &e.kind {
            Kind::Building(x) if x.site.is_some() => sites += 1,
            Kind::Building(x) => *b.entry(x.btype).or_insert(0) += 1,
            Kind::Settler(_) => settlers += 1,
            Kind::Vehicle(v) => *b.entry(1000 + v.vtype as u16).or_insert(0) += 1,
            _ => {}
        }
    }
    let land = g.world.owner.iter().filter(|&&o| o == p).count();
    format!("land {land} sites {sites} settlers {settlers} built {b:?}")
}

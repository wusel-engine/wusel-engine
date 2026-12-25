//! Robustness sweep (ignored): every map under Map/ is started like the
//! client does (scripts, start resources, computer players) and run for
//! WUSEL_SWEEP_TICKS ticks (default 3000) on all cores; panics are reported
//! per map. `cargo test --release -p wusel-game --test all sweep:: -- --ignored --nocapture`
use wusel_formats::{install, map::MapFile};
use std::sync::{Arc, Mutex};

#[test]
#[ignore]
fn all_maps_run() {
    let Some(d) = install::find() else { return };
    let rules = Arc::new(wusel_game::rules::Rules::load(&d, false).unwrap());
    let ticks: u32 = std::env::var("WUSEL_SWEEP_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let mut maps = Vec::new();
    fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("map")) {
                out.push(p);
            }
        }
    }
    walk(&d.join("Map"), &mut maps);
    maps.sort();
    let only = std::env::var("WUSEL_SWEEP_FILTER").unwrap_or_default();
    maps.retain(|m| m.to_string_lossy().contains(&only));
    let queue = Mutex::new(maps.clone());
    let failures = Mutex::new(Vec::new());
    let slowest = Mutex::new(Vec::new());
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::panic::set_hook(Box::new(|_| {}));
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| loop {
                let Some(path) = queue.lock().unwrap().pop() else { break };
                let name = path.strip_prefix(&d).unwrap_or(&path).display().to_string();
                let rules = rules.clone();
                let t0 = std::time::Instant::now();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let map = MapFile::open(&path).map_err(|e| format!("open: {e}"))?;
                    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules)
                        .map_err(|e| format!("start: {e}"))?;
                    if std::env::var_os("WUSEL_SWEEP_PROF").is_some() {
                        g.prof = Some(Default::default());
                        wusel_game::path::STATS_ON.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    let mut worst = (std::time::Duration::ZERO, 0);
                    for _ in 0..ticks {
                        let t = std::time::Instant::now();
                        g.step(&[]);
                        worst = worst.max((t.elapsed(), g.tick));
                    }
                    if let Some(p) = &g.prof {
                        let line: Vec<String> = wusel_game::game::PROF_PHASES
                            .iter()
                            .zip(p.iter())
                            .map(|(n, d)| format!("{n} {:.1}s", d.as_secs_f64()))
                            .collect();
                        eprintln!("prof {name}: {}", line.join(", "));
                        let st: Vec<u64> = wusel_game::path::STATS
                            .iter()
                            .map(|a| a.load(std::sync::atomic::Ordering::Relaxed))
                            .collect();
                        eprintln!(
                            "paths: fine {:.1}s {} calls {} misses; coarse {:.1}s {} calls {} misses",
                            st[0] as f64 / 1e9, st[1], st[2], st[3] as f64 / 1e9, st[4], st[5]
                        );
                        let mut v: Vec<_> = wusel_game::path::BY_LABEL.lock().unwrap().clone().into_iter().collect();
                        v.sort_by_key(|x| std::cmp::Reverse(x.1 .0));
                        for (l, (ns, miss)) in v.iter().take(8) {
                            eprintln!("  fine paths of {l}: {:.1}s, {miss} misses", *ns as f64 / 1e9);
                        }
                    }
                    Ok::<_, String>(worst)
                }));
                let dt = t0.elapsed();
                match r {
                    Ok(Ok(w)) => slowest.lock().unwrap().push((dt, name.clone(), w)),
                    Ok(Err(e)) => failures.lock().unwrap().push(format!("{name}: {e}")),
                    Err(p) => {
                        let msg = p
                            .downcast_ref::<String>()
                            .cloned()
                            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                            .unwrap_or_default();
                        failures.lock().unwrap().push(format!("{name}: PANIC {msg}"));
                    }
                }
            });
        }
    });
    let _ = std::panic::take_hook();
    let mut sl = slowest.into_inner().unwrap();
    sl.sort();
    for (dt, n, w) in sl.iter().rev().take(5) {
        eprintln!(
            "slow: {n} {dt:?} ({:.2} ms/tick, worst {:?} at tick {})",
            dt.as_secs_f64() * 1000.0 / ticks as f64,
            w.0,
            w.1
        );
    }
    sl.sort_by_key(|x| x.2.0);
    for (_, n, w) in sl.iter().rev().take(5) {
        eprintln!("worst tick: {n} {:?} at tick {}", w.0, w.1);
    }
    let f = failures.into_inner().unwrap();
    eprintln!(
        "{} maps, {} ticks each, {} failures",
        maps.len(),
        ticks,
        f.len()
    );
    for l in &f {
        eprintln!("FAIL {l}");
    }
    assert!(f.is_empty());
}

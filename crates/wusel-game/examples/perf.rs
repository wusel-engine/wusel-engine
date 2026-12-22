//! Simulation speed of a map with a computer player on every seat:
//! `perf <map> [ticks] [level]` prints ms/tick per 1000-tick window and the
//! phase profile (`Game::prof`). Full speed (1x) leaves `MS_PER_TICK` (71 ms)
//! per tick for simulation and rendering together.
use std::time::{Duration, Instant};
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let path = std::path::PathBuf::from(&a[1]);
    let map = wusel_formats::map::MapFile::open(&path)?;
    let data = wusel_formats::install::find().unwrap();
    let rules = std::sync::Arc::new(wusel_game::rules::Rules::load(&data, false)?);
    let mut g = wusel_game::game::Game::from_map_path(&map, &path, rules)?;
    let ticks: u32 = a.get(2).map(|s| s.parse().unwrap()).unwrap_or(10_000);
    let level: u8 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(2);
    let n = g.players.len() as u8;
    for p in 1..=n {
        g.set_ai(p, level);
    }
    println!("{}: size {}×{} players {}", path.display(), g.world.w, g.world.h, n);
    g.prof = Some(Default::default());
    let (mut win, mut worst) = (Duration::ZERO, (Duration::ZERO, 0));
    let t0 = Instant::now();
    for t in 1..=ticks {
        let s = Instant::now();
        g.step(&[]);
        let d = s.elapsed();
        win += d;
        worst = worst.max((d, g.tick));
        if t % 1000 == 0 {
            let p = g.prof.as_ref().unwrap();
            let mut ph: Vec<_> = wusel_game::game::PROF_PHASES.iter().zip(p.iter()).collect();
            ph.sort_by_key(|x| std::cmp::Reverse(*x.1));
            let top: Vec<String> = ph
                .iter()
                .take(4)
                .map(|(n, d)| format!("{n} {:.2}", d.as_secs_f64() * 1000.0 / 1000.0))
                .collect();
            println!(
                "t{t}: {:.2} ms/tick (worst {:.1} ms at {}), ents {} vehicles {}; ms/tick by phase: {}",
                win.as_secs_f64(),
                worst.0.as_secs_f64() * 1000.0,
                worst.1,
                g.entities.iter().filter(|e| e.alive).count(),
                g.veh.ids.len(),
                top.join(", ")
            );
            g.prof = Some(Default::default());
            win = Duration::ZERO;
            worst = (Duration::ZERO, 0);
        }
    }
    println!("total {:.1} s, {:.2} ms/tick", t0.elapsed().as_secs_f64(), t0.elapsed().as_secs_f64() * 1000.0 / ticks as f64);
    Ok(())
}

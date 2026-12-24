//! Simulation speed of a map with a computer player on every seat:
//! `perf <map> [ticks] [level]` prints ms/tick per 1000-tick window and the
//! phase profile (`Game::prof`). Full speed (1x) leaves `MS_PER_TICK` (71 ms)
//! per tick for simulation and rendering together.
//!
//! `perf <map> <ticks> 0 <settlers> [carriers|walk|war]`: no computer players, but that many
//! settlers more on the map: carriers without work, soldiers who walk to and fro, or soldiers
//! who all walk to the next player's start.
use std::time::{Duration, Instant};
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::grid::Pos;

/// Time this thread has computed; where that is not known, the time that went by.
fn computed(since: Instant) -> Duration {
    let ns = std::fs::read_to_string("/proc/thread-self/schedstat").ok().and_then(|s| s.split(' ').next()?.parse().ok());
    ns.map_or_else(|| since.elapsed(), Duration::from_nanos)
}

/// The settlers that are added, by player.
fn crowd(g: &mut Game, settlers: usize, soldiers: bool) -> Vec<Vec<Id>> {
    let players = g.players.len();
    let mut all = vec![Vec::new(); players];
    let cells = (0..g.world.h).flat_map(|y| (0..g.world.w).map(move |x| Pos::new(x, y)));
    let mut free: Vec<Pos> = cells.filter(|&p| g.world.free(p)).collect();
    for (p, own) in all.iter_mut().enumerate() {
        let start = g.players[p].start;
        free.sort_by_key(|c| std::cmp::Reverse(c.dist(start)));
        for n in 0..settlers / players {
            let Some(at) = free.pop() else { break };
            // swordsmen and bowmen of all three levels
            let kind = if soldiers { 29 + (n % 6) as u16 } else { 1 };
            own.extend(g.spawn_settler(p as u8 + 1, kind, at));
        }
    }
    all
}

/// The orders of this tick for the crowd: every 400 ticks somewhere else, a hundred at once.
fn orders(g: &Game, crowd: &[Vec<Id>], war: bool) -> Vec<(u8, Command)> {
    if g.tick % 400 != 1 || war && g.tick > 1 {
        return Vec::new();
    }
    let mut all = Vec::new();
    for (p, own) in crowd.iter().enumerate() {
        let own_start = g.players[p].start;
        let next = g.players[(p + 1) % crowd.len()].start;
        let side = if g.tick / 400 % 2 == 0 { 30 } else { -30 };
        for (n, ids) in own.chunks(100).enumerate() {
            let around = own_start.offset(side, (n as i32 % 9 - 4) * 8);
            let (player, to) = (p as u8 + 1, if war { next } else { around });
            all.push((player, Command::MoveUnits { player, ids: ids.to_vec(), to, flags: 0 }));
        }
    }
    all
}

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
    println!("{}: size {}×{} players {}", path.display(), g.world.w, g.world.h, n);
    let settlers: usize = a.get(4).map(|s| s.parse().unwrap()).unwrap_or(0);
    let what = a.get(5).map_or("carriers", |s| s.as_str());
    for p in (1..=n).filter(|_| settlers == 0) {
        g.set_ai(p, level);
    }
    let crowd = crowd(&mut g, settlers, what != "carriers");
    if settlers > 0 {
        println!("{} {what} more", crowd.iter().map(Vec::len).sum::<usize>());
    }
    g.prof = Some(Default::default());
    let (mut win, mut worst) = (Duration::ZERO, (Duration::ZERO, 0));
    let t0 = Instant::now();
    let before = computed(t0);
    for t in 1..=ticks {
        let orders = if what == "carriers" { Vec::new() } else { orders(&g, &crowd, what == "war") };
        let s = Instant::now();
        g.step(&orders);
        let d = s.elapsed();
        win += d;
        worst = worst.max((d, g.tick));
        if t % 1000 == 0 || t == ticks {
            let in_window = f64::from((t - 1) % 1000 + 1);
            let p = g.prof.as_ref().unwrap();
            let mut ph: Vec<_> = wusel_game::game::PROF_PHASES.iter().zip(p.iter()).collect();
            ph.sort_by_key(|x| std::cmp::Reverse(*x.1));
            let top: Vec<String> = ph
                .iter()
                .take(4)
                .map(|(n, d)| format!("{n} {:.2}", d.as_secs_f64() * 1000.0 / in_window))
                .collect();
            println!(
                "t{t}: {:.2} ms/tick (worst {:.1} ms at {}), ents {} vehicles {}; ms/tick by phase: {}",
                win.as_secs_f64() * 1000.0 / in_window,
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
    let own = (computed(t0) - before).as_secs_f64();
    println!("total {:.1} s, {:.2} ms/tick; computed {:.2} ms/tick", t0.elapsed().as_secs_f64(), t0.elapsed().as_secs_f64() * 1000.0 / ticks as f64, own * 1000.0 / ticks as f64);
    Ok(())
}

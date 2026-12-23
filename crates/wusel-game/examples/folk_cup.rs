//! Every tribe against every other one: `folk_cup [tribes, or all] [maps] [first map] [minutes] [level] [goods 1-3]
//! [at once]` lets computer players play each pair on random mirrored maps, each map once more with
//! changed sides, and prints who wins how often. Two lists of tribes with a colon between them (`5:0,1,2,4`)
//! play only each other. A match nobody has won when the time is up goes to whoever has more land and soldiers.
//!
//! To see one pair in detail, use the example `folk`.
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use wusel_game::entity::Kind;
use wusel_game::game::Game;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

const NAMES: [&str; 9] = ["Romans", "Vikings", "Mayans", "Dark", "Trojans", "Egyptians", "Asians", "Amazons", "Romans3"];

struct Terms {
    minutes: u32,
    level: u8,
    goods: u8,
}

/// Which of both wins, after how many minutes if before the end, and the first one's part of all that both have, in percent.
fn play(rules: &Arc<Rules>, t: &Terms, tribes: [u8; 2], seed: u32) -> (usize, Option<u32>, i64) {
    let p = Params { seed, size: 256, players: 2, mirror: 1, ..Params::default() };
    let map = map_for_path(std::path::Path::new(&name_of(&p))).expect("a random map");
    let mut setup = GameSetup::from_map(&map);
    setup.start_resources = t.goods;
    for (n, s) in setup.slots.iter_mut().enumerate() {
        *s = if n < 2 { Slot { team: n as u8 + 1, kind: 3 } } else { Slot { team: 0, kind: 0 } };
    }
    setup.tribes = tribes.to_vec();
    setup.tribes.resize(setup.slots.len(), 0);
    let mut g = Game::from_map_with(&map, rules.clone(), setup).expect("a match");
    (g.tweaks.sturdy_computers, g.tweaks.make_way) = (true, true);
    g.set_ai(1, t.level);
    g.set_ai(2, t.level);
    for minute in 1..=t.minutes {
        (0..60_000 / 71).for_each(|_| g.step(&[]));
        match (g.loss_rule(1), g.loss_rule(2)) {
            (true, false) => return (1, Some(minute), 0),
            (false, true) => return (0, Some(minute), 100),
            _ => {}
        }
    }
    let [a, b] = [1, 2].map(|p| worth(&g, p));
    (usize::from(b > a), None, a * 100 / (a + b).max(1))
}

/// Land and soldiers, as in the example `folk`.
fn worth(g: &Game, p: u8) -> i64 {
    let land = g.world.owner.iter().filter(|&&o| o == p).count() as i64;
    let soldiers = g.entities.iter().filter(|e| e.alive && e.owner == p).map(|e| match &e.kind {
        Kind::Settler(s) if (2..=5).contains(&wusel_game::military::warrior_type(s.stype)) => i64::from(wusel_game::ai::mil::weight(s.stype)),
        _ => 0,
    });
    land / 40 + soldiers.sum::<i64>()
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize, usual: u32| args.get(i).map_or(usual, |s| s.parse().expect("a number"));
    let list = |s: &str| -> Vec<u8> {
        if s == "all" { vec![0, 1, 2, 4, 5, 6, 7, 8] } else { s.split(',').map(|t| t.parse().expect("a tribe")).collect() }
    };
    let who = args.get(1).map_or("all", String::as_str);
    let pairs: Vec<[u8; 2]> = match who.split_once(':') {
        Some((a, b)) => list(a).iter().flat_map(|&a| list(b).into_iter().filter(move |&b| b != a).map(move |b| [a, b])).collect(),
        None => {
            let all = list(who);
            all.iter().enumerate().flat_map(|(i, &a)| all[i + 1..].iter().map(move |&b| [a, b])).collect()
        }
    };
    let (maps, first) = (number(2, 1), number(3, 1));
    let terms = Terms { minutes: number(4, 90), level: number(5, 2) as u8, goods: number(6, 3) as u8 };
    let rules = Arc::new(Rules::load(&wusel_formats::install::find().expect("no files of Settlers IV"), false)?);
    let matches: Vec<([u8; 2], u32)> = (first..first + maps)
        .flat_map(|seed| pairs.iter().flat_map(move |&[a, b]| [([a, b], seed), ([b, a], seed)]))
        .collect();
    let next = AtomicUsize::new(0);
    // wins of the first number against the second, and its part of what both have
    let table = Mutex::new([[(0u32, 0u32, 0i64); 9]; 9]);
    std::thread::scope(|s| {
        for _ in 0..number(7, 3) {
            s.spawn(|| {
                while let Some(&(tribes, seed)) = matches.get(next.fetch_add(1, Relaxed)) {
                    let (winner, minute, part) = play(&rules, &terms, tribes, seed);
                    let how = minute.map_or(format!("has more: {part}:{}", 100 - part), |m| format!("after {m} min"));
                    println!("map {seed}, {} : {}: {} {how}", NAMES[tribes[0] as usize], NAMES[tribes[1] as usize], NAMES[tribes[winner] as usize]);
                    let mut t = table.lock().expect("nobody fails");
                    for (me, part) in [(0, part), (1, 100 - part)] {
                        let cell = &mut t[tribes[me] as usize][tribes[1 - me] as usize];
                        *cell = (cell.0 + 1, cell.1 + u32::from(winner == me), cell.2 + part);
                    }
                }
            });
        }
    });
    let table = table.into_inner()?;
    let shown: Vec<usize> = (0..9).filter(|&a| table[a].iter().any(|c| c.0 > 0)).collect();
    print!("{:10}", "won %");
    shown.iter().for_each(|&b| print!("{:>10}", NAMES[b]));
    println!("{:>10}{:>10}{:>10}", "all", "part %", "matches");
    for &a in &shown {
        print!("{:10}", NAMES[a]);
        for &b in &shown {
            let (n, won, _) = table[a][b];
            if n == 0 { print!("{:>10}", "-") } else { print!("{:>10}", won * 100 / n) }
        }
        let sum = table[a].iter().fold((0, 0, 0), |s, c| (s.0 + c.0, s.1 + c.1, s.2 + c.2));
        println!("{:>10}{:>10}{:>10}", sum.1 * 100 / sum.0.max(1), sum.2 / i64::from(sum.0.max(1)), sum.0);
    }
    Ok(())
}

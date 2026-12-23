//! Every tribe against every other one: `folk_cup [tribes, or all] [maps] [first map] [minutes] [level] [goods 1-3]
//! [at once]` lets computer players play each pair on so many maps, each map once more with changed sides,
//! and prints who wins how often. The maps are those for two players that come with the game; from number
//! 100 on they are random mirrored ones (where stones are often rare, and computer players get stuck). Two
//! lists of tribes with a colon between them (`5:0,1,2,4`) play only each other. A match nobody has won
//! when the time is up goes to whoever has more land and soldiers.
//!
//! `WUSEL_NUMBERS`: a file with numbers to try, a line for each: `5/sawmill.cost.stone 3` (tribe,
//! name as in `numbers.txt`, value).
//!
//! To see one pair in detail, use the example `folk`.
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use wusel_formats::map::MapFile;
use wusel_game::entity::Kind;
use wusel_game::folk;
use wusel_game::game::Game;
use wusel_game::randmap::{Params, map_for_path, name_of};
use wusel_game::rules::Rules;
use wusel_game::script::{GameSetup, Slot};

/// Two players, no islands, and everybody chooses his tribe.
const MAPS: [&str; 7] = ["Rush Puppy", "Borderline", "Keep Smiling", "Barretar", "Dollar", "Omega", "Countdown"];
const NAMES: [&str; 9] = ["Romans", "Vikings", "Mayans", "Dark", "Trojans", "Egyptians", "Asians", "Amazons", "Romans3"];

struct Terms {
    minutes: u32,
    level: u8,
    goods: u8,
}

/// How a match went.
struct End {
    winner: usize,
    /// If it was won before the time was up.
    minute: Option<u32>,
    /// Of all that both have at the end, in percent.
    parts: [i64; 2],
    /// Drink made, mana from the temples, soldiers trained.
    done: [[i64; 3]; 2],
}

fn map_of(number: u32) -> MapFile {
    if let Some(name) = MAPS.get(number as usize) {
        let file = wusel_formats::install::find().expect("no files of Settlers IV").join("Map").join("Multiplayer").join(format!("{name}.map"));
        return MapFile::open(&wusel_formats::install::resolve(&file)).expect("a map of the game");
    }
    let p = Params { seed: number, size: 256, players: 2, mirror: 1, ..Params::default() };
    map_for_path(std::path::Path::new(&name_of(&p))).expect("a random map")
}

fn play(rules: &Arc<Rules>, t: &Terms, tribes: [u8; 2], number: u32) -> End {
    let map = map_of(number);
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
    assert_eq!([1, 2].map(|p| g.tribe_of(p)), tribes, "map {number} has tribes of its own");
    let mut minute = None;
    for m in 1..=t.minutes {
        (0..60_000 / 71).for_each(|_| g.step(&[]));
        if g.loss_rule(1) != g.loss_rule(2) {
            minute = Some(m);
            break;
        }
    }
    let done = [1, 2].map(|p: u8| {
        let ps = &g.players[usize::from(p) - 1];
        let drink = match g.tribe_of(p) {
            0 => 37,
            1 => 23,
            2 => 35,
            4 => 41,
            t => folk::get(t).map_or(0, |f| f.drink),
        };
        let soldiers = g.mil.players.get(usize::from(p) - 1).map_or(0, |m| m.soldiers_produced);
        [i64::from(ps.produced[usize::from(drink)]), i64::from(ps.mana_total), i64::from(soldiers)]
    });
    let [a, b] = [1, 2].map(|p| worth(&g, p));
    let first = match minute {
        Some(_) => if g.loss_rule(1) { 0 } else { 100 },
        None => a * 100 / (a + b).max(1),
    };
    End { winner: usize::from(first < 50), minute, parts: [first, 100 - first], done }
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
    let (maps, first) = (number(2, MAPS.len() as u32), number(3, 0));
    let terms = Terms { minutes: number(4, 90), level: number(5, 2) as u8, goods: number(6, 3) as u8 };
    let rules = Rules::load(&wusel_formats::install::find().expect("no files of Settlers IV"), false)?;
    let mut changes = wusel_stats::Changes::default();
    if let Ok(file) = std::env::var("WUSEL_NUMBERS") {
        let known = wusel_game::numbers::stats(&rules);
        for line in std::fs::read_to_string(file)?.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let (key, value) = line.split_once(' ').expect("a name and a number");
            let (tribe, name) = key.split_once('/').expect("tribe/name");
            assert!(known.iter().any(|s| s.name == name && s.tribe.map(|t| t.to_string()).as_deref() == Some(tribe)), "no number {key}");
            changes.0.insert(key.into(), value.trim().parse()?);
        }
    }
    let rules = Arc::new(rules.with_changes(&changes));
    let matches: Vec<([u8; 2], u32)> = (first..first + maps)
        .flat_map(|seed| pairs.iter().flat_map(move |&[a, b]| [([a, b], seed), ([b, a], seed)]))
        .collect();
    let next = AtomicUsize::new(0);
    // wins of the first number against the second, and its part of what both have
    let table = Mutex::new(([[(0u32, 0u32, 0i64); 9]; 9], [[0i64; 3]; 9]));
    std::thread::scope(|s| {
        for _ in 0..number(7, 3) {
            s.spawn(|| {
                while let Some(&(tribes, seed)) = matches.get(next.fetch_add(1, Relaxed)) {
                    let e = play(&rules, &terms, tribes, seed);
                    let names = tribes.map(|t| NAMES[usize::from(t)]);
                    let how = e.minute.map_or(format!("has more, {}:{}", e.parts[0], e.parts[1]), |m| format!("after {m} min"));
                    println!("map {seed}, {} : {}: {} {how}", names[0], names[1], names[e.winner]);
                    let (won, done) = &mut *table.lock().expect("nobody fails");
                    for me in 0..2 {
                        let cell = &mut won[usize::from(tribes[me])][usize::from(tribes[1 - me])];
                        *cell = (cell.0 + 1, cell.1 + u32::from(e.winner == me), cell.2 + e.parts[me]);
                        done[usize::from(tribes[me])].iter_mut().zip(e.done[me]).for_each(|(sum, n)| *sum += n);
                    }
                }
            });
        }
    });
    let (table, done) = table.into_inner()?;
    let shown: Vec<usize> = (0..9).filter(|&a| table[a].iter().any(|c| c.0 > 0)).collect();
    print!("{:10}", "won %");
    shown.iter().for_each(|&b| print!("{:>10}", NAMES[b]));
    println!("{:>8}{:>8}{:>8}{:>8}{:>8}{:>9}", "all", "part %", "matches", "drink", "mana", "soldiers");
    for &a in &shown {
        print!("{:10}", NAMES[a]);
        for &b in &shown {
            let (n, won, _) = table[a][b];
            if n == 0 { print!("{:>10}", "-") } else { print!("{:>10}", won * 100 / n) }
        }
        let sum = table[a].iter().fold((0, 0, 0), |s, c| (s.0 + c.0, s.1 + c.1, s.2 + c.2));
        let n = sum.0.max(1);
        let [drink, mana, soldiers] = done[a].map(|d| d / i64::from(n));
        println!("{:>8}{:>8}{:>8}{drink:>8}{mana:>8}{soldiers:>9}", sum.1 * 100 / n, sum.2 / i64::from(n), sum.0);
    }
    Ok(())
}

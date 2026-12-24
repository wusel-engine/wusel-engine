// SPDX-License-Identifier: GPL-3.0-or-later

//! Fills a folder with presets, to see whether anybody notices them:
//! `cargo run --example many -- <folder> [how many, 2000]`. An empty folder that is no player's own!

use std::time::Instant;
use wusel_options::{Changes, Game, Mark, OPTIONS, Preset, Store};

fn main() {
    let mut args = std::env::args().skip(1);
    let store = Store { dir: args.next().expect("which folder?").into() };
    let many = args.next().map_or(2000, |n| n.parse().expect("how many?"));
    let begin = Instant::now();
    let mut marks = Vec::new();
    for n in 0..many {
        let p = preset(n);
        store.save(&p).unwrap();
        marks.push((p.id, mark(n)));
    }
    store.save_marks(marks.iter().map(|(id, m)| (id.as_str(), m))).unwrap();
    println!("{many} presets written in {:?}", begin.elapsed());
    let mut best = [f64::MAX; 2];
    let mut read = 0;
    for _ in 0..5 {
        let begin = Instant::now();
        read = marks.iter().filter_map(|(id, _)| store.load(id)).count();
        best[0] = best[0].min(begin.elapsed().as_secs_f64());
        let begin = Instant::now();
        assert_eq!(store.own().presets.len(), read);
        best[1] = best[1].min(begin.elapsed().as_secs_f64());
    }
    println!("{read} read in {:.0} ms one after the other, {:.0} ms as the menu does", best[0] * 1000.0, best[1] * 1000.0);
}

/// Number `n` of them: always the same.
fn preset(n: usize) -> Preset {
    const WHEN: [&str; 8] = ["Friday evening", "Quick match", "Long winter", "Four friends", "Sunday", "No soldiers", "Cheap towers", "Lunch break"];
    const WHO: [&str; 6] = ["", "Anna", "Bruno", "Clara", "Dietmar", "Émilie"];
    let mut chance = n as u32 + 1;
    let mut next = |most: usize| {
        chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (chance >> 8) as usize % most
    };
    let mut p = Preset::own(&format!("{} {}", WHEN[n % WHEN.len()], n / WHEN.len() + 1), n % 3);
    p.id = format!("many-{n}");
    p.author = WHO[next(WHO.len())].into();
    // as the files of players are: a value for everything
    for o in OPTIONS.iter().filter(|o| o.in_presets()) {
        p.set(o, p.value(o));
    }
    for _ in 0..1 + next(20) {
        let o = &OPTIONS[next(OPTIONS.len())];
        p.set(o, o.step(p.value(o), 1));
    }
    if n % 4 == 0 {
        const OF: [&str; 5] = ["woodcutter", "sawmill", "forester", "farm", "bakery"];
        let changes = (0..1 + next(12)).map(|_| (format!("{}/{}.cost.{}", next(4), OF[next(5)], ["boards", "stone"][next(2)]), next(9) as i32));
        p.set_numbers([Game::S4, Game::S3][n / 4 % 2], Changes(changes.collect()));
    }
    p
}

fn mark(n: usize) -> Mark {
    const DAY: u64 = 24 * 3600;
    let when = 1_700_000_000 + n as u64 * DAY / 9;
    Mark {
        star: n % 97 == 0,
        groups: if n % 5 == 0 { vec![["Friday", "Tournament", "With the family"][n / 5 % 3].into()] } else { Vec::new() },
        used: if n % 7 == 0 { when + 3 * DAY } else { 0 },
        added: when,
        received: n % 3 == 0,
    }
}

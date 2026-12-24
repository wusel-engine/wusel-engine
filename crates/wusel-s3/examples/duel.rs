// SPDX-License-Identifier: GPL-3.0-or-later

//! Every tribe's army against every other's on a meadow, to see how good their fighters are
//! without the economies behind them.
//!
//! ```text
//! duel [--mix 10,3,7] [--level 1] [--count 40] [--rounds 4] [--minutes 6]
//!      [--numbers medicl1.heal=4,axewarriorl1.damage=22] [--mono 1]
//! ```
//!
//! The mix is that of swords, special fighters and bows (the usual one is what computer players
//! make). A cell tells what is left of the row's army less what is left of the column's, in
//! percent; the last column is the mean of the row. `--mono 1` takes the numbers of the option
//! `mono_military`.

use std::collections::BTreeMap;
use wusel_s3::battle;
use wusel_s3::command::Command;
use wusel_s3::geo::{Pos, at};
use wusel_s3::kinds::{Arm, People};
use wusel_s3::land::{S3Ground, Tile};
use wusel_s3::player::Player;
use wusel_s3::state::{Options, State};
use wusel_stats::Changes;

const SIZE: i32 = 160;
/// How far the armies are from each other in the beginning.
const APART: i32 = 40;
/// Steps of a second.
const SECOND: u32 = 40;

struct War {
    mix: [usize; 3],
    level: u8,
    count: usize,
    minutes: u32,
    numbers: Changes,
    mono: bool,
}

impl War {
    fn muster(&self, s: &mut State, player: u8, people: People, x: i32) {
        let arms = [Arm::Swordsman, Arm::Pikeman, Arm::Bowman];
        let round: Vec<Arm> = arms.iter().zip(self.mix).flat_map(|(&arm, n)| std::iter::repeat_n(arm, n)).collect();
        // steps that share no divisor with the round mix the arms
        let step = (round.len() / 2..).find(|&n| (2..=n).all(|d| n % d > 0 || round.len() % d > 0)).unwrap_or(1);
        for i in 0..self.count {
            let kind = people.soldier(round[i * step % round.len()], self.level - 1);
            let (row, column) = ((i % 20) as i32, (i / 20) as i32);
            let p = at(x + 2 * column + row, SIZE / 2 - 20 + 2 * row);
            battle::enlist(s, player, kind, p);
        }
    }

    /// What is left of both, in percent.
    fn fight(&self, a: People, b: People, seed: u64) -> [f64; 2] {
        let land = S3Ground::new(SIZE, SIZE, 1, |_| Tile::default());
        let options = Options { players_lose: false, last_team_wins: false, mono_military: self.mono, ..Default::default() };
        let mut s = State::new(land, vec![Player::new(a, 0), Player::new(b, 1)], options, seed);
        s.set_numbers(&self.numbers);
        self.muster(&mut s, 0, a, SIZE / 2 - APART);
        self.muster(&mut s, 1, b, SIZE / 2 + APART / 2);
        let own = |s: &State, player: u8| -> Vec<_> { s.movables.iter().filter(|m| m.player == player).map(|m| (m.id, m.pos)).collect() };
        for second in 0..self.minutes * 60 {
            let armies = [own(&s, 0), own(&s, 1)];
            if armies.iter().any(Vec::is_empty) {
                break;
            }
            if second % 10 == 0 {
                for (player, (army, enemy)) in armies.iter().zip(armies.iter().rev()).enumerate() {
                    let middle: Pos = army[army.len() / 2].1;
                    let Some(to) = enemy.iter().map(|e| e.1).min_by_key(|p| p.distance(middle)) else { continue };
                    let _ = s.apply(player as u8, &Command::Move { movables: army.iter().map(|m| m.0).collect(), to });
                }
            }
            (0..SECOND).for_each(|_| s.step());
        }
        [0, 1].map(|player| 100.0 * own(&s, player).len() as f64 / self.count as f64)
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let options: BTreeMap<&str, &str> = args.chunks_exact(2).map(|a| (a[0].trim_start_matches("--"), a[1].as_str())).collect();
    let number = |name: &str, usual: u32| options.get(name).and_then(|v| v.parse().ok()).unwrap_or(usual);
    let mut mix = [10, 3, 7];
    if let Some(text) = options.get("mix") {
        mix.iter_mut().zip(text.split(',')).for_each(|(m, n)| *m = n.parse().unwrap_or(0));
    }
    let numbers = options.get("numbers").unwrap_or(&"").split(',').filter_map(|c| c.split_once('='));
    let numbers = numbers.filter_map(|(name, value)| Some((name.to_owned(), value.parse().ok()?))).collect();
    let war = War {
        mix,
        level: number("level", 1).clamp(1, 3) as u8,
        count: number("count", 40) as usize,
        minutes: number("minutes", 6),
        numbers: Changes(numbers),
        mono: number("mono", 0) > 0,
    };
    let rounds = number("rounds", 4);
    println!("{:>11}{}     all", "", People::ALL.iter().map(|p| format!("{:>10}", format!("{p:?}"))).collect::<String>());
    for &a in People::ALL {
        let (mut row, mut sum) = (String::new(), 0.0);
        for &b in People::ALL {
            let one = |seed: u32| {
                let ([a1, b1], [b2, a2]) = (war.fight(a, b, seed.into()), war.fight(b, a, seed.into()));
                (a1 - b1 + a2 - b2) / 2.0
            };
            let mean = if a == b { 0.0 } else { (1..=rounds).map(one).sum::<f64>() / f64::from(rounds) };
            sum += mean;
            row += &format!("{mean:10.0}");
        }
        println!("{:>11}{row}{:8.0}", format!("{a:?}"), sum / (People::ALL.len() - 1) as f64);
    }
}

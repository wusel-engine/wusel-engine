// SPDX-License-Identifier: MIT OR Apache-2.0

//! The draw: every duel of a cup exists from its beginning, with where its two sides come from.
//! A duel only looks back at duels before it in the list.

use crate::{Duel, No, Part, Source, Who, lot::Lot, rules::*};

/// Places in a bracket of `size` (a power of two), as numbers of who comes there by strength: the
/// best two can only meet in the last round, the best four in the last but one.
pub(crate) fn places(size: usize) -> Vec<usize> {
    let mut all = vec![0];
    while all.len() < size {
        let last = all.len() * 2 - 1;
        all = all.iter().flat_map(|n| [*n, last - n]).collect();
    }
    all
}

/// In which round (from 1) two places of a bracket can meet.
fn meet(a: usize, b: usize) -> u32 {
    usize::BITS - (a ^ b).leading_zeros()
}

/// `order`: everybody who takes part, the best first.
pub(crate) fn draw(rules: &Rules, order: &[Who], seed: u64) -> Vec<Duel> {
    let mut out = Vec::new();
    let all: Vec<Source> = order.iter().map(|w| Source::Entry(*w)).collect();
    match rules.format {
        Format::Single => knock_out(&mut out, &all, rules, false),
        Format::Double => knock_out(&mut out, &all, rules, true),
        Format::Round { twice } => everybody(&mut out, order, 0, rules.best.usual, twice),
        Format::Swiss { .. } => {
            swiss(&mut out, order, rules);
            let top = rules.top(order.len());
            if top > 0 {
                let best: Vec<Source> = (0..top).map(|n| Source::Table(n as u8)).collect();
                knock_out(&mut out, &best, rules, false);
            }
        }
        Format::Groups { twice, double, .. } => {
            let (n, on) = rules.groups(order.len());
            for (g, who) in split(order, n).iter().enumerate() {
                everybody(&mut out, who, g as u8, rules.best.usual, twice);
            }
            knock_out(&mut out, &from_groups(n, on), rules, double);
        }
    }
    // who begins to choose is chance where nobody is the better one
    if rules.seeding != Seeding::Seeds {
        for (n, d) in out.iter_mut().enumerate() {
            d.turned = Lot::new(seed, n as u64).below(2) == 1;
        }
    }
    out
}

/// Groups as equally strong as a snake makes them.
fn split(order: &[Who], n: usize) -> Vec<Vec<Who>> {
    let mut out = vec![Vec::new(); n];
    for (k, who) in order.iter().enumerate() {
        let at = if (k / n) % 2 == 0 { k % n } else { n - 1 - k % n };
        out[at].push(*who);
    }
    out
}

/// Everybody plays everybody; the best two meet in the last round.
fn everybody(out: &mut Vec<Duel>, who: &[Who], group: u8, best: u8, twice: bool) {
    let mut ring: Vec<Option<Who>> = who.iter().copied().map(Some).collect();
    if ring.len() % 2 == 1 {
        ring.push(None);
    }
    let n = ring.len();
    if n < 2 {
        return;
    }
    for leg in 0..1 + usize::from(twice) {
        for round in 0..n - 1 {
            let mut spot = 0;
            for k in 0..n / 2 {
                let (Some(a), Some(b)) = (ring[k], ring[n - 1 - k]) else { continue };
                // (everybody is the first one about as often as the second)
                let swap = (leg + round * usize::from(k == 0) + k) % 2 == 1;
                let sides = if swap { [b, a] } else { [a, b] }.map(Source::Entry);
                out.push(Duel::new(Part::Group(group), (leg * (n - 1) + round) as u8, spot, sides, best));
                spot += 1;
            }
            // the first one stays, all others move on by one
            ring[1..].rotate_right(1);
        }
    }
}

/// All rounds of a table in which one meets who does about as well. Only the first is known.
fn swiss(out: &mut Vec<Duel>, order: &[Who], rules: &Rules) {
    let (n, half) = (order.len(), order.len().div_ceil(2));
    for round in 0..rules.rounds(n) {
        for spot in 0..half {
            let sides = match round {
                // the better half against the other one; whoever is left over is the last
                0 if n % 2 == 1 && spot == half - 1 => [Source::Entry(order[n - 1]), Source::Nobody],
                0 => [Source::Entry(order[spot]), Source::Entry(order[spot + n / 2])],
                _ => [Source::Later; 2],
            };
            out.push(Duel::new(Part::Swiss, round as u8, spot as u16, sides, rules.best.usual));
        }
    }
}

/// Who comes out of the groups, in an order that keeps people of one group apart for as long as
/// possible.
fn from_groups(groups: usize, on: usize) -> Vec<Source> {
    let n = groups * on;
    let size = n.next_power_of_two();
    // the place in the bracket of whoever has this number
    let mut at = vec![0; size];
    for (place, who) in places(size).into_iter().enumerate() {
        at[who] = place;
    }
    // [place in the group][number]: the group
    let mut of: Vec<Vec<usize>> = (0..on).map(|p| if p % 2 == 0 { (0..groups).collect() } else { (0..groups).rev().collect() }).collect();
    let rounds = size.trailing_zeros();
    let cost = |of: &[Vec<usize>]| -> u64 {
        let mut sum = 0;
        let all: Vec<(usize, usize)> = of.iter().enumerate().flat_map(|(p, row)| row.iter().enumerate().map(move |(k, g)| (*g, p * groups + k))).collect();
        for (n, a) in all.iter().enumerate() {
            for b in all[n + 1..].iter().filter(|b| b.0 == a.0) {
                sum += 1u64 << (4 * (rounds - meet(at[a.1], at[b.1])));
            }
        }
        sum
    };
    let mut now = cost(&of);
    loop {
        let before = now;
        for p in 1..on {
            for a in 0..groups {
                for b in a + 1..groups {
                    of[p].swap(a, b);
                    let then = cost(&of);
                    if then < now { now = then } else { of[p].swap(a, b) }
                }
            }
        }
        if now == before {
            break;
        }
    }
    of.iter().enumerate().flat_map(|(p, row)| row.iter().map(move |g| Source::Group { group: *g as u8, place: p as u8 })).collect()
}

/// `who`: the best first.
fn knock_out(out: &mut Vec<Duel>, who: &[Source], rules: &Rules, double: bool) {
    let size = who.len().next_power_of_two().max(2);
    let rounds = size.trailing_zeros() as usize;
    let leaves: Vec<Source> = places(size).into_iter().map(|n| who.get(n).copied().unwrap_or(Source::Nobody)).collect();
    let mut add = |part, round: usize, spot: usize, sides: [Source; 2], best: u8| -> No {
        out.push(Duel::new(part, round as u8, spot as u16, sides, best));
        (out.len() - 1) as No
    };
    let best = |round: usize| match rounds - round {
        1 if double => rules.best.semi,
        1 => rules.best.last,
        2 if !double => rules.best.semi,
        _ => rules.best.usual,
    };
    let mut upper: Vec<Vec<No>> = Vec::new();
    for round in 0..rounds {
        let duels = (0..size >> (round + 1)).map(|k| {
            let sides = match round {
                0 => [leaves[2 * k], leaves[2 * k + 1]],
                _ => [0, 1].map(|n| Source::Winner(upper[round - 1][2 * k + n])),
            };
            add(Part::Upper, round, k, sides, best(round))
        });
        let duels = duels.collect();
        upper.push(duels);
    }
    let last = upper[rounds - 1][0];
    if !double {
        if rules.third && rounds > 1 {
            let sides = [0, 1].map(|n| Source::Loser(upper[rounds - 2][n]));
            add(Part::Third, 0, 0, sides, rules.best.semi);
        }
        return;
    }
    // who has lost once
    let mut lower: Vec<Source> = upper[0].iter().map(|n| Source::Loser(*n)).collect();
    let orders = apart(rounds);
    let mut round = 0;
    for falls in 1..rounds {
        // first among themselves …
        let pairs: Vec<Source> = lower
            .chunks(2)
            .enumerate()
            .map(|(k, p)| Source::Winner(add(Part::Lower, round, k, [p[0], p[1]], rules.best.usual)))
            .collect();
        // … then against those who have just lost in the upper half
        let best = if pairs.len() == 1 { rules.best.semi } else { rules.best.usual };
        lower = pairs
            .iter()
            .enumerate()
            .map(|(k, p)| {
                let other = Source::Loser(upper[falls][orders[falls - 1][k]]);
                Source::Winner(add(Part::Lower, round + 1, k, [other, *p], best))
            })
            .collect();
        round += 2;
    }
    let sides = [Source::Winner(last), lower[0]];
    let first = add(Part::Final, 0, 0, sides, rules.best.last);
    if rules.again {
        let n = add(Part::Final, 1, 0, sides, rules.best.last) as usize;
        // only if whoever had not lost yet has lost now
        out[n].only = Some((first, 1));
    }
}

/// Which of those who lose in each round of the upper half (from its second on) meets whom in the
/// lower one, so that people who have met before meet again as late as possible.
fn apart(rounds: usize) -> Vec<Vec<usize>> {
    // Two can have met if one of them lost in a duel on the way to that of the other: then the
    // places of the bracket below both have something in common.
    let below = |round: usize, k: usize| -> u128 { (0..2usize << round).fold(0, |all, n| all | 1 << ((2 * k << round) + n)) };
    let there: Vec<u128> = (0..1usize << (rounds - 1)).map(|k| below(0, k)).collect();
    search(1, rounds, &there, &below).1
}

/// The best orders from this round on, and how bad they still are: a duel that can be one again
/// counts far more than one a round later.
fn search(falls: usize, rounds: usize, there: &[u128], below: &dyn Fn(usize, usize) -> u128) -> (u64, Vec<Vec<usize>>) {
    if falls >= rounds {
        return (0, Vec::new());
    }
    let weight = |round: usize| 1u64 << (8 * (rounds - falls) - 4 * round);
    let again = |a: u128, b: u128| u64::from(a & b != 0);
    let pairs: Vec<u128> = there.chunks(2).map(|p| p[0] | p[1]).collect();
    let first: u64 = there.chunks(2).map(|p| again(p[0], p[1])).sum::<u64>() * weight(0);
    let (n, half) = (pairs.len(), pairs.len() / 2);
    let quarter = (half / 2).max(1);
    let ways: [&dyn Fn(usize) -> usize; 6] =
        [&|k| n - 1 - k, &|k| (k + half) % n, &|k| if k < half { half - 1 - k } else { n + half - 1 - k }, &|k| (k ^ quarter) % n, &|k| (k + half + quarter) % n, &|k| k];
    let mut found: Option<(u64, Vec<Vec<usize>>)> = None;
    let mut tried: Vec<Vec<usize>> = Vec::new();
    for way in ways {
        let order: Vec<usize> = (0..n).map(way).collect();
        if tried.contains(&order) || (0..n).any(|k| !order.contains(&k)) {
            continue;
        }
        let fallen = |k: usize| below(falls, order[k]);
        let bad = first + (0..n).map(|k| again(pairs[k], fallen(k))).sum::<u64>() * weight(1);
        if found.as_ref().is_none_or(|f| bad < f.0) {
            let next: Vec<u128> = (0..n).map(|k| pairs[k] | fallen(k)).collect();
            let (rest, mut orders) = search(falls + 1, rounds, &next, below);
            if found.as_ref().is_none_or(|f| bad + rest < f.0) {
                orders.insert(0, order.clone());
                found = Some((bad + rest, orders));
            }
        }
        tried.push(order);
    }
    found.unwrap_or_default()
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks for good worlds of Settlers I: those with room and everything one needs around every
//! castle. The list of maps offers some of them (`wusel_catalog::worlds`).
//!
//! ```text
//! worlds [numbers tried for each size] [shown for each size]
//! ```

use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use wusel_formats_s1::map::{Map, MapNumber, Mineral, Size, World};
use wusel_match::ai::Computer;
use wusel_match::setup::{FirstWorld, MapData, Setup, Tribe};
use wusel_match::{GameId, Rulebook};
use wusel_s2::first_land::cell;

/// Always the same numbers.
fn number(n: u64) -> MapNumber {
    let mut x = n.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(0x5e77_1e25);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    MapNumber([x as u16, (x >> 16) as u16, (x >> 32) as u16])
}

/// How good a place is, 0 to 100.
fn place(map: &Map, (column, row): (usize, usize)) -> u32 {
    let mut ore = [0u32; 5];
    let (mut grass, mut trees, mut stones, mut fish) = (0u32, 0u32, 0u32, 0u32);
    for dr in -14i32..=14 {
        for dc in (-14 + dr.max(0))..=(14 + dr.min(0)) {
            let c = map.cell(column as i32 + dc, row as i32 + dr);
            match c.mineral {
                Some(m) => ore[m as usize] += u32::from(c.amount > 0),
                None if c.up <= 3 => fish += u32::from(c.amount > 0),
                None => grass += u32::from(matches!(c.up, 4..=7)),
            }
            trees += u32::from(matches!(c.object, 8..=23));
            stones += u32::from(matches!(c.object, 72..=79));
        }
    }
    let of = |m: Mineral, most: u32| ore[m as usize].min(most) * 12 / most;
    let ores = of(Mineral::Gold, 5) + of(Mineral::Iron, 12) + of(Mineral::Coal, 15) + of(Mineral::Stone, 5);
    ores + grass.min(350) * 22 / 350 + trees.min(40) * 12 / 40 + stones.min(12) * 12 / 12 + fish.min(20) * 6 / 20
}

/// The worst place of a match, and how much of the world is water, in percent.
fn world(world: &World) -> Option<(u32, usize)> {
    let data = MapData::S1(Box::new(FirstWorld::Numbered(*world)));
    let mut setup = Setup::for_map(&data, "", "", vec![GameId::S1]).ok()?;
    for (n, p) in setup.places.iter_mut().enumerate() {
        (p.tribe, p.team, p.computer) = (Some(Tribe { game: GameId::S1, number: 0 }), n as u8 + 1, Some(Computer::new("aijh", 1)));
    }
    let m = setup.begin(&data, None, &Rulebook::default(), 1).ok()?;
    let map = world.map();
    let castles = m.s2()?.players.iter().map(|p| p.hq.map(|at| place(&map, cell(world.size, at))));
    let water = map.cells.iter().filter(|c| c.up <= 3).count() * 100 / map.cells.len();
    Some((castles.collect::<Option<Vec<_>>>()?.into_iter().min()?, water))
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>().expect("a number"));
    let (tried, shown) = (args.next().unwrap_or(200), args.next().unwrap_or(6));
    for size in 1..=8u8 {
        let size = Size::new(size).expect("a size");
        let (next, found) = (AtomicU64::new(0), Mutex::new(Vec::new()));
        std::thread::scope(|scope| {
            for _ in 0..6 {
                scope.spawn(|| {
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= tried {
                            return;
                        }
                        let w = World { number: number(n + 1000 * u64::from(size.number())), size };
                        if let Some((score, water)) = world(&w) {
                            found.lock().unwrap().push((score, water, w.number.to_string()));
                        }
                    }
                });
            }
        });
        let mut found = found.into_inner().unwrap();
        found.sort_by(|a, b| b.cmp(a));
        println!("size {}: {} of {tried} have room", size.number(), found.len());
        for (score, water, number) in found.iter().take(shown as usize) {
            println!("  {number}  {score:3}  water {water} %");
        }
    }
}

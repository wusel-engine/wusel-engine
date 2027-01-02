// SPDX-License-Identifier: GPL-3.0-or-later

//! Draws the maps of keys and counts what is on them.
//!
//! `cargo run --release -p wusel-mapkeys --example keys -- OUT KEY…` writes
//! `OUT/KEY.ppm` (the map as it leans in the game) and for Settlers IV
//! `OUT/KEY-preview.ppm` and the map itself, `OUT/KEY.map`, to lay beside what the game's own
//! editor makes of the key. With `--check N` it makes the maps of N keys of
//! Settlers IV of all kinds (and all our equal parts) instead, with `--check-larger N` those larger than the original's, with
//! `--check-3 N` those of Settlers III.

use std::path::Path;
use wusel_mapkeys::s4::{self, Sizes};
use wusel_mapkeys::{Key, MapKey, Mirror, s3};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let sizes = match wusel_formats::install::find() {
        Some(game) => Sizes::read(&game)?,
        None => Sizes::all(1, 1),
    };
    if let [check, n] = args.as_slice()
        && ["--check", "--check-larger"].contains(&check.as_str())
    {
        return many(n.parse()?, &sizes, check != "--check");
    }
    if let [check, n] = args.as_slice()
        && check == "--check-3"
    {
        return many_threes(n.parse()?);
    }
    let [out, keys @ ..] = args.as_slice() else { return Err("keys OUT KEY…".into()) };
    for key in keys {
        let key = match key.parse()? {
            MapKey::S4(key) => key,
            MapKey::S3(key) => {
                three(Path::new(out), &key)?;
                continue;
            }
        };
        let begin = std::time::Instant::now();
        let map = s4::generate(&key, &sizes);
        std::fs::write(Path::new(out).join(format!("{key}.map")), map.file())?;
        println!("{key}: {key:?}, {:?}", begin.elapsed());
        let count = |f: &dyn Fn(usize) -> bool| (0..map.ground.len()).filter(|i| f(*i)).count();
        let ore = |k: u8| count(&|i| matches!(map.ground[i], 17 | 32 | 33) && map.resource[i] >> 4 == k);
        println!(
            "  coal {}, iron {}, gold {}, sulphur {}, stone {}; snow {}, rivers {}, rocks {}, starts {:?}",
            ore(1), ore(2), ore(3), ore(4), ore(5),
            count(&|i| matches!(map.ground[i], 35 | 128 | 129)),
            count(&|i| matches!(map.ground[i], 96..=99)),
            count(&|i| (124..=134).contains(&map.object[i])),
            map.starts
        );
        let side = map.size as usize;
        let color = |i: usize| -> [u8; 3] {
            let lit = |c: [i32; 3]| c.map(|c| (c * (8 + i32::from(map.light[i])) / 16).clamp(0, 255) as u8);
            match map.object[i] {
                1..=10 => return [16, 74, 20],
                124..=134 => return [190, 190, 190],
                _ => {}
            }
            if (32..=33).contains(&map.ground[i]) && map.resource[i] > 0 {
                return [[0; 3], [30, 30, 30], [200, 70, 40], [250, 210, 40], [230, 230, 150], [240, 240, 240]][usize::from(map.resource[i] >> 4).min(5)];
            }
            match map.ground[i] {
                g @ 0..=7 => [30, 110 - 9 * g, 220 - 12 * g],
                96..=99 => [70, 170, 230],
                48 => [214, 200, 140],
                24 | 25 => lit([130, 140, 50]),
                16..=31 => lit([70, 140, 45]),
                64..=79 => lit([225, 190, 100]),
                32..=34 => lit([125, 115, 105]),
                _ => lit([245, 245, 250]),
            }
        };
        let points: Vec<[u8; 3]> = (0..side * side).map(color).collect();
        lean(&Path::new(out).join(format!("{key}.ppm")), side, &points, &map.starts.iter().map(|s| (s.0 as usize, s.1 as usize)).collect::<Vec<_>>(), 7)?;
        let p = s4::preview(&key);
        let points: Vec<[u8; 3]> = p.rgb.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        lean(&Path::new(out).join(format!("{key}-preview.ppm")), p.side, &points, &p.starts, 2)?;
    }
    Ok(())
}

/// The picture as the game shows it: every row half a point farther left.
fn lean(path: &Path, side: usize, points: &[[u8; 3]], starts: &[(usize, usize)], dot: usize) -> std::io::Result<()> {
    let width = side + side / 2;
    let mut out = vec![[17u8; 3]; width * side];
    for y in 0..side {
        let from = y * width + (side - 1 - y) / 2;
        out[from..from + side].copy_from_slice(&points[y * side..(y + 1) * side]);
    }
    for (n, (x, y)) in starts.iter().enumerate() {
        for (dx, dy) in (0..=2 * dot).flat_map(|a| (0..=2 * dot).map(move |b| (a, b))) {
            let (px, py) = (x + (side - 1 - y) / 2 + dx, y + dy);
            if px >= dot && py >= dot && px - dot < width && py - dot < side {
                out[(py - dot) * width + px - dot] = if n * 2 < starts.len() { [220, 30, 30] } else { [40, 80, 230] };
            }
        }
    }
    let mut file = format!("P6 {width} {side} 255\n").into_bytes();
    file.extend(out.into_iter().flatten());
    std::fs::write(path, file)
}

fn many(n: u32, sizes: &Sizes, larger: bool) -> Result<(), Box<dyn std::error::Error>> {
    let threads = std::thread::available_parallelism()?.get() as u32 / 2;
    std::thread::scope(|s| {
        for t in 0..threads.max(1) {
            s.spawn(move || {
                for i in (t..n).step_by(threads.max(1) as usize) {
                    let key = Key {
                        seed: i.wrapping_mul(2_654_435_761) % Key::SEEDS,
                        size: if larger { Key::LARGER[i as usize % 4] } else { 256 + 64 * (i % 13) as u16 },
                        land: 10 + 10 * (i / 13 % 9) as u8,
                        minerals: 5 + 5 * (i % 3) as u8,
                        mirror: Mirror::EVERY[(i / 7) as usize % Mirror::EVERY.len()],
                        players: 1 + (i / 3 % 8) as u8,
                    }
                    .seated();
                    let begin = std::time::Instant::now();
                    let map = s4::generate(&key, sizes);
                    let count = |f: &dyn Fn(usize) -> bool| (0..map.ground.len()).filter(|i| f(*i)).count();
                    let land = count(&|i| map.ground[i] > 7) * 100 / map.ground.len();
                    println!("{key} {:4} {:2}% {:?} P{} land {land}% {} ms", key.size, key.land, key.mirror, key.players, begin.elapsed().as_millis());
                }
            });
        }
    });
    Ok(())
}

/// Those in the manner of Settlers III.
fn three(out: &Path, key: &s3::Key) -> std::io::Result<()> {
    let begin = std::time::Instant::now();
    let map = s3::generate(key);
    println!("{key}: {key:?}, {:?}, map {} of this seed, starts {:?}", begin.elapsed(), map.tries + 1, map.starts().collect::<Vec<_>>());
    let side = usize::from(key.size);
    let color = |i: usize| -> [u8; 3] {
        let (before, above) = (map.height[i.saturating_sub(1)], map.height[i.saturating_sub(side)]);
        let steep = 2 * i32::from(map.height[i]) - i32::from(before) - i32::from(above);
        let lit = |c: [i32; 3]| c.map(|c| (c * (20 + steep.clamp(-10, 10)) / 20).clamp(0, 255) as u8);
        match map.object[i] {
            68..=81 => return [20, 80, 20],
            115..=126 => return [230, 230, 220],
            _ => {}
        }
        match map.ground[i] {
            g @ 0..=7 => [20 + 8 * (7 - g), 50 + 14 * (7 - g), 110 + 12 * (7 - g)],
            96..=99 => [80, 165, 235],
            48 => [215, 195, 140],
            24 => lit([130, 140, 80]),
            16 => lit([96, 150, 60]),
            20 | 64 | 65 => lit([222, 182, 108]),
            21 | 80 | 81 => lit([66, 98, 58]),
            23 | 144 | 145 => lit([98, 78, 58]),
            17 | 32 | 33 => lit([125, 115, 105]),
            _ => lit([245, 246, 250]),
        }
    };
    let points: Vec<[u8; 3]> = (0..side * side).map(color).collect();
    lean(&out.join(format!("{key}.ppm")), side, &points, &map.starts().map(|(x, y)| (x as usize, y as usize)).collect::<Vec<_>>(), 5)
}

fn many_threes(n: u32) -> Result<(), Box<dyn std::error::Error>> {
    let threads = std::thread::available_parallelism()?.get() as u32 / 2;
    std::thread::scope(|s| {
        for t in 0..threads.max(1) {
            s.spawn(move || {
                for i in (t..n).step_by(threads.max(1) as usize) {
                    let (size, mirror) = (s3::Key::SIZES[i as usize % 7], Mirror::ALL[i as usize / 7 % 4]);
                    let seats: Vec<u8> = s3::Key::seats(size, mirror).collect();
                    let key = s3::Key { seed: i.wrapping_mul(2_654_435_761) % s3::Key::SEEDS, size, mirror, players: seats[i as usize / 28 % seats.len()] };
                    let begin = std::time::Instant::now();
                    let map = s3::generate(&key);
                    let found = map.starts().count();
                    let wrong = if found == usize::from(key.players) { "" } else { " TOO FEW STARTS" };
                    println!("{key} {size:4} {mirror:?} P{} tries {} {} ms{wrong}", key.players, map.tries, begin.elapsed().as_millis());
                }
            });
        }
    });
    Ok(())
}

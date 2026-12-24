// SPDX-License-Identifier: GPL-3.0-or-later

//! Random maps in the manner of Settlers III: the same for ever, like the
//! original's in what was measured there, and with a good place for everybody.

use wusel_mapkeys::Mirror;
use wusel_mapkeys::s3::{Key, Map, generate};

fn sum(map: &Map) -> u64 {
    let starts = map.starts().flat_map(|(x, y)| [x as u16, y as u16]).flat_map(u16::to_le_bytes);
    let layers = [&map.height, &map.ground, &map.object, &map.resource];
    layers.into_iter().flatten().copied().chain(starts).fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// Whoever has a key gets its map: these numbers must never change. (They were
/// made by a second program that was written before this one.)
#[test]
fn the_same_for_ever() {
    let all: [(u16, Mirror, u8, u32, u64); 7] = [
        (384, Mirror::None, 8, 1, 0x19ae_ca84_0429_33b4),
        (384, Mirror::None, 4, 520_375, 0x9141_9e73_dab8_7692),
        (384, Mirror::Short, 6, 3, 0xe9e3_9479_30f8_ed06),
        (384, Mirror::Long, 2, 4, 0x6028_c3a8_0922_115d),
        (384, Mirror::Both, 8, 5, 0x9ac9_e3b0_cd91_3489),
        (448, Mirror::None, 3, 6, 0x7956_9703_6603_14eb),
        (768, Mirror::None, 20, 7, 0xbc26_20d4_9858_c74d),
    ];
    std::thread::scope(|s| {
        for (size, mirror, players, seed, right) in all {
            s.spawn(move || {
                let key = Key { seed, size, mirror, players };
                assert!(key.valid() && key.to_string().parse() == Ok(key));
                assert_eq!(format!("{:016x}", sum(&generate(&key))), format!("{right:016x}"), "{key} {key:?}");
            });
        }
    });
}

fn part(of: usize, all: usize) -> f64 {
    100.0 * of as f64 / all as f64
}

/// What was measured on the original's maps of the smallest and of the largest
/// size, with some room around it.
#[test]
fn like_the_original() {
    let maps: Vec<Map> = std::thread::scope(|s| {
        let make = |n: u32| s.spawn(move || generate(&Key { seed: 1000 + n, size: if n < 9 { 384 } else { 768 }, mirror: Mirror::None, players: 4 }));
        let all: Vec<_> = (0..12).map(make).collect();
        all.into_iter().map(|m| m.join().unwrap()).collect()
    });
    let mean = |maps: &[Map], of: &dyn Fn(&Map) -> f64| maps.iter().map(of).sum::<f64>() / maps.len() as f64;
    let count = |m: &Map, is: &dyn Fn(usize) -> bool| (0..m.ground.len()).filter(|i| is(*i)).count();
    let sea = |m: &Map| part(count(m, &|i| m.ground[i] < 8), m.ground.len());
    let near = |what: &str, is: f64, from: f64, to: f64| assert!((from..=to).contains(&is), "{what}: {is:.2}, not {from} to {to}");
    // (original: 36 and 19)
    near("sea of small maps", mean(&maps[..9], &sea), 28.0, 44.0);
    near("sea of large maps", mean(&maps[9..], &sea), 14.0, 25.0);
    let on_land = |m: &Map, is: &dyn Fn(u8) -> bool| part(count(m, &|i| is(m.ground[i])), count(m, &|i| m.ground[i] > 7));
    let grass = |m: &Map| count(m, &|i| m.ground[i] == 16);
    let things = |m: &Map, from: u8, to: u8| part(count(m, &|i| (from..=to).contains(&m.object[i]) && m.ground[i] == 16), grass(m));
    near("mountains", mean(&maps, &|m| on_land(m, &|g| matches!(g, 17 | 32 | 33))), 7.0, 18.0);
    near("snow", mean(&maps, &|m| on_land(m, &|g| matches!(g, 35 | 128 | 129))), 0.5, 4.5);
    near("rivers", mean(&maps, &|m| on_land(m, &|g| matches!(g, 96..=99))), 0.8, 2.0);
    near("deserts", mean(&maps, &|m| on_land(m, &|g| matches!(g, 20 | 64 | 65))), 2.5, 7.0);
    near("swamps", mean(&maps, &|m| on_land(m, &|g| matches!(g, 21 | 80 | 81))), 0.2, 1.0);
    near("trees", mean(&maps, &|m| things(m, 68, 81)), 0.80, 0.87);
    near("stones", mean(&maps, &|m| things(m, 115, 126)), 0.49, 0.56);
    let rock = |m: &Map, i: usize| matches!(m.ground[i], 32 | 33 | 35 | 128 | 129);
    let ore = |m: &Map, is: &dyn Fn(u8) -> bool| count(m, &|i| rock(m, i) && m.resource[i] & 15 > 0 && is(m.resource[i] >> 4));
    near("ore", mean(&maps, &|m| part(ore(m, &|_| true), count(m, &|i| rock(m, i)))), 50.0, 55.0);
    for (kind, from, to) in [(1, 45.0, 53.0), (2, 17.0, 23.0), (3, 14.0, 20.0), (4, 3.0, 7.0), (5, 7.0, 11.5)] {
        near(&format!("ore {kind}"), mean(&maps, &|m| part(ore(m, &|k| k == kind), ore(m, &|_| true))), from, to);
    }
    near("fish", mean(&maps, &|m| part(count(m, &|i| m.ground[i] < 8 && m.resource[i] > 0), count(m, &|i| m.ground[i] < 8))), 74.0, 78.0);
    for m in &maps {
        assert_eq!(m.height.iter().max(), Some(&224));
        let side = usize::from(m.key.size);
        for i in 0..m.ground.len() {
            let edge = (i % side).min(i / side).min(side - 1 - i % side).min(side - 1 - i / side);
            assert!(edge >= 20 || m.ground[i] < 8, "land at the edge");
            assert!(m.height[i] == 0 || m.ground[i] > 7, "water on a hill");
        }
    }
}

fn mirrored((x, y): (usize, usize), last: usize, mirror: Mirror) -> Vec<(usize, usize)> {
    let mut all = Vec::new();
    if mirror.short() {
        all.push((y, x));
    }
    if mirror.long() {
        all.push((last - y, last - x));
    }
    all
}

/// Of all sizes, mirrors and numbers of players.
#[test]
fn a_good_place_for_everybody() {
    let keys: Vec<Key> = Key::SIZES
        .into_iter()
        .flat_map(|size| Mirror::ALL.map(|mirror| (size, mirror)))
        .flat_map(|(size, mirror)| [Key::seats(size, mirror).min(), Key::seats(size, mirror).max()].map(|p| (size, mirror, p.unwrap())))
        .zip(0..)
        .map(|((size, mirror, players), n)| Key { seed: n * 7919, size, mirror, players })
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(key) = keys.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    good_places(key);
                }
            });
        }
    });
}

fn good_places(key: &Key) {
    let map = generate(key);
    let side = usize::from(key.size);
    let starts: Vec<(usize, usize)> = map.starts().map(|(x, y)| (x as usize, y as usize)).collect();
    println!("{key} {key:?}: map {} of this seed", map.tries + 1);
    assert_eq!(starts.len(), usize::from(key.players), "{key:?}");
    assert!(map.tries < 24, "{key:?}: {} maps without a place for everybody", map.tries);
    let fields = |r: i32, (x, y): (usize, usize)| {
        (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy))).filter(move |(dx, dy)| (dx - dy).abs() <= r).map(move |(dx, dy)| {
            (y as i32 + dy) as usize * side + (x as i32 + dx) as usize
        })
    };
    for (n, at) in starts.iter().enumerate() {
        assert!(fields(3, *at).all(|i| map.ground[i] == 16 && map.object[i] == 0), "{key:?}: no room at {at:?}");
        assert!(fields(45, *at).any(|i| map.ground[i] == 32), "{key:?}: no mountain near {at:?}");
        for other in &starts[..n] {
            let (dx, dy) = (at.0 as i32 - other.0 as i32, at.1 as i32 - other.1 as i32);
            assert!(dx.abs().max(dy.abs()).max((dx - dy).abs()) >= 48, "{key:?}: {at:?} and {other:?}");
        }
        let opposite = mirrored(*at, side - 1, key.mirror);
        for m in &opposite {
            assert!(starts.contains(m), "{key:?}: nobody opposite {at:?}");
        }
        // (two teams are opposite each other)
        let half = starts.len() / 2;
        assert!(key.mirror == Mirror::None || opposite.iter().any(|m| starts[n / half * half..][..half].iter().all(|s| s != m)), "{key:?}: {at:?}");
    }
    // everybody can walk to everybody
    let walk = |i: usize| map.ground[i] > 7 && !matches!(map.ground[i], 80 | 81 | 128 | 129);
    let mut seen = vec![false; side * side];
    let mut next = vec![starts[0].1 * side + starts[0].0];
    seen[next[0]] = true;
    while let Some(i) = next.pop() {
        // (the outermost fields are water)
        for j in [i + 1, i - 1, i + side, i - side, i + side + 1, i - side - 1] {
            if walk(j) && !seen[j] {
                seen[j] = true;
                next.push(j);
            }
        }
    }
    assert!(starts.iter().all(|(x, y)| seen[y * side + x]), "{key:?}: somebody is on another island");
    // the images are the same in everything
    for i in 0..side * side {
        for (x, y) in mirrored((i % side, i / side), side - 1, key.mirror) {
            let j = y * side + x;
            let of = |i: usize| (map.height[i], map.ground[i], map.object[i], map.resource[i]);
            assert_eq!(of(i), of(j), "{key:?}: {i} and {j}");
        }
    }
}

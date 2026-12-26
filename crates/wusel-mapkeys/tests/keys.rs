// SPDX-License-Identifier: GPL-3.0-or-later

//! Maps of keys: as the original made them, and the same for ever.

use wusel_mapkeys::s4::{self, Map, Sizes};
use wusel_mapkeys::{Key, Mirror};

fn map(key: &str, sizes: &Sizes) -> Map {
    s4::generate(&key.parse().unwrap(), sizes)
}

/// Steps between two points.
fn far((ax, ay): (i32, i32), (bx, by): (i32, i32)) -> i32 {
    let (x, y) = (ax - bx, ay - by);
    if (x < 0) == (y < 0) { x.abs().max(y.abs()) } else { x.abs() + y.abs() }
}

/// What the original itself puts around the starts of a key, published with a
/// picture by <https://github.com/Sir-hennihau/s4-mapfinder> (which runs the
/// original's generator without its table of object sizes). A point counts for
/// the nearest start; how far that program looks and what it does with points
/// between two starts is not known exactly, so a few may be missing.
#[test]
fn as_the_original_makes_it() {
    let map = map("LSGN5SF0", &Sizes::all(0, 0));
    assert_eq!(map.starts, [(454, 685), (223, 569), (569, 916), (685, 454), (569, 223), (916, 569)]);
    let count = |is: &dyn Fn(usize) -> bool| {
        let mut n = [0i32; 6];
        for i in (0..map.ground.len()).filter(|i| is(*i)) {
            let at = (i as i32 % map.size, i as i32 / map.size);
            let (d, p) = (0..6).map(|p| (far(at, map.starts[p]), p)).min().unwrap();
            n[p] += i32::from(d <= 201);
        }
        n
    };
    let ore = |kind: u8| count(&|i| map.resource[i] >> 4 == kind);
    let river = count(&|i| matches!(map.ground[i], 96..=99));
    assert_eq!(river[..3], [270, 228, 55]);
    assert_eq!(river[..3], river[3..]);
    let near = |mine: [i32; 6], published: &[i32]| {
        for (m, p) in mine.iter().zip(published) {
            assert!((m - p).abs() <= 16, "{mine:?}, published {published:?}");
        }
    };
    near(ore(1), &[1851, 2059, 2240, 1851, 2052, 2242]);
    near(ore(2), &[675, 732, 569]);
    near(ore(3), &[267, 328, 236, 267, 328, 232]);
    near(ore(4), &[199, 350, 287, 199, 360, 287]);
    near(ore(5), &[392, 564, 241]);
    near(count(&|i| (124..=134).contains(&map.object[i])), &[907, 959, 785]);
}

fn sum(map: &Map) -> u64 {
    [&map.height, &map.ground, &map.light, &map.object, &map.flags, &map.resource]
        .into_iter()
        .flatten()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

/// Whoever has a key gets its map: these numbers must never change. If one
/// does, the generator has to be put right, not this list.
#[test]
fn the_same_for_ever() {
    let keys = [
        (1, 256, 10, 5, Mirror::None, 1),
        (77_777, 256, 90, 15, Mirror::None, 8),
        (520_375, 320, 50, 10, Mirror::Short, 5),
        (4_242, 384, 70, 5, Mirror::Long, 4),
        (999_999, 448, 30, 15, Mirror::Both, 8),
        (31_337, 576, 60, 10, Mirror::None, 6),
        (123_456, 640, 40, 10, Mirror::Both, 3),
    ];
    let all = keys.map(|(seed, size, land, minerals, mirror, players)| {
        let key = Key { seed, size, land, minerals, mirror, players };
        assert_eq!(key.to_string().parse(), Ok(key));
        format!("{key} {:016x}", sum(&s4::generate(&key, &Sizes::all(1, 1))))
    });
    assert_eq!(
        all,
        [
            "00010000 3235c93bb2c44cb5",
            "N0GHUB20 9204710c2160a581",
            "CH8N5SF0 e868544ffb0ca082",
            "32DI4400 6c2fa8429375b570",
            "NJ5VHGU0 d46c7ea44dfbf534",
            "D5A9JU00 0aafae399bcf23eb",
            "AM70IO30 1dc33f04844c1beb",
        ]
    );
}

/// The sizes the original does not offer: also the same for ever, and with room for everybody.
#[test]
fn larger_ones_too() {
    let keys = [(520_375, 1280, 90, 15, Mirror::Both, 8), (4_242, 1536, 60, 10, Mirror::None, 5), (77, 2048, 90, 15, Mirror::Both, 8)];
    let all = keys.map(|(seed, size, land, minerals, mirror, players)| {
        let key = Key { seed, size, land, minerals, mirror, players };
        let map = s4::generate(&key, &Sizes::all(1, 1));
        assert_eq!((map.size, map.starts.len()), (size.into(), players.into()));
        for (n, at) in map.starts.iter().enumerate() {
            assert!(map.ground_at(*at) >= 16, "{key}: {at:?} is in the water");
            assert!(map.starts[..n].iter().all(|b| far(*at, *b) > 100), "{key}: {at:?} has a neighbour");
        }
        format!("{key} {:016x}", sum(&map))
    });
    assert_eq!(all, ["NGHN5SF01 b4fae2011dea4305", "C0AI44002 810615e6a7759008", "NGHD20004 66536fd94b9c5caa"]);
}

/// Both halves have the same ores and the starts opposite each other.
#[test]
fn mirrors() {
    for mirror in [Mirror::Short, Mirror::Long, Mirror::Both] {
        let key = Key { seed: 20_011, size: 256, land: 80, minerals: 10, mirror, players: 4 };
        let map = s4::generate(&key, &Sizes::all(1, 1));
        let far = map.size - 1;
        let other = |(x, y): (i32, i32)| if mirror == Mirror::Long { (far - y, far - x) } else { (y, x) };
        let at = |(x, y): (i32, i32)| (y * map.size + x) as usize;
        let points = || (0..map.size).flat_map(|y| (0..map.size).map(move |x| (x, y)));
        let same = points().filter(|c| map.resource[at(*c)] == map.resource[at(other(*c))]).count();
        assert!(same * 100 > map.ground.len() * 99, "{mirror:?}: {same} the same");
        assert!(map.starts.iter().all(|s| map.starts.iter().any(|o| {
            let (x, y) = other(*s);
            (o.0 - x).abs() <= 1 && (o.1 - y).abs() <= 1
        })), "{mirror:?}: {:?}", map.starts);
    }
}

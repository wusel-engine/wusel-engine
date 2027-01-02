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

/// With the option the rivers go on to the sea, and nothing else changes.
#[test]
fn rivers_to_the_sea() {
    let is_river = |g: u8| (96..=99).contains(&g);
    // those that touch the shallow water, and all but the puddles
    let rivers = |map: &Map| {
        let near = |(x, y): (i32, i32)| [(-1, 0), (0, 1), (1, 1), (1, 0), (0, -1), (-1, -1)].map(|(a, b)| (x + a, y + b));
        let mut left: std::collections::BTreeSet<(i32, i32)> =
            (0..map.size).flat_map(|y| (0..map.size).map(move |x| (x, y))).filter(|c| is_river(map.ground_at(*c))).collect();
        let (mut there, mut all) = (0, 0);
        while let Some(first) = left.pop_first() {
            let (mut river, mut wet, mut points) = (vec![first], false, 0);
            while let Some(c) = river.pop() {
                points += 1;
                wet |= near(c).iter().any(|n| map.ground_at(*n) == 0);
                river.extend(near(c).into_iter().filter(|n| left.remove(n)));
            }
            if points > 4 {
                (there, all) = (there + i32::from(wet), all + 1);
            }
        }
        (there, all)
    };
    for key in ["LSGN5SF0", "JSHKFBH0", "JSHTH5H0"] {
        let before = map(key, &Sizes::all(1, 1));
        let mut after = before.clone();
        s4::to_the_sea(&mut after);
        let ((few, all), (most, _)) = (rivers(&before), rivers(&after));
        assert!(few * 2 < all && most * 10 >= all * 9, "{key}: {few} of {all}, then {most}");
        let new = (0..before.ground.len()).filter(|i| before.ground[*i] != after.ground[*i]);
        assert!(new.clone().count() < 6 * all as usize);
        assert!(new.clone().all(|i| after.ground[i] == 99 && matches!(before.ground[i], 16..=31 | 48)));
        assert_eq!((&before.height, &before.flags, &before.starts), (&after.height, &after.flags, &after.starts));
    }
}

/// The kinds of equal parts that the original does not have.
fn ours() -> impl Iterator<Item = Mirror> {
    Mirror::EVERY.into_iter().filter(|m| m.only_ours())
}

type Way = Box<dyn Fn((i32, i32)) -> (i32, i32)>;

/// What becomes of a point of such a map in one of the other parts, written down another way than
/// in the generator: by turns and mirrors around the middle, one after the other.
fn elsewhere(mirror: Mirror, size: i32) -> Vec<Way> {
    let c = size / 2;
    let turned = |sixths: u8| -> Way {
        Box::new(move |(x, y): (i32, i32)| {
            let (a, b) = (0..sixths).fold((x - c, y - c), |(a, b), _| (a - b, a));
            (a + c, b + c)
        })
    };
    let half: Way = Box::new(move |(x, y): (i32, i32)| (size - 1 - x, size - 1 - y));
    let sideways: Way = Box::new(move |(x, y): (i32, i32)| (c - (x - c) + (y - c), y));
    let leaning: Way = Box::new(move |(x, y): (i32, i32)| (x, c + (x - c) - (y - c)));
    match mirror {
        Mirror::HalfTurn => vec![half],
        Mirror::Cross => vec![turned(3), sideways],
        Mirror::Aslant => vec![turned(3), leaning],
        Mirror::ThirdTurns => vec![turned(2)],
        Mirror::SixthTurns => vec![turned(1)],
        _ => vec![turned(2), sideways],
    }
}

/// Everybody has the same: each point is equal to its images in all parts.
#[test]
fn equal_parts() {
    for (n, mirror) in ours().enumerate() {
        for (size, land, sea) in [(256, 90, false), (576, 60, true)] {
            let key = Key { seed: 7_919 * (n as u32 + 3), size, land, minerals: 10, mirror, players: 6 }.seated();
            let mut map = s4::generate(&key, &Sizes::all(1, 2));
            if sea {
                s4::to_the_sea(&mut map);
            }
            let size = map.size;
            let at = |(x, y): (i32, i32)| (y * size + x) as usize;
            let of = |c: (i32, i32)| {
                let i = at(c);
                (map.height[i], map.ground[i], map.resource[i], map.object[i], map.flags[i])
            };
            let middle = (size / 2, size / 2);
            let points = || (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
            let inside = |c: (i32, i32)| mirror == Mirror::HalfTurn || far(c, middle) < size / 2;
            for other in elsewhere(mirror, size) {
                for c in points().filter(|c| inside(*c)) {
                    assert_eq!(of(c), of(other(c)), "{key} {mirror:?}: {c:?} and {:?}", other(c));
                }
            }
            // the corners are sea
            assert!(points().filter(|c| !inside(*c)).all(|c| map.ground[at(c)] <= 7 && map.height[at(c)] == 0), "{key}");
            // no cliffs, and nothing of the work is left
            for (x, y) in points().filter(|c| c.0 + 1 < size && c.1 + 1 < size) {
                let h = |c| i32::from(map.height[at(c)]);
                let steep = [(x + 1, y), (x, y + 1), (x + 1, y + 1)].into_iter().map(|c| (h(c) - h((x, y))).abs()).max();
                assert!(steep <= Some(5), "{key}: a cliff at {x}, {y}");
                assert!(map.ground[at((x, y))] < 130);
            }
            let trees = map.object.iter().filter(|o| (1..=10).contains(*o)).count();
            let ores = (0..map.ground.len()).filter(|i| map.ground[*i] == 32 && map.resource[*i] > 0).count();
            assert!(trees > 20 && ores > 50, "{key} {mirror:?}: {trees} trees, {ores} ores");
        }
    }
}

/// For every number of players: each has a place, none nearer to the others than the others to them.
#[test]
fn places_in_equal_parts() {
    for mirror in ours() {
        for (players, size) in Key::seats(mirror).iter().flat_map(|p| [(*p, 256), (*p, 1024)]) {
            let key = Key { seed: 31_337, size, land: 80, minerals: 10, mirror, players };
            let map = s4::generate(&key, &Sizes::all(1, 1));
            assert_eq!(map.starts.len(), usize::from(players), "{key}");
            for (n, s) in map.starts.iter().enumerate() {
                assert_eq!(map.ground_at(*s), 16, "{key}: {s:?}");
                assert!(map.starts[..n].iter().all(|o| far(*s, *o) >= i32::from(size) / 8), "{key} {mirror:?}: {:?}", map.starts);
            }
            // (with one in each part at most)
            if players <= mirror.parts() {
                let near: Vec<i32> = map.starts.iter().map(|s| map.starts.iter().filter(|o| *o != s).map(|o| far(*s, *o)).min().unwrap()).collect();
                assert!(near.iter().all(|d| *d == near[0]), "{key} {mirror:?}: {near:?}");
            }
            assert_eq!(map.starts.len(), s4::preview(&key).starts.len());
        }
    }
}

/// Who begins in the same part as somebody else is not alone on an island, however little land there is.
#[test]
fn nobody_is_cut_off_in_a_part() {
    for (mirror, players) in [(Mirror::HalfTurn, 4), (Mirror::HalfTurn, 8), (Mirror::Cross, 8), (Mirror::Aslant, 8), (Mirror::ThirdTurns, 6)] {
        for (seed, size) in [(1, 256), (2, 512), (3, 1024), (4, 1024)] {
            let key = Key { seed: seed * 104_729, size, land: 10 * seed as u8, minerals: 10, mirror, players };
            let map = s4::generate(&key, &Sizes::all(1, 1));
            for of_part in map.starts.chunks(usize::from(players / mirror.parts())) {
                let mut seen = std::collections::HashSet::from([of_part[0]]);
                let mut next = vec![of_part[0]];
                while let Some((x, y)) = next.pop() {
                    for c in [(x + 1, y), (x, y + 1), (x + 1, y + 1), (x - 1, y), (x, y - 1), (x - 1, y - 1)] {
                        if matches!(map.ground_at(c), 8..=254) && seen.insert(c) {
                            next.push(c);
                        }
                    }
                }
                assert!(of_part.iter().all(|s| seen.contains(s)), "{key} {mirror:?}: {of_part:?}");
            }
        }
    }
}

/// The line between two parts that are mirror images is the mirror.
#[test]
fn fields() {
    let key = |mirror| Key { seed: 5, size: 256, mirror, players: 6, ..Key::default() }.seated();
    assert!(Mirror::ALL.into_iter().all(|m| s4::Fields::of(&key(m)).is_none()));
    for mirror in ours() {
        let fields = s4::Fields::of(&key(mirror)).unwrap();
        let mut count = [0; 6];
        (0..256 * 256).for_each(|i| count[usize::from(fields.at((i % 256, i / 256)))] += 1);
        assert!(count[..usize::from(mirror.parts())].iter().all(|n| *n > 5_000), "{mirror:?}: {count:?}");
        assert_eq!(count.iter().filter(|n| **n > 0).count(), usize::from(mirror.parts()));
    }
    let cross = s4::Fields::of(&key(Mirror::Cross)).unwrap();
    for d in 2..60 {
        // (beside the line that leads straight down, and beside the one to the right)
        assert_ne!(cross.at((128 + d + 1, 128 + 2 * d)), cross.at((128 + d - 1, 128 + 2 * d)));
        assert_ne!(cross.at((128 + d, 129)), cross.at((128 + d, 127)));
        assert_eq!(cross.at((128 + d + 1, 128 + 2 * d)), cross.at((128 + d, 129)));
    }
}

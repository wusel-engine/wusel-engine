//! Map grid geometry: cells, the six directions, distances, hex rings
//! and the spiral offset table.

use std::sync::OnceLock;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Default,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct Pos {
    pub x: i32,
    pub y: i32,
}

impl Pos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn step(self, d: u8) -> Pos {
        let (dx, dy) = DIRS[d as usize % 6];
        Pos::new(self.x + dx, self.y + dy)
    }

    pub fn offset(self, dx: i32, dy: i32) -> Pos {
        Pos::new(self.x + dx, self.y + dy)
    }

    /// Packed form used by the original: x + (y << 16).
    pub fn packed(self) -> u32 {
        (self.x as u32 & 0xFFFF) | ((self.y as u32) << 16)
    }

    pub fn dist(self, o: Pos) -> i32 {
        hex_dist(o.x - self.x, o.y - self.y)
    }
}

/// Direction d → (dx, dy): 0 E, 1 SE, 2 SW, 3 W, 4 NW, 5 NE (clockwise).
pub const DIRS: [(i32, i32); 6] = [(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];

pub fn turn_right(d: u8) -> u8 {
    (d + 1) % 6
}

pub fn turn_left(d: u8) -> u8 {
    (d + 5) % 6
}

pub fn opposite(d: u8) -> u8 {
    (d + 3) % 6
}

/// Number of steps between cells.
pub fn hex_dist(dx: i32, dy: i32) -> i32 {
    if (dx >= 0) == (dy >= 0) || dx == 0 || dy == 0 {
        dx.abs().max(dy.abs())
    } else {
        dx.abs() + dy.abs()
    }
}

/// Pseudo-Euclidean squared distance (100 units per cell, rows 87 apart).
pub fn d87(dx: i32, dy: i32) -> i64 {
    let a = 100 * dx as i64 - 50 * dy as i64;
    let b = 87 * dy as i64;
    a * a + b * b
}

/// Neighbour direction nearest to the delta (ties clockwise).
pub fn direction_of(a: i32, b: i32) -> u8 {
    let t0 = (a <= 2 * b) as usize;
    let t1 = (2 * a <= b) as usize;
    let t2 = (a < -b) as usize;
    [0, 1, 2, 2, 5, 3, 4, 3][t0 + 2 * t1 + 4 * t2]
}

/// Rotate an offset by +60° (one direction clockwise).
pub fn rotate(a: i32, b: i32) -> (i32, i32) {
    (a - b, a)
}

/// Cells of hex ring `r` in table order (ring 1 = the six neighbours).
pub fn hex_ring(r: i32) -> Vec<(i32, i32)> {
    if r == 0 {
        return vec![(0, 0)];
    }
    const STEPS: [(i32, i32); 6] = [(0, 1), (-1, 0), (-1, -1), (0, -1), (1, 0), (1, 1)];
    let mut out = Vec::with_capacity(6 * r as usize);
    let (mut x, mut y) = (r, 0);
    for (sx, sy) in STEPS {
        for _ in 0..r {
            out.push((x, y));
            x += sx;
            y += sy;
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpiralEntry {
    pub dx: i16,
    pub dy: i16,
    pub ring: u8,
    pub dir: u8,
}

pub struct Spiral {
    pub entries: Vec<SpiralEntry>,
    /// first[r] = index of the first entry of ring r; first[r+1] = end.
    first: Vec<usize>,
}

pub const SPIRAL_MAX_RING: i32 = 74;

const RELOCATIONS: &[((i32, i32), (i32, i32))] = &[
    ((7, 0), (8, 4)),
    ((8, 0), (9, 3)),
    ((14, 0), (16, 8)),
    ((15, 0), (17, 6)),
    ((20, 0), (23, 11)),
    ((21, 0), (23, 5)),
    ((23, 5), (24, 14)),
    ((22, 0), (25, 9)),
    ((25, 0), (28, 8)),
    ((30, 8), (29, 24)),
    ((29, 24), (27, 0)),
    ((27, 0), (31, 15)),
    ((28, 0), (31, 23)),
    ((31, 23), (32, 19)),
    ((29, 0), (33, 12)),
    ((32, 0), (36, 11)),
    ((33, 0), (38, 19)),
    ((34, 0), (38, 27)),
    ((38, 27), (39, 22)),
    ((35, 0), (40, 24)),
    ((36, 0), (41, 15)),
    ((38, 0), (41, 7)),
    ((39, 0), (42, 7)),
    ((42, 7), (44, 14)),
    ((43, 7), (40, 0)),
    ((40, 0), (44, 10)),
    ((44, 10), (45, 14)),
    ((45, 14), (46, 23)),
    ((41, 0), (46, 32)),
    ((47, 27), (47, 19)),
    ((42, 0), (45, 7)),
    ((45, 7), (48, 29)),
    ((43, 0), (49, 18)),
    ((44, 0), (48, 38)),
    ((48, 38), (50, 32)),
    ((45, 0), (51, 17)),
    ((46, 0), (53, 26)),
    ((51, 41), (47, 0)),
    ((47, 0), (54, 24)),
    ((48, 0), (52, 42)),
    ((55, 32), (55, 22)),
    ((49, 0), (56, 34)),
    ((50, 0), (57, 21)),
    ((51, 0), (58, 37)),
    ((52, 0), (59, 20)),
    ((53, 0), (60, 20)),
    ((60, 20), (61, 30)),
    ((54, 0), (60, 44)),
    ((60, 44), (62, 35)),
    ((55, 0), (63, 37)),
    ((59, 52), (61, 12)),
    ((61, 12), (56, 0)),
    ((56, 0), (64, 39)),
    ((57, 0), (62, 12)),
    ((65, 24), (63, 15)),
    ((61, 54), (58, 0)),
    ((58, 0), (66, 42)),
    ((59, 0), (62, 55)),
    ((62, 55), (65, 15)),
    ((65, 15), (68, 34)),
    ((60, 0), (65, 12)),
    ((63, 56), (69, 31)),
    ((69, 31), (69, 38)),
    ((61, 0), (64, 57)),
    ((64, 57), (70, 40)),
    ((62, 0), (65, 58)),
    ((65, 58), (71, 42)),
    ((66, 59), (67, 9)),
    ((67, 9), (63, 0)),
    ((63, 0), (72, 44)),
    ((64, 0), (68, 9)),
    ((73, 27), (70, 55)),
    ((65, 0), (71, 56)),
    ((74, 47), (73, 51)),
    ((69, 62), (74, 52)),
    ((74, 52), (72, 57)),
    ((72, 57), (75, 48)),
    ((75, 48), (70, 9)),
    ((70, 9), (66, 0)),
    ((66, 0), (76, 38)),
    ((70, 63), (76, 26)),
    ((67, 0), (77, 43)),
    ((77, 43), (77, 33)),
    ((71, 64), (74, 59)),
    ((68, 0), (73, 61)),
    ((73, 61), (78, 45)),
    ((78, 45), (78, 32)),
    ((74, 62), (73, 9)),
    ((69, 0), (72, 65)),
    ((72, 65), (79, 47)),
    ((79, 47), (77, 21)),
    ((70, 0), (75, 63)),
    ((79, 25), (80, 49)),
    ((71, 0), (74, 67)),
    ((74, 67), (81, 30)),
    ((72, 0), (75, 68)),
    ((75, 68), (83, 41)),
    ((76, 69), (77, 9)),
    ((73, 0), (83, 53)),
    ((84, 45), (84, 38)),
    ((84, 38), (84, 46)),
    ((77, 70), (84, 29)),
    ((74, 0), (85, 48)),
    ((85, 48), (85, 36)),
];

fn ring_of(x: i32, y: i32) -> i32 {
    let d = d87(x, y);
    let mut r = ((d as f64).sqrt() / 100.0) as i32;
    while (100 * r as i64).pow(2) < d {
        r += 1;
    }
    while r > 0 && (100 * (r - 1) as i64).pow(2) >= d {
        r -= 1;
    }
    r
}

impl Spiral {
    fn build() -> Self {
        let mut entries = Vec::with_capacity(19825);
        let fixed: [(i32, i32, u8, u8); 19] = [
            (0, 0, 0, 0),
            (1, 0, 1, 0),
            (1, 1, 1, 1),
            (0, 1, 1, 2),
            (-1, 0, 1, 3),
            (-1, -1, 1, 4),
            (0, -1, 1, 5),
            (1, -1, 2, 0),
            (2, 0, 2, 0),
            (2, 1, 2, 1),
            (2, 2, 2, 1),
            (1, 2, 2, 2),
            (0, 2, 2, 2),
            (-1, 1, 2, 3),
            (-2, 0, 2, 3),
            (-2, -1, 2, 4),
            (-2, -2, 2, 4),
            (-1, -2, 2, 5),
            (0, -2, 2, 5),
        ];
        for (x, y, r, d) in fixed {
            entries.push(SpiralEntry {
                dx: x as i16,
                dy: y as i16,
                ring: r,
                dir: d,
            });
        }
        // canonical orbit members 0 <= y < x with ring 3..=74
        let mut orbits: Vec<(i32, i64, i32, i32)> = Vec::new();
        for x in 1..=200 {
            for y in 0..x {
                let r = ring_of(x, y);
                if (3..=SPIRAL_MAX_RING).contains(&r) {
                    orbits.push((r, d87(x, y), x, y));
                }
            }
        }
        orbits.sort();
        let mut list: Vec<(i32, i32)> = orbits.iter().map(|o| (o.2, o.3)).collect();
        let moved: Vec<(i32, i32)> = RELOCATIONS.iter().map(|r| r.0).collect();
        list.retain(|c| !moved.contains(c));
        for &(x, before) in RELOCATIONS.iter().rev() {
            let at = list
                .iter()
                .position(|&c| c == before)
                .expect("relocation target");
            list.insert(at, x);
        }
        for (x, y) in list {
            let ring = ring_of(x, y) as u8;
            let s = if 2 * y <= x { 0 } else { 1 };
            let (mut a, mut b) = (x, y);
            for k in 0..6 {
                entries.push(SpiralEntry {
                    dx: a as i16,
                    dy: b as i16,
                    ring,
                    dir: ((s + k) % 6) as u8,
                });
                (a, b) = rotate(a, b);
            }
        }
        let mut first = vec![0usize; SPIRAL_MAX_RING as usize + 2];
        let mut r = 0usize;
        for (i, e) in entries.iter().enumerate() {
            while r < e.ring as usize {
                r += 1;
                first[r] = i;
            }
        }
        for f in first.iter_mut().skip(r + 1) {
            *f = entries.len();
        }
        Self { entries, first }
    }

    pub fn get() -> &'static Spiral {
        static S: OnceLock<Spiral> = OnceLock::new();
        S.get_or_init(Spiral::build)
    }

    pub fn first(&self, ring: usize) -> usize {
        self.first[ring]
    }

    /// Index of the last entry of `ring`.
    pub fn last(&self, ring: usize) -> usize {
        self.first[ring + 1] - 1
    }

    /// Entries of rings 0..=ring.
    pub fn up_to(&self, ring: usize) -> &[SpiralEntry] {
        &self.entries[..self.first[ring + 1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spiral_matches_spec() {
        let s = Spiral::get();
        assert_eq!(s.entries.len(), 19825);
        for (r, last) in [
            (6, 126),
            (31, 3468),
            (32, 3690),
            (33, 3942),
            (34, 4188),
            (37, 4944),
            (38, 5208),
            (40, 5796),
            (44, 7002),
        ] {
            assert_eq!(s.last(r), last, "Last({r})");
        }
        let max_hd = |r: usize| {
            s.up_to(r)
                .iter()
                .map(|e| hex_dist(e.dx as i32, e.dy as i32))
                .max()
                .unwrap()
        };
        for (r, m) in [
            (7, 8),
            (13, 14),
            (20, 23),
            (32, 36),
            (33, 38),
            (37, 42),
            (40, 46),
        ] {
            assert_eq!(max_hd(r), m, "MaxGridDistance({r})");
        }
    }

    #[test]
    fn rings_and_directions() {
        assert_eq!(hex_ring(1), DIRS.to_vec());
        assert_eq!((0..=3).map(|r| hex_ring(r).len()).sum::<usize>(), 37);
        assert_eq!(direction_of(2, 1), 1);
        assert_eq!(direction_of(1, 2), 2);
        for (d, &(dx, dy)) in DIRS.iter().enumerate() {
            assert_eq!(direction_of(dx, dy) as usize, d);
        }
        assert_eq!(hex_dist(3, -2), 5);
        assert_eq!(hex_dist(3, 2), 3);
    }

    #[test]
    fn rng_sequence() {
        let mut r = crate::rng::Rand16::new(crate::rng::Rand16::GAME_SEED);
        let s1 = 290_671u32.wrapping_mul(1_812_433_253).wrapping_add(1);
        assert_eq!(r.next(), s1 >> 16);
    }
}

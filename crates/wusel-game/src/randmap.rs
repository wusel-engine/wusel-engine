//! Random maps: the engine's own generator behind the original's parameters and
//! map key. A map key (8 characters) encodes the parameters; `generate` turns
//! them into an ordinary in-memory map file, so menus, the game, savegames and
//! network games treat a random map like any other. Maps are named `RD_<key>`.
//!
//! The original's generator is `wusel-mapkeys`; the same key gives another map
//! there. Its maps are called `RD_<key>.s4world`, and `open_map` here opens
//! both. This one stays for older savegames and replays, for the mirrored
//! maps of more than 8 players, and where Settlers IV is not installed.
//!
//! Integers only and one seeded RNG: every machine generates the same map from
//! the same key (network games send only the name).
//!
//! Layout: land inside a sea margin; one start area per player on a ring
//! around the centre (mirrored maps: generated for a part of the map and
//! mirrored); near every start a free grass area, a mountain with coal,
//! iron and stone, a forest, quarry rocks and a small desert patch.
//! Terrain follows the chain of terrain types that have transition
//! textures: sea depths 7…0, beach 48, grass 16, mountain foot 17, rock
//! edge 33, rock 32, snow edge 35, 129, snow 128; neighbours are at most
//! one step apart on it.

use wusel_formats::map::{kind, write_map};

/// The key's parameters (4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// 0 ..= 999 999.
    pub seed: u32,
    /// 256 ..= 1024, a multiple of 64.
    pub size: u32,
    /// Land mass in percent, 10 ..= 90, a multiple of 10.
    pub land: u32,
    /// Mineral resources: 5 small, 10 medium, 15 large.
    pub minerals: u32,
    /// Bit 0: mirror across x = y (short diagonal), bit 1: across the other.
    pub mirror: u32,
    /// 1 ..= [`crate::MAX_PLAYERS`]; the original generator stops at 8.
    pub players: u32,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            seed: 0,
            size: 512,
            land: 70,
            minerals: 10,
            mirror: 0,
            players: 2,
        }
    }
}

const DIGITS: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

impl Params {
    pub fn valid(&self) -> bool {
        (1..=crate::MAX_PLAYERS as u32).contains(&self.players)
            && (1..=15).contains(&self.minerals)
            && self.size % 64 == 0
            && (256..=1024).contains(&self.size)
            && self.mirror < 4
            && self.land % 10 == 0
            && (10..=90).contains(&self.land)
            && self.seed < 1_000_000
            // room for everybody on the ring of start positions
            && (self.players <= 8 || self.size >= 40 * self.players)
    }

    /// The 8-character map key, least significant digit first.
    pub fn key(&self) -> String {
        let players = self.players as u64 - 1;
        let v: u64 = players & 7
            | ((self.minerals as u64 / 5).saturating_sub(1) & 3) << 3
            | ((self.size as u64 / 64 - 4) & 15) << 5
            | (self.mirror as u64 & 3) << 9
            | ((self.land as u64 / 10 - 1) & 15) << 11
            | (self.seed as u64 & 0xF_FFFF) << 15
            // zero in the original's keys
            | (players >> 3) << 35;
        (0..8).map(|i| DIGITS[((v >> (5 * i)) & 31) as usize] as char).collect()
    }

    /// Parameters of a key (its first 8 characters), if valid.
    pub fn from_key(key: &str) -> Option<Params> {
        let k = key.as_bytes();
        if k.len() < 8 {
            return None;
        }
        let mut v = 0u64;
        for (i, &c) in k[..8].iter().enumerate() {
            let c = c.to_ascii_uppercase();
            let d = match c {
                b'0'..=b'9' => c - b'0',
                b'A'..=b'V' => c - b'A' + 10,
                _ => return None,
            };
            v |= (d as u64) << (5 * i);
        }
        let p = Params {
            players: ((v & 7) | (v >> 35) << 3) as u32 + 1,
            minerals: (((v >> 3) & 3) as u32 + 1) * 5,
            size: (((v >> 5) & 15) as u32 + 4) * 64,
            mirror: ((v >> 9) & 3) as u32,
            land: (((v >> 11) & 15) as u32 + 1) * 10,
            seed: ((v >> 15) & 0xF_FFFF) as u32,
        };
        p.valid().then_some(p)
    }
}

/// The key of a random-map name: `RD_<key>`, `[<key>]` or `<<key>>`; a
/// path or a `.map`/`.sav` extension is ignored, and so is that of the
/// original's maps (`RD_<key>.s4world`, see [`open_map`]).
pub fn key_of_name(name: &str) -> Option<&str> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let base = base
        .strip_suffix(".map")
        .or_else(|| base.strip_suffix(".sav"))
        .or_else(|| base.strip_suffix(wusel_mapkeys::ENDING)?.strip_suffix('.'))
        .unwrap_or(base);
    if let Some(k) = base.strip_prefix("RD_") {
        return Some(k);
    }
    for (a, b) in [('[', ']'), ('<', '>')] {
        if let Some(k) = base.strip_prefix(a).and_then(|s| s.strip_suffix(b)) {
            return Some(k);
        }
    }
    None
}

/// The map name of a key: `RD_<key>`.
pub fn name_of(p: &Params) -> String {
    format!("RD_{}", p.key())
}

/// What a new map with these settings is opened as: the original's own if the
/// original can make it, else ours.
pub fn path_of(p: &Params) -> std::path::PathBuf {
    let name = name_of(p);
    match name.parse::<wusel_mapkeys::Key>() {
        Ok(key) => key.path(),
        Err(_) => name.into(),
    }
}

/// Whether a path stands for a random map and no file has to be there.
pub fn is_name(path: &std::path::Path) -> bool {
    wusel_mapkeys::Key::from_path(path).is_some() || key_of_name(&path.to_string_lossy()).and_then(Params::from_key).is_some()
}

/// The map file of a random-map path (`…/RD_<key>`), or None.
pub fn map_for_path(path: &std::path::Path) -> Option<wusel_formats::map::MapFile> {
    if let Some(map) = wusel_mapkeys::open(path) {
        return map.ok();
    }
    let p = Params::from_key(key_of_name(&path.to_string_lossy())?)?;
    wusel_formats::map::MapFile::parse(generate(&p)).ok()
}

/// Open a map: a random-map name is generated (by the original's generator or
/// by ours, as its ending says), anything else read.
pub fn open_map(path: &std::path::Path) -> wusel_formats::Result<wusel_formats::map::MapFile> {
    if let Some(map) = wusel_mapkeys::open(path) {
        return map;
    }
    if let Some(k) = key_of_name(&path.to_string_lossy()) {
        let p = Params::from_key(k)
            .ok_or_else(|| wusel_formats::Error::Invalid(format!("invalid map key {k}")))?;
        return wusel_formats::map::MapFile::parse(generate(&p));
    }
    wusel_formats::map::MapFile::open(path)
}

// ---- deterministic helpers ----

struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Rng {
        Rng(mix(seed ^ 0x9E37_79B9) | 1)
    }
    fn next(&mut self) -> u32 {
        // xorshift32
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u32) -> u32 {
        if n == 0 { 0 } else { self.next() % n }
    }
}

fn mix(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}

/// Value noise 0..=1023 at (x, y) on a lattice of `cell` cells.
fn noise(seed: u32, x: i32, y: i32, cell: i32) -> i32 {
    let (ix, iy) = (x.div_euclid(cell), y.div_euclid(cell));
    let (fx, fy) = (x.rem_euclid(cell) * 256 / cell, y.rem_euclid(cell) * 256 / cell);
    let v = |a: i32, b: i32| (mix(seed ^ mix((a as u32).wrapping_mul(73_856_093) ^ (b as u32).wrapping_mul(19_349_663))) & 1023) as i32;
    // smoothstep on 0..256
    let s = |t: i32| t * t * (768 - 2 * t) / 65_536;
    let (sx, sy) = (s(fx), s(fy));
    let top = v(ix, iy) * (256 - sx) + v(ix + 1, iy) * sx;
    let bot = v(ix, iy + 1) * (256 - sx) + v(ix + 1, iy + 1) * sx;
    (top * (256 - sy) + bot * sy) >> 16
}

/// Fractal noise 0..=1023: four octaves from `base` cells down.
fn fbm(seed: u32, x: i32, y: i32, base: i32) -> i32 {
    let mut sum = 0;
    let mut cell = base.max(8);
    for (o, w) in [8, 4, 2, 1].into_iter().enumerate() {
        sum += noise(seed.wrapping_add(o as u32 * 1013), x, y, cell.max(2)) * w;
        cell /= 2;
    }
    sum / 15
}

/// Cell neighbours (the six directions of the map grid).
const DIRS: [(i32, i32); 6] = [(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];

fn hex_dist(a: (i32, i32), b: (i32, i32)) -> i32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if (dx >= 0) == (dy >= 0) { dx.abs().max(dy.abs()) } else { dx.abs() + dy.abs() }
}

struct Grid {
    n: i32,
}

impl Grid {
    fn idx(&self, x: i32, y: i32) -> usize {
        (y * self.n + x) as usize
    }
    fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.n && y < self.n
    }
    fn xy(&self, i: usize) -> (i32, i32) {
        (i as i32 % self.n, i as i32 / self.n)
    }
    /// Multi-source distance (in steps) from every cell where `src`, only
    /// through cells where `pass`; unreachable = i32::MAX.
    fn bfs(&self, src: impl Fn(usize) -> bool, pass: impl Fn(usize) -> bool) -> Vec<i32> {
        let cells = (self.n * self.n) as usize;
        let mut d = vec![i32::MAX; cells];
        let mut q = std::collections::VecDeque::new();
        for (i, di) in d.iter_mut().enumerate() {
            if src(i) {
                *di = 0;
                q.push_back(i);
            }
        }
        while let Some(i) = q.pop_front() {
            let (x, y) = self.xy(i);
            for (dx, dy) in DIRS {
                let (qx, qy) = (x + dx, y + dy);
                if !self.inside(qx, qy) {
                    continue;
                }
                let j = self.idx(qx, qy);
                if d[j] == i32::MAX && pass(j) {
                    d[j] = d[i] + 1;
                    q.push_back(j);
                }
            }
        }
        d
    }
}

/// Mirror images of a cell (bit 0 across x = y, bit 1 across x + y = n
/// − 1).
fn mirror_a(n: i32, (x, y): (i32, i32)) -> (i32, i32) {
    let _ = n;
    (y, x)
}
fn mirror_b(n: i32, (x, y): (i32, i32)) -> (i32, i32) {
    (n - 1 - y, n - 1 - x)
}

/// Copy the generated half (quarter) onto the other one.
fn mirror_field<T: Copy>(g: &Grid, mirror: u32, f: &mut [T]) {
    let n = g.n;
    if mirror & 1 != 0 {
        for y in 0..n {
            for x in 0..n {
                if x < y {
                    let (sx, sy) = mirror_a(n, (x, y));
                    f[g.idx(x, y)] = f[g.idx(sx, sy)];
                }
            }
        }
    }
    if mirror & 2 != 0 {
        for y in 0..n {
            for x in 0..n {
                if x + y > n - 1 {
                    let (sx, sy) = mirror_b(n, (x, y));
                    f[g.idx(x, y)] = f[g.idx(sx, sy)];
                }
            }
        }
    }
}

fn in_domain(n: i32, mirror: u32, (x, y): (i32, i32)) -> bool {
    (mirror & 1 == 0 || x >= y) && (mirror & 2 == 0 || x + y <= n - 1)
}

/// Terrain chain (module doc): level → terrain type.
const CHAIN: [u8; 16] = [7, 6, 5, 4, 3, 2, 1, 0, 48, 16, 17, 33, 32, 35, 129, 128];
const L_SHORE: u8 = 7; // terrain 0
const L_BEACH: u8 = 8;
const L_GRASS: u8 = 9;

// objects
const TREES: [u8; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]; // TREE01A … TREE05B
const STONES: std::ops::RangeInclusive<u8> = 127..=134; // STONEMINE1_03 … _10
const GRASS_TUFTS: std::ops::RangeInclusive<u8> = 76..=85;
const FLOWERS: std::ops::RangeInclusive<u8> = 184..=188;
const BUSHES: std::ops::RangeInclusive<u8> = 43..=49;
const MUSHROOMS: std::ops::RangeInclusive<u8> = 181..=183;
const BRANCHES: std::ops::RangeInclusive<u8> = 174..=177;
const DESERT_DECO: [u8; 5] = [52, 53, 178, 179, 180];
const SEAWEED: std::ops::RangeInclusive<u8> = 163..=165;
const REED: std::ops::RangeInclusive<u8> = 166..=168;

// resources
const RES_FISH: u8 = 0x00;
const RES_COAL: u8 = 0x10;
const RES_IRON: u8 = 0x20;
const RES_GOLD: u8 = 0x30;
const RES_SULFUR: u8 = 0x40;
const RES_STONE: u8 = 0x50;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Obj {
    None,
    Tree(u8),
    Stone(u8),
    Deco(u8),
}

/// The generated map's start positions (also in the players chunk).
pub fn start_positions(p: &Params) -> Vec<(i32, i32)> {
    starts(p, &mut Rng::new(p.seed))
}

fn starts(p: &Params, rng: &mut Rng) -> Vec<(i32, i32)> {
    let n = p.size as i32;
    let c = n / 2;
    let count = p.players.max(1) as i64;
    // ring radius in sheared screen space (u = x − y/2, v = y·√3/2); the
    // diamond's inscribed circle has radius 0.433·n
    let r = if count == 1 { 0 } else { (n as i64) * (22 + 2 * count.min(6)) / 100 };
    // even count: rotated so the ring is symmetric about both diagonals
    let turn = if p.mirror == 0 { rng.below(3600) as i64 } else { 0 };
    let step = 3600 / count;
    let mut out: Vec<(i32, i32)> = (0..count)
        .map(|k| {
            let a = 600 + step * k + step / 2 + turn; // tenths of a degree
            let (s, co) = sin_cos(a);
            let u = r * co / 1024;
            let v = r * s / 1024;
            // back to cells: y = v / (√3/2), x = u + y/2
            let y = v * 1182 / 1024;
            let x = u + y / 2;
            ((c as i64 + x) as i32, (c as i64 + y) as i32)
        })
        .collect();
    if p.mirror != 0 {
        // keep the generated part and complete it with the mirror images
        let mut keep: Vec<(i32, i32)> =
            out.iter().copied().filter(|&q| in_domain(n, p.mirror, q)).collect();
        for (bit, f) in [(1u32, mirror_a as fn(i32, (i32, i32)) -> (i32, i32)), (2, mirror_b)] {
            if p.mirror & bit != 0 {
                let imgs: Vec<_> = keep.iter().map(|&q| f(n, q)).collect();
                for q in imgs {
                    if !keep.iter().any(|&k| hex_dist(k, q) < 8) {
                        keep.push(q);
                    }
                }
            }
        }
        // in ring order
        keep.sort_by_key(|&(x, y)| angle_key(x - c, y - c));
        keep.truncate(count as usize);
        out = keep;
    }
    out
}

/// Sort key of a direction (screen angle order).
fn angle_key(dx: i32, dy: i32) -> i64 {
    let u = (2 * dx - dy) as i64;
    let v = dy as i64 * 1773 / 1024; // 2·(√3/2)
    // pseudo-angle in 0..4 without trigonometry
    let (au, av) = (u.abs(), v.abs());
    let t = if au + av == 0 { 0 } else { av * 1000 / (au + av) };
    match (u >= 0, v >= 0) {
        (true, true) => t,
        (false, true) => 2000 - t,
        (false, false) => 2000 + t,
        (true, false) => 4000 - t,
    }
}

/// sin, cos of an angle in tenths of a degree, scaled by 1024 (integer table
/// interpolation, identical everywhere).
fn sin_cos(a: i64) -> (i64, i64) {
    // sin(k·5°)·1024 for k = 0..=18
    const S: [i64; 19] = [0, 89, 178, 265, 350, 433, 512, 587, 658, 724, 784, 839, 887, 928, 962, 989, 1008, 1020, 1024];
    let sin = |a: i64| -> i64 {
        let a = a.rem_euclid(3600);
        let (q, r) = (a / 900, a % 900);
        let quarter = |r: i64| {
            let (k, f) = ((r / 50) as usize, r % 50);
            let lo = S[k];
            let hi = S[(k + 1).min(18)];
            lo + (hi - lo) * f / 50
        };
        match q {
            0 => quarter(r),
            1 => quarter(900 - r),
            2 => -quarter(r),
            _ => -quarter(900 - r),
        }
    };
    (sin(a), sin(a + 900))
}

/// Generate the map file of `p` (chunks 1, 2, 3, 4, 6, 13).
pub fn generate(p: &Params) -> Vec<u8> {
    let n = p.size as i32;
    let g = Grid { n };
    let cells = (n * n) as usize;
    let mut rng = Rng::new(p.seed);
    let starts = starts(p, &mut rng);
    let seed = mix(p.seed.wrapping_mul(2_654_435_761) ^ p.size ^ (p.land << 12));
    let center = (n / 2, n / 2);

    // per player: where its mountain and forest lie (outward from the centre)
    let outward = |s: (i32, i32), dist: i32, turn: i32| -> (i32, i32) {
        let (dx, dy) = (s.0 - center.0, s.1 - center.1);
        let len = hex_dist((0, 0), (dx, dy)).max(1);
        // rotate the outward direction by `turn` sixths (approximately)
        let (mut ux, mut uy) = (dx * dist / len, dy * dist / len);
        if p.players == 1 {
            (ux, uy) = (dist, 0);
        }
        for _ in 0..turn.rem_euclid(6) {
            // 60° on the cell grid: (x, y) → (x − y, x)
            (ux, uy) = (ux - uy, ux);
        }
        (s.0 + ux, s.1 + uy)
    };
    let mountain_at: Vec<(i32, i32)> = starts.iter().map(|&s| outward(s, 24, 0)).collect();
    let forest_at: Vec<(i32, i32)> = starts.iter().map(|&s| outward(s, 15, 2)).collect();
    // inside the flattened start area (heights below), so stonecutters find room
    let quarry_at: Vec<(i32, i32)> = starts.iter().map(|&s| outward(s, 10, -2)).collect();
    let desert_at: Vec<(i32, i32)> = starts.iter().map(|&s| outward(s, 20, 3)).collect();
    let near = |x: i32, y: i32, pts: &[(i32, i32)]| pts.iter().map(|&q| hex_dist((x, y), q)).min().unwrap_or(i32::MAX);

    // ---- land and sea ----
    let margin = if n >= 512 { 48 } else { 32 + n / 32 };
    let edge = |x: i32, y: i32| x.min(y).min(n - 1 - x).min(n - 1 - y);
    let base = n / 4;
    let mut score = vec![0i32; cells];
    for y in 0..n {
        for x in 0..n {
            let mut s = fbm(seed, x, y, base);
            let ds = near(x, y, &starts);
            if ds < 30 {
                s += 900;
            } else if ds < 70 {
                s += 900 * (70 - ds) / 40;
            }
            let e = edge(x, y);
            if e < margin {
                s -= 4000;
            } else if e < margin + 24 {
                s -= (margin + 24 - e) * 25;
            }
            score[g.idx(x, y)] = s;
        }
    }
    // the threshold that leaves `land` percent of the inner area as land
    let threshold = {
        let mut inner: Vec<i32> =
            (0..cells).filter(|&i| { let (x, y) = g.xy(i); edge(x, y) >= margin }).map(|i| score[i]).collect();
        inner.sort_unstable();
        let k = inner.len() * (100 - p.land as usize) / 100;
        inner.get(k.min(inner.len().saturating_sub(1))).copied().unwrap_or(0)
    };
    let mut land: Vec<bool> = score.iter().map(|&s| s > threshold).collect();
    // no lakes of a few cells, no specks of land
    for _ in 0..2 {
        let prev = land.clone();
        for i in 0..cells {
            let (x, y) = g.xy(i);
            let c = DIRS
                .iter()
                .filter(|&&(dx, dy)| g.inside(x + dx, y + dy) && prev[g.idx(x + dx, y + dy)])
                .count();
            if c >= 5 {
                land[i] = true;
            } else if c <= 1 {
                land[i] = false;
            }
            if edge(x, y) < 4 {
                land[i] = false;
            }
        }
    }
    // land bridges between neighbouring starts that the sea separates
    // (unless islands are wanted): a winding strip, a little wider inland
    if p.land >= 40 && starts.len() > 1 {
        for k in 0..starts.len() {
            let (a, b) = (starts[k], starts[(k + 1) % starts.len()]);
            if !g.inside(a.0, a.1) || !g.inside(b.0, b.1) {
                continue;
            }
            let reach = g.bfs(|i| i == g.idx(a.0, a.1), |i| land[i]);
            if reach[g.idx(b.0, b.1)] != i32::MAX {
                continue;
            }
            let steps = hex_dist(a, b).max(1);
            let wobble = (rng.below(2) as i32 * 2 - 1) * steps / 5;
            for t in 0..=steps {
                // a quadratic bend sideways
                let bend = wobble * 4 * t * (steps - t) / (steps * steps).max(1);
                let (cx, cy) = (a.0 + (b.0 - a.0) * t / steps + bend, a.1 + (b.1 - a.1) * t / steps - bend);
                let r = 5 + (noise(seed ^ 0xB81D, cx, cy, 16) * 4 / 1023);
                for dy in -r..=r {
                    for dx in -r..=r {
                        let (x, y) = (cx + dx, cy + dy);
                        if g.inside(x, y) && hex_dist((0, 0), (dx, dy)) <= r && edge(x, y) >= margin / 2 {
                            land[g.idx(x, y)] = true;
                        }
                    }
                }
            }
        }
    }
    mirror_field(&g, p.mirror, &mut land);
    let to_water = g.bfs(|i| !land[i], |i| land[i]);
    let to_land = g.bfs(|i| land[i], |i| !land[i]);

    // ---- mountains and snow ----
    let mseed = seed ^ 0xA5A5_1234;
    let mut mscore = vec![i32::MIN; cells];
    for i in 0..cells {
        if !land[i] || to_water[i] < 6 {
            continue;
        }
        let (x, y) = g.xy(i);
        // blobs and ridges
        let f = fbm(mseed, x, y, n / 6);
        let ridge = 1023 - 2 * (fbm(mseed ^ 0x77, x, y, n / 5) - 512).abs();
        let mut m = (f + ridge) / 2;
        let dm = near(x, y, &mountain_at);
        if dm < 9 {
            m += 700;
        } else if dm < 14 {
            m += 700 * (14 - dm) / 5;
        }
        let ds = near(x, y, &starts);
        if ds < 15 || near(x, y, &forest_at) < 8 || near(x, y, &quarry_at) < 6 || near(x, y, &desert_at) < 8 {
            continue;
        }
        mscore[i] = m;
    }
    let mthreshold = {
        let mut v: Vec<i32> = (0..cells).filter(|&i| land[i]).map(|i| mscore[i]).filter(|&m| m != i32::MIN).collect();
        v.sort_unstable();
        // about a fifth of the land
        let land_cells = land.iter().filter(|&&l| l).count();
        let k = v.len().saturating_sub(land_cells / 5);
        v.get(k).copied().unwrap_or(i32::MAX)
    };
    // the players' own mountains have a minimum size whatever the noise says
    let mut mountain: Vec<bool> = (0..cells)
        .map(|i| {
            let (x, y) = g.xy(i);
            mscore[i] != i32::MIN && (mscore[i] >= mthreshold || near(x, y, &mountain_at) <= 8)
        })
        .collect();
    mirror_field(&g, p.mirror, &mut mountain);
    // depth into the mountains: 1 = foot (17), 2 = edge (33), 3+ = rock
    let mdepth = g.bfs(|i| !mountain[i], |i| mountain[i]);
    let peak_limit = (n / 15 + 80) as i32;
    // snow on the highest parts of large mountains, not on the players' own
    let snow_from = {
        let mut v: Vec<i32> = (0..cells).filter(|&i| mountain[i]).map(|i| mscore[i]).collect();
        v.sort_unstable();
        v.get(v.len() * 85 / 100).copied().unwrap_or(i32::MAX)
    };
    let mut snow: Vec<bool> = (0..cells)
        .map(|i| {
            let (x, y) = g.xy(i);
            mountain[i] && mdepth[i] >= 6 && mscore[i] >= snow_from && near(x, y, &mountain_at) > 16
        })
        .collect();
    mirror_field(&g, p.mirror, &mut snow);
    let sdepth = g.bfs(|i| !snow[i], |i| snow[i]);

    // ---- terrain levels ----
    let mut level = vec![0u8; cells];
    for i in 0..cells {
        level[i] = if !land[i] {
            // open sea 7 … shore 0
            L_SHORE - (to_land[i] - 1).clamp(0, 7) as u8
        } else if to_water[i] == 1 {
            L_BEACH
        } else if mountain[i] {
            if snow[i] {
                12 + sdepth[i].min(3) as u8
            } else {
                L_GRASS + mdepth[i].min(3) as u8
            }
        } else {
            L_GRASS
        };
    }
    let mut terrain: Vec<u8> = level.iter().map(|&l| CHAIN[l as usize]).collect();
    // desert patches: a core of desert (64), edge 65, grass side 20
    let desert_src: Vec<bool> = (0..cells)
        .map(|i| {
            let (x, y) = g.xy(i);
            level[i] == L_GRASS && near(x, y, &desert_at) <= 4
        })
        .collect();
    {
        let grass_only = g.bfs(|i| level[i] != L_GRASS, |_| true);
        let ddist = g.bfs(|i| desert_src[i], |i| level[i] == L_GRASS);
        for i in 0..cells {
            if level[i] != L_GRASS || grass_only[i] < 2 {
                continue;
            }
            terrain[i] = match ddist[i] {
                0 if grass_only[i] >= 4 => 64,
                0 | 1 if grass_only[i] >= 3 => 65,
                0..=2 => 20,
                _ => terrain[i],
            };
        }
        // a desert core cell next to something other than 65/64 becomes 65,
        // a 65 next to grass becomes 20 (keep the chain 16-20-65-64)
        for _ in 0..2 {
            let prev = terrain.clone();
            for i in 0..cells {
                let (x, y) = g.xy(i);
                let nb = |pred: &dyn Fn(u8) -> bool| {
                    DIRS.iter().any(|&(dx, dy)| g.inside(x + dx, y + dy) && pred(prev[g.idx(x + dx, y + dy)]))
                };
                match prev[i] {
                    64 if nb(&|t| t != 64 && t != 65) => terrain[i] = 65,
                    65 if nb(&|t| t != 64 && t != 65 && t != 20) => terrain[i] = 20,
                    _ => {}
                }
            }
        }
    }
    mirror_field(&g, p.mirror, &mut terrain);

    // ---- heights ----
    let hseed = seed ^ 0x5EED_0001;
    let mut height = vec![0i32; cells];
    for i in 0..cells {
        let (x, y) = g.xy(i);
        let hills = fbm(hseed, x, y, n / 8) * 28 / 1023;
        height[i] = if !land[i] {
            4
        } else if mountain[i] {
            let k = mdepth[i].min(40);
            (24 + hills + k * 7 + (mscore[i].max(0) - mthreshold.max(0)).max(0) / 40).min(peak_limit)
        } else {
            8 + to_water[i].min(10) * 2 + hills
        };
    }
    // flat start areas
    for &s in &starts {
        if !g.inside(s.0, s.1) {
            continue;
        }
        let h0 = height[g.idx(s.0, s.1)].clamp(16, 60);
        for dy in -14..=14 {
            for dx in -14..=14 {
                let (x, y) = (s.0 + dx, s.1 + dy);
                let d = hex_dist((0, 0), (dx, dy));
                if !g.inside(x, y) || d > 14 || !land[g.idx(x, y)] {
                    continue;
                }
                let i = g.idx(x, y);
                height[i] = if d <= 8 { h0 } else { (h0 * (14 - d) + height[i] * (d - 8)) / 6 };
            }
        }
    }
    // neighbours at most 8 apart (lowering only; converges)
    for _ in 0..64 {
        let mut changed = false;
        for pass in 0..2 {
            for k in 0..cells {
                let i = if pass == 0 { k } else { cells - 1 - k };
                let (x, y) = g.xy(i);
                for (dx, dy) in DIRS {
                    if g.inside(x + dx, y + dy) {
                        let j = g.idx(x + dx, y + dy);
                        if height[i] > height[j] + 8 {
                            height[i] = height[j] + 8;
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    mirror_field(&g, p.mirror, &mut height);

    // ---- resources ----
    let m = p.minerals.clamp(1, 15);
    let amount = |rng: &mut Rng| (m + rng.below(16 - m)).min(15) as u8;
    let mut res = vec![0u8; cells];
    let minable = |i: usize| terrain[i] == 17 || (32..=47).contains(&terrain[i]);
    // every player's own mountain: coal, iron and stone, 16 cells each
    for &c in &mountain_at {
        if !g.inside(c.0, c.1) {
            continue;
        }
        let from = g.bfs(|i| i == g.idx(c.0, c.1), |i| mountain[i]);
        let mut order: Vec<usize> = (0..cells).filter(|&i| from[i] != i32::MAX && minable(i) && res[i] == 0).collect();
        order.sort_by_key(|&i| (from[i], i));
        for (k, &i) in order.iter().take(48).enumerate() {
            res[i] = [RES_COAL, RES_IRON, RES_STONE][k / 16] | amount(&mut rng);
        }
    }
    // scattered deposits elsewhere
    let chance = 250 - 10 * m;
    for i in 0..cells {
        if !minable(i) || res[i] != 0 || rng.below(chance) != 0 {
            continue;
        }
        let r = rng.below(100);
        let kind = match r {
            0..=34 => RES_COAL,
            35..=59 => RES_IRON,
            60..=74 => RES_GOLD,
            75..=84 => RES_SULFUR,
            _ => RES_STONE,
        };
        // a small deposit around the cell
        let from = g.bfs(|j| j == i, |j| minable(j));
        let mut cl: Vec<usize> = (0..cells).filter(|&j| from[j] <= 2 && res[j] == 0).collect();
        cl.sort_by_key(|&j| (from[j], j));
        for &j in cl.iter().take(6 + rng.below(8) as usize) {
            res[j] = kind | amount(&mut rng);
        }
    }
    // fish in shallow water
    for i in 0..cells {
        if terrain[i] <= 6 && rng.below(3) != 0 {
            res[i] = RES_FISH | amount(&mut rng);
        }
    }

    // ---- objects ----
    let mut obj = vec![Obj::None; cells];
    let start_d: Vec<i32> = (0..cells).map(|i| { let (x, y) = g.xy(i); near(x, y, &starts) }).collect();
    let free_ring = |obj: &[Obj], i: usize, r: i32| -> bool {
        let (x, y) = g.xy(i);
        for dy in -r..=r {
            for dx in -r..=r {
                if hex_dist((0, 0), (dx, dy)) > r || !g.inside(x + dx, y + dy) {
                    continue;
                }
                if matches!(obj[g.idx(x + dx, y + dy)], Obj::Tree(_) | Obj::Stone(_)) {
                    return false;
                }
            }
        }
        true
    };
    let grass = |i: usize| terrain[i] == 16;
    let fseed = seed ^ 0x0F0F_7777;
    // forests: every player's, then noise forests
    for i in 0..cells {
        if !grass(i) || start_d[i] <= 10 || !in_domain(n, p.mirror, g.xy(i)) {
            continue;
        }
        let (x, y) = g.xy(i);
        let own = near(x, y, &forest_at) <= 9;
        let f = fbm(fseed, x, y, n / 10);
        let dense = own || f > 600;
        if dense && rng.below(100) < if own { 30 } else { 25 } && free_ring(&obj, i, 1) {
            obj[i] = Obj::Tree(TREES[rng.below(TREES.len() as u32) as usize]);
        } else if f > 560 && rng.below(100) < 6 && free_ring(&obj, i, 1) {
            obj[i] = Obj::Tree(TREES[rng.below(TREES.len() as u32) as usize]);
        }
    }
    // quarries: every player's three to four rocks, more near mountains
    for &q in &quarry_at {
        let mut placed = 0;
        for r in 0..9 {
            for dy in -r..=r {
                for dx in -r..=r {
                    let (x, y) = (q.0 + dx, q.1 + dy);
                    if placed >= 4 || !g.inside(x, y) || hex_dist((0, 0), (dx, dy)) != r {
                        continue;
                    }
                    let i = g.idx(x, y);
                    if grass(i) && start_d[i] > 6 && free_ring(&obj, i, 3) {
                        obj[i] = Obj::Stone(*STONES.end() - rng.below(3) as u8);
                        placed += 1;
                    }
                }
            }
        }
    }
    for i in 0..cells {
        if grass(i) && start_d[i] > 10 && mdepth[i] != i32::MAX && in_domain(n, p.mirror, g.xy(i)) {
            // next to mountains
            let (x, y) = g.xy(i);
            let by_mountain = DIRS.iter().any(|&(dx, dy)| {
                g.inside(x + 2 * dx, y + 2 * dy) && mountain[g.idx(x + 2 * dx, y + 2 * dy)]
            });
            if by_mountain && rng.below(60) == 0 && free_ring(&obj, i, 2) {
                obj[i] = Obj::Stone(STONES.start() + rng.below(8) as u8);
            }
        }
    }
    // decoration (not blocking)
    let pick = |rng: &mut Rng, r: &std::ops::RangeInclusive<u8>| r.start() + rng.below((r.end() - r.start() + 1) as u32) as u8;
    for i in 0..cells {
        if obj[i] != Obj::None || start_d[i] <= 6 || !in_domain(n, p.mirror, g.xy(i)) {
            continue;
        }
        let t = terrain[i];
        let roll = rng.below(1000);
        let (x, y) = g.xy(i);
        let in_forest = fbm(fseed, x, y, n / 10) > 620;
        obj[i] = match t {
            16 if roll < 10 => Obj::Deco(pick(&mut rng, &GRASS_TUFTS)),
            16 if roll < 14 => Obj::Deco(pick(&mut rng, &FLOWERS)),
            16 if roll < 18 => Obj::Deco(pick(&mut rng, &BUSHES)),
            16 if in_forest && roll < 30 => Obj::Deco(if roll % 2 == 0 { pick(&mut rng, &MUSHROOMS) } else { pick(&mut rng, &BRANCHES) }),
            64 | 65 if roll < 12 => Obj::Deco(DESERT_DECO[rng.below(5) as usize]),
            2..=5 if roll < 6 => Obj::Deco(pick(&mut rng, &SEAWEED)),
            0 if roll < 15 => Obj::Deco(pick(&mut rng, &REED)),
            _ => Obj::None,
        };
    }
    // the generated part, mirrored (objects then re-checked for room)
    if p.mirror != 0 {
        let src = obj.clone();
        for i in 0..cells {
            let q = g.xy(i);
            if in_domain(n, p.mirror, q) {
                continue;
            }
            let mut s = q;
            if p.mirror & 2 != 0 && s.0 + s.1 > n - 1 {
                s = mirror_b(n, s);
            }
            if p.mirror & 1 != 0 && s.0 < s.1 {
                s = mirror_a(n, s);
            }
            obj[i] = src[g.idx(s.0, s.1)];
        }
        // the mirror line: blocking objects must keep their room
        let snapshot = obj.clone();
        for i in 0..cells {
            if matches!(snapshot[i], Obj::Tree(_) | Obj::Stone(_)) {
                let r = if matches!(snapshot[i], Obj::Stone(_)) { 2 } else { 1 };
                obj[i] = Obj::None;
                if free_ring(&obj, i, r) {
                    obj[i] = snapshot[i];
                }
            }
        }
        mirror_field(&g, p.mirror, &mut res);
    }

    // ---- chunks ----
    let mut objects = vec![0u8; cells * 4];
    for i in 0..cells {
        let (x, y) = g.xy(i);
        let (id, centre, ring) = match obj[i] {
            Obj::Tree(o) => (o, 0x41, 0x40),
            Obj::Stone(o) => (o, 0x41, 0x41),
            Obj::Deco(o) => (o, 0, 0),
            Obj::None => (0, 0, 0),
        };
        objects[i * 4] = id;
        objects[i * 4 + 2] |= centre;
        if ring != 0 {
            for (dx, dy) in DIRS {
                if g.inside(x + dx, y + dy) {
                    objects[g.idx(x + dx, y + dy) * 4 + 2] |= ring;
                }
            }
        }
        objects[i * 4 + 3] = res[i];
    }
    let h = |x: i32, y: i32| height[g.idx(x.clamp(0, n - 1), y.clamp(0, n - 1))];
    let mut landscape = vec![0u8; cells * 4];
    for i in 0..cells {
        let (x, y) = g.xy(i);
        // precomputed lighting, as in the game's own maps
        let b = 8 + (h(x, y - 1) - h(x, y + 1)).div_euclid(2);
        landscape[i * 4] = height[i].clamp(0, 225) as u8;
        landscape[i * 4 + 1] = terrain[i];
        landscape[i * 4 + 2] = b.clamp(0, 15) as u8;
        landscape[i * 4 + 3] = 0x40;
    }
    let players = starts.len();
    let mut general = vec![0u8; 24];
    general[4..8].copy_from_slice(&(players as u32).to_le_bytes());
    general[8..12].copy_from_slice(&2u32.to_le_bytes());
    general[12..14].copy_from_slice(&(n as u16).to_le_bytes());
    // U0, U1 (free settle with AI possible), economy mode
    general[0x14..0x16].copy_from_slice(&0x013u16.to_le_bytes());
    let mut pl = Vec::with_capacity(players * 45);
    for &(x, y) in &starts {
        pl.extend_from_slice(&255u32.to_le_bytes());
        pl.extend_from_slice(&(x as u32).to_le_bytes());
        pl.extend_from_slice(&(y as u32).to_le_bytes());
        pl.extend_from_slice(&[0u8; 33]);
    }
    let mut teams = vec![0u8; 33 + 2 * players];
    for k in 0..players {
        teams[0x21 + 2 * k] = k as u8;
        teams[0x22 + 2 * k] = 0;
    }
    let preview = preview(&g, &terrain, &landscape);
    write_map(
        31,
        &[
            (kind::GENERAL, 0, 0, general),
            (kind::PLAYERS, 0, players as i32, pl),
            (kind::TEAMS, 0, players as i32, teams),
            (kind::PREVIEW, 0, 256, preview),
            (kind::OBJECTS, 0, n, objects),
            (kind::LANDSCAPE, 0, n, landscape),
        ],
    )
}

/// 256×256 RGB555 preview: terrain colours, lit by height.
fn preview(g: &Grid, terrain: &[u8], landscape: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(256 * 256 * 2);
    for py in 0..256 {
        for px in 0..256 {
            let (x, y) = (px * g.n / 256, py * g.n / 256);
            let i = g.idx(x, y);
            let (r, gr, b): (i32, i32, i32) = match terrain[i] {
                0..=8 => (4, 8 + 8 - terrain[i] as i32, 20 - terrain[i] as i32),
                48 => (26, 24, 14),
                16..=31 => (8, 18, 4),
                64..=65 => (26, 22, 10),
                32..=47 => (15, 14, 12),
                _ => (28, 28, 30),
            };
            let lit = landscape[i * 4 + 2] as i32 - 8;
            // the menu shows only the low four bits of each channel, as the
            // shipped previews hold them
            let c = |v: i32| ((v + lit) / 2).clamp(0, 15) as u16;
            let v = (c(r) << 10) | (c(gr) << 5) | c(b);
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_roundtrip() {
        let many = Params { seed: 123_456, size: 832, land: 50, minerals: 15, mirror: 3, players: 20 };
        assert_eq!(Params::from_key(&many.key()), Some(many));
        assert_eq!(Params::from_key(&Params { players: 32, ..many }.key()), None);
        let p = Params { players: 6, size: 640, ..many };
        let k = p.key();
        assert_eq!(k.len(), 8);
        assert!(k.ends_with('0'));
        assert_eq!(Params::from_key(&k), Some(p));
        assert_eq!(Params::from_key(&k.to_lowercase()), Some(p));
        assert_eq!(key_of_name(&format!("/x/RD_{k}")), Some(k.as_str()));
        assert_eq!(key_of_name(&format!("[{k}]")), Some(k.as_str()));
        assert_eq!(key_of_name("roman01.map"), None);
        assert!(Params::from_key("ZZZZZZZZ").is_none());
    }

    /// Terrain type pairs that have transition textures (landtex).
    fn allowed(a: u8, b: u8) -> bool {
        if a == b {
            return true;
        }
        let chain = |t: u8| CHAIN.iter().position(|&c| c == t);
        if let (Some(x), Some(y)) = (chain(a), chain(b)) {
            if x.abs_diff(y) == 1 || (x == 0 && y <= 3) || (y == 0 && x <= 3) {
                return true;
            }
        }
        matches!((a.min(b), a.max(b)), (0, 16) | (16, 20) | (20, 65) | (64, 65))
    }

    #[test]
    fn maps_are_deterministic_and_consistent() {
        for p in [
            Params { seed: 1, size: 256, land: 70, minerals: 10, mirror: 0, players: 2 },
            Params { seed: 77, size: 320, land: 30, minerals: 5, mirror: 1, players: 3 },
            Params { seed: 999_999, size: 256, land: 90, minerals: 15, mirror: 3, players: 4 },
            Params { seed: 12, size: 1024, land: 80, minerals: 10, mirror: 0, players: 20 },
        ] {
            let a = generate(&p);
            assert_eq!(a, generate(&p), "deterministic");
            let m = wusel_formats::map::MapFile::parse(a).unwrap();
            let l = m.landscape().unwrap();
            let n = l.w as i32;
            assert_eq!(m.players().unwrap().len(), p.players as usize);
            let mut bad = 0;
            for y in 0..n {
                for x in 0..n {
                    let t = l.tile(x as u32, y as u32);
                    for (dx, dy) in DIRS {
                        let (qx, qy) = (x + dx, y + dy);
                        if qx < 0 || qy < 0 || qx >= n || qy >= n {
                            continue;
                        }
                        let q = l.tile(qx as u32, qy as u32);
                        if !allowed(t.terrain, q.terrain) {
                            bad += 1;
                        }
                        assert!((t.height as i32 - q.height as i32).abs() <= 8);
                    }
                }
            }
            assert_eq!(bad, 0, "{p:?}: neighbours without a transition");
            for s in m.players().unwrap() {
                assert_eq!(l.tile(s.start.0, s.start.1).terrain, 16, "{p:?}: start on grass");
            }
        }
    }

    #[test]
    fn mirrored_starts_are_symmetric() {
        let p = Params { seed: 5, size: 384, land: 70, minerals: 10, mirror: 1, players: 4 };
        let s = start_positions(&p);
        assert_eq!(s.len(), 4);
        for &q in &s {
            assert!(s.contains(&mirror_a(384, q)), "{s:?}");
        }
    }
}

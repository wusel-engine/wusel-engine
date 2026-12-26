// SPDX-License-Identifier: GPL-3.0-or-later

//! Chance and noise in whole numbers.
//!
//! Every machine has to make the same map from the same recipe, so there are
//! no floating point numbers anywhere in this crate, and all chance comes from
//! here. None of these functions may ever give other numbers: old codes would
//! make other maps.

/// Scrambles a number so that close ones have nothing in common any more.
pub fn mix(x: u64) -> u64 {
    let x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let x = (x ^ x >> 30).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let x = (x ^ x >> 27).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ x >> 31
}

/// A number for a text: the seeds are words, and every step of the generator
/// has its own chance by its name.
pub fn hash(seed: u64, text: &str) -> u64 {
    let start = 0xcbf2_9ce4_8422_2325 ^ mix(seed);
    mix(text.bytes().fold(start, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)))
}

/// Chance of a place: does not depend on what was asked before.
pub fn at(seed: u64, place: usize) -> u32 {
    (mix(seed ^ (place as u64).wrapping_mul(0xd6e8_feb8_6659_fd93)) >> 32) as u32
}

#[derive(Debug, Clone)]
pub struct Random(u64);

impl Random {
    pub fn new(seed: u64) -> Self {
        Random(seed)
    }

    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        (mix(self.0) >> 32) as u32
    }

    /// 0 to `n` - 1.
    pub fn below(&mut self, n: usize) -> usize {
        ((u64::from(self.next()) * n.max(1) as u64) >> 32) as usize
    }

    /// Both ends are possible.
    pub fn between(&mut self, low: i32, high: i32) -> i32 {
        if high <= low { low } else { low + self.below((high - low + 1) as usize) as i32 }
    }

    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            list.swap(i, self.below(i + 1));
        }
    }
}

/// Sine × 1024 of an angle of which 1024 make a full turn. Good to about two
/// thousandths (Bhaskara's formula).
pub fn sin(angle: i32) -> i32 {
    let a = i64::from(angle.rem_euclid(1024));
    let (x, sign) = if a < 512 { (a, 1) } else { (a - 512, -1) };
    let p = x * (512 - x);
    (sign * 1024 * 16 * p / (5 * 512 * 512 - 4 * p)) as i32
}

pub fn cos(angle: i32) -> i32 {
    sin(angle + 256)
}

/// The angle of a way, see [`sin`]: where it crosses from one side to the other.
pub fn angle(x: i64, y: i64) -> i32 {
    let side = |a: i32| y * i64::from(cos(a)) - x * i64::from(sin(a));
    (0..1024).find(|&a| side(a) >= 0 && side(a + 1) < 0).unwrap_or(0)
}

pub fn root(n: i64) -> i32 {
    // the short numbers are much faster
    u32::try_from(n.max(0)).map_or_else(|_| n.isqrt() as i32, |n| n.isqrt() as i32)
}

/// Smooth noise over a plane that may repeat itself.
///
/// Values of a coarse grid with smooth transitions, several of them on top of
/// each other, each half as wide and high as the one before.
pub struct Noise {
    layers: Vec<NoiseLayer>,
}

struct NoiseLayer {
    seed: u64,
    x: Axis,
    y: Axis,
    height: i32,
    lean: Lean,
}

/// A plane that repeats: after `w` across, and after `h` down and `left` to
/// the left.
#[derive(Debug, Clone, Copy, Default)]
pub struct Period {
    pub w: i64,
    pub h: i64,
    pub left: i64,
}

/// For a plane that repeats further to the left: the lines of the grid lean a
/// little, so that whole fields fit there as well.
#[derive(Clone, Copy, Default)]
struct Lean {
    /// How far it leans over `down`.
    by: i64,
    down: i64,
    /// So many fields to the left the grid begins anew.
    fields: i64,
}

impl Lean {
    fn at(&self, y: i64) -> i64 {
        if self.by == 0 { 0 } else { (y * self.by).div_euclid(self.down) }
    }
}

struct Axis {
    /// Places are multiplied by this, so that a repeating plane needs no
    /// rounding.
    scale: i64,
    /// Width of a field of the grid after that.
    size: i64,
    /// After how many fields it repeats; 0 = never.
    count: i64,
    /// 1024 / size, in 2^24ths.
    part: i64,
}

impl Noise {
    /// `width`: size of the largest shapes. `smallest`: no finer than this.
    /// `period`: for a plane that repeats.
    pub fn new(seed: u64, width: i64, smallest: i64, period: Option<Period>) -> Self {
        let mut layers = Vec::new();
        let (mut width, mut height) = (width.max(256), 512);
        while layers.is_empty() || (width >= smallest && height >= 8) {
            let fit = |whole: i64| (whole, ((whole + width / 2) / width).max(1));
            let (x, y) = period.map_or(((width, 0), (width, 0)), |p| (fit(p.w), fit(p.h)));
            let lean = match period {
                Some(p) if p.left != 0 => {
                    let far = p.left * x.1;
                    let fields = (far + p.w / 2).div_euclid(p.w);
                    Lean { by: far - fields * p.w, down: p.h, fields }
                }
                _ => Lean::default(),
            };
            layers.push(NoiseLayer {
                seed: mix(seed ^ (layers.len() as u64) << 56),
                x: Axis::new(x.0, x.1),
                y: Axis::new(y.0, y.1),
                height,
                lean,
            });
            width /= 2;
            height /= 2;
        }
        Noise { layers }
    }

    /// About -1000 to 1000, most values near 0.
    pub fn get(&self, x: i64, y: i64) -> i32 {
        let mut sum = 0;
        for l in &self.layers {
            let (cy, sy) = l.y.split(y);
            let (cx, sx) = l.x.split_scaled(x * l.x.scale + l.lean.at(y));
            let corners = [l.value(cx, cy), l.value(cx + 1, cy), l.value(cx, cy + 1), l.value(cx + 1, cy + 1)];
            sum += (blend(corners, sx, sy) * l.height) >> 9;
        }
        sum * 5 / 8
    }

    /// To get the values of many points row by row, from the top to the bottom,
    /// with places from `low` to `high` across. Up to rounding the same as
    /// [`Noise::get`] for each of them, much faster.
    pub fn rows(&self, low: i64, high: i64) -> Rows<'_> {
        let layers = self.layers.iter().map(|l| {
            // (it leans by half a field at most)
            let more = if l.lean.by == 0 { 0 } else { l.x.size };
            let first = (low * l.x.scale - more).div_euclid(l.x.size);
            let count = (high * l.x.scale + more).div_euclid(l.x.size) - first + 2;
            Corners { layer: l, first, count, line: i64::MIN, above: Vec::new(), below: Vec::new() }
        });
        Rows { layers: layers.collect(), sums: Vec::new() }
    }
}

/// The values at the corners of one line of fields, so that a row of points
/// does not have to work them out again.
struct Corners<'a> {
    layer: &'a NoiseLayer,
    first: i64,
    count: i64,
    line: i64,
    above: Vec<i32>,
    below: Vec<i32>,
}

pub struct Rows<'a> {
    layers: Vec<Corners<'a>>,
    sums: Vec<i32>,
}

impl Rows<'_> {
    /// The values of points one step apart, beginning at a place.
    pub fn row(&mut self, x: i64, y: i64, out: &mut [i32]) {
        self.sums.clear();
        self.sums.resize(out.len(), 0);
        for c in &mut self.layers {
            let l = c.layer;
            let (line, sy) = l.y.split(y);
            if line != c.line {
                let (first, count) = (c.first, c.count);
                let values = |line: i64| (first..first + count).map(|x| l.value(x, line)).collect();
                c.above = if line == c.line.wrapping_add(1) { std::mem::take(&mut c.below) } else { values(line) };
                c.below = values(line + 1);
                c.line = line;
            }
            let step = 256 * l.x.scale;
            // places within a field as parts of 2^32
            let part = (1i64 << 52) / l.x.size;
            let dt = ((step * part) >> 20) as u32;
            let place = x * l.x.scale + l.lean.at(y);
            let mut field = place.div_euclid(l.x.size);
            let mut inside = place - field * l.x.size;
            let mut at = 0;
            while at < out.len() {
                let n = ((l.x.size - inside + step - 1) / step) as usize;
                let end = (at + n).min(out.len());
                let k = (field - c.first) as usize;
                let side = |k: usize| c.above[k] * (1024 - sy) + c.below[k] * sy;
                let (left, right) = (side(k), side(k + 1));
                let t0 = ((inside * part) >> 20) as u32;
                for (n, s) in self.sums[at..end].iter_mut().enumerate() {
                    let t = smooth((t0.wrapping_add((n as u32).wrapping_mul(dt)) >> 22) as i32);
                    *s += (((left * (1024 - t) + right * t) >> 20) * l.height) >> 9;
                }
                inside += (end - at) as i64 * step - l.x.size;
                field += 1;
                at = end;
            }
        }
        for (o, s) in out.iter_mut().zip(&self.sums) {
            *o = s * 5 / 8;
        }
    }
}

/// 3t² - 2t³ with 1024 for 1.
fn smooth(t: i32) -> i32 {
    (((t * t) >> 5) * (3072 - 2 * t)) >> 15
}

fn blend(c: [i32; 4], x: i32, y: i32) -> i32 {
    let left = c[0] * (1024 - y) + c[2] * y;
    let right = c[1] * (1024 - y) + c[3] * y;
    (left * (1024 - x) + right * x) >> 20
}

impl Axis {
    fn new(size: i64, count: i64) -> Self {
        let size = size.max(1);
        Axis { scale: count.max(1), size, count, part: (1024 << 24) / size }
    }

    /// The field a place lies in, and how far along in it, smoothed.
    fn split(&self, x: i64) -> (i64, i32) {
        self.split_scaled(x * self.scale)
    }

    fn split_scaled(&self, x: i64) -> (i64, i32) {
        let field = x.div_euclid(self.size);
        (field, smooth((((x - field * self.size) * self.part) >> 24) as i32))
    }

    fn wrap(&self, field: i64) -> i64 {
        if self.count == 0 { field } else { field.rem_euclid(self.count) }
    }
}

impl NoiseLayer {
    /// -1024 to 1023 at the corners of the fields.
    fn value(&self, x: i64, y: i64) -> i32 {
        let x = match self.lean.fields {
            0 => x,
            fields => x + fields * y.div_euclid(self.y.count.max(1)),
        };
        let place = (self.x.wrap(x) as u64) << 32 ^ (self.y.wrap(y) as u64 & 0xffff_ffff);
        (mix(self.seed ^ place.wrapping_mul(0x9e37_79b9_7f4a_7c15)) >> 53) as i32 - 1024
    }
}

/// Turns values into ranks from 0 to 9999: the share of points below. So a
/// share of the map can be asked for exactly whatever the noise looks like.
/// Points without a value (`i32::MIN`) stay without a rank (-1).
pub fn ranks(values: &[i32]) -> Vec<i32> {
    const FIELDS: usize = 1 << 14;
    let used = || values.iter().copied().filter(|&v| v != i32::MIN);
    let (Some(low), Some(high)) = (used().min(), used().max()) else { return vec![-1; values.len()] };
    let range = i64::from(high) - i64::from(low) + 1;
    let field = |v: i32| ((i64::from(v) - i64::from(low)) * FIELDS as i64 / range.max(FIELDS as i64)) as usize;
    let mut counts = vec![0u64; FIELDS];
    let mut all = 0u64;
    for v in used() {
        counts[field(v)] += 1;
        all += 1;
    }
    let mut below = 0;
    for c in &mut counts {
        let n = *c;
        *c = (below + n / 2) * 10_000 / all;
        below += n;
    }
    values.iter().map(|&v| if v == i32::MIN { -1 } else { counts[field(v)] as i32 }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_never_change() {
        assert_eq!(mix(0), 0xe220_a839_7b1d_cdaf);
        assert_eq!(hash(0, ""), mix(0xcbf2_9ce4_8422_2325 ^ mix(0)));
        assert_ne!(hash(1, "a"), hash(1, "b"));
        let mut r = Random::new(7);
        let first: Vec<usize> = (0..8).map(|_| r.below(100)).collect();
        assert_eq!(first, [1, 90, 58, 45, 24, 46, 32, 13]);
        let n = Noise::new(5, 64 * 256, 512, None);
        assert_eq!([n.get(0, 0), n.get(9999, 1234), n.get(-70_000, 5)], [558, 561, -178]);
    }

    #[test]
    fn angles() {
        assert_eq!([sin(0), sin(256), sin(512), sin(768), sin(-256)], [0, 1024, 0, -1024, -1024]);
        assert!((sin(128) - 724).abs() < 3 && (cos(128) - 724).abs() < 3);
        for a in 0..1024 {
            let r = root(i64::from(sin(a)).pow(2) + i64::from(cos(a)).pow(2));
            assert!((1018..=1030).contains(&r), "{a}: {r}");
        }
    }

    #[test]
    fn noise_is_even_and_repeats() {
        let (w, h) = (128 * 256, 128 * 222);
        for left in [0, 128 * 128, 96 * 128] {
            repeats(w, h, left);
        }
    }

    fn repeats(w: i64, h: i64, left: i64) {
        let n = Noise::new(3, 40 * 256, 512, Some(Period { w, h, left }));
        let (mut sum, mut most) = (0i64, 0);
        for k in 0..20_000 {
            let (x, y) = (k * 7919 % w, k * 104_729 % h);
            let v = n.get(x, y);
            assert_eq!(v, n.get(x + w, y));
            assert_eq!(v, n.get(x + left, y - h));
            assert!((v - n.get(x + 128, y)).abs() < 200, "smooth");
            sum += i64::from(v);
            most = most.max(v.abs());
        }
        let mut rows = n.rows(-3000, 80_000);
        for y in [5000, 5222, 60_000, 200] {
            let mut row = vec![0; 300];
            rows.row(-3000, y, &mut row);
            for (k, v) in row.into_iter().enumerate() {
                let other = n.get(-3000 + k as i64 * 256, y);
                assert!((v - other).abs() <= 4, "{k} {y}: {v} {other}");
            }
        }
        assert!((sum / 20_000).abs() < 250 && (300..=1300).contains(&most), "{sum} {most}");
    }

    #[test]
    fn shares_are_exact() {
        let values: Vec<i32> = (0..10_000).map(|i| at(1, i) as i32 / 3).collect();
        let r = ranks(&values);
        for share in [0, 100, 2500, 9000] {
            let n = r.iter().filter(|&&r| r < share).count() as i32;
            assert!((n - share).abs() < 20, "{n} {share}");
        }
        assert_eq!(ranks(&[5, i32::MIN, 5]), [5000, -1, 5000]);
        assert_eq!(ranks(&[i32::MIN]), [-1]);
    }
}

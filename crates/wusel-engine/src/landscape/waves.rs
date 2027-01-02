//! The waves of the ground "Wusel": nothing of them is a picture. Over the water lies a layer of its own, and the
//! shader computes at each dot how much lighter, darker or whiter the sea is there: two long waves on the open sea, and
//! at a beach those that run up to the land along lines of equal depth. All it needs is known at every point of the
//! map ([`Wave`]), and the same in every triangle and chunk. Rivers and lakes stay still.

use super::*;

/// Water of fewer cells than this is a lake.
const LAKE: usize = 900;
/// So many steps around a point its water is looked at.
const AROUND: i32 = 4;
/// The time after which everything is as it was at the beginning, in milliseconds.
const ROUND: f64 = 360_000.0;
/// A byte for a step of depth.
const STEP: f32 = 31.0;

/// What is under a point, as far as waves know.
#[derive(Clone, Copy, PartialEq)]
enum Under {
    /// How deep.
    Water(u8),
    River,
    Sand,
    Land,
    /// Nobody has been there, and nobody is to learn about it from the waves beside it.
    Unknown,
}

fn under(t: Tile) -> Under {
    match t.terrain {
        _ if (t.flags >> 3) & 7 == 7 => Under::Unknown,
        d @ 0..8 => Under::Water(d),
        96..=99 => Under::River,
        48 => Under::Sand,
        _ => Under::Land,
    }
}

/// Waves look different with the other one of these.
pub(super) fn differ(a: Tile, b: Tile) -> bool {
    under(a) != under(b)
}

pub(super) fn is_water(t: Tile) -> bool {
    t.terrain < 8
}

/// Water somebody has seen: only that says how large a sea is.
pub(super) fn is_known(t: Tile) -> bool {
    matches!(under(t), Under::Water(_))
}

/// The cells around this one.
fn beside(land: &Landscape, i: u32) -> impl Iterator<Item = usize> + use<> {
    let (w, h) = (land.w as i32, land.h as i32);
    let (x, y) = (i as i32 % w, i as i32 / w);
    let all = [(x + 1, y), (x, y + 1), (x - 1, y), (x, y - 1), (x + 1, y + 1), (x - 1, y - 1)];
    all.into_iter().filter(move |(x, y)| (0..w).contains(x) && (0..h).contains(y)).map(move |(x, y)| (y * w + x) as usize)
}

/// The rows and columns in whose triangles a point has a say, beginning and end.
pub(super) fn reach(at: u32, size: u32) -> [u32; 2] {
    [at.saturating_sub(AROUND as u32 + 1), (at + AROUND as u32).min(size - 1)]
}

/// For each cell: it is known water, and more than a lake.
pub(super) fn seas(land: &Landscape) -> Vec<bool> {
    let mut seas: Vec<bool> = land.tiles.iter().map(|t| is_known(*t)).collect();
    let mut seen = vec![false; seas.len()];
    let mut water = Vec::new();
    for first in 0..seas.len() {
        if seen[first] || !seas[first] {
            continue;
        }
        water.clear();
        water.push(first as u32);
        seen[first] = true;
        let mut next = 0;
        while let Some(&i) = water.get(next) {
            next += 1;
            for n in beside(land, i) {
                if seas[n] && !seen[n] {
                    seen[n] = true;
                    water.push(n as u32);
                }
            }
        }
        if water.len() < LAKE {
            water.iter().for_each(|i| seas[*i as usize] = false);
        }
    }
    seas
}

/// The same after water has come or gone in some chunks (their numbers), without looking at the whole map: nobody goes
/// farther into a sea than it takes to know that it is one. Returns the cells that are others than before.
pub(super) fn look_again(land: &Landscape, seas: &mut [bool], per_row: u32, chunks: &[u32]) -> Vec<u32> {
    // (also those just outside: a lake there may have lost its way to the sea)
    let cells = chunks.iter().flat_map(|c| {
        let [(x0, x1), (y0, y1)] = [(c % per_row, land.w), (c / per_row, land.h)].map(|(c, size)| ((c * CHUNK).saturating_sub(1), ((c + 1) * CHUNK + 1).min(size)));
        (y0..y1).flat_map(move |y| (x0..x1).map(move |x| y * land.w + x))
    });
    let known = |i: usize| is_known(land.tiles[i]);
    let mut others = Vec::new();
    for i in cells.clone().filter(|i| !known(*i as usize)) {
        if std::mem::take(&mut seas[i as usize]) {
            others.push(i);
        }
    }
    // (from where a cell was reached, plus one)
    let (mut seen, mut water) = (vec![0; seas.len()], Vec::new());
    for first in cells {
        if seen[first as usize] != 0 || !known(first as usize) {
            continue;
        }
        let here = first + 1;
        seen[first as usize] = here;
        water.clear();
        water.push(first);
        let (mut next, mut is_sea) = (0, false);
        while let Some(&i) = water.get(next).filter(|_| !is_sea) {
            next += 1;
            for n in beside(land, i).filter(|n| known(*n)) {
                if seen[n] == 0 {
                    seen[n] = here;
                    water.push(n as u32);
                }
                // (somebody was here before and did not see all of it: a sea)
                is_sea |= seen[n] != here;
            }
            is_sea |= water.len() >= LAKE;
        }
        // (what was a lake until now becomes a sea as a whole)
        while let Some(i) = water.pop() {
            if std::mem::replace(&mut seas[i as usize], is_sea) != is_sea {
                others.push(i);
            }
            if is_sea {
                for n in beside(land, i).filter(|n| known(*n) && !seas[*n]) {
                    seen[n] = here;
                    water.push(n as u32);
                }
            }
        }
    }
    others
}

/// A corner of a triangle with water.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub(super) struct Wave {
    /// The point of the map.
    at: [u16; 2],
    height: u8,
    /// How much of its light the fog leaves.
    light: u8,
    /// All or nothing.
    wet: u8,
    /// The mean of a few steps around; the land is one step higher than the shallowest water, and zero.
    depth: u8,
    /// How much deep water there is farther around: none in a river, little in a narrow bay.
    open: u8,
    /// How much of the land beside it is sand. All of it if there is none.
    beach: u8,
    dark: u8,
    /// How much of what is around is land: far out on a shallow sea there is no surf.
    coast: u8,
}

pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![0 => Uint16x2, 1 => Unorm8x4, 2 => Unorm8x4];

impl Wave {
    fn new(land: &Landscape, seas: &[bool], (x, y): (u32, u32)) -> Self {
        let (mut depth, mut open, mut beach, mut coast) = ([0.0; 2], [0.0; 2], [0.0; 2], [0.0; 2]);
        let add = |sum: &mut [f32; 2], what: f32, much: f32| *sum = [sum[0] + what * much, sum[1] + much];
        for dy in -AROUND..=AROUND {
            for dx in (-AROUND).max(dy - AROUND)..=AROUND.min(dy + AROUND) {
                let (Some(x), Some(y)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else { continue };
                if x >= land.w || y >= land.h {
                    continue;
                }
                let here = under(land.tile(x, y));
                // (the steps to it, on a land of triangles)
                let far = dx.abs().max(dy.abs()).max((dx - dy).abs());
                let (deep, is_open) = match here {
                    Under::Unknown => continue,
                    Under::Water(d) => (Some(f32::from(d) + 1.0), if seas[(y * land.w + x) as usize] { f32::from(d) + 1.0 } else { 0.0 }),
                    Under::River => (None, 0.0),
                    Under::Sand | Under::Land => (Some(0.0), 0.0),
                };
                let dry = matches!(here, Under::Sand | Under::Land);
                add(&mut open, is_open, 1.0);
                add(&mut coast, f32::from(u8::from(dry)), 1.0);
                if let Some(deep) = deep.filter(|_| far <= 2) {
                    add(&mut depth, deep, [1.5, 1.0, 0.5][far as usize]);
                }
                if far <= 3 && dry {
                    add(&mut beach, f32::from(u8::from(here == Under::Sand)), 1.0);
                }
            }
        }
        let t = land.tile(x, y);
        let mean = |sum: [f32; 2], none: f32| if sum[1] > 0.0 { sum[0] / sum[1] } else { none };
        let all = |yes: bool| if yes { 255 } else { 0 };
        Self {
            at: [x as u16, y as u16],
            height: t.height,
            light: (vertex_colours(land, x, y).0[1] * 255.0).round() as u8,
            wet: all(is_water(t)),
            depth: (mean(depth, 0.0) * STEP).round() as u8,
            open: (mean(open, 0.0) * STEP).round() as u8,
            beach: (mean(beach, 1.0) * 255.0).round() as u8,
            dark: all(t.dark_land()),
            coast: (mean(coast, 0.0) * 255.0).round() as u8,
        }
    }
}

/// The triangles with water of a sea in some rows of a chunk, and behind which corner each row ends. `seas`: see [`seas`];
/// without any, there are no waves.
pub(super) fn rows(land: &Landscape, seas: &[bool], cx: u32, cy: u32, (first, end): (u32, u32)) -> (Vec<Wave>, Vec<u32>) {
    let (mut all, mut ends) = (Vec::new(), Vec::new());
    let left = cx * CHUNK;
    let wide = CHUNK.min(land.w - 1 - left) as usize;
    // (each point once, and only if it is needed)
    let mut known = [vec![None; wide + 1], vec![None; wide + 1]];
    for y in cy * CHUNK + first..cy * CHUNK + end {
        if y + 1 < land.h && !seas.is_empty() {
            for (pts, _) in (left..left + wide as u32).flat_map(|x| triangles(x, y)) {
                if !pts.iter().any(|&(x, y)| is_water(land.tile(x, y))) {
                    continue;
                }
                let waves = pts.map(|at| *known[(at.1 - y) as usize][(at.0 - left) as usize].get_or_insert_with(|| Wave::new(land, seas, at)));
                // (a lake is still)
                if waves.iter().any(|w| w.open > 0) {
                    all.extend(waves);
                }
            }
            known.swap(0, 1);
            known[1].fill(None);
        }
        ends.push(all.len() as u32);
    }
    (all, ends)
}

/// Where the waves are at this time, from 0 to 1.
pub(super) fn moment(ms: f64) -> f32 {
    (ms / ROUND).rem_euclid(1.0) as f32
}

/// How much there is to see of them: nothing where the land is drawn as from far away.
pub(super) fn seen(zoom: f32) -> f32 {
    let t = ((zoom - crate::far_ground::BELOW) / 0.12).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNKNOWN: u8 = 7 << 3;

    fn land(w: u32, h: u32, ground: impl Fn(u32, u32) -> u8) -> Landscape {
        let tile = |i: u32| Tile { terrain: ground(i % w, i / w), sub: 8, ..Tile::default() };
        Landscape { w, h, tiles: (0..w * h).map(tile).collect() }
    }

    /// From the beach at the left: a step deeper with each cell.
    fn coast(x: u32, _: u32) -> u8 {
        if x < 10 { 48 } else { (x - 10).min(7) as u8 }
    }

    fn all(land: &Landscape, cx: u32, cy: u32) -> Vec<Wave> {
        rows(land, &seas(land), cx, cy, (0, CHUNK)).0
    }

    #[test]
    fn layout() {
        assert_eq!(size_of::<Wave>(), 12);
        assert_eq!(ATTRIBUTES.iter().map(|a| a.format.size()).sum::<u64>(), 12);
    }

    #[test]
    fn only_where_there_is_water() {
        assert!(all(&land(40, 40, |_, _| 16), 0, 0).is_empty());
        assert!(all(&land(40, 40, |_, _| 97), 0, 0).is_empty(), "a river");
        let l = land(60, 60, coast);
        assert!(rows(&l, &[], 0, 0, (0, CHUNK)).0.is_empty(), "those of the original");
        let waves = all(&l, 0, 0);
        assert_eq!(waves.len(), 50 * 59 * 6);
        let at = |x: u16| *waves.iter().find(|w| w.at == [x, 30]).unwrap();
        // (deeper and wider with each step, and the beach belongs to what is near it)
        let steps: Vec<Wave> = (9..20).map(at).collect();
        assert!(steps.windows(2).all(|w| w[0].depth < w[1].depth && w[0].open <= w[1].open), "{steps:?}");
        assert_eq!((steps[0].wet, steps[1].wet, steps[1].beach), (0, 255, 255));
        assert!(steps.windows(2).all(|w| w[0].coast >= w[1].coast) && steps[4].coast > 20 && steps[5].coast == 0, "{steps:?}");
        assert_eq!((at(40).depth, at(40).open), ((8.0 * STEP) as u8, (8.0 * STEP) as u8));
        // beside grass there is none
        let grass = all(&land(60, 60, |x, y| if x < 10 { 16 } else { coast(x, y) }), 0, 0);
        assert_eq!(grass.iter().find(|w| w.at == [10, 30]).unwrap().beach, 0);
    }

    #[test]
    fn lakes_are_still() {
        let lake = |size: u32| land(60, 60, move |x, y| if (10..10 + size).contains(&x) && (10..10 + size).contains(&y) { 5 } else { 48 });
        assert!(all(&lake(29), 0, 0).is_empty());
        assert!(!seas(&lake(29)).contains(&true));
        assert!(all(&lake(30), 0, 0).iter().any(|w| w.open > 150));
        assert_eq!(seas(&lake(30)).iter().filter(|s| **s).count(), 900);
    }

    /// Nobody can tell from the waves what lies where nobody has been.
    #[test]
    fn what_is_unknown_stays_so() {
        let sea = |beyond: u8| {
            let mut l = land(60, 60, |x, y| if x < 30 { coast(x, y) } else { beyond });
            l.tiles.iter_mut().enumerate().filter(|(i, _)| i % 60 >= 30).for_each(|(_, t)| t.flags = UNKNOWN);
            l
        };
        let known = |l: &Landscape| -> Vec<Wave> { all(l, 0, 0).into_iter().filter(|w| w.at[0] < 30).collect() };
        let (water, sand) = (known(&sea(7)), known(&sea(48)));
        let first = |all: &[Wave]| all.iter().map(|w| (w.at, *w)).collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(first(&water), first(&sand));
        assert!(all(&sea(48), 0, 0).iter().filter(|w| w.at[0] >= 30).all(|w| w.light == 0), "black");
        // nor how large a sea is: of this one 600 cells are known
        let mut small = sea(7);
        small.tiles.iter_mut().enumerate().filter(|(i, _)| i % 60 >= 20).for_each(|(_, t)| t.flags = UNKNOWN);
        assert!(!seas(&small).contains(&true));
    }

    /// Every point has the same in all triangles that meet there, also in those of the next chunk: there is no seam.
    #[test]
    fn a_point_is_the_same_in_all_chunks() {
        let size = CHUNK * 2;
        let l = land(size, size, |x, y| [0, 2, 5, 7, 48, 16, 1, 97][((x / 5 + y / 7) % 8) as usize]);
        let (mut seen, mut twice) = (std::collections::BTreeMap::new(), 0);
        for c in 0..4 {
            for w in all(&l, c % 2, c / 2) {
                let first = *seen.entry(w.at).or_insert((w, c));
                assert_eq!(first.0, w);
                twice += usize::from(first.1 != c);
            }
        }
        assert!(twice > 200, "{twice}");
    }

    /// Whatever changes: the rows that are told to be out of date are all that look different.
    #[test]
    fn what_changes_is_made_anew() {
        let (w, h) = (CHUNK + 20, CHUNK + 20);
        let mut now = land(w, h, |x, y| [16, 48, 0, 33, 7, 96][(x / 5 + y / 7) as usize % 6]);
        // (which of it is a sea is another matter)
        let seas = vec![true; (w * h) as usize];
        let all = |land: &Landscape| -> Vec<Vec<Vec<Wave>>> {
            (0..4).map(|c| (0..CHUNK).map(|y| rows(land, &seas, c % 2, c / 2, (y, y + 1)).0).collect()).collect()
        };
        let mut before = all(&now);
        let some = [(63, 63, 16, 0), (64, 64, 7, 0), (66, 65, 0, 0), (30, 30, 48, 3), (61, 62, 3, UNKNOWN), (61, 62, 3, 0), (1, 1, 7, 0), (83, 83, 0, 8), (68, 69, 2, 0)];
        for (x, y, terrain, flags) in some {
            let (mut dirty, mut far) = ([Old::default(); 4], [false; 4]);
            let at = (y * w + x) as usize;
            take_changes(&mut now, 2, [at].into_iter(), &mut |_| Tile { terrain, flags, sub: 8, height: 3 }, &mut dirty, &mut far);
            let after = all(&now);
            for c in 0..4 {
                for row in 0..CHUNK as usize {
                    let told = (dirty[c].rows | dirty[c].waves) >> row & 1 == 1;
                    assert!(before[c][row] == after[c][row] || told, "{x} {y}: chunk {c}, row {row}");
                }
            }
            before = after;
        }
    }

    /// A ditch makes a lake a part of the sea: it has waves, also where nothing else has changed.
    #[test]
    fn a_lake_becomes_a_sea() {
        let mut l = land(80, 80, |x, y| if (10..35).contains(&x) && (10..40).contains(&y) || (37..75).contains(&x) { 4 } else { 48 });
        let before = seas(&l);
        let (mut dirty, mut far) = ([Old::default(); 4], [false; 4]);
        let ditch = [(35, 20), (36, 20)].map(|(x, y)| y * 80 + x);
        take_changes(&mut l, 2, ditch.into_iter(), &mut |_| Tile { terrain: 1, sub: 8, ..Tile::default() }, &mut dirty, &mut far);
        assert!(dirty[0].water);
        let after = seas(&l);
        assert_eq!([&before, &after].map(|s| s[12 * 80 + 12]), [false, true]);
        assert_eq!(before.iter().zip(&after).filter(|(a, b)| a != b).count(), 25 * 30 + 2);
    }

    /// Whatever somebody paints or finds: looking only where water came or went says the same as looking at the whole map.
    #[test]
    fn looking_again_is_enough() {
        let size = CHUNK * 3;
        let mut l = land(size, size, |x, y| if (x / 40 + y / 50) % 2 == 0 { 7 } else { 48 });
        let mut now = seas(&l);
        let mut number = 1u32;
        let mut any = |below: u32| {
            number = number.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (number >> 8) % below
        };
        let (mut more, mut fewer) = (0, 0);
        for round in 0..400 {
            let (mut dirty, mut far) = ([Old::default(); 9], [false; 9]);
            // (spots, and long ditches and dams of one cell)
            for _ in 0..=any(3) {
                let (x, y, long) = (any(size), any(size), 1 + any(90));
                let (wide, high) = [(long, 1), (1, long), (1 + long / 4, 1 + long / 4)][any(3) as usize];
                let (terrain, flags) = [(7, 0), (48, 0), (7, UNKNOWN), (2, 0)][any(4) as usize];
                let cells = (y..(y + high).min(size)).flat_map(|y| (x..(x + wide).min(size)).map(move |x| (y * size + x) as usize));
                take_changes(&mut l, 3, cells, &mut |_| Tile { terrain, flags, sub: 8, ..Tile::default() }, &mut dirty, &mut far);
            }
            let chunks: Vec<u32> = (0..9).filter(|c| dirty[*c as usize].water).collect();
            let before = now.clone();
            let mut others = look_again(&l, &mut now, 3, &chunks);
            assert!(now == seas(&l), "round {round}");
            others.sort();
            let differ: Vec<u32> = (0..size * size).filter(|i| before[*i as usize] != now[*i as usize]).collect();
            assert!(others == differ, "round {round}");
            more += differ.iter().filter(|i| now[**i as usize]).count();
            fewer += differ.iter().filter(|i| !now[**i as usize]).count();
        }
        assert!(more > 5000 && fewer > 5000, "{more} {fewer}");
    }

    #[test]
    fn they_come_round_and_fade() {
        assert_eq!(moment(0.0), moment(ROUND));
        assert!(moment(ROUND * 1000.0 + 90_000.0) == 0.25);
        assert_eq!([0.05, crate::far_ground::BELOW, 1.0].map(seen), [0.0, 0.0, 1.0]);
    }
}

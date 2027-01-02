//! The ground "Wusel": where the original shows a picture with the border of two grounds, each of them is drawn with
//! its seamless picture, and one goes over into the other in an uneven line. Every point of the map has shares of
//! such grounds, which change evenly from point to point, so nothing is cut off at the side of a triangle. Rivers,
//! paths and the sea where it touches the land keep their banks: there the game's pictures stay ([`edges`]), and go
//! over into this ground at their rim.

use super::*;

/// The grounds with a seamless picture. The dark ones follow in the same order.
const LANDS: [u8; 10] = [GRASS, 18, 24, 32, SAND, 64, 80, 128, 144, 250];
const SAND: u8 = 48;
const KINDS: usize = 2 * LANDS.len();
/// The page of the open sea; that of dark land is as many pages behind it as all others.
const SEA: usize = 4;
const DARK: u8 = 22;
/// The pages of both seas.
pub(super) const SEAS: [usize; 2] = [SEA, SEA + DARK as usize];
/// How many dots of the sea's picture there are on shallow water, which has the colour of its depth.
const RIPPLES: f32 = 0.9;
/// Lands in a triangle at most: two at each corner.
const MOST: usize = 6;

/// The points beside one.
const AROUND: [(i32, i32); 6] = [(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];

/// What a ground consists of, by number in [`LANDS`]. Those between two others have no seamless picture, and are as
/// much of each as in the game's pictures.
fn lands_of(ground: u8) -> [(usize, f32); 2] {
    match ground {
        17 => [(0, 0.62), (3, 0.38)],
        33 => [(0, 0.12), (3, 0.88)],
        20 => [(0, 0.62), (5, 0.38)],
        65 => [(0, 0.12), (5, 0.88)],
        35 => [(3, 0.8), (7, 0.2)],
        129 => [(3, 0.4), (7, 0.6)],
        21 => [(0, 0.5), (6, 0.5)],
        81 => [(0, 0.04), (6, 0.96)],
        23 => [(0, 0.5), (8, 0.5)],
        145 => [(0, 0.04), (8, 0.96)],
        25 => [(0, 0.5), (2, 0.5)],
        _ => [(LANDS.iter().position(|l| *l == ground).unwrap_or(0), 1.0), (0, 0.0)],
    }
}

fn page_of(kind: u8) -> u8 {
    let many = LANDS.len() as u8;
    landtex::big_tile_page(LANDS[usize::from(kind % many)]).unwrap_or(0) + if kind < many { 0 } else { DARK }
}

/// A river or a path.
fn is_way(ground: u8) -> bool {
    matches!(ground, 96..=99 | DUSTY | PAVED)
}

/// The ground at a point of the map.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Under {
    /// Kinds of land and their shares; with the water it is one.
    lands: [(u8, f32); 2],
    wet: f32,
    /// How deep that water is, from 0 to 7, and how much of it is dark.
    depth: f32,
    night: f32,
    /// The game's own pictures are seen here.
    pictures: bool,
}

/// The shares of several points together.
#[derive(Default)]
struct Sum {
    lands: [f32; KINDS],
    wet: f32,
    depth: f32,
    night: f32,
    points: f32,
}

impl Sum {
    fn add(&mut self, (ground, dark): (u8, bool)) {
        self.points += 1.0;
        if ground < 8 {
            self.wet += 1.0;
            self.depth += f32::from(ground);
            self.night += f32::from(u8::from(dark));
        } else {
            let first = if dark { LANDS.len() } else { 0 };
            lands_of(ground).into_iter().for_each(|(n, share)| self.lands[first + n] += share);
        }
    }

    fn under(self, pictures: bool) -> Under {
        if self.points == 0.0 {
            return Under { lands: [(0, 1.0), (0, 0.0)], pictures, ..Under::default() };
        }
        // (the two largest)
        let mut lands = [(0, 0.0); 2];
        for (n, &share) in self.lands.iter().enumerate() {
            if share > lands[0].1 {
                lands = [(n as u8, share), lands[0]];
            } else if share > lands[1].1 {
                lands[1] = (n as u8, share);
            }
        }
        let wet = self.wet / self.points;
        let all = lands[0].1 + lands[1].1;
        if all > 0.0 {
            lands.iter_mut().for_each(|l| l.1 *= (1.0 - wet) / all);
        }
        let of_water = |sum: f32| if self.wet > 0.0 { sum / self.wet } else { 0.0 };
        Under { lands, wet, depth: of_water(self.depth), night: of_water(self.night), pictures }
    }
}

fn ground_at(land: &Landscape, (x, y): (u32, u32)) -> (u8, bool) {
    let t = land.tile(x, y);
    (ground_shown(t), t.dark_land())
}

fn around(land: &Landscape, (x, y): (u32, u32)) -> impl Iterator<Item = (u8, bool)> {
    AROUND.into_iter().filter_map(move |(dx, dy)| {
        let at = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
        (at.0 < land.w && at.1 < land.h).then(|| ground_at(land, at))
    })
}

/// Whether the game's own pictures are seen at a point: rivers and paths, and the sea where it has a bank of stones, as
/// maps let rivers go on with its ground.
pub(super) fn has_pictures(land: &Landscape, at: (u32, u32)) -> bool {
    let ground = ground_at(land, at).0;
    is_way(ground) || ground < 8 && around(land, at).any(|(g, _)| g > 7 && g != SAND && !is_way(g))
}

impl Under {
    fn new(land: &Landscape, at: (u32, u32)) -> Self {
        let here = ground_at(land, at);
        let mut sum = Sum::default();
        // (below rivers and paths lies what is beside them)
        match is_way(here.0) {
            true => around(land, at).filter(|a| !is_way(a.0)).for_each(|a| sum.add(a)),
            false => sum.add(here),
        }
        sum.under(has_pictures(land, at))
    }

    /// How much of it is grass or sand: there the whole bank of a river is seen, as its picture has grass and sand, too.
    fn green(&self) -> f32 {
        let green = |kind: u8| matches!(LANDS[usize::from(kind) % LANDS.len()], GRASS | 18 | 24 | SAND);
        self.lands.iter().filter(|l| green(l.0)).map(|l| l.1).sum()
    }
}

/// The kinds of land in a triangle, and how many.
fn kinds(corners: &[Under; 3]) -> ([u8; MOST], usize) {
    let (mut kinds, mut many) = ([0; MOST], 0);
    for (kind, _) in corners.iter().flat_map(|u| u.lands).filter(|l| l.1 > 0.0) {
        if !kinds[..many].contains(&kind) {
            kinds[many] = kind;
            many += 1;
        }
    }
    (kinds, many)
}

/// A corner of a triangle of this ground.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Soft {
    pos: [f32; 2],
    /// The point of the map.
    at: [u16; 2],
    diffuse: [u8; 4],
    spec: [u8; 4],
    /// The lands of the triangle: the page, and times 256 the number of the line in which they end.
    lands: [u16; MOST],
    /// How deep the water is (36 for each step), whether the game's own pictures are seen, how much is grass or sand;
    /// the last is free.
    marks: [u8; 4],
    /// The shares of these lands, of the water, and how much of that is dark.
    shares: [u8; 8],
}

pub(super) const ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Uint16x2, 2 => Unorm8x4, 3 => Unorm8x4,
    4 => Uint16x4, 5 => Uint16x2, 6 => Unorm8x4, 7 => Unorm8x4, 8 => Unorm8x4];

fn byte(share: f32) -> u8 {
    (share * 255.0).round() as u8
}

/// One map triangle, see [`triangles`], with what lies at its corners: nothing if it looks the same without.
fn triangle(land: &Landscape, (x, y): (u32, u32), which: usize, under: impl Fn((u32, u32)) -> Under, out: &mut Vec<Soft>) {
    let (pts, odd) = triangles(x, y)[which];
    let corners = pts.map(under);
    if corners.iter().all(|u| u.pictures) {
        return;
    }
    let (kinds, many) = kinds(&corners);
    let (page, _, cell) = look(land, x, pts, odd);
    let sea = |u: &Under| u.wet == 1.0 && u.depth == 7.0 && u.night == corners[0].night;
    let plain = match many {
        0 => corners.iter().all(sea),
        1 => page == page_of(kinds[0]) && corners.iter().all(|u| u.wet == 0.0),
        _ => false,
    };
    if plain && cell == 0 {
        return;
    }
    let lands = std::array::from_fn(|n| if n < many { u16::from(page_of(kinds[n])) | (8 + u16::from(kinds[n])) << 8 } else { 0 });
    for (&(x, y), u) in pts.iter().zip(&corners) {
        let (diffuse, spec) = vertex_colours(land, x, y);
        let colour = |c: [f32; 3]| [byte(c[0]), byte(c[1]), byte(c[2]), 255];
        let share = |n: usize| if n < many { u.lands.iter().filter(|l| l.0 == kinds[n]).map(|l| l.1).sum::<f32>() } else { 0.0 };
        out.push(Soft {
            pos: point_pos(x, y, land.tile(x, y).height),
            at: [x as u16, y as u16],
            diffuse: colour(diffuse),
            spec: colour(spec),
            lands,
            marks: [(u.depth * 36.0).round() as u8, if u.pictures { 255 } else { 0 }, byte(u.green()), 0],
            shares: std::array::from_fn(|n| byte(match n {
                6 => u.wet,
                7 => u.night,
                n => share(n),
            })),
        });
    }
}

/// Those of some rows of a chunk, and behind which of them each row ends.
pub(super) fn rows(land: &Landscape, cx: u32, cy: u32, (first, end): (u32, u32)) -> (Vec<Soft>, Vec<u32>) {
    let (mut all, mut ends) = (Vec::new(), Vec::new());
    let left = cx * CHUNK;
    let points = |y: u32| -> Vec<Under> {
        if y < land.h { (left..(left + CHUNK + 1).min(land.w)).map(|x| Under::new(land, (x, y))).collect() } else { Vec::new() }
    };
    let mut above = points(cy * CHUNK + first);
    for y in cy * CHUNK + first..cy * CHUNK + end {
        let below = points(y + 1);
        if y + 1 < land.h {
            let under = |at: (u32, u32)| if at.1 == y { above[(at.0 - left) as usize] } else { below[(at.0 - left) as usize] };
            for x in left..(left + CHUNK).min(land.w - 1) {
                (0..2).for_each(|which| triangle(land, (x, y), which, under, &mut all));
            }
        }
        ends.push(all.len() as u32);
        above = below;
    }
    (all, ends)
}

/// From far away: the colour of a triangle between different lands. `None`: as in the game's pictures.
pub(super) fn colour(land: &Landscape, means: &Means, pts: [(u32, u32); 3]) -> Option<[f32; 3]> {
    let corners = pts.map(|at| Under::new(land, at));
    if corners.iter().any(|u| u.pictures || u.wet > 0.0) {
        return None;
    }
    let uvs = pts.map(|(x, y)| planar_uv(x, y));
    let mut sum = [0.0; 3];
    for (kind, share) in corners.iter().flat_map(|u| u.lands).filter(|l| l.1 > 0.0) {
        let here = means.triangle(page_of(kind), uvs);
        (0..3).for_each(|c| sum[c] += here[c] * share / 3.0);
    }
    Some(sum)
}

/// The colour of water at each depth, then the same of dark water, and how much of the picture of the open sea there is
/// on it. `pages`: each `size` pixels wide and high, the first `size`² of what it has.
pub(super) fn waters(size: u32, pages: &[Vec<u8>]) -> [[f32; 4]; 16] {
    let mean = |page: usize, [x0, y0]: [u32; 2], wide: u32| -> [f32; 3] {
        let mut sum = [0u64; 3];
        for y in y0..y0 + wide {
            let row = &pages[page][((y * size + x0) * 4) as usize..][..(wide * 4) as usize];
            row.chunks_exact(4).for_each(|p| (0..3).for_each(|c| sum[c] += u64::from(p[c])));
        }
        sum.map(|s| s as f32 / (wide * wide) as f32 / 255.0)
    };
    let seas = [0, usize::from(DARK)].map(|more| (more, mean(more + SEA, [0; 2], size)));
    std::array::from_fn(|n| {
        let (depth, (more, sea)) = ((n % 8) as u8, seas[n / 8]);
        let Some(tr) = landtex::transition(depth, depth) else { return [0.0, 0.0, 0.0, 1.0] };
        // (the middle of its hexagon)
        let cell = size / 4;
        let own = mean(more + usize::from(tr.page), [tr.cell_x, tr.cell_y].map(|c| u32::from(c) * cell + cell / 4), cell / 2);
        let [r, g, b] = std::array::from_fn(|c| own[c] - RIPPLES * sea[c]);
        [r, g, b, RIPPLES]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land(w: u32, h: u32, ground: impl Fn(u32, u32) -> u8) -> Landscape {
        let tile = |i: u32| Tile { terrain: ground(i % w, i / w), sub: 8, ..Tile::default() };
        Landscape { w, h, tiles: (0..w * h).map(tile).collect() }
    }

    fn all(land: &Landscape) -> Vec<Soft> {
        rows(land, 0, 0, (0, CHUNK)).0
    }

    #[test]
    fn what_has_a_seamless_picture_stays() {
        for one in [GRASS, 18, 24, 32, SAND, 64, 80, 128, 144, 7] {
            assert!(all(&land(12, 12, |_, _| one)).is_empty(), "{one}");
        }
        // those between two others, and shallow water, are hexagons in the game
        for one in [17, 20, 21, 23, 25, 33, 35, 65, 81, 129, 145, 0, 3, 6] {
            assert_eq!(all(&land(12, 12, |_, _| one)).len(), 11 * 11 * 6, "{one}");
        }
        let mut dark = land(12, 12, |_, _| GRASS);
        dark.tiles.iter_mut().for_each(|t| t.sub |= 0x40);
        assert!(all(&dark).is_empty());
        dark.tiles[5 * 12 + 5].sub = 8;
        assert_eq!(all(&dark).len(), 6 * 3, "around the only one that is not dark");
    }

    #[test]
    fn layout() {
        assert_eq!(size_of::<Soft>(), 44);
        assert_eq!(ATTRIBUTES.iter().map(|a| a.format.size()).sum::<u64>(), 44);
    }

    /// Needs no card: what is wrong in the shader is found here and not when somebody wants to see the land.
    #[test]
    fn the_shader_is_right() {
        use wgpu::naga::valid::{Capabilities, ValidationFlags, Validator};
        let text = include_str!("../landscape.wgsl");
        let module = wgpu::naga::front::wgsl::parse_str(text).unwrap_or_else(|e| panic!("{}", e.emit_to_string(text)));
        if let Err(e) = Validator::new(ValidationFlags::all(), Capabilities::empty()).validate(&module) {
            panic!("{}", e.emit_to_string(text));
        }
        let span = module.types.iter().find_map(|(_, t)| match t.inner {
            wgpu::naga::TypeInner::Struct { span, .. } if t.name.as_deref() == Some("Globals") => Some(span),
            _ => None,
        });
        assert_eq!(span, Some(size_of::<Globals>() as u32));
    }

    /// Rivers and paths are the game's pictures, and the ground below them is that beside them.
    #[test]
    fn rivers_and_paths_keep_their_pictures() {
        for way in [96, 97, 98, 99, DUSTY, PAVED] {
            let l = land(20, 20, |x, _| if (8..=10).contains(&x) { way } else { 32 });
            assert_eq!((7..12).map(|x| has_pictures(&l, (x, 9))).collect::<Vec<_>>(), [false, true, true, true, false], "{way}");
            for (x, want) in [(7, [(3, 1.0), (0, 0.0)]), (8, [(3, 1.0), (0, 0.0)]), (10, [(3, 1.0), (0, 0.0)])] {
                assert_eq!(Under::new(&l, (x, 9)).lands, want, "{way} {x}");
            }
            // in the middle there is nothing over them
            assert!(all(&l).chunks(3).all(|t| t.iter().any(|c| c.marks[1] == 0)));
            assert!(!all(&l).iter().any(|c| c.at[0] == 9));
            assert!(all(&l).iter().any(|c| c.marks[1] == 255));
            assert!(!edges::rows(&l, 0, 0, (0, CHUNK), true).0.is_empty(), "{way}: uneven as before");
        }
        // the sea has a bank at the grass, and a beach without one
        let sea = |beside: u8| land(20, 20, move |x, _| if x < 10 { 0 } else { beside });
        assert_eq!([GRASS, 32, SAND, 96].map(|g| has_pictures(&sea(g), (9, 9))), [true, true, false, false]);
        assert!(edges::rows(&sea(SAND), 0, 0, (0, CHUNK), true).0.is_empty(), "nothing is cut there any more");
        assert!(!edges::rows(&sea(SAND), 0, 0, (0, CHUNK), false).0.is_empty());
        // a path in the fog is grass
        let mut fog = land(9, 9, |_, _| DUSTY);
        fog.tiles.iter_mut().for_each(|t| t.flags = 6 << 3);
        assert!(!has_pictures(&fog, (4, 4)) && all(&fog).is_empty());
    }

    /// Every point has the same in all triangles that meet there, so there is no seam.
    #[test]
    fn a_point_is_the_same_in_all_triangles() {
        let grounds = [GRASS, 17, 33, 32, 35, 48, 0, 1, 7, 96, DUSTY, 129, 20, 64, 145];
        let mut l = land(40, 40, |x, y| grounds[((x / 3 + y / 2 * 5) % 15) as usize]);
        for (i, t) in l.tiles.iter_mut().enumerate() {
            (t.height, t.sub) = ((i * 7 % 31) as u8, (i * 5 % 16) as u8 | if i % 11 == 0 { 0x40 } else { 0 });
        }
        let mut seen = std::collections::BTreeMap::new();
        for c in all(&l) {
            let shares = |n: usize| (c.shares[n] > 0).then_some((c.lands[n], c.shares[n]));
            let mut lands: Vec<_> = (0..MOST).filter_map(shares).collect();
            lands.sort_unstable();
            let sum = c.shares[..7].iter().map(|s| u32::from(*s)).sum::<u32>();
            assert!((253..=257).contains(&sum), "{sum}");
            let here = (lands, c.shares[6..].to_vec(), c.marks, c.diffuse, c.spec, c.pos.map(f32::to_bits));
            assert_eq!(seen.entry(c.at).or_insert_with(|| here.clone()), &here, "{:?}", c.at);
        }
        assert!(seen.len() > 1000, "{}", seen.len());
    }

    /// Whatever changes: the rows that are told to be out of date are all that look different.
    #[test]
    fn what_changes_is_made_anew() {
        let (w, h) = (CHUNK + 20, CHUNK + 20);
        let mut now = land(w, h, |x, y| [GRASS, 48, 0, 33, 7, 96][(x / 5 + y / 7) as usize % 6]);
        let all = |land: &Landscape| -> Vec<Vec<Vec<u8>>> {
            let chunk = |c: u32| (0..CHUNK).map(|y| bytemuck::cast_slice(&rows(land, c % 2, c / 2, (y, y + 1)).0).to_vec()).collect();
            (0..4).map(chunk).collect()
        };
        let page = |n: usize| [n as u8 * 5, 100, 200, 255].repeat(64 * 64);
        let means = Means::of(64, &(0..landtex::PAGES).map(page).collect::<Vec<_>>());
        let from_afar = |land: &Landscape| -> Vec<_> {
            let mut ground = Ground::new(land, &means, true);
            (0..w * h).map(|i| ground.cell(i % w, i / w)).collect()
        };
        let (mut before, mut far_before) = (all(&now), from_afar(&now));
        for (x, y, terrain) in [(63, 63, GRASS), (64, 64, DUSTY), (66, 65, 0), (30, 30, 48), (61, 62, 32), (1, 1, 7), (83, 83, 0)] {
            let (mut dirty, mut far) = ([Old::default(); 4], [false; 4]);
            let at = (y * w + x) as usize;
            take_changes(&mut now, 2, [at].into_iter(), &mut |_| Tile { terrain, sub: 8, ..Tile::default() }, &mut dirty, &mut far);
            let (after, far_after) = (all(&now), from_afar(&now));
            for c in 0..4 {
                for row in 0..CHUNK as usize {
                    assert!(before[c][row] == after[c][row] || dirty[c].edges >> row & 1 == 1, "{x} {y}: chunk {c}, row {row}");
                }
            }
            for (i, _) in far_before.iter().zip(&far_after).enumerate().filter(|(_, (a, b))| a != b) {
                let at = (i as u32 % w, i as u32 / w);
                assert!(far[(at.1 / CHUNK * 2 + at.0 / CHUNK) as usize], "{x} {y}: from far away at {at:?}");
            }
            (before, far_before) = (after, far_after);
        }
    }

    /// Water has the colour of its depth wherever the sea's picture is as bright as it is on average.
    #[test]
    fn water_has_the_colour_of_its_depth() {
        let page = |n: usize| [n as u8 * 5, 100, 200, 255].repeat(64 * 64);
        let waters = waters(64, &(0..landtex::PAGES).map(page).collect::<Vec<_>>());
        for (n, [r, g, b, much]) in waters.into_iter().enumerate() {
            let dark = if n < 8 { 0 } else { 22 };
            let own = dark + if n % 8 == 7 { 4 } else { 5 };
            let sea = dark + 4;
            let here = [r + much * (sea * 5) as f32 / 255.0, g + much * 100.0 / 255.0, b + much * 200.0 / 255.0];
            for (c, want) in [(own * 5) as f32, 100.0, 200.0].into_iter().enumerate() {
                assert!((here[c] * 255.0 - want).abs() < 0.01, "{n}: {here:?}");
            }
        }
    }
}

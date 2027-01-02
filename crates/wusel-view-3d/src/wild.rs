// SPDX-License-Identifier: GPL-3.0-or-later

//! The land of a map: the painted ground of The Settlers IV from the user's own copy, and close by
//! free pictures ([`crate::free`]); and what grows and lies about there. What country it is decides on both.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use wusel_formats::landtex::{FIRST_SET, LandTextures, NEW_WORLD};
use wusel_gpu3d::land::{Look, PICTURES, Paint};
use wusel_gpu3d::{Light, Place, Renderer, View};
use wusel_land::chance;
use wusel_model::Picture;

use crate::Ground;
use crate::free::Files;
use crate::many::many;
use crate::maps::{Coat, Country, Found, Sort as Of, What};
use crate::stock::{Put, Stock};

/// The colours of the players of a map.
const OWNERS: [[u8; 3]; 4] = [[36, 72, 200], [214, 40, 28], [236, 196, 40], [40, 140, 50]];

pub const LIGHT: Light = Light {
    to: [-0.62, 0.62, 0.48],
    // On level ground both together are about 1: a painted picture has the colours it was painted with. (Brighter
    // or redder, grass glares and sand turns orange.)
    sun: [1.2, 1.19, 1.15],
    sky: [0.27, 0.28, 0.3],
    ground: [0.12, 0.13, 0.07],
    haze: [0.42, 0.72, 0.92],
    fades: [260.0, 1400.0],
    reach: 170.0,
    clouds: 0.12,
    vivid: 0.25,
};

/// Where haze begins for this camera, and where nothing else is left. Whoever looks down from far above is shown the
/// place they look at without any. A land that goes round is gone in the haze before it begins again: the nearest ground
/// in the picture is a little nearer than its middle.
pub fn fades(view: &View) -> [f32; 2] {
    let [near, far] = LIGHT.fades;
    let far = far.max(view.focus * 1.8).min((view.focus * 0.6 + view.again).max(view.focus * 1.5));
    [near.min(far * 0.6).max(view.focus), far]
}

/// One kind of ground, in the order of [`wusel_land::LAYERS`], then below trees and high rock.
#[derive(Clone, Copy)]
struct Sort {
    /// The free picture of it from close by, units across, depth of its bumps, how much it is seen
    close: (&'static str, f32, f32, f32),
    /// The same from all sides?
    turns: bool,
    /// The page of the fourth game that shows it, and how much larger than there it is drawn
    page: (usize, f32),
    tint: [f32; 3],
}

const fn kind(close: (&'static str, f32, f32, f32), turns: bool, page: (usize, f32), tint: f32) -> Sort {
    Sort { close, turns, page, tint: [tint; 3] }
}

impl Sort {
    /// The same ground from another page of the fourth game, in other colours.
    const fn of(self, page: usize, tint: [f32; 3]) -> Sort {
        Sort { page: (page, self.page.1), tint, ..self }
    }
}

const KINDS: [Sort; PICTURES] = [
    kind(("Grass004", 3.6, 0.55, 0.85), true, (0, 1.0), 1.0),
    kind(("Ground037", 4.2, 0.6, 0.85), true, (2, 1.0), 1.05),
    kind(("brown_mud_leaves_01", 4.0, 0.8, 0.8), true, (15, 1.0), 1.1),
    kind(("coast_sand_01", 4.5, 0.25, 0.35), true, (7, 1.0), 1.0),
    kind(("Ground080", 5.0, 0.7, 0.8), true, (10, 1.0), 1.0),
    kind(("rock_face_03", 7.0, 1.1, 0.95), false, (8, 1.0), 1.0),
    kind(("snow_02", 5.0, 0.7, 0.8), true, (17, 1.0), 1.0),
    kind(("burned_ground_01", 5.5, 1.1, 0.8), true, (24, 1.0), 1.15),
    kind(("brown_mud_leaves_01", 4.6, 0.8, 0.9), true, (13, 1.0), 1.1),
    kind(("Ground080", 3.4, 0.45, 0.8), true, (20, 1.0), 1.06),
    kind(("forest_leaves_02", 4.0, 0.8, 0.9), true, (1, 1.0), 1.0),
    kind(("aerial_rocks_02", 22.0, 1.0, 0.8), false, (8, 2.1), 1.05),
];

// Which of them is which
const MEADOW: usize = 0;
const STEPPE: usize = 1;
const BEACH: usize = 3;
const DESERT: usize = 4;
const ROCK: usize = 5;
const SNOW: usize = 6;
const BURNED: usize = 7;
const PATH: usize = 9;
const WOOD: usize = 10;
const HIGH: usize = 11;
/// Bare earth, khaki.
const BARE: Sort = kind(("Ground080", 3.4, 0.4, 0.7), true, (42, 1.0), 1.55);

/// Which ground of the fourth game a land is painted with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Soil {
    /// That of most maps, which the Gold and the History Edition have, and not in an archive
    #[default]
    First,
    /// That of "The New World", with pale beaches and deep green, and lava on the mountains
    Lava,
    /// The same with snow there
    Snow,
}

/// How a land is painted: how much larger than in the fourth game, what it looks like, and with which ground.
#[derive(Clone, Copy, Debug)]
pub struct Painted {
    pub large: f32,
    pub country: Country,
    pub soil: Soil,
}

/// What is painted differently in a country, compared with [`KINDS`].
fn paints(country: Country) -> Vec<(usize, Sort)> {
    match country {
        Country::Green => Vec::new(),
        // (see `Ground::Savannah`)
        // (and roads are trodden pale, and a beach is not orange)
        Country::Plains => vec![
            (DESERT, KINDS[STEPPE].of(42, [1.3, 1.48, 0.82])),
            (BEACH, KINDS[BEACH].of(29, [1.5, 1.4, 1.95])),
            (PATH, KINDS[PATH].of(42, [1.75, 1.75, 2.2])),
        ],
        // Dry earth and roads are khaki, not ochre, and sand is pale
        Country::Khaki => {
            let pale = kind(("Ground080", 5.0, 0.5, 0.7), true, (29, 1.0), 1.35);
            vec![(PATH, BARE), (DESERT, pale), (BEACH, pale)]
        }
        // Everything is olive, slate and beige
        Country::Waste => vec![
            (MEADOW, KINDS[STEPPE].of(42, [1.0, 1.06, 1.25])),
            (STEPPE, KINDS[STEPPE].of(42, [0.68, 0.78, 1.4])),
            (WOOD, KINDS[WOOD].of(35, [1.8, 1.25, 1.7])),
            (BEACH, BARE.of(29, [1.0, 0.9, 1.2])),
            (DESERT, BARE.of(32, [1.55, 1.42, 1.65])),
            (PATH, BARE.of(42, [1.55, 1.4, 1.85])),
            (ROCK, KINDS[ROCK].of(8, [0.78, 0.74, 0.85])),
            (HIGH, KINDS[HIGH].of(8, [0.8, 0.78, 0.95])),
        ],
        // Snow down to the water, bare earth and rocks between it, and ice (see `Ground::Ice`)
        Country::Winter => vec![
            (STEPPE, BARE.of(42, [1.55, 1.35, 1.5])),
            (WOOD, BARE.of(42, [1.3, 1.2, 1.5])),
            (BEACH, KINDS[SNOW].of(17, [0.82, 0.88, 0.95])),
            (DESERT, kind(("snow_02", 7.0, 0.2, 0.25), true, (4, 1.0), 1.0).of(4, [4.0, 1.6, 1.25])),
            (PATH, BARE.of(42, [1.5, 1.4, 1.9])),
            (ROCK, KINDS[ROCK].of(8, [1.0, 1.06, 1.9])),
            (HIGH, KINDS[HIGH].of(8, [1.05, 1.12, 2.0])),
        ],
    }
}

/// Pixels of a painted picture each way.
const PAINTED: u32 = 1024;
/// Units a page of the fourth game covers there: eight fields, eight rows.
const PAGE: [f32; 2] = [12.0, 10.392];

/// The painted ground of the fourth game from the user's own copy (`fourth` is its folder).
fn pages(fourth: &Path, soil: Soil) -> Result<LandTextures> {
    let folder = fourth.join("Gfx");
    let pages = match soil {
        Soil::First => LandTextures::open(&folder, FIRST_SET, true),
        Soil::Lava => LandTextures::open(&folder, NEW_WORLD, true),
        Soil::Snow => LandTextures::new_world_with_snow(&folder, true),
    };
    pages.with_context(|| format!("the ground of The Settlers IV in {}", fourth.display()))
}

fn painted(from: &LandTextures, page: usize, tint: [f32; 3], most: u32) -> Picture {
    let small = Picture::new(from.size, from.size, from.pages[page].clone());
    larger(&small, (PAINTED.min(most) / from.size).max(1), tint)
}

/// So many times as large each way, without the steps of its pixels. Its edges fit to each other.
fn larger(small: &Picture, times: u32, tint: [f32; 3]) -> Picture {
    let size = small.width as usize;
    let times = times as usize;
    // Weights of six pixels for each place between two (Lanczos): crisp, not blurred
    let weights: Vec<[f32; 6]> = (0..times)
        .map(|i| {
            let part = (i as f32 + 0.5) / times as f32 - 0.5;
            let w: [f32; 6] = std::array::from_fn(|k| {
                let x = (k as f32 - 2.0 - part) * std::f32::consts::PI;
                if x.abs() < 1e-4 { 1.0 } else { 3.0 * x.sin() * (x / 3.0).sin() / (x * x) }
            });
            let sum: f32 = w.iter().sum();
            w.map(|w| w / sum)
        })
        .collect();
    let at = |k: usize, from: usize| (from + size + k - 2) % size;
    let mut wide = vec![[0.0f32; 3]; size * times * size];
    for (y, row) in wide.chunks_exact_mut(size * times).enumerate() {
        for (x, out) in row.iter_mut().enumerate() {
            for (k, w) in weights[x % times].iter().enumerate() {
                let p = (y * size + at(k, x / times)) * 4;
                (0..3).for_each(|c| out[c] += w * f32::from(small.rgba[p + c]));
            }
        }
    }
    let large = size * times;
    let mut rgba = Vec::with_capacity(large * large * 4);
    for y in 0..large {
        for x in 0..large {
            let mut sum = [0.0f32; 3];
            for (k, w) in weights[y % times].iter().enumerate() {
                let p = wide[at(k, y / times) * large + x];
                (0..3).for_each(|c| sum[c] += w * p[c]);
            }
            rgba.extend([0, 1, 2].map(|c| (sum[c] * tint[c]).clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Picture::new(large as u32, large as u32, rgba)
}

/// `most`: side of the largest pictures. `large`: how much larger than in the fourth game the painted ground is
/// drawn. In other games one looks from farther away, compared with people.
fn look((fourth, files): (&Path, &Files), most: u32, grass: f32, Painted { large, country, soil }: Painted) -> Result<Look> {
    let pages = pages(fourth, soil)?;
    let mut kinds = KINDS;
    paints(country).into_iter().for_each(|(which, sort)| kinds[which] = sort);
    if soil == Soil::Lava {
        kinds[SNOW] = kinds[BURNED].of(kinds[SNOW].page.0, [1.0; 3]);
    }
    // (several look alike from close by)
    let close: BTreeSet<&str> = kinds.iter().map(|kind| kind.close.0).collect();
    let close: Vec<_> = close.into_iter().flat_map(|name| [(name, "colour"), (name, "bumps")]).collect();
    let pictures = many(&close, |(name, what)| files.picture(&format!("ground/{name}.{what}")).map(Arc::new))?;
    let close: HashMap<_, _> = close.into_iter().zip(pictures).collect();
    let tiles = many(&kinds, |kind| -> Result<Paint> {
        let (name, wide, depth, fine) = kind.close;
        let [colour, bumps] = ["colour", "bumps"].map(|what| close[&(name, what)].clone());
        let (paint, across) = (painted(&pages, kind.page.0, kind.tint, most), PAGE.map(|p| p * kind.page.1 * large));
        Ok(Paint { paint, across, colour, fine, bumps, wide, depth, turns: kind.turns })
    })?;
    let Ok(tiles) = tiles.try_into() else { anyhow::bail!("twelve pictures") };
    let (water, shallow, murky, lively) = match country {
        Country::Green | Country::Plains | Country::Khaki => ([0.012, 0.15, 0.42], [0.04, 0.52, 0.62], 1.5, 1.0),
        // (a moor)
        Country::Waste => ([0.03, 0.036, 0.012], [0.11, 0.12, 0.045], 4.0, 0.12),
        Country::Winter => ([0.006, 0.06, 0.22], [0.02, 0.2, 0.4], 1.7, 0.35),
    };
    Ok(Look {
        kinds: tiles,
        water,
        shallow,
        murky,
        lively,
        grass,
        tufts: 13.0,
        reach: 85.0,
        large,
        bald: 1.0,
    })
}

/// How the ground of a country is painted. The pictures are from the folder of the fourth game and from our own
/// files; reading them takes a while.
pub fn ground(renderer: &Renderer, painted: Painted, from: (&Path, &Files)) -> Result<Look> {
    // Grass hardly reaches to the knee of a person, who is as large in all games
    look(from, renderer.care.ground, 0.34, painted)
}

/// What stands on a node, which kind that is and where exactly.
pub type Stands = ((i32, i32), usize, Place);

/// The names of all that grows and lies about there.
pub fn names(found: &Found) -> impl Iterator<Item = &'static str> {
    found.things.iter().filter(|t| !matches!(t.what.sort, Of::Flag(_))).map(|t| t.what.file)
}

/// All that grows and lies about on a map, and its flags; then only the trees.
pub fn grown(found: &Found, stock: &Stock) -> (Vec<Put>, Vec<Stands>) {
    let (mut things, mut trees) = (Vec::new(), Vec::new());
    for (i, thing) in found.things.iter().enumerate() {
        let [x, z] = found.land.shape.place(thing.node);
        let at = [x, Ground(&found.land).height(x, z), z];
        if let Of::Flag(whose) = thing.what.sort {
            things.extend(stock.flag(at, OWNERS[whose % OWNERS.len()]));
        } else if let Some((kind, place)) = put(stock.nature(thing.what.file), &thing.what, i as u32, at, found.country) {
            things.push((kind, place));
            if thing.what.sort == Of::Tree {
                trees.push((thing.node, kind, place));
            }
        }
    }
    (things, trees)
}

/// One of the `variants` of something that grows there. No two are quite alike: `which` it is of all makes the
/// difference, so the same one always looks the same.
pub fn put(variants: &[usize], what: &What, which: u32, at: [f32; 3], country: Country) -> Option<Put> {
    // (what somebody made is as it is)
    let dice = |n: u32| if what.sort == Of::Made { 0.5 } else { chance(which.wrapping_mul(8).wrapping_add(n)) };
    let scale = what.size * (0.88 + 0.24 * dice(0));
    let much = if what.sort == Of::Rock { 0.12 } else { 0.24 };
    let shade = 1.0 - much / 2.0 + much * dice(1);
    let warm = 0.94 + 0.12 * dice(2);
    let (own, coat) = country.coat(what.file);
    let tint = [shade * warm * own[0], shade * own[1], shade * (2.0 - warm) * 0.96 * own[2]];
    let turn = if what.sort == Of::Made { 0.0 } else { dice(3) * std::f32::consts::TAU };
    let place = Place::new(at, turn, scale).tinted(tint);
    let place = match coat {
        Coat::None => place,
        Coat::Snow => place.snowy(),
        Coat::Dry => place.withered(),
    };
    let part = what.left.unwrap_or_else(|| dice(4));
    let kind = variants.get(((part * variants.len() as f32) as usize).min(variants.len().max(1) - 1))?;
    Some((*kind, place))
}

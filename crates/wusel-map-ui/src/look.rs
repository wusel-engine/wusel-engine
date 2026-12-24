// SPDX-License-Identifier: GPL-3.0-or-later

//! What there is to choose from: terrains, trees, buildings … of each game, with colours and
//! small pictures for the lists.

use wusel_formats::gfx::PLAYER_COLORS;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::map::types::map_object;
use wusel_input::draw::Image;
use wusel_map::{
    doc::{Document, Game, Resource, ThingKind},
    names::{self, ObjectKind, object_kind},
    picture,
    terrain::Table,
};

use crate::words::word_and_number;

/// The colour of a player's number as it stands in the map: 0 is nobody.
pub fn owner_color(owner: u8) -> [u8; 3] {
    match owner {
        0 => [170; 3],
        n => PLAYER_COLORS[(n as usize - 1) % PLAYER_COLORS.len()],
    }
}

/// By number of the terrain.
pub fn terrain_colors(doc: &Document) -> Vec<[u8; 3]> {
    picture::colours(doc)
}

pub fn resource_color(r: Resource) -> [u8; 3] {
    match r {
        Resource::Fish => [255, 140, 160],
        Resource::Coal => [30, 30, 34],
        Resource::Iron => [214, 96, 52],
        Resource::Gold => [255, 214, 40],
        Resource::Stone => [186, 190, 196],
        Resource::Sulfur => [226, 240, 90],
        Resource::Gems => [190, 90, 255],
        Resource::Water => [80, 170, 255],
    }
}

/// The resources a map of this game can have, those looked for most first.
pub fn resources(game: Game) -> &'static [Resource] {
    use Resource::*;
    match game {
        Game::S2 => &[Coal, Iron, Gold, Stone, Fish, Water],
        Game::S3 => &[Coal, Iron, Gold, Sulfur, Gems, Fish],
        Game::S4 => &[Coal, Iron, Gold, Stone, Sulfur, Fish],
        _ => &[Coal, Iron, Gold, Stone, Fish, Water],
    }
}

/// One terrain.
#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub id: u16,
    /// A word and perhaps a number, for [`crate::words::Words::name`].
    pub name: String,
    pub color: [u8; 3],
}

/// The terrains a map can be painted with, the most usual first.
pub fn grounds(doc: &Document) -> Vec<Ground> {
    let mut all: Vec<Ground> = match doc.ground() {
        Game::S3 | Game::S4 => {
            let list = Table::of(doc.ground()).map_or(&[][..], |t| &t.terrains);
            list.iter().filter(|t| !t.is_edge).map(|t| Ground { id: t.id, name: t.key.into(), color: t.colour }).collect()
        }
        Game::S2 => {
            let list = Landscape::from_map(doc.landscape()).map_or(&[][..], |l| l.terrains());
            list.iter().map(|t| Ground { id: t.id.into(), name: t.name.into(), color: t.minimap }).collect()
        }
        Game::S1 | Game::Widelands => {
            let colors = wusel_map::picture::colours(doc);
            let list = doc.terrains().iter().enumerate();
            list.map(|(n, t)| Ground { id: n as u16, name: t.clone(), color: colors.get(n).copied().unwrap_or([128; 3]) }).collect()
        }
    };
    let usual = [
        "grass", "meadow 1", "pasture 1", "taiga", "tundra 1", "water_1", "water", "moor", "mountain", "mountain 1", "desert", "desert 1",
        "wasteland 1", "beach", "river_1", "swamp", "snow", "water_8",
    ];
    let place = |g: &Ground| usual.iter().position(|u| *u == g.name).unwrap_or(usual.len());
    all.sort_by_key(place);
    all
}

/// The ground people think of: between two terrains the one it leads to.
pub fn meant(game: Game, mut id: u16) -> u16 {
    if let Some(t) = Table::of(game) {
        for _ in 0..4 {
            match t.terrains.iter().find(|t| t.id == id) {
                Some(e) if e.is_edge => id = e.parent,
                _ => break,
            }
        }
    }
    id
}

/// Things that are planted as one: a kind of tree with everything that only tells its pictures
/// apart, or a mix.
#[derive(Clone, Debug, PartialEq)]
pub struct Stock {
    /// `s4:tree01`, or `mix:trees`.
    pub name: String,
    pub kind: ObjectKind,
    /// What is planted, by share.
    pub mix: Vec<(String, u32)>,
}

/// Marks for other programs, sounds and the like: nothing somebody would plant.
const NOT_OFFERED: [&str; 15] = [
    "s4:res", "s4:shield", "s4:boundary", "s4:statuspoint", "s4:mineset", "s4:darkmineset", "s4:peg", "s4:trojanhorse", "s4:wave",
    "s4:base_morbus", "s4:gate", "s4:#", "s3:#", "s2:#", "wl:#",
];

/// All natural objects of a game, mixes first.
pub fn stocks(game: Game) -> Vec<Stock> {
    let ids: Vec<u16> = match game {
        Game::S2 => (0xC4..=0xCDu16).flat_map(|k| (0..=255).map(move |i| k << 8 | i)).collect(),
        _ => (1..=255).collect(),
    };
    let mut all: Vec<Stock> = Vec::new();
    for id in ids {
        let name = names::object(game, id);
        if NOT_OFFERED.iter().any(|n| name.starts_with(n)) || is_never_seen(&name) {
            continue;
        }
        // a few numbers have a name but mean nothing, and the last stone has nothing left to cut
        if game == Game::S3 && (map_object(id as u8).is_none() || name == "s3:cuttable_stone_13") {
            continue;
        }
        // Settlers II: from 8 on they are still growing, or falling
        if name.starts_with("s2:tree") && name.rsplit('.').next().and_then(|n| n.parse().ok()).is_some_and(|n: u8| n > 7) {
            continue;
        }
        let stem = stem(&name);
        match all.iter_mut().find(|s| s.name == stem) {
            Some(s) => s.mix.push((name, 1)),
            None => all.push(Stock { name: stem, kind: object_kind(&name), mix: vec![(name, 1)] }),
        }
    }
    let mut mixes = Vec::new();
    let mut mix = |name: &str, kind: ObjectKind, take: &dyn Fn(&Stock) -> bool| {
        let of: Vec<&Stock> = all.iter().filter(|s| s.kind == kind && take(s)).collect();
        if of.len() > 1 {
            // every kind has the same share, however many pictures it has
            let share = |s: &Stock| 60 / (s.mix.len() as u32).clamp(1, 60);
            let mix = of.iter().flat_map(|s| s.mix.iter().map(|m| (m.0.clone(), share(s)))).collect();
            mixes.push(Stock { name: format!("mix:{name}"), kind, mix });
        }
    };
    let dark = |s: &Stock| s.name.starts_with("s4:dark") || s.name.starts_with("s4:evil") || s.name.starts_with("s4:mushroom_dark");
    mix("trees", ObjectKind::Tree, &|s| !dark(s));
    mix("stones", ObjectKind::Stone, &|s| !dark(s));
    mix("plants", ObjectKind::Plant, &|s| !dark(s));
    mix("desert-plants", ObjectKind::DesertPlant, &|_| true);
    mix("shore-plants", ObjectKind::ShorePlant, &|_| true);
    let order = [ObjectKind::Tree, ObjectKind::Stone, ObjectKind::Plant, ObjectKind::DesertPlant, ObjectKind::ShorePlant, ObjectKind::Reed];
    all.sort_by_key(|s| order.iter().position(|k| *k == s.kind).unwrap_or(order.len()));
    mixes.extend(all);
    mixes
}

/// Settlers IV has names without a picture: ports and shipyards are there
/// once for each direction of the water, the rest was given up.
fn is_never_seen(name: &str) -> bool {
    let Some(name) = name.strip_prefix("s4:") else { return false };
    let is_dark_tree = || name.strip_prefix("darktree0").is_some_and(|n| matches!(n, "4b" | "5b") || n.starts_with(['6', '7', '8', '9']));
    ["jungle_tree", "flowerpatch", "gunpowdermakerhut", "shipyard", "port", "landscaper"].contains(&name) || is_dark_tree()
}

/// The stock an object belongs to.
pub fn stem(name: &str) -> String {
    let (game, bare) = name.split_once(':').unwrap_or(("", name));
    // stones differ in how much of them is left
    for whole in ["stonemine", "darkstonemine", "cuttable_stone"] {
        if bare.starts_with(whole) {
            return format!("{game}:{whole}");
        }
    }
    let bare = bare.split('.').next().unwrap_or(bare);
    let end = bare.len() - bare.chars().rev().take_while(char::is_ascii_lowercase).count();
    // a single letter behind a number
    let cut = if end + 1 == bare.len() && bare[..end].ends_with(|c: char| c.is_ascii_digit()) { end } else { bare.len() };
    format!("{game}:{}", &bare[..cut])
}

/// What can be put on a map by hand, by kind.
pub fn things(game: Game, kind: ThingKind) -> Vec<String> {
    if !matches!(game, Game::S3 | Game::S4) || kind == ThingKind::Animal {
        return Vec::new();
    }
    let all = (0..200).map(|id| names::thing(game, kind, id));
    all.filter(|n| !is_never_seen(n) && !n.contains('#') && !n.ends_with(":none") && !n.ends_with("_max") && !n.ends_with(":max") && !n.contains(":no_")).collect()
}

/// Animals of Settlers II, by the number in the map (from 1).
pub const ANIMALS: [&str; 6] = ["s2:rabbit", "s2:fox", "s2:stag", "s2:deer", "s2:duck", "s2:sheep"];

/// Kinds of things in the order of the tool's tabs.
pub const KINDS: [(ThingKind, &str); 4] =
    [(ThingKind::Building, "buildings"), (ThingKind::Settler, "settlers"), (ThingKind::Goods, "goods"), (ThingKind::Vehicle, "vehicles")];

/// Those that a game has, as places in [`KINDS`].
pub fn kinds(game: Game) -> std::ops::Range<usize> {
    match game {
        Game::S4 => 0..4,
        // ships and war machines are settlers there
        Game::S3 => 0..3,
        _ => 0..0,
    }
}

// ---- small pictures ----

pub const PICTURE: (u32, u32) = (72, 52);
/// Of a symmetry: larger, for what it shows is fine.
pub const PATTERN: (u32, u32) = (168, 120);

fn image(paint: impl Fn(f32, f32) -> [u8; 4]) -> Image {
    let (w, h) = PICTURE;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            rgba.extend(paint(x as f32 + 0.5, y as f32 + 0.5));
        }
    }
    Image { w, h, rgba }
}

/// Inside 1, outside 0, with a soft rim one pixel wide. `d`: the distance to the edge, inside
/// positive.
fn soft(d: f32) -> f32 {
    (d + 0.5).clamp(0.0, 1.0)
}

fn over(under: [u8; 4], color: [u8; 3], a: f32) -> [u8; 4] {
    let old = under[3] as f32 / 255.0;
    let all = a + old * (1.0 - a);
    if all <= 0.0 {
        return [0; 4];
    }
    let mix = |k: usize| ((color[k] as f32 * a + under[k] as f32 * old * (1.0 - a)) / all).round() as u8;
    [mix(0), mix(1), mix(2), (all * 255.0).round() as u8]
}

/// A piece of ground in its colour, with a little grain so that it does not look like a button.
pub fn patch(color: [u8; 3]) -> Image {
    let (w, h) = (PICTURE.0 as f32, PICTURE.1 as f32);
    image(|x, y| {
        let r = 9.0;
        let (dx, dy) = ((r - x.min(w - x)).max(0.0), (r - y.min(h - y)).max(0.0));
        let a = soft(r - dx.hypot(dy));
        let grain = ((x * 12.9898 + y * 78.233).sin() * 43758.547).fract().abs();
        let k = 0.93 + 0.14 * grain - 0.1 * (y / h);
        let c = color.map(|c| (c as f32 * k).clamp(0.0, 255.0) as u8);
        over([0; 4], c, a)
    })
}

/// A disc in a colour, for resources and players.
pub fn coin(color: [u8; 3]) -> Image {
    let (cx, cy) = (PICTURE.0 as f32 / 2.0, PICTURE.1 as f32 / 2.0);
    image(|x, y| {
        let d = (x - cx).hypot(y - cy);
        let rim = over([0; 4], [30, 26, 20], soft(cy - 2.0 - d));
        over(rim, color, soft(cy - 5.0 - d))
    })
}

/// A picture of the game in a frame of the usual form: whole, standing on the lower edge, and
/// small things smaller than large ones.
pub fn framed(i: Image) -> Image {
    const LEAST: f32 = 40.0;
    let form = PICTURE.0 as f32 / PICTURE.1 as f32;
    let h = (i.h as f32 + 2.0).max((i.w as f32 + 2.0) / form).max(LEAST);
    let (w, h) = ((h * form).ceil() as u32, h.ceil() as u32);
    let left = (w - i.w) / 2;
    // what is wide and low lies in the middle
    let top = (h - i.h).saturating_sub(1).min((h - i.h) / 2 + h / 8);
    let mut rgba = vec![0; (w * h * 4) as usize];
    for (y, row) in i.rgba.chunks_exact((i.w * 4).max(1) as usize).enumerate() {
        let at = (((top + y as u32) * w + left) * 4) as usize;
        if let Some(to) = rgba.get_mut(at..at + row.len()) {
            to.copy_from_slice(row);
        }
    }
    Image { w, h, rgba }
}

/// A sign for something that grows or lies about, in colours that depend on its number.
pub fn growth(name: &str, kind: ObjectKind) -> Image {
    let (_, number) = word_and_number(name.split_once(':').map_or(name, |n| n.1));
    let n = number.parse::<f32>().unwrap_or(0.0);
    let dark = name.contains("dark") || name.contains("evil");
    let shade = |c: [f32; 3]| {
        let k = if dark { 0.5 } else { 0.86 + (n * 0.37).fract() * 0.4 };
        [c[0] * k + (n * 0.61).fract() * 26.0, c[1] * k, c[2] * k].map(|c| c.clamp(0.0, 255.0) as u8)
    };
    let (w, h) = (PICTURE.0 as f32, PICTURE.1 as f32);
    // how far inside a triangle that stands on its base
    let cone = move |x: f32, y: f32, at: f32, top: f32, low: f32, wide: f32| {
        let part = (y - top) / (low - top);
        ((part * wide - (x - at).abs()) * 0.8).min(low - y)
    };
    let disc = |x: f32, y: f32, at: (f32, f32), r: f32| r - (x - at.0).hypot((y - at.1) * 1.25);
    match kind {
        ObjectKind::Tree => {
            let (leaf, wood) = (shade([54.0, 138.0, 52.0]), [96, 68, 44]);
            let several = if name.starts_with("mix:") { vec![(w * 0.26, 0.86), (w * 0.74, 0.8), (w * 0.5, 1.0)] } else { vec![(w * 0.5, 1.0)] };
            image(|x, y| {
                let mut c = [0; 4];
                for (at, k) in &several {
                    let low = h - 5.0;
                    let y = low - (low - y) / k;
                    c = over(c, wood, soft((3.0 - (x - at).abs()).min(y - h * 0.6).min(low + 2.0 - y)));
                    // round crowns and pointed ones
                    let crown = if n as u32 % 2 == 1 { disc(x, y, (*at, h * 0.36), 15.0) } else { cone(x, y, *at, 3.0, h * 0.78, 15.0) };
                    c = over(c, leaf, soft(crown));
                }
                c
            })
        }
        ObjectKind::Stone | ObjectKind::Other => {
            let base = if kind == ObjectKind::Stone { [176.0, 172.0, 164.0] } else { [172.0, 140.0, 104.0] };
            let (light, low) = (shade(base), shade(base.map(|c| c * 0.72)));
            image(|x, y| {
                let c = over([0; 4], low, soft(disc(x, y, (w * 0.62, h * 0.64), 16.0)));
                over(c, light, soft(disc(x, y, (w * 0.4, h * 0.54), 19.0)))
            })
        }
        ObjectKind::Snowman => image(|x, y| {
            let c = over([0; 4], [236, 240, 246], soft(disc(x, y, (w * 0.5, h * 0.68), 15.0)));
            over(c, [250, 252, 255], soft(disc(x, y, (w * 0.5, h * 0.3), 10.0)))
        }),
        _ => {
            let base = match kind {
                ObjectKind::DesertPlant => [150.0, 160.0, 80.0],
                ObjectKind::WaterPlant | ObjectKind::ShorePlant | ObjectKind::Reed => [80.0, 160.0, 140.0],
                ObjectKind::Shell | ObjectKind::Skeleton => [226.0, 214.0, 190.0],
                ObjectKind::Wreck => [140.0, 100.0, 66.0],
                _ => [126.0, 178.0, 70.0],
            };
            let color = shade(base);
            // blades that spread from one point
            image(|x, y| {
                let (px, py) = (x - w * 0.5, h - 6.0 - y);
                let mut a: f32 = 0.0;
                for lean in [-0.75f32, -0.35, 0.0, 0.35, 0.75] {
                    let bend = lean * py * (0.5 + py / h);
                    let high = h * (0.8 - lean.abs() * 0.3);
                    a = a.max(soft((3.4 * (1.0 - py / high) - (px - bend).abs()).min(py)));
                }
                over([0; 4], color, a)
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_of_a_game_is_seen_whole() {
        for (w, h) in [(4, 3), (300, 20), (60, 90), (1, 1000)] {
            let i = framed(Image { w, h, rgba: vec![9; (w * h * 4) as usize] });
            assert_eq!(i.rgba.len(), (i.w * i.h * 4) as usize);
            assert_eq!(i.rgba.iter().filter(|b| **b == 9).count(), (w * h * 4) as usize, "{w} {h}");
            let form = i.w as f32 / i.h as f32 * PICTURE.1 as f32 / PICTURE.0 as f32;
            assert!((0.9..1.1).contains(&form), "{form}");
        }
    }

    #[test]
    fn there_is_something_to_plant_in_every_game() {
        for game in [Game::S2, Game::S3, Game::S4] {
            let all = stocks(game);
            assert_eq!(all[0].name, "mix:trees", "{game:?}");
            assert!(all.len() > 20 && all.len() < 200, "{game:?}: {}", all.len());
            for s in &all {
                assert!(s.mix.iter().all(|m| names::object_number(game, &m.0).is_some()), "{s:?}");
            }
            let mut names: Vec<&str> = all.iter().map(|s| &*s.name).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), all.len());
        }
        assert_eq!(stem("s4:tree01a"), "s4:tree01");
        assert_eq!(stem("s2:tree_3.4"), "s2:tree_3");
        assert_eq!(stem("s3:cuttable_stone_4"), "s3:cuttable_stone");
        assert_eq!(stem("s3:grave"), "s3:grave");
    }

    #[test]
    fn grounds_have_names() {
        for (game, landscape, first) in [(Game::S4, 0, "grass"), (Game::S3, 0, "grass"), (Game::S2, 2, "taiga")] {
            let doc = Document::new(game, landscape, 32, 32).unwrap();
            let all = grounds(&doc);
            assert!(all.len() > 12, "{game:?}");
            assert_eq!(all[0].name.split(' ').next().unwrap(), first, "{game:?}");
        }
        assert!(!things(Game::S4, ThingKind::Building).is_empty());
        assert!(!things(Game::S3, ThingKind::Goods).is_empty());
        assert!(things(Game::S2, ThingKind::Building).is_empty());
    }
}

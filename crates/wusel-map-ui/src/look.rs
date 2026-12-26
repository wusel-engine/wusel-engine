// SPDX-License-Identifier: GPL-3.0-or-later

//! What there is to choose from: terrains, trees, buildings … of each game, with colours and
//! small pictures for the lists.

use wusel_formats::gfx::player_color;
use wusel_formats_s2::terrain::Landscape;
use wusel_formats_s3::map::types::map_object;
use wusel_input::draw::Image;
use wusel_map::{
    doc::{Document, Game, Resource, ThingKind},
    houses,
    names::{self, ObjectKind, object_kind},
    picture, s1,
    terrain::{Kind, Table},
    wl,
};

use crate::words::word_and_number;

/// The colour of a player's number as it stands in the map: 0 is nobody.
pub fn owner_color(owner: u8) -> [u8; 3] {
    match owner {
        0 => [170; 3],
        n => player_color(usize::from(n) - 1),
    }
}

/// Dark numbers can be read better on it than light ones.
pub fn is_light([r, g, b]: [u8; 3]) -> bool {
    u32::from(r) * 3 + u32::from(g) * 6 + u32::from(b) > 1300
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
        Game::S1 => &[Coal, Iron, Gold, Stone, Fish],
        Game::Widelands => &[Coal, Iron, Gold, Stone, Fish, Water],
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
        // (the numbers between these are shades, which come by themselves)
        Game::S1 => {
            let names = ["water", "grass", "desert", "mountain", "snow"];
            let list = s1::PAINTED.into_iter().zip(names);
            list.map(|(id, name)| Ground { id, name: name.into(), color: s1::COLOURS[usize::from(id)] }).collect()
        }
        Game::Widelands => return world_grounds(doc),
    };
    let usual = [
        "grass", "meadow 1", "pasture 1", "taiga", "tundra 1", "water_1", "water", "moor", "mountain", "mountain 1", "desert", "desert 1",
        "wasteland 1", "beach", "river_1", "swamp", "snow", "water_8",
    ];
    let place = |g: &Ground| usual.iter().position(|u| *u == g.name).unwrap_or(usual.len());
    all.sort_by_key(place);
    all
}

/// The terrains of Widelands: those of the map's own world first, and of these one of each kind.
fn world_grounds(doc: &Document) -> Vec<Ground> {
    use Kind::*;
    let colors = picture::colours(doc);
    let theme = doc.landscape();
    let mut seen: Vec<Kind> = Vec::new();
    let mut all: Vec<(usize, Ground)> = Vec::new();
    for (n, name) in doc.terrains().iter().enumerate() {
        let known = wl::terrain(name, n);
        let order = match known {
            Some(t) if t.theme == theme && !seen.contains(&t.kind) && !name.contains("forested") => {
                seen.push(t.kind);
                [Grass, Water, Mountain, Beach, DryGrass, Desert, Snow, Swamp, Lava].iter().position(|k| *k == t.kind).unwrap_or(9)
            }
            Some(t) if t.theme == theme => 10,
            Some(t) => 11 + usize::from(t.theme),
            // from an add-on, or a newer version of the game
            None => 20,
        };
        let color = colors.get(n).copied().unwrap_or([128; 3]);
        all.push((order, Ground { id: n as u16, name: wl::full(name), color }));
    }
    all.sort_by_key(|g| g.0);
    all.into_iter().map(|g| g.1).collect()
}

/// The ground people think of: between two terrains the one it leads to.
pub fn meant(game: Game, mut id: u16) -> u16 {
    if game == Game::S1 {
        return s1::painted(id);
    }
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
const NOT_OFFERED: [&str; 16] = [
    "s4:res", "s4:shield", "s4:boundary", "s4:statuspoint", "s4:mineset", "s4:darkmineset", "s4:peg", "s4:trojanhorse", "s4:wave",
    "s4:base_morbus", "s4:gate", "s4:#", "s3:#", "s2:#", "s1:#", "wl:#",
];

/// The world of Widelands a thing belongs to, if to one more than to the others.
fn world_of(name: &str) -> Option<u8> {
    // (with its age or without; the names do not always say where it grows)
    if let Some(tree) = wl::tree(name).map(|t| t.0).or_else(|| wl::TREES.iter().position(|t| t.0 == name)) {
        return Some(wl::TREES[tree].1);
    }
    let of = [
        (wl::SUMMER, ["greenland_", "_summer"]),
        (wl::WASTELAND, ["blackland_", "_wasteland"]),
        (wl::WINTER, ["winterland_", "_winter"]),
        (wl::DESERT, ["desert_", "_desert"]),
    ];
    let of = of.iter().find(|(_, w)| name.starts_with(w[0]) || name.ends_with(w[1]) || name.contains(&format!("{}_", w[1])));
    of.map(|w| w.0).or_else(|| if name.starts_with("cactus") { Some(wl::DESERT) } else { (name == "snowman").then_some(wl::WINTER) })
}

/// How many of a hundred trees are so old: those of [`wl::AGES`].
const OF_AGE: [u32; 4] = [5, 10, 20, 65];

/// Names and shares of everything Widelands has, the map's own world first.
fn world_things(theme: u8) -> Vec<(String, u32)> {
    let mut trees: Vec<_> = wl::TREES.iter().collect();
    trees.sort_by_key(|t| (t.1 != theme, t.1));
    // (the grown ones first: they are on the pictures)
    let ages = || wl::AGES.iter().zip(OF_AGE).rev();
    let trees = trees.into_iter().flat_map(|t| ages().map(|(age, share)| (wl::full(&format!("{}_{age}", t.0)), share)));
    let mut things: Vec<_> = wl::THINGS.iter().map(|t| t.0).collect();
    things.sort_by_key(|t| world_of(t).map_or(1, |w| if w == theme { 0 } else { 2 + w }));
    trees.chain(things.into_iter().map(|t| (wl::full(t), 1))).collect()
}

/// All natural objects of a game, mixes first. `landscape`: of the map; only Widelands has other
/// things for each.
pub fn stocks(game: Game, landscape: u8) -> Vec<Stock> {
    let numbered = |ids: &mut dyn Iterator<Item = u16>| ids.map(|id| (id, names::object(game, id), 1)).collect();
    let list: Vec<(u16, String, u32)> = match game {
        Game::S2 => numbered(&mut (0xC4..=0xCDu16).flat_map(|k| (0..=255).map(move |i| k << 8 | i))),
        Game::Widelands => world_things(landscape).into_iter().map(|(name, share)| (0, name, share)).collect(),
        _ => numbered(&mut (1..=255)),
    };
    let mut all: Vec<Stock> = Vec::new();
    for (id, name, share) in list {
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
            Some(s) => s.mix.push((name, share)),
            None => all.push(Stock { name: stem, kind: object_kind(&name), mix: vec![(name, share)] }),
        }
    }
    let mut mixes = Vec::new();
    let mut mix = |name: &str, kind: ObjectKind, take: &dyn Fn(&Stock) -> bool| {
        let of: Vec<&Stock> = all.iter().filter(|s| s.kind == kind && take(s)).collect();
        if of.len() > 1 {
            // every kind has the same share, however many pictures it has
            let share = |s: &Stock, of: u32| (60 * of / s.mix.iter().map(|m| m.1).sum::<u32>().max(1)).max(1);
            let mix = of.iter().flat_map(|s| s.mix.iter().map(|m| (m.0.clone(), share(s, m.1)))).collect();
            mixes.push(Stock { name: format!("mix:{name}"), kind, mix });
        }
    };
    let dark = |s: &Stock| s.name.starts_with("s4:dark") || s.name.starts_with("s4:evil") || s.name.starts_with("s4:mushroom_dark");
    // trees of another world die
    let foreign = |s: &Stock| s.name.strip_prefix("wl:").and_then(world_of).is_some_and(|w| w != landscape);
    let usual = |s: &Stock| !dark(s) && !foreign(s);
    mix("trees", ObjectKind::Tree, &usual);
    mix("stones", ObjectKind::Stone, &usual);
    mix("plants", ObjectKind::Plant, &usual);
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
    if game == Game::S1.prefix() {
        // the numbers of trees are only how they sway
        return format!("{game}:{}", bare.trim_end_matches(|c: char| c.is_ascii_digit() || c == '_'));
    }
    if game == Game::Widelands.prefix() {
        return format!("{game}:{}", world_stem(bare));
    }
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

/// `oak_summer_old` is one of `oak_summer`, `greenland_rocks3` of `greenland_rocks`.
fn world_stem(name: &str) -> String {
    match name {
        _ if wl::tree(name).is_some() => name.rsplit_once('_').map_or(name, |n| n.0).into(),
        // two of the skeletons are none
        "skeleton2" | "skeleton4" => "seashell".into(),
        _ => name.chars().filter(|c| !c.is_ascii_digit()).collect(),
    }
}

/// What can be put on a map by hand, by kind.
pub fn things(game: Game, kind: ThingKind) -> Vec<String> {
    if !matches!(game, Game::S3 | Game::S4) || kind == ThingKind::Animal {
        return Vec::new();
    }
    let all = (0..200).map(|id| match names::thing(game, kind, id) {
        // one port for all, which turns to the water by itself
        n if houses::family(&n) != n => houses::family(&n).to_string(),
        n if is_never_seen(&n) => format!("{n}#"),
        n => n,
    });
    let mut seen = Vec::new();
    let all = all.filter(|n| !seen.contains(n) && { seen.push(n.clone()); true });
    let mut all: Vec<String> =
        all.filter(|n| !n.contains('#') && !n.ends_with(":none") && !n.ends_with("_max") && !n.ends_with(":max") && !n.contains(":no_")).collect();
    if kind == ThingKind::Building {
        // every town begins with one of these
        all.sort_by_key(|n| GUARDS.iter().position(|g| Some(*g) == n.split(':').nth(1)).unwrap_or(GUARDS.len()));
    }
    all
}

/// Guard houses of Settlers III and IV, from small to large.
const GUARDS: [&str; 5] = ["tower", "guardtowersmall", "big_tower", "guardtowerbig", "castle"];

/// The animals that can be set out on maps of a game, by the number in the map (from 1).
pub fn animals(game: Game) -> Vec<String> {
    let of = (1..=255).map(|n| names::thing(game, ThingKind::Animal, n));
    if game == Game::S4 { Vec::new() } else { of.take_while(|n| !n.contains('#')).collect() }
}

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

/// The same with the picture that covers such ground in the game.
pub fn cloth(ground: &Image) -> Image {
    if ground.w == 0 || ground.h == 0 {
        return patch([128; 3]);
    }
    let mut out = patch([255; 3]);
    for (i, to) in out.rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i as u32 % out.w % ground.w, i as u32 / out.w % ground.h);
        let from = ((y * ground.w + x) * 4) as usize;
        if let Some(c) = ground.rgba.get(from..from + 3) {
            to[..3].copy_from_slice(c);
        }
    }
    out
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

/// The flag of a player (from 0) with its number; pale if it does not stand anywhere yet.
pub fn flag(player: usize, stands: bool) -> Image {
    let (w, h) = (PICTURE.0 as f32, PICTURE.1 as f32);
    let own = owner_color(player as u8 + 1);
    let pale = |c: [u8; 3]| c.map(|v| ((u16::from(v) + 2 * 214) / 3) as u8);
    let (color, dark) = if stands { (own, [30, 26, 20]) } else { (pale(own), [120, 114, 104]) };
    let ink = if is_light(color) { [20, 16, 12] } else { [255; 3] };
    let digits = crate::marks::squares(&(player + 1).to_string());
    let columns = digits.iter().map(|d| d.0 + 1.0).fold(1.0, f32::max);
    let side = 5.0f32.min((w - 22.0) / columns);
    let wide = columns * side;
    // the pole at the left, the cloth as wide as there is room for
    let (pole, right, low) = (8.0, w - 4.0, h - 14.0);
    let left = (pole + right - wide) / 2.0 + 1.0;
    let within = |v: f32, a: f32, b: f32| soft((v - a).min(b - v));
    image(|x, y| {
        let cloth = |by: f32| within(x, pole - by, right + by).min(within(y, 4.0 - by, low + by));
        let mut out = over([0; 4], dark, within(x, pole - 4.0, pole + 1.0).min(within(y, 2.0, h - 2.0)).max(cloth(2.0)));
        out = over(out, color, cloth(0.0));
        let top = (4.0 + low - 5.0 * side) / 2.0;
        for (a, b) in &digits {
            let on = within(x, left + a * side - 0.3, left + (a + 1.0) * side + 0.3).min(within(y, top + b * side - 0.3, top + (b + 1.0) * side + 0.3));
            out = over(out, ink, on);
        }
        out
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
        let worlds = (0..4).map(|w| (Game::Widelands, w));
        for (game, landscape) in [(Game::S1, 0), (Game::S2, 0), (Game::S3, 0), (Game::S4, 0)].into_iter().chain(worlds) {
            let all = stocks(game, landscape);
            assert_eq!(all[0].name, "mix:trees", "{game:?}");
            let few = if game == Game::S1 { 12 } else { 20 };
            assert!(all.len() > few && all.len() < 200, "{game:?}: {}", all.len());
            for s in &all {
                if game == Game::Widelands {
                    let known = |n: &str| wl::size(n.strip_prefix("wl:").unwrap()).is_some();
                    assert!(s.mix.iter().all(|m| known(&m.0)), "{s:?}");
                } else {
                    assert!(s.mix.iter().all(|m| names::object_number(game, &m.0).is_some()), "{s:?}");
                }
                if !s.name.starts_with("mix:") {
                    assert!(s.mix.iter().all(|m| stem(&m.0) == s.name), "{s:?}");
                }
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
        assert_eq!(stem("s1:water_tree_2"), "s1:water_tree");
        assert_eq!(stem("wl:oak_summer_old"), "wl:oak_summer");
        assert_eq!(stem("wl:standing_stone1_desert"), "wl:standing_stone_desert");
    }

    /// Everything Widelands has is somewhere in the lists, and a mix has nothing of another world.
    #[test]
    fn things_of_widelands() {
        let all: Vec<Stock> = stocks(Game::Widelands, wl::WINTER);
        let count: usize = all.iter().filter(|s| !s.name.starts_with("mix:")).map(|s| s.mix.len()).sum();
        assert_eq!(count, wl::TREES.len() * wl::AGES.len() + wl::THINGS.len());
        let rocks = all.iter().find(|s| s.name == "mix:trees").unwrap();
        assert!(rocks.mix.iter().all(|m| world_of(&m.0[3..]) == Some(wl::WINTER)), "{rocks:?}");
        assert_eq!((world_of("larch_summer"), world_of("larch_summer_old")), (Some(wl::WINTER), Some(wl::WINTER)));
        assert_eq!(world_of("winterland_rocks2"), Some(wl::WINTER));
        assert_eq!(world_of("standing_stone2_desert"), Some(wl::DESERT));
        assert_eq!(world_of("pebble1"), None);
        assert_eq!(animals(Game::Widelands).len(), wl::CRITTERS.len());
        assert_eq!((animals(Game::S2).len(), animals(Game::S1).len()), (6, 0));
    }

    #[test]
    fn grounds_have_names() {
        for (game, landscape, first) in [(Game::S4, 0, "grass"), (Game::S3, 0, "grass"), (Game::S2, 2, "taiga")] {
            let doc = Document::new(game, landscape, 32, 32).unwrap();
            let all = grounds(&doc);
            assert!(all.len() > 12, "{game:?}");
            assert_eq!(all[0].name.split(' ').next().unwrap(), first, "{game:?}");
        }
        for (theme, first) in [(0, "wl:summer_meadow1"), (1, "wl:hardground1"), (2, "wl:winter_taiga1"), (3, "wl:meadow")] {
            let all = grounds(&Document::new(Game::Widelands, theme, 64, 64).unwrap());
            assert_eq!((all.len(), &*all[0].name), (69, first));
            assert!(all[1].name.ends_with("water") || all[1].name.contains("ice"), "{}", all[1].name);
        }
        let all = grounds(&Document::new(Game::S1, 0, 64, 64).unwrap());
        assert_eq!(all.iter().map(|g| &*g.name).collect::<Vec<_>>(), ["grass", "water", "mountain", "desert", "snow"]);
        assert_eq!(meant(Game::S1, 12), s1::MOUNTAIN);
        assert!(!things(Game::S4, ThingKind::Building).is_empty());
        assert!(!things(Game::S3, ThingKind::Goods).is_empty());
        assert!(things(Game::S2, ThingKind::Building).is_empty());
    }
}

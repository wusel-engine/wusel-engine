// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
// Copyright (c) 2026 rxhan
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
// Ported from rttr-map-generator (https://github.com/rxhan/rttr-map-generator), commit 913a9ac60e84
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! From the plan to a document, and back for changing a map that is there.
//!
//! For Settlers II the kinds of the points become terrains of triangles: of
//! three corners the one counts that spreads the most (rttr-map-generator),
//! and meadows change with the distance to the water and to mountains
//! (s25client). Settlers III and IV need rings of terrain between two grounds.
//! Widelands has meadows of its own for every climate, and its trees only
//! stand where they like the soil. Settlers I has one meadow, whose shades
//! `wusel-map` finds.

use crate::num::{at, hash, ranks};
use crate::plan::{Class, Plan};
use crate::recipe::{Recipe, Values};
use crate::space::Space;
use crate::{Error, Note, Result};
use std::collections::BTreeMap;
use wusel_map::brush::Brush;
use wusel_map::doc::{Document, Game, Info, Layer, Player, Resource, Setup, StartGoods, Text, TextKind, Thing, ThingKind, slot};
use wusel_map::edit::Editor;
use wusel_map::names::{ObjectKind, object_kind};
use wusel_map::sites::Rules as Sites;
use wusel_map::terrain::{BEACH, DEEP, GRASS, MOUNTAIN, RIVER, Table, kinds};
use wusel_map::tools::Tool;
use wusel_map::{check, rings, s1, whole, wl};

/// The two terrains of every point, or one and nothing.
pub struct Ground {
    pub first: Vec<u16>,
    pub second: Vec<u16>,
}

pub fn ground(plan: &Plan, set: &Values, seed: u64) -> Ground {
    match plan.game() {
        Game::S1 => first_game(plan),
        Game::S2 => triangles(plan, set, seed),
        Game::S3 | Game::S4 => Ground { first: points(plan), second: Vec::new() },
        Game::Widelands => widelands(plan, set, seed),
    }
}

/// Settlers III and IV: a terrain for every point, with all rings.
fn points(plan: &Plan) -> Vec<u16> {
    let n = plan.len();
    let class = &plan.class;
    let from_land = plan.from_land(9);
    let depth = |of: Class| plan.space.depth(4, move |i| class[i] == of || of == Class::Mountain && class[i].is_high());
    let (rock, snow, desert) = (depth(Class::Mountain), depth(Class::Snow), depth(Class::Desert));
    let (swamp, mud, dry) = (depth(Class::Swamp), depth(Class::Mud), depth(Class::Dry));
    let ring = |d: u16, ids: [u16; 3]| ids[usize::from(d.clamp(1, 3)) - 1];
    let mut out = vec![GRASS; n];
    for i in 0..n {
        out[i] = match class[i] {
            Class::Sea if plan.space.grid.on_border(i) => DEEP,
            Class::Sea => from_land[i].clamp(1, 8) - 1,
            Class::River => RIVER,
            Class::Beach => BEACH,
            Class::Grass => GRASS,
            Class::Mountain => ring(rock[i], [17, 33, MOUNTAIN]),
            Class::Snow | Class::Lava if rock[i] < 4 => ring(rock[i], [17, 33, MOUNTAIN]),
            Class::Snow | Class::Lava => ring(snow[i], [35, 129, 128]),
            Class::Desert => ring(desert[i], [20, 65, 64]),
            Class::Swamp => ring(swamp[i], [21, 81, 80]),
            Class::Mud => ring(mud[i], [23, 145, 144]),
            Class::Dry => ring(dry[i], [25, 24, 24]),
        };
    }
    if let Some(table) = Table::of(plan.game()) {
        // The rules above leave nothing to repair; this is for the odd corner.
        for (i, t) in rings::repair_evenly(&plan.space.grid, table, &out) {
            out[i] = t;
        }
    }
    out
}

/// Settlers II: which of three corners gives a triangle its ground.
fn weight(c: Class) -> u8 {
    match c {
        Class::Sea => 9,
        Class::River => 8,
        Class::Lava => 7,
        Class::Snow => 6,
        Class::Swamp => 5,
        Class::Mountain => 4,
        Class::Desert => 3,
        _ => 0,
    }
}

/// Both triangles of every point, each from its three corners.
fn from_corners(plan: &Plan, ground: impl Fn([usize; 3]) -> u16) -> Ground {
    let corner = |i: usize, d: usize| plan.space.near[i][d] as usize;
    Ground {
        first: (0..plan.len()).map(|i| ground([i, corner(i, 2), corner(i, 1)])).collect(),
        second: (0..plan.len()).map(|i| ground([i, corner(i, 0), corner(i, 1)])).collect(),
    }
}

/// The strongest of three corners. (Of equal ones the first image decides, so that images are
/// equal.)
fn strongest(plan: &Plan, corners: [usize; 3]) -> Class {
    corners.into_iter().map(|i| plan.class[i]).max_by_key(|&k| weight(k)).unwrap_or(Class::Grass)
}

fn first_game(plan: &Plan) -> Ground {
    from_corners(plan, |corners| match strongest(plan, corners) {
        Class::Sea | Class::River => s1::WATER,
        Class::Snow | Class::Lava => s1::SNOW,
        Class::Mountain => s1::MOUNTAIN,
        Class::Desert => s1::DESERT,
        _ => s1::MEADOW,
    })
}

/// The grounds of a climate of Widelands.
struct Climate {
    water: &'static str,
    /// From wet to dry.
    meadows: [&'static str; 4],
    /// At coasts and deserts, and where it is drier still.
    steppe: &'static str,
    barren: &'static str,
    beach: &'static str,
    /// At the foot of the mountains.
    foot: &'static str,
    mountains: [&'static str; 4],
    forested: [&'static str; 2],
    deserts: [&'static str; 3],
    swamp: &'static str,
    snow: &'static str,
    lava: &'static str,
}

#[rustfmt::skip]
const CLIMATES: [Climate; 4] = [
    Climate {
        water: "summer_water", meadows: ["summer_meadow4", "summer_meadow3", "summer_meadow1", "summer_meadow2"],
        steppe: "summer_steppe", barren: "summer_steppe_barren", beach: "summer_beach", foot: "summer_mountain_meadow",
        mountains: ["summer_mountain1", "summer_mountain2", "summer_mountain3", "summer_mountain4"],
        forested: ["summer_forested_mountain1", "summer_forested_mountain2"],
        deserts: ["summer_beach"; 3], swamp: "summer_swamp", snow: "summer_snow", lava: "lava",
    },
    Climate {
        water: "wasteland_water", meadows: ["hardground3", "hardground1", "hardground2", "hardground4"],
        steppe: "ashes1", barren: "ashes2", beach: "wasteland_beach", foot: "hardlava",
        mountains: ["wasteland_mountain1", "wasteland_mountain2", "wasteland_mountain3", "wasteland_mountain4"],
        forested: ["wasteland_forested_mountain1", "wasteland_forested_mountain2"],
        deserts: ["wasteland_beach"; 3], swamp: "summer_swamp", snow: "summer_snow", lava: "lava-stone1",
    },
    Climate {
        water: "winter_water", meadows: ["winter_taiga1", "winter_taiga2", "winter_taiga3", "tundra_taiga"],
        steppe: "winter_tundra", barren: "snow", beach: "winter_beach", foot: "tundra_taiga",
        mountains: ["winter_mountain1", "winter_mountain2", "winter_mountain3", "winter_mountain4"],
        forested: ["winter_forested_mountain1", "winter_forested_mountain2"],
        deserts: ["ice"; 3], swamp: "summer_swamp", snow: "summer_snow", lava: "lava",
    },
    Climate {
        water: "desert_water", meadows: ["meadow", "meadow", "desert_steppe", "desert_steppe"],
        steppe: "drysoil", barren: "desert4", beach: "desert_beach", foot: "mountainmeadow",
        mountains: ["mountain1", "mountain2", "mountain3", "mountain4"],
        forested: ["desert_forested_mountain1", "desert_forested_mountain2"],
        deserts: ["desert1", "desert2", "desert3"], swamp: "summer_swamp", snow: "summer_snow", lava: "lava",
    },
];

fn widelands(plan: &Plan, set: &Values, seed: u64) -> Ground {
    let climate = &CLIMATES[usize::from(plan.landscape).min(3)];
    let id = |name: &str| wl::number(name).unwrap_or(0);
    let ids = |names: &[&str]| names.iter().map(|n| id(n)).collect::<Vec<u16>>();
    let (meadows, mountains) = (ids(&climate.meadows), ids(&climate.mountains));
    let (forested, deserts) = (ids(&climate.forested), ids(&climate.deserts));
    let [water, steppe, barren, beach, foot, swamp, snow, lava] =
        [climate.water, climate.steppe, climate.barren, climate.beach, climate.foot, climate.swamp, climate.snow, climate.lava].map(id);
    let seed = hash(seed, "meadows");
    let moist = ranks(&plan.noise(seed, "meadows", 26, 3));
    let detail = plan.noise(seed, "detail", 6, 1);
    let rocks = ranks(&plan.noise(seed, "rocks", 14, 1));
    let shore = plan.from_water(6);
    let below = plan.space.far(4, |i| plan.class[i].is_high());
    let inside = plan.space.depth(4, |i| plan.class[i].is_high());
    let sand = plan.space.far(3, |i| plan.class[i] == Class::Desert);
    let harbour = plan.space.far(6, |i| plan.harbour[i]);
    let variety = set.n("variety");
    let home = set.n("start_area") * crate::space::STEP;
    from_corners(plan, |corners| {
        let near = |v: &[u16]| corners.iter().map(|&i| v[i]).min().unwrap_or(0);
        let mean = |v: &[i32]| corners.iter().map(|&i| v[i]).sum::<i32>() / 3;
        let (wild, rock) = (mean(&detail), mean(&rocks));
        match strongest(plan, corners) {
            Class::Sea | Class::River => water,
            Class::Lava => lava,
            Class::Snow => snow,
            Class::Swamp => swamp,
            // woods climb a little way up
            Class::Mountain if near(&inside) <= 1 && wild > 0 => forested[usize::from(rock > 5000)],
            Class::Mountain => mountains[(rock / 2501).clamp(0, 3) as usize],
            Class::Desert => deserts[(rock / 3334).clamp(0, 2) as usize],
            _ => {
                let far = corners.iter().all(|&i| plan.first_distance[i] > home && harbour[i] > 5);
                if near(&shore) <= 1 && wild > 170 && far {
                    return beach; // people walk here, but nobody builds
                }
                if near(&below) == 1 && wild > -300 {
                    return foot;
                }
                if near(&sand) == 1 || near(&shore) <= 1 && wild > 40 {
                    return steppe;
                }
                let m = (mean(&moist) - 5000) * (30 + variety) / 80 + 5000 + wild * variety / 50;
                match m {
                    ..2300 => meadows[0],
                    2300..4900 => meadows[1],
                    4900..7000 => meadows[2],
                    7000..8600 => meadows[3],
                    8600..9700 => steppe,
                    _ => barren,
                }
            }
        }
    })
}

/// Widelands: every tree becomes one that likes the soil below it. `only`: these points.
/// Gives the names of the plan's objects, longer than before, and a number for every point.
fn species(plan: &Plan, doc: &Document, set: &Values, seed: u64, only: impl Fn(usize) -> bool) -> (Vec<String>, Vec<u16>) {
    let (mut names, mut object) = (plan.names.clone(), plan.object.clone());
    let grid = doc.grid();
    let rules = wl::Rules::new(doc, &grid);
    let seed = hash(seed, "species");
    let groves = ranks(&plan.noise(seed, "groves", 16, 2));
    let family = |name: &str| match set.word("trees") {
        "broad" => !name.starts_with("palm") && !name.starts_with("spruce") && !name.starts_with("larch"),
        "firs" => name.starts_with("spruce") || name.starts_with("larch"),
        "palms" => name.starts_with("palm"),
        _ => true,
    };
    // by kind and age, once they are needed
    let mut ids = vec![[0u16; wl::AGES.len()]; wl::TREES.len()];
    let mut known: BTreeMap<[u32; 3], Vec<u32>> = BTreeMap::new();
    for i in 0..plan.len() {
        if plan.kind(i) != Some(ObjectKind::Tree) || !only(i) || !plan.names[plan.object[i] as usize].starts_with("wl:") {
            continue;
        }
        let like = known.entry(rules.soil(i)).or_insert_with_key(|soil| {
            let grows = |k: usize| if family(wl::TREES[k].0) { wl::growth(k, *soil) } else { 0 };
            let all: Vec<u32> = (0..wl::TREES.len()).map(grows).collect();
            let best = all.iter().copied().max().unwrap_or(0);
            // those that hardly ever survive here are left out
            all.into_iter().map(|g| if g * 5 >= best * 2 { g * g / 100 + 1 } else { 0 }).collect()
        });
        let first = plan.space.first(i);
        let chance = at(seed, first);
        // one kind here, another one there, and some strangers between them
        let place = (groves[first] + (chance % 3000) as i32 - 1500).rem_euclid(10_000) as u64;
        let mut n = place * like.iter().map(|&l| u64::from(l)).sum::<u64>() / 10_000;
        let kind = like.iter().position(|&l| n < u64::from(l) || { n -= u64::from(l); false }).unwrap_or(0);
        let age = match chance / 3000 % 100 {
            0..4 => 0,
            4..10 => 1,
            10..22 => 2,
            _ => 3,
        };
        if ids[kind][age] == 0 {
            ids[kind][age] = names.len() as u16;
            names.push(wl::full(&format!("{}_{}", wl::TREES[kind].0, wl::AGES[age])));
        }
        object[i] = ids[kind][age];
    }
    (names, object)
}

fn triangles(plan: &Plan, set: &Values, seed: u64) -> Ground {
    let seed = hash(seed, "meadows");
    let meadow = ranks(&plan.noise(seed, "meadows", 26, 3));
    let detail = plan.noise(seed, "detail", 6, 1);
    let rocks = ranks(&plan.noise(seed, "rocks", 14, 1));
    let shore = plan.from_water(6);
    let foot = plan.space.far(4, |i| plan.class[i].is_high());
    let sand = plan.space.far(3, |i| plan.class[i] == Class::Desert);
    let variety = set.n("variety");
    let green = |a: usize, b: usize, c: usize| -> u16 {
        let near = |v: &[u16]| v[a].min(v[b]).min(v[c]);
        let wild = (detail[a] + detail[b] + detail[c]) / 3;
        let m = ((meadow[a] + meadow[b] + meadow[c]) / 3 - 5000) * (30 + variety) / 80 + 5000 + wild * variety / 50;
        if near(&foot) == 1 && wild > -450 {
            return 18; // meadow in the mountains
        }
        if near(&sand) == 1 || near(&shore) <= 1 && wild > 40 {
            return 14; // steppe
        }
        if near(&shore) <= 2 && wild > 160 {
            return 0; // savannah
        }
        match m {
            ..2300 => 10,
            2300..4900 => 8,
            4900..7600 => 9,
            7600..8700 => 15,
            _ => 0,
        }
    };
    let ground = |[a, b, c]: [usize; 3]| -> u16 {
        match strongest(plan, [a, b, c]) {
            Class::Sea | Class::River => 5,
            Class::Lava => 16,
            Class::Snow => 2,
            Class::Swamp => 3,
            Class::Mountain => [1, 11, 12, 13][((rocks[a] + rocks[b] + rocks[c]) / 3 / 2501).clamp(0, 3) as usize],
            Class::Desert => 4,
            _ => green(a, b, c),
        }
    };
    from_corners(plan, ground)
}

/// The names in the lobby and the texts.
fn info(plan: &Plan, set: &Values, recipe: &Recipe) -> Info {
    let title = recipe.name();
    let mut about = format!("{title}\n\nA random map for {} players", plan.starts.len());
    let teams = plan.teams.iter().max().copied().unwrap_or(0);
    if teams > 1 {
        about += &format!(" in {teams} teams");
    }
    about += &format!(". Seed: {}.", recipe.seed.trim());
    let mut info = Info {
        title,
        players: plan
            .starts
            .iter()
            .enumerate()
            .map(|(p, &i)| Player { start: Some(plan.space.grid.xy(i)), name: format!("Player {}", p + 1), ..Player::default() })
            .collect(),
        texts: vec![Text { kind: TextKind::Description, language: "*".into(), text: about }],
        ..Info::default()
    };
    // (the first generator counted from 1 for all games)
    let first = if recipe.generator < 2 { 1 } else { plan.space.game.first_team() };
    let places = |team: &dyn Fn(usize) -> u8| (0..plan.starts.len()).map(|p| (team(p), slot::OPEN)).collect();
    if teams > 1 {
        info.setups.push(Setup { name: "Teams".into(), places: places(&|p| plan.teams[p] - 1 + first) });
    }
    if plan.starts.len() > 1 {
        info.setups.push(Setup { name: "Everybody alone".into(), places: places(&|p| p as u8 + first) });
    }
    info.start_goods = match set.word("start_goods") {
        // (a map cannot say less)
        "few" | "minimal" | "minimal_plus" => StartGoods::Few,
        "medium" => StartGoods::Medium,
        "many" => StartGoods::Many,
        _ => StartGoods::Default,
    };
    info
}

pub fn document(plan: &Plan, set: &Values, recipe: &Recipe, seed: u64) -> Result<Document> {
    let grid = plan.space.grid;
    let mut e = Editor::new(Document::new(plan.game(), plan.landscape, grid.w as u16, grid.h as u16)?);
    // the steps in between are of no use to anybody
    e.set_undo_limit(0);
    let ground = ground(plan, set, seed);
    let fill = |e: &mut Editor, layer: Layer, value: &dyn Fn(usize) -> u16| {
        e.begin("map");
        for i in 0..plan.len() {
            e.set(layer, i, value(i));
        }
        e.commit();
    };
    fill(&mut e, Layer::Ground, &|i| ground.first[i]);
    if plan.has_triangles() {
        fill(&mut e, Layer::Ground2, &|i| ground.second[i]);
        fill(&mut e, Layer::Animal, &|i| plan.animal[i].into());
        fill(&mut e, Layer::Harbour, &|i| plan.harbour[i].into());
    }
    fill(&mut e, Layer::Height, &|i| plan.height[i] as u16);
    let (words, object) = match plan.game() {
        Game::Widelands => species(plan, e.doc(), set, seed, |_| true),
        _ => (plan.names.clone(), plan.object.clone()),
    };
    // (only what is there: the kinds of Widelands have replaced others)
    let mut names: Vec<Option<u16>> = vec![None; words.len()];
    names[0] = Some(0);
    for (n, word) in words.iter().enumerate().skip(1) {
        if plan.game() != Game::Widelands || object.contains(&(n as u16)) {
            names[n] = Some(e.name(word)?);
        }
    }
    fill(&mut e, Layer::Object, &|i| names[object[i] as usize].unwrap_or(0));
    fill(&mut e, Layer::Resource, &|i| resource(plan, i));
    if plan.game() == Game::S4 && plan.dark.contains(&true) {
        fill(&mut e, Layer::Dark, &|i| plan.dark[i].into());
    }
    for &(i, name, amount) in &plan.things {
        add_thing(&mut e, i, name, amount)?;
    }
    e.edit_info("map", |i| {
        let flags = i.flags;
        *i = info(plan, set, recipe);
        i.flags = flags;
    });
    let mut doc = e.into_doc();
    if plan.game() == Game::S1 {
        // points at the water lie flat, whatever was planned
        whole::level_out(&mut doc);
    }
    whole::refresh(&mut doc);
    if matches!(plan.game(), Game::S1 | Game::Widelands) {
        doc = improved(doc, &plan.space);
    }
    Ok(doc)
}

/// Room for everybody's first house by the rules of the game itself, and only ports that ships
/// can reach.
fn improved(doc: Document, space: &Space) -> Document {
    let starts: Vec<usize> = doc.info().players.iter().filter_map(|p| p.start).filter_map(|(x, y)| doc.grid().index(x, y)).collect();
    let ports = better_ports(&doc, space);
    // (trees on ice, say)
    let objects = check::check(&doc).iter().any(|p| p.fault == check::Fault::Objects);
    if ports.is_empty() && !objects && starts.iter().all(|&s| check::start_fits(&doc, s) != Some(false)) {
        return doc;
    }
    let mut e = Editor::new(doc);
    e.set_undo_limit(0);
    if objects {
        e.repair(check::Fix::Objects);
    }
    for (i, on) in ports {
        _ = e.stroke(&Tool::Harbour(on), &Brush::round(0), i, i, 1);
    }
    // levelling one can pull down another one next to it
    for _ in 0..3 {
        for &s in &starts {
            if check::start_fits(e.doc(), s) == Some(false) {
                _ = e.stroke(&Tool::Site(0), &Brush::round(0), s, s, 1);
            }
        }
    }
    e.into_doc()
}

/// Ports where ships cannot come move a few steps, with all their images; without a better
/// place they go. Which points change to what.
fn better_ports(doc: &Document, space: &Space) -> Vec<(usize, bool)> {
    let Some(Sites::Widelands(rules)) = Sites::of(doc, &space.grid) else { return Vec::new() };
    let is_port = |i: usize| doc.get(Layer::Harbour, i) != 0;
    let mut out = Vec::new();
    for i in (0..space.len()).filter(|&i| space.is_first(i) && is_port(i)) {
        let group = space.orbit(i);
        if group.iter().all(|&j| rules.is_port(j)) {
            continue;
        }
        out.extend(group.iter().map(|&j| (j, false)));
        let mut near = space.around(i, 5);
        near.sort_by_key(|&j| (space.grid.distance(i, j), j));
        let new = near.into_iter().map(|j| space.orbit(j)).find(|g| {
            let free = |&j: &usize| !is_port(j) && rules.is_port(j) && !out.contains(&(j, true));
            g.len() == group.len() && g.iter().all(free)
        });
        out.extend(new.into_iter().flatten().map(|j| (j, true)));
    }
    out
}

/// What the ground holds. In Settlers II there is drinking water under
/// meadows, and rock without ore is marked as such.
///
/// Widelands has water and fish of its own wherever the map says nothing: the first is as it
/// should be, the second is not.
fn resource(plan: &Plan, i: usize) -> u16 {
    if !matches!(plan.game(), Game::S2 | Game::Widelands) || plan.resource[i] != 0 {
        return plan.resource[i];
    }
    let all = |f: fn(Class) -> bool| f(plan.class[i]) && plan.space.neighbours(i).all(|j| f(plan.class[j]));
    if all(|c| c == Class::Mountain) {
        Resource::Coal.value(0)
    } else if plan.game() == Game::Widelands {
        if plan.class[i].is_water() { Resource::Fish.value(0) } else { 0 }
    } else if all(|c| matches!(c, Class::Grass | Class::Dry | Class::Beach)) {
        Resource::Water.value(1)
    } else {
        0
    }
}

fn add_thing(e: &mut Editor, i: usize, name: &str, amount: u16) -> Result<()> {
    let (x, y) = e.grid().xy(i);
    let name = e.name(name)?;
    e.add_thing(Thing { kind: ThingKind::Goods, name, x, y, owner: 0, amount: amount.min(255) as u8, garrison: Vec::new(), marks: 0 })?;
    Ok(())
}

/// Reads a map somebody else made, for steps that change only a part of it.
/// `space` belongs to the document.
pub fn read(doc: &Document, space: Space) -> Result<Plan> {
    if !crate::settings::GAMES.contains(&doc.ground()) {
        return Err(Error::Game(doc.ground().prefix().into()));
    }
    let mut plan = Plan::new(space, doc.landscape());
    let table = kinds(doc);
    use wusel_map::terrain::Kind;
    let class = |k: Option<Kind>| match k {
        Some(Kind::Water) | None => Class::Sea,
        Some(Kind::River) => Class::River,
        Some(Kind::Beach) => Class::Beach,
        Some(Kind::Grass | Kind::Path) => Class::Grass,
        Some(Kind::DryGrass) => Class::Dry,
        Some(Kind::Rock | Kind::Mountain) => Class::Mountain,
        Some(Kind::Snow) => Class::Snow,
        Some(Kind::Desert) => Class::Desert,
        Some(Kind::Swamp) => Class::Swamp,
        Some(Kind::Mud) => Class::Mud,
        Some(Kind::Lava) => Class::Lava,
    };
    for i in 0..plan.len() {
        plan.class[i] = if plan.has_triangles() {
            // what all six triangles are; else the one that spreads the least
            doc.around_point(i).map(class).min_by_key(|&c| weight(c)).unwrap_or(Class::Grass)
        } else {
            let id = doc.get(Layer::Ground, i);
            // borders of swamps and mud are grass with another name
            let kind = table.get(id as usize).copied().flatten();
            match id {
                21 => Class::Swamp,
                23 => Class::Mud,
                _ => class(kind),
            }
        };
        plan.height[i] = doc.get(Layer::Height, i) as i16;
        plan.resource[i] = doc.get(Layer::Resource, i);
        plan.animal[i] = doc.get(Layer::Animal, i) as u8;
        plan.harbour[i] = doc.get(Layer::Harbour, i) != 0;
        plan.dark[i] = doc.get(Layer::Dark, i) != 0;
        plan.object[i] = doc.get(Layer::Object, i);
    }
    plan.names = std::iter::once(String::new()).chain(doc.names().iter().map(|(_, n)| n.to_owned())).collect();
    plan.kinds = plan.names.iter().map(|n| object_kind(n)).collect();
    let grid = plan.space.grid;
    plan.starts = doc.info().players.iter().filter_map(|p| p.start).filter_map(|(x, y)| grid.index(x, y)).collect();
    plan.teams = vec![0; plan.starts.len()];
    plan.sites = plan.starts.clone();
    plan.lands = vec![0; plan.sites.len()];
    if !plan.sites.is_empty() {
        let n = plan.sites.len();
        let mut close = i32::MAX;
        for a in 0..n {
            for b in 0..a {
                close = close.min(grid.distance(plan.sites[a], plan.sites[b]));
            }
        }
        plan.spacing = close.clamp(20, grid.w.min(grid.h));
        plan.measure_starts();
        let is_used = vec![true; plan.len()];
        crate::starts::borders(&mut plan, &is_used, 0);
    }
    Ok(plan)
}

/// Writes what differs between two plans into the map of an editor, as part
/// of the open step.
pub fn change(e: &mut Editor, old: &Plan, new: &Plan, set: &Values, seed: u64) -> Result<()> {
    let n = new.len();
    let mut touched = vec![false; n];
    let mut any_ground = false;
    for i in 0..n {
        if old.class[i] != new.class[i] {
            any_ground = true;
            touched[i] = true;
        }
    }
    if any_ground {
        let made = ground(new, set, seed);
        if new.has_triangles() {
            let near = |i: usize, d: [usize; 2]| touched[i] || d.iter().any(|&d| touched[new.space.near[i][d] as usize]);
            for i in 0..n {
                if near(i, [2, 1]) {
                    e.set(Layer::Ground, i, made.first[i]);
                }
                if near(i, [0, 1]) {
                    e.set(Layer::Ground2, i, made.second[i]);
                }
            }
        } else if let Some(table) = Table::of(new.game()) {
            // rings reach three steps beyond what has changed
            let ring = new.space.far(4, |i| touched[i]);
            let layer = e.doc().full_layer(Layer::Ground).into_owned();
            let pieces: Vec<(usize, u16)> = (0..n)
                .filter(|&i| ring[i] <= 3 && new.may(i) && layer[i] != made.first[i])
                .map(|i| (i, made.first[i]))
                .collect();
            for (i, t) in rings::place(&new.space.grid, table, &layer, &pieces) {
                e.set(Layer::Ground, i, t);
            }
        }
    }
    for i in 0..n {
        if old.height[i] != new.height[i] {
            e.set(Layer::Height, i, new.height[i] as u16);
        }
    }
    if any_ground || old.height != new.height {
        level(e);
    }
    let is_other = |i: usize| old.names.get(old.object[i] as usize) != new.names.get(new.object[i] as usize);
    let (words, object) = match new.game() {
        Game::Widelands => species(new, e.doc(), set, seed, is_other),
        _ => (new.names.clone(), new.object.clone()),
    };
    let mut names: Vec<Option<u16>> = vec![None; words.len()];
    names[0] = Some(0);
    for i in 0..n {
        let k = object[i] as usize;
        if is_other(i) {
            let id = match names[k] {
                Some(id) => id,
                None => *names[k].insert(e.name(&words[k])?),
            };
            e.set(Layer::Object, i, id);
        }
        if old.resource[i] != new.resource[i] {
            e.set(Layer::Resource, i, resource(new, i));
        }
        if old.animal[i] != new.animal[i] {
            e.set(Layer::Animal, i, new.animal[i].into());
        }
        if new.has_triangles() && old.harbour[i] != new.harbour[i] {
            e.set(Layer::Harbour, i, new.harbour[i].into());
        }
        if old.dark[i] != new.dark[i] {
            e.set(Layer::Dark, i, new.dark[i].into());
        }
    }
    for &(i, name, amount) in &new.things {
        add_thing(e, i, name, amount)?;
    }
    // light, blocked points and building sites follow
    let mut fresh = e.doc().clone();
    whole::refresh(&mut fresh);
    for layer in [Layer::Light, Layer::Blocked, Layer::Site, Layer::Area, Layer::Object, Layer::Resource] {
        for i in 0..n {
            e.set(layer, i, fresh.get(layer, i));
        }
    }
    if old.harbour != new.harbour {
        for (i, on) in better_ports(e.doc(), &new.space) {
            e.set(Layer::Harbour, i, on.into());
        }
    }
    Ok(())
}

/// Lowers what has become too steep.
fn level(e: &mut Editor) {
    let mut doc = e.doc().clone();
    whole::level_out(&mut doc);
    for i in 0..doc.cells() {
        e.set(Layer::Height, i, doc.get(Layer::Height, i));
    }
}

/// What the file of the game cannot hold, as notes for the player.
pub fn losses(plan: &Plan, copies: usize) -> Vec<Note> {
    let most = match plan.game() {
        Game::S4 => 8,
        Game::S2 => 7,
        _ => usize::MAX,
    };
    if plan.starts.len() * copies > most { vec![Note::FileHolds { players: most }] } else { Vec::new() }
}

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

use crate::num::{hash, ranks};
use crate::plan::{Class, Plan};
use crate::recipe::{Recipe, Values};
use crate::space::Space;
use crate::{Error, Note, Result};
use wusel_map::doc::{Document, Game, Info, Layer, Player, Setup, StartGoods, Text, TextKind, Thing, ThingKind, slot};
use wusel_map::edit::Editor;
use wusel_map::names::object_kind;
use wusel_map::terrain::{BEACH, DEEP, GRASS, MOUNTAIN, RIVER, Table, kinds};
use wusel_map::{rings, whole};

/// The two terrains of every point, or one and nothing.
pub struct Ground {
    pub first: Vec<u16>,
    pub second: Vec<u16>,
}

pub fn ground(plan: &Plan, set: &Values, seed: u64) -> Ground {
    if plan.has_triangles() {
        triangles(plan, set, seed)
    } else {
        Ground { first: points(plan), second: Vec::new() }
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

fn triangles(plan: &Plan, set: &Values, seed: u64) -> Ground {
    let n = plan.len();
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
        // of equal corners the first image decides, so that images are equal
        let top = [a, b, c].into_iter().map(|i| plan.class[i]).max_by_key(|&k| weight(k)).unwrap_or(Class::Grass);
        match top {
            Class::Sea | Class::River => 5,
            Class::Lava => 16,
            Class::Snow => 2,
            Class::Swamp => 3,
            Class::Mountain => [1, 11, 12, 13][((rocks[a] + rocks[b] + rocks[c]) / 3 / 2501).clamp(0, 3) as usize],
            Class::Desert => 4,
            _ => green(a, b, c),
        }
    };
    let corner = |i: usize, d: usize| plan.space.near[i][d] as usize;
    Ground {
        first: (0..n).map(|i| ground([i, corner(i, 2), corner(i, 1)])).collect(),
        second: (0..n).map(|i| ground([i, corner(i, 0), corner(i, 1)])).collect(),
    }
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
    // (the first team is number 0 there)
    let places = |team: &dyn Fn(usize) -> u8| (0..plan.starts.len()).map(|p| (team(p), slot::OPEN)).collect();
    if teams > 1 {
        info.setups.push(Setup { name: "Teams".into(), places: places(&|p| plan.teams[p] - 1) });
    }
    if plan.starts.len() > 1 {
        info.setups.push(Setup { name: "Everybody alone".into(), places: places(&|p| p as u8) });
    }
    info.start_goods = match set.word("start_goods") {
        "few" => StartGoods::Few,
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
    let names: Vec<u16> =
        plan.names.iter().map(|n| if n.is_empty() { Ok(0) } else { e.name(n) }).collect::<std::result::Result<_, _>>()?;
    fill(&mut e, Layer::Object, &|i| names[plan.object[i] as usize]);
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
    whole::refresh(&mut doc);
    Ok(doc)
}

/// What the ground holds. In Settlers II there is drinking water under
/// meadows, and rock without ore is marked as such.
fn resource(plan: &Plan, i: usize) -> u16 {
    if !plan.has_triangles() || plan.resource[i] != 0 {
        return plan.resource[i];
    }
    let all = |f: fn(Class) -> bool| f(plan.class[i]) && plan.space.neighbours(i).all(|j| f(plan.class[j]));
    if all(|c| c == Class::Mountain) {
        wusel_map::doc::Resource::Coal.value(0)
    } else if all(|c| matches!(c, Class::Grass | Class::Dry | Class::Beach)) {
        wusel_map::doc::Resource::Water.value(1)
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
    let mut names: Vec<Option<u16>> = vec![None; new.names.len()];
    names[0] = Some(0);
    for i in 0..n {
        let k = new.object[i] as usize;
        if old.names.get(old.object[i] as usize) != new.names.get(k) {
            let id = match names[k] {
                Some(id) => id,
                None => *names[k].insert(e.name(&new.names[k])?),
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

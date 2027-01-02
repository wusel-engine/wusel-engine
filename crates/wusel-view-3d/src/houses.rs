// SPDX-License-Identifier: GPL-3.0-or-later

//! Houses, roads and fields on a map, at the places and in the sizes of its game: a town that
//! somebody has built (`town` lists what stands in a saved game), or a few houses around the
//! place where a player begins.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use anyhow::{Context, Result};
use wusel_gpu3d::{Place, Slant};
use wusel_land::{AROUND, Ground, Shape, Way, Yard};

use crate::maps::{Country, Found, Game, Sort, Thing, What};
use crate::set::Home;
use crate::sizes::{Kind, kinds};
use crate::stock::Stock;
use crate::terms::{self, Folk};

type Node = (i32, i32);

/// From a node to its neighbours in the east, the south-east and the south-west.
const AHEAD: [Node; 3] = [(1, 0), (1, 1), (0, 1)];

pub struct House {
    pub name: String,
    pub node: Node,
    /// Or still being built
    pub done: bool,
}

/// What people have made of a map, all at nodes.
#[derive(Default)]
pub struct Town {
    pub houses: Vec<House>,
    /// And whose
    flags: Vec<(Node, usize)>,
    /// From a node, and to which of [`AHEAD`]
    roads: Vec<(Node, usize)>,
    /// Kind, and how grown from 0 to 1
    trees: HashMap<Node, (u8, f32)>,
    granite: HashMap<Node, f32>,
    /// Is it wine, and how grown?
    fields: Vec<(Node, bool, f32)>,
    /// Trodden places
    pub paths: Vec<Node>,
    /// Where a tree of the map isn't any longer, at nodes of the land
    gone: HashSet<Node>,
}

impl Town {
    /// A list as `town` writes it: a thing a line, at the coordinates of its game. A number of a
    /// player or anything else behind what is needed doesn't matter.
    pub fn read(text: &str, game: Game, shape: &Shape) -> Result<Town> {
        let mut town = Town::default();
        for line in text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let mut words = line.split_whitespace();
            let what = words.next().unwrap_or_default();
            let name = if matches!(what, "house" | "site") { words.next().unwrap_or_default() } else { "" };
            let rest: Vec<&str> = words.collect();
            let number = |i: usize| -> Result<f32> {
                rest.get(i).and_then(|w| w.parse().ok()).with_context(|| format!("not understood: {line}"))
            };
            let at = (number(0)? as i32, number(1)? as i32);
            let node = game.node(shape, at);
            match what {
                "house" | "site" => town.houses.push(House { name: name.into(), node, done: what == "house" }),
                "flag" => town.flags.push((node, number(2).unwrap_or(0.0) as usize)),
                "road" => town.roads.push((node, number(2)? as usize % 3)),
                "tree" => drop(town.trees.insert(node, (number(2)? as u8, number(3)?))),
                "granite" => drop(town.granite.insert(node, number(2)?)),
                "field" => town.fields.push((node, rest.get(2) == Some(&"wine"), number(3)?)),
                "path" => town.paths.push(node),
                "gone" => drop(town.gone.insert(game.fine(shape, at))),
                _ => anyhow::bail!("not understood: {line}"),
            }
        }
        Ok(town)
    }

    /// Trees, stones and fields as they are by now. If no tree is listed, the map's stay.
    pub fn grow(&self, (game, country): (Game, Country), shape: &Shape, things: &mut Vec<Thing>) {
        things.retain(|t| !self.gone.contains(&t.node));
        if !self.trees.is_empty() {
            let tree = |t: &Thing| t.what.sort == Sort::Tree && t.what.file != "dead";
            things.retain(|t| !tree(t) || self.trees.contains_key(&t.node));
            // (the first game's map knows its trees better than the list, which has those of the second)
            let mut there = HashSet::new();
            for thing in things.iter_mut().filter(|t| tree(t)) {
                there.insert(thing.node);
                let (kind, grown) = self.trees[&thing.node];
                if game != Game::First {
                    thing.what = game.tree(kind, country);
                }
                thing.what.size *= young(grown);
            }
            // In the order of the map, so that every run is the same
            let mut new: Vec<_> = self.trees.iter().filter(|(node, _)| !there.contains(node)).collect();
            new.sort_by_key(|(node, _)| shape.index(**node));
            things.extend(new.into_iter().map(|(node, (kind, grown))| {
                let mut what = game.tree(*kind, country);
                what.size *= young(*grown);
                Thing { what, node: *node }
            }));
        }
        if !self.granite.is_empty() {
            things.retain_mut(|t| {
                if !matches!(t.what.file, "granite" | "heap") || t.what.left.is_none() {
                    return true;
                }
                t.what.left = self.granite.get(&t.node).copied();
                t.what.left.is_some()
            });
        }
        things.extend(self.fields.iter().map(|(node, wine, grown)| Thing { what: game.field(*wine, *grown), node: *node }));
    }
}

/// How large a tree is beside a grown one.
fn young(grown: f32) -> f32 {
    0.25 + 0.75 * grown
}

/// Houses of one kind on a map.
pub struct Built {
    /// What the game calls it
    pub name: String,
    pub done: bool,
    /// Its number in [`Stock::homes`]
    pub home: usize,
    pub places: Vec<Place>,
    /// Where the way from the door of each ends
    pub ways: Vec<[f32; 2]>,
}

/// How the pictures of a game are drawn.
pub struct Old {
    /// Pixels of a unit
    zoom: f32,
    sin: f32,
    cos: f32,
}

impl Old {
    /// `pixels`: how many a field is wide and a row high; `field`: how wide it is here.
    pub fn new(pixels: [f32; 2], field: f32) -> Old {
        let tilt = -Slant::tilt_of(pixels[0], pixels[1]);
        Old { zoom: pixels[0] / field, sin: tilt.sin(), cos: tilt.cos() }
    }

    fn of(found: &Found) -> Old {
        Old::new(found.pixels, found.land.shape.field)
    }

    /// Left, right, upper and lower edge of a house on such a picture, in units from its place.
    fn seen(&self, home: &Home) -> [f32; 4] {
        let (sin, cos) = home.turn.sin_cos();
        let mut edges = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for v in home.model.meshes.iter().flat_map(|m| &m.vertices) {
            let [x, y, z] = v.place;
            let (right, down) = (x * cos + z * sin, (z * cos - x * sin) * self.sin - y * self.cos);
            edges = [edges[0].min(right), edges[1].max(right), edges[2].min(down), edges[3].max(down)];
        }
        edges
    }
}

/// So large are the houses on the pictures of the second game against those of its 10th Anniversary, of all sizes
/// the middle one.
const USUAL: f32 = 0.8;

/// How a model has to stand to be where the picture of the old game shows the house, and as large.
#[derive(Clone, Copy, Debug)]
pub struct Fit {
    pub scale: f32,
    /// From the node to the place of the model
    pub off: [f32; 2],
    /// Width of the house in units
    pub wide: f32,
}

impl Fit {
    pub fn new(game: Game, old: &Old, kind: &Kind, home: &Home) -> Fit {
        fit(game, old, kind, old.seen(home))
    }

    /// For a house that the second game has no picture of: it stands on its node.
    pub fn usual(old: &Old, home: &Home) -> Fit {
        let [left, right, ..] = old.seen(home);
        Fit { scale: USUAL, off: [0.0; 2], wide: USUAL * (right - left) }
    }
}

fn fit(game: Game, old: &Old, kind: &Kind, [left, right, up, down]: [f32; 4]) -> Fit {
    if game == Game::Tenth {
        return Fit { scale: 1.0, off: [0.0; 2], wide: right - left };
    }
    let units = |pixels: i16| f32::from(pixels) / old.zoom;
    let (wide, high) = (units(kind.size[0]), units(kind.size[1]));
    // As wide and as high as there; if its form is another one, in between
    let (across, upright) = (wide / (right - left), high / (down - up));
    let between = (across * upright).sqrt();
    // (the towers of the fourth are broad and ours are slim: they would stand above everything)
    // (and somebody has to be able to go through the door of the smallest; only a yard has none)
    let least = if kind.house == terms::House::Stockyard { 0.0 } else { 1.0 };
    let scale = if matches!(game, Game::Third | Game::Fourth) { between.min(1.12 * upright).max(least) } else { between };
    let x = units(kind.from[0]) + wide / 2.0 - scale * (left + right) / 2.0;
    let z = (units(kind.from[1]) + high - scale * down) / old.sin;
    Fit { scale, off: [x, z], wide }
}

/// A house's level ground and the way from its door.
pub fn yard(game: Game, shape: &Shape, node: Node, fit: &Fit) -> Yard {
    let [x, z] = shape.place(node);
    let at = [x + fit.off[0], z + fit.off[1]];
    let flagged = game.flags();
    let way = if flagged {
        // (to the flag, also from one end of the world to the other)
        let [dx, dz] = shape.place(steps(game, (1, 1)));
        [x + dx, z + dz]
    } else if game == Game::Fourth {
        // (the map says where its people have trodden the grass)
        at
    } else {
        [at[0] + 0.2 * fit.wide, at[1] + 0.75 * fit.wide]
    };
    let wide = fit.wide * if flagged { 0.3 } else { 0.26 };
    // (the houses of the first game stand on any slope, and their bases of stone are as wide as they are)
    let level = if game == Game::First { 0.55 * fit.wide } else { wide };
    Yard { at, wide, level, way, across: across(game) }
}

/// So many fields of the game in nodes.
fn steps(game: Game, (c, r): Node) -> Node {
    (c * game.step(), r * game.step())
}

/// From the middle of a road to where grass grows.
pub fn across(game: Game) -> f32 {
    match game {
        Game::First => 0.42,
        Game::Second => 0.75,
        Game::Tenth => 1.1,
        _ => 0.8,
    }
}

/// Where the pictures of the old game have its houses: name, place of the node, and the picture's
/// left, right, upper and lower edge in units from there. To see whether ours are as large.
pub fn originals(found: &Found, town: &Town) -> Vec<(String, [f32; 3], [f32; 4])> {
    if found.game == Game::Tenth {
        return Vec::new();
    }
    let (zoom, land) = (Old::of(found).zoom, &found.land);
    let known = town.houses.iter().filter_map(|h| Some((h, kinds(found.game).iter().find(|k| k.name == h.name)?)));
    known
        .map(|(house, kind)| {
            let [x, z] = land.shape.place(house.node);
            let [left, up] = kind.from.map(|n| f32::from(n) / zoom);
            let [wide, high] = kind.size.map(|n| f32::from(n) / zoom);
            (house.name.clone(), [x, land.height(x, z), z], [left, left + wide, up, up + high])
        })
        .collect()
}

/// Puts the houses into the land, together with what else belongs to the town, and takes away
/// what grows there. Tells where the models of `stock` stand, which has to have those of [`Town::kinds`].
pub fn settle(found: &mut Found, town: Town, stock: &Stock, folk: Folk) -> Vec<Built> {
    let (game, old, shape) = (found.game, Old::of(found), found.land.shape);
    // For each name what stands there and how it fits
    let mut models: BTreeMap<(&str, bool), (Built, Fit)> = BTreeMap::new();
    // (what is being built only is as large as on the pictures of the Tenth)
    let state = |house: &House| (game == Game::Tenth || house.done).then_some(house.done);
    for house in &town.houses {
        let key = (house.name.as_str(), state(house).unwrap_or(true));
        if models.contains_key(&key) {
            continue;
        }
        if let Some(kind) = kinds(game).iter().find(|k| k.name == house.name)
            && let Some(home) = stock.home(folk, kind.house)
        {
            let fit = Fit::new(game, &old, kind, &stock.homes[home].home);
            models.insert(key, (Built { name: house.name.clone(), done: key.1, home, places: Vec::new(), ways: Vec::new() }, fit));
        }
    }
    let yards: Vec<(&House, Yard)> = town
        .houses
        .iter()
        .filter_map(|h| Some((h, yard(game, &shape, h.node, &models.get(&(h.name.as_str(), state(h).unwrap_or(true)))?.1))))
        .collect();
    let land = &mut found.land;
    land.build(&yards.iter().map(|(_, yard)| *yard).collect::<Vec<_>>());
    let wide = across(game);
    let ways = town.roads.iter().map(|(node, ahead)| {
        let ([x, z], [dx, dz]) = (shape.place(*node), shape.place(steps(game, AHEAD[*ahead])));
        Way { from: [x, z], to: [x + dx, z + dz], wide, paved: false }
    });
    // (an acre is dug over; elsewhere the ground below the grain isn't seen)
    let acres = town.fields.iter().filter(|_| game == Game::Tenth).map(|(node, ..)| {
        let [x, z] = shape.place(*node);
        Way { from: [x - 1.6, z], to: [x + 1.6, z], wide: 2.6, paved: false }
    });
    land.tread(&ways.chain(acres).collect::<Vec<_>>());
    for (house, yard) in &yards {
        let Some(state) = state(house) else { continue };
        let Some((built, fit)) = models.get_mut(&(house.name.as_str(), state)) else { continue };
        let [x, z] = yard.at;
        let place = Place::new([x, land.height(x, z), z], stock.homes[built.home].home.turn, fit.scale);
        built.places.push(if found.country == Country::Winter { place.snowy() } else { place });
        built.ways.push(yard.way);
    }
    // Nothing grows on roads or between walls. (What a list of the game says about trees is right)
    let listed = !town.trees.is_empty();
    found.things.retain(|t| {
        let [x, z] = shape.place(t.node);
        let free = if t.what.sort == Sort::Small { 0.3 } else { 0.6 };
        listed && t.what.sort != Sort::Small || t.what.file == "wheat" || t.what.file == "vines" || land.worn(x, z) < free
    });
    let all: Vec<_> = models.into_values().map(|(built, _)| built).collect();
    let flag = |whose: usize| What { file: "flag", size: 1.0, left: None, sort: Sort::Flag(whose) };
    found.things.extend(town.flags.iter().map(|(node, whose)| Thing { what: flag(*whose), node: *node }));
    all
}

/// A few houses that people build first, the largest in the middle.
fn first(game: Game) -> &'static [&'static str] {
    match game {
        Game::First => &["Headquarters", "Farm", "Sawmill", "Mill", "Fortress", "Bakery", "Woodcutter", "Quarry", "Watchtower", "Forester", "Barracks", "Fishery"],
        Game::Second | Game::Tenth => &["Headquarters", "Farm", "Sawmill", "Mill", "Watchtower", "Bakery", "Woodcutter", "Quarry", "Storehouse", "Forester", "Barracks", "Well"],
        Game::Third => &["Farm", "Sawmill", "Mill", "Tower", "Baker", "Lumberjack", "Stonecutter", "Winegrower", "Forester", "Lumberjack", "Waterworks", "BigResidence"],
        Game::Fourth => &["CASTLE", "SAWMILL", "WOODCUTTERHUT", "GUARDTOWERSMALL", "GRAINFARM", "MILL", "STONECUTTERHUT", "VINYARD", "RESIDENCESMALL", "FORESTERHUT", "BAKERY", "WOODCUTTERHUT"],
    }
}

impl Town {
    /// What stands there.
    pub fn kinds(&self, game: Game) -> BTreeSet<terms::House> {
        let kind = |house: &House| {
            let kind = kinds(game).iter().find(|k| k.name == house.name);
            if kind.is_none() {
                log::warn!("nobody knows a {}", house.name);
            }
            kind.map(|k| k.house)
        };
        self.houses.iter().filter_map(kind).collect()
    }

    /// Finds level, dry places without woods for a few houses around the start, or for one of each kind, and
    /// roads.
    pub fn few(found: &Found, all: bool) -> Town {
        let (game, old, land) = (found.game, Old::of(found), &found.land);
        let shape = land.shape;
        let trees: HashSet<Node> = found.things.iter().filter(|t| t.what.sort != Sort::Small).map(|t| t.node).collect();
        let far = if game == Game::Tenth { 80 } else { 45 };
        let mut near: Vec<Node> = (-far..=far).flat_map(|c| (-far..=far).map(move |r| (c, r))).collect();
        let far = |[x, z]: [f32; 2]| x.hypot(z);
        near.sort_by(|a, b| far(shape.place(*a)).total_cmp(&far(shape.place(*b))));
        let (start, each) = (found.start, game.step());
        if each > 1 {
            // (houses and flags stand on the nodes of whole fields)
            near.retain(|(c, r)| c % each == 0 && r % each == 0);
        }
        let there = |(c, r): Node| (start.0 + c, start.1 + r);
        let on = |(c, r): Node| shape.round.is_some() || ((3..shape.columns - 3).contains(&c) && (3..shape.rows - 3).contains(&r));
        let dry = |node: Node| {
            on(node) && !matches!(land.ground(node), Ground::Water | Ground::River | Ground::Swamp | Ground::Rock | Ground::Scree | Ground::Lava | Ground::Snow | Ground::Ice)
        };
        // Middle and radius of what is built
        let mut built: Vec<([f32; 2], f32)> = Vec::new();
        let mut town = Town::default();
        let each_kind: Vec<&str> = kinds(game).iter().map(|k| k.name).collect();
        for name in if all { &each_kind } else { first(game) } {
            let Some(kind) = kinds(game).iter().find(|k| k.name == *name) else { continue };
            let wide = f32::from(kind.size[0]) / old.zoom;
            let radius = 0.5 * wide;
            let around: Vec<&Node> = near.iter().take_while(|n| far(shape.place(**n)) <= radius + 0.6 * shape.field * each as f32).collect();
            let good = |step: &&Node| {
                let node = there(**step);
                let [x, z] = shape.place(node);
                let apart = built.iter().all(|(at, r)| far([at[0] - x, at[1] - z]) > r + radius + 1.8);
                if !apart || !around.iter().all(|(c, r)| dry((node.0 + c, node.1 + r))) {
                    return false;
                }
                let high = land.height(x, z);
                let level = around.iter().all(|(c, r)| {
                    let [x, z] = shape.place((node.0 + c, node.1 + r));
                    (land.height(x, z) - high).abs() < 0.22 * wide
                });
                let index = |(c, r): Node| {
                    let r = r.rem_euclid(shape.rows);
                    (if shape.round.is_some() { c.rem_euclid(shape.columns) } else { c }, r)
                };
                let grown = around.iter().filter(|(c, r)| trees.contains(&index((node.0 + c, node.1 + r)))).count();
                level && grown * 12 <= around.len()
            };
            if let Some(step) = near.iter().find(good) {
                let node = there(*step);
                built.push((shape.place(node), radius));
                town.houses.push(House { name: (*name).into(), node, done: true });
            }
        }
        // From every door to the first one by the shortest way that leaves the houses alone
        let free = |node: Node| {
            let [x, z] = shape.place(node);
            dry(node) && built.iter().all(|(at, r)| far([at[0] - x, at[1] - z]) > 0.62 * r)
        };
        let step = if game == Game::Tenth { 4 } else { i32::from(shape.field > 2.0) };
        let door = |house: &House, radius: f32| {
            // (without flags: in front of the house)
            if step > 0 {
                return (house.node.0 + step, house.node.1 + step);
            }
            let down = (radius / shape.field).ceil() as i32 + 1;
            (house.node.0 + (down + 1) / 2, house.node.1 + down)
        };
        let doors: Vec<Node> = town.houses.iter().zip(&built).map(|(h, (_, r))| door(h, *r)).collect();
        if let Some(first) = doors.first() {
            let mut from: HashMap<Node, Node> = HashMap::from([(*first, *first)]);
            let mut next = VecDeque::from([*first]);
            while let Some(node) = next.pop_front() {
                for (c, r) in AROUND {
                    let there = (node.0 + c * each, node.1 + r * each);
                    let near = (there.0 - first.0).abs().max((there.1 - first.1).abs()) < 60 * each;
                    if near && !from.contains_key(&there) && (free(there) || doors.contains(&there)) {
                        from.insert(there, node);
                        next.push_back(there);
                    }
                }
            }
            let mut roads = HashSet::new();
            for door in &doors {
                let mut at = *door;
                while let Some(before) = from.get(&at).copied().filter(|b| *b != at) {
                    let way = ((before.0 - at.0) / each, (before.1 - at.1) / each);
                    let back = (-way.0, -way.1);
                    if let Some(n) = AHEAD.iter().position(|a| *a == way) {
                        roads.insert((at, n));
                    } else if let Some(n) = AHEAD.iter().position(|a| *a == back) {
                        roads.insert((before, n));
                    }
                    at = before;
                }
            }
            town.roads = roads.into_iter().collect();
            town.roads.sort_unstable();
        }
        if game.flags() {
            town.flags = doors.into_iter().map(|node| (node, 0)).collect();
        }
        town
    }

    /// The houses as lines for a list, at the coordinates of the game.
    pub fn told(&self, game: Game, shape: &Shape) -> String {
        let line = |h: &House| {
            let (x, y) = game.told(shape, h.node);
            format!("house {} {x} {y}\n", h.name)
        };
        self.houses.iter().map(line).collect()
    }
}

/// How much of the land around a house is level; for tests and for whoever wonders.
#[cfg(test)]
mod tests {
    use super::*;
    use wusel_land::Land;

    #[test]
    fn a_house_is_as_large_as_on_its_picture() {
        // The slant of the fourth game: a cube two units wide, turned by nothing
        let old = Old { zoom: 16.0, sin: 0.577, cos: 0.816 };
        let kind = kinds(Game::Fourth).iter().find(|k| k.name == "WOODCUTTERHUT").unwrap();
        let edges = [-1.0, 1.0, -2.0 * 0.816 - 0.577, 0.577];
        let fit = fit(Game::Fourth, &old, kind, edges);
        let width = 2.0 * fit.scale * old.zoom;
        let height = (edges[3] - edges[2]) * fit.scale * old.zoom;
        assert!((width * height).sqrt() - f32::from(kind.size[0] * kind.size[1] / 100).sqrt() * 10.0 < 1.0);
        // Its lower edge is where the picture has it
        let low = (fit.off[1] * old.sin + fit.scale * edges[3]) * old.zoom;
        assert!((low - f32::from(kind.from[1] + kind.size[1])).abs() < 0.01);
        let middle = fit.off[0] * old.zoom;
        assert!((middle - (f32::from(kind.from[0]) + f32::from(kind.size[0]) / 2.0)).abs() < 0.01);
    }

    #[test]
    fn lists_are_read() {
        let shape = Shape { columns: 10, rows: 8, field: 6.0, round: Some(4) };
        let text = "house Mill 3 3 0\nsite Farm 9 4 1\nroad 1 2 2\ntree 5 5 8 0.5\ngranite 1 1 0.3\nfield 2 2 wine 1\npath 0 0\nflag 3 4 0\n";
        let town = Town::read(text, Game::Second, &shape).unwrap();
        assert_eq!((town.houses[0].node, town.houses[0].done), ((5, 3), true));
        assert_eq!((town.houses[1].node, town.houses[1].done), ((1, 4), false));
        assert_eq!((town.roads[0], town.fields[0]), (((2, 2), 2), ((3, 2), true, 1.0)));
        assert!(town.told(Game::Second, &shape).starts_with("house Mill 3 3\nhouse Farm 9 4\n"));
        assert!(Town::read("house Mill 3", Game::Second, &shape).is_err());
        assert!(Town::read("palace 3 4", Game::Second, &shape).is_err());
    }

    #[test]
    fn a_few_houses_find_room() {
        let shape = Shape { columns: 128, rows: 128, field: 1.5, round: None };
        let ground = |i: usize| if i % 128 < 50 { Ground::Water } else { Ground::Meadow };
        let cover = wusel_land::Cover::Nodes((0..shape.nodes()).map(ground).collect());
        let land = Land::new(shape, vec![2.0; shape.nodes()], cover, &[]);
        let found = Found { game: Game::Fourth, land, things: Vec::new(), start: (70, 64), pixels: [24.0, 12.0], large: 1.0, country: Country::Green };
        let town = Town::few(&found, false);
        assert_eq!(town.houses.len(), first(Game::Fourth).len());
        assert!(town.houses.iter().all(|h| h.node.0 > 52));
        assert!(!town.roads.is_empty());
    }
}

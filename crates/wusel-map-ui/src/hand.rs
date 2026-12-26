// SPDX-License-Identifier: GPL-3.0-or-later

//! The tool in somebody's hand: what is chosen in the bar and its settings.

use crate::look::{self, Stock};
use std::{collections::BTreeMap, rc::Rc};
use wusel_map::{
    brush::{Brush, Edge, MAX_RADIUS, Shape},
    doc::{Document, Game, Resource, ThingKind},
    rings::Grow,
    select::What,
    tools::{Amount, Tool, height_limits, most},
    wl,
};
use wusel_ui::node::Sign;

/// The tools of the bar. Each has the same number in every game, see [`Kit::number`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kit {
    Ground,
    Height,
    Nature,
    Resources,
    Starts,
    Things,
    Areas,
    Select,
}

impl Kit {
    /// As they stand in the bar: what changes nothing comes first.
    pub const ALL: [Kit; 8] = [Kit::Select, Kit::Ground, Kit::Height, Kit::Nature, Kit::Resources, Kit::Starts, Kit::Things, Kit::Areas];

    /// The key that chooses it, 1 to 8.
    pub fn number(self) -> u8 {
        self as u8 + 1
    }

    /// For texts: `map-tool-<key>`.
    pub fn key(self) -> &'static str {
        ["ground", "height", "nature", "resources", "starts", "things", "areas", "select"][self as usize]
    }

    pub fn sign(self) -> Sign {
        [Sign::Brush, Sign::Mountain, Sign::Tree, Sign::Gem, Sign::Flag, Sign::House, Sign::Area, Sign::Frame][self as usize]
    }

    /// The tools a map of this game has a use for.
    pub fn of(game: Game) -> Vec<Kit> {
        let has = |k: &Kit| match k {
            Kit::Things => matches!(game, Game::S3 | Game::S4),
            Kit::Areas => !areas(game).is_empty(),
            _ => true,
        };
        Kit::ALL.into_iter().filter(has).collect()
    }

    /// It works with a brush that has a size.
    pub fn has_brush(self) -> bool {
        !matches!(self, Kit::Starts | Kit::Things | Kit::Select)
    }
}

/// What a tool for heights does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heights {
    Raise,
    Level,
    Flatten,
    Smooth,
    Rough,
    Site,
}

pub const HEIGHTS: [Heights; 6] = [Heights::Raise, Heights::Level, Heights::Smooth, Heights::Flatten, Heights::Rough, Heights::Site];

/// What a tool for areas does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Areas {
    Owner,
    Dark,
    Harbour,
    Animals,
    /// Circles the script of the map can name.
    Named,
}

pub fn areas(game: Game) -> &'static [Areas] {
    match game {
        Game::S2 | Game::Widelands => &[Areas::Animals, Areas::Harbour, Areas::Named],
        Game::S4 => &[Areas::Owner, Areas::Dark, Areas::Named],
        Game::S3 => &[Areas::Owner, Areas::Named],
        // nobody owns land before the castles stand, and there are no animals
        Game::S1 => &[Areas::Named],
    }
}

/// One line of the panel beside the tools. Its texts are `map-<key>`, `map-<key>-help` and for a
/// choice `map-<key>-<option>`.
#[derive(Clone, Debug, PartialEq)]
pub struct Setting {
    pub key: &'static str,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Switch(bool),
    Choice(Vec<&'static str>, usize),
    /// Value, from, to, step, unit.
    Slider(i32, i32, i32, i32, &'static str),
}

pub struct Hand {
    pub kit: Kit,
    /// What it is when no tool is chosen: selecting, or painting as in the editors of the originals.
    pub rest: Kit,
    /// By tool: each remembers its own.
    pub brushes: [Brush; 8],
    /// Terrains with their shares, the first is the one chosen last.
    pub ground: Vec<(u16, u32)>,
    pub grow: Grow,
    /// Several grounds or things at once: choosing one adds it, or takes it away again.
    pub mixing: bool,
    /// The whole area of the same ground instead of what is under the brush.
    pub flood: bool,
    pub heights: Heights,
    pub step: i32,
    pub level: i32,
    /// "Level" takes the height where the stroke begins.
    pub from_start: bool,
    /// Stocks with their shares.
    pub nature: Vec<(Rc<Stock>, u32)>,
    pub spacing: u8,
    pub fitting: bool,
    pub replace: bool,
    /// Trees of Widelands: 0 of every age, then from the oldest to the youngest.
    pub age: u8,
    pub resource: Resource,
    pub amount: i32,
    pub add: bool,
    /// From 0.
    pub player: usize,
    pub kind: usize,
    /// By kind: `s4:bakery`.
    pub things: [String; 4],
    pub count: u8,
    /// Soldiers for the next guard house, by name; `None`: one simple one.
    pub men: Option<Vec<(String, u8)>>,
    pub areas: Areas,
    /// The chosen area with a name; as many as there are: a new one.
    pub place: usize,
    /// How far it reaches.
    pub ring: u16,
    /// Whose land and whose things, from 1; 0 nobody.
    pub owner: u8,
    /// From 1.
    pub animal: u8,
    pub what: What,
    pub turns: u8,
    pub mirrored: bool,
    /// Heights of what is put down follow the ground there.
    pub follow: bool,
}

const SHAPES: [(Shape, &str); 3] = [(Shape::Circle, "circle"), (Shape::Hexagon, "hexagon"), (Shape::Square, "square")];
const EDGES: [(Edge, &str); 3] = [(Edge::Sharp, "sharp"), (Edge::Ragged, "ragged"), (Edge::Fuzzy, "fuzzy")];
/// Backwards as in [`wl::AGES`], behind all of them.
const AGES: [&str; 5] = ["mixed", "old", "mature", "pole", "sapling"];
const GROWS: [(Grow, &str); 3] = [(Grow::Auto, "auto"), (Grow::Inside, "inside"), (Grow::Outside, "outside")];

fn at<T: PartialEq + Copy>(list: &[(T, &'static str)], v: T) -> Value {
    Value::Choice(list.iter().map(|x| x.1).collect(), list.iter().position(|x| x.0 == v).unwrap_or(0))
}

/// No pile is higher than this.
pub const PILE: i32 = 8;
/// The slider goes to here; larger brushes with the keys.
const USUAL_RADIUS: i32 = 40;
/// The edge of an area with a name is never farther from its middle.
const FARTHEST: i32 = 1000;

impl Hand {
    pub fn new(doc: &Document) -> Hand {
        let brush = |r: u16, edge: Edge, density: u8| Brush { radius: r, edge, density, ..Brush::default() };
        let mut hand = Hand {
            kit: Kit::Select,
            rest: Kit::Select,
            brushes: [
                brush(3, Edge::Ragged, 100),
                brush(4, Edge::Sharp, 100),
                brush(4, Edge::Sharp, 40),
                brush(3, Edge::Sharp, 100),
                brush(0, Edge::Sharp, 100),
                brush(0, Edge::Sharp, 100),
                brush(4, Edge::Sharp, 100),
                brush(0, Edge::Sharp, 100),
            ],
            ground: Vec::new(),
            grow: Grow::Auto,
            mixing: false,
            flood: false,
            heights: Heights::Raise,
            step: 2,
            level: 20,
            from_start: true,
            nature: Vec::new(),
            spacing: 2,
            fitting: true,
            replace: false,
            age: 0,
            resource: Resource::Coal,
            amount: 8,
            add: false,
            player: 0,
            kind: 0,
            things: Default::default(),
            count: 1,
            men: None,
            areas: Areas::Owner,
            place: 0,
            ring: 8,
            owner: 1,
            animal: 1,
            what: What::ALL,
            turns: 0,
            mirrored: false,
            follow: true,
        };
        hand.fit(doc);
        hand
    }

    /// Another map: what it does not have is not in the hand any more.
    pub fn fit(&mut self, doc: &Document) {
        let game = doc.ground();
        let grounds = look::grounds(doc);
        self.ground.retain(|g| grounds.iter().any(|x| x.id == g.0));
        if self.ground.is_empty() {
            self.ground.extend(grounds.iter().find(|g| game != Game::S2 || g.name.starts_with("meadow")).or(grounds.first()).map(|g| (g.id, 1)));
        }
        // (each world of Widelands has mixes of its own)
        let stocks = look::stocks(game, doc.landscape());
        self.nature.retain(|n| stocks.contains(&n.0));
        if self.nature.is_empty() {
            self.nature.extend(stocks.into_iter().next().map(|s| (Rc::new(s), 1)));
        }
        if !look::resources(game).contains(&self.resource) {
            self.resource = Resource::Coal;
        }
        self.amount = self.amount.clamp(1, most(game, self.resource));
        for (n, (kind, _)) in look::KINDS.iter().enumerate() {
            if Game::of(&self.things[n]) != Some(game) {
                self.things[n] = look::things(game, *kind).into_iter().next().unwrap_or_default();
            }
        }
        if !areas(game).contains(&self.areas) {
            self.areas = areas(game).first().copied().unwrap_or(Areas::Owner);
        }
        let places = &doc.info().places;
        self.place = self.place.min(places.len());
        self.ring = places.get(self.place).map_or(self.ring, |p| p.radius);
        if !Kit::of(game).contains(&self.kit) {
            self.kit = self.rest;
        }
        self.kind = self.kind.min(look::kinds(game).end.saturating_sub(1));
        self.level = self.level.clamp(0, height_limits(game).top);
        let players = doc.info().players.len();
        self.player = self.player.min(players.saturating_sub(1));
        self.owner = self.owner.min(players as u8);
    }

    pub fn take_ground(&mut self, id: u16) {
        choose(&mut self.ground, id, self.mixing, |a, b| a == b);
    }

    pub fn take_stock(&mut self, s: Rc<Stock>) {
        choose(&mut self.nature, s, self.mixing, |a, b| a.name == b.name);
    }

    /// The share of what was chosen last in a mix, 1 to 10.
    pub fn share(&self) -> u32 {
        match self.kit {
            Kit::Nature => self.nature.first().map_or(1, |n| n.1),
            _ => self.ground.first().map_or(1, |g| g.1),
        }
    }

    pub fn set_share(&mut self, n: u32) {
        let n = n.clamp(1, 10);
        match self.kit {
            Kit::Nature => self.nature.iter_mut().take(1).for_each(|x| x.1 = n),
            _ => self.ground.iter_mut().take(1).for_each(|x| x.1 = n),
        }
    }

    pub fn brush(&self) -> &Brush {
        &self.brushes[self.kit as usize]
    }

    pub fn brush_mut(&mut self) -> &mut Brush {
        &mut self.brushes[self.kit as usize]
    }

    /// The size of what a click changes: one point for tools without a brush.
    pub fn radius(&self) -> u16 {
        let single = !self.kit.has_brush() || (self.kit == Kit::Height && self.heights == Heights::Site) || (self.flood && matches!(self.kit, Kit::Ground | Kit::Nature));
        if single { 0 } else { self.brush().radius }
    }

    /// The tool for a stroke. `other`: the opposite of it, for the other button. `None`: this one
    /// does not work with strokes.
    pub fn tool(&self, doc: &Document, other: bool) -> Option<Tool> {
        Some(match self.kit {
            Kit::Ground if self.ground.is_empty() => return None,
            Kit::Ground => {
                let mix = if other { vec![(self.opposite(doc), 1)] } else { self.ground.clone() };
                Tool::Ground { mix, grow: self.grow }
            }
            Kit::Height => match (self.heights, other) {
                (Heights::Raise, false) => Tool::Raise(self.step),
                (_, true) if self.heights != Heights::Smooth => Tool::Raise(-self.step),
                (Heights::Level, _) => Tool::Level(self.level),
                (Heights::Flatten, _) => Tool::Flatten,
                (Heights::Smooth, false) => Tool::Smooth,
                (Heights::Rough, _) | (Heights::Smooth, true) => Tool::Rough(-self.step, self.step),
                (Heights::Site, _) => Tool::Site(3),
                (Heights::Raise, true) => Tool::Raise(-self.step),
            },
            Kit::Nature if other => Tool::EraseObjects,
            Kit::Nature if self.nature.is_empty() => return None,
            Kit::Nature => {
                let all = self.nature.iter().flat_map(|(s, share)| s.mix.iter().map(move |m| (m.0.clone(), m.1 * share)));
                let mut mix: Vec<(String, u32)> = all.collect();
                if let (Game::Widelands, Some(age)) = (doc.ground(), self.age.checked_sub(1)) {
                    let grown = wl::AGES[wl::AGES.len() - 1 - usize::from(age).min(wl::AGES.len() - 1)];
                    mix.retain(|m| wl::tree(m.0.trim_start_matches("wl:")).is_none() || m.0.ends_with(grown));
                    mix.iter_mut().for_each(|m| m.1 = m.1.max(1));
                }
                Tool::Objects { mix, spacing: self.spacing, fitting: self.fitting, replace: self.replace }
            }
            Kit::Resources if other => Tool::Resource(None, Amount::Set(0)),
            Kit::Resources => Tool::Resource(Some(self.resource), if self.add { Amount::Add(self.amount) } else { Amount::Set(self.amount) }),
            Kit::Areas => match self.areas {
                Areas::Owner => Tool::Owner(if other { 0 } else { self.owner }),
                Areas::Dark => Tool::Dark(!other),
                Areas::Harbour => Tool::Harbour(!other),
                Areas::Animals => Tool::Animal(if other { 0 } else { self.animal }),
                Areas::Named => return None,
            },
            Kit::Starts | Kit::Things | Kit::Select => return None,
        })
    }

    /// What the other button paints: grass, or water where grass is in the hand.
    fn opposite(&self, doc: &Document) -> u16 {
        let all = look::grounds(doc);
        if doc.ground() == Game::Widelands {
            // the map's own meadow and water come first
            let of = |n: usize| all.get(n).map_or(0, |g| g.id);
            return if self.ground.first().is_some_and(|g| g.0 == of(0)) { of(1) } else { of(0) };
        }
        let find = |names: &[&str]| all.iter().find(|g| names.iter().any(|n| g.name.starts_with(n))).map(|g| g.id);
        let green = find(&["grass", "meadow 1", "pasture 1", "tundra 1", "taiga"]).unwrap_or(0);
        if self.ground.first().is_some_and(|g| g.0 == green) { find(&["water"]).unwrap_or(green) } else { green }
    }

    /// Whether a stroke goes on by itself while the pointer rests.
    pub fn repeats(&self) -> bool {
        match self.kit {
            Kit::Height => !matches!(self.heights, Heights::Site | Heights::Level | Heights::Flatten),
            Kit::Resources => self.add,
            _ => false,
        }
    }

    /// Whose the next building or settler is: somebody always has them.
    pub fn master(&self) -> u8 {
        self.owner.max(1)
    }

    pub fn thing_kind(&self) -> ThingKind {
        look::KINDS[self.kind.min(3)].0
    }

    // ---- settings ----

    pub fn settings(&self, doc: &Document) -> Vec<Setting> {
        let game = doc.ground();
        let mut out = Vec::new();
        let mut add = |key, value| out.push(Setting { key, value });
        let b = self.brush();
        let radius = |b: &Brush| Value::Slider(b.radius.into(), 0, USUAL_RADIUS.max(b.radius.into()), 1, " ");
        let percent = |v: u8| Value::Slider(v.into(), 5, 100, 5, " %");
        match self.kit {
            Kit::Ground => {
                add("flood", Value::Switch(self.flood));
                if !self.flood {
                    add("size", radius(b));
                    add("shape", at(&SHAPES, b.shape));
                    add("edge", at(&EDGES, b.edge));
                }
                if game.has_rings() {
                    add("grow", at(&GROWS, self.grow));
                }
            }
            Kit::Height => {
                if self.heights != Heights::Site {
                    add("size", radius(b));
                    add("shape", at(&SHAPES, b.shape));
                }
                if self.heights == Heights::Level {
                    add("from-start", Value::Switch(self.from_start));
                    if !self.from_start {
                        add("level", Value::Slider(self.level, 0, height_limits(game).top, 1, " "));
                    }
                } else if matches!(self.heights, Heights::Raise | Heights::Rough) {
                    add("step", Value::Slider(self.step, 1, 12, 1, " "));
                }
            }
            Kit::Nature => {
                add("flood", Value::Switch(self.flood));
                if !self.flood {
                    add("size", radius(b));
                    add("shape", at(&SHAPES, b.shape));
                }
                add("density", percent(b.density));
                add("spacing", Value::Slider(self.spacing.into(), 1, 8, 1, " "));
                add("fitting", Value::Switch(self.fitting));
                add("replace", Value::Switch(self.replace));
                if game == Game::Widelands {
                    add("age", Value::Choice(AGES.to_vec(), self.age.into()));
                }
            }
            Kit::Resources => {
                add("size", radius(b));
                add("shape", at(&SHAPES, b.shape));
                add("amount", Value::Slider(self.amount, 1, most(game, self.resource), 1, " "));
                add("add", Value::Switch(self.add));
                add("density", percent(b.density));
            }
            Kit::Starts => {}
            Kit::Things => {
                if self.thing_kind() == ThingKind::Goods {
                    add("count", Value::Slider(self.count.into(), 1, PILE, 1, " "));
                }
            }
            Kit::Areas if self.areas == Areas::Named => add("ring", Value::Slider(self.ring.into(), 1, USUAL_RADIUS.max(self.ring.into()), 1, " ")),
            Kit::Areas => {
                add("size", radius(b));
                add("shape", at(&SHAPES, b.shape));
            }
            Kit::Select => {
                let w = &self.what;
                for (key, on) in [("what-ground", w.ground), ("what-heights", w.heights), ("what-objects", w.objects), ("what-resources", w.resources)] {
                    add(key, Value::Switch(on));
                }
                if matches!(game, Game::S3 | Game::S4) {
                    add("what-things", Value::Switch(w.things));
                }
                add("follow", Value::Switch(self.follow));
            }
        }
        out
    }

    /// Takes a new value of a setting; `false`: there is none of this name.
    pub fn set(&mut self, doc: &Document, key: &str, value: f32) -> bool {
        let (n, on) = (value.round() as i32, value > 0.5);
        let index = n.max(0) as usize;
        match key {
            "flood" => self.flood = on,
            "size" => self.brush_mut().radius = n.clamp(0, MAX_RADIUS.into()) as u16,
            "ring" => self.ring = n.clamp(1, FARTHEST) as u16,
            "shape" => self.brush_mut().shape = SHAPES[index.min(2)].0,
            "edge" => self.brush_mut().edge = EDGES[index.min(2)].0,
            "grow" => self.grow = GROWS[index.min(2)].0,
            "from-start" => self.from_start = on,
            "level" => self.level = n,
            "step" => self.step = n.clamp(1, 12),
            "density" => self.brush_mut().density = n.clamp(1, 100) as u8,
            "spacing" => self.spacing = n.clamp(0, 20) as u8,
            "fitting" => self.fitting = on,
            "replace" => self.replace = on,
            "age" => self.age = index.min(AGES.len() - 1) as u8,
            "amount" => self.amount = n.clamp(1, most(doc.ground(), self.resource)),
            "add" => self.add = on,
            "count" => self.count = n.clamp(1, PILE) as u8,
            "what-ground" => self.what.ground = on,
            "what-heights" => self.what.heights = on,
            "what-objects" => self.what.objects = on,
            "what-resources" => (self.what.resources, self.what.owner) = (on, on),
            "what-things" => self.what.things = on,
            "follow" => self.follow = on,
            _ => return false,
        }
        true
    }

    /// What does not depend on the map, by name: `ground.size`, `step`. Numbers of choices are for ever.
    pub fn kept(&self) -> BTreeMap<String, i32> {
        let mut out = BTreeMap::new();
        let mut add = |key: &str, n: usize| _ = out.insert(key.to_owned(), n as i32);
        for kit in Kit::ALL.into_iter().filter(|k| k.has_brush()) {
            let b = &self.brushes[kit as usize];
            let of = |key: &str| format!("{}.{key}", kit.key());
            add(&of("size"), b.radius.into());
            add(&of("shape"), SHAPES.iter().position(|s| s.0 == b.shape).unwrap_or(0));
            add(&of("edge"), EDGES.iter().position(|e| e.0 == b.edge).unwrap_or(0));
            add(&of("density"), b.density.into());
        }
        add("tool", self.kit as usize);
        add("heights", HEIGHTS.iter().position(|h| *h == self.heights).unwrap_or(0));
        add("grow", GROWS.iter().position(|g| g.0 == self.grow).unwrap_or(0));
        let w = &self.what;
        let switches = [
            ("flood", self.flood),
            ("from-start", self.from_start),
            ("fitting", self.fitting),
            ("replace", self.replace),
            ("add", self.add),
            ("follow", self.follow),
            ("what-ground", w.ground),
            ("what-heights", w.heights),
            ("what-objects", w.objects),
            ("what-resources", w.resources),
            ("what-things", w.things),
        ];
        switches.iter().for_each(|(key, on)| add(key, (*on).into()));
        for (key, n) in [("level", self.level), ("step", self.step), ("amount", self.amount)] {
            add(key, n.max(0) as usize);
        }
        add("spacing", self.spacing.into());
        add("count", self.count.into());
        out
    }

    /// As it was another time, perhaps for another map.
    pub fn take_up(&mut self, doc: &Document, kept: &BTreeMap<String, i32>) {
        for (key, n) in kept {
            // (what is not known here changes nothing)
            let Some((kit, key)) = key.split_once('.') else {
                self.set(doc, key, *n as f32);
                continue;
            };
            if let Some(kit) = Kit::ALL.into_iter().find(|k| k.key() == kit) {
                self.kit = kit;
                self.set(doc, key, *n as f32);
            }
        }
        let at = |key: &str| kept.get(key).and_then(|n| usize::try_from(*n).ok());
        // (whoever chooses with an empty hand begins with one)
        let tool = at("tool").and_then(|n| Kit::ALL.into_iter().find(|k| *k as usize == n));
        self.kit = if self.rest == Kit::Select { Kit::Select } else { tool.unwrap_or(self.rest) };
        self.heights = at("heights").and_then(|n| HEIGHTS.get(n)).copied().unwrap_or(self.heights);
        self.fit(doc);
    }

    /// Larger or smaller brush: small ones by one point, large ones faster.
    pub fn resize(&mut self, steps: i32) {
        if self.kit == Kit::Areas && self.areas == Areas::Named {
            let r = i32::from(self.ring);
            self.ring = (r + steps * (r / 8).max(1)).clamp(1, FARTHEST) as u16;
            return;
        }
        let r = i32::from(self.brush().radius);
        let by = (r / 8).max(1);
        self.brush_mut().radius = (r + steps * by).clamp(0, MAX_RADIUS.into()) as u16;
    }

    /// Stronger or weaker: whatever that is for this tool.
    pub fn strengthen(&mut self, doc: &Document, steps: i32) {
        match self.kit {
            Kit::Height => self.step = (self.step + steps).clamp(1, 12),
            Kit::Resources => self.amount = (self.amount + steps).clamp(1, most(doc.ground(), self.resource)),
            _ => self.brush_mut().density = (i32::from(self.brush().density) + steps * 10).clamp(5, 100) as u8,
        }
    }
}

/// Chooses one thing, or with `mixing` one more. What is in the mix already goes out of it, but
/// something always stays.
fn choose<T>(list: &mut Vec<(T, u32)>, new: T, mixing: bool, same: impl Fn(&T, &T) -> bool) {
    if !mixing {
        *list = vec![(new, 1)];
    } else if let Some(n) = list.iter().position(|x| same(&x.0, &new)) {
        if list.len() > 1 {
            list.remove(n);
        }
    } else {
        list.insert(0, (new, 5));
    }
}

pub fn height_key(h: Heights) -> &'static str {
    match h {
        Heights::Raise => "raise",
        Heights::Level => "level",
        Heights::Flatten => "flatten",
        Heights::Smooth => "smooth",
        Heights::Rough => "rough",
        Heights::Site => "site",
    }
}

pub fn area_key(a: Areas) -> &'static str {
    match a {
        Areas::Owner => "owner",
        Areas::Dark => "dark",
        Areas::Harbour => "harbour",
        Areas::Animals => "animals",
        Areas::Named => "named",
    }
}

/// What a resource is called in the texts: `map-resource-<key>`.
pub fn resource_key(r: Resource) -> &'static str {
    match r {
        Resource::Fish => "fish",
        Resource::Coal => "coal",
        Resource::Iron => "iron",
        Resource::Gold => "gold",
        Resource::Stone => "stone",
        Resource::Sulfur => "sulfur",
        Resource::Gems => "gems",
        Resource::Water => "water",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tools_are_as_they_were() {
        let s4 = Document::new(Game::S4, 0, 128, 128).unwrap();
        let mut h = Hand::new(&s4);
        let fresh = h.kept();
        h.kit = Kit::Nature;
        h.set(&s4, "size", 9.0);
        h.set(&s4, "density", 65.0);
        h.set(&s4, "spacing", 5.0);
        h.kit = Kit::Things;
        h.set(&s4, "count", 5.0);
        (h.heights, h.what.things) = (Heights::Rough, false);
        let kept = h.kept();
        assert_ne!(kept, fresh);
        let mut empty = Hand::new(&s4);
        empty.take_up(&s4, &kept);
        assert_eq!((empty.kit, empty.count, empty.brushes[Kit::Nature as usize].radius), (Kit::Select, 5, 9));
        // whoever paints with the left button always has a tool
        let mut other = Hand { rest: Kit::Ground, ..Hand::new(&s4) };
        other.take_up(&s4, &kept);
        assert_eq!(other.kept(), kept);
        assert_eq!((other.kit, other.brushes[Kit::Nature as usize].radius, other.brushes[Kit::Ground as usize].radius), (Kit::Things, 9, 3));

        // there are no things on maps of this game, and nobody has to understand everything
        let s2 = Document::new(Game::S2, 0, 64, 64).unwrap();
        let mut other = Hand { rest: Kit::Ground, ..Hand::new(&s2) };
        let strange = [("tool", 99), ("sky.size", 7), ("colour", 3), ("ground.size", -4), ("ground.edge", 77), ("heights", -1)];
        other.take_up(&s2, &kept.into_iter().chain(strange.map(|(k, n)| (k.to_string(), n))).collect());
        assert_eq!((other.kit, other.heights, other.brushes[0].radius), (Kit::Ground, Heights::Raise, 0));
        other.take_up(&s2, &BTreeMap::new());
        assert_eq!(other.kit, Kit::Ground);
    }
}

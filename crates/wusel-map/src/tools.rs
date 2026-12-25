// SPDX-License-Identifier: GPL-3.0-or-later

//! What the brushes do.

use crate::brush::{Brush, Spot, noise, spots_of};
use crate::doc::{Game, Layer, Player, Resource, Thing, ThingKind};
use crate::edit::Editor;
use crate::grid::Hex;
use crate::houses::{self, Houses};
use crate::names::object_kind;
use crate::rings::{self, Grow};
use crate::sheet::Sheet;
use crate::terrain::{Kind, Table, kinds, layer_of};
use crate::sites::Rules;
use crate::{Error, Result, heights, s1, s2, tidy, wl};

/// How a height tool or resource tool changes what is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Amount {
    Set(i32),
    Add(i32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tool {
    /// Paints terrain, several mixed by their share if wanted. `grow` says
    /// where the rings of Settlers III and IV go.
    Ground { mix: Vec<(u16, u32)>, grow: Grow },
    /// Settlers II and Widelands: whether a harbour can be built here.
    Harbour(bool),
    /// Raises by so much, lowers if negative.
    Raise(i32),
    /// Pulls the ground to a height.
    Level(i32),
    /// To the average height under the brush.
    Flatten,
    Smooth,
    /// Adds a random height from the first to the second.
    Rough(i32, i32),
    /// Makes room for the largest building at every point under the brush
    /// (use a brush of one point). The radius counts for Settlers III and IV.
    Site(u8),
    /// Objects mixed by their share. `spacing`: steps between them. `fitting`:
    /// only where they grow. `replace`: also where something stands already.
    Objects { mix: Vec<(String, u32)>, spacing: u8, fitting: bool, replace: bool },
    EraseObjects,
    /// What lies in the ground, only where it can. `None` takes everything
    /// away.
    Resource(Option<Resource>, Amount),
    /// Whose land it is: 0 = nobody, else the player from 1.
    Owner(u8),
    /// Settlers IV: land of the Dark Tribe.
    Dark(bool),
    /// Settlers II and Widelands: an animal starts here, 0 = none.
    Animal(u8),
}

impl Tool {
    /// Label for the undo button.
    pub fn label(&self) -> &'static str {
        match self {
            Tool::Ground { .. } => "ground",
            Tool::Harbour(_) => "harbour",
            Tool::Raise(_) | Tool::Level(_) | Tool::Flatten | Tool::Smooth | Tool::Rough(..) => "height",
            Tool::Site(_) => "site",
            Tool::Objects { .. } | Tool::EraseObjects => "objects",
            Tool::Resource(..) => "resources",
            Tool::Owner(_) => "owner",
            Tool::Dark(_) => "dark",
            Tool::Animal(_) => "animals",
        }
    }
}

/// Largest amount of a resource at one point.
pub fn most(ground: Game, kind: Resource) -> i32 {
    match (ground, kind) {
        (Game::S2, Resource::Fish) => 15,
        (Game::S2, _) => 7,
        (Game::S3 | Game::S4, _) => 15,
        (Game::S1, _) => s1::MOST,
        (Game::Widelands, kind) => wl::most(kind),
    }
}

/// How many kinds of animals [`Tool::Animal`] knows.
pub fn animals(ground: Game) -> u8 {
    match ground {
        Game::S2 => 6,
        Game::Widelands => wl::CRITTERS.len() as u8,
        _ => 0,
    }
}

/// Chooses one of a list by shares; the same number gives the same choice.
fn choose<T>(mix: &[(T, u32)], noise: u32) -> Option<&T> {
    let all: u64 = mix.iter().map(|m| m.1 as u64).sum();
    if all == 0 {
        return None;
    }
    // the low half of the noise has decided already whether to do anything
    let mut n = (noise.rotate_right(8) as u64 * all) >> 32;
    for (what, share) in mix {
        if n < *share as u64 {
            return Some(what);
        }
        n -= *share as u64;
    }
    None
}

impl Editor {
    /// Moves a brush from one point to another. Between
    /// [`Editor::begin`] and [`Editor::commit`] any number of these make one
    /// undo step; give them all the same `seed`.
    pub fn stroke(&mut self, tool: &Tool, brush: &Brush, from: usize, to: usize, seed: u64) -> Result<()> {
        if from >= self.grid().len() || to >= self.grid().len() {
            return Err(Error::Invalid("the point is not on the map".into()));
        }
        let spots = brush.spots(self.grid(), self.images(), from, to, seed);
        self.apply_tool(tool, &spots, seed)
    }

    /// Uses a tool on chosen points, such as those of [`crate::brush::flood`]
    /// or a selection. `density`: how many of them, in percent.
    pub fn fill(&mut self, tool: &Tool, cells: &[usize], density: u8, seed: u64) -> Result<()> {
        let len = self.grid().len();
        let cells: Vec<usize> = cells.iter().copied().filter(|&i| i < len).collect();
        let mut spots = spots_of(self.grid(), self.images(), &cells, seed);
        spots.retain(|s| (s.noise >> 16) % 100 < density as u32);
        self.apply_tool(tool, &spots, seed)
    }

    /// Uses a tool on spots. Everything that follows from it (slopes, light,
    /// objects under water) is done as well.
    pub fn apply_tool(&mut self, tool: &Tool, spots: &[Spot], seed: u64) -> Result<()> {
        self.step(tool.label(), |e| {
            let mark = e.mark();
            e.use_tool(tool, spots, seed)?;
            e.tidy(mark);
            Ok(())
        })
    }

    fn use_tool(&mut self, tool: &Tool, spots: &[Spot], seed: u64) -> Result<()> {
        let hit = || spots.iter().filter(|s| s.hit);
        match tool {
            Tool::Ground { mix, grow } => match self.doc().ground() {
                Game::S3 | Game::S4 => self.paint_rings(mix, *grow, spots),
                Game::S1 | Game::S2 | Game::Widelands => {
                    let hit: Vec<usize> = hit().map(|s| s.at).collect();
                    let triangles = self.triangles_under(&hit);
                    self.paint_triangles(mix, &triangles, seed);
                }
            },
            Tool::Harbour(on) => hit().for_each(|s| self.set(Layer::Harbour, s.at, *on as u16)),
            Tool::Raise(_) | Tool::Level(_) | Tool::Flatten | Tool::Smooth | Tool::Rough(..) => {
                let wanted = self.new_heights(tool, spots);
                self.set_heights(&wanted);
            }
            Tool::Site(radius) => {
                let sites: Vec<usize> = hit().map(|s| s.at).collect();
                for i in sites {
                    let wanted = match self.doc().ground() {
                        Game::S2 => {
                            self.set(Layer::Harbour, i, 0);
                            s2::level_site(self.doc(), self.grid(), i)
                        }
                        Game::Widelands => wl::level_site(self.doc(), self.grid(), i),
                        _ => {
                            let cells = self.grid().around(i, *radius as i32);
                            let h = self.average(&cells);
                            cells.into_iter().map(|i| (i, h)).collect()
                        }
                    };
                    self.set_heights(&wanted);
                }
            }
            Tool::Objects { mix, spacing, fitting, replace } => {
                self.plant(mix, *spacing as i32, *fitting, *replace, spots)?;
            }
            Tool::EraseObjects => hit().for_each(|s| self.set(Layer::Object, s.at, 0)),
            Tool::Resource(kind, amount) => self.enrich(*kind, *amount, spots),
            Tool::Owner(player) => {
                if *player as usize > self.doc().info().players.len() {
                    return Err(Error::Invalid(format!("there is no player {player}")));
                }
                hit().for_each(|s| self.set(Layer::Owner, s.at, *player as u16));
            }
            Tool::Dark(on) => hit().for_each(|s| self.set(Layer::Dark, s.at, *on as u16)),
            Tool::Animal(kind) => {
                let kinds = animals(self.doc().ground());
                hit().for_each(|s| self.set(Layer::Animal, s.at, (*kind).min(kinds).into()));
            }
        }
        Ok(())
    }

    /// The first terrain of the mix fills the brush, the others are sprinkled
    /// into it.
    fn paint_rings(&mut self, mix: &[(u16, u32)], grow: Grow, spots: &[Spot]) {
        let Some(table) = Table::of(self.doc().ground()) else { return };
        let mut mix: Vec<(u16, u32)> = mix.iter().copied().filter(|m| m.1 > 0).collect();
        mix.sort_by_key(|m| std::cmp::Reverse(m.1));
        for n in 0..mix.len() {
            let chosen = |s: &&Spot| n == 0 || choose(&mix, s.noise) == Some(&mix[n].0);
            let cells: Vec<usize> = spots.iter().filter(|s| s.hit).filter(chosen).map(|s| s.at).collect();
            let grow = if n == 0 { grow } else { Grow::Inside };
            let new = rings::paint(self.grid(), table, &self.doc().full_layer(Layer::Ground), &cells, mix[n].0, grow);
            for (i, t) in new {
                self.set(Layer::Ground, i, t);
            }
        }
    }

    /// The triangles a set of points covers: those with all corners in it,
    /// and all six around a point that has none of these.
    fn triangles_under(&self, points: &[usize]) -> Vec<(usize, bool)> {
        let grid = self.grid();
        let mut inside = Sheet::new(false, grid.len());
        for &i in points {
            inside[i] = true;
        }
        let mut out = Vec::new();
        for &i in points {
            let around: Vec<(usize, bool)> = grid.triangles_around(i).into_iter().flatten().collect();
            let full = |&(j, second): &(usize, bool)| {
                let corners = crate::grid::Grid::corners(grid.hex(j), second);
                corners.iter().all(|&c| grid.at(c).is_some_and(|c| inside[c]))
            };
            let covered: Vec<(usize, bool)> = around.iter().copied().filter(full).collect();
            out.extend(if covered.is_empty() { around } else { covered });
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Paints one triangle (see [`crate::grid::Grid::corners`]) and its mirror
    /// images, where the ground consists of them.
    pub fn paint_triangle(&mut self, mix: &[(u16, u32)], owner: usize, second: bool, seed: u64) -> Result<()> {
        if owner >= self.grid().len() || !self.doc().ground().has_triangles() {
            return Err(Error::Invalid("there is no such triangle".into()));
        }
        let all = self.images().of_triangle(self.grid(), owner, second);
        self.step("ground", |e| {
            let mark = e.mark();
            e.paint_triangles(mix, &all, seed);
            e.tidy(mark);
        });
        Ok(())
    }

    fn paint_triangles(&mut self, mix: &[(u16, u32)], triangles: &[(usize, bool)], seed: u64) {
        for &(i, second) in triangles {
            let images = self.images().of_triangle(self.grid(), i, second);
            let first = images.into_iter().min().unwrap_or((i, second));
            let n = noise(seed, first.0 * 2 + first.1 as usize);
            if let Some(&terrain) = choose(mix, n) {
                self.set(layer_of(second), i, terrain);
            }
        }
    }

    pub(crate) fn average(&self, cells: &[usize]) -> i32 {
        let sum: i64 = cells.iter().map(|&i| self.doc().get(Layer::Height, i) as i64).sum();
        let n = cells.len().max(1) as i64;
        ((sum + n / 2) / n) as i32
    }

    fn new_heights(&self, tool: &Tool, spots: &[Spot]) -> Vec<(usize, i32)> {
        let h = |i: usize| self.doc().get(Layer::Height, i) as i32;
        // part of a change by the weight of the spot, rounded to the nearest
        let part = |by: i32, weight: u8| (by * weight as i32 * 2 + by.signum() * 255) / 510;
        let cells: Vec<usize> = spots.iter().map(|s| s.at).collect();
        let average = if *tool == Tool::Flatten { self.average(&cells) } else { 0 };
        let new = |s: &Spot| {
            let old = h(s.at);
            let to = |target: i32| old + part(target - old, s.weight);
            match *tool {
                Tool::Raise(by) => old + part(by, s.weight),
                Tool::Level(height) => to(height),
                Tool::Flatten => to(average),
                Tool::Smooth => {
                    let (mut sum, mut n) = (0, 0);
                    for j in self.grid().neighbours(s.at) {
                        sum += h(j);
                        n += 1;
                    }
                    to((2 * sum + n) / (2 * n.max(1)))
                }
                Tool::Rough(low, high) => {
                    let span = (high - low).max(0) as u32 + 1;
                    old + part(low + ((s.noise.rotate_right(8) as u64 * span as u64) >> 32) as i32, s.weight)
                }
                _ => old,
            }
        };
        spots.iter().map(|s| (s.at, new(s))).collect()
    }

    fn plant(
        &mut self,
        mix: &[(String, u32)],
        spacing: i32,
        fitting: bool,
        replace: bool,
        spots: &[Spot],
    ) -> Result<()> {
        let mut numbered = Vec::new();
        for (name, share) in mix {
            if Game::of(name).is_none() {
                return Err(Error::Invalid(format!("\"{name}\" is no name of an object")));
            }
            numbered.push((self.name(name)?, *share));
        }
        let ground = kinds(self.doc());
        let objects = tidy::object_kinds(self.doc());
        let starts: Vec<usize> = self.starts();
        // points and their images together, in a random order
        let mut order: Vec<&Spot> = spots.iter().filter(|s| s.hit).collect();
        order.sort_unstable_by_key(|s| (s.noise, s.first, s.at));
        for all in order.chunk_by(|a, b| a.first == b.first) {
            let Some(&object) = choose(&numbered, all[0].noise) else { continue };
            let fits = |e: &Editor, i: usize| {
                let doc = e.doc();
                let old = doc.get(Layer::Object, i);
                if old == object || (old != 0 && !replace) || starts.contains(&i) {
                    return false;
                }
                if spacing > 1 && e.grid().around(i, spacing - 1).iter().any(|&j| j != i && doc.get(Layer::Object, j) != 0) {
                    return false;
                }
                if !fitting {
                    return true;
                }
                let kind = objects[object as usize];
                if doc.ground().has_triangles() {
                    doc.around_point(i).all(|k| k.is_none_or(|k| kind.fits(k)))
                } else {
                    let k = ground.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
                    k.is_none_or(|k| kind.fits(k))
                }
            };
            let apart = |a: &Spot, b: &Spot| a.at == b.at || self.grid().distance(a.at, b.at) >= spacing;
            if all.iter().all(|s| fits(self, s.at)) && all.iter().all(|a| all.iter().all(|b| apart(a, b))) {
                for s in all {
                    self.set(Layer::Object, s.at, object);
                }
            }
        }
        Ok(())
    }

    /// Whether something can lie in the ground at a place.
    pub fn resource_fits(&self, at: usize, kind: Resource) -> bool {
        match Rules::of(self.doc(), self.grid()) {
            Some(r) => r.resource_fits(at, kind),
            None => tidy::resource_fits(self.doc(), &kinds(self.doc()), at, kind),
        }
    }

    /// Whether something of this name can grow or stand on the ground of a place.
    pub fn object_fits(&self, at: usize, name: &str) -> bool {
        let (doc, kind) = (self.doc(), object_kind(name));
        if doc.ground().has_triangles() {
            return doc.around_point(at).all(|k| k.is_none_or(|k| kind.fits(k)));
        }
        let k = kinds(doc).get(doc.get(Layer::Ground, at) as usize).copied().flatten();
        k.is_none_or(|k| kind.fits(k))
    }

    fn enrich(&mut self, kind: Option<Resource>, amount: Amount, spots: &[Spot]) {
        let Some(kind) = kind else {
            let clear: Vec<usize> = spots.iter().filter(|s| s.hit).map(|s| s.at).collect();
            for i in clear {
                // mountains of Settlers II without ore have a number of their own
                let empty = match Resource::read(self.doc().get(Layer::Resource, i)) {
                    Some((r, _)) if self.doc().ground() == Game::S2 && r.is_ore() => Resource::Coal.value(0),
                    _ => 0,
                };
                self.set(Layer::Resource, i, empty);
            }
            return;
        };
        let ground = kinds(self.doc());
        let top = most(self.doc().ground(), kind);
        let new: Vec<(usize, u16)> = {
            let rules = Rules::of(self.doc(), self.grid());
            let value = |s: &Spot| {
                let fits = match &rules {
                    Some(r) => r.resource_fits(s.at, kind),
                    None => tidy::resource_fits(self.doc(), &ground, s.at, kind),
                };
                if !fits {
                    return None;
                }
                let old = match Resource::read(self.doc().get(Layer::Resource, s.at)) {
                    Some((k, n)) if k == kind => n as i32,
                    // less of one thing does not touch another
                    Some((_, n)) if n > 0 && matches!(amount, Amount::Add(..=0)) => return None,
                    _ => 0,
                };
                let part = |v: i32| (v * s.weight as i32 + v.signum() * 254) / 255;
                let new = match amount {
                    Amount::Set(v) => part(v),
                    Amount::Add(v) => old + part(v),
                };
                Some((s.at, kind.value(new.clamp(0, top) as u8)))
            };
            spots.iter().filter_map(value).collect()
        };
        for (i, v) in new {
            // nothing left is nothing there
            let none = v & 0xFF == 0 && rules_empty(self.doc().ground());
            self.set(Layer::Resource, i, if none { 0 } else { v });
        }
    }

    /// Points of a kind of ground, for [`Editor::fill`].
    pub fn points_of(&self, kind: Kind) -> Vec<usize> {
        (0..self.grid().len()).filter(|&i| self.doc().around_point(i).all(|k| k == Some(kind))).collect()
    }

    pub(crate) fn starts(&self) -> Vec<usize> {
        let starts = self.doc().info().players.iter().filter_map(|p| p.start);
        starts.filter_map(|(x, y)| self.grid().index(x, y)).collect()
    }

    /// Puts a player's start on the map. With a symmetry the next players get
    /// the mirror images: with four parts the players 0 to 3 belong together,
    /// 4 to 7 and so on. Missing players are added.
    pub fn place_start(&mut self, player: usize, at: usize) -> Result<()> {
        if player >= crate::doc::MAX_PLAYERS || at >= self.grid().len() {
            return Err(Error::Invalid("no such player or point".into()));
        }
        let grid = *self.grid();
        let images = self.images().clone();
        let parts = images.parts();
        let (group, me) = (player / parts * parts, player % parts);
        // the point whose image for this player is the wanted one
        let origin = images.of(&grid, at).into_iter().map(|p| p.0);
        let origin = origin.into_iter().find(|&b| images.of(&grid, b).iter().any(|&(j, n)| n == me && j == at));
        let mut new = vec![(player, at)];
        if let Some(b) = origin {
            let all = images.of(&grid, b);
            if all.len() == parts {
                new = all.into_iter().map(|(j, n)| (group + n, j)).collect();
            }
        }
        new.retain(|n| n.0 < crate::doc::MAX_PLAYERS);
        let before = self.starts();
        self.step("start", |e| {
            e.edit_info("start", |info| {
                for &(p, i) in &new {
                    if info.players.len() <= p {
                        info.players.resize(p + 1, Player::default());
                    }
                    info.players[p].start = Some(grid.xy(i));
                }
            });
            let mark = e.mark();
            for &(_, i) in &new {
                e.set(Layer::Object, i, 0);
            }
            e.tidy(mark);
            // nothing can be built around a headquarters
            let mut near = before;
            near.extend(new.iter().map(|n| n.1));
            e.survey(near);
        });
        Ok(())
    }

    /// Puts a thing and its mirror images on the map; the images of a
    /// player's things belong to the players of the images.
    pub fn place_thing(&mut self, name: &str, thing: Thing) -> Result<()> {
        let at = self.grid().index(thing.x, thing.y);
        let at = at.ok_or_else(|| Error::Invalid("the point is not on the map".into()))?;
        let grid = *self.grid();
        let all = self.images().of(&grid, at);
        let parts = self.images().parts();
        self.step("place", |e| {
            let name = e.name(name)?;
            for (i, n) in all {
                let (x, y) = grid.xy(i);
                let owner = houses::image_owner(thing.owner, n, parts);
                e.add_thing(Thing { name, x, y, owner, ..thing.clone() })?;
            }
            Ok(())
        })
    }

    /// Removes all things of a kind at most `radius` steps away, and their images. With `houses` a
    /// building is hit wherever it stands, and takes the land with it that only it has held.
    pub fn erase_things(&mut self, houses: Option<&dyn Houses>, at: usize, radius: i32, kind: ThingKind) {
        let near: Vec<usize> = self.grid().around(at, radius);
        let near: Vec<usize> = spots_of(self.grid(), self.images(), &near, 0).into_iter().map(|s| s.at).collect();
        self.step("remove", |e| e.remove_things_on(houses, &near, true, Some(kind)));
    }

    /// `cells` must be sorted. `whole`: a building is there with every point it takes up. `kind`:
    /// only those.
    pub(crate) fn remove_things_on(&mut self, houses: Option<&dyn Houses>, cells: &[usize], whole: bool, kind: Option<ThingKind>) {
        let grid = *self.grid();
        let hit = |i: usize| cells.binary_search(&i).is_ok();
        for n in (0..self.doc().things().len()).rev() {
            let t = &self.doc().things()[n];
            let Some(at) = grid.index(t.x, t.y).filter(|_| kind.is_none_or(|k| k == t.kind)) else { continue };
            let house = houses.filter(|_| t.kind == ThingKind::Building);
            let there = hit(at) || whole && house.is_some_and(|h| houses::floor_of(self.doc(), h, t).into_iter().any(hit));
            match house {
                _ if !there => {}
                Some(h) => self.pull_down(h, n),
                None => self.remove_thing(n),
            }
        }
    }
}

/// In Settlers II a mountain without ore keeps its kind with amount 0.
fn rules_empty(ground: Game) -> bool {
    ground != Game::S2
}

/// Points along a river or path: from one point to the next, `width` steps to
/// both sides. For [`Editor::fill`].
pub fn path(grid: &crate::grid::Grid, corners: &[usize], width: i32) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut add = |p: Hex| out.extend(Hex::within(width).filter_map(|d| grid.at(p + d)));
    for pair in corners.windows(2) {
        crate::brush::line(grid, pair[0], pair[1]).into_iter().for_each(&mut add);
    }
    if let [one] = corners {
        add(grid.hex(*one));
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The limits of heights, for the sliders.
pub fn height_limits(ground: Game) -> heights::Limits {
    heights::limits(ground)
}

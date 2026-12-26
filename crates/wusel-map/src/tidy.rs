// SPDX-License-Identifier: GPL-3.0-or-later

//! What follows from a change, within the same undo step: water lies flat,
//! nothing stands where it cannot, and what the games store ready-made
//! (light, blocked ground, building sites) is worked out again. Only near the
//! points that changed, so that untouched parts of an imported map stay as
//! they were.

use crate::doc::{Document, Game, Layer, Resource, blocked};
use crate::edit::Editor;
use crate::grid::Grid;
use crate::names::{Footprint, ObjectKind, footprint, object_kind};
use crate::sheet::Sheet;
use crate::sites::Rules;
use crate::terrain::{BEACH, Kind, MOUNTAIN, kinds, layer_of};
use crate::{heights, light, s1, s2};

/// By number of the object's name: how much room it takes.
pub(crate) fn footprints(doc: &Document) -> Vec<Footprint> {
    let mut out = vec![Footprint::default()];
    out.extend(doc.names().iter().map(|(_, n)| footprint(n)));
    out
}

/// By number of the object's name.
pub(crate) fn object_kinds(doc: &Document) -> Vec<ObjectKind> {
    let mut out = vec![ObjectKind::Other];
    out.extend(doc.names().iter().map(|(_, n)| object_kind(n)));
    out
}

/// What of [`Layer::Blocked`] follows from the ground and the objects.
pub(crate) fn blocked_bits(doc: &Document, grid: &Grid, i: usize, ground: &[Option<Kind>], feet: &[Footprint], reach: i32) -> u16 {
    let kind = ground.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
    let hard = kind.is_some_and(Kind::is_blocked);
    let mut out = if hard { blocked::WALK } else { 0 };
    let p = grid.hex(i);
    for d in crate::grid::Hex::within(reach) {
        let Some(j) = grid.at(p + d) else { continue };
        let object = doc.get(Layer::Object, j);
        if object == 0 {
            continue;
        }
        let foot = feet.get(object as usize).copied().unwrap_or_default();
        let near = |r: Option<u8>| r.is_some_and(|r| d.steps() <= r as i32);
        let open = foot.open_beach && doc.get(Layer::Ground, j) == BEACH;
        if near(foot.walk) && !open {
            out |= blocked::WALK;
        }
        if near(foot.build) && !hard && doc.ground() == Game::S4 {
            out |= blocked::NEAR_OBJECT;
        }
    }
    out
}

/// Farthest reach of any object on the map.
pub(crate) fn reach(feet: &[Footprint]) -> i32 {
    feet.iter().flat_map(|f| [f.walk, f.build]).flatten().max().unwrap_or(0) as i32
}

/// Whether the object at a point can stand on this ground.
pub(crate) fn object_fits(doc: &Document, ground: &[Option<Kind>], objects: &[ObjectKind], i: usize) -> bool {
    let kind = objects.get(doc.get(Layer::Object, i) as usize).copied().unwrap_or(ObjectKind::Other);
    if doc.ground().has_triangles() {
        return doc.around_point(i).flatten().any(|k| kind.fits(k));
    }
    let k = ground.get(doc.get(Layer::Ground, i) as usize).copied().flatten();
    k.is_none_or(|k| kind.fits(k))
}

/// Whether something can lie in the ground here. Drinking water can be
/// painted on any land, also for games that do not have it.
pub(crate) fn resource_fits(doc: &Document, ground: &[Option<Kind>], i: usize, kind: Resource) -> bool {
    let here = doc.get(Layer::Ground, i);
    let land = ground.get(here as usize).copied().flatten();
    match (doc.ground(), kind) {
        (Game::S3 | Game::S4, Resource::Fish) => matches!(land, Some(Kind::Water | Kind::River)),
        (Game::S3 | Game::S4, Resource::Water) => land.is_some_and(|k| !matches!(k, Kind::Water | Kind::River)),
        (Game::S3 | Game::S4, _) => here == MOUNTAIN,
        _ => true,
    }
}

fn sorted(mut list: Vec<usize>) -> Vec<usize> {
    list.sort_unstable();
    list.dedup();
    list
}

/// All points at most `reach` steps from the given ones, sorted.
fn near(grid: &Grid, points: &[usize], reach: i32) -> Vec<usize> {
    let mut seen = Sheet::new(false, grid.len());
    let mut out = Vec::new();
    for &i in points {
        let p = grid.hex(i);
        for j in crate::grid::Hex::within(reach).filter_map(|d| grid.at(p + d)) {
            if !std::mem::replace(&mut seen[j], true) {
                out.push(j);
            }
        }
    }
    sorted(out)
}

impl Editor {
    /// Puts in order what the changes since `mark` have touched.
    pub(crate) fn tidy(&mut self, mark: usize) {
        let (mut ground, mut objects) = (Vec::new(), Vec::new());
        let grid = *self.grid();
        let triangles = self.doc().ground().has_triangles();
        for (layer, i) in self.since(mark) {
            match layer {
                // with triangles all points at their corners are concerned
                Layer::Ground | Layer::Ground2 if triangles => {
                    let corners = Grid::corners(grid.hex(i), layer == Layer::Ground2);
                    ground.extend(corners.into_iter().filter_map(|c| grid.at(c)));
                }
                Layer::Ground => ground.push(i),
                Layer::Object => objects.push(i),
                _ => {}
            }
        }
        let ground = sorted(ground);
        if !ground.is_empty() {
            self.shade(&ground);
            self.sink_water(&ground);
            self.clear_unfit(&ground);
            objects.extend(ground.iter().copied());
            objects.extend(self.since(mark).filter(|c| c.0 == Layer::Object).map(|c| c.1));
        }
        self.block(sorted(objects));

        let mut heights = Vec::new();
        let mut sites = ground;
        for (layer, i) in self.since(mark) {
            match layer {
                Layer::Height => {
                    heights.push(i);
                    sites.push(i);
                }
                Layer::Object => sites.push(i),
                _ => {}
            }
        }
        self.relight(&sorted(heights));
        self.survey(sorted(sites));
    }

    /// Settlers I: the shades of the ground say how far the next other one is.
    fn shade(&mut self, points: &[usize]) {
        if self.doc().ground() != Game::S1 {
            return;
        }
        let grid = *self.grid();
        let mut triangles: Vec<(usize, bool)> =
            near(&grid, points, 2).into_iter().flat_map(|i| grid.triangles_around(i)).flatten().collect();
        triangles.sort_unstable();
        triangles.dedup();
        for (i, second, shade) in s1::shades(self.doc(), &grid, triangles.into_iter()) {
            self.set(layer_of(second), i, shade);
        }
    }

    /// New water of Settlers I, III and IV lies at height 0.
    fn sink_water(&mut self, points: &[usize]) {
        let grid = *self.grid();
        let doc = self.doc();
        if !doc.ground().has_rings() && doc.ground() != Game::S1 {
            return;
        }
        // the shore follows the water down
        let mut wanted = Vec::new();
        let slope = heights::limits(doc.ground()).slope;
        for &i in points {
            if !heights::is_pinned(doc, i) {
                continue;
            }
            for j in grid.neighbours(i) {
                let h = doc.get(Layer::Height, j) as i32;
                if h > slope && !heights::is_pinned(doc, j) {
                    wanted.push((j, slope));
                }
            }
        }
        let water: Vec<usize> = points.iter().copied().filter(|&i| heights::is_pinned(doc, i)).collect();
        for i in water {
            self.set(Layer::Height, i, 0);
        }
        self.set_heights(&wanted);
    }

    pub(crate) fn set_heights(&mut self, wanted: &[(usize, i32)]) {
        if wanted.is_empty() {
            return;
        }
        let new = heights::settle(self.doc(), self.grid(), wanted);
        for (i, h) in new {
            self.set(Layer::Height, i, h);
        }
    }

    /// Removes objects and resources the new ground does not allow.
    fn clear_unfit(&mut self, points: &[usize]) {
        let ground = kinds(self.doc());
        let objects = object_kinds(self.doc());
        let mut new = Vec::new();
        {
            let (doc, grid) = (self.doc(), self.grid());
            let rules = Rules::of(doc, grid);
            for &i in points {
                if doc.get(Layer::Object, i) != 0 && !object_fits(doc, &ground, &objects, i) {
                    new.push((Layer::Object, i, 0));
                }
                if let Some((kind, _)) = doc.resource(i) {
                    let fits = match &rules {
                        Some(r) => r.resource_fits(i, kind),
                        None => resource_fits(doc, &ground, i, kind),
                    };
                    if !fits {
                        new.push((Layer::Resource, i, 0));
                    }
                }
                if doc.ground() == Game::S1 && doc.get(Layer::Resource, i) == 0 && s1::is_open_sea(doc, grid, i) {
                    // as many as the game gives its own waters
                    new.push((Layer::Resource, i, Resource::Fish.value(s1::FISH)));
                }
            }
            if let Some(Rules::S2(rules)) = &rules {
                // whether there is fish depends on the next points as well
                for i in near(grid, points, 1) {
                    new.push((Layer::Resource, i, rules.resource(i)));
                }
            }
        }
        for (layer, i, v) in new {
            self.set(layer, i, v);
        }
    }

    /// Works out again who can walk and build around the given points.
    pub(crate) fn block(&mut self, points: Vec<usize>) {
        if points.is_empty() || !self.doc().ground().has_rings() {
            return;
        }
        let new: Vec<(usize, u16)> = {
            let (doc, grid) = (self.doc(), self.grid());
            let feet = footprints(doc);
            let ground = kinds(doc);
            let reach = reach(&feet);
            let around = near(grid, &points, reach);
            let value = |i: usize| {
                let old = doc.get(Layer::Blocked, i);
                let mut keep = old & !(blocked::WALK | blocked::NEAR_OBJECT);
                if old & blocked::BUILDING != 0 {
                    keep |= old & blocked::WALK;
                }
                (i, keep | blocked_bits(doc, grid, i, &ground, &feet, reach))
            };
            around.into_iter().map(value).collect()
        };
        for (i, v) in new {
            self.set(Layer::Blocked, i, v);
        }
    }

    fn relight(&mut self, heights: &[usize]) {
        let grid = *self.grid();
        let from = light::depends_on(self.doc().ground());
        if from.is_empty() || heights.is_empty() {
            return;
        }
        let zero = crate::grid::hex(0, 0);
        let mut points = Vec::new();
        for &i in heights {
            let p = grid.hex(i);
            points.push(i);
            points.extend(from.iter().filter_map(|&d| grid.at(p + (zero - d))));
        }
        for i in sorted(points) {
            if let Some(v) = light::value(self.doc(), &grid, i) {
                self.set(Layer::Light, i, v);
                // a mark of Settlers IV that makes the point black
                let marks = self.doc().get(Layer::Marks, i);
                if self.doc().ground() == Game::S4 {
                    self.set(Layer::Marks, i, marks & !0x80);
                }
            }
        }
    }

    /// Settlers II: what can be built near the given points.
    pub(crate) fn survey(&mut self, points: Vec<usize>) {
        if points.is_empty() || self.doc().ground() != Game::S2 {
            return;
        }
        let new: Vec<(usize, u16)> = {
            let (doc, grid) = (self.doc(), self.grid());
            let rules = s2::Rules::new(doc, grid);
            let around = near(grid, &points, 2);
            around.into_iter().map(|i| (i, rules.site(i))).collect()
        };
        for (i, v) in new {
            // the higher bits have no known meaning, so a value that says the
            // same stays
            if self.doc().get(Layer::Site, i) & 7 != v {
                self.set(Layer::Site, i, v);
            }
        }
    }
}

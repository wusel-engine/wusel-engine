// SPDX-License-Identifier: GPL-3.0-or-later

//! Areas with a name, for the script of the map (`area("hill")`): circles that are put down, pulled
//! and called something. What is inside is what counts in a match.

use crate::{
    desk::{Desk, Doing},
    hand::{Areas, Kit},
    marks::Pencil,
};
use wusel_input::feel;
use wusel_map::{
    doc::{Game, Info, Place},
    grid::{Hex, hex},
};
use wusel_match::script::blocks::quote;
use wusel_ui::{draw::List, theme::Role, ui::Ui};

/// The longest name.
pub const NAME: usize = 40;

/// Whether a point that far from the middle belongs to an area.
fn is_inside(game: Game, way: Hex, radius: u16) -> bool {
    let r = i64::from(radius);
    match game {
        // as it looks on the screen; elsewhere steps count
        Game::S3 | Game::S4 => {
            let (a, b) = (i64::from(way.a), i64::from(way.b));
            a * a - a * b + b * b <= r * r
        }
        _ => i64::from(way.steps()) <= r,
    }
}

/// So many places around the middle, at the edge of an area.
fn edge(game: Game, radius: u16, count: usize) -> Vec<(f32, f32)> {
    let r = f32::from(radius);
    (0..count)
        .map(|n| {
            let part = n as f32 / count as f32;
            if matches!(game, Game::S3 | Game::S4) {
                let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
                let b = sin * r * 2.0 / 3f32.sqrt();
                return (cos * r + b / 2.0, b);
            }
            // from corner to corner
            let (side, on) = ((part * 6.0) as usize % 6, (part * 6.0).fract());
            let around = [hex(1, 0), hex(1, 1), hex(0, 1), hex(-1, 0), hex(-1, -1), hex(0, -1)];
            let (from, to) = (around[side], around[(side + 1) % 6]);
            let between = |a: i32, b: i32| (a as f32 + (b - a) as f32 * on) * r;
            (between(from.a, to.a), between(from.b, to.b))
        })
        .collect()
}

/// Another name for an area, in the script of the map too. `false`: another one has it already.
fn rename(info: &mut Info, n: usize, name: &str) -> bool {
    if info.places.iter().enumerate().any(|(k, p)| k != n && p.name == name) {
        return false;
    }
    let Some(p) = info.places.get_mut(n) else { return false };
    let old = std::mem::replace(&mut p.name, name.to_string());
    if let Some(s) = info.script.as_mut().filter(|s| s.is_own()) {
        s.source = s.source.replace(&format!("area({})", quote(&old)), &format!("area({})", quote(name)));
    }
    true
}

impl Pencil<'_> {
    /// An area: its edge, and its middle if it is the chosen one.
    pub fn area(&mut self, at: Hex, radius: u16, strength: u8, is_chosen: bool) {
        let game = self.sight.doc.ground();
        let cell = self.sight.measure.across * self.sight.eye.zoom;
        let count = (f32::from(radius) * cell * 6.0 / (self.thin * 7.0)).clamp(6.0, 400.0) as usize;
        let color = if is_chosen { [255, 228, 110, strength] } else { [255, 255, 255, strength] };
        for (a, b) in edge(game, radius, count) {
            let p = self.sight.between((at.a as f32 + a, at.b as f32 + b));
            self.dot(p, self.thin * 1.7, color);
        }
        let middle = self.sight.screen(at);
        self.dot(middle, self.thin * if is_chosen { 3.0 } else { 2.0 }, color);
    }
}

impl Desk {
    pub(crate) fn names_areas(&self) -> bool {
        self.hand.kit == Kit::Areas && self.hand.areas == Areas::Named
    }

    /// The areas a point lies in, the smallest first.
    pub(crate) fn areas_at(&self, at: usize) -> Vec<usize> {
        let (doc, grid) = (self.ed.doc(), self.ed.grid());
        let places = &doc.info().places;
        let has = |p: &Place| grid.index(p.x, p.y).is_some_and(|i| is_inside(doc.ground(), grid.way(i, at), p.radius));
        let mut all: Vec<usize> = (0..places.len()).filter(|n| has(&places[*n])).collect();
        all.sort_by_key(|n| places[*n].radius);
        all
    }

    /// The button goes down with the tool for areas.
    pub(crate) fn press_area(&mut self, at: usize, other: bool) {
        self.fresh = true;
        let there = self.areas_at(at);
        let chosen = self.hand.place;
        let n = there.iter().find(|n| **n == chosen).or(there.first()).copied();
        if other {
            let Some(n) = n else { return self.refused("map-none-here") };
            self.ed.edit_info("areas", |i| _ = i.places.remove(n));
            self.hand.place = chosen.min(self.ed.doc().info().places.len());
            return self.rumble(feel::DONE);
        }
        // (a new one may lie in another)
        let is_new = chosen >= self.ed.doc().info().places.len();
        match n.filter(|_| !is_new) {
            Some(n) => {
                self.choose_area(n);
                let p = &self.ed.doc().info().places[n];
                let grid = self.ed.grid();
                let by = grid.index(p.x, p.y).map_or(hex(0, 0), |i| grid.way(at, i));
                self.doing = Doing::Area { n, by };
            }
            None => {
                self.hand.place = self.ed.doc().info().places.len();
                self.doing = Doing::Area { n: self.hand.place, by: hex(0, 0) };
            }
        }
    }

    /// Where the middle of an area would be that is being pulled.
    fn area_goes_to(&self, by: Hex) -> Option<usize> {
        let grid = self.ed.grid();
        grid.at(grid.hex(self.sight().point(self.pointer)?) + by)
    }

    /// The button goes up again.
    pub(crate) fn drop_area(&mut self, n: usize, by: Hex) {
        self.fresh = true;
        let Some((x, y)) = self.area_goes_to(by).map(|i| self.ed.grid().xy(i)) else { return };
        if n < self.ed.doc().info().places.len() {
            return self.ed.edit_info("areas", |i| (i.places[n].x, i.places[n].y) = (x, y));
        }
        let names: Vec<String> = self.ed.doc().info().places.iter().map(|p| p.name.clone()).collect();
        let name = (1..).map(|n| self.words.fill("map-area-n", &[("n", &n.to_string())])).find(|n| !names.contains(n));
        let radius = self.hand.ring;
        self.ed.edit_info("areas", |i| i.places.push(Place { name: name.unwrap_or_default(), x, y, radius }));
        self.hand.place = n;
        self.rumble(feel::DONE);
    }

    /// Chooses an area; one more than there are is a new one.
    pub(crate) fn choose_area(&mut self, n: usize) {
        self.hand.place = n;
        if let Some(p) = self.ed.doc().info().places.get(n) {
            self.hand.ring = p.radius;
        }
        self.fresh = true;
    }

    /// Chooses one from the list, and shows where it is.
    pub(crate) fn show_area(&mut self, n: usize) {
        self.choose_area(n);
        let Some(i) = self.ed.doc().info().places.get(n).and_then(|p| self.ed.grid().index(p.x, p.y)) else { return };
        let sight = self.sight();
        let (x, y) = sight.screen(sight.copy(i));
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
            self.go_to(i);
        }
    }

    /// The chosen area has the size of the hand.
    pub(crate) fn fit_area(&mut self) {
        let (n, radius) = (self.hand.place, self.hand.ring);
        if self.names_areas() && n < self.ed.doc().info().places.len() {
            self.ed.edit_info("areas", |i| i.places[n].radius = radius);
        }
    }

    pub(crate) fn name_area(&mut self, name: &str) {
        // (it stands between quotation marks in the script)
        let name = name.replace(['"', '\\'], "'");
        let n = self.hand.place;
        if name.is_empty() || n >= self.ed.doc().info().places.len() {
            return;
        }
        let mut done = true;
        self.ed.edit_info("areas", |i| done = rename(i, n, &name));
        if !done {
            self.refused("map-area-name-taken");
        }
    }

    /// All areas, and the one that is on its way.
    pub(crate) fn mark_areas(&self, p: &mut Pencil) {
        let grid = self.ed.grid();
        let is_hand = self.names_areas();
        let pulled = if let Doing::Area { n, by } = self.doing { Some((n, by)) } else { None };
        for (n, a) in self.ed.doc().info().places.iter().enumerate() {
            let Some(i) = grid.index(a.x, a.y).filter(|_| pulled.is_none_or(|d| d.0 != n)) else { continue };
            p.area(p.sight.copy(i), a.radius, if is_hand { 255 } else { 110 }, is_hand && self.hand.place == n);
        }
        if let Some(i) = pulled.and_then(|d| self.area_goes_to(d.1)) {
            p.area(p.sight.copy(i), self.hand.ring, 255, true);
        }
    }

    /// Their names, while they are worked on.
    pub(crate) fn area_names(&mut self) -> List {
        let mut out = List::default();
        if !self.names_areas() || !self.sheets.is_empty() || self.on_paper() {
            return out;
        }
        let sight = self.sight();
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let place = |a: &Place| Some(sight.screen(sight.copy(sight.grid.index(a.x, a.y)?)));
        let all = self.ed.doc().info().places.iter().filter_map(|a| Some((a.name.clone(), place(a)?)));
        let seen: Vec<(String, (f32, f32))> = all.filter(|(_, p)| p.0 > -200.0 && p.0 < w + 200.0 && p.1 > 0.0 && p.1 < h + 60.0).collect();
        let k = self.ui.measures().k;
        for (name, (x, y)) in seen {
            write(&mut self.ui, &mut out, &name, (x, y - 20.0 * k), k);
        }
        out
    }
}

fn write(ui: &mut Ui, list: &mut List, name: &str, at: (f32, f32), k: f32) {
    let (w, h) = ui.line_size(name, Role::Label);
    let back = wusel_ui::geom::Rect::new(at.0 - w / 2.0 - 8.0 * k, at.1 - h / 2.0 - 2.0 * k, w + 16.0 * k, h + 4.0 * k);
    list.fill(back, 6.0 * k, [12, 12, 12, 190]);
    ui.write(list, name, Role::Label, at, [255, 255, 255, 255]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_map::doc::Script;

    /// What is drawn is what counts: just inside the edge is in it, just outside is not.
    #[test]
    fn the_edge_is_where_it_ends() {
        for game in Game::ALL {
            for (a, b) in edge(game, 20, 48) {
                let at = |k: f32| hex((a * k).round() as i32, (b * k).round() as i32);
                assert!(is_inside(game, at(0.92), 20) && !is_inside(game, at(1.09), 20), "{game:?} {a} {b}");
            }
            assert!(is_inside(game, hex(0, 0), 0) && !is_inside(game, hex(1, 1), 0));
        }
    }

    #[test]
    fn the_script_goes_along_with_a_name() {
        let place = |name: &str| Place { name: name.into(), x: 1, y: 1, radius: 3 };
        let script = Script { game: Game::S4, language: Script::OWN.into(), source: "print(area(\"hill\"), \"hill\", area(\"hill 2\"))".into() };
        let mut i = Info { places: vec![place("hill"), place("mill")], script: Some(script), ..Info::default() };
        assert!(!rename(&mut i, 0, "mill"));
        assert!(rename(&mut i, 0, "top"));
        assert_eq!(i.script.unwrap().source, "print(area(\"top\"), \"hill\", area(\"hill 2\"))");
        assert_eq!(i.places[0].name, "top");
    }
}

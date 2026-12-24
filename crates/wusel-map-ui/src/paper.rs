// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheet for a rough sketch, from which the generator makes a map: the pens, going back and
//! forward, and how it looks. It knows nothing of windows and devices.

use crate::{
    canvas::dots::{Dot, Form},
    eye::{Eye, Measure},
};
use wusel_map::{
    doc::Game,
    grid::{Grid, Images},
};
use wusel_mapgen::{
    Recipe,
    settings::{Kind, Value, about},
    sketch::{CELL, Paint, Place, Sketch, Trouble, symmetry},
};
use wusel_ui::node::Sign;

/// So many steps back.
const STEPS: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pen {
    Brush,
    Line,
    Fill,
    Start,
}

impl Pen {
    pub const ALL: [Pen; 4] = [Pen::Brush, Pen::Line, Pen::Fill, Pen::Start];

    /// For texts: `map-pen-<key>`.
    pub fn key(self) -> &'static str {
        ["brush", "line", "fill", "start"][self as usize]
    }

    pub fn sign(self) -> Sign {
        [Sign::Brush, Sign::Move, Sign::Area, Sign::Flag][self as usize]
    }
}

pub struct Paper {
    /// It lies on the table; otherwise the map is seen, and the sheet waits as it was left.
    pub open: bool,
    pub game: Game,
    pub sketch: Sketch,
    grid: Grid,
    /// The word of the generator's setting.
    pub mirror: &'static str,
    images: Images,
    pub pen: Pen,
    pub paint: Paint,
    /// Radius of the brush in halves of a cell.
    pub wide: i32,
    /// Whose start is set next, from 0.
    pub player: usize,
    pub players: usize,
    undo: Vec<Sketch>,
    redo: Vec<Sketch>,
    /// The sheet before the stroke that is being drawn, and where it is.
    before: Option<(Sketch, Place)>,
    erases: bool,
    /// Whose starts the pen holds, each with the number of its image.
    held: Vec<(usize, usize)>,
    /// From the pen to the flag it took, so that a flag does not jump when it is only touched.
    grip: Place,
    /// Where the last stroke ended.
    last: Option<Place>,
    pub troubles: Vec<Trouble>,
    /// The sheet as a map or a code was made from it last: it is not lost with the editor.
    pub used: Option<Sketch>,
}

pub const WIDEST: i32 = 24;

/// So near to a flag the pen means that flag.
const NEAR: i32 = CELL * 3;

impl Paper {
    /// The sheet of a recipe, or an empty one for it.
    pub fn new(recipe: &Recipe) -> Paper {
        let game = recipe.game();
        let sketch = recipe.sketch.clone().unwrap_or_else(|| Sketch::for_recipe(recipe));
        let mut out = Paper {
            open: true,
            game,
            grid: sketch.grid(game),
            sketch,
            mirror: "none",
            images: Images::none(),
            pen: Pen::Brush,
            paint: Paint::Land,
            wide: 5,
            player: 0,
            players: 1,
            undo: Vec::new(),
            redo: Vec::new(),
            before: None,
            erases: false,
            held: Vec::new(),
            grip: (0, 0),
            last: None,
            troubles: Vec::new(),
            used: recipe.sketch.clone(),
        };
        out.follow(recipe);
        out
    }

    /// What the settings say about the sheet: how it is mirrored, and for how many.
    pub fn follow(&mut self, recipe: &Recipe) {
        self.players = match recipe.get("players") {
            Some(Value::Number(n)) => (*n).max(1) as usize,
            _ => 1,
        };
        self.player = self.player.min(self.players - 1);
        self.turn();
        let word = match recipe.get("symmetry") {
            Some(Value::Word(w)) => w.as_str(),
            _ => "none",
        };
        self.set_mirror(self.mirrors().into_iter().find(|m| *m == word).unwrap_or("none"));
    }

    /// The sheet of a recipe that came from somewhere else.
    pub fn take(&mut self, recipe: &Recipe) {
        if let Some(s) = recipe.sketch.as_ref().filter(|s| **s != self.sketch) {
            self.remember();
            self.sketch = s.clone();
            self.grid = s.grid(self.game);
        }
        self.follow(recipe);
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Words of the symmetries this sheet can have.
    pub fn mirrors(&self) -> Vec<&'static str> {
        let Some(s) = about(self.game).into_iter().find(|s| s.id == "symmetry") else { return vec!["none"] };
        let Kind::Choice { options, .. } = s.kind else { return vec!["none"] };
        let can = |w: &&str| !matches!(*w, "auto" | "copies") && symmetry(&self.grid, w).is_some();
        options.into_iter().map(|o| o.0).filter(can).collect()
    }

    pub fn symmetry(&self, word: &str) -> Option<Images> {
        symmetry(&self.grid, word)
    }

    pub fn set_mirror(&mut self, word: &'static str) {
        if let Some(images) = symmetry(&self.grid, word) {
            (self.mirror, self.images) = (word, images);
        }
    }

    // Drawing

    fn remember(&mut self) {
        let old = self.sketch.clone();
        self.keep(old);
    }

    fn keep(&mut self, old: Sketch) {
        self.redo.clear();
        self.undo.push(old);
        if self.undo.len() > STEPS {
            self.undo.remove(0);
        }
    }

    fn radius(&self) -> i32 {
        match self.paint {
            Paint::River if !self.erases => 0,
            Paint::Stones if !self.erases => (self.wide * CELL / 2).min(CELL * 3 / 2),
            _ => self.wide * CELL / 2,
        }
    }

    fn paints(&self) -> Paint {
        if self.erases { Paint::Chance } else { self.paint }
    }

    /// The pen goes down. `erases`: whatever was painted there is left to chance again.
    pub fn press(&mut self, at: Place, erases: bool) {
        self.cancel();
        self.erases = erases;
        self.before = Some((self.sketch.clone(), at));
        if erases && self.pen != Pen::Start {
            // the rubber takes a flag that it is put on, whatever pen it belongs to
            if let Some(p) = self.start_near(at, CELL) {
                self.take_away(p);
            }
        }
        match self.pen {
            Pen::Brush => self.stroke(at, at),
            Pen::Line => {}
            Pen::Fill => {
                if let Some(i) = self.sketch.cell(&self.grid, at) {
                    let paint = self.paints();
                    self.sketch.fill(&self.grid, &self.images, i, paint);
                }
                self.release(at);
            }
            Pen::Start if erases => {
                if let Some(p) = self.start_near(at, NEAR) {
                    self.take_away(p);
                }
            }
            Pen::Start => {
                self.grasp(at);
                self.put_starts(at);
            }
        }
    }

    fn stroke(&mut self, from: Place, to: Place) {
        let (radius, paint) = (self.radius(), self.paints());
        self.sketch.stroke(&self.grid, &self.images, from, to, radius, paint);
    }

    pub fn is_down(&self) -> bool {
        self.before.is_some()
    }

    /// While the pen is down.
    pub fn go_on(&mut self, at: Place) {
        let Some((old, from)) = &self.before else { return };
        if *from == at {
            return;
        }
        let from = *from;
        match self.pen {
            Pen::Brush => {
                self.stroke(from, at);
                if let Some(b) = &mut self.before {
                    b.1 = at;
                }
            }
            Pen::Line => {
                self.sketch = old.clone();
                self.stroke(from, at);
            }
            Pen::Start if !self.erases => self.put_starts(at),
            _ => {}
        }
    }

    /// The pen goes up. Whether anything is different now.
    pub fn release(&mut self, at: Place) -> bool {
        let Some((old, from)) = self.before.take() else { return false };
        match self.pen {
            Pen::Line => {
                self.sketch = old.clone();
                self.stroke(from, at);
            }
            Pen::Start if !self.erases => {
                self.put_starts(at);
                // (whoever only touches a flag has chosen it: the next place is for the same player)
                if old != self.sketch {
                    self.turn();
                }
            }
            _ => {}
        }
        self.held.clear();
        self.last = Some(at);
        self.erases = false;
        let changed = old != self.sketch;
        if changed {
            self.keep(old);
        }
        changed
    }

    /// Straight from where the last stroke ended.
    pub fn line(&mut self, at: Place) -> bool {
        if matches!(self.pen, Pen::Fill | Pen::Start) {
            return false;
        }
        let old = self.sketch.clone();
        self.stroke(self.last.unwrap_or(at), at);
        self.last = Some(at);
        let changed = old != self.sketch;
        if changed {
            self.keep(old);
        }
        changed
    }

    /// The pen takes the flag it was put on, or else that of the player whose turn it is. What the
    /// sheet is mirrored to comes along: images of a place are places as well.
    fn grasp(&mut self, at: Place) {
        self.grip = (0, 0);
        if let Some(p) = self.flag_at(at) {
            self.player = p;
            if let Some(i) = self.sketch.start(p) {
                let (x, y) = self.sketch.place(&self.grid, i);
                self.grip = (x - at.0, y - at.1);
            }
        }
        self.held = self.in_hand(self.player, at);
    }

    /// Whose places come along with that of a player, each with the number of its image.
    fn in_hand(&self, me: usize, at: Place) -> Vec<(usize, usize)> {
        if let Some(i) = self.sketch.start(me) {
            return self.group(i);
        }
        let Some(i) = self.sketch.cell(&self.grid, at) else { return Vec::new() };
        let without = |p: &usize| *p != me && self.sketch.start(*p).is_none();
        // the next ones after this player, and then those before
        let others = (me..self.players).chain(0..me).filter(without);
        let images = self.images.of(&self.grid, i).into_iter().map(|j| j.1);
        std::iter::once(me).chain(others).zip(images).collect()
    }

    /// Players and their cells if the pen went down here.
    pub fn would_begin(&self, at: Place) -> Vec<(usize, usize)> {
        let Some(i) = self.sketch.cell(&self.grid, at) else { return Vec::new() };
        let images = self.images.of(&self.grid, i);
        let cell = |k: usize| images.iter().find(|j| j.1 == k).map(|j| j.0);
        self.in_hand(self.player, at).into_iter().filter_map(|(p, k)| Some((p, cell(k)?))).collect()
    }

    /// Who begins at a cell or at one of its images, with the number of the image.
    fn group(&self, i: usize) -> Vec<(usize, usize)> {
        let images = self.images.of(&self.grid, i);
        let who = |(j, k): (usize, usize)| self.sketch.starts().find(|s| s.1 == j).map(|s| (s.0, k));
        images.into_iter().filter_map(who).collect()
    }

    fn put_starts(&mut self, at: Place) {
        let at = (at.0 + self.grip.0, at.1 + self.grip.1);
        let Some(i) = self.sketch.cell(&self.grid, at) else { return };
        let images = self.images.of(&self.grid, i);
        for &(p, k) in &self.held {
            // (in the middle of a mirror two places are one: the others stay where they were)
            if let Some(j) = images.iter().find(|j| j.1 == k) {
                self.sketch.set_start(p, Some(j.0));
            }
        }
    }

    /// A player has no place any more, and neither have its images.
    fn take_away(&mut self, player: usize) {
        let Some(i) = self.sketch.start(player) else { return };
        for (p, _) in self.group(i) {
            self.sketch.set_start(p, None);
        }
        if player < self.players {
            self.player = player;
        }
    }

    /// The place of the player whose turn it is, as one step.
    pub fn take_place(&mut self) -> bool {
        let is_there = self.sketch.start(self.player).is_some();
        if is_there {
            self.remember();
            self.take_away(self.player);
        }
        is_there
    }

    /// Whoever has a place already makes room for the first one who has none.
    fn turn(&mut self) {
        if self.sketch.start(self.player).is_some() {
            self.player = (0..self.players).find(|p| self.sketch.start(*p).is_none()).unwrap_or(self.player);
        }
    }

    /// How many of the players have a place on the sheet.
    pub fn placed(&self) -> usize {
        (0..self.players).filter(|p| self.sketch.start(*p).is_some()).count()
    }

    /// How many players there are after one more, or as many more as the sheet is mirrored to.
    pub fn more_players(&self, most: usize) -> usize {
        let parts = self.images.parts().max(1);
        ((self.players / parts + 1) * parts).min(most)
    }

    /// The player whose flag a place is at.
    pub fn flag_at(&self, at: Place) -> Option<usize> {
        self.start_near(at, NEAR).filter(|p| *p < self.players)
    }

    fn start_near(&self, at: Place, reach: i32) -> Option<usize> {
        let near = |i: usize| {
            let (x, y) = self.sketch.place(&self.grid, i);
            (i64::from(x - at.0).pow(2) + i64::from(y - at.1).pow(2)).isqrt()
        };
        self.sketch.starts().map(|(p, i)| (near(i), p)).filter(|d| d.0 < i64::from(reach)).min().map(|d| d.1)
    }

    /// The stroke that is being drawn never happened.
    pub fn cancel(&mut self) -> bool {
        self.held.clear();
        match self.before.take() {
            Some((old, _)) => {
                self.sketch = old;
                true
            }
            None => false,
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn step(&mut self, forward: bool) -> bool {
        self.cancel();
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        let Some(s) = from.pop() else { return false };
        to.push(std::mem::replace(&mut self.sketch, s));
        self.grid = self.sketch.grid(self.game);
        self.turn();
        true
    }

    /// An empty sheet. This can be undone as well.
    pub fn clear(&mut self) {
        self.remember();
        let (w, h) = self.sketch.size();
        let close = self.sketch.close;
        self.sketch = Sketch::new(w, h);
        self.sketch.close = close;
        self.troubles.clear();
    }

    /// Any other change of the sheet as one step.
    pub fn change(&mut self, f: impl FnOnce(&mut Sketch)) {
        self.remember();
        f(&mut self.sketch);
    }

    /// Takes what lies at a place into the hand.
    pub fn pick(&mut self, at: Place) {
        if let Some(p) = self.flag_at(at) {
            (self.pen, self.player) = (Pen::Start, p);
        } else if let Some(i) = self.sketch.cell(&self.grid, at) {
            self.paint = self.sketch.get(i);
            if self.pen == Pen::Start {
                self.pen = Pen::Brush;
            }
        }
    }

    // How it looks

    /// Pixels of the land for each cell at zoom 1.
    pub fn measure(&self) -> Measure {
        Measure { across: 16.0, down: 222.0 / 16.0, lift: 0.0 }
    }

    /// From a place in the picture.
    pub fn at(&self, eye: &Eye, screen: (f32, f32)) -> Place {
        let (x, y) = eye.to_land(screen);
        ((x * 16.0).round() as i32, (y * 16.0).round() as i32)
    }

    pub fn screen(&self, eye: &Eye, i: usize) -> (f32, f32) {
        let (x, y) = self.sketch.place(&self.grid, i);
        eye.to_screen((x as f32 / 16.0, y as f32 / 16.0))
    }

    /// The sheet: colours with a few signs in them, so that nobody depends on colours alone.
    /// `edge`: cells at the edge that are sea in any case.
    pub fn draw(&self, eye: &Eye, edge: i32, out: &mut Vec<Dot>) {
        let z = eye.zoom;
        let half = (8.0 * z + 0.6, 13.875 * z * 0.667 + 0.6);
        let (w, h) = (self.grid.w, self.grid.h);
        let mut signs = Vec::new();
        for i in 0..self.grid.len() {
            let at = self.screen(eye, i);
            if at.0 < -half.0 || at.1 < -half.1 || at.0 > eye.size.0 as f32 + half.0 || at.1 > eye.size.1 as f32 + half.1 {
                continue;
            }
            let paint = self.sketch.get(i);
            let (x, y) = (i as i32 % w, i as i32 / w);
            let mut c = paint.color();
            if x.min(y).min(w - 1 - x).min(h - 1 - y) < edge {
                // whatever is painted here goes under
                let sea = Paint::Water.color();
                c = std::array::from_fn(|k| ((u16::from(c[k]) + 2 * u16::from(sea[k])) / 3) as u8);
            } else if paint == Paint::Chance && (x / 4 + y / 4) % 2 == 0 {
                c = c.map(|v| v - 7);
            }
            out.push(Dot::new(Form::Tile, at, half, [c[0], c[1], c[2], 255]));
            let every = |a: i32, b: i32| x % a == (y / b * (a / 2)) % a && y % b == 0;
            let sign = match paint {
                Paint::Mountain if every(4, 2) => Some((Form::Tip, 0.62, [92, 82, 74, 255])),
                Paint::Snow if every(4, 2) => Some((Form::Tip, 0.62, [150, 165, 185, 255])),
                Paint::Ore if every(4, 2) => Some((Form::Diamond, 0.42, [255, 214, 70, 255])),
                Paint::Forest if every(2, 2) => Some((Form::Tip, 0.5, [24, 66, 30, 255])),
                Paint::Swamp if every(4, 2) => Some((Form::Disc, 0.3, [58, 72, 50, 255])),
                Paint::Desert if every(4, 2) => Some((Form::Disc, 0.2, [180, 142, 62, 255])),
                Paint::Stones if every(2, 1) => Some((Form::Disc, 0.42, [92, 92, 98, 255])),
                Paint::Water if every(8, 4) => Some((Form::Square, 0.0, [130, 180, 226, 255])),
                _ => None,
            };
            if let Some((form, k, c)) = sign {
                let size = if form == Form::Square { (9.0 * z, 1.1 * z) } else { (16.0 * k * z, 16.0 * k * z) };
                signs.push(Dot::new(form, at, size, c));
            }
        }
        out.extend(signs);
    }

    /// Pixels from the middle of the brush to its edge.
    pub fn reach(&self, eye: &Eye) -> f32 {
        self.radius().max(CELL * 5 / 8) as f32 / 16.0 * eye.zoom
    }

    /// Where the pointer paints: the place and its images.
    pub fn images_of(&self, at: Place) -> Vec<usize> {
        let Some(i) = self.sketch.cell(&self.grid, at) else { return Vec::new() };
        self.images.of(&self.grid, i).into_iter().map(|j| j.0).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paper(game: Game) -> Paper {
        Paper::new(&Recipe::new(game, "a"))
    }

    fn at(p: &Paper, x: i32, y: i32) -> Place {
        p.sketch.place(&p.grid, (y * p.grid.w + x) as usize)
    }

    #[test]
    fn strokes_lines_and_steps_back() {
        let mut p = paper(Game::S2);
        let (a, b, c) = (at(&p, 6, 6), at(&p, 20, 6), at(&p, 20, 20));
        p.press(a, false);
        p.go_on(b);
        assert!(p.is_down() && p.release(b) && !p.is_down());
        let one = p.sketch.clone();
        assert!(p.line(c) && one != p.sketch);
        let two = p.sketch.clone();
        assert!(p.step(false) && p.sketch == one && p.step(false) && p.sketch.is_blank() && !p.step(false));
        assert!(p.step(true) && p.step(true) && p.sketch == two && !p.can_redo());
        // a straight line follows the pointer until the pen goes up
        p.pen = Pen::Line;
        p.press(a, true);
        p.go_on(c);
        p.go_on(a);
        assert!(p.cancel() && p.sketch == two);
        p.press(a, true);
        assert!(p.release(b));
        assert_eq!(p.sketch.get((6 * p.grid.w + 12) as usize), Paint::Chance);
    }

    #[test]
    fn mirrored_starts_go_to_the_next_players() {
        let mut r = Recipe::new(Game::S4, "a");
        r.set("symmetry", "half_turn").unwrap();
        let mut p = Paper::new(&r);
        assert_eq!((p.mirror, p.players), ("half_turn", 4));
        p.pen = Pen::Start;
        let here = at(&p, 20, 30);
        p.press(here, false);
        assert!(p.release(here));
        assert_eq!((p.sketch.starts().count(), p.player), (2, 2));
        // the image of a place is a place: both go, and nobody else
        let there = at(&p, 40, 20);
        p.press(there, false);
        assert!(p.release(there));
        assert_eq!((p.placed(), p.player), (4, 2));
        p.press(here, true);
        assert!(p.release(here));
        assert_eq!((p.sketch.start(0), p.sketch.start(1), p.placed(), p.player), (None, None, 2, 0));
        assert!(p.step(false) && p.placed() == 4);
    }

    #[test]
    fn a_flag_is_dragged_and_its_image_with_it() {
        let mut r = Recipe::new(Game::S2, "a");
        r.set("symmetry", "left_right").unwrap();
        r.set("players", 4).unwrap();
        let mut p = Paper::new(&r);
        p.pen = Pen::Start;
        for (x, y) in [(8, 10), (9, 30)] {
            let here = at(&p, x, y);
            p.press(here, false);
            // it stands there at once, not only when the pen goes up
            assert!(p.sketch.starts().any(|s| s.1 == (y * p.grid.w + x) as usize));
            assert!(p.release(here));
        }
        let old = p.sketch.clone();
        // whoever only touches a flag does not move it
        let (from, to) = (at(&p, 9, 10), at(&p, 15, 16));
        p.press(from, false);
        assert!(!p.release(from) && p.sketch == old && p.player == 0);
        p.press(from, false);
        p.go_on(to);
        assert!(p.release(to));
        let cell = |x: i32, y: i32| (y * p.grid.w + x) as usize;
        assert_eq!(p.sketch.start(0), Some(cell(14, 16)));
        let image = p.images.of(&p.grid, cell(14, 16))[1].0;
        assert_eq!((p.sketch.start(1), p.sketch.start(2), p.sketch.start(3)), (Some(image), old.start(2), old.start(3)));
        // with all of them set, a place far from every flag is for the player whose turn it is
        p.player = 2;
        let far = at(&p, 20, 45);
        p.press(far, false);
        assert!(p.cancel() && p.placed() == 4 && p.sketch.start(2) == old.start(2));
        // more players come in pairs here, and the first new one is next
        assert_eq!((p.more_players(64), p.more_players(5)), (6, 5));
        r.set("players", 6).unwrap();
        p.follow(&r);
        assert_eq!((p.players, p.player, p.placed()), (6, 4, 4));
        assert!(!p.take_place(), "that one has none");
        // the rubber takes a flag whatever the pen is, if it is put on it
        p.pen = Pen::Brush;
        let to = at(&p, 14, 16);
        p.press(to, true);
        assert!(p.release(to));
        assert_eq!((p.sketch.start(0), p.sketch.start(1), p.placed()), (None, None, 2));
    }

    #[test]
    fn a_pixel_is_a_place() {
        for game in [Game::S2, Game::S4] {
            let p = paper(game);
            let eye = Eye { middle: (100.0, 120.0), zoom: 1.7, size: (800, 600) };
            for i in [0, 100, p.grid.len() - 1] {
                let place = p.at(&eye, p.screen(&eye, i));
                assert_eq!(p.sketch.cell(&p.grid, place), Some(i));
            }
            assert!(p.mirrors().len() > 2 && !p.mirrors().contains(&"copies"));
        }
    }
}

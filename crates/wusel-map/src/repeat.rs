// SPDX-License-Identifier: GPL-3.0-or-later

//! A map made of several copies of itself, side by side.
//!
//! [`Layout`] says which point of the map every point of the large one is; it
//! needs no document and fits all games. [`document`] repeats a whole map:
//! ground, objects, things, starts, teams.
//!
//! * Settlers I, II and Widelands have maps without an edge: copies fit
//!   together without a seam. The rows of II and Widelands stand upright, so
//!   every other copy can also be a mirror image, and that fits as well.
//!   Copies that nobody could leave on foot get a way to the next ones
//!   ([`isthmus`]).
//! * Maps of III and IV end in the sea on all sides. Where two copies meet,
//!   the rows and columns that are open sea all along are taken away, and if
//!   everybody on the map lives on the same land, land bridges join the
//!   copies ([`seam`]). Their rows are slanted: a mirror image would tear
//!   neighbours apart.

pub mod isthmus;
mod seam;

use crate::doc::{Document, Game, Info, Layer, Mode, Setup, Thing};
use crate::grid::{DIRS, EAST, Grid, Hex, Rows, SOUTH_EAST, SOUTH_WEST, hex};
use crate::names::ObjectKind;
use crate::{Error, Result, light, memory, s2, whole};

/// How often a map is repeated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Repeat {
    pub across: u16,
    pub down: u16,
    /// Every other copy is a mirror image of the one next to it.
    pub mirrored: bool,
}

impl Repeat {
    pub const ONCE: Repeat = Repeat { across: 1, down: 1, mirrored: false };

    pub fn new(across: u16, down: u16) -> Self {
        Repeat { across: across.max(1), down: down.max(1), mirrored: false }
    }

    pub fn copies(&self) -> usize {
        usize::from(self.across) * usize::from(self.down)
    }

    /// Whether the maps of a game can be repeated with mirror images.
    pub fn can_mirror(ground: Game) -> bool {
        matches!(ground, Game::S2 | Game::Widelands)
    }

    /// The smallest repeat with room for so many copies, as square as it
    /// gets on the screen: a map that is `w` wide and `h` high grows in the
    /// direction where it is shorter.
    pub fn for_copies(copies: usize, w: u16, h: u16) -> Self {
        let (mut across, mut down) = (1u16, 1u16);
        while usize::from(across) * usize::from(down) < copies && across < u16::MAX && down < u16::MAX {
            if u32::from(across) * u32::from(w) <= u32::from(down) * u32::from(h) {
                across += 1;
            } else {
                down += 1;
            }
        }
        Repeat::new(across, down)
    }
}

/// Where everything of a map lies on the large one.
#[derive(Debug, Clone)]
pub struct Layout {
    repeat: Repeat,
    old: Grid,
    new: Grid,
    /// Columns and rows that are left out where two copies meet: at the left,
    /// top, right and bottom of the map.
    cut: [i32; 4],
    /// The copy and the column of the map for every new column, in even and in
    /// odd rows.
    columns: [Vec<(u16, u16)>; 2],
    /// The same for the rows.
    rows: Vec<(u16, u16)>,
}

impl Layout {
    /// `cut` only for maps that end.
    pub fn new(ground: Game, w: u16, h: u16, repeat: Repeat, cut: [u16; 4]) -> Result<Layout> {
        let old = Grid::new(ground, w, h);
        let invalid = |t: &str| Err(Error::Invalid(t.into()));
        let mirrored = repeat.mirrored;
        if old.is_empty() || repeat.copies() == 0 {
            return invalid("nothing to repeat");
        }
        if mirrored && old.rows == Rows::Slanted {
            return invalid("the rows of this ground are slanted: a mirror image would tear neighbours apart");
        }
        if old.rows == Rows::Shifted && old.h % 2 != 0 {
            return invalid("the number of rows must be even");
        }
        let cut = if old.wraps { [0; 4] } else { cut.map(i32::from) };
        let side = |old: i32, from: i32, to: i32, n: u16| (i64::from(old - from - to) > 0).then(|| i64::from(old - from - to) * i64::from(n) + i64::from(from + to));
        let sides = side(old.w, cut[0], cut[2], repeat.across).zip(side(old.h, cut[1], cut[3], repeat.down));
        let Some((new_w, new_h)) = sides else { return invalid("nothing is left of the map") };
        // (the number type of all coordinates)
        let (Ok(new_w), Ok(new_h)) = (u16::try_from(new_w), u16::try_from(new_h)) else {
            return Err(Error::Invalid(format!("a map of {new_w}×{new_h} points: more than {} have no number", u16::MAX)));
        };
        let line = |new: u16, old: i32, from: i32, to: i32, n: u16, back: Option<i32>| -> Vec<(u16, u16)> {
            let period = old - from - to;
            let one = |at: i32| {
                let copy = ((at - from).div_euclid(period)).clamp(0, i32::from(n) - 1);
                let at = at - copy * period;
                match back.filter(|_| copy % 2 != 0) {
                    Some(b) => (copy as u16, (b - at).rem_euclid(old) as u16),
                    None => (copy as u16, at as u16),
                }
            };
            (0..i32::from(new)).map(one).collect()
        };
        // odd rows lie half a point to the right, so they are mirrored at
        // another place
        let across = |odd: i32| line(new_w, old.w, cut[0], cut[2], repeat.across, mirrored.then_some(-odd));
        let columns = [across(0), if old.rows == Rows::Shifted { across(1) } else { Vec::new() }];
        let rows = line(new_h, old.h, cut[1], cut[3], repeat.down, mirrored.then_some(0));
        Ok(Layout { repeat, old, new: Grid::new(ground, new_w, new_h), cut, columns, rows })
    }

    pub fn repeat(&self) -> Repeat {
        self.repeat
    }

    pub fn copies(&self) -> usize {
        self.repeat.copies()
    }

    /// The large map.
    pub fn grid(&self) -> &Grid {
        &self.new
    }

    /// Whether every other column or row of copies is mirrored: left and
    /// right, top and bottom.
    pub fn turned(&self, copy: usize) -> (bool, bool) {
        let across = usize::from(self.repeat.across);
        let odd = |n: usize| self.repeat.mirrored && n % 2 != 0;
        (odd(copy % across), odd(copy / across))
    }

    /// The copy a point of the large map belongs to, and its point there.
    pub fn source(&self, j: usize) -> (usize, usize) {
        let w = self.new.w as usize;
        let (down, y) = self.rows[j / w];
        let odd = self.old.rows == Rows::Shifted && y % 2 != 0;
        let (across, x) = self.columns[usize::from(odd)][j % w];
        let copy = usize::from(down) * usize::from(self.repeat.across) + usize::from(across);
        (copy, usize::from(y) * self.old.w as usize + usize::from(x))
    }

    /// The triangle of the map a triangle of the large one is (see
    /// [`Grid::corners`]).
    pub fn source_triangle(&self, j: usize, second: bool) -> (usize, bool) {
        if let Some((j, second)) = self.beside_mirror(j, second) {
            return self.triangle_of(j, second);
        }
        self.triangle_of(j, second)
    }

    /// A triangle that lies across the line of a mirror has no original: on
    /// the map it would join the left side to the right one. It becomes like
    /// the triangle beside it.
    fn beside_mirror(&self, j: usize, second: bool) -> Option<(usize, bool)> {
        let x = j as i32 % self.new.w % self.old.w;
        if !self.repeat.mirrored || x > 0 && x < self.old.w - 1 {
            return None;
        }
        let corners = Grid::corners(self.new.hex(j), second).map(|p| self.new.at(p).unwrap_or(j));
        let of = corners.map(|c| self.source(c).1);
        let (twice, line) = [(0, 1, 2), (0, 2, 1), (1, 2, 0)].into_iter().find(|&(a, b, _)| of[a] == of[b]).map(|(a, _, c)| (corners[a], corners[c]))?;
        let beside = self.new.triangles_around(line);
        let mut both = self.new.triangles_around(twice).into_iter().filter(|t| beside.contains(t)).flatten();
        both.find(|t| *t != (j, second))
    }

    fn triangle_of(&self, j: usize, second: bool) -> (usize, bool) {
        let (copy, i) = self.source(j);
        // the point itself may lie on the line where the next copy begins, but
        // turning goes by the copy the point belongs to
        let step = |dir: usize, second: bool| {
            let p = self.new.hex(j) + DIRS[dir];
            (self.in_copy(copy, p), second)
        };
        match (self.turned(copy), second) {
            ((false, false), _) => (i, second),
            ((true, false), false) => (i, false),
            ((true, false), true) => step(EAST, true),
            ((false, true), false) => step(SOUTH_WEST, true),
            ((true, true), false) => step(SOUTH_EAST, true),
            ((_, true), true) => step(SOUTH_EAST, false),
        }
    }

    /// The point of the map at a place of the large one, seen from a copy on
    /// a map without an edge.
    fn in_copy(&self, copy: usize, p: Hex) -> usize {
        let across = usize::from(self.repeat.across);
        let (left, top) = ((copy % across) as i32 * self.old.w, (copy / across) as i32 * self.old.h);
        let (x, y) = (p.a - ((p.b + 1) >> 1) - left, p.b - top);
        let (mirror_x, mirror_y) = self.turned(copy);
        let x = if mirror_x { -x - (y & 1) } else { x };
        let y = if mirror_y { -y } else { y };
        (y.rem_euclid(self.old.h) * self.old.w + x.rem_euclid(self.old.w)) as usize
    }

    /// Where a point of the map lies in a copy; `None` if it was taken away.
    pub fn target(&self, copy: usize, i: usize) -> Option<usize> {
        let across = usize::from(self.repeat.across);
        let (cx, cy) = ((copy % across) as i32, (copy / across) as i32);
        let (x, y) = (i as i32 % self.old.w, i as i32 / self.old.w);
        let (mirror_x, mirror_y) = self.turned(copy);
        let odd = self.old.rows == Rows::Shifted && y % 2 != 0;
        let x = if mirror_x { (-x - i32::from(odd)).rem_euclid(self.old.w) } else { x };
        let y = if mirror_y { (-y).rem_euclid(self.old.h) } else { y };
        let [l, t, r, b] = self.cut;
        let (x, y) = (x + cx * (self.old.w - l - r), y + cy * (self.old.h - t - b));
        let j = (y * self.new.w + x) as usize;
        (self.source(j) == (copy, i)).then_some(j)
    }

    /// The same for column and row.
    pub fn place(&self, copy: usize, (x, y): (u16, u16)) -> Option<(u16, u16)> {
        Some(self.new.xy(self.target(copy, self.old.index(x, y)?)?))
    }

    /// The columns and rows where a new copy begins.
    pub fn seams(&self) -> (Vec<i32>, Vec<i32>) {
        let [l, t, r, b] = self.cut;
        let all = |n: u16, from: i32, period: i32| (1..i32::from(n)).map(|k| k * period + from).collect();
        (all(self.repeat.across, l, self.old.w - l - r), all(self.repeat.down, t, self.old.h - t - b))
    }

    /// The values of one layer on the large map.
    pub fn points<T: Copy>(&self, values: &[T]) -> Vec<T> {
        let w = self.old.w as usize;
        let mut out = Vec::with_capacity(self.new.len());
        for &(_, y) in &self.rows {
            let odd = self.old.rows == Rows::Shifted && y % 2 != 0;
            let row = &values[usize::from(y) * w..][..w];
            out.extend(self.columns[usize::from(odd)].iter().map(|&(_, x)| row[usize::from(x)]));
        }
        out
    }

    /// The same for what lies on the triangles, first and second.
    pub fn triangles<T: Copy>(&self, first: &[T], second: &[T]) -> [Vec<T>; 2] {
        if !self.repeat.mirrored {
            return [self.points(first), self.points(second)];
        }
        [false, true].map(|s| {
            let of = |j| match self.source_triangle(j, s) {
                (i, false) => first[i],
                (i, true) => second[i],
            };
            (0..self.new.len()).map(of).collect()
        })
    }
}

/// How the copies of a map were joined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joined {
    /// The map has no edge, and nothing had to change.
    Seamless,
    /// Everybody can walk to everybody.
    ByLand,
    /// The sea lies between them, as between the starts of the map.
    BySea,
}

/// The large map, and how it came about.
#[derive(Debug, Clone)]
pub struct Repeated {
    pub doc: Document,
    pub layout: Layout,
    pub joined: Joined,
    /// Players of the first copy, 1 to `players`; the next ones belong to the
    /// second and so on.
    pub players: usize,
}

/// How far a map without an edge is moved before it is mirrored: columns and rows. The lines of
/// the mirror are its first column and its first row, and whoever begins beside one of them has
/// their own image as a neighbour. (0, 0) if all starts are far enough away already.
pub fn away_from_mirrors((w, h): (u16, u16), starts: impl Iterator<Item = (u16, u16)>, repeat: Repeat) -> (u16, u16) {
    /// Half of what lies between two that begin far enough from each other.
    const FAR: u32 = 24;
    let (columns, rows): (Vec<u16>, Vec<u16>) = starts.unzip();
    let best = |side: u16, step: usize, at: &[u16], copies: u16| {
        if !repeat.mirrored || copies < 2 || side == 0 {
            return 0;
        }
        let near = |by: u16| {
            let to_line = |a: &u16| (u32::from(*a) + u32::from(by)) % u32::from(side);
            at.iter().map(to_line).map(|a| a.min(u32::from(side) - a)).min().unwrap_or(FAR)
        };
        // (the first of the best: the same everywhere)
        if near(0) >= FAR { 0 } else { (0..side).step_by(step).rev().max_by_key(|by| near(*by)).unwrap_or(0) }
    };
    // (rows are shifted by turns: only an even number of them fits)
    (best(w, 1, &columns, repeat.across), best(h, 2, &rows, repeat.down))
}

/// Repeats a map with everything on it. Player `n` of copy `c` becomes
/// `c * players + n`, as far as player numbers go: the last copies may stay
/// empty. The script and the goal of the map are left out, they count on its
/// places and players.
pub fn document(doc: &Document, repeat: Repeat) -> Result<Repeated> {
    document_for(doc, repeat, players_of(doc))
}

/// The same for a match where a copy has places for so many players, whatever
/// the map says itself.
pub fn document_for(doc: &Document, repeat: Repeat, players: usize) -> Result<Repeated> {
    let players = players.max(1);
    let starts = doc.info.players.iter().filter_map(|p| p.start);
    let by = if doc.grid().wraps { away_from_mirrors((doc.w, doc.h), starts, repeat) } else { (0, 0) };
    let moved = (by != (0, 0)).then(|| whole::shift(doc, hex(i32::from(by.0) + i32::from(by.1 / 2), i32::from(by.1))));
    let doc = moved.as_ref().unwrap_or(doc);
    let dug = if doc.ground() == Game::S2 { isthmus::of_document(doc, repeat)? } else { None };
    let is_dug = dug.is_some();
    let doc = dug.as_ref().unwrap_or(doc);
    let ends = doc.ground().has_rings();
    let shore = ends.then(|| seam::Shore::of(doc));
    let cut = shore.as_ref().map_or([0; 4], |s| s.cut);
    let layout = Layout::new(doc.ground(), doc.w, doc.h, repeat, cut)?;
    memory::check(doc.ground(), layout.new.len() as u64, 0)?;
    let mut out = Document::blank(doc.ground(), doc.landscape(), layout.new.w as u16, layout.new.h as u16);
    out.terrains = doc.terrains.clone();
    out.names = doc.names.clone();
    out.unknown = Vec::new();
    lay(doc, &layout, players, &mut out);
    put(doc, &layout, players, &mut out);
    out.info = info(&doc.info, &layout, players, doc.ground().first_team());
    out.original.version = doc.original.version;
    out.original.parts = doc.original.parts.iter().filter(|p| p.data.is_none()).cloned().collect();
    let joined = match &shore {
        None if is_dug => Joined::ByLand,
        None => Joined::Seamless,
        Some(s) => {
            s.join(doc, &layout, &mut out)?;
            if s.by_land { Joined::ByLand } else { Joined::BySea }
        }
    };
    if repeat.mirrored {
        // light falls from one side, and houses stand on one side of their
        // flag
        light_again(&mut out);
    }
    Ok(Repeated { doc: out, layout, joined, players })
}

/// How many players one copy has: also those that only own something.
fn players_of(doc: &Document) -> usize {
    let last = doc.info.players.iter().rposition(|p| p.start.is_some()).map_or(0, |n| n + 1);
    last.max(doc.info.players.len()).max(1)
}

/// The number of a player (from 1) in a copy, 0 for nobody; `None` if there
/// is no number left.
fn owner_in(owner: u16, copy: usize, players: usize) -> Option<u16> {
    match usize::from(owner) {
        0 => Some(0),
        // (nobody of the map, but somebody of the next copy)
        n if n > players => None,
        _ if (copy + 1) * players > crate::doc::MAX_PLAYERS => None,
        n => Some((copy * players + n) as u16),
    }
}

/// The three most frequent trees of the map.
fn trees(doc: &Document) -> Vec<String> {
    let kinds = crate::tidy::object_kinds(doc);
    let mut count = vec![0usize; kinds.len()];
    for &o in doc.layer(Layer::Object) {
        count[usize::from(o)] += 1;
    }
    let mut all: Vec<usize> = (1..kinds.len()).filter(|&n| kinds[n] == ObjectKind::Tree && count[n] > 0).collect();
    all.sort_unstable_by_key(|&n| (std::cmp::Reverse(count[n]), n));
    all.into_iter().take(3).map(|n| doc.names.get(n as u16).to_owned()).collect()
}

/// All layers but those that are worked out from the others.
fn lay(doc: &Document, layout: &Layout, players: usize, out: &mut Document) {
    for l in Layer::ALL {
        let values = doc.layer(l);
        let ground2 = l == Layer::Ground2 && doc.ground().has_triangles();
        if values.is_empty() && !ground2 {
            continue;
        }
        match l {
            Layer::Ground if doc.ground().has_triangles() => {
                let [first, second] = layout.triangles(&doc.full_layer(Layer::Ground), &doc.full_layer(Layer::Ground2));
                out.set_layer(Layer::Ground, first);
                out.set_layer(Layer::Ground2, second);
            }
            Layer::Ground2 if doc.ground().has_triangles() => {
                if doc.layer(Layer::Ground).is_empty() {
                    let [first, second] = layout.triangles(&doc.full_layer(Layer::Ground), &doc.full_layer(Layer::Ground2));
                    out.set_layer(Layer::Ground, first);
                    out.set_layer(Layer::Ground2, second);
                }
            }
            Layer::Owner => {
                let owner = |j: usize| {
                    let (copy, i) = layout.source(j);
                    owner_in(values[i], copy, players).unwrap_or(0)
                };
                let all = (0..layout.new.len()).map(owner).collect();
                out.set_layer(l, all);
            }
            // counted when the map is written
            Layer::Area => {}
            _ => out.set_layer(l, layout.points(values)),
        }
    }
}

fn put(doc: &Document, layout: &Layout, players: usize, out: &mut Document) {
    out.things.reserve(doc.things.len() * layout.copies());
    for copy in 0..layout.copies() {
        for t in &doc.things {
            let owner = owner_in(t.owner.into(), copy, players).and_then(|o| u8::try_from(o).ok());
            if let (Some((x, y)), Some(owner)) = (layout.place(copy, (t.x, t.y)), owner) {
                out.things.push(Thing { x, y, owner, ..t.clone() });
            }
        }
    }
}

/// Players, teams and places of all copies.
fn info(old: &Info, layout: &Layout, players: usize, first_team: u8) -> Info {
    let copies = layout.copies();
    let mut out = Info {
        title: title(&old.title, layout.repeat),
        author: old.author.clone(),
        mode: if old.mode == Mode::Mission { Mode::Conflict } else { old.mode },
        start_goods: old.start_goods,
        flags: old.flags,
        ..Info::default()
    };
    let room = (crate::doc::MAX_PLAYERS / players).min(copies);
    for copy in 0..room {
        for n in 0..players {
            let p = old.players.get(n).cloned().unwrap_or_default();
            let start = p.start.and_then(|s| layout.place(copy, s));
            out.players.push(crate::doc::Player { start, ..p });
        }
    }
    for s in &old.setups {
        // teams of different copies have nothing to do with each other
        let team = |n: usize| s.places.get(n).copied().unwrap_or((n as u8 + first_team, 0));
        let teams = (0..players).map(|n| team(n).0).max().map_or(1, |t| usize::from(t) + 1);
        let place = |copy: usize, n: usize| match team(n) {
            (0, who) if first_team > 0 => (0, who),
            (t, who) => (u8::try_from(copy * teams + usize::from(t)).unwrap_or(u8::MAX), who),
        };
        let places = (0..room).flat_map(|c| (0..players).map(move |n| (c, n))).map(|(c, n)| place(c, n));
        out.setups.push(Setup { name: s.name.clone(), places: places.collect() });
    }
    out
}

/// `Name 2 × 2`.
pub fn title(title: &str, repeat: Repeat) -> String {
    match (title, repeat.copies()) {
        (_, 1) => title.to_owned(),
        ("", _) => format!("{} × {}", repeat.across, repeat.down),
        _ => format!("{title} {} × {}", repeat.across, repeat.down),
    }
}

fn light_again(out: &mut Document) {
    let grid = out.grid();
    if !light::depends_on(out.ground()).is_empty() {
        let all = (0..grid.len()).map(|i| light::value(out, &grid, i).unwrap_or(0)).collect();
        out.set_layer(Layer::Light, all);
    }
    if out.ground() == Game::S2 {
        let sites: Vec<u16> = {
            let rules = s2::Rules::new(out, &grid);
            let site = |i: usize| match (out.get(Layer::Site, i), rules.site(i)) {
                (old, new) if old & 7 == new => old,
                (_, new) => new,
            };
            (0..grid.len()).map(site).collect()
        };
        out.set_layer(Layer::Site, sites);
    }
}

#[cfg(test)]
mod tests;

// SPDX-License-Identifier: GPL-3.0-or-later

//! The last hand laid on a painted page: walls, reliefs and other pieces are
//! put where the page has left a mark for them, small plates are cut out of
//! the stone, and the carriers walk.
//!
//! A page says where something is with a picture whose name begins with `v:`
//! ([`mark`]); by itself that picture is nothing. What is around it decides
//! how it looks: the frame of the button it stands in is a mark, too.

use crate::sheet::{Folk, Spot, Table, file_name, plate_name};
use std::collections::HashMap;
use wusel_ui::{
    draw::{Cmd, Color, List, Pic, State, Tile, WHITE, faded},
    geom::{Rect, Sides},
    node::id,
};

/// Pieces a page can ask for, and how much of their edges is not stretched,
/// in units: left, top, right, bottom. None: all of it is.
const THINGS: [(&str, [f32; 4]); 23] = [
    ("linen", [16.0, 22.0, 16.0, 12.0]),
    ("tuft.0", [0.0; 4]),
    ("tuft.1", [0.0; 4]),
    ("tuft.2", [0.0; 4]),
    ("tuft.3", [0.0; 4]),
    ("board", [34.0, 34.0, 34.0, 34.0]),
    ("back", [22.0, 22.0, 22.0, 22.0]),
    ("frame", [26.0, 26.0, 26.0, 26.0]),
    ("coin", [0.0; 4]),
    ("coin.ring", [0.0; 4]),
    ("cloth", [0.0; 4]),
    ("cloth.wide", [0.0; 4]),
    ("hang", [16.0, 22.0, 16.0, 12.0]),
    ("hang.first", [16.0, 22.0, 16.0, 12.0]),
    ("hang.name", [16.0, 22.0, 16.0, 46.0]),
    ("hang.name.first", [16.0, 22.0, 16.0, 46.0]),
    ("hang.wide", [16.0, 22.0, 16.0, 70.0]),
    ("pole", [0.0, 14.0, 0.0, 4.0]),
    ("rack", [48.0, 46.0, 48.0, 20.0]),
    ("token", [16.0, 14.0, 16.0, 14.0]),
    ("laid", [46.0, 20.0, 46.0, 20.0]),
    ("laurel", [0.0; 4]),
    ("crane", [0.0; 4]),
];

pub const BAYS: [&str; 3] = ["campaigns", "free", "ranked"];
/// Settlers whose heads there are.
pub const HEADS: [&str; 10] = ["roman", "viking", "mayan", "trojan", "roman3", "egyptian", "asian", "amazon", "legion", "smith"];
/// Whoever moves, and in how many pictures.
const WALKERS: [(&str, usize); 3] = [("stone", 8), ("wood", 8), ("smith", 6)];

/// For the test of the tables.
pub const NEEDED: [&str; 29] = [
    "board", "board.hot", "back", "back.hot", "coin", "cloth", "hang", "hang.first", "hang.name", "hang.wide", "pole", "rack", "token", "laid", "laid.hot", "laurel", "gate", "hall", "room",
    "linen", "linen.hot", "hang.name.hot", "hang.wide.hot", "tuft.0", "painted.free", "stone.0", "smith.0", "medal.roman", "crane",
];

#[derive(Clone, Debug)]
enum What {
    Lintel,
    Foot,
    Hall,
    Bay(Spot),
    /// Bare or painted; the second one if somebody is at it.
    Medal(Spot, Spot),
    Thing { cool: Spot, hot: Option<Spot>, kept: Option<Spot>, edge: [f32; 4] },
    /// Some room in which they carry goods from left to right.
    Walk,
    /// Somebody at work: his pictures.
    Work(Vec<Spot>),
    Still(Spot),
}

/// How the frame of a button is meant.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Held {
    at: Rect,
    /// How far its paint is there, 0 to 1.
    hot: f32,
    kept: bool,
}

pub struct Chisel {
    what: HashMap<Pic, What>,
    /// The files and their tiny versions.
    files: HashMap<Pic, Pic>,
    /// Frames of plates and how large their pictures are.
    plates: HashMap<Pic, (f32, f32)>,
    signs: Vec<Pic>,
    frames: [Pic; 4],
    scale: f32,
    room: Option<Spot>,
    hall: Option<Spot>,
    walkers: Vec<Vec<Spot>>,
}

/// The name of such a picture.
pub fn mark(what: &str) -> Pic {
    id(&format!("v:{what}"))
}

/// The names of all of them: the toolkit has to know that they are there.
pub fn marks() -> Vec<String> {
    let mut all: Vec<String> = ["lintel", "foot", "hall", "walk", "work", "chief", "back", "flag"].map(|n| format!("v:{n}")).to_vec();
    all.extend(BAYS.map(|n| format!("v:bay.{n}")));
    for n in HEADS {
        all.extend([format!("v:medal.{n}"), format!("v:medal.{n}.lit")]);
    }
    all.extend(THINGS.iter().map(|t| format!("v:{}", t.0)));
    all.extend(["cool", "hot", "kept", "down"].map(|n| format!("stone:{n}")));
    all
}

/// Pictures of moving settlers in a second.
const STEPS: f64 = 9.0;

type Loads = HashMap<Pic, Vec<(Pic, f32)>>;

impl Chisel {
    pub fn new(folk: &Folk, table: &Table) -> Chisel {
        let spot = |name: &str| table.spots.get(name).copied();
        let mut what = HashMap::new();
        for (name, w) in [("lintel", What::Lintel), ("foot", What::Foot), ("hall", What::Hall), ("walk", What::Walk)] {
            what.insert(mark(name), w);
        }
        for n in BAYS {
            what.extend(spot(&format!("painted.{n}")).map(|s| (mark(&format!("bay.{n}")), What::Bay(s))));
        }
        for n in HEADS {
            if let (Some(lit), Some(bare)) = (spot(&format!("medal.{n}")), spot(&format!("medal.{n}.bare"))) {
                what.insert(mark(&format!("medal.{n}")), What::Medal(bare, lit));
                what.insert(mark(&format!("medal.{n}.lit")), What::Medal(lit, lit));
            }
        }
        for (n, edge) in THINGS {
            if let Some(cool) = spot(n) {
                let (hot, kept) = (spot(&format!("{n}.hot")), spot(&format!("{n}.kept")));
                what.insert(mark(n), What::Thing { cool, hot, kept, edge });
            }
        }
        let steps = |name: &str, n: usize| (0..n).filter_map(|i| spot(&format!("{name}.{i}"))).collect::<Vec<_>>();
        let walkers: Vec<_> = WALKERS.iter().map(|(name, n)| steps(name, *n)).filter(|w| !w.is_empty()).collect();
        what.insert(mark("work"), What::Work(steps("smith", 6)));
        for (n, s) in [("chief", spot("chief.0")), ("back", spot("back.0")), ("flag", spot("flag"))] {
            what.extend(s.map(|s| (mark(n), What::Still(s))));
        }
        let mut files = HashMap::new();
        for f in ["things", "crew", "gate", "hall", "painted", "room"] {
            let name = file_name(folk, f);
            files.insert(id(&name), id(&name));
            files.insert(id(&format!("{name}.tiny")), id(&name));
        }
        files.insert(id("stone.medals"), id("stone.medals"));
        let sheet = id(&file_name(folk, "sheet"));
        let plates = table.spots.iter().filter(|s| s.1.file == sheet).map(|(name, s)| (id(&plate_name(name)), (s.at.w, s.at.h))).collect();
        Chisel {
            what,
            files,
            plates,
            signs: crate::sheet::marks().map(|m| id(&format!("mark:{}", m.0))).collect(),
            frames: ["stone:cool", "stone:hot", "stone:kept", "stone:down"].map(id),
            scale: table.scale,
            room: spot("room"),
            hall: spot("hall"),
            walkers: walkers.into_iter().take(2).collect(),
        }
    }

    /// Seconds until the list has to be made again; 0: something moves now.
    pub fn pass(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        // what the files are like now, and how large a unit is
        let mut loads: Loads = HashMap::new();
        let mut unit = None;
        for c in &list.cmds {
            match c {
                Cmd::Picture { pic, tint, .. } => {
                    if let Some(f) = self.files.get(pic) {
                        let l = loads.entry(*f).or_default();
                        if !l.iter().any(|x| x.0 == *pic) {
                            l.push((*pic, tint[3] as f32 / 255.0));
                        }
                    }
                }
                Cmd::Nine { pic, scale, .. } if self.frames.contains(pic) => unit = unit.or(Some(*scale)),
                _ => {}
            }
        }
        let Some(k) = unit else {
            // a page of the usual kind: only its letters
            let cmds = std::mem::take(&mut list.cmds);
            for c in cmds {
                self.plain(list, c);
            }
            return f64::INFINITY;
        };
        let cmds = std::mem::take(&mut list.cmds);
        let mut out = std::mem::take(list);
        let mut held = Held::default();
        let mut next = f64::INFINITY;
        for n in 0..cmds.len() {
            match &cmds[n] {
                Cmd::Nine { pic, at, tint, .. } if self.frames.contains(pic) => {
                    let first = held.at.is_empty() && *pic == self.frames[0];
                    // the paint lies over what was there before
                    let painted = [self.frames[1], self.frames[3]].contains(pic);
                    held = match painted {
                        true => Held { at: *at, hot: tint[3] as f32 / 255.0, kept: held.at == *at && held.kept },
                        false => Held { at: *at, hot: 0.0, kept: *pic == self.frames[2] },
                    };
                    if first {
                        self.wall(&mut out, &cmds[n..], *at, k, &loads);
                    }
                }
                Cmd::Picture { pic, at, tint, .. } if self.what.contains_key(pic) => {
                    let here = if inside(held.at, *at) { held } else { Held::default() };
                    self.piece(&mut out, &self.what[pic], *at, *tint, here, k, &loads, if calm { None } else { Some(now) }, &mut next);
                }
                // it is only there so that it is read
                Cmd::Picture { pic, at, .. } if self.files.contains_key(pic) && at.w <= 4.0 * k => {}
                c => self.plain(&mut out, c.clone()),
            }
        }
        *list = out;
        next
    }

    fn plain(&self, out: &mut List, c: Cmd) {
        match c {
            Cmd::Text { glyphs, color, outline } if outline == 0.0 => letters(out, glyphs, color),
            Cmd::Picture { pic, at, tint, .. } if self.signs.contains(&pic) => {
                let (c, by) = lip(tint, at.h * 0.8);
                out.picture(pic, at.shift(0.0, by), 0.0, c);
                out.cmds.push(Cmd::Picture { pic, at, part: Rect::new(0.0, 0.0, 1.0, 1.0), radius: 0.0, tint });
            }
            // a small one is cut out of the stone, not pressed together
            Cmd::Nine { pic, at, edge, scale, tint, tile } if self.plates.contains_key(&pic) => {
                let (w, h) = self.plates[&pic];
                let tile = Tile { x: at.w < 0.8 * w * scale, y: at.h < 0.8 * h * scale, from: (0.0, 0.0), ..tile };
                out.cmds.push(Cmd::Nine { pic, at, edge, scale, tint, tile });
            }
            c => out.cmds.push(c),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn piece(&self, out: &mut List, what: &What, at: Rect, tint: Color, held: Held, k: f32, loads: &Loads, now: Option<f64>, next: &mut f64) {
        let px = k / self.scale;
        match what {
            What::Lintel | What::Foot => {}
            What::Hall => {
                let Some(s) = self.hall else { return };
                // as wide as its place, and what is below that is left out
                let h = (at.h * s.at.w / at.w / s.at.h).min(1.0);
                show(out, loads, &s, at, s.part((0.0, 1.0), (0.0, h)), tint);
            }
            What::Bay(s) => {
                if held.hot > 0.0 {
                    show(out, loads, s, at, s.part((0.0, 1.0), (0.0, 1.0)), faded(tint, held.hot));
                }
            }
            What::Medal(bare, lit) => {
                let t = if held.kept { 1.0 } else { held.hot };
                let grown = |s: &Spot| at.grow(s.out * at.w / (s.at.w - 2.0 * s.out).max(1.0));
                let whole = |s: &Spot| s.part((0.0, 1.0), (0.0, 1.0));
                if t < 1.0 {
                    show(out, loads, bare, grown(bare), whole(bare), tint);
                }
                if t > 0.0 {
                    show(out, loads, lit, grown(lit), whole(lit), faded(tint, t));
                }
            }
            What::Thing { cool, hot, kept, edge } => {
                let base = kept.as_ref().filter(|_| held.kept).unwrap_or(cool);
                let t = if hot.is_some() { held.hot } else { 0.0 };
                if t < 1.0 {
                    nine(out, loads, base, at, edge.map(|e| e * self.scale), px, tint);
                }
                if let Some(h) = hot.as_ref().filter(|_| t > 0.0) {
                    nine(out, loads, h, at, edge.map(|e| e * self.scale), px, faded(tint, t));
                }
            }
            What::Walk => {
                let count = if at.w > 900.0 * k { 2 } else { 1 };
                for (n, w) in self.walkers.iter().take(count).enumerate() {
                    let Some(first) = w.first() else { continue };
                    let h = at.h;
                    let wide = h * first.at.w / first.at.h;
                    // one step of eight pictures is a little more than half as far as they are high
                    let speed = h as f64 * 0.62 * STEPS / 8.0;
                    let way = (at.w - wide) as f64;
                    let (x, i) = match now {
                        Some(t) => {
                            let t = t + n as f64 * way * 0.62 / speed + 3.0;
                            *next = next.min(1.0 / STEPS);
                            // a pause before they come again
                            ((t * speed) % (way + speed * 4.0), (t * STEPS) as usize % w.len())
                        }
                        None => (way * (0.16 + 0.6 * n as f64), 1),
                    };
                    if x <= way {
                        let rim = (x.min(way - x) as f32 / (30.0 * k)).clamp(0.0, 1.0);
                        show(out, loads, &w[i], Rect::new(at.x + x as f32, at.y, wide, h), w[i].part((0.0, 1.0), (0.0, 1.0)), faded(tint, rim));
                    }
                }
            }
            What::Work(all) => {
                let i = now.map_or(0, |t| {
                    *next = next.min(1.0 / STEPS);
                    (t * STEPS * 0.8) as usize % all.len().max(1)
                });
                if let Some(s) = all.get(i) {
                    show(out, loads, s, at, s.part((0.0, 1.0), (0.0, 1.0)), tint);
                }
            }
            What::Still(s) => show(out, loads, s, at, s.part((0.0, 1.0), (0.0, 1.0)), tint),
        }
    }

    /// The wall behind a page: columns at its sides, the lintel with the name
    /// above, the plinth below. As high as the page says, from one picture.
    fn wall(&self, out: &mut List, rest: &[Cmd], all: Rect, k: f32, loads: &Loads) {
        let find = |what: &str| rest.iter().find_map(|c| if let Cmd::Picture { pic, at, .. } = c && *pic == mark(what) { Some(*at) } else { None });
        let Some(s) = self.room else { return };
        let (lintel, foot) = (find("lintel"), find("foot"));
        // to the lower edge of the screen, over its safe area
        let foot = foot.map(|f| if all.bottom() - f.bottom() < 60.0 * k { Rect { h: all.bottom() - f.y, ..f } } else { f });
        // a very wide window: the building in its middle, the foundation goes on
        let wide = (WALL_WIDE * k).min(all.w);
        let left = (all.x + (all.w - wide) / 2.0).round();
        let right = left + wide;
        // the picture is 1920 x 1080 units
        let of = |x: (f32, f32), y: (f32, f32)| s.part((x.0 / 1920.0, x.1 / 1920.0), (y.0 / 1080.0, y.1 / 1080.0));
        let mut put = |x: (f32, f32), y: (f32, f32), from_x: (f32, f32), from_y: (f32, f32)| {
            if x.1 - x.0 > 0.5 && y.1 - y.0 > 0.5 {
                let (x0, x1, y0, y1) = (x.0.round(), x.1.round(), y.0.round(), y.1.round());
                show(out, loads, &s, Rect::new(x0, y0, x1 - x0, y1 - y0), of(from_x, from_y), WHITE);
            }
        };
        // two halves that meet in the middle, so that both ends are ends
        let half = (wide / 2.0 / k).min(960.0);
        let halves = [((left, left + wide / 2.0), (0.0, half)), ((left + wide / 2.0, right), (1920.0 - half, 1920.0))];
        if let Some(lintel) = lintel {
            let column = column_of(all.w / k);
            let base = foot.map_or(all.bottom() + 40.0 * k, |f| f.y + 14.0 * k);
            // plaster, with the shadow of the lintel on it
            let edge = lintel.bottom();
            for (x, from) in halves {
                put(x, (edge - 20.0 * k, edge + 40.0 * k), from, (204.0, 264.0));
                put(x, (edge + 40.0 * k, base), from, (264.0, 950.0));
            }
            let c = 84.0 * k * column;
            let (cap, foot_h) = (76.0 * k * column, 56.0 * k * column);
            for (x, from) in [((left, left + c), (0.0, 84.0)), ((right - c, right), (1836.0, 1920.0))] {
                put(x, (edge - 10.0 * k * column, edge + cap), from, (212.0, 298.0));
                put(x, (edge + cap, base - foot_h), from, (298.0, 908.0));
                put(x, (base - foot_h, base), from, (908.0, 964.0));
            }
            // rather without its upper edge than pressed
            let above = ((lintel.y - all.y) / k).min(62.0);
            for (x, from) in halves {
                put(x, (lintel.y, lintel.bottom()), from, (98.0, 224.0));
                if above > 4.0 {
                    put(x, (lintel.y - above * k, lintel.y), from, (98.0 - above, 98.0));
                }
            }
        }
        if let Some(f) = foot {
            for (x, from) in halves {
                put(x, (f.y, f.bottom()), from, (956.0, 1080.0));
            }
            if left > all.x + 1.0 {
                let more = ((left - all.x) / k).min(1900.0);
                put((all.x, left), (f.y, f.bottom()), (1920.0 - more, 1920.0), (956.0, 1080.0));
                put((right, all.right()), (f.y, f.bottom()), (0.0, more), (956.0, 1080.0));
            }
        }
    }
}

/// The widest a building gets, in units.
pub const WALL_WIDE: f32 = 2000.0;
/// How thick columns are in a window of this many units.
pub fn column_of(w: f32) -> f32 {
    if w >= 1500.0 {
        1.0
    } else if w >= 1250.0 {
        0.62
    } else {
        0.42
    }
}

fn inside(r: Rect, x: Rect) -> bool {
    let (cx, cy) = x.center();
    cx >= r.x && cx <= r.right() && cy >= r.y && cy <= r.bottom()
}

/// A part of a file, as far as it is there.
fn show(out: &mut List, loads: &Loads, s: &Spot, at: Rect, part: Rect, tint: Color) {
    for (pic, t) in loads.get(&s.file).into_iter().flatten() {
        out.cmds.push(Cmd::Picture { pic: *pic, at, part, radius: 0.0, tint: faded(tint, *t) });
    }
}

/// A piece whose edges keep their size. `at`: without its shadow; `edge` in
/// pixels of the file, `px`: how large one of them is drawn.
fn nine(out: &mut List, loads: &Loads, s: &Spot, at: Rect, edge: [f32; 4], px: f32, tint: Color) {
    let (w, h) = (s.at.w, s.at.h);
    let whole = edge == [0.0; 4];
    let grown = if whole { Rect::new(at.x - s.out * at.w / (w - 2.0 * s.out), at.y - s.out * at.h / (h - 2.0 * s.out), at.w * w / (w - 2.0 * s.out), at.h * h / (h - 2.0 * s.out)) } else { at.grow(s.out * px) };
    if whole {
        return show(out, loads, s, grown, s.part((0.0, 1.0), (0.0, 1.0)), tint);
    }
    let e = Sides { left: edge[0] + s.out, top: edge[1] + s.out, right: edge[2] + s.out, bottom: edge[3] + s.out };
    // never wider than what it frames
    let k = px.min(grown.w / (e.left + e.right)).min(grown.h / (e.top + e.bottom));
    let xs = [grown.x, (grown.x + e.left * k).round(), (grown.right() - e.right * k).round(), grown.right()];
    let ys = [grown.y, (grown.y + e.top * k).round(), (grown.bottom() - e.bottom * k).round(), grown.bottom()];
    // a small plate is cut out of the stone, not pressed together
    let middle = |from: f32, to: f32, room: f32, size: f32| (from / size, to.min(from + room / k.max(0.01)) / size);
    let us = [(0.0, e.left / w), middle(e.left, w - e.right, xs[2] - xs[1], w), (1.0 - e.right / w, 1.0)];
    let vs = [(0.0, e.top / h), middle(e.top, h - e.bottom, ys[2] - ys[1], h), (1.0 - e.bottom / h, 1.0)];
    for j in 0..3 {
        for i in 0..3 {
            let r = Rect::new(xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
            if !r.is_empty() {
                show(out, loads, s, r, s.part(us[i], vs[j]), tint);
            }
        }
    }
}

fn light(c: Color) -> f32 {
    0.2126 * (c[0] as f32 / 255.0).powi(2) + 0.7152 * (c[1] as f32 / 255.0).powi(2) + 0.0722 * (c[2] as f32 / 255.0).powi(2)
}

/// The colour of the edge below a letter of this colour and size, and how far
/// down: light where it is cut into something, a shadow where it stands out.
fn lip(c: Color, size: f32) -> (Color, f32) {
    let a = c[3] as f32 / 255.0;
    let by = (size * 0.035).round().max(1.0);
    match light(c) {
        l if l < 0.2 => (faded([255, 250, 232, 255], 0.5 * a), by),
        l if l > 0.42 => (faded([24, 6, 4, 255], 0.72 * a), (size * 0.05).round().max(1.0)),
        _ => (faded(c, 0.0), 0.0),
    }
}

/// Small letters get their edge, too; the toolkit makes the large ones.
fn letters(out: &mut List, glyphs: std::ops::Range<u32>, color: Color) {
    let Some(size) = out.glyphs.get(glyphs.start as usize..glyphs.end as usize).and_then(|g| g.iter().map(|g| g.size).max()) else { return };
    let (under, by) = lip(color, size as f32);
    if under[3] > 0 {
        out.push(State { dy: by, ..State::default() });
        out.cmds.push(Cmd::Text { glyphs: glyphs.clone(), color: under, outline: 0.0 });
        out.pop();
    }
    out.cmds.push(Cmd::Text { glyphs, color, outline: 0.0 });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::FOLKS;

    fn plate(name: &str, at: Rect) -> Cmd {
        Cmd::Nine { pic: id(name), at, edge: Sides::default(), scale: 0.75, tint: WHITE, tile: Tile::default() }
    }

    #[test]
    fn small_plates_are_cut_and_large_ones_are_stretched() {
        for f in &FOLKS {
            let c = Chisel::new(f, &Table::read(f));
            for name in ["stone:stone.1", "stone:stone.2", "stone:stone.3", "stone:main", "stone:row.hot"] {
                let mut l = List::default();
                l.cmds = vec![plate(name, Rect::new(0.0, 0.0, 120.0, 90.0)), plate(name, Rect::new(0.0, 0.0, 900.0, 300.0))];
                c.pass(&mut l, 0.0, false);
                let cut: Vec<bool> = l.cmds.iter().map(|c| matches!(c, Cmd::Nine { tile, .. } if tile.x)).collect();
                assert_eq!(cut, [true, false], "{} {name}", f.name);
            }
        }
    }

    /// Each mark on a page becomes a piece of its file as soon as that is read.
    #[test]
    fn marks_become_pieces() {
        for f in &FOLKS {
            let c = Chisel::new(f, &Table::read(f));
            let at = Rect::new(100.0, 100.0, 300.0, 200.0);
            let picture = |name: String, at: Rect| Cmd::Picture { pic: id(&name), at, part: Rect::new(0.0, 0.0, 1.0, 1.0), radius: 0.0, tint: WHITE };
            let of = |read: bool, what: &str| {
                let mut l = List::default();
                l.cmds.push(plate("stone:cool", Rect::new(0.0, 0.0, 1920.0, 1080.0)));
                if read {
                    let all = ["things", "crew", "gate", "hall", "painted", "room"].map(|n| file_name(f, n)).into_iter().chain(["stone.medals".into()]);
                    l.cmds.extend(all.map(|n| picture(n, Rect::new(0.0, 0.0, 2.0, 2.0))));
                }
                l.cmds.extend([plate("stone:cool", at), plate("stone:hot", at), picture(format!("v:{what}"), at.inset(Sides::all(4.0)))]);
                c.pass(&mut l, 1.0, false);
                l.cmds.len()
            };
            for name in THINGS.iter().map(|t| t.0).filter(|n| NEEDED.contains(n)).chain(["hall", "bay.free", "medal.roman", "work"]) {
                assert_eq!(of(false, name), 0, "{} {name} without its file", f.name);
                assert!(of(true, name) > 0, "{} {name}", f.name);
            }
        }
    }
}

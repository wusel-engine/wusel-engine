// SPDX-License-Identifier: GPL-3.0-or-later

//! The last hand laid on a painted page: walls, reliefs and other pieces are
//! put where the page has left a mark for them, somebody's entry gets its
//! paint, letters are cut or gilded, and the carriers walk.
//!
//! A page says where something is with a picture whose name begins with `v:`
//! ([`mark`]); by itself that picture is nothing. What is around it decides
//! how it looks: the frame of the button it stands in is a mark, too.

use crate::sheet::{Folk, Spot, Table, file_name};
use std::collections::HashMap;
use wusel_ui::{
    draw::{Cmd, Color, List, Pic, State, WHITE, faded, mixed},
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
    /// Frames of plates: their name and whether that is the painted one.
    plates: HashMap<Pic, (Pic, bool)>,
    stones: [Pic; 3],
    signs: Vec<Pic>,
    frames: [Pic; 4],
    scale: f32,
    room: Option<Spot>,
    hall: Option<Spot>,
    walkers: Vec<Vec<Spot>>,
    /// How far the paint of each entry is there, by where it stands.
    paint: HashMap<[i32; 4], f32>,
    old: HashMap<[i32; 4], f32>,
    last: f64,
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

/// Seconds until the paint is on.
const PAINTING: f64 = 0.16;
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
        let mut plates = HashMap::new();
        for name in table.spots.keys() {
            if let Some(base) = name.strip_suffix(".hot") {
                let cool = id(&format!("stone:{}", if base == "stone" { "stone.a" } else { base }));
                plates.insert(id(&format!("stone:{name}")), (cool, true));
                plates.insert(cool, (id(&format!("stone:{name}")), false));
                plates.insert(id(&format!("stone:{base}.kept")), (id(&format!("stone:{name}")), false));
            }
        }
        Chisel {
            what,
            files,
            plates,
            stones: ["stone:stone.a", "stone:stone.b", "stone:stone.c"].map(id),
            signs: crate::sheet::marks().map(|m| id(&format!("mark:{}", m.0))).collect(),
            frames: ["stone:cool", "stone:hot", "stone:kept", "stone:down"].map(id),
            scale: table.scale,
            room: spot("room"),
            hall: spot("hall"),
            walkers: walkers.into_iter().take(2).collect(),
            paint: HashMap::new(),
            old: HashMap::new(),
            last: 0.0,
        }
    }

    /// Seconds until the list has to be made again; 0: something moves now.
    pub fn pass(&mut self, list: &mut List, now: f64, calm: bool) -> f64 {
        let step = if calm { 1.0 } else { (((now - self.last) / PAINTING) as f32).clamp(0.0, 1.0) };
        self.last = now;
        std::mem::swap(&mut self.paint, &mut self.old);
        self.paint.clear();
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
                Cmd::Nine { pic, at, .. } if self.frames.contains(pic) => {
                    let first = held.at.is_empty() && *pic == self.frames[0];
                    held = Held { at: *at, hot: self.fade(*at, *pic == self.frames[1] || *pic == self.frames[3], step, &mut next), kept: *pic == self.frames[2] };
                    if first {
                        self.wall(&mut out, &cmds[n..], *at, k, &loads);
                    }
                }
                Cmd::Nine { pic, at, edge, scale, tint } if self.plates.contains_key(pic) => {
                    let (other, hot) = self.plates[pic];
                    let t = self.fade(*at, hot, step, &mut next);
                    let base = if hot { other } else { *pic };
                    let of = |pic: Pic, t: f32| Cmd::Nine { pic, at: *at, edge: *edge, scale: *scale, tint: faded(*tint, t) };
                    if t < 1.0 {
                        let base = if base == self.stones[0] { self.stones[which(&cmds[n..], &out)] } else { base };
                        out.cmds.push(of(base, 1.0));
                    }
                    if t > 0.0 {
                        out.cmds.push(of(if hot { *pic } else { other }, t));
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
            c => out.cmds.push(c),
        }
    }

    fn fade(&mut self, at: Rect, hot: bool, step: f32, next: &mut f64) -> f32 {
        let key = [at.x, at.y, at.w, at.h].map(|v| (v / 8.0).round() as i32);
        let to = if hot { 1.0 } else { 0.0 };
        let was = self.paint.get(&key).or(self.old.get(&key)).copied().unwrap_or(to);
        let t = if was < to { (was + step).min(to) } else { (was - step).max(to) };
        if t != to {
            *next = 0.0;
        }
        self.paint.insert(key, t);
        t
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

/// One of three stones: always the same for the same word.
fn which(rest: &[Cmd], list: &List) -> usize {
    let word = rest.iter().take(8).find_map(|c| if let Cmd::Text { glyphs, .. } = c { Some(glyphs.clone()) } else { None });
    let word = word.and_then(|w| list.glyphs.get(w.start as usize..w.end as usize));
    word.map_or(0, |w| w.iter().fold(w.len(), |n, g| n.wrapping_mul(31).wrapping_add(g.index as usize)) % 3)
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

/// How large letters have to be, in pixels, to show how they are made.
const LARGE: u16 = 24;

/// Cut letters are darker at their upper edge, gilded ones shine there.
fn letters(out: &mut List, glyphs: std::ops::Range<u32>, color: Color) {
    let range = glyphs.start as usize..glyphs.end as usize;
    let Some(size) = out.glyphs.get(range.clone()).and_then(|g| g.iter().map(|g| g.size).max()) else { return };
    let (under, by) = lip(color, size as f32);
    if under[3] > 0 {
        out.push(State { dy: by, ..State::default() });
        out.cmds.push(Cmd::Text { glyphs: glyphs.clone(), color: under, outline: 0.0 });
        out.pop();
    }
    let gold = light(color) > 0.42 && color[2] as f32 <= color[0] as f32 * 0.8;
    let cut = light(color) < 0.06 && color[0] > color[2].saturating_add(24);
    if size < LARGE || !(gold || cut) {
        return out.cmds.push(Cmd::Text { glyphs, color, outline: 0.0 });
    }
    // line by line: from its upper edge to a little below the ground line
    let mut from = range.start;
    while from < range.end {
        let y = out.glyphs[from].y;
        let to = (from..range.end).find(|n| (out.glyphs[*n].y - y).abs() > 1.0).unwrap_or(range.end);
        let (x0, x1) = (out.glyphs[from].x, out.glyphs[to - 1].x);
        let (size_, a) = (size as f32, color[3]);
        let with = |c: [u8; 3]| [c[0], c[1], c[2], a];
        let (top, foot) = (y - size_ * 0.74, y + size_ * 0.06);
        let bands: [(f32, Color); 6] = if gold {
            let (l, d) = (mixed(color, with([255, 252, 226]), 0.75), mixed(color, with([206, 138, 44]), 0.5));
            [(0.0, l), (0.22, mixed(l, color, 0.5)), (0.42, color), (0.60, mixed(color, d, 0.45)), (0.76, d), (0.90, mixed(color, d, 0.4))]
        } else {
            let (d, l) = (mixed(color, with([8, 2, 2]), 0.45), mixed(color, with([164, 60, 34]), 0.34));
            [(0.0, d), (0.18, mixed(d, color, 0.6)), (0.34, color), (0.55, mixed(color, l, 0.4)), (0.72, mixed(color, l, 0.75)), (0.86, l)]
        };
        for n in 0..bands.len() {
            let a = if n == 0 { top - size_ } else { (top + (foot - top) * bands[n].0).round() };
            let b = if n + 1 == bands.len() { foot + size_ } else { (top + (foot - top) * bands[n + 1].0).round() };
            out.clip(Rect::new(x0 - size_, a, x1 - x0 + 3.0 * size_, b - a));
            out.cmds.push(Cmd::Text { glyphs: from as u32..to as u32, color: bands[n].1, outline: 0.0 });
            out.pop();
        }
        from = to;
    }
}

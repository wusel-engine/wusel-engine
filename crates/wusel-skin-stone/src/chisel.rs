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
    draw::{Cmd, Color, List, Pic, Shape, State, WHITE, faded, mixed},
    geom::{Rect, Sides},
    node::id,
    scene::dusk,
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
pub const NEEDED: [&str; 30] = [
    "board", "board.hot", "back", "back.hot", "coin", "cloth", "hang", "hang.first", "hang.name", "hang.wide", "pole", "rack", "token", "laid", "laid.hot", "laurel", "gate", "hall", "room", "foot",
    "linen", "linen.hot", "hang.name.hot", "hang.wide.hot", "tuft.0", "painted.free", "stone.0", "smith.0", "medal.roman", "crane",
];

#[derive(Clone, Debug)]
enum What {
    Lintel,
    Foot,
    /// The street before the building of the first page.
    Street,
    Hall,
    Bay(Spot),
    /// Bare or painted; the second one if somebody is at it.
    Medal(Spot, Spot),
    /// (`main`: of yellow marble while nobody is at it)
    Thing { cool: Spot, hot: Option<Spot>, kept: Option<Spot>, edge: [f32; 4], main: bool },
    /// Nothing itself: how far the shine around a button reaches.
    Around,
    /// Some room in which they carry goods from left to right.
    Walk,
    /// Somebody at work: his pictures.
    Work(Vec<Spot>),
    Still(Spot),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mood {
    Bare,
    Painted,
    Chosen,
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
    /// Frames of plates, how large their pictures are, and how much of that
    /// is shadow around them.
    plates: HashMap<Pic, ((f32, f32), f32)>,
    /// The full part of a slider, and what a switch gets instead: painted
    /// stone with its edges.
    level: (Pic, (Pic, Sides)),
    signs: Vec<Pic>,
    frames: [Pic; 4],
    /// Frames and plates of what can be pressed: bare, painted or chosen.
    states: HashMap<Pic, Mood>,
    scale: f32,
    /// The wall of a page and the plinth below it, and where they lie on
    /// the drawing, in units.
    room: Option<(Spot, Rect)>,
    foot: Option<(Spot, Rect)>,
    hall: Option<Spot>,
    /// Around a relief that hangs, for a people whose reliefs have no corners.
    rim: Option<Spot>,
    /// The three reliefs with their frames, bare: parts of the hall.
    reliefs: Vec<Spot>,
    /// Plates that take room on a wall, and the one of the help.
    solid: Vec<Pic>,
    /// Painted lines, which have a rim of their own; a sheet over a page.
    lines: [Pic; 2],
    leaf: Pic,
    bubble: Pic,
    walkers: Vec<Vec<Spot>>,
    /// How large the picture of the land is.
    land: (f32, f32),
}

/// The name of such a picture.
pub fn mark(what: &str) -> Pic {
    id(&format!("v:{what}"))
}

/// The names of all of them: the toolkit has to know that they are there.
pub fn marks() -> Vec<String> {
    let mut all: Vec<String> = ["lintel", "foot", "street", "hall", "walk", "work", "chief", "rest", "flag", "around"].map(|n| format!("v:{n}")).to_vec();
    all.extend(BAYS.map(|n| format!("v:bay.{n}")));
    all.extend(BAYS.map(|n| format!("v:hung.{n}")));
    for n in HEADS {
        all.extend([format!("v:medal.{n}"), format!("v:medal.{n}.lit"), format!("v:face.{n}")]);
    }
    all.extend(THINGS.iter().map(|t| format!("v:{}", t.0)));
    all.extend(["v:board.main", "v:told"].map(String::from));
    all.extend(["cool", "hot", "kept", "down"].map(|n| format!("stone:{n}")));
    all
}

/// Pictures of moving settlers in a second.
const STEPS: f64 = 9.0;

type Loads = HashMap<Pic, Vec<(Pic, f32)>>;

impl Chisel {
    pub fn new(folk: &Folk, table: &Table) -> Chisel {
        let spot = |name: &str| table.spots.get(name).copied();
        let placed = |name: &str| Some((spot(name)?, *table.places.get(&format!("{name}.at"))?));
        let mut what = HashMap::new();
        for (name, w) in [("lintel", What::Lintel), ("foot", What::Foot), ("street", What::Street), ("hall", What::Hall), ("walk", What::Walk), ("around", What::Around)] {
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
            if let Some(large) = spot(&format!("face.{n}")) {
                what.insert(mark(&format!("face.{n}")), What::Medal(large, large));
            }
        }
        for (n, edge) in THINGS {
            if let Some(cool) = spot(n) {
                let (hot, kept) = (spot(&format!("{n}.hot")), spot(&format!("{n}.kept")));
                what.insert(mark(n), What::Thing { cool, hot, kept, edge, main: false });
            }
        }
        // the plate of what a page is for, of yellow marble
        if let Some(cool) = spot("board") {
            what.insert(mark("board.main"), What::Thing { cool, hot: spot("board.hot"), kept: None, edge: [34.0; 4], main: true });
        }
        let steps = |name: &str, n: usize| (0..n).filter_map(|i| spot(&format!("{name}.{i}"))).collect::<Vec<_>>();
        let walkers: Vec<_> = WALKERS.iter().map(|(name, n)| steps(name, *n)).filter(|w| !w.is_empty()).collect();
        what.insert(mark("work"), What::Work(steps("smith", 6)));
        for (n, s) in [("chief", spot("chief.0")), ("rest", spot("back.0")), ("flag", spot("flag"))] {
            what.extend(s.map(|s| (mark(n), What::Still(s))));
        }
        let mut files = HashMap::new();
        for f in ["things", "crew", "gate", "hall", "painted", "room", "foot"] {
            let name = file_name(folk, f);
            files.insert(id(&name), id(&name));
            files.insert(id(&format!("{name}.tiny")), id(&name));
        }
        for name in ["stone.medals", "stone.faces", "stone.land", "stone.street"] {
            files.insert(id(name), id(name));
            files.insert(id(&format!("{name}.tiny")), id(name));
        }
        let mut states = HashMap::from([("cool", Mood::Bare), ("hot", Mood::Painted), ("kept", Mood::Chosen), ("down", Mood::Painted)].map(|(n, s)| (id(&format!("stone:{n}")), s)));
        for name in table.spots.keys() {
            if let Some(base) = name.strip_suffix(".hot") {
                states.insert(id(&format!("stone:{base}")), Mood::Bare);
                states.insert(id(&format!("stone:{name}")), Mood::Painted);
                states.insert(id(&format!("stone:{base}.kept")), Mood::Chosen);
            }
        }
        for n in 1..=3 {
            states.insert(id(&format!("stone:stone.{n}")), Mood::Bare);
        }
        // where they lie on the hall is written in units of the start page
        let relief = |n: &&str| {
            let (h, of) = (spot("hall")?, table.places.get("hall.at")?);
            let r = table.places.get(&format!("hall.{n}-relief"))?;
            let t = table.scale;
            Some(Spot { at: Rect::new(h.at.x + (r.x - of.x) * t, h.at.y + (r.y - of.y) * t, r.w * t, r.h * t), out: 0.0, ..h })
        };
        let solid = ["panel", "field"].map(|n| id(&format!("stone:{n}"))).into_iter().chain(states.keys().copied()).collect();
        let sheet = id(&file_name(folk, "sheet"));
        let mut plates: HashMap<_, _> = table.spots.iter().filter(|s| s.1.file == sheet).map(|(name, s)| (id(&plate_name(name)), ((s.at.w, s.at.h), s.out))).collect();
        if let Some(t) = spot("tab.kept") {
            if let Some(s) = plates.get_mut(&id("stone:field")) {
                s.0.1 = crate::sheet::STRIP as f32;
            }
            plates.insert(id("stone:switch"), ((t.at.w.min(crate::sheet::SWITCH as f32), t.at.h), t.out));
        }
        Chisel {
            what,
            files,
            plates,
            level: (id("stone:level"), (id("stone:switch"), Sides::all(18.0 * table.scale + spot("tab.kept").map_or(0.0, |s| s.out)))),
            signs: crate::sheet::marks().map(|m| id(&format!("mark:{}", m.0))).collect(),
            frames: ["stone:cool", "stone:hot", "stone:kept", "stone:down"].map(id),
            states,
            scale: table.scale,
            rim: spot("frame").filter(|_| folk.name == "viking"),
            room: placed("room"),
            foot: placed("foot"),
            hall: spot("hall"),
            reliefs: BAYS.iter().filter_map(relief).collect(),
            solid,
            lines: ["row", "tab"].map(|n| id(&format!("stone:{n}.hot"))),
            leaf: id("stone:leaf"),
            bubble: id("stone:bubble"),
            walkers: walkers.into_iter().take(2).collect(),
            land: wusel_ui::files::size(crate::sheet::LAND).map_or((16.0, 9.0), |(w, h)| (w as f32, h as f32)),
        }
    }

    /// Seconds until the list has to be made again; 0: something moves now.
    /// `empty`: how far nothing is behind the page, so that the land is painted there; `gate`: where
    /// it is seen best, as parts of the window.
    pub fn pass(&self, list: &mut List, now: f64, calm: bool, empty: f32, gate: Option<(f32, f32)>) -> f64 {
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
        if empty > 0.0
            && let Some(all) = cmds.iter().find_map(|c| if let Cmd::Nine { pic, at, .. } = c && self.frames.contains(pic) { Some(*at) } else { None })
        {
            self.view(&mut out, all, empty, gate, &loads);
        }
        let mut held = Held::default();
        let mut next = f64::INFINITY;
        let mut first = true;
        // where somebody is, until all that belongs beside it is drawn
        let mut lit: Vec<(usize, Rect, f32)> = Vec::new();
        let mut deep = 0;
        // the next plate with help is a strip, always as wide
        let mut strip = false;
        // the stones of the first page lie deeper and deeper in the shade of the building
        let shade = shade(&cmds);
        for n in 0..cmds.len() {
            let ends = match &cmds[n] {
                Cmd::Pop => true,
                Cmd::Nine { pic, .. } => *pic == self.leaf,
                _ => false,
            };
            if ends {
                while let Some((_, at, hot)) = lit.pop_if(|l| l.0 >= deep) {
                    halo(&mut out, at, hot, k);
                }
            }
            match &cmds[n] {
                Cmd::Push(_) => deep += 1,
                Cmd::Pop => deep = deep.max(1) - 1,
                _ => {}
            }
            if let Cmd::Nine { pic, at, tint, .. } = &cmds[n]
                && let Some(s) = self.states.get(pic)
            {
                held = match s {
                    // the paint lies over what was there before
                    Mood::Painted => Held { at: *at, hot: tint[3] as f32 / 255.0, kept: held.at == *at && held.kept },
                    s => Held { at: *at, hot: 0.0, kept: *s == Mood::Chosen },
                };
                // (a line of a list has its rim, and others close to it)
                if held.hot > 0.0 && *s == Mood::Painted && !self.lines.contains(pic) {
                    // without the shadow of the plate
                    let less = if let (Some(p), Cmd::Nine { scale, .. }) = (self.plates.get(pic), &cmds[n]) { p.1 * scale } else { 0.0 };
                    lit.push((deep, at.grow(-less), held.hot));
                }
            }
            match &cmds[n] {
                Cmd::Nine { pic, at, .. } if self.frames.contains(pic) => {
                    if std::mem::take(&mut first) && *pic == self.frames[0] {
                        self.wall(&mut out, &cmds[n..], *at, k, &loads);
                    }
                }
                Cmd::Picture { pic, at, tint, .. } if self.what.contains_key(pic) => {
                    if *pic == mark("around")
                        && let Some(l) = lit.last_mut().filter(|l| inside(l.1, *at))
                    {
                        l.1 = *at;
                    }
                    let here = if inside(held.at, *at) { held } else { Held::default() };
                    self.piece(&mut out, &self.what[pic], *at, *tint, here, k, &loads, if calm { None } else { Some(now) }, &mut next);
                }
                Cmd::Picture { pic, .. } if *pic == mark("told") => strip = true,
                c @ Cmd::Nine { pic, .. } if *pic == self.bubble && std::mem::take(&mut strip) => self.plain(&mut out, c.clone()),
                // the help has a plate as wide as what it says, and none if it says nothing
                Cmd::Nine { pic, at, edge, scale, tint, tile } if *pic == self.bubble => {
                    if let Some((from, to)) = written(&cmds[n + 1..], &out, *at) {
                        let (x, right) = ((from - 46.0 * k).max(at.x), (to + 48.0 * k).min(at.right()));
                        self.plain(&mut out, Cmd::Nine { pic: *pic, at: Rect { x, w: right - x, ..*at }, edge: *edge, scale: *scale, tint: *tint, tile: *tile });
                    }
                }
                // it is only there so that it is read
                Cmd::Picture { pic, at, .. } if self.files.contains_key(pic) && at.w <= 4.0 * k => {}
                Cmd::Nine { pic, at, edge, scale, tint, tile } if self.states.get(pic).is_some_and(|s| *s != Mood::Painted) && shade.is_some() => {
                    let tint = shade.map_or(*tint, |s| s.on(*tint, at.center().1));
                    self.plain(&mut out, Cmd::Nine { pic: *pic, at: *at, edge: *edge, scale: *scale, tint, tile: *tile });
                }
                c => self.plain(&mut out, c.clone()),
            }
        }
        while let Some((_, at, hot)) = lit.pop() {
            halo(&mut out, at, hot, k);
        }
        // (the plates have their evening from the theme)
        let dusk = dusk(out.hour);
        if dusk > 0.0 {
            let sun = mixed(WHITE, EVENING, dusk);
            for c in &mut out.cmds {
                if let Cmd::Picture { pic, tint, .. } = c
                    && self.files.contains_key(pic)
                {
                    *tint = std::array::from_fn(|i| (tint[i] as u32 * sun[i] as u32 / 255) as u8);
                }
            }
        }
        *list = out;
        next
    }

    /// The land outside, as large as the window, with its village in the gate.
    fn view(&self, out: &mut List, all: Rect, empty: f32, gate: Option<(f32, f32)>, loads: &Loads) {
        /// Where the village lies on the picture.
        const VILLAGE: (f32, f32) = (0.175, 0.44);
        let k = (all.w / self.land.0).max(all.h / self.land.1);
        let (w, h) = (self.land.0 * k, self.land.1 * k);
        let place = |gate: f32, on: f32, room: f32, size: f32| (gate * room - on * size).clamp(room - size, 0.0);
        let (x, y) = gate.map_or(((all.w - w) / 2.0, 0.0), |g| (place(g.0, VILLAGE.0, all.w, w), place(g.1, VILLAGE.1, all.h, h)));
        let part = Rect::new(-x / w, -y / h, all.w / w, all.h / h);
        for (pic, there) in loads.get(&id("stone.land")).into_iter().flatten() {
            out.cmds.push(Cmd::Picture { pic: *pic, at: all, part, radius: 0.0, tint: faded(WHITE, there * empty) });
        }
    }

    /// The street before the building: `at` begins at the foot of the wall, a little of the picture
    /// stands out above it. Both ends of a narrow window are ends of the street, a wide one sees it again.
    fn street(&self, out: &mut List, at: Rect, k: f32, loads: &Loads) {
        const WIDE: f32 = 1920.0;
        /// Lines of the picture, and those above the foot of the wall.
        const HIGH: (f32, f32) = (220.0, 60.0);
        let k = k.max(at.h / (HIGH.0 - HIGH.1));
        let (top, high) = (at.y - HIGH.1 * k, (HIGH.1 * k + at.h).round());
        let mut put = |x: (f32, f32), from: f32, t: f32| {
            let (a, b) = (x.0.max(at.x).round(), x.1.min(at.right()).round());
            if b > a {
                let part = Rect::new((from + (a - x.0) / k) / WIDE, 0.0, (b - a) / k / WIDE, high / k / HIGH.0);
                for (pic, there) in loads.get(&id("stone.street")).into_iter().flatten() {
                    out.cmds.push(Cmd::Picture { pic: *pic, at: Rect::new(a, top.round(), b - a, high), part, radius: 0.0, tint: faded(WHITE, there * t) });
                }
            }
        };
        let middle = at.x + at.w / 2.0;
        if at.w >= WIDE * k - 1.0 {
            let left = middle - WIDE / 2.0 * k;
            for n in -2..=2 {
                let x = left + n as f32 * WIDE * k;
                put((x, x + WIDE * k), 0.0, 1.0);
            }
            return;
        }
        let half = at.w / 2.0 / k;
        put((at.x, middle), 0.0, 1.0);
        put((middle, at.right()), WIDE - half, 1.0);
        // in the middle one goes over into the other
        let (over, steps) = (60.0f32.min(WIDE / 2.0 - half), 6);
        for n in 0..steps {
            let (a, b) = (over * n as f32 / steps as f32, over * (n + 1) as f32 / steps as f32);
            put((middle + a * k, middle + b * k), half + a, 1.0 - (n + 1) as f32 / (steps + 1) as f32);
        }
    }

    fn plain(&self, out: &mut List, c: Cmd) {
        match c {
            Cmd::Text { glyphs, color, outline } if outline == 0.0 => letters(out, glyphs, color),
            Cmd::Picture { pic, at, tint, .. } if self.signs.contains(&pic) => {
                let (c, by) = lip(tint, at.h * 0.8);
                out.picture(pic, at.shift(0.0, by), 0.0, c);
                out.cmds.push(Cmd::Picture { pic, at, part: Rect::new(0.0, 0.0, 1.0, 1.0), radius: 0.0, tint });
            }
            Cmd::Nine { pic, at, edge, scale, tint, .. } if self.plates.contains_key(&pic) => {
                // a switch that is on is as high as a stone, the bar of a slider is not
                let (pic, edge) = if pic == self.level.0 && at.h > 40.0 * scale { self.level.1 } else { (pic, edge) };
                let (size, shade) = self.plates[&pic];
                each(at, edge, size, scale, shade, |r, part, t| out.cmds.push(Cmd::Picture { pic, at: r, part, radius: 0.0, tint: faded(tint, t) }));
            }
            c => out.cmds.push(c),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn piece(&self, out: &mut List, what: &What, at: Rect, tint: Color, held: Held, k: f32, loads: &Loads, now: Option<f64>, next: &mut f64) {
        let px = k / self.scale;
        match what {
            What::Lintel | What::Foot | What::Around => {}
            What::Street => self.street(out, at, k, loads),
            What::Hall => {
                let Some(s) = self.hall else { return };
                // as wide as its place, and what is below that is left out
                let h = (at.h * s.at.w / at.w / s.at.h).min(1.0);
                show(out, loads, &s, at, s.part((0.0, 1.0), (0.0, h)), tint);
            }
            // its old paint has not all gone, and is fresh where somebody is
            What::Bay(s) => show(out, loads, s, at, s.part((0.0, 1.0), (0.0, 1.0)), faded(tint, WORN + (1.0 - WORN) * held.hot)),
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
            What::Thing { cool, hot, kept, edge, main } => {
                let base = kept.as_ref().filter(|_| held.kept).unwrap_or(cool);
                let t = if hot.is_some() { held.hot } else { 0.0 };
                if t < 1.0 {
                    let tint = if *main { gilded(tint) } else { tint };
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
        let Some(plinth) = self.foot else { return };
        // (a page without a wall reads only the plinth)
        let room = self.room.unwrap_or(plinth);
        let (lintel, foot) = (find("lintel"), find("foot"));
        // to the lower edge of the screen, over its safe area
        let foot = foot.map(|f| if all.bottom() - f.bottom() < 60.0 * k { Rect { h: all.bottom() - f.y, ..f } } else { f });
        // a very wide window: the building in its middle, the foundation goes on
        let wide = (WALL_WIDE * k).min(all.w);
        let left = (all.x + (all.w - wide) / 2.0).round();
        let right = left + wide;
        let put = |out: &mut List, x: (f32, f32), y: (f32, f32), from_x: (f32, f32), from_y: (f32, f32), tint: Color| {
            if x.1 - x.0 > 0.5 && y.1 - y.0 > 0.5 {
                let (x0, x1, y0, y1) = (x.0.round(), x.1.round(), y.0.round(), y.1.round());
                let (s, at) = if from_y.0 >= plinth.1.y { &plinth } else { &room };
                let of = s.part(((from_x.0 - at.x) / at.w, (from_x.1 - at.x) / at.w), ((from_y.0 - at.y) / at.h, (from_y.1 - at.y) / at.h));
                show(out, loads, s, Rect::new(x0, y0, x1 - x0, y1 - y0), of, tint);
            }
        };
        // two halves, so that both ends are ends; in the middle one goes over into the other
        let half = (wide / 2.0 / k).min(960.0);
        let middle = left + wide / 2.0;
        let halves = [((left, middle), (0.0, half)), ((middle, right), (1920.0 - half, 1920.0))];
        let over = if half < 959.0 { 90.0f32.min(960.0 - half) } else { 0.0 };
        let band = |out: &mut List, y: (f32, f32), from_y: (f32, f32), tint: Color| {
            for (x, from) in halves {
                put(out, x, y, from, from_y, tint);
            }
            let steps = if over > 8.0 { 8 } else { 0 };
            for n in 0..steps {
                let (a, b) = (over * n as f32 / steps as f32, over * (n + 1) as f32 / steps as f32);
                put(out, (middle + a * k, middle + b * k), y, (half + a, half + b), from_y, faded(tint, 1.0 - (n + 1) as f32 / (steps + 1) as f32));
            }
        };
        if let Some(lintel) = lintel {
            let column = column_of(all.w / k);
            let base = foot.map_or(all.bottom() + 40.0 * k, |f| f.y + 14.0 * k);
            // plaster, with the shadow of the lintel on it
            let edge = lintel.bottom();
            let c = 84.0 * k * column;
            let (cap, foot_h) = (76.0 * k * column, 64.0 * k * column);
            band(out, (edge - 20.0 * k, edge + 40.0 * k), (204.0, 264.0), PLASTER);
            band(out, (edge + 40.0 * k, base - foot_h), (264.0, 900.0), PLASTER);
            band(out, (base - foot_h, base), (900.0, 964.0), PLASTER);
            for (n, bay) in BAYS.iter().enumerate() {
                if find(&format!("hung.{bay}")).is_some() {
                    let wall = Rect::new(left + c, edge, wide - 2.0 * c, base - 14.0 * k - edge);
                    self.hang(out, covered(rest, &self.solid), wall, n, k, loads);
                }
            }
            for (x, from) in [((left, left + c), (0.0, 84.0)), ((right - c, right), (1836.0, 1920.0))] {
                put(out, x, (edge - 10.0 * k * column, edge + cap), from, (212.0, 298.0), WHITE);
                put(out, x, (edge + cap, base - foot_h), from, (298.0, 900.0), WHITE);
                put(out, x, (base - foot_h, base), from, (900.0, 964.0), WHITE);
            }
            // rather without its upper edge than pressed
            let above = ((lintel.y - all.y) / k).min(62.0);
            band(out, (lintel.y, lintel.bottom()), (98.0, 224.0), WHITE);
            if above > 4.0 {
                band(out, (lintel.y - above * k, lintel.y), (98.0 - above, 98.0), WHITE);
            }
        }
        if let Some(f) = foot {
            // (below a building it is in the shade)
            let tint = if lintel.is_some() { WHITE } else { Shade::DEEP };
            band(out, (f.y, f.bottom()), (956.0, 1080.0), tint);
            if left > all.x + 1.0 {
                let more = ((left - all.x) / k).min(1900.0);
                put(out, (all.x, left), (f.y, f.bottom()), (1920.0 - more, 1920.0), (956.0, 1080.0), tint);
                put(out, (right, all.right()), (f.y, f.bottom()), (0.0, more), (956.0, 1080.0), tint);
            }
        }
    }

    /// A relief on the largest free part of a wall, in the shade of the lintel:
    /// it is no button.
    fn hang(&self, out: &mut List, covered: Vec<Rect>, wall: Rect, which: usize, k: f32, loads: &Loads) {
        let Some(s) = self.reliefs.get(which) else { return };
        let (w, h) = (s.at.w / self.scale * k, s.at.h / self.scale * k);
        let air = 34.0 * k;
        let covered: Vec<Rect> = covered.into_iter().map(|r| r.grow(air)).collect();
        let Some(free) = largest(wall.inset(Sides::all(air)), &covered, (w, h)) else { return };
        let t = (free.w / w).min(free.h / h).min(1.1);
        if t < 0.62 {
            return;
        }
        let (w, h) = ((w * t).round(), (h * t).round());
        let at = Rect::new((free.x + (free.w - w) / 2.0).round(), (free.y + (free.h - h) / 2.0).round(), w, h);
        // (its shadow comes with it: if it is not read yet, there is none)
        for (_, there) in loads.get(&s.file).into_iter().flatten() {
            for (by, dark) in [(22.0, 0.34), (9.0, 0.4)] {
                let color = faded([20, 2, 0, 255], dark * there);
                out.shape(Shape { at: at.shift(by * 0.8 * k, by * k), fill: color, fill2: color, soft: by * 0.7 * k, ..Shape::default() });
            }
        }
        show(out, loads, s, at, s.part((0.0, 1.0), (0.0, 1.0)), HUNG);
        if let Some(rim) = &self.rim {
            nine(out, loads, rim, at.grow(9.0 * k), [26.0 * self.scale; 4], k / self.scale, HUNG);
        }
    }
}

/// Pale marble becomes yellow.
fn gilded(c: Color) -> Color {
    const GOLD: Color = [255, 214, 134, 255];
    std::array::from_fn(|i| (c[i] as u16 * GOLD[i] as u16 / 255) as u8)
}

/// How much is left of the old paint on the reliefs of the first page.
const WORN: f32 = 0.8;
/// What hangs on a wall is in the shade.
const HUNG: Color = [214, 204, 198, 255];

/// The stones below a building get darker from its lower edge to the bottom
/// of the page.
#[derive(Clone, Copy)]
struct Shade {
    from: f32,
    to: f32,
}

impl Shade {
    const DEEP: Color = [204, 192, 180, 255];

    fn on(&self, c: Color, y: f32) -> Color {
        let t = ((y - self.from) / (self.to - self.from).max(1.0)).clamp(0.0, 1.0);
        let by = mixed(WHITE, Self::DEEP, t);
        std::array::from_fn(|i| (c[i] as u32 * by[i] as u32 / 255) as u8)
    }
}

fn shade(page: &[Cmd]) -> Option<Shade> {
    let (hall, foot) = (mark("hall"), mark("street"));
    let find = |what: Pic| page.iter().find_map(|c| if let Cmd::Picture { pic, at, .. } = c { (*pic == what).then_some(*at) } else { None });
    // (its middle course is half as dark)
    find(hall).zip(find(foot)).map(|(h, f)| Shade { from: h.bottom(), to: f.y })
}

/// A rim of gold and its shine around what somebody is on.
fn halo(out: &mut List, at: Rect, hot: f32, k: f32) {
    let ring = |out: &mut List, far: f32, line: f32, c: Color| {
        out.shape(Shape { at: at.grow(far * k), radius: (far + 4.0) * k, line: line * k, line_color: faded(c, hot), ..Shape::default() });
    };
    const STEPS: i32 = 7;
    for n in (1..=STEPS).rev() {
        let t = 1.0 - n as f32 / (STEPS + 1) as f32;
        ring(out, 6.0 + 2.6 * n as f32, 2.8, [255, 196, 74, (190.0 * t * t) as u8]);
    }
    ring(out, 6.0, 7.2, [44, 14, 4, 235]);
    ring(out, 4.6, 4.6, [255, 216, 108, 255]);
}

/// What lies on the wall, without what is only open over it for a while.
fn covered(page: &[Cmd], solid: &[Pic]) -> Vec<Rect> {
    let leaf = id("stone:leaf");
    // (the toolkit and the page both have a ground as large as the window)
    let whole = if let Some(Cmd::Nine { at, .. }) = page.first() { at.w * at.h * 0.8 } else { f32::MAX };
    let mut out = Vec::new();
    // clipped to this, moved by so much
    let mut state = vec![(None::<Rect>, 0.0, 0.0)];
    for c in page.iter().skip(1) {
        let (clip, dx, dy) = state[state.len() - 1];
        match c {
            Cmd::Push(s) => {
                let own = s.clip.map(|r| r.shift(dx, dy));
                let both = match (clip, own) {
                    (Some(a), Some(b)) => Some(a.cut(&b)),
                    (a, b) => a.or(b),
                };
                state.push((both, dx + s.dx, dy + s.dy));
            }
            Cmd::Pop if state.len() > 1 => _ = state.pop(),
            // the end of this page, or something is open
            Cmd::Pop => break,
            Cmd::Nine { pic, .. } if *pic == leaf => break,
            Cmd::Nine { pic, at, .. } if solid.contains(pic) && at.w * at.h < whole => {
                let r = at.shift(dx, dy);
                let r = clip.map_or(r, |c| c.cut(&r));
                if !r.is_empty() {
                    out.push(r);
                }
            }
            _ => {}
        }
    }
    out
}

/// The free part of a wall where a picture of these proportions gets largest.
fn largest(wall: Rect, covered: &[Rect], (w, h): (f32, f32)) -> Option<Rect> {
    let mut best: Option<(f32, f32, Rect)> = None;
    let from = [wall.x].into_iter().chain(covered.iter().map(|r| r.right())).filter(|x| *x >= wall.x);
    for x0 in from {
        let to = [wall.right()].into_iter().chain(covered.iter().map(|r| r.x)).filter(|x| *x <= wall.right() && *x > x0 + w * 0.4);
        for x1 in to {
            let mut there: Vec<(f32, f32)> = covered.iter().filter(|r| r.right() > x0 + 0.5 && r.x < x1 - 0.5).map(|r| (r.y, r.bottom())).collect();
            there.push((wall.bottom(), wall.bottom()));
            there.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut y = wall.y;
            for (top, bottom) in there {
                let r = Rect::new(x0, y, x1 - x0, top.min(wall.bottom()) - y);
                let (t, area) = ((r.w / w).min(r.h / h).min(1.25), r.w * r.h);
                if t > 0.0 && best.is_none_or(|b| (t, area) > (b.0, b.1)) {
                    best = Some((t, area, r));
                }
                y = y.max(bottom);
            }
        }
    }
    best.map(|b| b.2)
}

/// From where to where there is something on this plate.
fn written(rest: &[Cmd], list: &List, at: Rect) -> Option<(f32, f32)> {
    let mut all: Option<(f32, f32)> = None;
    let mut add = |r: Rect| {
        if inside(at, r) && r.w < at.w {
            let (a, b) = all.unwrap_or((f32::MAX, f32::MIN));
            all = Some((a.min(r.x), b.max(r.right())));
        }
    };
    for c in rest {
        match c {
            Cmd::Text { glyphs, .. } | Cmd::Letters { glyphs, .. } => {
                let of = list.glyphs.get(glyphs.start as usize..glyphs.end as usize).unwrap_or_default();
                of.iter().for_each(|g| add(Rect::new(g.x, g.y, g.size as f32 * 0.6, 1.0)));
            }
            Cmd::Nine { at, .. } | Cmd::Picture { at, .. } => add(*at),
            Cmd::Shape(s) => add(s.at),
            _ => {}
        }
    }
    all
}

/// The light of the low sun on all stones.
pub const EVENING: Color = [246, 208, 166, 255];
/// The painted wall is a little darker than the marble in front of it.
const PLASTER: Color = [226, 218, 214, 255];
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
    each(grown, e, (w, h), px, s.out, |r, part, t| show(out, loads, s, r, s.part((part.x, part.right()), (part.y, part.bottom())), faded(tint, t)));
}

/// A piece of a frame in one direction: from where to where on the screen,
/// which part of the picture (0 to 1), and how far it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cut {
    at: (f32, f32),
    of: (f32, f32),
    t: f32,
}

/// Steps in which one piece of stone goes over into the next.
const JOINT: usize = 7;

/// A frame in one direction: its two ends, and between them the middle. A
/// small one is cut out of the stone and not pressed together; so that no
/// joint shows, the last bit before its end goes over into what belongs there.
fn cut((from, to): (f32, f32), (first, last): (f32, f32), size: f32, k: f32) -> Vec<Cut> {
    let (a, b) = ((from + first * k).round(), (to - last * k).round());
    let (u, v) = (first / size, 1.0 - last / size);
    let (room, whole) = (b - a, (size - first - last) * k);
    let cut = room < 0.8 * whole;
    let mut out = vec![Cut { at: (from, a), of: (0.0, u), t: 1.0 }, Cut { at: (b, to), of: (v, 1.0), t: 1.0 }];
    if room < 0.5 {
        return out;
    }
    out.push(Cut { at: (a, b), of: (u, if cut { u + room / k / size } else { v }), t: 1.0 });
    let over = (90.0 * k).min(room * 0.7);
    if cut && over >= JOINT as f32 {
        let x = |n: usize| (b - over + over * n as f32 / JOINT as f32).round();
        let of = |x: f32| v - (b - x) / k / size;
        out.extend((0..JOINT).map(|n| Cut { at: (x(n), x(n + 1)), of: (of(x(n)), of(x(n + 1))), t: (n + 1) as f32 / (JOINT + 1) as f32 }));
    }
    out
}

/// All pieces of a frame, those that go over into others last. `edge` in
/// pixels of the picture, which is so large; `px`: how large one of them is
/// drawn; `shade`: how many of them at each side are only shadow, which is the
/// same all along and would be twice as dark where one piece lies on another.
fn each(at: Rect, edge: Sides, (w, h): (f32, f32), px: f32, shade: f32, mut put: impl FnMut(Rect, Rect, f32)) {
    // never wider than what it frames
    let k = px.min(at.w / (edge.left + edge.right).max(1.0)).min(at.h / (edge.top + edge.bottom).max(1.0));
    let across = cut((at.x, at.right()), (edge.left, edge.right), w, k);
    let down = cut((at.y, at.bottom()), (edge.top, edge.bottom), h, k);
    let shade = (shade * k).ceil();
    let within = |c: &Cut, from: f32, to: f32| {
        let of = |x: f32| c.of.0 + (x - c.at.0) / (c.at.1 - c.at.0).max(0.001) * (c.of.1 - c.of.0);
        let at = (c.at.0.max(from), c.at.1.min(to).max(from));
        Cut { at, of: (of(at.0), of(at.1)), t: c.t }
    };
    for whole in [true, false] {
        for y in &down {
            for x in &across {
                let one = |c: &Cut| c.t >= 1.0;
                if (one(x) && one(y)) != whole || !(one(x) || one(y)) {
                    continue;
                }
                let (x, y) = if whole { (*x, *y) } else { (within(x, at.x + shade, at.right() - shade), within(y, at.y + shade, at.bottom() - shade)) };
                let r = Rect::new(x.at.0, y.at.0, x.at.1 - x.at.0, y.at.1 - y.at.0);
                if r.w > 0.0 && r.h > 0.0 {
                    put(r, Rect::new(x.of.0, y.of.0, x.of.1 - x.of.0, y.of.1 - y.of.0), x.t.min(y.t));
                }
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
        Cmd::Nine { pic: id(name), at, edge: Sides::all(40.0), scale: 0.75, tint: WHITE, tile: Default::default() }
    }

    /// How many pixels of the picture lie on one of the screen, at most.
    fn pressed(c: &Chisel, name: &str, at: Rect) -> (f32, usize) {
        let mut l = List { cmds: vec![plate(name, at)], ..Default::default() };
        c.pass(&mut l, 0.0, false, 0.0, None);
        let w = c.plates[&id(name)].0.0;
        let of = l.cmds.iter().filter_map(|c| if let Cmd::Picture { at, part, .. } = c { Some(part.w * w * 0.75 / at.w) } else { None });
        (of.fold(0.0, f32::max), l.cmds.len())
    }

    #[test]
    fn small_plates_are_cut_and_not_pressed() {
        for f in &FOLKS {
            let c = Chisel::new(f, &Table::read(f));
            for name in ["stone:stone.1", "stone:stone.2", "stone:stone.3", "stone:main", "stone:row.hot"] {
                for w in [90.0, 121.0, 260.0, 555.0, 1500.0] {
                    let (most, pieces) = pressed(&c, name, Rect::new(3.0, 5.0, w, 90.0));
                    assert!(most < 1.3, "{} {name} {w}: {most}", f.name);
                    assert!((9..120).contains(&pieces), "{} {name} {w}: {pieces}", f.name);
                }
            }
        }
    }

    #[test]
    fn a_frame_has_no_gaps() {
        for to in [60.0, 100.0, 333.0, 2000.0] {
            let all = cut((10.0, to), (30.0, 20.0), 640.0, if to < 90.0 { 0.9 } else { 1.0 });
            let mut whole: Vec<_> = all.iter().filter(|c| c.t >= 1.0).map(|c| c.at).collect();
            whole.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert_eq!((whole[0].0, whole[whole.len() - 1].1), (10.0, to));
            assert!(whole.windows(2).all(|w| w[0].1 == w[1].0), "{whole:?}");
            assert!(all.iter().all(|c| c.of.0 >= -0.001 && c.of.1 <= 1.001), "{all:?}");
        }
    }

    #[test]
    fn the_largest_free_part_of_a_wall() {
        let wall = Rect::new(100.0, 200.0, 1700.0, 700.0);
        let of = (340.0, 294.0);
        assert_eq!(largest(wall, &[], of), Some(wall));
        // a list over the left half: the right one stays
        assert_eq!(largest(wall, &[Rect::new(100.0, 200.0, 900.0, 700.0)], of), Some(Rect::new(1000.0, 200.0, 800.0, 700.0)));
        // a card above everything, buttons at the lower right
        let all = [Rect::new(100.0, 200.0, 1700.0, 260.0), Rect::new(1300.0, 700.0, 500.0, 200.0)];
        let free = largest(wall, &all, of).unwrap();
        assert_eq!(free, Rect::new(100.0, 460.0, 1200.0, 440.0));
        assert!(all.iter().all(|r| !r.overlaps(&free, 0.5)));
        // nothing
        assert_eq!(largest(wall, &[wall], of), None);
    }

    /// An open list and what a page has over it do not push the reliefs away, and what has
    /// been scrolled out of its window does not, either.
    #[test]
    fn only_what_stays_covers_the_wall() {
        let r = |x: f32, y: f32| Rect::new(x, y, 100.0, 50.0);
        let window = Rect::new(0.0, 0.0, 400.0, 200.0);
        let page = [
            plate("stone:cool", Rect::new(0.0, 0.0, 900.0, 900.0)),
            plate("stone:panel", r(10.0, 10.0)),
            Cmd::Push(State { clip: Some(window), ..State::default() }),
            Cmd::Push(State { dy: -100.0, ..State::default() }),
            plate("stone:stone.2", r(20.0, 120.0)),
            plate("stone:stone.2", r(20.0, 20.0)),
            plate("stone:stone.2", r(20.0, 275.0)),
            Cmd::Pop,
            Cmd::Pop,
            plate("stone:bubble", r(500.0, 500.0)),
            plate("stone:leaf", r(600.0, 600.0)),
            plate("stone:main", r(610.0, 610.0)),
        ];
        let c = Chisel::new(&FOLKS[0], &Table::read(&FOLKS[0]));
        assert_eq!(covered(&page, &c.solid), [r(10.0, 10.0), r(20.0, 20.0), Rect::new(20.0, 175.0, 100.0, 25.0)]);
    }

    #[test]
    fn reliefs_hang_where_much_of_the_wall_is_free() {
        for f in &FOLKS {
            let c = Chisel::new(f, &Table::read(f));
            assert_eq!(c.reliefs.len(), 3, "{}", f.name);
            let picture = |name: String, at: Rect| Cmd::Picture { pic: id(&name), at, part: Rect::new(0.0, 0.0, 1.0, 1.0), radius: 0.0, tint: WHITE };
            let dot = Rect::new(0.0, 0.0, 2.0, 2.0);
            let hung = |panel: Rect| {
                let mut l = List::default();
                l.cmds.push(Cmd::Nine { pic: id("stone:cool"), at: Rect::new(0.0, 0.0, 1920.0, 1080.0), edge: Sides::all(0.0), scale: 1.0, tint: WHITE, tile: Default::default() });
                l.cmds.extend(["room", "foot", "hall"].map(|n| picture(file_name(f, n), dot)));
                l.cmds.extend([picture("v:hung.ranked".into(), dot), picture("v:lintel".into(), Rect::new(0.0, 88.0, 1920.0, 110.0)), plate("stone:panel", panel)]);
                l.cmds.push(picture("v:foot".into(), Rect::new(0.0, 960.0, 1920.0, 120.0)));
                c.pass(&mut l, 0.0, false, 0.0, None);
                let hall = id(&file_name(f, "hall"));
                l.cmds.iter().filter_map(|c| if let Cmd::Picture { pic, at, .. } = c { (*pic == hall).then_some(*at) } else { None }).collect::<Vec<_>>()
            };
            // a short list above, a narrow place beside a list, no place
            assert_eq!(hung(Rect::new(84.0, 214.0, 1750.0, 380.0)).len(), 1);
            let one = hung(Rect::new(84.0, 214.0, 1140.0, 730.0));
            assert!(one.len() == 1 && one[0].x > 1224.0, "{one:?}");
            assert_eq!(hung(Rect::new(84.0, 214.0, 1750.0, 640.0)), []);
        }
    }

    #[test]
    fn the_help_has_a_plate_as_wide_as_its_words() {
        let c = Chisel::new(&FOLKS[0], &Table::read(&FOLKS[0]));
        let at = Rect::new(400.0, 900.0, 1100.0, 90.0);
        let made = |sign: Option<Rect>| {
            let mut l = List::default();
            l.cmds.extend([plate("stone:cool", Rect::new(0.0, 0.0, 1920.0, 1080.0)), plate("stone:bubble", at)]);
            l.cmds.extend(sign.map(|at| plate("stone:key", at)));
            c.pass(&mut l, 0.0, false, 0.0, None);
            let bubble = id("stone:bubble");
            let all = l.cmds.iter().filter_map(|c| if let Cmd::Picture { pic, at, .. } = c { (*pic == bubble).then_some((at.x, at.right())) } else { None });
            all.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
        };
        assert_eq!(made(None), None);
        let (from, to) = made(Some(Rect::new(1300.0, 920.0, 40.0, 40.0))).unwrap();
        assert!(from > 1200.0 && from < 1290.0 && to > 1350.0 && to < 1400.0, "{from} {to}");
    }

    /// A rim of light around what somebody is on, over everything that is
    /// beside it, but not around a line of a list.
    #[test]
    fn what_somebody_is_on_shines() {
        let c = Chisel::new(&FOLKS[0], &Table::read(&FOLKS[0]));
        let at = Rect::new(100.0, 100.0, 300.0, 200.0);
        let made = |name: &str| {
            let mut l = List::default();
            l.cmds.extend([plate("stone:cool", Rect::new(0.0, 0.0, 1920.0, 1080.0)), plate(name, at), plate("stone:stone.2", at.shift(310.0, 0.0))]);
            c.pass(&mut l, 0.0, false, 0.0, None);
            let rim = l.cmds.iter().position(|c| matches!(c, Cmd::Shape(s) if s.line > 0.0 && s.at.overlaps(&at, 0.5)));
            let last = l.cmds.iter().rposition(|c| matches!(c, Cmd::Picture { .. }));
            rim.map(|r| Some(r) > last)
        };
        assert_eq!(made("stone:stone.hot"), Some(true));
        assert_eq!(made("stone:hot"), Some(true));
        assert_eq!(made("stone:row.hot"), None);
        assert_eq!(made("stone:stone.1"), None);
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
                    let all = ["things", "crew", "gate", "hall", "painted", "room", "foot"].map(|n| file_name(f, n)).into_iter().chain(["stone.medals".into(), "stone.faces".into(), "stone.street".into()]);
                    l.cmds.extend(all.map(|n| picture(n, Rect::new(0.0, 0.0, 2.0, 2.0))));
                }
                l.cmds.extend([plate("stone:cool", at), plate("stone:hot", at), picture(format!("v:{what}"), at.inset(Sides::all(4.0)))]);
                c.pass(&mut l, 1.0, false, 0.0, None);
                // (without the light around what is in focus)
                l.cmds.iter().filter(|c| !matches!(c, Cmd::Shape(_))).count()
            };
            for name in THINGS.iter().map(|t| t.0).filter(|n| NEEDED.contains(n)).chain(["hall", "bay.free", "medal.roman", "face.roman", "work", "street"]) {
                assert_eq!(of(false, name), 0, "{} {name} without its file", f.name);
                assert!(of(true, name) > 0, "{} {name}", f.name);
            }
        }
    }
}

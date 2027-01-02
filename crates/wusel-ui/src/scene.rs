//! A page that is a picture: with places on it for the entries, things that
//! light up, walk and smoke, and the ways the focus takes.
//!
//! A scene is data. It has one or more layouts, each a picture of the same
//! room for another shape of window; the one that shows the most of itself is
//! taken and laid so that it covers the whole window. All numbers are pixels
//! of that layout's picture (`size`), whatever the file or the window has.
//!
//! ```
//! use std::rc::Rc;
//! use wusel_ui::scene::Scene;
//!
//! let harbour = Scene::read("harbour", "
//!     [layout wide]
//!     picture = harbour            # a file of the skin (Skin::files)
//!     evening = harbour-evening    # the same at 21 o'clock; or only a colour and the lamps:
//!     # dusk = 6c70a4              # multiplied when it gets dark
//!     # lamps = harbour-lamps      # their light alone, added; it may be a small file
//!     near = harbour-near          # how near each pixel is: white is nearest
//!     size = 1920 1080
//!     keep = 200 100 1500 900      # x y w h: never cut off
//!     # name = 0 0 500 250         # there the name of the program is painted, with some air around
//!     anchor = 0.5 1               # what may be cut off goes at the top
//!     least = 1200 800             # units of the window this needs
//!     # most = 0 830               # it is only for windows smaller than this (0: any)
//!     # beside = mirrored          # what is right of it in a wider window: itself, turned round
//!     fade = 0.15 0.3              # seconds until a thing is lit, and until it is not
//!
//!     [place play]                 # an entry of the page, by the name of its id
//!     at = 700 400                 # its board, held at `pin`
//!     pin = 0.5 1
//!     line = 500 400 900 400       # it may move along here if a word needs room
//!     area = 520,200 880,200 880,390 520,390    # this is part of the button
//!     lit = harbour-painted 520 200 360 190 part
//!     stand = 640,520,120          # where somebody waits who is at it, and how near
//!     ways = right:options down:options
//!
//!     [place options]
//!     at = 1300 700
//!     stand = 1340,760
//!     ways = left:play up:play
//!
//!     [box people]                 # room for a part of the page, by its slot
//!     at = 60 800 500 240
//!
//!     [road play options]          # how somebody walks from one to the other
//!     through = 760,560,130 1100,640,200
//!
//!     [moving carrier]
//!     picture = carrier            # 12 pictures side by side, a row for each heading
//!     frames = 12
//!     rows = 8
//!     size = 48 64
//!     path = 100,900,120 900,880,120 1500,960,180   # x,y and how near
//!     speed = 60
//!     back = true
//! ").unwrap();
//! assert_eq!(harbour.layouts[0].places.len(), 2);
//! assert!(harbour.check().is_empty());
//! # let _ = Rc::new(harbour);
//! ```

use crate::{
    draw::Pic,
    geom::{DIRS, Dir, Rect},
    node::{Id, id},
    screen::Room,
};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub name: String,
    pub layouts: Vec<Layout>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub name: String,
    /// Names of files of the skin. Without `evening` the picture is `dusk`
    /// times as bright in the evening.
    pub picture: String,
    pub evening: String,
    pub dusk: [u8; 3],
    /// What the lamps light up in the evening: of the same part of the world as `picture`, in
    /// any size, and added to it.
    pub lamps: String,
    /// How near each pixel is, for what moves behind things.
    pub near: String,
    pub size: (f32, f32),
    /// The layout has only a part of its pictures, that begins at this pixel; all
    /// numbers count from there.
    pub from: Option<(f32, f32)>,
    pub keep: Rect,
    /// Where the name of the program is painted, with the air around it. Behind the usual arrangement
    /// (`keep` need not have room there) it stays in sight, and nothing lies over it.
    pub named: Option<Rect>,
    pub anchor: (f32, f32),
    /// Units the window must have at least.
    pub least: (f32, f32),
    /// It is only for windows with fewer units than these; 0: for all.
    pub most: (f32, f32),
    /// In a window wider than the picture the same goes on beside it, turned round: a house gets a
    /// second bay instead of an end. (What moves and the places are in the first one only.)
    pub mirrored: bool,
    pub fade: (f32, f32),
    pub places: Vec<Place>,
    pub boxes: Vec<(String, Rect)>,
    pub roads: Vec<Road>,
    pub moving: Vec<Moving>,
}

/// An entry of the page in the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String,
    /// Its board, held at `pin` (0 to 1 of the board). Without it only the
    /// rest counts, such as `ways`.
    pub at: Option<(f32, f32)>,
    pub pin: (f32, f32),
    /// The board may be pushed along this line.
    pub line: Option<[(f32, f32); 2]>,
    /// Widest in units, 0: any.
    pub most: f32,
    /// A polygon that is part of the button.
    pub area: Vec<(f32, f32)>,
    /// While somebody is at it, while it is pressed, and if it cannot be used.
    pub lit: Option<Shown>,
    pub pressed: Option<Shown>,
    pub locked: Option<Shown>,
    /// Here is the item's own picture, such as that of a savegame.
    pub shows: Option<Rect>,
    /// Where whoever is at it stands.
    pub stand: Option<Point>,
    /// Where a push in each direction leads, in the order of `DIRS`: to
    /// another entry or into a box.
    pub ways: [String; 4],
}

/// A picture that appears on the scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub picture: String,
    pub at: Rect,
    /// The picture is as large as the scene, and this is the same part of it.
    pub part: bool,
    /// It is light: added to what is there.
    pub light: bool,
}

/// From one place to another, both ways.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Road {
    pub ends: [String; 2],
    pub through: Vec<Point>,
}

/// Something that moves by itself.
#[derive(Clone, Debug, PartialEq)]
pub struct Moving {
    pub name: String,
    /// `frames` pictures side by side; in the row of its heading: the first
    /// goes to the right, the others follow clockwise.
    pub picture: String,
    pub frames: usize,
    pub rows: usize,
    /// Of one picture, on the scene.
    pub size: (f32, f32),
    /// The point of it that is on the path.
    pub pin: (f32, f32),
    /// Pictures a second, at most 15.
    pub pictures: f32,
    /// Places and how near each is, 0 to 255. One alone: it stays there.
    pub path: Vec<Point>,
    /// Pixels a second.
    pub speed: f32,
    /// Seconds it waits at each end, and before it begins.
    pub pause: f32,
    pub delay: f32,
    /// It comes back the way it went. Otherwise it begins anew.
    pub back: bool,
    /// Up and down by so much, in so many seconds.
    pub bob: (f32, f32),
    /// Smoke: so many at the same time, each for `life` seconds. They drift by
    /// this much, end `grows` times as large, and fade.
    pub many: usize,
    pub life: f32,
    pub drift: (f32, f32),
    pub grows: f32,
    /// It is light: added to what is there, and as bright in the evening as at day.
    pub light: bool,
}

impl Default for Moving {
    fn default() -> Self {
        Moving {
            name: String::new(),
            picture: String::new(),
            frames: 1,
            rows: 1,
            size: (0.0, 0.0),
            pin: (0.5, 1.0),
            pictures: 10.0,
            path: Vec::new(),
            speed: 60.0,
            pause: 0.0,
            delay: 0.0,
            back: false,
            bob: (0.0, 0.0),
            many: 0,
            life: 4.0,
            drift: (0.0, -120.0),
            grows: 2.0,
            light: false,
        }
    }
}

/// A picture to draw now, on the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub picture: Pic,
    pub at: Rect,
    /// Of the picture, 0 to 1.
    pub part: Rect,
    pub near: f32,
    pub alpha: f32,
    pub light: bool,
}

/// A place on the scene and how near it is, 0 to 255.
pub type Point = (f32, f32, f32);

/// How a layout lies on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cover {
    pub k: f32,
    pub x: f32,
    pub y: f32,
}

impl Cover {
    pub fn point(&self, p: (f32, f32)) -> (f32, f32) {
        (self.x + p.0 * self.k, self.y + p.1 * self.k)
    }

    pub fn rect(&self, r: Rect) -> Rect {
        Rect::new(self.x + r.x * self.k, self.y + r.y * self.k, r.w * self.k, r.h * self.k)
    }
}

/// So often a second something that moves by itself is drawn anew at most.
pub const PICTURES: f64 = 15.0;

/// How far the evening has come at this hour of the day.
pub fn dusk(hour: f32) -> f32 {
    let h = hour.rem_euclid(24.0);
    let (rise, set) = (1.0 - (h - 5.5) / 2.0, (h - 17.5) / 2.5);
    (if h < 12.0 { rise } else { set }).clamp(0.0, 1.0)
}

impl Layout {
    /// Laid over the whole screen.
    pub fn cover(&self, screen: Rect) -> Cover {
        let bays = if self.mirrored { 2.0 } else { 1.0 };
        let (w, h) = (self.size.0.max(1.0) * bays, self.size.1.max(1.0));
        let k = (screen.w / w).max(screen.h / h);
        // as `anchor` says, moved if a part of `keep` were cut off
        let along = |from: f32, all: f32, room: f32, a: f32, (a0, a1): (f32, f32), named: Option<f32>| {
            let rest = room - all * k;
            let at = rest * a;
            let at = match () {
                // (not even that has room: from the name on, else its middle)
                _ if (a1 - a0) * k > room && named.is_some() => -named.unwrap_or_default() * k,
                _ if (a1 - a0) * k > room => (room - (a0 + a1) * k) / 2.0,
                _ if at + a0 * k < 0.0 => -a0 * k,
                _ if at + a1 * k > room => room - a1 * k,
                _ => at,
            };
            from + at.clamp(rest.min(0.0), 0.0)
        };
        let keep = self.keep;
        Cover {
            k,
            x: along(screen.x, w, screen.w, self.anchor.0, (keep.x, keep.right()), self.named.map(|r| r.x)),
            y: along(screen.y, h, screen.h, self.anchor.1, (keep.y, keep.bottom()), self.named.map(|r| r.y)),
        }
    }

    /// The pieces that fill the screen, and which part of its pictures, 0 to 1, each is; a width
    /// below 0: turned round. `file`: as for [`Layout::part_of`].
    pub fn pieces(&self, screen: Rect, file: Option<(f32, f32)>) -> Vec<(Rect, Rect)> {
        let c = self.cover(screen);
        let of = |r: Rect| self.part_of(Rect::new((r.x - c.x) / c.k, (r.y - c.y) / c.k, r.w / c.k, r.h / c.k), file);
        // (on a whole pixel, so that nobody sees where they meet)
        let end = (c.x + self.size.0 * c.k).round();
        if !self.mirrored || end >= screen.right() {
            return vec![(screen, of(screen))];
        }
        let first = Rect::new(screen.x, screen.y, end - screen.x, screen.h);
        let second = Rect::new(end, screen.y, screen.right() - end, screen.h);
        let mut part = of(second);
        part.w = -part.w;
        vec![(first, of(first)), (second, part)]
    }

    /// Which part of its pictures, 0 to 1, a rectangle of the layout is. `file`: how large
    /// `picture` is in its file.
    pub fn part_of(&self, r: Rect, file: Option<(f32, f32)>) -> Rect {
        let (from, (w, h)) = self.from.map_or(((0.0, 0.0), self.size), |f| (f, file.unwrap_or(self.size)));
        Rect::new((from.0 + r.x) / w, (from.1 + r.y) / h, r.w / w, r.h / h)
    }

    /// The part of itself that is seen, 0 to 1; `None` if it does not suit
    /// this window at all.
    fn suits(&self, room: &Room) -> Option<f32> {
        let (s, c) = (room.screen, self.cover(room.screen));
        let kept = s.holds(&c.rect(self.keep), 1.5);
        let large = room.w + 1.0 >= self.least.0 && room.h + 1.0 >= self.least.1;
        let small = |all: f32, most: f32| most <= 0.0 || all < most;
        let small = small(room.w, self.most.0) && small(room.h, self.most.1);
        (kept && large && small).then(|| (s.area() / (self.size.0 * self.size.1 * c.k * c.k).max(1.0)).min(1.0))
    }

    pub fn place(&self, name: Id) -> Option<&Place> {
        self.places.iter().find(|p| id(&p.name) == name)
    }

    pub fn room_for(&self, name: Id) -> Option<Rect> {
        self.boxes.iter().find(|b| id(&b.0) == name).map(|b| b.1)
    }

    /// Everything that moves, `t` seconds after it began, the farthest first.
    pub fn moving(&self, t: f64) -> Vec<Drawn> {
        let mut all: Vec<Drawn> = self.moving.iter().flat_map(|m| m.at(t)).collect();
        all.sort_by(|a, b| a.near.total_cmp(&b.near));
        all
    }

    /// Names of the files this layout needs at this hour, the picture itself first.
    pub fn files(&self, evening: f32) -> Vec<&str> {
        let own = [(&self.picture, evening < 1.0 || self.evening.is_empty()), (&self.evening, evening > 0.0)];
        own.into_iter().filter(|f| f.1 && !f.0.is_empty()).map(|f| &**f.0).collect()
    }

    /// From one place to another along the roads: every point on the way, both
    /// ends as well.
    pub fn walk(&self, from: Id, to: Id) -> Option<Vec<Point>> {
        let stand = |n: Id| self.place(n).and_then(|p| p.stand);
        let (start, end) = (stand(from)?, stand(to)?);
        // the fewest roads
        let mut came: HashMap<Id, (Id, usize)> = HashMap::new();
        let mut open = std::collections::VecDeque::from([from]);
        while let Some(at) = open.pop_front().filter(|_| from != to && !came.contains_key(&to)) {
            for (n, r) in self.roads.iter().enumerate() {
                let ends = r.ends.each_ref().map(|e| id(e));
                for (a, b) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                    if a == at && b != from && !came.contains_key(&b) {
                        came.insert(b, (a, n));
                        open.push_back(b);
                    }
                }
            }
        }
        let (mut back, mut at) = (vec![end], to);
        while let Some((before, n)) = came.get(&at) {
            let r = &self.roads[*n];
            if id(&r.ends[1]) == at {
                back.extend(r.through.iter().rev());
            } else {
                back.extend(r.through.iter());
            }
            at = *before;
            back.extend(stand(at));
        }
        if at != from {
            back.push(start);
        }
        back.reverse();
        back.dedup();
        Some(back)
    }
}

/// How long a way is.
pub fn length(way: &[Point]) -> f32 {
    way.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum()
}

/// The place `far` along a way, and which way it goes there.
pub fn along(way: &[Point], far: f32) -> (Point, (f32, f32)) {
    let mut rest = far.max(0.0);
    let mut last = (way.first().copied().unwrap_or_default(), (1.0, 0.0));
    for w in way.windows(2) {
        let (a, b) = (w[0], w[1]);
        let d = (b.0 - a.0, b.1 - a.1);
        let long = d.0.hypot(d.1);
        if long <= 0.0 {
            continue;
        }
        let t = (rest / long).min(1.0);
        last = ((a.0 + d.0 * t, a.1 + d.1 * t, a.2 + (b.2 - a.2) * t), (d.0 / long, d.1 / long));
        if rest <= long {
            break;
        }
        rest -= long;
    }
    last
}

/// The row of a sheet with `rows` headings.
pub fn heading(d: (f32, f32), rows: usize) -> usize {
    let turn = d.1.atan2(d.0) / std::f32::consts::TAU;
    (turn * rows as f32).round().rem_euclid(rows.max(1) as f32) as usize
}

/// One picture of a sheet.
pub fn cell(col: usize, cols: usize, row: usize, rows: usize) -> Rect {
    let (w, h) = (1.0 / cols.max(1) as f32, 1.0 / rows.max(1) as f32);
    Rect::new(col as f32 * w, row as f32 * h, w, h)
}

impl Moving {
    fn at(&self, t: f64) -> Vec<Drawn> {
        let t = t - f64::from(self.delay);
        let Some(&first) = self.path.first().filter(|_| t >= 0.0) else { return Vec::new() };
        let picture = id(&self.picture);
        let frame = |t: f64| (t * f64::from(self.pictures.clamp(0.1, PICTURES as f32))) as usize % self.frames.max(1);
        let (w, h) = self.size;
        let rect = |(x, y): (f32, f32), k: f32| Rect::new(x - w * k * self.pin.0, y - h * k * self.pin.1, w * k, h * k);
        if self.many > 0 {
            let life = f64::from(self.life.max(0.1));
            return (0..self.many)
                .filter_map(|n| {
                    let age = t / life - n as f64 / self.many as f64;
                    // (at first there is none)
                    let part = (age >= 0.0).then(|| age.rem_euclid(1.0) as f32)?;
                    // each a little to another side
                    let side = ((n * 7 + age as usize * 3) % 5) as f32 / 2.0 - 1.0;
                    let at = (first.0 + (self.drift.0 + side * w * 0.3) * part, first.1 + self.drift.1 * part);
                    let alpha = (part * 5.0).min(1.0) * (1.0 - part);
                    let part = cell((n + frame(t)) % self.frames.max(1), self.frames, 0, self.rows);
                    let k = 1.0 + (self.grows - 1.0) * (age.rem_euclid(1.0) as f32);
                    Some(Drawn { picture, at: rect(at, k), part, near: first.2, alpha, light: self.light })
                })
                .collect();
        }
        let (long, speed) = (length(&self.path), self.speed.max(0.1));
        let (go, pause) = (f64::from(long / speed), f64::from(self.pause));
        let (mut far, mut back, mut walks) = (0.0, false, false);
        if go > 0.0 {
            let turn = go + pause;
            let now = t.rem_euclid(if self.back { 2.0 * turn } else { turn });
            back = now >= turn;
            let now = if back { now - turn } else { now };
            walks = now < go;
            let gone = (now.min(go) as f32) * speed;
            far = if back { long - gone } else { gone };
        }
        let (mut at, mut d) = along(&self.path, far);
        if back {
            d = (-d.0, -d.1);
        }
        if self.bob.1 > 0.0 {
            at.1 += self.bob.0 * (t * std::f64::consts::TAU / f64::from(self.bob.1)).sin() as f32;
        }
        // who stands does not step
        let col = if walks || go <= 0.0 { frame(t) } else { 0 };
        let row = if self.rows > 1 { heading(d, self.rows) } else { 0 };
        let part = cell(col, self.frames, row, self.rows);
        vec![Drawn { picture, at: rect((at.0, at.1), 1.0), part, near: at.2, alpha: 1.0, light: self.light }]
    }
}

impl Scene {
    /// The layout for this window. `None`: the page is better off with the
    /// usual arrangement.
    pub fn choose(&self, room: &Room) -> Option<usize> {
        let mut best: Option<(f32, usize)> = None;
        for (n, l) in self.layouts.iter().enumerate() {
            if let Some(part) = l.suits(room)
                && best.is_none_or(|b| part > b.0 + 0.001)
            {
                best = Some((part, n));
            }
        }
        best.map(|b| b.1)
    }

    /// The layout whose picture is shown behind the usual arrangement: the one
    /// of which most is seen.
    pub fn nearest(&self, screen: Rect) -> usize {
        let seen = |l: &Layout| screen.area() / (l.size.0 * l.size.1 * l.cover(screen).k.powi(2)).max(1.0);
        let all = self.layouts.iter().enumerate();
        all.max_by(|a, b| seen(a.1).total_cmp(&seen(b.1)).then(b.0.cmp(&a.0))).map_or(0, |b| b.0)
    }

    /// Mistakes of the data, for tests: names that lead nowhere, ways without a
    /// way back, places outside.
    pub fn check(&self) -> Vec<String> {
        let mut out = Vec::new();
        for l in &self.layouts {
            let mut say = |s: String| out.push(format!("{} {}: {s}", self.name, l.name));
            let whole = Rect::new(0.0, 0.0, l.size.0, l.size.1);
            let inside = |p: (f32, f32)| p.0 >= 0.0 && p.1 >= 0.0 && p.0 <= whole.w && p.1 <= whole.h;
            if l.picture.is_empty() || whole.is_empty() {
                say("no picture or no size".into());
            }
            if !whole.holds(&l.keep, 0.0) {
                say("`keep` is larger than the picture".into());
            }
            if l.named.is_some_and(|n| !whole.holds(&n, 0.0)) {
                say("`name` is outside".into());
            }
            for (n, p) in l.places.iter().enumerate() {
                let name = &p.name;
                if l.places[..n].iter().any(|o| o.name == *name) {
                    say(format!("{name} is there twice"));
                }
                if p.at.into_iter().chain(p.stand.map(|s| (s.0, s.1))).chain(p.area.iter().copied()).any(|p| !inside(p)) {
                    say(format!("{name} is outside"));
                }
                if p.area.len() == 1 || p.area.len() == 2 {
                    say(format!("the area of {name} has too few corners"));
                }
                for (dir, to) in DIRS.iter().zip(&p.ways).filter(|w| !w.1.is_empty()) {
                    match l.places.iter().find(|o| o.name == *to) {
                        None if l.boxes.iter().any(|b| b.0 == *to) => {}
                        None => say(format!("{name} leads {dir:?} to {to}, which is not there")),
                        Some(o) if !o.ways.contains(name) => say(format!("no way back from {to} to {name}")),
                        _ => {}
                    }
                }
            }
            for r in &l.roads {
                for e in r.ends.iter().filter(|e| !l.places.iter().any(|p| p.name == **e && p.stand.is_some())) {
                    say(format!("a road leads to {e}, where nobody can stand"));
                }
            }
            for b in l.boxes.iter().filter(|b| !whole.holds(&b.1, 0.0)) {
                say(format!("the box {} is outside", b.0));
            }
            for m in l.moving.iter().filter(|m| m.path.is_empty() || m.picture.is_empty() || m.size.0 <= 0.0) {
                say(format!("{} has no picture, size or path", m.name));
            }
        }
        out
    }

    /// Every picture its layouts name.
    pub fn pictures(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for l in &self.layouts {
            out.extend([&*l.picture, &l.evening, &l.lamps, &l.near]);
            out.extend(l.places.iter().flat_map(|p| [&p.lit, &p.pressed, &p.locked]).flatten().map(|s| &*s.picture));
            out.extend(l.moving.iter().map(|m| &*m.picture));
        }
        out.retain(|n| !n.is_empty());
        out.sort();
        out.dedup();
        out
    }

    /// From a text file, see above. `#` begins a remark.
    pub fn read(name: &str, file: &str) -> Result<Scene, String> {
        let mut scene = Scene { name: name.into(), layouts: Vec::new() };
        let mut section = (String::new(), Vec::new());
        for (n, line) in file.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            let done = match line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                _ if line.is_empty() => Ok(()),
                Some(head) => {
                    let mut words = head.split_whitespace().map(String::from);
                    section = (words.next().unwrap_or_default(), words.collect());
                    scene.begin(&section.0, &section.1)
                }
                None => match line.split_once('=') {
                    Some((key, value)) => scene.set(&section.0, key.trim(), value.trim()),
                    None => Err("no \"=\"".into()),
                },
            };
            done.map_err(|e| format!("{name}, line {}: {e}", n + 1))?;
        }
        if scene.layouts.is_empty() { Err(format!("{name}: no layout")) } else { Ok(scene) }
    }

    fn begin(&mut self, what: &str, names: &[String]) -> Result<(), String> {
        let name = names.first().cloned().unwrap_or_default();
        if what == "layout" {
            let l = Layout { name, anchor: (0.5, 0.5), fade: (0.15, 0.3), dusk: [255; 3], ..Layout::default() };
            self.layouts.push(l);
            return Ok(());
        }
        let l = self.layouts.last_mut().ok_or("first comes a [layout …]")?;
        match (what, names) {
            ("place", [_]) => l.places.push(Place { name, pin: (0.5, 0.5), ..Place::default() }),
            ("box", [_]) => l.boxes.push((name, Rect::default())),
            ("road", [a, b]) => l.roads.push(Road { ends: [a.clone(), b.clone()], through: Vec::new() }),
            ("moving", [_]) => l.moving.push(Moving { name, ..Moving::default() }),
            _ => return Err(format!("not a part of a scene: {what} {}", names.join(" "))),
        }
        Ok(())
    }

    fn set(&mut self, section: &str, key: &str, value: &str) -> Result<(), String> {
        let l = self.layouts.last_mut().ok_or("first comes a [layout …]")?;
        let bad = || format!("not a value for {key}: {value}");
        let word = || value.to_string();
        match (section, key) {
            ("layout", "picture") => l.picture = word(),
            ("layout", "evening") => l.evening = word(),
            ("layout", "lamps") => l.lamps = word(),
            ("layout", "near") => l.near = word(),
            ("layout", "dusk") => {
                let [r, g, b, _] = crate::theme::color(value).ok_or_else(bad)?;
                l.dusk = [r, g, b];
            }
            ("layout", "size") => {
                l.size = pair(value).ok_or_else(bad)?;
                l.keep = Rect::new(0.0, 0.0, l.size.0, l.size.1);
            }
            ("layout", "part") => {
                let r = rect(value).ok_or_else(bad)?;
                (l.from, l.size) = (Some((r.x, r.y)), (r.w, r.h));
                l.keep = Rect::new(0.0, 0.0, r.w, r.h);
            }
            ("layout", "keep") => l.keep = rect(value).ok_or_else(bad)?,
            ("layout", "name") => l.named = Some(rect(value).ok_or_else(bad)?),
            ("layout", "anchor") => l.anchor = pair(value).ok_or_else(bad)?,
            ("layout", "least") => l.least = pair(value).ok_or_else(bad)?,
            ("layout", "most") => l.most = pair(value).ok_or_else(bad)?,
            ("layout", "beside") if value == "mirrored" => l.mirrored = true,
            ("layout", "fade") => l.fade = pair(value).ok_or_else(bad)?,
            ("box", "at") => {
                let r = rect(value).ok_or_else(bad)?;
                if let Some(b) = l.boxes.last_mut() {
                    b.1 = r;
                }
            }
            ("road", "through") => {
                let all = value.split_whitespace().map(point).collect::<Option<_>>().ok_or_else(bad)?;
                if let Some(r) = l.roads.last_mut() {
                    r.through = all;
                }
            }
            ("place", _) => {
                let Some(p) = l.places.last_mut() else { return Ok(()) };
                match key {
                    "at" => p.at = Some(pair(value).ok_or_else(bad)?),
                    "pin" => p.pin = pair(value).ok_or_else(bad)?,
                    "stand" => p.stand = Some(point(value).ok_or_else(bad)?),
                    "most" => p.most = value.parse().map_err(|_| bad())?,
                    "line" => {
                        let r = rect(value).ok_or_else(bad)?;
                        p.line = Some([(r.x, r.y), (r.w, r.h)]);
                    }
                    "area" => p.area = points(value).ok_or_else(bad)?,
                    "shows" => p.shows = Some(rect(value).ok_or_else(bad)?),
                    "lit" => p.lit = Some(shown(value).ok_or_else(bad)?),
                    "pressed" => p.pressed = Some(shown(value).ok_or_else(bad)?),
                    "locked" => p.locked = Some(shown(value).ok_or_else(bad)?),
                    "ways" => {
                        for w in value.split_whitespace() {
                            let (dir, to) = w.split_once(':').ok_or_else(bad)?;
                            let n = ["up", "down", "left", "right"].iter().position(|d| *d == dir).ok_or_else(bad)?;
                            p.ways[n] = to.into();
                        }
                    }
                    _ => return Err(format!("no such value: {key}")),
                }
            }
            ("moving", _) => {
                let Some(m) = l.moving.last_mut() else { return Ok(()) };
                let number = || value.parse::<f32>().ok().filter(|v| v.is_finite()).ok_or_else(bad);
                let count = || value.parse::<usize>().ok().filter(|v| *v > 0 && *v < 1000).ok_or_else(bad);
                match key {
                    "picture" => m.picture = word(),
                    "frames" => m.frames = count()?,
                    "rows" => m.rows = count()?,
                    "size" => m.size = pair(value).ok_or_else(bad)?,
                    "pin" => m.pin = pair(value).ok_or_else(bad)?,
                    "pictures" => m.pictures = number()?,
                    "path" => m.path = value.split_whitespace().map(point).collect::<Option<_>>().ok_or_else(bad)?,
                    "speed" => m.speed = number()?,
                    "pause" => m.pause = number()?,
                    "delay" => m.delay = number()?,
                    "back" => m.back = value.parse().map_err(|_| bad())?,
                    "light" => m.light = value.parse().map_err(|_| bad())?,
                    "bob" => m.bob = pair(value).ok_or_else(bad)?,
                    "many" => m.many = count()?,
                    "life" => m.life = number()?,
                    "drift" => m.drift = pair(value).ok_or_else(bad)?,
                    "grows" => m.grows = number()?,
                    _ => return Err(format!("no such value: {key}")),
                }
            }
            _ => return Err(format!("no such value: {key}")),
        }
        Ok(())
    }
}

fn numbers(s: &str) -> Option<Vec<f32>> {
    let all = s.split(|c: char| c == ',' || c.is_whitespace()).filter(|w| !w.is_empty());
    all.map(|w| w.parse::<f32>().ok().filter(|v| v.is_finite())).collect()
}

fn pair(s: &str) -> Option<(f32, f32)> {
    if let [a, b] = numbers(s)?[..] { Some((a, b)) } else { None }
}

fn rect(s: &str) -> Option<Rect> {
    if let [x, y, w, h] = numbers(s)?[..] { Some(Rect::new(x, y, w, h)) } else { None }
}

fn points(s: &str) -> Option<Vec<(f32, f32)>> {
    s.split_whitespace().map(pair).collect()
}

/// Nothing hides what is not said to be far.
fn point(s: &str) -> Option<Point> {
    match numbers(s)?[..] {
        [x, y] => Some((x, y, 255.0)),
        [x, y, near] => Some((x, y, near)),
        _ => None,
    }
}

/// `picture x y w h`, then perhaps `part` and `light`.
fn shown(s: &str) -> Option<Shown> {
    let words: Vec<&str> = s.split_whitespace().collect();
    let (name, more) = (words.first()?, words.get(5..)?);
    if more.iter().any(|w| !["part", "light"].contains(w)) {
        return None;
    }
    Some(Shown { picture: name.to_string(), at: rect(&words[1..5].join(" "))?, part: more.contains(&"part"), light: more.contains(&"light") })
}

/// Whether a point is inside a polygon.
pub fn inside(area: &[(f32, f32)], (x, y): (f32, f32)) -> bool {
    let mut odd = false;
    for i in 0..area.len() {
        let (a, b) = (area[i], area[(i + 1) % area.len()]);
        if (a.1 > y) != (b.1 > y) && x < a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1) {
            odd = !odd;
        }
    }
    odd
}

/// A board that may be pushed along its line.
#[derive(Clone, Copy, Debug)]
pub struct Board {
    pub at: Rect,
    /// How far it may go from where it is to both ends of its line.
    pub line: [(f32, f32); 2],
}

/// Push boards apart along their lines until none covers another or one of
/// `fixed`, all inside `area`.
pub fn part_boards(boards: &mut [Board], fixed: &[Rect], area: Rect, gap: f32) {
    let inside = |r: Rect| Rect { x: r.x.min(area.right() - r.w).max(area.x), y: r.y.min(area.bottom() - r.h).max(area.y), ..r };
    let start: Vec<Rect> = boards.iter().map(|b| b.at).collect();
    // how far each has gone along its line, -1 to 1
    let mut far = vec![0.0f32; boards.len()];
    let spot = |n: usize, t: f32, b: &Board| {
        let to = if t < 0.0 { b.line[0] } else { b.line[1] };
        inside(start[n].shift(to.0 * t.abs(), to.1 * t.abs()))
    };
    for (n, b) in boards.iter_mut().enumerate() {
        b.at = spot(n, 0.0, b);
    }
    let mut before = far.clone();
    for round in 0..400 {
        // (where there is too little room for the gap some only go to and fro)
        if round % 8 == 0 && round > 0 {
            if far.iter().zip(&before).all(|(a, b)| (a - b).abs() < 0.001) {
                break;
            }
            before.clone_from(&far);
        }
        let mut moved = false;
        for a in 0..boards.len() {
            // both of a pair move in the same step: else one between two others only goes to and fro
            for b in a + 1..boards.len() + fixed.len() {
                let other = if b < boards.len() { boards[b].at } else { fixed[b - boards.len()] };
                if !boards[a].at.grow(gap / 2.0).overlaps(&other.grow(gap / 2.0), 0.1) {
                    continue;
                }
                // each a little, to the side where it gets away
                let (p, q) = (boards[a].at.center(), other.center());
                let step = |n: usize, away: (f32, f32), of: &Board| {
                    [-0.02f32, 0.02].into_iter().filter_map(|d| {
                        let t = (far[n] + d).clamp(-1.0, 1.0);
                        let r = spot(n, t, of);
                        let went = (r.x - of.at.x, r.y - of.at.y);
                        let good = went.0 * away.0 + went.1 * away.1;
                        (good > 0.01).then_some((good, t, r))
                    }).max_by(|a, b| a.0.total_cmp(&b.0))
                };
                let away = (p.0 - q.0 + 0.01 * (a as f32 - b as f32), p.1 - q.1);
                let one = step(a, away, &boards[a]);
                let two = boards.get(b).and_then(|x| step(b, (-away.0, -away.1), x));
                for (n, to) in [(a, one), (b, two)] {
                    if let Some((_, t, r)) = to {
                        (far[n], boards[n].at) = (t, r);
                        moved = true;
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// The opposite direction.
pub fn opposite(d: Dir) -> Dir {
    match d {
        Dir::Up => Dir::Down,
        Dir::Down => Dir::Up,
        Dir::Left => Dir::Right,
        Dir::Right => Dir::Left,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(w: f32, h: f32) -> Room {
        Room { w, h, touch: false, finger: 0.0, fine: 1.0, least: 0.0, screen: Rect::new(0.0, 0.0, w, h), named: None }
    }

    /// The one in the middle has to give way to the right and pushes the left one on.
    #[test]
    fn a_row_of_boards_makes_room() {
        let board = |x: f32, w: f32, from: f32, to: f32| Board { at: Rect::new(x, 960.0, w, 60.0), line: [(from, 0.0), (to, 0.0)] };
        let mut all = [board(255.0, 102.0, -40.0, 26.0), board(357.0, 181.0, -28.0, 22.0), board(532.0, 170.0, -24.0, 22.0)];
        let fixed = [Rect::new(707.0, 940.0, 300.0, 100.0)];
        part_boards(&mut all, &fixed, Rect::new(0.0, 0.0, 1920.0, 1080.0), 6.0);
        for (n, a) in all.iter().enumerate() {
            let others = all[n + 1..].iter().map(|b| b.at).chain(fixed);
            assert!(others.into_iter().all(|b| !a.at.grow(3.0).overlaps(&b.grow(3.0), 0.2)), "{all:?}");
        }
    }

    const TWO: &str = "
        [layout wide]
        picture = a
        size = 1600 900
        keep = 100 100 1400 700
        anchor = 0.5 1
        least = 1000 600
        [place one]
        at = 400 300
        stand = 400 400
        ways = right:two
        [place two]
        at = 1200 300
        stand = 1200 400
        ways = left:one
        [place three]
        stand = 1200 800
        [road one two]
        through = 600,500 1000,500
        [road three two]
        through = 1300,600
        [layout phone]
        picture = b
        size = 2000 900
        least = 700 400
        [place one]
        at = 400 300
    ";

    #[test]
    fn a_layout_may_have_a_part_of_its_picture() {
        let s = Scene::read("x", "[layout a]\npicture = p\npart = 320 100 1920 1080\n[layout b]\npicture = p\nsize = 1920 1080").unwrap();
        let (r, file) = (Rect::new(0.0, 0.0, 960.0, 540.0), Some((2560.0, 1440.0)));
        assert_eq!(s.layouts[0].part_of(r, file), Rect::new(0.125, 100.0 / 1440.0, 0.375, 0.375));
        assert_eq!(s.layouts[0].keep, Rect::new(0.0, 0.0, 1920.0, 1080.0));
        // without a part the picture may be larger or smaller in its file
        assert_eq!(s.layouts[1].part_of(r, file), Rect::new(0.0, 0.0, 0.5, 0.5));
    }

    #[test]
    fn a_layout_for_low_windows_only() {
        let s = Scene::read("x", "[layout a]\npicture = p\nsize = 2400 1080\nkeep = 0 0 1 1\nleast = 0 830\n[layout b]\npicture = p\npart = 0 0 1960 1080\nkeep = 0 1079 1 1\nanchor = 0 1\nmost = 0 830").unwrap();
        assert_eq!(s.check(), [""; 0]);
        let seen = |w, h| s.choose(&room(w, h)).map(|n| s.layouts[n].name.as_str());
        assert_eq!([seen(2400.0, 1080.0), seen(1920.0, 1080.0), seen(1800.0, 810.0), seen(1000.0, 829.9)], [Some("a"), Some("a"), Some("b"), Some("b")]);
        // up to its edge, and what is too much goes at the top
        let c = s.layouts[1].cover(room(1800.0, 810.0).screen);
        assert!((c.point((1960.0, 1080.0)).0 - 1800.0).abs() < 0.1 && (c.point((0.0, 1080.0)).1 - 810.0).abs() < 0.1, "{c:?}");
    }

    /// Where a narrow window has no room for all that should be in sight, the name of the program is.
    #[test]
    fn a_narrow_window_begins_with_the_name() {
        let read = |name: &str| Scene::read("x", &format!("[layout a]\npicture = p\nsize = 2400 1080\nkeep = 200 0 2000 1080\n{name}")).unwrap().layouts.remove(0);
        let screen = Rect::new(0.0, 0.0, 1800.0, 1080.0);
        let x = |l: &Layout| l.cover(screen).x;
        assert_eq!([x(&read("")), x(&read("name = 220 0 500 250"))], [-300.0, -220.0]);
        // (there is no land beyond its edge)
        assert_eq!(x(&read("name = 900 0 500 250")), -600.0);
        // as soon as all of it has room, nothing changes
        let wide = Rect::new(0.0, 0.0, 2100.0, 1080.0);
        assert_eq!(read("").cover(wide).x, read("name = 220 0 500 250").cover(wide).x);
    }

    #[test]
    fn a_house_goes_on_beside_itself() {
        let s = Scene::read("x", "[layout a]\npicture = p\npart = 0 0 1960 1080\nkeep = 0 0 1 1\nanchor = 0 0\nbeside = mirrored").unwrap();
        assert_eq!(s.check(), [""; 0]);
        let (l, file) = (&s.layouts[0], Some((2400.0, 1080.0)));
        // as large as before, and no second one as long as the first is enough
        let narrow = Rect::new(0.0, 0.0, 1920.0, 1080.0);
        assert_eq!(l.pieces(narrow, file), [(narrow, Rect::new(0.0, 0.0, 0.8, 1.0))]);
        let two = l.pieces(Rect::new(0.0, 0.0, 2560.0, 1080.0), file);
        assert_eq!(two[0].0, Rect::new(0.0, 0.0, 1960.0, 1080.0));
        assert_eq!(two[1].0, Rect::new(1960.0, 0.0, 600.0, 1080.0));
        // it begins with what the first one ends with, and goes back from there
        assert_eq!((two[1].1.x, two[1].1.w), (two[0].1.right(), -0.25));
        // twice as wide as high and more: both, and larger only where even that ends
        assert_eq!((l.cover(Rect::new(0.0, 0.0, 3840.0, 1080.0)).k, l.cover(Rect::new(0.0, 0.0, 7840.0, 1080.0)).k), (1.0, 2.0));
        assert_eq!(s.choose(&room(3840.0, 1080.0)), Some(0));
    }

    #[test]
    fn the_layout_that_shows_the_most() {
        let s = Scene::read("two", TWO).unwrap();
        assert_eq!(s.check(), [""; 0]);
        assert_eq!(s.choose(&room(1920.0, 1080.0)), Some(0));
        assert_eq!(s.choose(&room(1000.0, 450.0)), Some(1));
        // nothing of it may be cut off
        assert_eq!(s.choose(&room(1080.0, 1920.0)), None);
        assert_eq!(s.choose(&room(600.0, 300.0)), None);
        assert_eq!((s.nearest(Rect::new(0.0, 0.0, 900.0, 900.0)), s.nearest(Rect::new(0.0, 0.0, 2000.0, 900.0))), (0, 1));
        // 4 to 3: the sides go, as far as `keep` lets them; what is cut goes at the top
        let c = s.layouts[0].cover(Rect::new(0.0, 0.0, 1200.0, 900.0));
        assert_eq!((c.k, c.x, c.y), (1.0, -200.0, 0.0));
        let c = s.layouts[0].cover(Rect::new(0.0, 0.0, 1600.0, 800.0));
        assert_eq!((c.k, c.x, c.y), (1.0, 0.0, -100.0));
        assert_eq!(c.rect(Rect::new(10.0, 110.0, 5.0, 5.0)), Rect::new(10.0, 10.0, 5.0, 5.0));
    }

    #[test]
    fn along_the_roads() {
        let s = Scene::read("two", TWO).unwrap();
        let way = |a, b| s.layouts[0].walk(id(a), id(b)).unwrap();
        let there = way("one", "two");
        assert_eq!(there, [(400.0, 400.0, 255.0), (600.0, 500.0, 255.0), (1000.0, 500.0, 255.0), (1200.0, 400.0, 255.0)]);
        let back: Vec<_> = way("two", "one").into_iter().rev().collect();
        assert_eq!(back, there);
        // over another place
        assert_eq!(way("one", "three").len(), 6);
        assert_eq!(way("three", "one").len(), 6);
        assert_eq!(way("one", "one"), [(400.0, 400.0, 255.0)]);
        assert_eq!(s.layouts[0].walk(id("one"), id("none")), None);
        assert_eq!(along(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (10.0, 10.0, 100.0)], 15.0), ((10.0, 5.0, 50.0), (0.0, 1.0)));
        assert_eq!(length(&[(0.0, 0.0, 9.0), (10.0, 0.0, 9.0), (10.0, 10.0, 0.0)]), 20.0);
        assert_eq!([(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (1.0, -0.1)].map(|d| heading(d, 8)), [0, 2, 4, 6, 0]);
    }

    #[test]
    fn what_moves_is_where_it_should_be() {
        let s = "[layout a]\npicture = a\nsize = 1000 500\n[moving man]\npicture = man\nframes = 4\nrows = 4\nsize = 20 40\npictures = 4
            path = 100,200,50 300,200,150\nspeed = 100\npause = 1\nback = true\ndelay = 1\n[moving smoke]\npicture = smoke\nsize = 10 10\npin = 0.5 0.5
            path = 500,100\nmany = 3\nlife = 3\ndrift = 0 -60";
        let s = Scene::read("a", s).unwrap();
        let l = &s.layouts[0];
        let man = |t: f64| l.moving(t).into_iter().find(|d| d.picture == id("man"));
        assert_eq!(man(0.5), None);
        let d = man(2.0).unwrap();
        assert_eq!((d.at, d.near), (Rect::new(190.0, 160.0, 20.0, 40.0), 100.0));
        assert_eq!(d.part, Rect::new(0.0, 0.0, 0.25, 0.25));
        // it waits, then turns round
        assert_eq!(man(3.5).unwrap().at.x, 290.0);
        let d = man(5.25).unwrap();
        assert_eq!((d.at.x.round(), d.part.y), (165.0, 0.5));
        let smoke: Vec<Drawn> = l.moving(10.0).into_iter().filter(|d| d.picture == id("smoke")).collect();
        assert_eq!(smoke.len(), 3);
        assert!(smoke.iter().all(|d| d.at.y < 100.0 && d.alpha < 1.0 && d.near == 255.0));
    }

    #[test]
    fn boards_make_room_along_their_lines() {
        let area = Rect::new(0.0, 0.0, 1000.0, 600.0);
        let flat = |x: f32, w: f32| Board { at: Rect::new(x, 100.0, w, 50.0), line: [(-300.0, 0.0), (300.0, 0.0)] };
        let mut b = [flat(100.0, 300.0), flat(300.0, 300.0), flat(500.0, 300.0)];
        part_boards(&mut b, &[], area, 10.0);
        for i in 0..3 {
            assert_eq!((b[i].at.y, b[i].at.w), (100.0, 300.0));
            assert!(area.holds(&b[i].at, 0.0));
            assert!(b[i + 1..].iter().all(|o| !o.at.overlaps(&b[i].at, 0.1)), "{b:?}");
        }
        // one that cannot move, and a board that goes down
        let mut b = [Board { at: Rect::new(100.0, 100.0, 200.0, 50.0), line: [(0.0, 0.0), (0.0, 200.0)] }];
        part_boards(&mut b, &[Rect::new(50.0, 90.0, 300.0, 50.0)], area, 10.0);
        assert!(b[0].at.y >= 150.0 && b[0].at.x == 100.0, "{b:?}");
        // where there is room nothing moves
        let mut b = [flat(0.0, 100.0), flat(500.0, 100.0)];
        part_boards(&mut b, &[], area, 10.0);
        assert_eq!((b[0].at.x, b[1].at.x), (0.0, 500.0));
    }

    #[test]
    fn mistakes_are_found() {
        let bad = |s: &str| Scene::read("x", s).unwrap_err();
        assert_eq!(bad("[place a]"), "x, line 1: first comes a [layout …]");
        assert_eq!(bad("[layout a]\nsize = 3"), "x, line 2: not a value for size: 3");
        assert_eq!(bad("[layout a]\n[place b]\nlit = c 1 2 3 4 bright"), "x, line 3: not a value for lit: c 1 2 3 4 bright");
        assert_eq!(bad("[layout a]\n[place b]\nwas = 1"), "x, line 3: no such value: was");
        assert_eq!(bad(""), "x: no layout");
        let s = "[layout a]\npicture = a\nsize = 100 100\n[place b]\nat = 200 5\nways = up:c left:d\n[place c]\nat = 5 5\n[road b c]";
        let said = Scene::read("x", s).unwrap().check();
        assert_eq!(said.len(), 5, "{said:?}");
        assert!(said[2].ends_with("b leads Left to d, which is not there"), "{said:?}");
    }

    #[test]
    fn inside_an_area() {
        let hut = [(0.0, 10.0), (10.0, 0.0), (20.0, 10.0), (20.0, 20.0), (0.0, 20.0)];
        assert!(inside(&hut, (10.0, 5.0)) && inside(&hut, (1.0, 19.0)));
        assert!(!inside(&hut, (2.0, 2.0)) && !inside(&hut, (21.0, 15.0)) && !inside(&[], (0.0, 0.0)));
        assert_eq!([12.0, 18.75, 20.5, 0.0, 6.5, 8.0].map(dusk), [0.0, 0.5, 1.0, 1.0, 0.5, 0.0]);
    }
}

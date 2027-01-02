//! Pictures the toolkit makes itself: small signs and button pictures. And
//! what is known about those of the application.

use crate::{
    draw::Pic,
    files::{Change, Files},
    geom::Rect,
    node::{Sign, id},
    packed::Packed,
};
use std::collections::{BTreeMap, HashMap, HashSet};
use wusel_input::{
    action::{Action, Context},
    draw::{Canvas, Image, Shape},
    hints::Hints,
    icon::{self, Icon, Theme as Shade},
    input::Input,
    kind::PadKind,
};

/// The button pictures for one person.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HintSet {
    pub kind: PadKind,
    /// The name of an action's context and its number in `KEYS`.
    pub icons: BTreeMap<(bool, usize), Vec<Icon>>,
}

/// Actions a page can show.
const KEYS: [Action; 25] = [
    Action::Confirm,
    Action::Back,
    Action::PreviousTab,
    Action::NextTab,
    Action::PageUp,
    Action::PageDown,
    Action::First,
    Action::Last,
    Action::Details,
    Action::Extra,
    Action::Search,
    Action::Cancel,
    Action::DeleteLetter,
    // of the map editor, see `EDITOR`
    Action::Paint,
    Action::Erase,
    Action::Pick,
    Action::ToolWheel,
    Action::TerrainWheel,
    Action::BrushBigger,
    Action::Undo,
    Action::GameMenu,
    Action::PaintLine,
    Action::DropTool,
    Action::DragMap,
    Action::ZoomIn,
];
/// From here on they are actions over a map that is worked on.
const EDITOR: usize = 13;

impl HintSet {
    /// Of a person who uses keys or a controller now.
    pub fn of(input: &Input, seat: usize) -> Option<HintSet> {
        let kind = match input.hints(seat) {
            Hints::None => return None,
            Hints::Keys => PadKind::Generic,
            Hints::Pad(k) => k,
        };
        let mut icons = BTreeMap::new();
        for (typing, context) in [(false, Context::Menu), (true, Context::Text)] {
            for (n, a) in KEYS.into_iter().enumerate() {
                let context = if n >= EDITOR { Context::Editor } else { context };
                if let Some(c) = input.hint(seat, context, a) {
                    icons.insert((typing, n), icon::icons(&c, input.devices.labels(), &|_| None));
                }
            }
        }
        Some(HintSet { kind, icons })
    }

    /// Of a person with a mouse, who sees none elsewhere: only what the buttons do to a map that
    /// is worked on.
    pub fn of_mouse(input: &Input, seat: usize) -> Option<HintSet> {
        let all = KEYS.into_iter().enumerate().skip(EDITOR);
        let chords = all.filter_map(|(n, a)| Some((n, input.mouse_hint(seat, Context::Editor, a)?)));
        let icons: BTreeMap<_, _> = chords.map(|(n, c)| ((false, n), icon::icons(&c, input.devices.labels(), &|_| None))).collect();
        (!icons.is_empty()).then_some(HintSet { kind: PadKind::Generic, icons })
    }

    fn get(&self, a: Action, typing: bool) -> Option<&Vec<Icon>> {
        let n = KEYS.iter().position(|k| *k == a)?;
        let mine = if typing { self.icons.get(&(true, n)) } else { None };
        mine.or_else(|| self.icons.get(&(false, n))).or_else(|| self.icons.get(&(true, n)))
    }
}

/// Where the land lies in the picture of a map whose rows are each pushed on a little further
/// than the last, so that the corners stay empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slant {
    /// In pixels: its left end in the uppermost row, that row, its width in every row, its height.
    pub at: Rect,
    /// How much further to the right it begins in the last row; less than 0: to the left.
    pub lean: f32,
}

impl Slant {
    /// `None`: it has no empty corners, or it is something else than a land.
    pub fn of(i: &Image) -> Option<Slant> {
        let (w, h) = (i.w as usize, i.h as usize);
        if w < 16 || h < 16 || i.rgba.len() < w * h * 4 {
            return None;
        }
        let solid = |x: usize, y: usize| i.rgba[(y * w + x) * 4 + 3] >= 128;
        if [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].iter().all(|c| solid(c.0, c.1)) {
            return None;
        }
        let ends = |y: usize| Some(((0..w).find(|x| solid(*x, y))? as f32, (0..w).rfind(|x| solid(*x, y))? as f32 + 1.0));
        let top = (0..h).find(|y| ends(*y).is_some())?;
        let end = (0..h).rfind(|y| ends(*y).is_some())? + 1;
        let high = end - top;
        if high < 16 {
            return None;
        }
        // (the first and the last rows may be cut to steps)
        let (a, b) = (top + 2, end - 3);
        let ((from, right), (to, _)) = (ends(a)?, ends(b)?);
        let (step, wide, near) = ((to - from) / (b - a) as f32, right - from, 2.0f32.max(w as f32 * 0.015));
        let straight = |n: &usize| {
            let y = a + (b - a) * n / 32;
            ends(y).is_some_and(|(l, r)| {
                let filled = (1..8).all(|k| solid((l + (r - l) * k as f32 / 8.0) as usize, y));
                filled && (l - from - step * (y - a) as f32).abs() <= near && (r - l - wide).abs() <= near
            })
        };
        // (the mark of a start may stick out)
        let is_land = (0..=32).filter(straight).count() >= 29;
        let at = Rect::new(from - 2.0 * step, top as f32, wide, high as f32);
        is_land.then_some(Slant { at, lean: step * high as f32 })
    }

    /// All of the land, with the corners that are empty because it leans, in pixels.
    pub fn around(&self) -> Rect {
        Rect::new(self.at.x + self.lean.min(0.0), self.at.y, self.at.w + self.lean.abs(), self.at.h)
    }

    /// The largest piece of the land with this shape (width by height), in pixels.
    pub fn filling(&self, aspect: f32) -> Rect {
        // (a little of the edge may be half clear)
        let (wide, high) = (self.at.w - 4.0, self.at.h - 4.0);
        let part = (wide / (aspect * high + self.lean.abs())).min(1.0);
        let (w, h) = (aspect * high * part, high * part);
        let middle = (self.at.x + (self.lean + self.at.w) / 2.0, self.at.y + self.at.h / 2.0);
        Rect::new(middle.0 - w / 2.0, middle.1 - h / 2.0, w, h)
    }
}

/// See `Art::look`.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub size: (f32, f32),
    pub of: Vec<(Pic, f32)>,
}

impl Seen {
    /// It is still coming.
    pub fn moves(&self) -> bool {
        self.of.iter().any(|p| p.1 < 1.0)
    }
}

#[derive(Default)]
pub struct Art {
    /// Size of a picture and when it came.
    pub known: HashMap<Pic, (f32, f32, f64)>,
    /// Of those with land between empty corners (`Ui::land`).
    pub slants: HashMap<Pic, Slant>,
    /// Made here, not yet given to the renderer.
    pub fresh: Vec<(Pic, Image)>,
    /// How far the match in a frame (`node::LIVE`) can be seen.
    pub light: f32,
    /// Seen on a page but not there yet: once each.
    pub wanted: Vec<Pic>,
    pub asked: HashSet<Pic>,
    /// Those the application can make again (`Ui::lend`): bytes on the card, and
    /// when they were last seen.
    pub lent: HashMap<Pic, (usize, f64)>,
    /// What the last picture of the interface shows.
    pub shown: HashSet<Pic>,
    /// Those the skin draws itself: the small ones with their bytes, and the others.
    pub small: HashMap<Pic, usize>,
    pub packed: Packed,
    /// Large ones of the skin.
    pub files: Files,
    pub hints: Option<HintSet>,
}

impl Art {
    fn made(&mut self, pic: Pic, make: impl FnOnce() -> Image) -> (f32, f32) {
        if let Some(k) = self.known.get(&pic) {
            return (k.0, k.1);
        }
        let i = make();
        let size = (i.w as f32, i.h as f32);
        self.known.insert(pic, (size.0, size.1, f64::NEG_INFINITY));
        self.fresh.push((pic, i));
        size
    }

    /// A white sign to be tinted, `px` high and wide.
    pub fn sign(&mut self, s: Sign, px: f32) -> Pic {
        let px = px.round().clamp(8.0, 512.0) as u32;
        let pic = id("sign").at(s as usize).at(px as usize);
        self.made(pic, || sign(s, px));
        pic
    }

    /// The picture of an action's button and its size, if any is shown now.
    pub fn hint(&mut self, a: Action, typing: bool, px: f32, dark: bool) -> Option<(Pic, f32, f32)> {
        let set = self.hints.as_ref()?;
        let (icons, kind) = (set.get(a, typing)?.clone(), set.kind);
        let px = px.round() as u32;
        let pic = id(&format!("hint {icons:?} {kind:?} {px} {dark}"));
        let shade = if dark { Shade::Dark } else { Shade::Light };
        let (w, h) = self.made(pic, || icon::render_row(&icons, kind, px, shade));
        Some((pic, w, h))
    }

    /// The picture of keys that are bound to something.
    pub fn keys(&mut self, chord: &[Icon], kind: PadKind, px: f32, dark: bool) -> (Pic, f32, f32) {
        let px = px.round() as u32;
        let pic = id(&format!("hint {chord:?} {kind:?} {px} {dark}"));
        let shade = if dark { Shade::Dark } else { Shade::Light };
        let (w, h) = self.made(pic, || icon::render_row(chord, kind, px, shade));
        (pic, w, h)
    }

    /// A picture as it is now: its size, and what to draw on top of each
    /// other, each so far visible. One of the skin's files begins with its tiny
    /// version. `None`: it is not there, but asked for.
    pub fn look(&mut self, pic: Pic, now: f64, fade: f32) -> Option<Seen> {
        let part = |since: f64| if fade > 0.0 { ((now - since) as f32 / fade).clamp(0.0, 1.0) } else { 1.0 };
        if let Some(&(w, h, since)) = self.known.get(&pic) {
            return Some(Seen { size: (w, h), of: vec![(pic, part(since))] });
        }
        let Some(size) = self.files.size(pic) else {
            self.want(pic);
            return None;
        };
        let t = self.files.see(pic, now).map(part);
        let tiny = self.files.tiny(pic).filter(|_| t.is_none_or(|t| t < 1.0)).map(|p| (p, 1.0));
        let of: Vec<_> = tiny.into_iter().chain(t.map(|t| (pic, t))).collect();
        (!of.is_empty()).then_some(Seen { size, of })
    }

    /// What the application lent and nobody has looked at for the longest time
    /// goes, as long as all of it is more than `most` bytes. Whether something
    /// went.
    pub fn tidy(&mut self, now: f64, most: usize) -> bool {
        let mut all: usize = self.lent.values().map(|l| l.0).sum();
        for p in &self.shown {
            if let Some(l) = self.lent.get_mut(p) {
                l.1 = now;
            }
        }
        if all <= most {
            return false;
        }
        let mut old: Vec<_> = self.lent.iter().filter(|l| now - l.1.1 > 1.0).map(|(p, l)| (l.1, *p, l.0)).collect();
        old.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let before = all;
        for (_, pic, bytes) in old {
            if all <= most {
                break;
            }
            all -= bytes;
            self.lent.remove(&pic);
            self.known.remove(&pic);
            self.slants.remove(&pic);
            self.asked.remove(&pic);
            self.files.change(Change::Remove(pic));
        }
        all < before
    }

    /// Ask for a picture that is not there.
    pub fn want(&mut self, pic: Pic) {
        if self.asked.insert(pic) {
            self.wanted.push(pic);
        }
    }
}

/// Bytes of a picture and all smaller versions of it.
pub fn on_the_card(w: f32, h: f32) -> usize {
    (w * h * 4.0 * 4.0 / 3.0) as usize
}

/// Lines on a grid of 16 by 16.
fn sign(s: Sign, px: u32) -> Image {
    let mut c = Canvas::new(px, px);
    let k = px as f32 / 16.0;
    let ink = [255; 3];
    let line = |c: &mut Canvas, p: &[(f32, f32)], wide: f32| {
        for w in p.windows(2) {
            let at = |p: (f32, f32)| (p.0 * k, p.1 * k);
            c.fill(&Shape::Line { a: at(w[0]), b: at(w[1]), wide: wide * k }, ink);
        }
    };
    let disc = |x: f32, y: f32, r: f32| Shape::Disc { at: (x * k, y * k), r: r * k };
    let square = |x: f32, y: f32, w: f32, h: f32, r: f32| Shape::Box { x: x * k, y: y * k, w: w * k, h: h * k, r: r * k };
    match s {
        Sign::Left => line(&mut c, &[(10.5, 3.0), (5.5, 8.0), (10.5, 13.0)], 2.2),
        Sign::Right => line(&mut c, &[(5.5, 3.0), (10.5, 8.0), (5.5, 13.0)], 2.2),
        Sign::Leads => {
            line(&mut c, &[(2.0, 8.0), (13.5, 8.0)], 1.8);
            line(&mut c, &[(9.0, 3.8), (13.5, 8.0), (9.0, 12.2)], 1.8);
        }
        Sign::Up => line(&mut c, &[(3.0, 10.5), (8.0, 5.5), (13.0, 10.5)], 2.2),
        Sign::Down => line(&mut c, &[(3.0, 5.5), (8.0, 10.5), (13.0, 5.5)], 2.2),
        Sign::Check => line(&mut c, &[(3.0, 8.5), (6.5, 12.0), (13.0, 4.5)], 2.4),
        Sign::Cross => {
            line(&mut c, &[(4.0, 4.0), (12.0, 12.0)], 2.2);
            line(&mut c, &[(12.0, 4.0), (4.0, 12.0)], 2.2);
        }
        Sign::Plus => {
            line(&mut c, &[(8.0, 3.0), (8.0, 13.0)], 2.2);
            line(&mut c, &[(3.0, 8.0), (13.0, 8.0)], 2.2);
        }
        Sign::Search => {
            c.outline(&disc(6.8, 6.8, 5.2), 1.9 * k, ink);
            line(&mut c, &[(10.6, 10.6), (13.8, 13.8)], 2.4);
        }
        Sign::Keyboard => {
            c.outline(&square(1.0, 3.5, 14.0, 9.5, 1.6), 1.4 * k, ink);
            for (y, n) in [(6.2, 4), (8.4, 4)] {
                for i in 0..n {
                    c.fill(&disc(4.0 + i as f32 * 2.7, y, 0.8), ink);
                }
            }
            line(&mut c, &[(5.5, 10.8), (10.5, 10.8)], 1.3);
        }
        Sign::Delete => {
            line(&mut c, &[(5.5, 3.5), (1.5, 8.0), (5.5, 12.5), (14.5, 12.5), (14.5, 3.5), (5.5, 3.5)], 1.6);
            line(&mut c, &[(7.6, 6.0), (11.6, 10.0)], 1.6);
            line(&mut c, &[(11.6, 6.0), (7.6, 10.0)], 1.6);
        }
        Sign::Shift => {
            line(&mut c, &[(8.0, 2.0), (2.0, 8.5), (5.5, 8.5), (5.5, 13.5), (10.5, 13.5), (10.5, 8.5), (14.0, 8.5), (8.0, 2.0)], 1.6)
        }
        Sign::Space => line(&mut c, &[(2.0, 7.0), (2.0, 11.0), (14.0, 11.0), (14.0, 7.0)], 1.8),
        Sign::Lock => {
            c.fill(&square(3.0, 7.0, 10.0, 7.5, 1.5), ink);
            c.outline(&square(4.7, 1.5, 6.6, 9.0, 3.3), 1.7 * k, ink);
        }
        Sign::Gear => {
            c.outline(&disc(8.0, 8.0, 5.0), 2.6 * k, ink);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                line(&mut c, &[(8.0 + cos * 5.0, 8.0 + sin * 5.0), (8.0 + cos * 6.3, 8.0 + sin * 6.3)], 2.4);
            }
        }
        Sign::Person => {
            c.fill(&disc(8.0, 5.0, 3.2), ink);
            c.fill(&square(2.5, 9.2, 11.0, 5.3, 2.6), ink);
        }
        Sign::Computer | Sign::Classic => {
            c.outline(&square(1.5, 2.5, 13.0, 8.6, 1.2), 1.5 * k, ink);
            line(&mut c, &[(8.0, 11.0), (8.0, 13.6)], 1.8);
            line(&mut c, &[(5.0, 13.8), (11.0, 13.8)], 1.6);
        }
        Sign::Pad => {
            c.fill(&square(1.5, 4.0, 13.0, 6.5, 3.2), ink);
            line(&mut c, &[(3.4, 8.0), (2.6, 11.6)], 3.0);
            line(&mut c, &[(12.6, 8.0), (13.4, 11.6)], 3.0);
        }
        Sign::Mouse => {
            c.outline(&square(4.0, 1.5, 8.0, 13.0, 4.0), 1.6 * k, ink);
            line(&mut c, &[(8.0, 4.4), (8.0, 6.6)], 1.7);
        }
        Sign::Touch => {
            line(&mut c, &[(6.6, 2.8), (6.6, 10.0)], 2.6);
            c.fill(&square(5.3, 7.2, 7.6, 7.3, 2.6), ink);
            line(&mut c, &[(3.2, 9.0), (6.4, 12.4)], 2.2);
        }
        Sign::Globe => {
            c.outline(&disc(8.0, 8.0, 6.5), 1.4 * k, ink);
            c.outline(&square(5.2, 1.5, 5.6, 13.0, 2.8), 1.2 * k, ink);
            line(&mut c, &[(2.0, 8.0), (14.0, 8.0)], 1.2);
        }
        Sign::Dice => {
            c.outline(&square(2.0, 2.0, 12.0, 12.0, 2.2), 1.6 * k, ink);
            for (x, y) in [(5.3, 5.3), (8.0, 8.0), (10.7, 10.7)] {
                c.fill(&disc(x, y, 1.2), ink);
            }
        }
        Sign::Flag => {
            line(&mut c, &[(4.0, 2.0), (4.0, 14.5)], 1.6);
            let p = [(4.8, 2.4), (13.5, 2.4), (13.5, 9.0), (4.8, 9.0)];
            c.fill(&Shape::Poly(p.iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
        }
        Sign::Pointer => {
            for (color, r) in [([0; 3], 1.4), ([255; 3], 0.0)] {
                let arrow = [(2.5, 1.5), (13.0, 9.0), (8.4, 9.8), (5.4, 14.0)];
                let p: Vec<(f32, f32)> = arrow.iter().map(|p| (p.0 * k, p.1 * k)).collect();
                for i in 0..4 {
                    c.fill(&Shape::Line { a: p[i], b: p[(i + 1) % 4], wide: r * 2.0 * k + 1.0 }, color);
                }
                c.fill(&Shape::Poly(vec![p[0], p[1], p[2]]), color);
                c.fill(&Shape::Poly(vec![p[0], p[2], p[3]]), color);
            }
        }
        Sign::Star => {
            // five points around a middle without holes
            let at = |i: usize| {
                let (sin, cos) = (i as f32 * std::f32::consts::PI / 5.0).sin_cos();
                let r = if i.is_multiple_of(2) { 7.2 } else { 3.1 };
                ((8.0 + sin * r) * k, (8.5 - cos * r) * k)
            };
            c.fill(&disc(8.0, 8.5, 2.9), ink);
            for i in (0..10).step_by(2) {
                c.fill(&Shape::Poly(vec![at(i), at(i + 1), (8.0 * k, 8.5 * k), at(i + 9)]), ink);
            }
        }
        Sign::Brush => {
            line(&mut c, &[(13.4, 2.2), (7.8, 8.6)], 2.2);
            c.fill(&disc(5.6, 10.8, 2.9), ink);
            line(&mut c, &[(5.4, 11.6), (2.4, 13.8)], 2.4);
        }
        Sign::Mountain => {
            let hill = |p: [(f32, f32); 3]| Shape::Poly(p.iter().map(|p| (p.0 * k, p.1 * k)).collect());
            c.fill(&hill([(6.0, 3.0), (11.4, 13.4), (0.8, 13.4)]), ink);
            c.fill(&hill([(11.4, 6.6), (15.4, 13.4), (8.0, 13.4)]), ink);
        }
        Sign::Tree => {
            let part = |y: f32, h: f32, w: f32| Shape::Poly([(8.0, y), (8.0 + w, y + h), (8.0 - w, y + h)].iter().map(|p| (p.0 * k, p.1 * k)).collect());
            c.fill(&part(1.4, 5.6, 3.6), ink);
            c.fill(&part(5.0, 6.6, 5.2), ink);
            line(&mut c, &[(8.0, 11.0), (8.0, 14.4)], 2.2);
        }
        Sign::Gem => {
            line(&mut c, &[(4.6, 3.4), (11.4, 3.4), (14.4, 7.0), (8.0, 14.0), (1.6, 7.0), (4.6, 3.4)], 1.5);
            line(&mut c, &[(1.6, 7.0), (14.4, 7.0)], 1.2);
            line(&mut c, &[(5.8, 7.0), (8.0, 13.6), (10.2, 7.0), (8.0, 3.4), (5.8, 7.0)], 1.0);
        }
        Sign::House => {
            line(&mut c, &[(1.8, 8.2), (8.0, 2.4), (14.2, 8.2)], 2.0);
            line(&mut c, &[(3.8, 8.0), (3.8, 13.6), (12.2, 13.6), (12.2, 8.0)], 1.8);
            c.fill(&square(6.8, 9.2, 2.6, 4.6, 0.3), ink);
        }
        Sign::Area => {
            line(&mut c, &[(4.6, 2.6), (12.4, 3.4), (14.0, 9.2), (9.4, 13.6), (2.8, 11.4), (2.0, 5.8), (4.6, 2.6)], 1.6);
            c.fill(&disc(8.0, 8.0, 2.0), ink);
        }
        Sign::Frame => {
            for (a, b) in [(2.0, 5.0), (6.6, 9.6), (11.0, 14.0)] {
                for at in [2.4, 13.6] {
                    line(&mut c, &[(a, at), (b, at)], 1.6);
                    line(&mut c, &[(at, a), (at, b)], 1.6);
                }
            }
        }
        Sign::Undo | Sign::Redo => {
            let side = |x: f32| if s == Sign::Undo { x } else { 16.0 - x };
            let p = [(3.0, 6.2), (9.6, 6.2), (12.6, 7.4), (13.6, 9.8), (12.6, 12.2), (9.6, 13.2), (5.4, 13.2)];
            line(&mut c, &p.map(|p| (side(p.0), p.1)), 1.9);
            line(&mut c, &[(6.2, 2.6), (2.6, 6.2), (6.2, 9.8)].map(|p| (side(p.0), p.1)), 1.9);
        }
        Sign::Layers => {
            line(&mut c, &[(8.0, 2.0), (14.2, 5.2), (8.0, 8.4), (1.8, 5.2), (8.0, 2.0)], 1.5);
            line(&mut c, &[(1.8, 8.2), (8.0, 11.4), (14.2, 8.2)], 1.5);
            line(&mut c, &[(1.8, 11.0), (8.0, 14.2), (14.2, 11.0)], 1.5);
        }
        Sign::Before | Sign::Slower | Sign::Faster | Sign::After => {
            // two arrowheads, and for a jump a post in front of them
            let back = matches!(s, Sign::Before | Sign::Slower);
            let jump = matches!(s, Sign::Before | Sign::After);
            let side = |x: f32| if back { 16.0 - x } else { x };
            let ends = if jump { [(1.2, 7.0), (6.6, 12.4)] } else { [(1.6, 8.0), (8.0, 14.4)] };
            for (a, b) in ends {
                // (corners go round clockwise, also in the mirror)
                let (first, last) = if back { (13.0, 3.0) } else { (3.0, 13.0) };
                c.fill(&Shape::Poly([(side(a), first), (side(b), 8.0), (side(a), last)].iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
            }
            if jump {
                line(&mut c, &[(side(13.6), 3.4), (side(13.6), 12.6)], 2.0);
            }
        }
        Sign::Pause => [4.9, 11.1].iter().for_each(|x| c.fill(&square(x - 1.7, 2.6, 3.4, 10.8, 0.5), ink)),
        Sign::Eye => {
            let lid = |up: f32| [(1.2, 8.0), (4.4, 8.0 - 3.6 * up), (8.0, 8.0 - 4.9 * up), (11.6, 8.0 - 3.6 * up), (14.8, 8.0)];
            line(&mut c, &lid(1.0), 1.5);
            line(&mut c, &lid(-1.0), 1.5);
            c.fill(&disc(8.0, 8.0, 2.5), ink);
        }
        Sign::Earlier => c.fill(&Shape::Poly([(12.0, 13.8), (2.4, 8.0), (12.0, 2.2)].iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink),
        Sign::Play => c.fill(&Shape::Poly([(4.0, 2.2), (13.6, 8.0), (4.0, 13.8)].iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink),
        Sign::Menu => [4.0, 8.0, 12.0].iter().for_each(|y| line(&mut c, &[(2.8, *y), (13.2, *y)], 2.0)),
        Sign::Save => {
            line(&mut c, &[(2.4, 2.4), (11.0, 2.4), (13.6, 5.0), (13.6, 13.6), (2.4, 13.6), (2.4, 2.4)], 1.6);
            c.fill(&square(4.8, 8.4, 6.4, 5.0, 0.4), ink);
            c.fill(&square(5.2, 2.6, 4.6, 3.0, 0.3), ink);
        }
        Sign::Rubber => {
            line(&mut c, &[(9.6, 2.4), (13.8, 6.6), (7.2, 13.2), (4.6, 13.2), (2.2, 10.8), (2.2, 9.8), (9.6, 2.4)], 1.5);
            line(&mut c, &[(5.8, 6.2), (10.0, 10.4)], 1.5);
            line(&mut c, &[(7.0, 13.6), (14.0, 13.6)], 1.4);
        }
        Sign::Dropper => {
            line(&mut c, &[(13.2, 2.8), (10.4, 5.6)], 3.4);
            line(&mut c, &[(7.6, 4.2), (11.8, 8.4)], 1.8);
            line(&mut c, &[(8.8, 5.8), (3.6, 11.0), (2.6, 13.4), (5.0, 12.4), (10.2, 7.2)], 1.4);
        }
        Sign::Move => {
            line(&mut c, &[(8.0, 2.4), (8.0, 13.6)], 1.6);
            line(&mut c, &[(2.4, 8.0), (13.6, 8.0)], 1.6);
            for p in [[(6.0, 4.0), (8.0, 1.8), (10.0, 4.0)], [(6.0, 12.0), (8.0, 14.2), (10.0, 12.0)], [(4.0, 6.0), (1.8, 8.0), (4.0, 10.0)], [(12.0, 6.0), (14.2, 8.0), (12.0, 10.0)]] {
                line(&mut c, &p, 1.6);
            }
        }
        Sign::Mirror => {
            for (a, b) in [(1.6, 4.0), (6.8, 9.2), (12.0, 14.4)] {
                line(&mut c, &[(8.0, a), (8.0, b)], 1.3);
            }
            c.fill(&Shape::Poly([(6.0, 4.0), (6.0, 12.0), (1.4, 12.0)].iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
            line(&mut c, &[(10.4, 4.6), (10.4, 11.6), (14.0, 11.6), (10.4, 4.6)], 1.2);
        }
        Sign::Ask => {
            line(&mut c, &[(4.8, 5.4), (5.2, 3.6), (6.6, 2.4), (8.4, 2.2), (10.2, 2.8), (11.2, 4.4), (10.9, 6.2), (9.4, 7.6), (8.1, 8.8), (8.0, 10.4)], 2.0);
            c.fill(&square(6.8, 12.0, 2.4, 2.4, 1.2), ink);
        }
        Sign::Heart => {
            // (corners go round clockwise)
            let low = [(8.0, 14.4), (1.9, 7.8), (4.8, 4.6), (11.2, 4.6), (14.1, 7.8)];
            c.fill(&Shape::Poly(low.iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
            [4.8, 11.2].iter().for_each(|x| c.fill(&disc(*x, 5.6, 3.7), ink));
        }
        Sign::Copy => {
            c.outline(&square(5.6, 5.6, 8.8, 8.8, 1.8), 1.5 * k, ink);
            line(&mut c, &[(3.4, 10.2), (2.4, 9.6), (2.4, 3.2), (3.2, 2.4), (9.6, 2.4), (10.2, 3.4)], 1.5);
        }
        Sign::Paste => {
            line(&mut c, &[(5.4, 3.0), (2.8, 3.0), (2.8, 14.4), (13.2, 14.4), (13.2, 3.0), (10.6, 3.0)], 1.5);
            c.outline(&square(5.4, 1.4, 5.2, 3.2, 0.9), 1.3 * k, ink);
            line(&mut c, &[(8.0, 6.4), (8.0, 11.6)], 1.5);
            line(&mut c, &[(5.7, 9.4), (8.0, 11.7), (10.3, 9.4)], 1.5);
        }
        Sign::Loud | Sign::Mute => {
            let speaker = [(1.8, 5.8), (4.6, 5.8), (8.2, 2.6), (8.2, 13.4), (4.6, 10.2), (1.8, 10.2)];
            c.fill(&Shape::Poly(speaker.iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
            if s == Sign::Loud {
                line(&mut c, &[(10.4, 5.6), (11.4, 8.0), (10.4, 10.4)], 1.5);
                line(&mut c, &[(12.4, 3.6), (14.2, 8.0), (12.4, 12.4)], 1.5);
            } else {
                line(&mut c, &[(10.4, 5.8), (14.6, 10.2)], 1.6);
                line(&mut c, &[(14.6, 5.8), (10.4, 10.2)], 1.6);
            }
        }
        Sign::Trial => {
            line(&mut c, &[(5.6, 1.8), (10.4, 1.8)], 1.6);
            line(&mut c, &[(6.6, 2.2), (6.6, 6.2), (2.8, 12.8), (4.0, 14.4), (12.0, 14.4), (13.2, 12.8), (9.4, 6.2), (9.4, 2.2)], 1.5);
            // what is in it, and a bubble above that
            let full = [(5.4, 9.6), (10.6, 9.6), (12.4, 13.0), (11.6, 14.0), (4.4, 14.0), (3.6, 13.0)];
            c.fill(&Shape::Poly(full.iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
            c.fill(&disc(8.2, 7.4, 0.9), ink);
        }
        Sign::Film => {
            // a picture that plays, between the holes along both edges
            line(&mut c, &[(1.8, 2.8), (14.2, 2.8), (14.2, 13.2), (1.8, 13.2), (1.8, 2.8)], 1.4);
            for x in [3.4, 6.2, 9.0, 11.8] {
                [4.3, 10.9].iter().for_each(|y| c.fill(&square(x - 0.4, *y, 1.6, 0.9, 0.2), ink));
            }
            c.fill(&Shape::Poly([(6.4, 5.8), (10.4, 8.05), (6.4, 10.3)].iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
        }
        Sign::Curves => {
            line(&mut c, &[(2.4, 2.0), (2.4, 13.6), (14.0, 13.6)], 1.6);
            line(&mut c, &[(4.8, 10.8), (7.4, 7.0), (9.8, 8.6), (13.6, 3.0)], 1.8);
            line(&mut c, &[(5.4, 4.8), (7.4, 4.0)], 1.4);
            line(&mut c, &[(10.8, 11.0), (13.6, 10.0)], 1.4);
        }
        Sign::Laurel => {
            // two twigs that part at the foot; their leaves point up and out
            for side in [-1.0f32, 1.0] {
                let at = |turn: f32, r: f32| {
                    let (sin, cos) = turn.sin_cos();
                    ((8.0 + side * sin * r) * k, (7.6 + cos * r) * k)
                };
                let twig: Vec<(f32, f32)> = (0..=8).map(|n| at(0.12 + n as f32 * 0.29, 6.0)).collect();
                twig.windows(2).for_each(|p| c.fill(&Shape::Line { a: p[0], b: p[1], wide: 0.9 * k }, ink));
                for n in 0..6 {
                    let turn = 0.36 + n as f32 * 0.4;
                    for (out, r) in [(0.42, 7.9), (0.46, 4.2)] {
                        let (a, tip) = (at(turn - 0.1, 6.0), at(turn + out, r));
                        c.fill(&Shape::Line { a, b: tip, wide: 1.5 * k }, ink);
                    }
                }
            }
        }
        Sign::Larger => {
            line(&mut c, &[(3.0, 13.0), (13.0, 3.0)], 1.8);
            line(&mut c, &[(8.6, 2.8), (13.2, 2.8), (13.2, 7.4)], 1.8);
            line(&mut c, &[(7.4, 13.2), (2.8, 13.2), (2.8, 8.6)], 1.8);
        }
        Sign::Smaller => {
            line(&mut c, &[(9.4, 6.6), (13.8, 2.2)], 1.8);
            line(&mut c, &[(9.2, 2.6), (9.2, 6.8), (13.4, 6.8)], 1.8);
            line(&mut c, &[(6.6, 9.4), (2.2, 13.8)], 1.8);
            line(&mut c, &[(6.8, 13.4), (6.8, 9.2), (2.6, 9.2)], 1.8);
        }
        Sign::Swap => {
            line(&mut c, &[(2.4, 5.4), (13.4, 5.4)], 1.8);
            line(&mut c, &[(10.4, 2.4), (13.6, 5.4), (10.4, 8.4)], 1.8);
            line(&mut c, &[(13.6, 10.8), (2.6, 10.8)], 1.8);
            line(&mut c, &[(5.6, 7.8), (2.4, 10.8), (5.6, 13.8)], 1.8);
        }
        Sign::Talk => {
            // a bubble with its tip, and two lines in it
            line(&mut c, &[(3.4, 2.6), (12.6, 2.6), (13.8, 3.8), (13.8, 9.2), (12.6, 10.4), (8.2, 10.4), (4.8, 13.8), (4.8, 10.4), (3.4, 10.4), (2.2, 9.2), (2.2, 3.8), (3.4, 2.6)], 1.6);
            line(&mut c, &[(5.2, 5.3), (10.8, 5.3)], 1.4);
            line(&mut c, &[(5.2, 7.8), (8.8, 7.8)], 1.4);
        }
        Sign::Wait => {
            line(&mut c, &[(3.4, 2.4), (12.6, 2.4)], 1.8);
            line(&mut c, &[(3.4, 13.6), (12.6, 13.6)], 1.8);
            line(&mut c, &[(4.6, 2.6), (4.6, 4.6), (11.4, 11.4), (11.4, 13.4)], 1.4);
            line(&mut c, &[(11.4, 2.6), (11.4, 4.6), (4.6, 11.4), (4.6, 13.4)], 1.4);
            c.fill(&Shape::Poly([(8.0, 9.4), (10.6, 12.6), (5.4, 12.6)].iter().map(|p| (p.0 * k, p.1 * k)).collect()), ink);
        }
        Sign::Ready | Sign::Unready => {
            // (the mark is as dark as the rim: it tells the two apart for whoever sees no red)
            let dark = [28, 20, 16];
            c.fill(&square(0.6, 0.6, 14.8, 14.8, 3.4), dark);
            c.fill(&square(1.8, 1.8, 12.4, 12.4, 2.4), ink);
            let marks: [&[(f32, f32)]; 2] = match s {
                Sign::Ready => [&[(4.4, 8.4), (7.0, 11.0), (11.8, 5.2)], &[]],
                _ => [&[(4.9, 4.9), (11.1, 11.1)], &[(11.1, 4.9), (4.9, 11.1)]],
            };
            for w in marks.iter().flat_map(|m| m.windows(2)) {
                let at = |p: (f32, f32)| (p.0 * k, p.1 * k);
                c.fill(&Shape::Line { a: at(w[0]), b: at(w[1]), wide: 2.3 * k }, dark);
            }
        }
        Sign::Easy | Sign::Fair | Sign::Hard => {
            // three steps with a dark edge, that they are seen on every ground; of the empty ones
            // only the foot is there, grey inside for dark grounds
            let full = 1 + s as usize - Sign::Easy as usize;
            for i in 0..3 {
                let (x, h) = (0.8 + 5.0 * i as f32, if i < full { 6.0 + 4.0 * i as f32 } else { 3.2 });
                c.fill(&square(x, 15.2 - h, 4.4, h, 1.2), [28, 20, 16]);
                let inner = if i < full { ink } else { [158, 150, 140] };
                c.fill(&square(x + 0.9, 16.1 - h, 2.6, h - 1.8, 0.6), inner);
            }
        }
        Sign::Moon => {
            // between two arcs
            let arc = |x: f32, r: f32, from: f32, to: f32, n: usize| {
                (0..=n).map(move |i| {
                    let a = (from + (to - from) * i as f32 / n as f32).to_radians();
                    (x + a.cos() * r, 8.0 + a.sin() * r)
                })
            };
            let (outer, inner): (Vec<_>, Vec<_>) = (arc(8.0, 6.4, 50.0, 310.0, 24).collect(), arc(11.4, 5.0, 82.0, 278.0, 24).collect());
            for (a, b) in outer.windows(2).zip(inner.windows(2)) {
                let at = |p: (f32, f32)| (p.0 * k, p.1 * k);
                c.fill(&Shape::Poly(vec![at(a[0]), at(a[1]), at(b[1]), at(b[0])]), ink);
            }
        }
        Sign::Turn => {
            let at = |i: usize| {
                let (sin, cos) = (i as f32 * std::f32::consts::PI / 8.0).sin_cos();
                (8.0 + sin * 5.2, 8.4 - cos * 5.2)
            };
            let p: Vec<(f32, f32)> = (2..=14).map(at).collect();
            line(&mut c, &p, 1.9);
            line(&mut c, &[(8.4, 5.0), (12.0, 4.6), (12.2, 1.2)], 1.8);
        }
    }
    c.image()
}

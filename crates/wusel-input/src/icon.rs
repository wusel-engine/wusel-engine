//! Pictures of buttons, keys and mice, drawn from a few simple shapes at
//! any size. They show the usual letters and the place of a button; none of
//! them copies a maker's logo or artwork.

use crate::{
    chord::{Chord, Dir, Input, Stick},
    device::{MouseButton, PadButton},
    draw::{Canvas, Color, Image, Letters, Point, Shape, has_letters},
    key::{Key, Labels, Mods},
    kind::PadKind,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// Dark buttons with light symbols.
    Dark,
    Light,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    Pad(PadButton),
    /// A stick, moved to one side or in any direction.
    Stick(Stick, Option<Dir>),
    /// The whole D-pad.
    DPad,
    /// With what is printed on it (`Labels::label`, or a translated name).
    Key(Key, String),
    Mouse(MouseButton),
    Drag(MouseButton),
    Wheel(Dir),
    /// The mouse itself.
    MouseMove,
}

struct Colors {
    face: Color,
    edge: Color,
    sign: Color,
    /// Parts that only help to find the right one.
    faint: Color,
    green: Color,
    red: Color,
    blue: Color,
    yellow: Color,
}

const DARK: Colors = Colors {
    face: [34, 38, 46],
    edge: [150, 158, 172],
    sign: [246, 247, 250],
    faint: [98, 106, 120],
    green: [126, 211, 112],
    red: [246, 118, 104],
    blue: [110, 176, 250],
    yellow: [244, 200, 80],
};

const LIGHT: Colors = Colors {
    face: [246, 247, 249],
    edge: [92, 100, 114],
    sign: [24, 28, 34],
    faint: [176, 182, 192],
    green: [30, 122, 40],
    red: [190, 40, 36],
    blue: [24, 92, 190],
    yellow: [146, 98, 0],
};

/// The smallest height that can be told apart.
pub const SMALLEST: u32 = 12;
const LARGEST: u32 = 512;

/// Pixels for places on a grid of 16 by 16, the same from both sides.
struct Grid(f32);

impl Grid {
    fn at(&self, v: f32) -> f32 {
        if v <= 8.0 { (v * self.0 / 16.0).round() } else { self.0 - ((16.0 - v) * self.0 / 16.0).round() }
    }

    /// A length of at least one pixel.
    fn len(&self, v: f32) -> f32 {
        (v * self.0 / 16.0).round().max(1.0)
    }

    /// The thickness of edges.
    fn thin(&self) -> f32 {
        (self.0 / 18.0).round().max(1.0)
    }

    fn rect(&self, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> Shape {
        let (x, y) = (self.at(x0), self.at(y0));
        Shape::Box { x, y, w: self.at(x1) - x, h: self.at(y1) - y, r: r * self.0 / 16.0 }
    }

    fn scale(&self, p: Point) -> Point {
        (p.0 * self.0 / 16.0, p.1 * self.0 / 16.0)
    }

    /// A triangle around `at`, `size` from its middle to the tip.
    fn arrow(&self, at: Point, size: f32, d: Dir) -> Shape {
        let (x, y) = self.scale(at);
        let (tip, wide) = (size * self.0 / 16.0, size * 1.35 * self.0 / 16.0);
        let p = |a: f32, b: f32| match d {
            Dir::Up => (x + a, y - b),
            Dir::Down => (x - a, y + b),
            Dir::Left => (x - b, y - a),
            Dir::Right => (x + b, y + a),
        };
        Shape::Poly(vec![p(0.0, tip), p(wide, -tip * 0.6), p(-wide, -tip * 0.6)])
    }
}

/// Draw a picture `height` pixels high; keys with long names are wider than
/// high, all others square. If a key's name has letters that are not
/// known here, the key stays empty: write the name over it.
pub fn render(icon: &Icon, kind: PadKind, height: u32, theme: Theme) -> Image {
    let h = height.clamp(SMALLEST, LARGEST);
    let c = match theme {
        Theme::Dark => &DARK,
        Theme::Light => &LIGHT,
    };
    let g = Grid(h as f32);
    match icon {
        Icon::Key(k, label) => return key(*k, label, h, &g, c),
        Icon::Pad(b) => pad(*b, kind, h, &g, c),
        Icon::Stick(s, d) => stick(*s, *d, h, &g, c),
        Icon::DPad => dpad(None, h, &g, c),
        Icon::Mouse(b) => mouse(Some(*b), None, h, &g, c),
        Icon::Drag(b) => drag(*b, h, &g, c),
        Icon::Wheel(d) => mouse(None, Some(*d), h, &g, c),
        Icon::MouseMove => mouse(None, None, h, &g, c),
    }
    .image()
}

/// The pictures of a chord in the order they are pressed.
pub fn icons(chord: &Chord, labels: &Labels, key_name: &dyn Fn(Key) -> Option<String>) -> Vec<Icon> {
    let key = |k: Key| Icon::Key(k, key_name(k).unwrap_or_else(|| labels.label(k)));
    let mut v: Vec<Icon> = Vec::new();
    for (m, k) in [
        (Mods::CTRL, Key::ControlLeft),
        (Mods::SHIFT, Key::ShiftLeft),
        (Mods::ALT, Key::AltLeft),
        (Mods::SUPER, Key::SuperLeft),
    ] {
        if chord.mods.has(m) {
            v.push(key(k));
        }
    }
    v.extend(chord.holds().map(Icon::Pad));
    v.push(match chord.input {
        Input::Key(k) => key(k),
        // the letter counts here, not the place
        Input::Char(ch) => Icon::Key(Key::KeyA, ch.to_uppercase().collect()),
        Input::Mouse(b) => Icon::Mouse(b),
        Input::Drag(b) => Icon::Drag(b),
        Input::Wheel(d) => Icon::Wheel(d),
        Input::Pad(b) => Icon::Pad(b),
        Input::Stick(s, d) => Icon::Stick(s, Some(d)),
    });
    v
}

/// Several pictures in a row with a plus between them.
pub fn render_row(icons: &[Icon], kind: PadKind, height: u32, theme: Theme) -> Image {
    let parts: Vec<Image> = icons.iter().map(|i| render(i, kind, height, theme)).collect();
    let h = height.clamp(SMALLEST, LARGEST);
    let plus = h / 2;
    let w = parts.iter().map(|p| p.w).sum::<u32>() + plus * (parts.len().max(1) as u32 - 1);
    let mut to = Canvas::new(w.max(1), h);
    let mut x = 0;
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            let wide = (h as f32 / 12.0).round().max(1.0);
            // on whole pixels: an odd bar has its middle in one of them
            let half = if wide as u32 % 2 == 1 { 0.5 } else { 0.0 };
            let (mid, y) = ((x + plus / 2) as f32 - half, (h / 2) as f32 - half);
            let arm = (h as f32 * 0.14).round().max(2.0) + half;
            // on both kinds of ground: a dark plus with a light rim, or the other way round
            let c = if theme == Theme::Dark { &DARK } else { &LIGHT };
            for (grow, color) in [(1.0, c.face), (0.0, c.sign)] {
                let bar = |w: f32, h: f32| Shape::Box { x: mid - w, y: y - h, w: 2.0 * w, h: 2.0 * h, r: 0.0 };
                to.fill(&bar(arm + grow, wide / 2.0 + grow), color);
                to.fill(&bar(wide / 2.0 + grow, arm + grow), color);
            }
            x += plus;
        }
        to.put(p, x, 0);
        x += p.w;
    }
    to.image()
}

/// Write in the middle of a box given in whole pixels.
fn center(to: &mut Canvas, l: Letters, s: &str, (x, y, w, h): (f32, f32, f32, f32), color: Color) {
    let left = x + ((w - l.width(s) as f32) / 2.0).round();
    let top = y + ((h - l.h as f32) / 2.0).round();
    l.write(to, s, left.max(0.0) as u32, top.max(0.0) as u32, color);
}

fn pad(b: PadButton, kind: PadKind, h: u32, g: &Grid, c: &Colors) -> Canvas {
    use PadButton as B;
    match b {
        B::South | B::East | B::West | B::North => face(b, kind, h, g, c),
        B::Up => dpad(Some(Dir::Up), h, g, c),
        B::Down => dpad(Some(Dir::Down), h, g, c),
        B::Left => dpad(Some(Dir::Left), h, g, c),
        B::Right => dpad(Some(Dir::Right), h, g, c),
        B::LeftBumper | B::RightBumper | B::LeftTrigger | B::RightTrigger => shoulder(b, kind, h, g, c),
        B::LeftStick | B::RightStick => {
            // pressing it: a stick with its full name, like the shoulders
            let mut to = Canvas::new(h, h);
            let s = Shape::Disc { at: (h as f32 / 2.0, h as f32 / 2.0), r: h as f32 / 2.0 };
            to.fill(&s, c.face);
            to.outline(&s, g.thin(), c.sign);
            let l = Letters::new(g.len(7.0) as u32);
            center(&mut to, l, kind.label(b), (0.0, 0.0, h as f32, h as f32), c.sign);
            to
        }
        B::View | B::Menu | B::Guide => middle(b, kind, h, g, c),
    }
}

/// The four buttons for the right thumb.
fn face(b: PadButton, kind: PadKind, h: u32, g: &Grid, c: &Colors) -> Canvas {
    use PadButton as B;
    let mut to = Canvas::new(h, h);
    let i = [B::South, B::East, B::West, B::North].iter().position(|x| *x == b).unwrap_or(0);
    let mid = h as f32 / 2.0;
    if matches!(kind, PadKind::Generic | PadKind::JoyConLeft | PadKind::JoyConRight) {
        // nobody knows what is printed on it: show where it is
        let r = g.len(6.0) / 2.0;
        let far = mid - r;
        let disc = |n: usize| {
            let (x, y) = [(0.0, 1.0), (1.0, 0.0), (-1.0, 0.0), (0.0, -1.0)][n];
            Shape::Disc { at: (mid + x * far, mid + y * far), r }
        };
        for n in (0..4).filter(|n| *n != i) {
            to.fill(&disc(n), c.face);
            to.outline(&disc(n), g.thin(), c.faint);
        }
        to.fill_rimmed(&disc(i), c.sign, g.thin(), c.face);
        return to;
    }
    let whole = Shape::Disc { at: (mid, mid), r: mid };
    to.fill(&whole, c.face);
    if matches!(kind, PadKind::PlayStation4 | PadKind::PlayStation5) {
        to.outline(&whole, g.thin(), c.edge);
        let wide = g.len(1.6);
        let r = h as f32 * 0.24;
        match b {
            B::South => {
                for s in [1.0, -1.0] {
                    let (a, b) = ((mid - r, mid - r * s), (mid + r, mid + r * s));
                    to.fill(&Shape::Line { a, b, wide }, c.blue);
                }
            }
            B::East => to.outline(&Shape::Disc { at: (mid, mid), r: r + wide * 0.7 }, wide, c.red),
            B::West => {
                let s = (r * 0.95 + wide / 2.0).round();
                to.outline(&Shape::Box { x: mid - s, y: mid - s, w: 2.0 * s, h: 2.0 * s, r: 0.0 }, wide, c.yellow);
            }
            _ => {
                let p = |k: f32| {
                    Shape::Poly(vec![
                        (mid, mid - r * 1.3 * k),
                        (mid + r * 1.25 * k, mid + r * 0.85 * k),
                        (mid - r * 1.25 * k, mid + r * 0.85 * k),
                    ])
                };
                to.outline(&p(1.15), wide, c.green);
            }
        }
        return to;
    }
    let letter = kind.label(b);
    let color = match (kind, letter) {
        (PadKind::Xbox, "A") => c.green,
        (PadKind::Xbox, "B") => c.red,
        (PadKind::Xbox, "X") => c.blue,
        (PadKind::Xbox, _) => c.yellow,
        _ => c.sign,
    };
    to.outline(&whole, g.thin(), if color == c.sign { c.edge } else { color });
    // the letter sits in the very middle if both are even or both odd
    let mut l = Letters::new(g.len(8.0) as u32);
    if (l.h + h) % 2 == 1 {
        l.h += 1;
    }
    center(&mut to, l, letter, (0.0, 0.0, h as f32, h as f32), color);
    to
}

fn dpad(on: Option<Dir>, h: u32, g: &Grid, c: &Colors) -> Canvas {
    let mut to = Canvas::new(h, h);
    let (a, b) = (5.0, 11.0);
    let cross = [g.rect(a, 0.0, b, 16.0, 1.5), g.rect(0.0, a, 16.0, b, 1.5)];
    for s in &cross {
        to.fill(s, c.edge);
    }
    let w = g.thin();
    let inner = |s: &Shape| match s {
        Shape::Box { x, y, w: sw, h: sh, r } => {
            Shape::Box { x: x + w, y: y + w, w: sw - 2.0 * w, h: sh - 2.0 * w, r: (r - w).max(0.0) }
        }
        s => s.clone(),
    };
    for s in &cross {
        to.fill(&inner(s), c.face);
    }
    if let Some(d) = on {
        let arm = match d {
            Dir::Up => g.rect(a, 0.0, b, 6.5, 1.5),
            Dir::Down => g.rect(a, 9.5, b, 16.0, 1.5),
            Dir::Left => g.rect(0.0, a, 6.5, b, 1.5),
            Dir::Right => g.rect(9.5, a, 16.0, b, 1.5),
        };
        to.fill(&arm, c.edge);
        to.fill(&inner(&arm), c.sign);
    }
    to
}

/// Bumpers are flat, triggers high with a round top.
fn shoulder(b: PadButton, kind: PadKind, h: u32, g: &Grid, c: &Colors) -> Canvas {
    let mut to = Canvas::new(h, h);
    let trigger = matches!(b, PadButton::LeftTrigger | PadButton::RightTrigger);
    let left = matches!(b, PadButton::LeftBumper | PadButton::LeftTrigger);
    let w = g.thin();
    let (top, bottom) = if trigger { (0.0, 16.0) } else { (3.0, 14.0) };
    // the outer corner is rounder, as on the controller
    let round = if trigger { 7.0 } else { 4.0 };
    for (inset, color) in [(0.0, c.edge), (w, c.face)] {
        let (y, bw) = (g.at(top) + inset, h as f32 - 2.0 * inset);
        let bh = g.at(bottom) - g.at(top) - 2.0 * inset;
        to.fill(&Shape::Box { x: inset, y, w: bw, h: bh, r: (g.len(1.5) - inset).max(0.0) }, color);
    }
    to.cut_corner(left, g.at(top), g.len(round), w, c.edge);
    let l = Letters::new(g.len(7.0) as u32);
    let text = kind.label(b);
    let down = if trigger { g.at(6.0) } else { g.at(top) };
    let high = if trigger { g.at(15.0) - down } else { g.at(bottom) - g.at(top) };
    center(&mut to, l, text, (0.0, down, h as f32, high), c.sign);
    to
}

/// The small buttons between the thumbs.
fn middle(b: PadButton, kind: PadKind, h: u32, g: &Grid, c: &Colors) -> Canvas {
    let mut to = Canvas::new(h, h);
    let w = g.thin();
    let mid = h as f32 / 2.0;
    if b == PadButton::Guide {
        let s = Shape::Disc { at: (mid, mid), r: mid };
        to.fill(&s, c.face);
        to.outline(&s, w, c.edge);
        // a house
        let p = |x: f32, y: f32| g.scale((x, y));
        to.fill(&Shape::Poly(vec![p(8.0, 3.0), p(13.0, 8.0), p(3.0, 8.0)]), c.sign);
        to.fill(&g.rect(5.0, 8.0, 11.0, 12.0, 0.0), c.sign);
        to.fill(&g.rect(7.0, 9.0, 9.0, 12.0, 0.0), c.face);
        return to;
    }
    let view = b == PadButton::View;
    let by_place = matches!(kind, PadKind::PlayStation4 | PadKind::PlayStation5 | PadKind::Generic);
    if by_place {
        // a small button left or right of the middle of the controller
        let (x0, x1) = if view { (6.0, 16.0) } else { (0.0, 10.0) };
        let plate = g.rect(x0, 4.0, x1, 13.0, 1.5);
        to.fill(&plate, c.face);
        to.outline(&plate, w, c.faint);
        let (x0, x1) = if view { (0.0, 4.0) } else { (12.0, 16.0) };
        let button = g.rect(x0, 2.0, x1, 11.0, 2.0);
        to.fill(&button, c.sign);
        to.outline(&button, w, c.edge);
        return to;
    }
    let s = Shape::Disc { at: (mid, mid), r: mid };
    to.fill(&s, c.face);
    to.outline(&s, w, c.edge);
    let line = g.len(1.4);
    let bar = |y: f32, x0: f32, x1: f32| {
        Shape::Box { x: g.at(x0), y: (mid + y - line / 2.0).round(), w: g.at(x1) - g.at(x0), h: line, r: 0.0 }
    };
    let nintendo = kind.confirms_right();
    match (nintendo, view) {
        (true, _) => {
            to.fill(&bar(0.0, 4.0, 12.0), c.sign);
            if !view {
                let x = (mid - line / 2.0).round();
                to.fill(&Shape::Box { x, y: g.at(4.0), w: line, h: g.at(12.0) - g.at(4.0), r: 0.0 }, c.sign);
            }
        }
        // three lines
        (false, false) => {
            for y in [-1.0, 0.0, 1.0] {
                to.fill(&bar(y * g.len(3.0), 4.0, 12.0), c.sign);
            }
        }
        // two windows, one behind the other
        (false, true) => {
            to.outline(&g.rect(4.0, 4.0, 10.0, 9.0, 0.0), w, c.sign);
            to.fill(&g.rect(6.0, 6.0, 13.0, 12.0, 0.0), c.face);
            to.outline(&g.rect(6.0, 6.0, 13.0, 12.0, 0.0), w, c.sign);
        }
    }
    to
}

fn stick(s: Stick, d: Option<Dir>, h: u32, g: &Grid, c: &Colors) -> Canvas {
    let mut to = Canvas::new(h, h);
    let w = g.thin();
    let size = h as f32;
    // the stick makes room for the arrow
    let r = if d.is_some() { g.len(12.0) / 2.0 } else { g.len(10.0) / 2.0 };
    let (x, y) = match d {
        None => (size / 2.0, size / 2.0),
        Some(Dir::Up) => (size / 2.0, size - r),
        Some(Dir::Down) => (size / 2.0, r),
        Some(Dir::Left) => (size - r, size / 2.0),
        Some(Dir::Right) => (r, size / 2.0),
    };
    let disc = Shape::Disc { at: (x, y), r };
    to.fill(&disc, c.face);
    to.outline(&disc, w, c.edge);
    let l = Letters::new(g.len(if d.is_some() { 6.0 } else { 5.0 }) as u32);
    let name = if s == Stick::Left { "L" } else { "R" };
    center(&mut to, l, name, (x - r, y - r, 2.0 * r, 2.0 * r), c.sign);
    let arrows: Vec<Dir> = d.map_or(crate::chord::DIRS.to_vec(), |d| vec![d]);
    for a in arrows {
        let at = match a {
            Dir::Up => (8.0, 1.8),
            Dir::Down => (8.0, 14.2),
            Dir::Left => (1.8, 8.0),
            Dir::Right => (14.2, 8.0),
        };
        let size = if d.is_some() { 2.4 } else { 1.8 };
        to.fill_rimmed(&g.arrow(at, size, a), c.sign, w * 0.8, c.face);
    }
    to
}

/// The mouse from above. `b`: this button is pressed; `wheel`: the wheel
/// turns.
fn mouse(b: Option<MouseButton>, wheel: Option<Dir>, h: u32, g: &Grid, c: &Colors) -> Canvas {
    let mut to = Canvas::new(h, h);
    if let Some(d) = wheel {
        // the arrow needs the room of the buttons
        let whole = g.rect(2.0, 0.0, 14.0, 16.0, 5.5);
        to.fill(&whole, c.face);
        to.outline(&whole, g.thin(), c.edge);
        let bar = g.len(2.0);
        let mid = h as f32 / 2.0;
        let (at, shaft) = match d {
            Dir::Up => ((8.0, 5.6), (g.at(6.0), g.at(12.0))),
            Dir::Down => ((8.0, 10.4), (g.at(4.0), g.at(10.0))),
            Dir::Left => ((5.8, 8.0), (g.at(6.0), g.at(12.0))),
            Dir::Right => ((10.2, 8.0), (g.at(4.0), g.at(10.0))),
        };
        let (from, to_) = shaft;
        let s = if matches!(d, Dir::Up | Dir::Down) {
            Shape::Box { x: mid - bar / 2.0, y: from, w: bar, h: to_ - from, r: 0.0 }
        } else {
            Shape::Box { x: from, y: mid - bar / 2.0, w: to_ - from, h: bar, r: 0.0 }
        };
        to.fill(&s, c.sign);
        to.fill(&g.arrow(at, 2.8, d), c.sign);
    } else {
        body(&mut to, b, 2.0, 14.0, g, c);
    }
    to
}

fn body(to: &mut Canvas, b: Option<MouseButton>, x0: f32, x1: f32, g: &Grid, c: &Colors) {
    let w = g.thin();
    let whole = g.rect(x0, 0.0, x1, 16.0, 5.5);
    to.fill(&whole, c.face);
    let split = g.at(7.0);
    let mid = g.0 / 2.0;
    let (l, r) = (g.at(x0), g.at(x1));
    match b {
        Some(MouseButton::Left) => {
            to.fill_within(&Shape::Box { x: l, y: 0.0, w: mid - l, h: split, r: 0.0 }, &whole, c.sign);
        }
        Some(MouseButton::Right) => {
            to.fill_within(&Shape::Box { x: mid, y: 0.0, w: r - mid, h: split, r: 0.0 }, &whole, c.sign);
        }
        _ => {}
    }
    to.outline(&whole, w, c.edge);
    // the edges of the buttons
    to.fill(&Shape::Box { x: l + w, y: split, w: r - l - 2.0 * w, h: w, r: 0.0 }, c.edge);
    let line = if (g.0 as u32) % 2 == 0 { (w / 2.0).ceil() * 2.0 } else { w };
    match b {
        Some(MouseButton::Middle) => {
            let ww = g.len(4.0);
            to.fill(&Shape::Box { x: mid - ww / 2.0, y: g.at(2.0), w: ww, h: g.at(10.0) - g.at(2.0), r: ww / 2.0 }, c.edge);
            let ww = g.len(3.0).max(2.0);
            to.fill(&Shape::Box { x: mid - ww / 2.0, y: g.at(2.0), w: ww, h: g.at(9.0) - g.at(2.0), r: ww / 2.0 }, c.sign);
        }
        Some(MouseButton::Other(n)) => {
            let l = Letters::new(g.len(6.0) as u32);
            center(to, l, &n.to_string(), (0.0, g.at(8.0), g.0, g.at(14.0) - g.at(8.0)), c.sign);
        }
        Some(b @ (MouseButton::Back | MouseButton::Forward)) => {
            // the buttons for the thumb, and which of them
            let d = if b == MouseButton::Back { Dir::Left } else { Dir::Right };
            to.fill(&g.arrow((8.0, 11.0), 2.6, d), c.sign);
        }
        _ => to.fill(&Shape::Box { x: mid - line / 2.0, y: 0.0, w: line, h: split, r: 0.0 }, c.edge),
    }
}

/// The button held, and arrows to both sides.
fn drag(b: MouseButton, h: u32, g: &Grid, c: &Colors) -> Canvas {
    let mut to = Canvas::new(h, h);
    body(&mut to, Some(b), 4.0, 12.0, g, c);
    for (x, d) in [(1.8, Dir::Left), (14.2, Dir::Right)] {
        to.fill_rimmed(&g.arrow((x, 11.0), 1.9, d), c.sign, g.thin() * 0.8, c.face);
    }
    to
}

fn key(k: Key, label: &str, h: u32, g: &Grid, c: &Colors) -> Image {
    let edge = g.thin();
    // keys are thicker at the front
    let front = g.len(2.0);
    let symbol = matches!(
        k,
        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight | Key::Enter | Key::Space
    );
    let known = has_letters(label);
    let mut l = Letters::new(g.len(7.0) as u32);
    let inside = h as f32 - edge - front;
    if (inside as u32 + l.h) % 2 == 1 && h < 32 {
        l.h += 1;
    }
    let text = if known { l.width(label) } else { (label.chars().count() as u32) * g.len(6.0) as u32 };
    let w = match k {
        _ if !symbol => (text + 2 * (edge + g.len(2.0)) as u32).max(h),
        Key::Space => h * 2,
        Key::Enter => h + h / 4,
        _ => h,
    };
    let mut to = Canvas::new(w, h);
    let r = g.len(3.0);
    to.fill(&Shape::Box { x: 0.0, y: 0.0, w: w as f32, h: h as f32, r }, c.edge);
    let top = (edge, edge, w as f32 - 2.0 * edge, inside);
    to.fill(&Shape::Box { x: top.0, y: top.1, w: top.2, h: top.3, r: (r - edge).max(0.0) }, c.face);
    let (mx, my) = (w as f32 / 2.0, edge + inside / 2.0);
    let wide = g.len(1.4);
    let u = h as f32 / 16.0;
    match k {
        Key::Space => {
            let (x0, x1) = ((mx - 8.0 * u).round() + wide / 2.0, (mx + 8.0 * u).round() - wide / 2.0);
            let (y0, y1) = ((my).round() + wide / 2.0, (my + 3.0 * u).round() + wide / 2.0);
            for (a, b) in [((x0, y0), (x0, y1)), ((x0, y1), (x1, y1)), ((x1, y1), (x1, y0))] {
                to.fill(&Shape::Line { a, b, wide }, c.sign);
            }
        }
        Key::Enter => {
            let y = (my + 1.0 * u).round() + wide / 2.0;
            let x = (mx + 5.0 * u).round() - wide / 2.0;
            to.fill(&Shape::Line { a: (x, (my - 4.0 * u).round() + wide / 2.0), b: (x, y), wide }, c.sign);
            to.fill(&Shape::Line { a: (x, y), b: (mx - 3.0 * u, y), wide }, c.sign);
            to.fill(&g.arrow(((mx - 3.6 * u) / u, y / u), 2.4, Dir::Left), c.sign);
        }
        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight => {
            let d = match k {
                Key::ArrowUp => Dir::Up,
                Key::ArrowDown => Dir::Down,
                Key::ArrowLeft => Dir::Left,
                _ => Dir::Right,
            };
            let (dx, dy) = match d {
                Dir::Up => (0.0, -1.0),
                Dir::Down => (0.0, 1.0),
                Dir::Left => (-1.0, 0.0),
                Dir::Right => (1.0, 0.0),
            };
            let end = |k: f32| (mx + dx * k * u, my + dy * k * u);
            to.fill(&Shape::Line { a: end(-3.4), b: end(1.0), wide: g.len(2.0) }, c.sign);
            let tip = end(1.4);
            to.fill(&g.arrow((tip.0 / u, tip.1 / u), 3.0, d), c.sign);
        }
        _ if known => center(&mut to, l, label, top, c.sign),
        _ => {}
    }
    to.image()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        chord::DIRS,
        device::PAD_BUTTONS,
        key::KEYS,
        kind::PAD_KINDS,
    };

    /// Pixels that anyone sees are different, on a ground like grass.
    fn different(a: &Image, b: &Image) -> usize {
        if a.w != b.w {
            return usize::MAX;
        }
        let on = |p: &[u8]| {
            let a = p[3] as f32 / 255.0;
            [(p[0], 92.0), (p[1], 120.0), (p[2], 70.0)].map(|(c, g)| c as f32 * a + g * (1.0 - a))
        };
        let pairs = a.rgba.chunks(4).zip(b.rgba.chunks(4));
        pairs.filter(|(p, q)| on(p).iter().zip(on(q)).any(|(x, y)| (x - y).abs() > 80.0)).count()
    }

    fn all_different(icons: &[Icon], kind: PadKind, least: usize) {
        for theme in [Theme::Dark, Theme::Light] {
            let pictures: Vec<Image> = icons.iter().map(|i| render(i, kind, 16, theme)).collect();
            let mut alike = Vec::new();
            for a in 0..icons.len() {
                for b in 0..a {
                    let n = different(&pictures[a], &pictures[b]);
                    if n < least {
                        alike.push((n, &icons[a], &icons[b]));
                    }
                }
            }
            assert!(alike.is_empty(), "{kind:?} {theme:?}: {alike:?}");
        }
    }

    #[test]
    fn buttons_can_be_told_apart_at_16_pixels() {
        let mut others = vec![Icon::DPad, Icon::MouseMove];
        for s in [Stick::Left, Stick::Right] {
            others.push(Icon::Stick(s, None));
            others.extend(DIRS.map(|d| Icon::Stick(s, Some(d))));
        }
        for b in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
            others.extend([Icon::Mouse(b), Icon::Drag(b)]);
        }
        others.extend([MouseButton::Back, MouseButton::Forward, MouseButton::Other(6)].map(Icon::Mouse));
        others.extend(DIRS.map(Icon::Wheel));
        for kind in PAD_KINDS {
            let mut icons = PAD_BUTTONS.map(Icon::Pad).to_vec();
            icons.extend(others.clone());
            all_different(&icons, kind, 7);
        }
    }

    #[test]
    fn keys_can_be_told_apart_at_16_pixels() {
        let icons: Vec<Icon> = KEYS.iter().filter(|k| k.0.us_char().is_some()).map(|k| Icon::Key(k.0, k.2.into())).collect();
        assert!(icons.len() > 45);
        all_different(&icons, PadKind::Xbox, 3);
        let arrows = [Key::ArrowUp, Key::ArrowDown, Key::ArrowLeft, Key::ArrowRight];
        all_different(&arrows.map(|k| Icon::Key(k, String::new())), PadKind::Xbox, 12);
    }

    #[test]
    fn every_size_works() {
        for h in [0, 1, 11, 12, 13, 17, 19, 21, 27, 48, 100, 5000] {
            for b in PAD_BUTTONS {
                let i = render(&Icon::Pad(b), PadKind::SwitchPro, h, Theme::Dark);
                assert_eq!((i.w, i.h), (h.clamp(SMALLEST, LARGEST), h.clamp(SMALLEST, LARGEST)));
                assert_eq!(i.rgba.len(), (i.w * i.h * 4) as usize);
            }
            if h > 100 {
                break;
            }
            for (k, _, label) in KEYS {
                assert!(has_letters(label), "{label}");
                let i = render(&Icon::Key(k, label.into()), PadKind::Xbox, h, Theme::Light);
                assert!(i.w >= i.h, "{label}");
            }
        }
        // letters we do not have: an empty key of a fitting width
        let i = render(&Icon::Key(Key::KeyA, "ЖЖЖЖ".into()), PadKind::Xbox, 16, Theme::Dark);
        assert!(i.w > 16);
    }

    #[test]
    fn chords_become_rows() {
        let labels = Labels::default();
        let c = Chord::parse("Ctrl+Shift+KeyP").unwrap();
        let v = icons(&c, &labels, &|k| (k == Key::ControlLeft).then(|| "Strg".into()));
        assert_eq!(v[0], Icon::Key(Key::ControlLeft, "Strg".into()));
        assert_eq!(v.len(), 3);
        let row = render_row(&v, PadKind::Xbox, 16, Theme::Dark);
        let parts: u32 = v.iter().map(|i| render(i, PadKind::Xbox, 16, Theme::Dark).w).sum();
        assert_eq!((row.w, row.h), (parts + 16, 16));
        let c = Chord::parse("PadLeftTrigger+PadRightStickUp").unwrap();
        assert_eq!(icons(&c, &labels, &|_| None), [Icon::Pad(PadButton::LeftTrigger), Icon::Stick(Stick::Right, Some(Dir::Up))]);
    }
}

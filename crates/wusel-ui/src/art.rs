//! Pictures the toolkit makes itself: small signs and button pictures. And
//! what is known about those of the application.

use crate::{
    draw::Pic,
    node::{Sign, id},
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
const KEYS: [Action; 13] = [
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
];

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
                if let Some(c) = input.hint(seat, context, a) {
                    icons.insert((typing, n), icon::icons(&c, input.devices.labels(), &|_| None));
                }
            }
        }
        Some(HintSet { kind, icons })
    }

    fn get(&self, a: Action, typing: bool) -> Option<&Vec<Icon>> {
        let n = KEYS.iter().position(|k| *k == a)?;
        let mine = if typing { self.icons.get(&(true, n)) } else { None };
        mine.or_else(|| self.icons.get(&(false, n))).or_else(|| self.icons.get(&(true, n)))
    }
}

#[derive(Default)]
pub struct Art {
    /// Size of a picture and when it came.
    pub known: HashMap<Pic, (f32, f32, f64)>,
    /// Made here, not yet given to the renderer.
    pub fresh: Vec<(Pic, Image)>,
    /// Seen on a page but not there yet: once each.
    pub wanted: Vec<Pic>,
    pub asked: HashSet<Pic>,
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

    /// Ask for a picture that is not there.
    pub fn want(&mut self, pic: Pic) {
        if self.asked.insert(pic) {
            self.wanted.push(pic);
        }
    }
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
        Sign::Computer => {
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
    }
    c.image()
}

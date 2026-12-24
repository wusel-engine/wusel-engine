//! The ring of orders: what a finger or a controller has instead of Shift, Ctrl and Alt. It
//! opens around the place where units are to go; to one side of it lies each other order. Letting
//! go in the middle is the plain one.
//!
//! And the ways the selected units are on, as lines of dots over the ground. Both are the same in
//! all games that have such units; the names of the orders are the games' own.

use crate::draw::{Canvas, Color, Image, Shape};
use crate::feel::{Radial, Rect};

/// An order that needs a key besides the button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Order {
    /// Go there after the other places.
    Then,
    /// Go there without fighting on the way.
    March,
    Halt,
    /// Only the wounded ones stay selected.
    Wounded,
    /// There and back again.
    Patrol,
    /// Specialists: work there.
    Work,
    /// Specialists: go there and do nothing else.
    Walk,
}

/// So many sides has the ring; an order always lies on the same one.
const SIDES: usize = 5;

impl Order {
    /// Clockwise from the top.
    fn side(self) -> usize {
        match self {
            Order::Then => 0,
            Order::March | Order::Walk => 1,
            Order::Halt => 2,
            Order::Wounded => 3,
            Order::Patrol | Order::Work => 4,
        }
    }
}

/// Seconds until a held button of a controller opens the ring. Whoever lets go before that gives
/// the plain order.
pub const HOLD: f64 = 0.28;

/// An open ring. Places are pixels.
#[derive(Clone, Debug)]
pub struct Ring {
    /// Where the order goes to.
    pub at: (f32, f32),
    /// Where it is drawn: moved so far that all of it can be seen.
    pub middle: (f32, f32),
    /// From the middle to that of a button.
    pub reach: f32,
    orders: Vec<Order>,
    radial: Radial,
    /// The stick has been in the middle since the ring opened. Before that it still moved the
    /// pointer.
    rested: bool,
}

impl Ring {
    /// Around `at` in a view, with those orders that are possible now.
    pub fn new(at: (f32, f32), orders: Vec<Order>, view: Rect) -> Ring {
        let reach = (view.h * 0.14).clamp(48.0, 220.0);
        let whole = reach * (1.0 + BUTTON);
        let inside = |v: f32, from: f32, size: f32| match size > 2.0 * whole {
            true => v.clamp(from + whole, from + size - whole),
            false => from + size / 2.0,
        };
        let middle = (inside(at.0, view.x, view.w), inside(at.1, view.y, view.h));
        Ring { at, middle, reach, orders, radial: Radial::new(SIDES, 1), rested: false }
    }

    /// The finger is here now. It counts how far it has moved from where the ring opened, not
    /// from the middle of the picture, which may lie elsewhere at the edge of a view.
    pub fn finger(&mut self, x: f32, y: f32, now: f64) {
        let (dx, dy) = ((x - self.at.0) / self.reach, (y - self.at.1) / self.reach);
        if dx.hypot(dy) < 0.3 {
            // back in the middle: nobody needs time to think there
            self.radial = Radial::new(SIDES, 1);
        } else {
            self.radial.point(dx, dy, now);
        }
    }

    /// The stick is pushed this way, up to 1.
    pub fn stick(&mut self, x: f32, y: f32, now: f64) {
        self.rested |= x.hypot(y) < 0.3;
        if self.rested {
            self.radial.point(x, y, now);
        }
    }

    /// The order that letting go gives now; none: the plain one.
    pub fn chosen(&self) -> Option<Order> {
        let side = self.radial.chosen()?.1;
        self.orders.iter().copied().find(|o| o.side() == side)
    }

    /// The buttons: which order, where its middle is, and whether it is the chosen one.
    pub fn buttons(&self) -> impl Iterator<Item = (Order, (f32, f32), bool)> + '_ {
        let chosen = self.chosen();
        self.orders.iter().map(move |&o| {
            let turn = o.side() as f32 / SIDES as f32 * std::f32::consts::TAU;
            let at = (self.middle.0 + turn.sin() * self.reach, self.middle.1 - turn.cos() * self.reach);
            (o, at, chosen == Some(o))
        })
    }

    /// Width and height of a button's picture.
    pub fn button(&self) -> u32 {
        (self.reach * BUTTON * 2.0) as u32
    }
}

/// Radius of a button, of the ring's.
const BUTTON: f32 = 0.42;

const DARK: Color = [28, 24, 20];
const LIGHT: Color = [240, 232, 214];
const GOLD: Color = [236, 188, 72];

/// A round button of the ring, `size` pixels wide and high.
pub fn button(order: Order, size: u32, chosen: bool) -> Image {
    let mut c = Canvas::new(size, size);
    let s = size as f32;
    let (ground, ink) = if chosen { (GOLD, DARK) } else { (DARK, LIGHT) };
    let disc = Shape::Disc { at: (s / 2.0, s / 2.0), r: s / 2.0 - 1.0 };
    c.fill(&disc, ground);
    c.outline(&disc, (s / 22.0).max(1.0), if chosen { LIGHT } else { GOLD });
    // on a grid of 24 by 24
    let p = |x: f32, y: f32| (x * s / 24.0, y * s / 24.0);
    let line = |a: (f32, f32), b: (f32, f32), wide: f32| Shape::Line { a: p(a.0, a.1), b: p(b.0, b.1), wide: wide * s / 24.0 };
    let dot = |x: f32, y: f32, r: f32| Shape::Disc { at: p(x, y), r: r * s / 24.0 };
    let arrow = |tip: (f32, f32), way: f32| Shape::Poly(match way > 0.0 {
        true => vec![p(tip.0, tip.1), p(tip.0 - 4.0, tip.1 + 3.4), p(tip.0 - 4.0, tip.1 - 3.4)],
        false => vec![p(tip.0, tip.1), p(tip.0 + 4.0, tip.1 - 3.4), p(tip.0 + 4.0, tip.1 + 3.4)],
    });
    let shapes = match order {
        // a way with a stop on it, to a flag
        Order::Then => vec![
            dot(6.0, 17.5, 1.6),
            dot(9.6, 15.6, 0.9),
            dot(12.4, 14.6, 0.9),
            line((16.0, 17.5), (16.0, 6.0), 1.4),
            Shape::Poly(vec![p(15.6, 5.6), p(15.6, 11.4), p(9.4, 8.5)]),
        ],
        Order::March => vec![line((5.0, 12.0), (15.0, 12.0), 2.2), arrow((19.5, 12.0), 1.0), line((19.6, 7.6), (19.6, 16.4), 1.6)],
        Order::Walk => vec![line((5.5, 12.0), (15.0, 12.0), 2.2), arrow((19.5, 12.0), 1.0)],
        Order::Halt => vec![Shape::Box { x: p(7.5, 0.0).0, y: p(7.5, 0.0).0, w: p(9.0, 0.0).0, h: p(9.0, 0.0).0, r: s / 24.0 }],
        // a heart
        Order::Wounded => vec![
            dot(9.3, 9.8, 3.2),
            dot(14.7, 9.8, 3.2),
            Shape::Poly(vec![p(6.6, 11.6), p(12.0, 9.0), p(17.4, 11.6), p(12.0, 18.0)]),
        ],
        Order::Patrol => vec![
            line((6.0, 9.0), (14.0, 9.0), 2.0),
            arrow((18.5, 9.0), 1.0),
            line((10.0, 15.0), (18.0, 15.0), 2.0),
            arrow((5.5, 15.0), -1.0),
        ],
        // a hammer
        Order::Work => vec![
            line((7.0, 18.0), (14.2, 9.2), 1.9),
            Shape::Poly(vec![p(11.0, 6.6), p(13.4, 4.4), p(19.4, 9.6), p(17.0, 12.0)]),
        ],
    };
    for s in &shapes {
        c.fill(s, ink);
    }
    c.image()
}

/// How units are on their way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Going {
    /// They fight whom they meet,
    Open,
    /// or look at nobody.
    March,
    /// Back and forth between the first and the second place.
    Patrol,
}

impl Going {
    pub fn color(self) -> Color {
        match self {
            Going::Open => [255, 246, 214],
            Going::March => [130, 212, 255],
            Going::Patrol => [255, 200, 70],
        }
    }
}

/// The way of a unit, or of several that go the same one, in points of the map.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub from: (i32, i32),
    /// One place after the other. Of a patrol: both ends.
    pub ways: Vec<(i32, i32)>,
    pub going: Going,
}

/// Points between units, or between their places, that still count as one group. Everybody in a
/// group gets a place of their own around the one that was pointed at.
const TOGETHER: i32 = 14;
/// More lines than this only confuse.
const MOST: usize = 24;

/// One route for each group instead of one for each unit.
pub fn groups(all: impl IntoIterator<Item = Route>) -> Vec<Route> {
    let near = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs()) <= TOGETHER;
    let mut out: Vec<(Route, Route, i32)> = Vec::new();
    for r in all.into_iter().filter(|r| !r.ways.is_empty()) {
        let same = |g: &&mut (Route, Route, i32)| {
            let first = &g.0;
            first.going == r.going
                && first.ways.len() == r.ways.len()
                && near(first.from, r.from)
                && first.ways.iter().zip(&r.ways).all(|(a, b)| near(*a, *b))
        };
        if let Some((_, sum, n)) = out.iter_mut().find(same) {
            let add = |a: &mut (i32, i32), b: (i32, i32)| *a = (a.0 + b.0, a.1 + b.1);
            add(&mut sum.from, r.from);
            sum.ways.iter_mut().zip(&r.ways).for_each(|(a, b)| add(a, *b));
            *n += 1;
        } else if out.len() < MOST {
            out.push((r.clone(), r, 1));
        }
    }
    let middle = |(_, sum, n): (Route, Route, i32)| {
        let of = |p: (i32, i32)| (p.0 / n, p.1 / n);
        Route { from: of(sum.from), ways: sum.ways.into_iter().map(of).collect(), ..sum }
    };
    out.into_iter().map(middle).collect()
}

/// The lines of a route: from where to where. The way to a patrol is not one, it is over soon.
pub fn lines(r: &Route) -> Vec<((i32, i32), (i32, i32))> {
    let from = (r.going != Going::Patrol).then_some(r.from);
    let all: Vec<(i32, i32)> = from.into_iter().chain(r.ways.iter().copied()).collect();
    all.windows(2).map(|w| (w[0], w[1])).collect()
}

/// Dots along a line on the screen that move on with time; `step`: pixels between two.
pub fn dots(from: (f32, f32), to: (f32, f32), step: f32, clock: f64) -> impl Iterator<Item = (f32, f32)> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let long = dx.hypot(dy);
    let first = (clock * 1.4).fract() as f32 * step;
    // (a line that leads far out of the view does not become a thousand dots)
    let count = if long.is_finite() { ((long - first) / step).ceil().clamp(0.0, 400.0) as usize } else { 0 };
    (0..count).map(move |n| {
        let t = (first + n as f32 * step) / long;
        (from.0 + dx * t, from.1 + dy * t)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Order; 5] = [Order::Then, Order::March, Order::Halt, Order::Wounded, Order::Patrol];
    const VIEW: Rect = Rect { x: 0.0, y: 0.0, w: 1920.0, h: 1080.0 };

    #[test]
    fn each_side_is_an_order() {
        let mut r = Ring::new((900.0, 500.0), ALL.to_vec(), VIEW);
        assert_eq!(r.chosen(), None);
        let places: Vec<_> = r.buttons().map(|b| (b.0, b.1)).collect();
        for (order, (x, y)) in places {
            r.finger(900.0, 500.0, 0.0);
            assert_eq!(r.chosen(), None, "the middle is the plain order");
            r.finger(x, y, 0.0);
            assert_eq!(r.chosen(), Some(order));
        }
    }

    #[test]
    fn what_is_not_possible_cannot_be_chosen() {
        let mut r = Ring::new((900.0, 500.0), vec![Order::Then, Order::Halt], VIEW);
        r.finger(900.0 - r.reach, 500.0 - 20.0, 0.0);
        assert_eq!(r.chosen(), None);
        r.finger(900.0, 500.0 - r.reach, 0.0);
        assert_eq!(r.chosen(), Some(Order::Then));
    }

    /// Moving the pointer and pressing the button at once is no choice.
    #[test]
    fn the_stick_begins_in_the_middle() {
        let mut r = Ring::new((900.0, 500.0), ALL.to_vec(), VIEW);
        r.stick(0.0, -1.0, 0.0);
        assert_eq!(r.chosen(), None);
        r.stick(0.0, 0.0, 0.1);
        r.stick(0.0, -1.0, 0.2);
        assert_eq!(r.chosen(), Some(Order::Then));
        // both thumbs let go: the choice stays for a moment
        r.stick(0.0, 0.0, 0.3);
        assert_eq!(r.chosen(), Some(Order::Then));
        r.stick(0.0, 0.0, 0.7);
        assert_eq!(r.chosen(), None);
    }

    #[test]
    fn all_of_it_can_be_seen_at_the_edge() {
        for at in [(3.0, 2.0), (1919.0, 1079.0), (0.0, 600.0)] {
            let mut r = Ring::new(at, ALL.to_vec(), VIEW);
            let half = r.button() as f32 / 2.0;
            for (_, (x, y), _) in r.buttons() {
                assert!(x >= half - 1.0 && y >= half - 1.0 && x <= VIEW.w - half + 1.0 && y <= VIEW.h - half + 1.0, "{at:?}: {x} {y}");
            }
            assert_eq!(r.at, at);
            r.finger(at.0, at.1 + r.reach, 0.0);
            assert_ne!(r.chosen(), Some(Order::Then));
        }
    }

    #[test]
    fn groups_become_one_route() {
        let unit = |n: i32, to: (i32, i32), going| Route { from: (10 + n % 4, 10 + n / 4), ways: vec![(to.0 + n % 4, to.1 + n / 4)], going };
        let all = (0..16).map(|n| unit(n, (100, 60), Going::Open)).chain((0..16).map(|n| unit(n, (20, 90), Going::March)));
        let got = groups(all);
        assert_eq!(got.len(), 2);
        assert_eq!((got[0].from, got[0].ways[0]), ((11, 11), (101, 61)));
        assert_eq!(got[1].going, Going::March);
        assert_eq!(groups((0..90).map(|n| unit(0, (n * 40, 0), Going::Open))).len(), MOST);
        assert!(groups([Route { from: (0, 0), ways: vec![], going: Going::Open }]).is_empty());
    }

    #[test]
    fn dots_lie_on_the_line() {
        for clock in [0.0, 0.3, 77.7] {
            let all: Vec<_> = dots((0.0, 0.0), (100.0, 50.0), 10.0, clock).collect();
            assert!((10..=12).contains(&all.len()), "{}", all.len());
            assert!(all.iter().all(|p| (p.0 - 2.0 * p.1).abs() < 0.01 && p.0 >= 0.0 && p.0 <= 100.0));
        }
        assert_eq!(dots((5.0, 5.0), (5.0, 5.0), 10.0, 0.0).count(), 0);
        assert!(dots((0.0, 0.0), (1e9, 0.0), 10.0, 0.0).count() <= 400);
    }

    #[test]
    fn buttons_differ() {
        let all: Vec<Image> = ALL.into_iter().chain([Order::Work, Order::Walk]).map(|o| button(o, 48, false)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|b| b.rgba != a.rgba));
            assert_eq!(a.rgba[3], 0, "round");
        }
    }
}

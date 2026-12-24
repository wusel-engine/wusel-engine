// SPDX-License-Identifier: GPL-3.0-or-later

//! The numbers of all players in the course of the match, as curves or as shares of the whole.
//! Axes and letters are those of the original's chart of what was made; its labels stand at the
//! left here, for there are many curves behind them.

use crate::{
    game::{Color, Course, Line},
    geom::{Rect, rect},
    look::{Font, Look, Size},
    pages::system::readable,
    paint::{Align, GOLD, Painter, WHITE},
};

/// The step for a scale up to `high` with at most `parts` parts: 1, 2 or 5 with zeros.
fn step(high: u32, parts: u32) -> u32 {
    let all = (0..9).flat_map(|zeros| [1, 2, 5].map(|n| n * 10u32.pow(zeros)));
    all.into_iter().find(|s| high.div_ceil(*s) <= parts).unwrap_or(high)
}

/// Seconds from the left of the curves to their right.
pub fn length(c: &Course) -> u32 {
    c.lines.iter().flat_map(|l| &l.points).map(|p| p.0).max().unwrap_or(0).max(60)
}

/// The number at a time, in a straight line between two points.
fn value_at(points: &[(u32, u32)], time: u32) -> f64 {
    match (points.iter().position(|p| p.0 >= time), points.last()) {
        (Some(0), _) => points[0].1.into(),
        (Some(n), _) => {
            let (a, b) = (points[n - 1], points[n]);
            let part = f64::from(time - a.0) / f64::from((b.0 - a.0).max(1));
            f64::from(a.1) + (f64::from(b.1) - f64::from(a.1)) * part
        }
        (None, last) => last.map_or(0.0, |p| p.1.into()),
    }
}

/// What each player has at a time, as it stands beside the names.
pub fn values(c: &Course, time: u32) -> Vec<String> {
    let all: Vec<f64> = c.lines.iter().map(|l| value_at(&l.points, time)).collect();
    let whole = all.iter().sum::<f64>().max(1.0);
    all.into_iter().map(|v| if c.shares { format!("{:.0}%", 100.0 * v / whole) } else { format!("{v:.0}") }).collect()
}

/// The largest number of the scale, and its parts.
fn scale(c: &Course) -> (u32, u32) {
    if c.shares {
        return (100, 25);
    }
    let most = c.lines.iter().flat_map(|l| &l.points).map(|p| p.1).max().unwrap_or(0).max(4);
    let step = step(most, 5);
    (most.div_ceil(step) * step, step)
}

fn unit(c: &Course, n: u32) -> String {
    if c.shares { format!("{n}%") } else { n.to_string() }
}

/// Where the curves lie in the item; the rest is for the labels.
fn grid(look: &Look, size: Size, at: Rect, c: &Course) -> Rect {
    let line = look.height(Font::Small, size);
    let left = look.width(Font::Small, size, &unit(c, scale(c).0)) + 8;
    rect(at.x + left, at.y + line / 2 + 1, (at.w - left - 6).max(1), (at.h - line * 3 / 2 - 7).max(1))
}

/// The second of the match below a pointer.
pub fn moment(look: &Look, size: Size, at: Rect, c: &Course, x: i32) -> u32 {
    let g = grid(look, size, at, c);
    ((x - g.x).clamp(0, g.w) as u64 * u64::from(length(c)) / g.w as u64) as u32
}

/// Hours and minutes.
fn clock(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

pub fn draw(p: &mut Painter, at: Rect, c: &Course, moment: Option<u32>) {
    let (line, g) = (p.look.height(Font::Small, p.size), grid(p.look, p.size, at, c));
    let ((top, step), long) = (scale(c), length(c));
    let white = [255; 4];
    let x_of = |time: u32| g.x + (u64::from(time.min(long)) * g.w as u64 / u64::from(long)) as i32;
    let y_of = |v: f64| g.bottom() - (v.min(top.into()) * f64::from(g.h) / f64::from(top)) as i32;
    p.fill(g, [0, 0, 0, 90]);
    if c.shares {
        shares(p, g, c, long);
    }
    for n in (0..=top).step_by(step as usize) {
        let y = y_of(n.into());
        for x in (g.x..g.right()).step_by(3).filter(|_| n > 0) {
            p.fill(rect(x, y, 1, 1), [WHITE[0], WHITE[1], WHITE[2], 255]);
        }
        p.fill(rect(g.x - 2, y, 5, 1), white);
        p.text(Font::Small, &unit(c, n), g.x - 5, y - line / 2, Align::Right, WHITE);
    }
    p.fill(rect(g.x, g.y, 1, g.h), white);
    p.fill(rect(g.x, g.bottom(), g.w + 1, 1), white);
    let room = (g.w / (p.look.width(Font::Small, p.size, "00:00") + 12)).max(1) as u32;
    const TIMES: [u32; 10] = [1, 2, 5, 10, 15, 30, 60, 120, 300, 600];
    let each = TIMES.into_iter().find(|t| long / 60 / t < room).unwrap_or(long / 60 / room + 1);
    for minutes in (0..=long / 60).step_by(each as usize) {
        let x = x_of(minutes * 60);
        p.fill(rect(x, g.bottom(), 1, 4), white);
        let text = clock(minutes);
        let half = p.look.width(Font::Small, p.size, &text) / 2 + 1;
        p.text(Font::Small, &text, x.min(at.right() - half), g.bottom() + 5, Align::Center, WHITE);
    }
    if !c.shares {
        // (the first one lies above the others)
        for l in c.lines.iter().rev() {
            curve(p, l, &x_of, &y_of);
        }
    }
    if let Some(time) = moment.map(|t| t.min(long)) {
        p.fill(rect(x_of(time), g.y, 1, g.h), [GOLD[0], GOLD[1], GOLD[2], 255]);
        for l in c.lines.iter().rev().filter(|_| !c.shares) {
            let (x, y) = (x_of(time), y_of(value_at(&l.points, time)));
            p.fill(rect(x - 3, y - 3, 7, 7), [0, 0, 0, 255]);
            let [r, g, b] = readable(l.color);
            p.fill(rect(x - 2, y - 2, 5, 5), [r, g, b, 255]);
        }
    }
}

/// With a shadow, like the letters.
fn curve(p: &mut Painter, l: &Line, x_of: &dyn Fn(u32) -> i32, y_of: &dyn Fn(f64) -> i32) {
    let places: Vec<(i32, i32)> = l.points.iter().map(|q| (x_of(q.0), y_of(q.1.into()))).collect();
    let mut all = |by: i32, color: Color| {
        for pair in places.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|(x, y)| (x + by, y + by));
            p.line(a, b, color);
        }
    };
    all(1, [0; 3]);
    all(0, readable(l.color));
}

/// Everybody's share, one above the other.
fn shares(p: &mut Painter, g: Rect, c: &Course, long: u32) {
    const WIDE: i32 = 2;
    for x in (0..g.w).step_by(WIDE as usize) {
        let time = (x as u64 * u64::from(long) / g.w as u64) as u32;
        let all: Vec<f64> = c.lines.iter().map(|l| value_at(&l.points, time)).collect();
        let whole = all.iter().sum::<f64>().max(1.0);
        let mut below = 0.0;
        for (l, v) in c.lines.iter().zip(all) {
            let up = |v: f64| (v * f64::from(g.h) / whole).round() as i32;
            let (from, to) = (up(below), up(below + v));
            below += v;
            let [r, gr, b] = l.color;
            p.fill(rect(g.x + x, g.bottom() - to, WIDE.min(g.w - x), to - from), [r, gr, b, 255]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn course(shares: bool, lines: &[&[(u32, u32)]]) -> Course {
        let line = |points: &&[(u32, u32)]| Line { points: points.to_vec(), ..Line::default() };
        Course { name: String::new(), shares, lines: lines.iter().map(line).collect() }
    }

    #[test]
    fn numbers_at_a_time() {
        let c = course(false, &[&[(0, 0), (60, 10), (120, 40)], &[(0, 30), (120, 30)]]);
        assert_eq!(length(&c), 120);
        assert_eq!([0, 30, 60, 90, 120, 999].map(|t| values(&c, t).join(" ")), ["0 30", "5 30", "10 30", "25 30", "40 30", "40 30"]);
        let c = Course { shares: true, ..c };
        assert_eq!(values(&c, 60), ["25%", "75%"]);
        assert_eq!(values(&course(true, &[&[], &[(0, 0)]]), 7), ["0%", "0%"]);
    }

    #[test]
    fn scales_are_round() {
        assert_eq!([4, 7, 23, 99, 101, 12_345].map(|n| scale(&course(false, &[&[(0, n)]]))), [(4, 1), (8, 2), (25, 5), (100, 20), (150, 50), (15_000, 5_000)]);
        assert_eq!(scale(&course(false, &[&[(0, u32::MAX)]])).0, u32::MAX);
    }

    #[test]
    fn the_pointer_finds_the_time() {
        let look = Look::plain();
        let (at, c) = (rect(10, 5, 300, 120), course(false, &[&[(0, 0), (600, 80)]]));
        let g = grid(&look, Size::Medium, at, &c);
        let of = |x| moment(&look, Size::Medium, at, &c, x);
        assert_eq!((of(0), of(g.x), of(g.right()), of(900)), (0, 0, 600, 600));
        assert!((295..=305).contains(&of(g.center().0)));
    }

    #[test]
    fn anything_can_be_drawn_and_stays_inside() {
        let look = Look::plain();
        let many: Vec<(u32, u32)> = (0..700).map(|m| (m * 60, m * m % 977)).collect();
        let all = [course(false, &[]), course(false, &[&[(5, 3)]]), course(false, &[&many, &many[..9]]), course(true, &[&many, &[], &many[..40]])];
        for c in all {
            for at in [rect(20, 20, 60, 50), rect(20, 20, 500, 300)] {
                let mut p = Painter::new(&look, Size::Medium);
                draw(&mut p, at, &c, Some(1234));
                let inside = |d: &crate::paint::Draw| match d {
                    crate::paint::Draw::Quad { to, .. } => at.inset(-4).holds(*to),
                    _ => true,
                };
                assert!(p.out.iter().all(inside), "{at:?}");
            }
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What a lesson ([`crate::ClientInfo::lesson`]) has to do with the screen: what somebody has looked
//! at so far, and an arrow at the place it speaks of.

use crate::names;
use crate::seat::{Around, Place};
use crate::solid::Seen;
use crate::table::Table;
use wusel_s2::State;
use wusel_ui_s2::geom::rect;
use wusel_ui_s2::paint::Painter;
use wusel_ui_s2::window::Window;

/// Where a view is and how near it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outlook {
    center: [f32; 2],
    zoom: f32,
}

/// What of the screen a lesson can ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Looked {
    /// The view is somewhere else than it was.
    pub moved: bool,
    /// It shows more or less of the land than it did.
    pub zoomed: bool,
    /// The map of the whole land is open.
    pub map: bool,
    /// The window of their headquarters is open.
    pub store: bool,
    /// The places for buildings are marked.
    pub aid: bool,
}

impl Table {
    pub fn outlook(&self, seat: usize) -> Option<Outlook> {
        self.places().get(seat).map(|p| Outlook { center: p.eye.center, zoom: p.eye.zoom })
    }

    /// What a seat looks at now; `first`: how it began.
    pub fn looked(&self, state: &State, seat: usize, first: Outlook) -> Looked {
        /// Less than that, in pixels of the land, is nothing but a trembling hand.
        const FAR: f32 = 120.0;
        let Some(place) = self.places().get(seat) else { return Looked::default() };
        let windows = place.ui.windows();
        let home = place.seat.player.and_then(|p| state.players.get(usize::from(p))?.hq);
        let eye = &place.eye;
        Looked {
            moved: (eye.center[0] - first.center[0]).hypot(eye.center[1] - first.center[1]) > FAR,
            zoomed: !(0.95..1.05).contains(&(eye.zoom / first.zoom)),
            map: windows.contains(&Window::Map),
            store: home.is_some_and(|at| windows.contains(&Window::House(names::point(at)))),
            aid: place.shows_places(self.shared()),
        }
    }
}

const COLOR: [u8; 4] = [80, 220, 255, 255];
const BORDER: [u8; 4] = [0, 0, 0, 190];
/// How long the arrow is, and half of its width.
const LONG: f32 = 17.0;
const HALF: f32 = 11.0;
/// It stays so far away from the edges of the view; at the lower one is the bar.
const ASIDE: f32 = 14.0;
const BELOW: f32 = 74.0;

/// The arrow at the place the lesson speaks of, or at the edge on the way there, below the windows.
pub(crate) fn sign(place: &Place, a: Around, seen: &Seen, p: &mut Painter) {
    let lesson = a.shared.client.lesson.as_ref().filter(|_| place.seat.player.is_some());
    let Some(at) = lesson.and_then(|l| l.at).and_then(|at| seen.spot((at.x, at.y))) else { return };
    let at = at.map(|v| v / place.ui.scale() as f32);
    let (w, h) = place.ui.size();
    let view = [ASIDE, ASIDE, w as f32 - ASIDE, h as f32 - BELOW];
    let swing = (a.shared.clock * 4.0).sin() as f32 * 3.0;
    let (tip, way) = match to_edge(at, view) {
        // (beside the place, not on it)
        None => ([at[0], at[1] - 10.0 + swing], [0.0, 1.0]),
        Some((tip, way)) => ([0, 1].map(|i| tip[i] + way[i] * swing), way),
    };
    arrow(tip, way, 2.5, BORDER, p);
    arrow(tip, way, 0.0, COLOR, p);
}

/// For a place outside of `x0, y0, x1, y1`: the point at the edge on the way there from the middle,
/// and that way (of length 1).
fn to_edge([x, y]: [f32; 2], [x0, y0, x1, y1]: [f32; 4]) -> Option<([f32; 2], [f32; 2])> {
    if (x0..x1).contains(&x) && (y0..y1).contains(&y) || x1 <= x0 || y1 <= y0 {
        return None;
    }
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (dx, dy) = (x - mx, y - my);
    let part = ((x1 - mx) / dx.abs()).min((y1 - my) / dy.abs());
    let far = dx.hypot(dy);
    Some(([mx + dx * part, my + dy * part], [dx / far, dy / far]))
}

/// An arrow head that points along `way` with its tip at `tip`, larger on all sides by `more`.
fn arrow(tip: [f32; 2], way: [f32; 2], more: f32, color: [u8; 4], p: &mut Painter) {
    let (ahead, back, half) = (more * 1.8, LONG + more, HALF + more * 1.8);
    let corner = |along: f32, aside: f32| [tip[0] + way[0] * along - way[1] * aside, tip[1] + way[1] * along + way[0] * aside];
    let corners = [corner(ahead, 0.0), corner(-back, half), corner(-back, -half)];
    for (y, x0, x1) in rows(corners) {
        p.fill(rect(x0, y, x1 - x0, 1), color);
    }
}

/// The rows of pixels in a triangle: how low, and from where to where.
fn rows(corners: [[f32; 2]; 3]) -> Vec<(i32, i32, i32)> {
    let high = corners.iter().map(|c| c[1]).fold(f32::MAX, f32::min).floor() as i32;
    let low = corners.iter().map(|c| c[1]).fold(f32::MIN, f32::max).ceil() as i32;
    let row = |y: i32| {
        let middle = y as f32 + 0.5;
        let (mut x0, mut x1) = (f32::MAX, f32::MIN);
        for (a, b) in [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (corners[a], corners[b])) {
            if (a[1] <= middle) != (b[1] <= middle) {
                let x = a[0] + (b[0] - a[0]) * (middle - a[1]) / (b[1] - a[1]);
                (x0, x1) = (x0.min(x), x1.max(x));
            }
        }
        let (x0, x1) = (x0.round() as i32, x1.round() as i32);
        (x0 < x1).then_some((y, x0, x1))
    };
    (high..low).filter_map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_is_at_the_place_or_at_the_edge() {
        let view = [10.0, 10.0, 110.0, 60.0];
        assert_eq!(to_edge([50.0, 30.0], view), None);
        // far to the right: on the edge, as high as the middle
        assert_eq!(to_edge([1060.0, 35.0], view), Some(([110.0, 35.0], [1.0, 0.0])));
        assert_eq!(to_edge([60.0, -500.0], view), Some(([60.0, 10.0], [0.0, -1.0])));
        // a view that is too small for an edge
        assert_eq!(to_edge([60.0, -500.0], [10.0, 10.0, 5.0, 60.0]), None);
    }

    #[test]
    fn a_triangle_in_rows() {
        // its tip below
        let all = rows([[20.0, 10.0], [0.0, 0.0], [40.0, 0.0]]);
        assert_eq!(all.len(), 10);
        assert!(all.windows(2).all(|two| two[0].2 - two[0].1 > two[1].2 - two[1].1));
        assert!(all.iter().all(|&(y, x0, x1)| (0..10).contains(&y) && x0 + x1 == 40));
        // one without any size
        assert!(rows([[3.0, 3.0]; 3]).is_empty());
    }
}

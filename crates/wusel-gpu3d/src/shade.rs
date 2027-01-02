// SPDX-License-Identifier: GPL-3.0-or-later

//! The world as the sun sees it: what it does not see lies in the shade.

use crate::View;
use crate::camera::Edges;
use crate::math::{Matrix, Vec3, add, cross, dot, sub, times, unit};

/// A fine one for what is close, a coarse one for the rest.
pub const LAYERS: usize = 2;

/// Radii between the middle and the highest thing that still throws a shadow in.
const HIGH: f32 = 8.0;

/// Radii from the middle of a thing to where its shadow ends, on ground that falls away behind it.
const LONG: f32 = 5.0;

/// One picture of the sun.
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// From the world to it
    pub(crate) matrix: Matrix,
    /// Size of its pixels in the world
    pub(crate) pixel: f32,
    /// Has it to be painted for the next picture?
    pub(crate) new: bool,
    /// The ball that is lit there
    pub(crate) middle: Vec3,
    radius: f32,
    /// On it to the right and up, and to the sun
    ways: [Vec3; 3],
    /// The picture of the viewer, if it is painted for that one alone
    edges: Option<Edges>,
}

impl Sun {
    /// `side`: pixels of the picture, each way.
    fn new((middle, radius): (Vec3, f32), to: Vec3, side: u32) -> Sun {
        let right = unit(cross(if to[1].abs() < 0.99 { [0.0, 1.0, 0.0] } else { [0.0, 0.0, 1.0] }, to));
        let up = cross(to, right);
        // Whole pixels only, or edges would crawl while the camera moves
        let pixel = 2.0 * radius / side as f32;
        let whole = |along: Vec3| (dot(middle, along) / pixel).round() * pixel;
        let column = |i: usize| {
            [right[i] / radius, up[i] / radius, -to[i] / (2.0 * HIGH * radius), 0.0]
        };
        let deep = 0.5 + dot(middle, to) / (2.0 * HIGH * radius);
        let last = [-whole(right) / radius, -whole(up) / radius, deep, 1.0];
        let matrix = Matrix([column(0), column(1), column(2), last]);
        Sun { matrix, pixel, new: true, middle, radius, ways: [right, up, to], edges: None }
    }

    /// The three ways of [`Sun::hits`], and between where on them, from its middle, something may be.
    pub(crate) fn room(&self) -> [(Vec3, [f32; 2]); 3] {
        let [right, up, to] = self.ways;
        let wide = [-self.radius, self.radius];
        [(right, wide), (up, wide), (to, [-HIGH * self.radius, f32::MAX])]
    }

    /// Could anything of a ball throw a shadow into what is lit here?
    pub(crate) fn hits(&self, middle: Vec3, radius: f32) -> bool {
        let way = sub(middle, self.middle);
        let [x, y, high] = self.ways.map(|w| dot(way, w));
        let room = self.radius + radius;
        // (what is below the ball is as well in the shade of what is above it)
        x.abs() < room
            && y.abs() < room
            && high > -HIGH * self.radius - radius
            && self.edges.is_none_or(|edges| edges.pass(middle, radius, times(self.ways[2], -LONG * radius)))
    }
}

/// The pictures of the sun for one of the viewer.
#[derive(Clone, Copy, Debug)]
pub struct Suns {
    pub(crate) all: [Sun; LAYERS],
    pub(crate) to: Vec3,
}

/// The coarse picture shows so much more than is needed, and so stays good for a while.
const MORE: f32 = 0.15;
/// So much of its radius the fine one may be away from where it should be, and so much smaller or larger, to be used once more.
const OFF: f32 = 0.08;

impl Suns {
    /// `reach`: how far from an eye in the world shadows are drawn; `side`: pixels of a picture. `last`: both as they were
    /// painted last, if they may be used once more: the coarse one if what it shows is still the same, the fine one
    /// if nobody will see that it is a picture behind. `wide`: are there two of them? Otherwise the fine one is larger
    /// and shadows end with it.
    pub(crate) fn new(view: &View, to: Vec3, (reach, side): (f32, u32), wide: bool, last: [Option<Sun>; LAYERS]) -> Suns {
        let to = unit(to);
        let fine = |(there, radius): (Vec3, f32)| {
            let off = |sun: &Sun| dot(sub(sun.middle, there), sub(sun.middle, there)).sqrt().max((sun.radius - radius).abs());
            match last[0].filter(|sun| sun.ways[2] == to && off(sun) < radius * OFF) {
                Some(sun) => Sun { new: false, ..sun },
                None => Sun { edges: Some(view.edges()), ..Sun::new((there, radius), to, side) },
            }
        };
        let alone = |ball| {
            let one = fine(ball);
            Suns { all: [one, Sun { new: false, ..one }], to }
        };
        if let Some(ball) = view.ground {
            // A view from far above needs only one
            return alone(ball);
        }
        let middle = |radius: f32| {
            let [x, y, z, _] = view.eye;
            let [ahead, ..] = view.rays;
            let level = unit([ahead[0], 0.0, ahead[2]]);
            // Down where it looks, but not further than the ball is large
            let way = add(times(level, 1.0 - ahead[1].abs()), [0.0, ahead[1].min(0.0), 0.0]);
            add([x, y, z], times(way, radius * 0.8))
        };
        let (part, least) = if wide { (0.75, reach / 6.0) } else { (1.1, reach / 4.0) };
        let near = if view.focus > 0.0 {
            // Around what one looks at, and rather behind it: there is more to be seen
            let radius = (view.focus * part).clamp(least, reach);
            let [ahead, ..] = view.rays;
            let level = unit([ahead[0], 0.0, ahead[2]]);
            let there = add([view.eye[0], view.eye[1], view.eye[2]], times(ahead, view.focus));
            (add(there, times(level, 0.6 * view.focus * (1.0 - ahead[1].abs()))), radius)
        } else {
            (middle(least), least)
        };
        if !wide {
            return alone(near);
        }
        let wanted = middle(reach);
        let good = last[1].filter(|sun| {
            let off = sub(sun.middle, wanted);
            sun.ways[2] == to && sun.radius == reach * (1.0 + MORE) && dot(off, off).sqrt() < reach * MORE
        });
        let far = match good {
            Some(sun) => Sun { new: false, ..sun },
            None => Sun::new((wanted, reach * (1.0 + MORE)), to, side),
        };
        Suns { all: [fine(near), far], to }
    }

    /// Nobody asks for their pictures, so that none has to be painted.
    pub(crate) fn none(self) -> Suns {
        Suns { all: self.all.map(|sun| Sun { new: false, ..sun }), ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Eye;

    #[test]
    fn the_sun_sees_the_upper_thing_first() {
        let to = unit([0.3, 0.8, 0.5]);
        for at in [[0.0; 3], [40.0, 3.0, -900.0]] {
            let matrix = Sun::new((at, 10.0), to, 2048).matrix;
            let (low, high) = (matrix.point(at), matrix.point(add(at, times(to, 30.0))));
            assert!(high[2] < low[2] && high[2] > 0.0 && low[2] < 1.0);
            assert!(low[..2].iter().zip(&high[..2]).all(|(a, b)| (a - b).abs() < 1e-3));
            assert!(low[..2].iter().all(|a| a.abs() < 1e-3));
        }
    }

    #[test]
    fn close_things_are_in_the_fine_picture() {
        let eye = Eye { place: [5.0, 2.0, 5.0], turn: 2.0, tilt: -0.1, angle: 1.0 };
        let [fine, coarse] = Suns::new(&eye.view(1.5), [1.0, 1.0, 0.0], (120.0, 2048), true, [None; 2]).all;
        assert!(fine.pixel < coarse.pixel && coarse.new);
        let mut there = eye;
        there.fly(10.0, 0.0, 0.0);
        for sun in [fine, coarse] {
            assert!(sun.matrix.point(there.place)[..2].iter().all(|a| a.abs() < 1.0));
        }
    }

    #[test]
    fn the_coarse_picture_stays_for_a_while() {
        let mut eye = Eye { place: [5.0, 2.0, 5.0], turn: 2.0, tilt: -0.1, angle: 1.0 };
        let suns = |eye: Eye, last| Suns::new(&eye.view(1.5), [1.0, 1.0, 0.0], (120.0, 2048), true, [None, last]).all[1];
        let first = suns(eye, None);
        eye.fly(10.0, 0.0, 0.0);
        let same = suns(eye, Some(first));
        assert!(!same.new && same.matrix == first.matrix);
        eye.fly(10.0, 0.0, 0.0);
        assert!(suns(eye, Some(same)).new);
    }

    #[test]
    fn the_fine_picture_is_good_for_another_one_close_by() {
        for (far, reach) in [(73.0, 170.0), (400.0, 170.0)] {
            let suns = |turn, far, last| {
                let view = Eye::around([0.0; 3], far, turn, -0.616, 0.75).view(1.6).focusing(far);
                Suns::new(&view, [-0.55, 0.72, 0.42], (reach, 1024), true, [last, None]).all[0]
            };
            let first = suns(0.4, far, None);
            let same = suns(0.42, far * 1.01, Some(first));
            assert!(first.new && !same.new && same.matrix == first.matrix);
            assert!(suns(0.42, far * 1.01, None).new && suns(2.4, far, Some(first)).new);
        }
    }

    #[test]
    fn one_picture_alone_shows_more() {
        for focus in [0.0, 73.0] {
            let view = Eye::around([0.0; 3], 73.0, 0.4, -0.616, 0.75).view(1.6).focusing(focus);
            let suns = |wide| Suns::new(&view, [-0.55, 0.72, 0.42], (170.0, 1024), wide, [None; 2]).all;
            let ([one, other], [fine, coarse]) = (suns(false), suns(true));
            assert!(one.new && !other.new && other.matrix == one.matrix);
            assert!(fine.pixel < one.pixel && one.pixel < coarse.pixel);
        }
    }

    #[test]
    fn without_shadows_nothing_is_painted() {
        for (focus, wide) in [(0.0, true), (73.0, true), (73.0, false)] {
            let view = Eye::around([0.0; 3], 73.0, 0.4, -0.616, 0.75).view(1.6).focusing(focus);
            let suns = Suns::new(&view, [-0.55, 0.72, 0.42], (170.0, 16), wide, [None; 2]).none();
            assert!(suns.all.iter().all(|sun| !sun.new));
        }
    }

    #[test]
    fn what_throws_shadows_in() {
        let sun = Sun::new(([0.0; 3], 10.0), unit([1.0, 1.0, 0.0]), 2048);
        assert!(sun.hits([0.0; 3], 1.0) && sun.hits([50.0, 50.0, 0.0], 1.0));
        assert!(sun.hits([-50.0, -50.0, 0.0], 1.0) && !sun.hits([-60.0, -60.0, 0.0], 1.0));
        assert!(!sun.hits([50.0, 0.0, 0.0], 1.0) && !sun.hits([0.0, 0.0, 12.0], 1.0));
    }

    /// The picture of the sun that is asked about a place, as `unshaded_at` in `common.wgsl` does it.
    fn asked(suns: &Suns, at: Vec3) -> Option<&Sun> {
        suns.all.iter().find(|sun| sun.matrix.point(at)[..2].iter().all(|a| a.abs() < 0.98))
    }

    #[test]
    fn what_stands_on_seen_ground_throws_a_shadow() {
        let to = unit([-0.55, 0.72, 0.42]);
        for (far, tilt) in [(12.0, -0.6), (30.0, -0.3), (73.0, -0.616), (73.0, -1.5), (150.0, -0.616), (250.0, -1.0)] {
            // A hill and a valley, too
            for high in [-0.15 * far, 0.0, 0.15 * far] {
                let view = Eye::around([0.0; 3], far, 0.4, tilt, 0.75).view(1.6).focusing(far);
                let suns = Suns::new(&view, to, (170.0, 2048), true, [None; 2]);
                let mut seen = 0;
                for (x, z) in (-30..=30).flat_map(|x| (-30..=30).map(move |z| (x as f32 * far / 20.0, z as f32 * far / 20.0))) {
                    let house = [x, high + 2.0, z];
                    if !view.sees(house, 0.0) || house[1] > view.eye[1] {
                        continue;
                    }
                    seen += 1;
                    let Some(sun) = asked(&suns, [x, high, z]) else { continue };
                    assert!(sun.hits(house, 5.0), "{house:?} from {far} away, {tilt}: {sun:?}");
                }
                assert!(seen > 50, "{seen} from {far}");
            }
        }
    }

    #[test]
    fn what_one_looks_at_has_the_finest_shadows() {
        // As far away as in usual play
        let view = Eye::around([0.0; 3], 73.0, 0.4, -0.616, 0.75).view(1.6).focusing(73.0);
        let suns = Suns::new(&view, [-0.55, 0.72, 0.42], (170.0, 2048), true, [None; 2]);
        for at in [[0.0; 3], [20.0, 0.0, 10.0], [-20.0, 3.0, -30.0]] {
            assert!(asked(&suns, at).is_some_and(|sun| sun.pixel == suns.all[0].pixel), "{at:?}");
        }
        assert!(suns.all[0].pixel < 0.06);
    }
}

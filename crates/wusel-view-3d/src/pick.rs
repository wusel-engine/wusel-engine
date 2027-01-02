// SPDX-License-Identifier: GPL-3.0-or-later

//! What is where on the picture of a match: under the mouse, and where to draw something that belongs
//! to a node.

use wusel_gpu3d::land::{Round, rounds};
use wusel_gpu3d::{Place, View};
use wusel_land::{DEEP, Shape};
use wusel_view_s2::view::Window;

use crate::second::Second;
use crate::view::{Played, Realm};
use crate::{Ground, wild};

/// A node, as the scene counts them.
pub type Node = (u16, u16);

/// What is under a place of the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Under {
    /// The node closest to where the ground is seen, or would be if nothing stood there
    pub node: Option<Node>,
    /// The house in front of it
    pub house: Option<Node>,
    /// Is that a house one would look behind to get at the node? Then a little of the ground there is hidden
    /// by it, but not a whole country.
    pub close: bool,
}

/// Where a node is seen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// In pixels from the upper left corner
    pub at: [f32; 2],
    /// Pixels for one of the old pictures there: with that they are as large as what stands around
    pub zoom: f32,
    /// Is there a hill in front of it?
    pub hidden: bool,
    /// How far ahead it is, in units of the world
    pub ahead: f32,
    /// Where that is in the world
    place: [f32; 3],
}

/// Houses that somebody on their feet does not see through.
pub struct Walls {
    eye: [f32; 3],
    houses: Vec<(Node, Place, [[f32; 3]; 2])>,
}

impl Walls {
    /// Is one of them in front of that? `own`: the house of this node does not count.
    pub fn hide(&self, spot: &Spot, own: Node) -> bool {
        let way = std::array::from_fn(|i| spot.place[i] - self.eye[i]);
        self.houses.iter().any(|(node, place, ends)| *node != own && through(place, *ends, self.eye, way).is_some_and(|t| t < 1.0))
    }
}

/// What is no further beyond an edge of the picture than this part of it may still reach into it.
const BESIDE: f32 = 0.1;

/// So many fields behind the front of a house one still points at the ground through it.
const BEHIND: f32 = 6.0;

/// The map itself or a repetition of it, one of those that are on the picture.
struct Again {
    round: Round,
    /// What that adds to a place of the map, as [`View::matrix`] makes it
    moved: [f32; 4],
}

impl Again {
    /// Those in which a node could be on the picture, or a house beside one: on a small map that is one or
    /// two of dozens. `low` and `top` are the ends of the land.
    fn seen(view: &View, shape: &Shape, [low, top]: [f32; 2], rounds: Vec<Round>) -> Vec<Again> {
        /// So many fields houses are higher than the land, and reach beyond the edges of the map
        const HOUSE: i32 = 4;
        let ends = |last: i32| [-HOUSE, last + HOUSE];
        let corners = ends(shape.columns).map(|c| ends(shape.rows).map(|r| shape.place((c, r))));
        let high = [low, top + HOUSE as f32 * shape.field];
        let corners: Vec<_> = corners.iter().flatten().flat_map(|[x, z]| high.map(|y| view.matrix.point([*x, y, *z]))).collect();
        let m = &view.matrix.0;
        let all = rounds.into_iter().map(|round| {
            let [x, z] = round.moved;
            Again { round, moved: std::array::from_fn(|i| m[0][i] * x + m[2][i] * z) }
        });
        // (not if all corners are beyond the same edge, or behind the eye)
        let most = 1.0 + 2.0 * BESIDE;
        let edges: [fn([f32; 4], f32) -> bool; 5] =
            [|p, m| p[0] < -m * p[3], |p, m| p[0] > m * p[3], |p, m| p[1] < -m * p[3], |p, m| p[1] > m * p[3], |p, _| p[3] < 0.0];
        all.filter(|again| !edges.iter().any(|beyond| corners.iter().all(|p| beyond(again.put(*p), most)))).collect()
    }

    fn put(&self, place: [f32; 4]) -> [f32; 4] {
        std::array::from_fn(|i| place[i] + self.moved[i])
    }

    /// Where a place of the map is on the picture, from 0 to 1, and how far ahead.
    fn on(&self, place: [f32; 4]) -> Option<([f32; 2], f32)> {
        let inside = |n: &f32| (-BESIDE..=1.0 + BESIDE).contains(n);
        View::divided(self.put(place)).filter(|(at, _)| at.iter().all(inside))
    }
}

/// Everywhere the map is seen, and the highest there is.
fn around<R: Realm>(realm: &R, view: &View) -> (Vec<Again>, f32) {
    let shape = realm.shape();
    let ([x, _, z], far) = view.reach(wild::fades(view)[1]);
    let [low, high] = realm.ends();
    // (a hill is a little higher than its nodes, and a house stands beside its node)
    let top = high + shape.field / 2.0;
    (Again::seen(view, shape, [low, top], rounds(shape, [x, z], far + 4.0 * shape.field)), top)
}

/// The parts of the map of which anything could be on the picture, or throw a shadow into it: whatever moves
/// elsewhere needs not to be told. Each node is in one of them at most.
pub fn parts<R: Realm>(realm: &R, view: &View) -> Vec<Window> {
    /// So many fields they are wide and high
    const SIDE: i32 = 8;
    /// How far somebody is from their node at most, in fields, and how far a ship and its shadow reach
    const OFF: f32 = 1.5;
    const REACH: f32 = 16.0;
    let (shape, [low, _], (rounds, top)) = (realm.shape(), realm.ends(), around(realm, view));
    let (edges, ([ex, _, ez], far)) = (view.edges(), view.reach(wild::fades(view)[1]));
    let half = [SIDE as f32 / 2.0 * shape.field, (top - low) / 2.0, SIDE as f32 / 2.0 * shape.field * DEEP];
    let radius = half.iter().map(|h| h * h).sum::<f32>().sqrt() + OFF * shape.field + REACH;
    let seen = |x: i32, y: i32| {
        let node = realm.node((x + SIDE / 2).min(shape.columns - 1) as u16, (y + SIDE / 2).min(shape.rows - 1) as u16);
        let [x, z] = shape.place(node);
        // (the map ends in the midst of some, and goes on on its other side)
        let torn = shape.again().filter(|_| node.0 < SIDE || node.0 >= shape.columns - SIDE).map(|[right, _]| right);
        let sides = [Some([0.0; 2]), torn, torn.map(|[x, z]| [-x, -z])];
        rounds.iter().any(|again| {
            sides.iter().flatten().any(|side| {
                let ball = [x + again.round.moved[0] + side[0], low + half[1], z + again.round.moved[1] + side[1]];
                (ball[0] - ex).hypot(ball[2] - ez) - radius < far && edges.see(ball, radius)
            })
        })
    };
    let blocks = (0..shape.rows).step_by(SIDE as usize).flat_map(|y| (0..shape.columns).step_by(SIDE as usize).map(move |x| (x, y)));
    let window = |(x, y): (i32, i32)| Window { x, y, columns: SIDE.min(shape.columns - x) as u32, rows: SIDE.min(shape.rows - y) as u32 };
    blocks.filter(|(x, y)| seen(*x, *y)).map(window).collect()
}

/// A match as one sees it with a camera.
pub struct Sight<'a, R = Second> {
    played: &'a Played<R>,
    view: View,
    size: [f32; 2],
    /// Everywhere the map is seen
    rounds: Vec<Again>,
    /// The highest there is
    top: f32,
    /// Pixels for one of the old pictures, one unit ahead
    zoom: f32,
}

impl<'a, R: Realm> Sight<'a, R> {
    /// `size` of the picture in pixels.
    pub fn new(played: &'a Played<R>, view: &View, size: [f32; 2]) -> Sight<'a, R> {
        let shape = played.realm.shape();
        let (rounds, top) = around(&played.realm, view);
        Sight { played, view: *view, size, rounds, top, zoom: shape.field / played.pixels()[0] / view.pixel(size[1]) }
    }

    /// From node to node in the world.
    pub fn field(&self) -> f32 {
        self.played.realm.shape().field
    }

    /// What is under a place, in pixels from the upper left corner.
    pub fn under(&self, [x, y]: [f32; 2]) -> Under {
        let [from, way] = self.view.ray([x / self.size[0], y / self.size[1]]);
        let (realm, stage) = (&self.played.realm, &self.played.stage);
        // (without perspective the picture begins far away)
        let far = if self.view.eye[3] == 0.0 { f32::MAX } else { wild::fades(&self.view)[1] };
        let ground = Ground(self.played.show.terrain.land()).hit(from, way, self.top, far);
        let node = ground.map(|t| realm.nearest([from[0] + way[0] * t, from[2] + way[2] * t]));
        let mut nearest = ground.unwrap_or(far);
        let mut house = None;
        for (node, place, ends) in realm.boxes(&stage.stock) {
            for Again { round, .. } in &self.rounds {
                let mut place = place;
                (place.at[0], place.at[2]) = (place.at[0] + round.moved[0], place.at[2] + round.moved[1]);
                if let Some(t) = through(&place, ends, from, way).filter(|t| *t < nearest) {
                    (nearest, house) = (t, Some(node));
                }
            }
        }
        // (on foot nobody sees anything of what is there)
        let close = self.view.focus > 0.0 && ground.is_some_and(|t| t - nearest < BEHIND * self.field());
        Under { node, house, close }
    }

    /// Has a node a flag?
    pub fn has_flag(&self, node: Node) -> bool {
        self.played.realm.has_flag(node)
    }

    /// Is a node on the picture, or was it if no hill were before it?
    pub fn shows(&self, node: Node) -> bool {
        let place = self.view.matrix.point(self.node(node));
        self.rounds.iter().any(|again| again.on(place).is_some())
    }

    /// The houses that are not further away than that.
    pub fn walls(&self, far: f32) -> Walls {
        let [ex, ey, ez, _] = self.view.eye;
        let realm = &self.played.realm;
        let houses = realm.boxes(&self.played.stage.stock).filter_map(|(node, mut place, ends)| {
            let [x, z] = realm.shape().way([ex, ez], [place.at[0], place.at[2]]);
            (place.at[0], place.at[2]) = (ex + x, ez + z);
            (x.hypot(z) < far).then_some((node, place, ends))
        });
        Walls { eye: [ex, ey, ez], houses: houses.collect() }
    }

    /// Everywhere a node is on the picture: more than once if one sees around the world.
    pub fn spots(&self, node: Node) -> impl Iterator<Item = Spot> {
        self.everywhere(self.node(node))
    }

    /// The same halfway to a neighbour.
    pub fn halfway(&self, from: Node, to: Node) -> impl Iterator<Item = Spot> {
        self.between(from, to, 0.5, 0.0)
    }

    /// The same for somebody who has gone that `part` of the way to a neighbour; `up`: so many pixels of the old
    /// pictures above the ground.
    pub fn between(&self, from: Node, to: Node, part: f32, up: f32) -> impl Iterator<Item = Spot> {
        let (from, to) = (self.node(from), self.node(to));
        let shape = self.played.realm.shape();
        // (the neighbour may be on the other side of the map)
        let [x, z] = shape.way([from[0], from[2]], [to[0], to[2]]);
        let high = up * shape.field / self.played.pixels()[0];
        self.everywhere([from[0] + x * part, from[1] + (to[1] - from[1]) * part + high, from[2] + z * part])
    }

    /// The same for any place, by the column and the row of the land, also between the nodes; `up`: so many pixels
    /// of the old pictures above the ground.
    pub fn over(&self, [column, row]: [f32; 2], up: f32) -> impl Iterator<Item = Spot> {
        let realm = &self.played.realm;
        let [x, z] = realm.shape().at(column, row);
        self.everywhere([x, realm.level([x, z]) + up * realm.shape().field / self.played.pixels()[0], z])
    }

    /// The part of the map where single nodes matter: what is seen of it, but no more than there is around the
    /// middle of the picture. Towards the horizon they are too small to tell apart.
    pub fn near(&self) -> Window {
        /// So many fields around the middle
        const AROUND: f32 = 64.0;
        /// And beyond what is seen, for what stands there and reaches into the picture
        const MORE: f32 = 2.0;
        let shape = self.played.realm.shape();
        let [low, _] = self.played.realm.ends();
        let far = AROUND * shape.field;
        // Where a ray would come to that height, or as far as anybody looks
        let meets = |at: [f32; 2], high: f32| {
            let [from, way] = self.view.ray(at);
            let aside = way[0].hypot(way[2]).max(1e-6);
            let t = (high - from[1]) / way[1];
            let t = if t.is_finite() && t >= 0.0 { t.min(2.0 * far / aside) } else if from[1] < high { 0.0 } else { 2.0 * far / aside };
            [from[0] + way[0] * t, from[2] + way[2] * t]
        };
        let corners = [0.0, 0.5, 1.0].map(|x| [0.0, 0.5, 1.0].map(|y| [x, y]));
        let seen: Vec<_> = corners.iter().flatten().flat_map(|at| [low, self.top].map(|high| meets(*at, high))).collect();
        let middle = meets([0.5, 0.5], low);
        let ends = |i: usize, unit: f32| {
            let (least, most) = seen.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p[i]), b.max(p[i])));
            let (least, most) = (least.max(middle[i] - far), most.min(middle[i] + far));
            ((least / unit - MORE).floor() as i32, (most / unit + MORE).ceil() as i32)
        };
        let ((left, right), (up, down)) = (ends(0, shape.field), ends(1, shape.field * DEEP));
        let count = |from: i32, to: i32| (to - from).max(0) as u32 + 1;
        Window { x: left, y: up, columns: count(left, right), rows: count(up, down) }
    }

    /// See [`parts`].
    pub fn parts(&self) -> Vec<Window> {
        parts(&self.played.realm, &self.view)
    }

    /// Where a node is on the map itself.
    fn node(&self, (x, y): Node) -> [f32; 3] {
        let realm = &self.played.realm;
        let node = realm.node(x, y);
        let [x, z] = realm.shape().place(node);
        [x, realm.levels()[realm.shape().index(node)], z]
    }

    fn everywhere(&self, place: [f32; 3]) -> impl Iterator<Item = Spot> {
        let seen = self.view.matrix.point(place);
        self.rounds.iter().filter_map(move |again| {
            let ([x, y], ahead) = again.on(seen)?;
            let ([right, down], [wide, high]) = (again.round.moved, self.size);
            let place = [place[0] + right, place[1], place[2] + down];
            Some(Spot { at: [x * wide, y * high], zoom: self.zoom / ahead, hidden: self.hidden(place), ahead, place })
        })
    }

    /// Is there a hill between a place and the eye?
    fn hidden(&self, [x, y, z]: [f32; 3]) -> bool {
        /// So many steps of half a field it is looked for
        const FAR: usize = 64;
        let realm = &self.played.realm;
        let [ex, ey, ez, one] = self.view.eye;
        // (to the eye, or towards it)
        let way = [ex - x * one, ey - y * one, ez - z * one];
        let aside = way[0].hypot(way[2]).max(1e-6);
        let step = realm.shape().field / 2.0 / aside;
        let last = if one == 0.0 { f32::MAX } else { 1.0 };
        (1..FAR).map(|i| i as f32 * step).take_while(|t| *t < last && y + way[1] * t < self.top).any(|t| {
            let ground = realm.level([x + way[0] * t, z + way[2] * t]);
            ground > y + way[1] * t + realm.shape().field / 32.0
        })
    }
}

/// How far along a ray one comes to a box that belongs to something that stands there.
fn through(place: &Place, [low, high]: [[f32; 3]; 2], from: [f32; 3], way: [f32; 3]) -> Option<f32> {
    let (from, way) = (place.under(from), place.within(way));
    let (mut enters, mut leaves) = (0.0f32, f32::MAX);
    for i in 0..3 {
        if way[i].abs() < 1e-9 {
            if !(low[i]..=high[i]).contains(&from[i]) {
                return None;
            }
            continue;
        }
        let [a, b] = [low[i], high[i]].map(|end| (end - from[i]) / way[i]);
        (enters, leaves) = (enters.max(a.min(b)), leaves.min(a.max(b)));
    }
    (enters < leaves).then_some(enters)
}

#[cfg(test)]
mod tests {
    use wusel_gpu3d::Eye;

    use super::*;

    #[test]
    fn no_repetition_is_left_out_in_which_a_node_is_seen() {
        let shape = Shape { columns: 32, rows: 24, field: 3.6, round: Some(12) };
        let ends = [-2.0, 9.0];
        let level = |c: i32, r: i32| ends[((c * 7 + r * 5) % 3 == 0) as usize];
        let (mut kept, mut there) = (0, 0);
        for i in 0..60 {
            let i = i as f32;
            // From above and from the ground, in all directions, also from beyond the edge of the map
            let (turn, tilt) = (i * 0.7, -1.4 + 1.5 * (i * 0.37).fract());
            let eye = Eye { place: [i * 9.1 - 150.0, 12.0 + 90.0 * (i * 0.61).fract(), 100.0 - i * 5.3], turn, tilt, angle: 0.8 };
            let view = eye.view(16.0 / 9.0);
            let all = rounds(&shape, [eye.place[0], eye.place[2]], 400.0);
            let seen = Again::seen(&view, &shape, ends, all.clone());
            (kept, there) = (kept + seen.len(), there + all.len());
            for round in all {
                let on = |c: i32, r: i32| {
                    let [x, z] = shape.place((c, r));
                    view.on([x + round.moved[0], level(c, r), z + round.moved[1]])
                };
                let left_out = !seen.iter().any(|a| a.round == round);
                let nodes = || (0..shape.rows).flat_map(|r| (0..shape.columns).map(move |c| (c, r)));
                let beside = |n: &f32| (-BESIDE..=1.0 + BESIDE).contains(n);
                assert!(!left_out || !nodes().any(|(c, r)| on(c, r).is_some_and(|(at, _)| at.iter().all(beside))), "{eye:?}, {round:?}");
            }
        }
        assert!(kept * 2 < there, "{kept} of {there}");
    }

    #[test]
    fn a_ray_hits_a_box_where_it_stands() {
        // Two wide, four high, and one deep; turned by a quarter and twice as large
        let place = Place::new([10.0, 1.0, 5.0], std::f32::consts::FRAC_PI_2, 2.0);
        let ends = [[-1.0, 0.0, -0.5], [1.0, 4.0, 0.5]];
        let hit = |from, way| through(&place, ends, from, way);
        let east = |z| hit([0.0, 2.0, z], [1.0, 0.0, 0.0]);
        assert!((east(5.0).expect("the middle") - 9.0).abs() < 1e-4);
        assert!(east(6.9).is_some() && east(7.1).is_none());
        let south = |x| hit([x, 2.0, 0.0], [0.0, 0.0, 1.0]);
        assert!((south(10.0).expect("the middle") - 3.0).abs() < 1e-4);
        assert!(south(10.9).is_some() && south(11.1).is_none());
        assert!(hit([10.0, 20.0, 5.0], [0.0, -1.0, 0.0]).is_some_and(|t| (t - 11.0).abs() < 1e-4));
        // Behind one's back
        assert_eq!(hit([20.0, 2.0, 5.0], [1.0, 0.0, 0.0]), None);
    }
}

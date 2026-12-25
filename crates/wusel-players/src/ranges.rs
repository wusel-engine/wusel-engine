// SPDX-License-Identifier: GPL-3.0-or-later

//! Rings on the land: where a spell works, how far a priest casts it, how far the bowmen of a
//! tower and others shoot and what land a tower takes. The same colours in all games.

/// Which rings a player wants to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Show {
    #[default]
    None,
    /// Around spells and towers.
    Towers,
    /// And around the soldiers, machines and ships that are selected.
    Soldiers,
}

/// What a spell reaches around its target.
pub const SPELL: [u8; 3] = [255, 226, 92];
/// From how far a priest casts it.
pub const PRIEST: [u8; 3] = [255, 255, 255];
/// What bowmen on a tower, or all who are selected, can hit.
pub const BOWMEN: [u8; 3] = [255, 122, 84];
/// The same of the enemies' towers.
pub const ENEMIES: [u8; 3] = [226, 92, 255];
/// What a tower takes.
pub const LAND: [u8; 3] = [124, 204, 255];

/// The outermost fields of an area, relative to its middle. Fields have six neighbours, in the
/// directions that Settlers III and IV share. `farthest`: no field is farther away in a row or
/// a column.
pub fn edge(farthest: i32, inside: impl Fn(i32, i32) -> bool) -> Vec<(i32, i32)> {
    const AROUND: [(i32, i32); 6] = [(1, 0), (1, 1), (0, 1), (-1, 0), (-1, -1), (0, -1)];
    let r = -farthest..=farthest;
    let all = r.clone().flat_map(|y| r.clone().map(move |x| (x, y)));
    all.filter(|&(x, y)| inside(x, y) && AROUND.iter().any(|d| !inside(x + d.0, y + d.1))).collect()
}

/// The places that are so many steps away.
pub fn ring(distance: i32) -> Vec<(i32, i32)> {
    const SIDES: [(i32, i32); 6] = [(0, 1), (-1, 0), (-1, -1), (0, -1), (1, 0), (1, 1)];
    let mut at = (distance, 0);
    let mut all = Vec::with_capacity(6 * distance.max(0) as usize + 1);
    for (x, y) in SIDES {
        for _ in 0..distance {
            all.push(at);
            at = (at.0 + x, at.1 + y);
        }
    }
    if distance == 0 { vec![at] } else { all }
}

/// Of all that shoot, who hits only what is closer has no ring.
pub const FAR: i32 = 4;

/// The common edge of many areas: what of the ring of each lies in none of the others. `inside`:
/// not on the ring. All places as `ring` gives them, each once.
pub fn around<A>(all: &[A], ring: impl Fn(&A) -> Vec<(i32, i32)>, inside: impl Fn(&A, i32, i32) -> bool) -> Vec<(i32, i32)> {
    let mut edge: Vec<(i32, i32)> = all.iter().flat_map(ring).filter(|&(x, y)| !all.iter().any(|a| inside(a, x, y))).collect();
    edge.sort_unstable();
    edge.dedup();
    edge
}

/// Width of a dot of a ring, for a land that is drawn in `zoom` of its size.
pub fn dot(zoom: f32) -> f32 {
    (6.5 * zoom).clamp(4.0, 12.0)
}

/// From one dot to the next, for dots of this width.
pub fn gap(dot: f32) -> f32 {
    3.6 * dot
}

/// Where the dots of a ring lie on the screen: along the line through its places and all as far
/// from each other, however steep the land is. `at`: where a place is on the screen, if there is land.
pub fn dots(places: &[(i32, i32)], at: impl Fn(i32, i32) -> Option<[f32; 2]>, gap: f32) -> Vec<[f32; 2]> {
    let mut all: Vec<[f32; 2]> = Vec::new();
    for (line, closed) in lines(places) {
        let line: Vec<_> = line.into_iter().map(|(x, y)| at(x, y)).collect();
        let closed = closed && line.iter().all(Option::is_some);
        for part in line.split(Option::is_none).filter(|p| !p.is_empty()) {
            let part: Vec<[f32; 2]> = part.iter().flatten().copied().collect();
            // (where two lines meet)
            let others = all.len();
            for d in spread(&part, closed, gap) {
                if all[..others].iter().all(|o| (o[0] - d[0]).hypot(o[1] - d[1]) > 0.6 * gap) {
                    all.push(d);
                }
            }
        }
    }
    all
}

/// The places in the order in which one comes along them, and whether that ends where it began.
fn lines(places: &[(i32, i32)]) -> Vec<(Vec<(i32, i32)>, bool)> {
    let mut all = places.to_vec();
    all.sort_unstable();
    all.dedup();
    let mut free = vec![true; all.len()];
    let steps: Vec<(i32, i32)> = ring(1).into_iter().chain(ring(2)).collect();
    // straight on, as far as that goes; to one of the six neighbours if there is any
    let next = |free: &[bool], at: (i32, i32), way: (f32, f32)| -> Option<usize> {
        let there = |&(x, y): &(i32, i32)| all.binary_search(&(at.0 + x, at.1 + y)).ok().filter(|n| free[*n]);
        let [near, far] = [&steps[..6], &steps[6..]].map(|steps| {
            let of = steps.iter().filter_map(|s| Some((there(s)?, turn(way, flat(*s)))));
            of.max_by(|a, b| a.1.total_cmp(&b.1)).map(|n| n.0)
        });
        near.or(far)
    };
    let mut found = Vec::new();
    for start in 0..all.len() {
        if !free[start] {
            continue;
        }
        let mut line = std::collections::VecDeque::from([all[start]]);
        free[start] = false;
        for back in [false, true] {
            let mut way = match (back, line.get(1)) {
                (true, Some(b)) => flat((line[0].0 - b.0, line[0].1 - b.1)),
                _ => (1.0, 0.0),
            };
            let mut at = line[0];
            while let Some(n) = next(&free, at, way) {
                free[n] = false;
                way = flat((all[n].0 - at.0, all[n].1 - at.1));
                at = all[n];
                if back { line.push_front(at) } else { line.push_back(at) }
            }
        }
        // (where the ring is two places thick)
        for at in &line {
            for (x, y) in &steps[..6] {
                if let Ok(n) = all.binary_search(&(at.0 + x, at.1 + y)) {
                    free[n] = false;
                }
            }
        }
        let (a, b) = (line[0], line[line.len() - 1]);
        let closed = line.len() > 5 && steps.contains(&(b.0 - a.0, b.1 - a.1));
        found.push((line.into(), closed));
    }
    found
}

/// A step as it looks from above.
fn flat((x, y): (i32, i32)) -> (f32, f32) {
    (x as f32 - y as f32 * 0.5, y as f32 * 0.866)
}

/// 1: straight on, -1: back.
fn turn(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 * b.0 + a.1 * b.1) / (a.0.hypot(a.1) * b.0.hypot(b.1)).max(1e-6)
}

/// Dots along a line, about `gap` from each other.
fn spread(points: &[[f32; 2]], closed: bool, gap: f32) -> Vec<[f32; 2]> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    // (without the small teeth of the fields)
    let soft = |i: usize| {
        if !closed && (i == 0 || i == n - 1) {
            return points[i];
        }
        let [a, b, c] = [points[(i + n - 1) % n], points[i], points[(i + 1) % n]];
        [0, 1].map(|k| (a[k] + 2.0 * b[k] + c[k]) / 4.0)
    };
    let mut line: Vec<[f32; 2]> = (0..n).map(soft).collect();
    if closed {
        line.push(line[0]);
    }
    let long = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let whole: f32 = line.windows(2).map(|w| long(w[0], w[1])).sum();
    let parts = (whole / gap.max(1.0)).round().max(1.0);
    let step = whole / parts;
    let mut all = Vec::with_capacity(parts as usize + 1);
    let mut left = 0.0;
    for w in line.windows(2) {
        let l = long(w[0], w[1]);
        while left < l {
            let t = left / l;
            all.push([0, 1].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t));
            left += step;
        }
        left -= l;
    }
    // (a closed one has its first dot there; rounding may have put another beside it)
    all.truncate(parts as usize);
    if !closed {
        all.push(line[line.len() - 1]);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_line() {
        // (the distance of both games)
        let far = |x: i32, y: i32| if (x >= 0) == (y >= 0) { x.abs().max(y.abs()) } else { x.abs() + y.abs() };
        for r in [1, 5, 20] {
            let edge = edge(r, |x, y| far(x, y) <= r);
            assert_eq!(edge.len() as i32, 6 * r);
            assert!(edge.iter().all(|&(x, y)| far(x, y) == r));
            let mut ring = ring(r);
            ring.sort_unstable_by_key(|&(x, y)| (y, x));
            assert_eq!(ring, edge);
        }
        assert_eq!(ring(0), [(0, 0)]);
        assert_eq!(edge(0, |x, y| (x, y) == (0, 0)), [(0, 0)]);
        assert!(edge(3, |_, _| false).is_empty());
    }

    /// As the fields of III and IV lie on the screen, on a land with hills.
    fn screen(x: i32, y: i32) -> Option<[f32; 2]> {
        let high = 30.0 * ((x as f32 * 0.4).sin() + (y as f32 * 0.3).cos());
        Some([(x as f32 - y as f32 * 0.5) * 32.0, y as f32 * 18.0 - high])
    }

    #[test]
    fn dots_are_even() {
        let round = |r: i32| edge(r + r / 2, move |x, y| x * x + y * y - x * y <= r * r);
        for places in [ring(9), ring(20), round(6), round(11), round(25)] {
            let dots = dots(&places, screen, 24.0);
            let far = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            for (i, d) in dots.iter().enumerate() {
                let next = far(*d, dots[(i + 1) % dots.len()]);
                assert!((18.0..=25.5).contains(&next), "{next} from {i} of {}", dots.len());
            }
            // (once around and not more: every place has a dot near it)
            let near = |p: &(i32, i32)| dots.iter().any(|d| far(*d, screen(p.0, p.1).unwrap()) < 40.0);
            assert!(places.iter().all(near));
        }
    }

    #[test]
    fn dots_of_two_rings_that_meet() {
        let far = |x: i32, y: i32| if (x >= 0) == (y >= 0) { x.abs().max(y.abs()) } else { x.abs() + y.abs() };
        let all = [(0, 0), (12, 3)];
        let ring = |a: &(i32, i32)| ring(10).into_iter().map(|p| (p.0 + a.0, p.1 + a.1)).collect();
        let places = around(&all, ring, |a, x, y| far(x - a.0, y - a.1) < 10);
        let dots = dots(&places, screen, 24.0);
        for (i, a) in dots.iter().enumerate() {
            for b in &dots[..i] {
                assert!((a[0] - b[0]).hypot(a[1] - b[1]) > 14.0, "{a:?} {b:?}");
            }
        }
        // nothing outside of the land
        let half = super::dots(&places, |x, y| screen(x, y).filter(|_| y > 0), 24.0);
        assert!(!half.is_empty() && half.len() < dots.len());
        assert!(super::dots(&[], screen, 24.0).is_empty());
        assert_eq!(super::dots(&[(3, 0)], screen, 24.0).len(), 1);
    }

    #[test]
    fn one_line_around_many() {
        let ring = |&(x, y, r): &(i32, i32, i32)| -> Vec<(i32, i32)> {
            let side = |i: i32| [(i, 0), (r, i - r), (3 * r - i, r), (0, 4 * r - i)][(i / r) as usize];
            (0..4 * r).map(side).map(|(a, b)| (x + a, y + b)).collect()
        };
        let inside = |&(x, y, r): &(i32, i32, i32), a: i32, b: i32| x < a && a < x + r && y < b && b < y + r;
        // (squares: one alone, twice the same, two that overlap, two apart)
        let edge = |all: &[(i32, i32, i32)]| around(all, ring, inside);
        assert_eq!(edge(&[(0, 0, 4)]).len(), 16);
        assert_eq!(edge(&[(0, 0, 4), (0, 0, 4)]).len(), 16);
        let two = edge(&[(0, 0, 4), (2, 2, 4)]);
        assert_eq!(two.len(), 24);
        assert!(two.contains(&(4, 2)) && two.contains(&(0, 0)) && !two.contains(&(4, 3)) && !two.contains(&(2, 3)));
        assert_eq!(edge(&[(0, 0, 4), (20, 0, 4)]).len(), 32);
        assert!(edge(&[]).is_empty());
    }
}

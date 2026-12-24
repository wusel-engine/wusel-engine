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

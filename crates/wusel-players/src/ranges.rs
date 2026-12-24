// SPDX-License-Identifier: GPL-3.0-or-later

//! Rings on the land: where a spell works, how far a priest casts it, how far the bowmen of a
//! tower shoot and what land it takes. The same colours in all games.

/// What a spell reaches around its target.
pub const SPELL: [u8; 3] = [255, 226, 92];
/// From how far a priest casts it.
pub const PRIEST: [u8; 3] = [255, 255, 255];
/// What bowmen on a tower can hit.
pub const BOWMEN: [u8; 3] = [255, 122, 84];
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

/// Width of a dot of a ring, for a land that is drawn in `zoom` of its size.
pub fn dot(zoom: f32) -> f32 {
    (5.0 * zoom).clamp(3.0, 10.0)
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
        }
        assert_eq!(edge(0, |x, y| (x, y) == (0, 0)), [(0, 0)]);
        assert!(edge(3, |_, _| false).is_empty());
    }
}

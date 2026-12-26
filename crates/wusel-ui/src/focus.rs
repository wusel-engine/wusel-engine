//! Where the focus goes from here: the nearest thing in a direction.

use crate::geom::{Dir, Rect};

/// Turned so that the way always leads to the right: from, to along the way,
/// from, to across it.
fn turned(r: Rect, d: Dir) -> (f32, f32, f32, f32) {
    match d {
        Dir::Right => (r.x, r.right(), r.y, r.bottom()),
        Dir::Left => (-r.right(), -r.x, r.y, r.bottom()),
        Dir::Down => (r.y, r.bottom(), r.x, r.right()),
        Dir::Up => (-r.bottom(), -r.y, r.x, r.right()),
    }
}

/// The middle of a place across a direction.
pub fn middle(r: Rect, d: Dir) -> f32 {
    let t = turned(r, d);
    (t.2 + t.3) / 2.0
}

/// The best of `of` in direction `dir`. `aim`: where across the direction
/// the way began, so that going down and up again leads back. `strict`: only
/// what lies more ahead than aside.
pub fn next(from: Rect, dir: Dir, aim: Option<f32>, strict: bool, of: impl Iterator<Item = (usize, Rect)>) -> Option<usize> {
    let f = turned(from, dir);
    let here = (f.0 + f.1) / 2.0;
    let aim = aim.unwrap_or((f.2 + f.3) / 2.0);
    let mut best: Option<(f32, usize)> = None;
    for (i, r) in of {
        let c = turned(r, dir);
        let there = (c.0 + c.1) / 2.0;
        if there <= here + 1.0 {
            continue;
        }
        let ahead = (c.0 - f.1).max(0.0);
        let aside = (c.2 - f.3).max(f.2 - c.3).max(0.0);
        // begins behind our middle: rather next to us than ahead
        let beside = c.0 < here;
        if strict && (beside && aside > 0.0 || aside > ahead + (f.1 - f.0) / 2.0) {
            continue;
        }
        let off = (c.2 - aim).max(aim - c.3).max(0.0);
        let mut score = ahead + 3.0 * aside + 0.5 * off + 0.02 * ((c.2 + c.3) / 2.0 - aim).abs();
        if beside {
            score += 2.0 * (f.1 - f.0);
        }
        if best.is_none_or(|b| score < b.0) {
            best = Some((score, i));
        }
    }
    best.map(|b| b.1)
}

/// How far a point is from the edge of this; 0: inside.
pub fn away(r: Rect, (x, y): (f32, f32)) -> f32 {
    let dx = (r.x - x).max(x - r.right()).max(0.0);
    let dy = (r.y - y).max(y - r.bottom()).max(0.0);
    dx.hypot(dy)
}

/// The nearest to a place, whatever the direction.
pub fn nearest(to: Rect, of: impl Iterator<Item = (usize, Rect)>) -> Option<usize> {
    let (x, y) = to.center();
    let far = |r: &Rect| away(*r, (x, y)) + 0.01 * (r.center().0 - x).hypot(r.center().1 - y);
    of.map(|(i, r)| (far(&r), i)).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| b.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn go(at: &[Rect], from: usize, d: Dir) -> Option<usize> {
        let of = || at.iter().copied().enumerate().filter(|(i, _)| *i != from);
        next(at[from], d, None, true, of()).or_else(|| next(at[from], d, None, false, of()))
    }

    #[test]
    fn a_grid_is_walked_cell_by_cell() {
        let at: Vec<Rect> = (0..12).map(|i| Rect::new((i % 4) as f32 * 110.0, (i / 4) as f32 * 60.0, 100.0, 50.0)).collect();
        assert_eq!(go(&at, 5, Dir::Right), Some(6));
        assert_eq!(go(&at, 5, Dir::Left), Some(4));
        assert_eq!(go(&at, 5, Dir::Up), Some(1));
        assert_eq!(go(&at, 5, Dir::Down), Some(9));
        assert_eq!(go(&at, 3, Dir::Right), None);
    }

    #[test]
    fn the_start_places_of_a_triangle() {
        // one wide at the top, one right below it, one left below
        let at = [
            Rect::new(530.0, 20.0, 850.0, 200.0),
            Rect::new(1380.0, 410.0, 500.0, 150.0),
            Rect::new(110.0, 710.0, 540.0, 130.0),
            Rect::new(100.0, 960.0, 250.0, 80.0),
            Rect::new(440.0, 960.0, 220.0, 80.0),
        ];
        assert_eq!(go(&at, 0, Dir::Right), Some(1));
        assert_eq!(go(&at, 1, Dir::Left), Some(0));
        assert_eq!(go(&at, 2, Dir::Up), Some(0));
        assert_eq!(go(&at, 2, Dir::Down), Some(3));
        assert_eq!(go(&at, 3, Dir::Right), Some(4));
    }
}

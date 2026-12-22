// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the views of several people are on one screen.

/// Pixels of the screen: a view's place and size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Area {
    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && y >= self.y as f32
            && x < (self.x + self.w) as f32
            && y < (self.y + self.h) as f32
    }
}

/// Between two views, unless that makes them too small for the interface.
const GAP: u32 = 2;
/// The smallest view the windows fit into.
const SMALLEST: (u32, u32) = wusel_ui_s3::ui::SMALLEST;
const WIDE: f32 = 16.0 / 9.0;

/// How well a view of this size serves: the area of the largest 16:9 picture
/// in it.
fn use_of(w: f32, h: f32) -> f32 {
    let width = w.min(h * WIDE);
    width * width / WIDE
}

/// Columns and rows for so many views, so that each comes as close to 16:9 as
/// possible.
fn grid(count: u32, (w, h): (u32, u32)) -> (u32, u32) {
    let worth = |columns: u32| {
        let rows = count.div_ceil(columns);
        use_of(w as f32 / columns as f32, h as f32 / rows as f32)
    };
    let mut best = (1, worth(1));
    for columns in 2..=count {
        let worth = worth(columns);
        // Of equals the wider views: the map is wider than high.
        if worth > best.1 * 1.001 {
            best = (columns, worth);
        }
    }
    (best.0, count.div_ceil(best.0))
}

/// The views in the order of the seats, rows from the top. A last row that is
/// not full has wider views when that brings them closer to 16:9, and is in
/// the middle.
pub fn views(count: usize, (w, h): (u32, u32)) -> Vec<Area> {
    let count = count.max(1) as u32;
    if count == 1 {
        return vec![Area { x: 0, y: 0, w: w.max(1), h: h.max(1) }];
    }
    let (columns, rows) = grid(count, (w, h));
    let fits = |size: u32, of: u32, least: u32| (size + GAP) / of >= least + GAP || size / of < least;
    let gap = if fits(w, columns, SMALLEST.0) && fits(h, rows, SMALLEST.1) { GAP } else { 0 };
    let line = |n: u32, of: u32, size: u32| {
        let start = |n: u32| n * (size + gap) / of;
        (start(n), (start(n + 1) - gap).saturating_sub(start(n)).max(1))
    };
    (0..count)
        .map(|i| {
            let (row, column) = (i / columns, i % columns);
            let (y, h) = line(row, rows, h);
            let in_row = columns.min(count - row * columns);
            let (_, full) = line(0, columns, w);
            let wide = use_of(w as f32 / in_row as f32, h as f32) > use_of(full as f32, h as f32) * 1.05;
            let (x, w) = match wide {
                true => line(column, in_row, w),
                false => {
                    let left = (w.saturating_sub(in_row * full + (in_row - 1) * gap)) / 2;
                    let (x, size) = line(column, columns, w);
                    (if in_row < columns { left + column * (full + gap) } else { x }, size)
                }
            };
            Area { x, y, w, h }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_fill_the_screen_without_overlap() {
        for size in [(1920, 1080), (3440, 1440), (1080, 1920), (1280, 720), (2400, 1080), (640, 480)] {
            for count in 1..=12 {
                let all = views(count, size);
                assert_eq!(all.len(), count);
                for (i, a) in all.iter().enumerate() {
                    assert!(a.x + a.w <= size.0 && a.y + a.h <= size.1, "{size:?} {count} {a:?}");
                    for b in &all[..i] {
                        let apart = a.x >= b.x + b.w || b.x >= a.x + a.w || a.y >= b.y + b.h || b.y >= a.y + a.h;
                        assert!(apart, "{size:?} {count}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn grids_of_a_television() {
        let grid = |n| grid(n, (1920, 1080));
        assert_eq!([1, 2, 3, 4, 6, 8, 9, 12].map(grid), [
            (1, 1),
            (1, 2),
            (2, 2),
            (2, 2),
            (2, 3),
            (3, 3),
            (3, 3),
            (3, 4)
        ]);
        assert_eq!(views(4, (1920, 1080))[3], Area { x: 961, y: 541, w: 959, h: 539 });
    }

    /// Every view on a television has room for the interface's smallest size.
    #[test]
    fn twelve_views_are_large_enough() {
        for a in views(12, (1920, 1080)) {
            assert!(a.w >= 480 && a.h >= 270, "{a:?}");
        }
    }
}

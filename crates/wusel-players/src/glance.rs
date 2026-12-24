// SPDX-License-Identifier: GPL-3.0-or-later

//! Numbers somebody wants to have an eye on (settlers without work, goods, soldiers): a bar in
//! the upper right corner of a view that also shows the time, or a box of the side panel, and
//! the list to choose from.
//! Here is only where everything goes; every game draws it with its own pictures and letters.

/// Left, top, width and height.
pub type Area = [i32; 4];

pub fn contains([x, y, w, h]: Area, px: i32, py: i32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

#[derive(Debug, Clone, Copy)]
pub struct Sizes {
    /// Width and height of a picture.
    pub pic: i32,
    /// Between two entries, and around everything.
    pub gap: i32,
}

/// The view's part for it.
#[derive(Debug, Clone, Copy)]
pub struct Room {
    pub right: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Bar {
    pub area: Area,
    /// The sign at the left end that says that there is a list.
    pub sign: Area,
    /// One for each entry, as many as there is room for: the picture at the left, then the number.
    pub cells: Vec<Area>,
    pub time: Option<Area>,
}

/// `numbers`: how wide the number of each entry is. The first `people` of them are settlers and
/// stand a little apart. `time`: how wide the time is, 0 without one.
pub fn bar(room: Room, s: Sizes, numbers: &[i32], people: usize, time: i32) -> Bar {
    let height = s.pic + s.gap;
    let sign = s.gap * 4;
    let time_width = if time > 0 { time + 2 * s.gap } else { 0 };
    let mut left = room.width - sign - time_width;
    let mut widths = Vec::new();
    for (i, number) in numbers.iter().enumerate() {
        let apart = if i == people && i > 0 { 2 * s.gap } else { 0 };
        let width = s.pic + number + 2 * s.gap;
        if apart + width > left {
            break;
        }
        left -= apart + width;
        widths.push((apart, width));
    }
    let all = sign + time_width + widths.iter().map(|w| w.0 + w.1).sum::<i32>();
    let start = room.right - all;
    let mut x = start + sign;
    let mut cells = Vec::new();
    for (apart, width) in widths {
        cells.push([x + apart, room.top, width, height]);
        x += apart + width;
    }
    let time = (time > 0).then_some([x, room.top, time_width, height]);
    Bar { area: [start, room.top, all, height], sign: [start, room.top, sign, height], cells, time }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct List {
    pub area: Area,
    /// For what the entry under the pointer is called.
    pub head: Area,
    pub cells: Vec<Area>,
}

/// The entries in rows below a bar, first `people` settlers, then `goods` in rows of their own.
/// `cell`: how large each is; `line`: height of the letters.
pub fn list(room: Room, s: Sizes, cell: (i32, i32), line: i32, people: usize, goods: usize) -> List {
    const USUAL: i32 = 6;
    let most = ((room.width - 2 * s.gap) / cell.0).max(1);
    let rows = |columns: i32| (people as i32 + columns - 1) / columns + (goods as i32 + columns - 1) / columns;
    let head = line + 2 * s.gap;
    let height = |columns: i32| head + rows(columns) * cell.1 + s.gap;
    let columns = (USUAL.min(most)..=most).find(|&c| height(c) <= room.height).unwrap_or(most);
    let (w, h) = (columns * cell.0 + 2 * s.gap, height(columns));
    let (x, y) = (room.right - w, room.top);
    let place = |first_row: i32, i: i32| [x + s.gap + i % columns * cell.0, y + head + (first_row + i / columns) * cell.1, cell.0, cell.1];
    let below = (people as i32 + columns - 1) / columns;
    let cells = (0..people as i32).map(|i| place(0, i)).chain((0..goods as i32).map(|i| place(below, i))).collect();
    List { area: [x, y, w, h], head: [x + s.gap, y + s.gap, w - 2 * s.gap, line], cells }
}

/// Places for entries of one width in rows, as many as there is room for. `number`: how wide the
/// numbers may become.
pub fn grid([x, y, w, h]: Area, s: Sizes, number: i32) -> Vec<Area> {
    let height = s.pic + s.gap;
    let columns = w / (s.pic + number + 2 * s.gap);
    let place = |i: i32| [x + i % columns * (w / columns), y + i / columns * height, w / columns, height];
    (0..columns * (h / height)).map(place).collect()
}

/// Buttons with words of these widths, `line` high, side by side and in as many rows as they need
/// in a width; and how high all of them are.
pub fn flow((x, y): (i32, i32), width: i32, words: &[i32], line: i32, gap: i32) -> (Vec<Area>, i32) {
    let (mut left, mut top) = (0, 0);
    let mut all = Vec::new();
    for &word in words {
        let word = word.min(width);
        if left > 0 && left + word > width {
            (left, top) = (0, top + line + gap);
        }
        all.push([x + left, y + top, word, line]);
        left += word + gap;
    }
    let height = if all.is_empty() { 0 } else { top + line };
    (all, height)
}

/// Puts one of them where another one stands.
pub fn put<T>(all: &mut Vec<T>, from: usize, to: usize) {
    if from < all.len() && to < all.len() {
        let one = all.remove(from);
        all.insert(to, one);
    }
}

/// From one of those that were counted to the next: the first one after `last`, and after the
/// end the first one again.
pub fn next<T: Ord + Copy>(all: impl IntoIterator<Item = T>, last: Option<T>) -> Option<T> {
    let (mut first, mut after) = (None, None);
    let least = |best: Option<T>, one: T| Some(best.map_or(one, |b| b.min(one)));
    for one in all {
        first = least(first, one);
        if last.is_some_and(|l| one > l) {
            after = least(after, one);
        }
    }
    after.or(first)
}

/// What the sign at the end of a bar looks like: lines of a triangle that points down.
pub fn sign([x, y, w, h]: Area) -> Vec<Area> {
    let half = (w / 4).clamp(2, h / 3);
    let (middle, top) = (x + w / 2, y + (h - half) / 2);
    (0..half).map(|i| [middle - half + i, top + i, 2 * (half - i), 1]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Sizes = Sizes { pic: 20, gap: 3 };

    fn inside(a: Area, b: Area) -> bool {
        a[0] >= b[0] && a[1] >= b[1] && a[0] + a[2] <= b[0] + b[2] && a[1] + a[3] <= b[1] + b[3]
    }

    fn apart(all: &[Area]) -> bool {
        let over = |a: &Area, b: &Area| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
        all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().all(|b| !over(a, b)))
    }

    #[test]
    fn one_after_the_other() {
        let all = [7, 3, 9];
        assert_eq!([None, Some(3), Some(8), Some(9)].map(|last| next(all, last)), [Some(3), Some(7), Some(9), Some(3)]);
        assert_eq!(next([0; 0], Some(1)), None);
    }

    /// It ends at the right edge, never begins before its room, and leaves out what does not fit.
    #[test]
    fn as_much_as_there_is_room_for() {
        for width in [60, 100, 130, 200, 357, 358, 900] {
            let room = Room { right: 1000, top: 0, width, height: 700 };
            let b = bar(room, S, &[16, 8, 24, 16, 16, 16, 8], 3, 48);
            assert_eq!(b.area[0] + b.area[2], 1000);
            assert!(b.area[2] <= width.max(12 + 54), "{width}: {b:?}");
            assert!(b.cells.iter().chain(&b.time).chain([&b.sign]).all(|c| inside(*c, b.area)));
            let mut all = b.cells.clone();
            all.extend(b.time);
            assert!(apart(&all));
            // (the sign 12, the time 54, the entries 292 with their gap)
            assert_eq!(b.cells.len() == 7, width >= 358, "{width}");
        }
        let nothing = bar(Room { right: 100, top: 5, width: 100, height: 50 }, S, &[], 0, 0);
        assert_eq!((nothing.cells.len(), nothing.time), (0, None));
        assert_eq!(nothing.area, nothing.sign);
    }

    #[test]
    fn a_box_full_of_numbers() {
        for (w, h, columns, rows) in [(192, 112, 3, 4), (192, 40, 3, 1), (100, 22, 1, 0), (30, 200, 0, 0)] {
            let room = [8, 900, w, h];
            let cells = grid(room, S, 32);
            assert_eq!(cells.len(), columns * rows, "{w} {h}");
            assert!(apart(&cells) && cells.iter().all(|c| inside(*c, room)));
        }
    }

    #[test]
    fn buttons_begin_a_new_row() {
        let (all, height) = flow((10, 5), 100, &[40, 50, 30, 200], 12, 4);
        assert_eq!(all, [[10, 5, 40, 12], [54, 5, 50, 12], [10, 21, 30, 12], [10, 37, 100, 12]]);
        assert_eq!(height, 44);
        assert_eq!(flow((0, 0), 100, &[], 12, 4), (Vec::new(), 0));
    }

    #[test]
    fn one_in_the_place_of_another() {
        let moved = |from, to| {
            let mut all = vec!['a', 'b', 'c', 'd'];
            put(&mut all, from, to);
            all.into_iter().collect::<String>()
        };
        assert_eq!([moved(0, 2), moved(3, 0), moved(1, 1), moved(1, 9)], ["bcad", "dabc", "abcd", "abcd"]);
    }

    #[test]
    fn all_in_rows() {
        for (width, height) in [(900, 700), (480, 200), (200, 500), (60, 100)] {
            let room = Room { right: 1000, top: 24, width, height };
            let l = list(room, S, (30, 34), 12, 4, 34);
            assert_eq!(l.cells.len(), 38);
            assert!(apart(&l.cells) && l.cells.iter().all(|c| inside(*c, l.area)), "{l:?}");
            assert!(inside(l.head, l.area) && l.cells[0][1] >= l.head[1] + l.head[3]);
            assert!(l.cells[4][1] > l.cells[3][1], "goods begin a row");
            assert!(l.area[2] <= width, "{width}: {l:?}");
        }
        // wider if it is not high enough
        let low = list(Room { right: 1000, top: 24, width: 900, height: 200 }, S, (30, 34), 12, 4, 34);
        assert!(low.area[3] <= 200, "{low:?}");
    }

    #[test]
    fn the_sign_points_down() {
        let lines = sign([10, 0, 12, 23]);
        assert!(lines.windows(2).all(|l| l[1][2] < l[0][2] && l[1][1] == l[0][1] + 1));
        assert!(lines.iter().all(|l| inside(*l, [10, 0, 12, 23])));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Where things go that stand side by side in rows.

/// Left, top, width and height.
pub type Area = [i32; 4];

/// Places for entries of one width in rows, as many as there is room for. `pic`, `gap`: how
/// large a picture is and how much is around it; `number`: how wide the numbers may become.
pub fn grid([x, y, w, h]: Area, (pic, gap): (i32, i32), number: i32) -> Vec<Area> {
    let height = pic + gap;
    let columns = w / (pic + number + 2 * gap);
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

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(all: &[Area]) -> bool {
        let over = |a: &Area, b: &Area| a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3];
        all.iter().enumerate().all(|(i, a)| all[i + 1..].iter().all(|b| !over(a, b)))
    }

    fn inside(a: Area, b: Area) -> bool {
        a[0] >= b[0] && a[1] >= b[1] && a[0] + a[2] <= b[0] + b[2] && a[1] + a[3] <= b[1] + b[3]
    }

    #[test]
    fn a_box_full_of_numbers() {
        for (w, h, columns, rows) in [(192, 112, 3, 4), (192, 40, 3, 1), (100, 22, 1, 0), (30, 200, 0, 0)] {
            let room = [8, 900, w, h];
            let cells = grid(room, (20, 3), 32);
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
}

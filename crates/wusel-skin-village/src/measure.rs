// SPDX-License-Identifier: GPL-3.0-or-later
//! How much room words need, known before the toolkit sets them: an
//! arrangement decides by it what stands beside what.

/// Widths of the letters of the names (Alegreya ExtraBold) in hundredths of
/// their size: from the space on, and from the Cyrillic А on. The letters of
/// the texts are never wider. Printed by `art/menu/village/letters.py`.
const LATIN: [u8; 95] = [
    16, 28, 33, 54, 47, 73, 73, 18, 30, 30, 39, 51, 26, 34, 26, 33,
    50, 37, 50, 44, 48, 43, 47, 43, 48, 47, 24, 24, 45, 51, 45, 38,
    88, 65, 64, 61, 69, 60, 54, 65, 74, 37, 34, 67, 54, 84, 73, 67,
    59, 67, 66, 54, 58, 64, 63, 98, 69, 62, 59, 32, 33, 32, 48, 45,
    40, 49, 52, 44, 54, 47, 35, 52, 55, 30, 29, 53, 27, 84, 57, 53,
    54, 52, 43, 41, 33, 55, 48, 76, 51, 47, 46, 33, 32, 33, 50,
];
const CYRILLIC: [u8; 64] = [
    65, 64, 64, 54, 71, 60, 99, 56, 75, 75, 68, 68, 84, 74, 67, 73,
    59, 61, 58, 60, 77, 69, 74, 66, 109, 109, 70, 94, 62, 62, 101, 65,
    48, 52, 50, 44, 53, 47, 79, 44, 60, 60, 55, 52, 68, 59, 50, 58,
    54, 43, 46, 50, 68, 54, 58, 52, 84, 84, 54, 73, 47, 46, 77, 52,
];

/// Between these a line may end.
const BREAKS: [char; 4] = [' ', '-', '–', '/'];

fn chinese(c: char) -> bool {
    c as u32 > 0x2e80
}

/// About how wide a text is.
pub fn wide(s: &str, size: f32) -> f32 {
    let one = |c: char| match c as u32 {
        n @ 0x20..0x7f => LATIN[n as usize - 0x20],
        n @ 0x410..0x450 => CYRILLIC[n as usize - 0x410],
        0..0x20 => 0,
        // dots and dashes
        0xa0..0xc0 | 0x2010..0x2027 => 40,
        n if n < 0x1100 => if c.is_uppercase() { 70 } else { 55 },
        _ => 100,
    };
    s.chars().map(|c| f32::from(one(c))).sum::<f32>() * size / 100.0
}

/// The widest piece of a text that cannot be put on two lines.
pub fn word(s: &str, size: f32) -> f32 {
    let one = |w: &str| if w.chars().any(chinese) { wide(w, size).min(3.0 * size) } else { wide(w, size) };
    s.split(BREAKS).map(one).fold(0.0, f32::max) + 0.3 * size
}

/// Breaks a text as the toolkit will: how many lines, and where so many of
/// them end.
fn wrap(s: &str, size: f32, w: f32, most: u16) -> (u16, usize) {
    // (sizes are rounded to whole pixels: a line can be a little wider)
    let w = w / 1.08;
    let (mut lines, mut x, mut end, mut from) = (1u16, 0.0, s.len(), 0);
    for (at, c) in s.char_indices() {
        let next = at + c.len_utf8();
        if !(BREAKS.contains(&c) || chinese(c) || next == s.len()) {
            continue;
        }
        let piece = &s[from..next];
        if x > 0.0 && x + wide(piece.trim_end(), size) > w {
            lines = lines.saturating_add(1);
            x = 0.0;
            if lines == most.saturating_add(1) {
                end = from;
            }
        }
        x += wide(piece, size);
        from = next;
    }
    (lines, end)
}

/// How many lines a text needs in this width.
pub fn lines_of(s: &str, size: f32, w: f32) -> u16 {
    wrap(s, size, w, u16::MAX - 1).0
}

/// How wide a name is if it is put on two lines as evenly as it goes; `None`
/// if it is one word.
pub fn halved(s: &str, size: f32) -> Option<f32> {
    let ends = s.char_indices().filter(|(at, c)| (BREAKS.contains(c) || chinese(*c)) && at + c.len_utf8() < s.len());
    let one = |(at, c): (usize, char)| wide(s[..at + c.len_utf8()].trim_end(), size).max(wide(&s[at + c.len_utf8()..], size));
    ends.map(one).reduce(f32::min)
}

/// A text that is too long for so many lines, up to where they end. Only for
/// what can be read in full elsewhere.
pub fn short(s: &str, size: f32, w: f32, lines: u16) -> String {
    if lines_of(s, size, w) <= lines && word(s, size) - 0.3 * size <= w {
        return s.into();
    }
    let w = (w - size).max(size);
    let mut out = s[..wrap(s, size, w, lines).1].to_string();
    // one very long word
    let last = |s: &str| wide(s.rsplit(BREAKS).next().unwrap_or(s), size);
    if !s.chars().any(chinese) {
        while last(out.trim_end()) > w && out.pop().is_some() {}
    }
    format!("{}…", out.trim_end_matches([' ', ':', ',', '-', '.']))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_end_early() {
        assert_eq!(short("Inn", 30.0, 200.0, 1), "Inn");
        let s = short("Einstellungen der Computerspieler", 30.0, 240.0, 1);
        assert!(s.ends_with('…') && wide(&s, 30.0) <= 240.0, "{s}");
        assert_eq!(lines_of("one two three", 30.0, 1000.0), 1);
        assert!(lines_of("one two three", 30.0, 90.0) >= 2);
        // no spaces at all
        assert!(lines_of("从上次停下的地方继续", 30.0, 120.0) >= 3);
        assert!(wide(&short("Donaudampfschifffahrtsgesellschaft", 30.0, 200.0, 2), 30.0) <= 400.0);
    }
}

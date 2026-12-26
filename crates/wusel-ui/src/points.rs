// SPDX-License-Identifier: GPL-3.0-or-later

//! A list of which as much is shown as there is room for: whole points, in letters as large as the
//! room allows, and at the end how many more there are. An arrangement has to know this before
//! anything is measured, so the widths of the letters are estimated, rather too wide than too narrow.

use crate::{
    node::*,
    theme::{Plate, Role, TextLook, Theme},
};

/// In the last line of a text for [`Points::of`]: how many points are left out.
pub const REST: char = '\u{1}';

/// Letters can be so many times as large as usual …
const TIMES: [f32; 3] = [1.24, 1.12, 1.0];
/// … if at least so many points have room.
const ENOUGH: usize = 7;
/// Longer lines are hard to read: about so many letters of the usual width.
const LETTERS: f32 = 104.0;
/// Between two points, and between the dot and its words.
const GAP: f32 = 9.0;
const DOT: f32 = 10.0;

/// What has to be known of a theme.
#[derive(Clone, Copy, Debug)]
pub struct Letters {
    size: f32,
    line: f32,
    /// So much wider than those the estimate is made for.
    wide: f32,
    /// Around the text, on the ground named `news` (or a bubble).
    pad: (f32, f32),
}

impl Letters {
    pub fn new(theme: &Theme) -> Letters {
        let t = &theme.texts[Role::Body as usize];
        let ground = theme.named.iter().find(|l| l.0 == GROUND).map_or(theme.look(Plate::Bubble), |l| &l.1);
        Letters { size: t.size, line: t.line, wide: (t.wide / TextLook::default().wide).max(1.0), pad: (ground.pad_x, ground.pad_y) }
    }
}

/// The calm ground on which there is much to read: a look can say what it is made of (`look.news`).
const GROUND: &str = "news";
const RIM: (f32, f32) = (12.0, 10.0);

/// Puts something on that ground.
pub fn on_ground(n: Node) -> Node {
    n.plate(Plate::Bubble).look(GROUND).pad(RIM.0, RIM.1)
}

/// How much the ground takes beside and above what is on it.
pub fn rim(l: &Letters) -> (f32, f32) {
    (2.0 * (l.pad.0 + RIM.0), 2.0 * (l.pad.1 + RIM.1))
}

/// About as wide as this is.
fn wide(s: &str, size: f32) -> f32 {
    let one = |c: char| match c {
        ' ' | 'i' | 'j' | 'l' | 't' | 'f' | 'r' | '.' | ',' | ':' | ';' | '\'' | '!' | '|' | '(' | ')' | '"' | '-' | 'I' => 0.36,
        'm' | 'w' | 'M' | 'W' | '%' | '…' | '—' => 0.88,
        '\u{2e80}'.. => 1.0,
        '\u{400}'..='\u{52f}' => if c.is_uppercase() { 0.74 } else { 0.62 },
        _ if c.is_uppercase() => 0.70,
        _ => 0.55,
    };
    s.chars().map(one).sum::<f32>() * size
}

/// About how many lines it needs.
fn lines(s: &str, size: f32, w: f32) -> usize {
    let (mut lines, mut x) = (1, 0.0);
    // (Chinese can turn after every letter)
    let chinese = |c: char| c >= '\u{2e80}';
    for piece in s.split_inclusive(|c: char| c == ' ' || chinese(c)) {
        let own = wide(piece.trim_end(), size);
        if x > 0.0 && x + own > w {
            (lines, x) = (lines + 1, 0.0);
        }
        // (a very long word)
        lines += (own / w) as usize;
        x += wide(piece, size);
    }
    lines
}

/// What of a list is shown.
pub struct Points {
    shown: Vec<String>,
    rest: Option<String>,
    times: f32,
    /// How wide and high it is, in units.
    pub wide: f32,
    pub high: f32,
}

impl Points {
    /// `text`: a point in each line, the most important ones first; a line with [`REST`] in it says how
    /// many there are besides. At least one point is shown.
    pub fn of(text: &str, (w, h): (f32, f32), l: &Letters) -> Points {
        let (rest, all): (Vec<&str>, Vec<&str>) = text.lines().filter(|l| !l.is_empty()).partition(|l| l.contains(REST));
        let try_with = |times: f32| {
            let (size, line) = (l.size * times * l.wide, (l.size * times * l.line).ceil());
            let w = w.min(LETTERS * 0.5 * size);
            let words = w - wide("•", size) - DOT;
            let mut ends = Vec::new();
            let mut high = 0.0;
            for p in &all {
                high += lines(p.trim_start_matches("• "), size, words) as f32 * line + if ends.is_empty() { 0.0 } else { GAP };
                ends.push(high);
            }
            // (the last line needs its room only where something is left out)
            let more = if rest.is_empty() { 0.0 } else { GAP + line };
            let fit = |n: usize| ends[n - 1] + if n < all.len() { more } else { 0.0 } <= h;
            let n = (1..=all.len()).rev().find(|n| fit(*n)).unwrap_or(all.len().min(1));
            let high = if n == 0 { 0.0 } else { ends[n - 1] + if n < all.len() { more } else { 0.0 } };
            (n, times, w, high)
        };
        let enough = |t: &(usize, f32, f32, f32)| t.0 >= all.len().min(ENOUGH) && t.3 <= h;
        let (n, times, wide, high) = TIMES.into_iter().map(try_with).find(enough).unwrap_or_else(|| try_with(1.0));
        let left = all.len() - n;
        Points {
            shown: all[..n].iter().map(|p| p.trim_start_matches("• ").to_string()).collect(),
            rest: rest.first().filter(|_| left > 0).map(|r| r.replace(REST, &left.to_string())),
            times,
            wide,
            high,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.shown.is_empty()
    }

    pub fn node(&self) -> Node {
        let point = |p: &String| row(vec![text("•").times(self.times), rich(p).times(self.times).wide()]).gap(DOT).align(Align::Start, Align::Start).wide();
        let rest = self.rest.iter().map(|r| text(r).times(self.times));
        column(self.shown.iter().map(point).chain(rest).collect()).gap(GAP).wide()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters() -> Letters {
        Letters::new(&Theme::default())
    }

    #[test]
    fn as_many_as_there_is_room_for() {
        let all: String = (0..40).map(|n| format!("• Point {n}: carriers go round the land of others, and nobody waits at the border.\n")).collect::<String>() + "… and \u{1} more";
        let of = |w, h| Points::of(&all, (w, h), &letters());
        let (phone, desk, wall) = (of(900.0, 230.0), of(1700.0, 640.0), of(1700.0, 1200.0));
        assert!((1..=5).contains(&phone.shown.len()) && phone.shown.len() < desk.shown.len() && desk.shown.len() < wall.shown.len());
        for (p, h) in [(&phone, 230.0), (&desk, 640.0), (&wall, 1200.0)] {
            assert!(p.high <= h && p.high > h * 0.6, "{} of {h}", p.high);
            assert_eq!(p.rest, Some(format!("… and {} more", 40 - p.shown.len())));
        }
        assert!(phone.times == 1.0 && wall.times > 1.0, "larger letters where there is room");
        // one is always there, and where all of them are nothing is left out
        assert_eq!(of(300.0, 10.0).shown.len(), 1);
        let few = Points::of("• One\n• Two\n… and \u{1} more", (900.0, 400.0), &letters());
        assert_eq!((few.shown.len(), few.rest.as_deref(), few.times), (2, None, TIMES[0]));
        assert!(Points::of("", (900.0, 400.0), &letters()).is_empty());
    }

    #[test]
    fn lines_are_counted() {
        assert_eq!(lines("one two", 28.0, 1000.0), 1);
        assert!(lines("one two three", 28.0, 100.0) >= 2 && lines("从上次停下的地方继续", 28.0, 120.0) >= 3);
        assert!(lines("Donaudampfschifffahrtsgesellschaft", 28.0, 200.0) >= 2);
    }
}

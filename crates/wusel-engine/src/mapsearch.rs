//! Keyboard in the map lists (`map_search` option): typing the start of a
//! map's name jumps to it, the arrow keys, Page Up/Down, Home and End move
//! the selection.

use crate::settings_ui::Key;
use std::time::{Duration, Instant};

/// Typing pauses longer than this start a new search.
const PAUSE: Duration = Duration::from_millis(1200);

#[derive(Default)]
pub struct Search {
    typed: String,
    last: Option<Instant>,
}

impl Search {
    /// A typed character: the entry of `names` it leads to. What was typed
    /// shortly before counts too ("ma" → the first name starting with
    /// "ma"); the same letter again goes on to the next name with it.
    pub fn type_char(&mut self, c: char, names: &[String], sel: Option<usize>) -> Option<usize> {
        self.type_char_at(c, names, sel, Instant::now())
    }

    fn type_char_at(&mut self, c: char, names: &[String], sel: Option<usize>, now: Instant) -> Option<usize> {
        if c.is_control() {
            return None;
        }
        if self.last.is_none_or(|t| now.duration_since(t) > PAUSE) {
            self.typed.clear();
        }
        self.last = Some(now);
        let c = c.to_lowercase().next().unwrap_or(c);
        let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
        if self.typed.chars().all(|x| x == c) && !self.typed.is_empty() {
            // the same letter again: the next name starting with it
            let start = sel.map_or(0, |s| s + 1);
            let key = c.to_string();
            return (0..lower.len())
                .map(|k| (start + k) % lower.len())
                .find(|&i| lower[i].starts_with(&key));
        }
        self.typed.push(c);
        lower
            .iter()
            .position(|n| n.starts_with(&self.typed))
            .or_else(|| lower.iter().position(|n| n.contains(&self.typed)))
    }
}

/// The entry a navigation key moves the selection to, in a list of `len`
/// with `page` rows visible.
pub fn step(k: Key, sel: Option<usize>, len: usize, page: usize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    let last = len - 1;
    let page = page.max(1);
    Some(match (k, sel) {
        (Key::Home, _) => 0,
        (Key::End, _) => last,
        (Key::Up, None) | (Key::Down, None) | (Key::PageUp, None) | (Key::PageDown, None) => 0,
        (Key::Up, Some(s)) => s.saturating_sub(1),
        (Key::Down, Some(s)) => (s + 1).min(last),
        (Key::PageUp, Some(s)) => s.saturating_sub(page),
        (Key::PageDown, Some(s)) => (s + page).min(last),
        _ => return None,
    })
}

/// The first visible row for a list scrolled to `scroll` that must show `sel`.
pub fn scroll_to(sel: usize, scroll: usize, page: usize) -> usize {
    if sel < scroll {
        sel
    } else if sel >= scroll + page.max(1) {
        sel + 1 - page.max(1)
    } else {
        scroll
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_finds_maps() {
        let names: Vec<String> =
            ["Atlantis", "Marathon", "Mars", "Meadows", "Issos Brawl", "mountain"].iter().map(|s| s.to_string()).collect();
        let t0 = Instant::now();
        let mut s = Search::default();
        assert_eq!(s.type_char_at('m', &names, None, t0), Some(1));
        assert_eq!(s.type_char_at('a', &names, Some(1), t0), Some(1));
        assert_eq!(s.type_char_at('r', &names, Some(1), t0), Some(1));
        assert_eq!(s.type_char_at('s', &names, Some(1), t0), Some(2));
        // a pause starts anew; the same letter again goes on
        let t1 = t0 + Duration::from_secs(2);
        assert_eq!(s.type_char_at('M', &names, Some(2), t1), Some(1));
        assert_eq!(s.type_char_at('m', &names, Some(1), t1), Some(2));
        assert_eq!(s.type_char_at('m', &names, Some(2), t1), Some(3));
        assert_eq!(s.type_char_at('m', &names, Some(3), t1), Some(5));
        assert_eq!(s.type_char_at('m', &names, Some(5), t1), Some(1));
        // not at the start: anywhere in the name
        let t2 = t1 + Duration::from_secs(2);
        assert_eq!(s.type_char_at('b', &names, None, t2), Some(4));
        let t3 = t2 + Duration::from_secs(2);
        assert_eq!(s.type_char_at('z', &names, None, t3), None);
    }

    #[test]
    fn keys_move_the_selection() {
        assert_eq!(step(Key::Down, None, 10, 7), Some(0));
        assert_eq!(step(Key::Down, Some(9), 10, 7), Some(9));
        assert_eq!(step(Key::PageDown, Some(1), 10, 7), Some(8));
        assert_eq!(step(Key::PageUp, Some(3), 10, 7), Some(0));
        assert_eq!(step(Key::End, None, 10, 7), Some(9));
        assert_eq!(step(Key::Home, Some(5), 10, 7), Some(0));
        assert_eq!(step(Key::Tab, Some(5), 10, 7), None);
        assert_eq!(step(Key::Up, None, 0, 7), None);
        assert_eq!(scroll_to(9, 0, 7), 3);
        assert_eq!(scroll_to(2, 5, 7), 2);
        assert_eq!(scroll_to(6, 3, 7), 3);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What somebody in a match asked about with the button "?" or its key. The view of each game
//! fills it in with its own words; the client makes one page of it, the same for all games.

/// Something on the screen that can be pressed, or that tells something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Where, in pixels of the window: x, y, width and height. Nothing there: only words.
    pub at: [f32; 4],
    pub name: String,
    /// What it does, if the name does not say it.
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// Counted from 1; `None`: somebody who watches.
    pub player: Option<u8>,
    /// Of the window (x, y, width and height), theirs who asked.
    pub area: [u32; 4],
    /// The name of the window or page that is open there, if one is.
    pub open: String,
    /// What is on the screen now, in the order of reading.
    pub seen: Vec<Seen>,
    /// The name of a building's kind in the rules, if its window is open.
    pub house: Option<String>,
    /// What the match asks of the player: titles (or nothing) and texts.
    pub goal: Vec<(String, String)>,
    /// The messages of the match with their time in seconds, if it is known; the oldest first.
    pub log: Vec<(Option<u32>, String)>,
}

impl Asked {
    /// Something in a view that begins at `area` and is drawn `scale` times as large as it
    /// counts. What has no name is left out, and so is what was named already.
    pub fn see(&mut self, [x, y, w, h]: [f32; 4], scale: f32, name: &str, note: &str) {
        let name = name.trim();
        if name.is_empty() || self.seen.iter().any(|s| s.name == name && s.note == note) {
            return;
        }
        let (left, top) = (self.area[0] as f32, self.area[1] as f32);
        let at = [left + x * scale, top + y * scale, w * scale, h * scale];
        self.seen.push(Seen { at, name: name.into(), note: note.trim().into() });
    }

    /// Only words.
    pub fn say(&mut self, name: &str, note: &str) {
        self.see([0.0; 4], 1.0, name, note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_those_of_the_window() {
        let mut a = Asked { area: [100, 50, 800, 600], ..Asked::default() };
        a.see([10.0, 20.0, 32.0, 32.0], 2.0, " Map ", "");
        a.see([60.0, 20.0, 32.0, 32.0], 2.0, "Map", "");
        a.see([60.0, 20.0, 32.0, 32.0], 2.0, "", "nameless");
        assert_eq!(a.seen, [Seen { at: [120.0, 90.0, 64.0, 64.0], name: "Map".into(), note: String::new() }]);
    }
}

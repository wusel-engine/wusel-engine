// SPDX-License-Identifier: GPL-3.0-or-later
//! Which page is in which house. A page keeps the picture of the one before
//! if both are in the same room.

use std::rc::Rc;
use std::sync::LazyLock;
use wusel_ui::scene::{Cover, Scene};
use wusel_ui::screen::Room;

/// Name of the picture, and the pages.
const ROOMS: [(&str, &[&str]); 15] = [
    ("harbour", &["campaigns", "campaign", "briefing"]),
    ("hall", &["free", "map", "maps", "starts", "repeat", "modes", "tribe"]),
    ("armoury", &["ranked", "duel"]),
    ("inn", &["people", "players", "online", "seat"]),
    ("store", &["saves", "result", "chains", "help", "book"]),
    ("tower", &["replays"]),
    ("terrace", &["editor", "new-map", "generator", "map-key", "symmetry"]),
    ("stall", &["library", "sources"]),
    ("lab", &["minds", "mind"]),
    ("toolmaker", &["options", "topic", "first-day", "preset", "presets", "numbers", "balance", "controls", "report"]),
    ("treasury", &["honours"]),
    ("garden", &["credits", "extras"]),
    ("beach", &["news"]),
    ("gate", &["files", "welcome"]),
    ("road", &["loading"]),
];

/// The names of all rooms.
pub fn names() -> impl Iterator<Item = &'static str> {
    ROOMS.iter().map(|r| r.0)
}

/// The room of a page. Pages nobody told this skin about are at the road.
pub fn of(kind: &str) -> usize {
    ROOMS.iter().position(|r| r.1.contains(&kind)).unwrap_or(ROOMS.len() - 1)
}

/// Windows with fewer units than this from top to bottom have the names and signs beside the boards
/// and not on the beam above them.
pub const LOW: f32 = 830.0;

/// Where the picture of a room ends, of 1080 lines.
pub const END: f32 = 1960.0;

/// The room as a picture behind its pages: it ends in the middle of a wall, [`END`] of 1080 lines
/// wide, and narrower windows show its left part. In wider ones the house has a second bay behind
/// that wall, the same turned round. (The land beyond it in the file is not shown.) In the evening
/// it is dark, but for what its lamps light up.
/// Low windows have boards up to the edge: there the room goes up to it, too, and what is too much
/// goes at the top (the beam).
fn scene(name: &str) -> Scene {
    let same = format!("picture = village.{name}\ndusk = 4a5088\nlamps = village.{name}-lamps\nfade = 0.15 0.3");
    let text = format!("[layout all]\n{same}\npart = 0 0 {END} 1080\nbeside = mirrored\nanchor = 0 0\nkeep = 0 0 1 1\nleast = 0 {LOW}\n[layout low]\n{same}\npart = 0 0 {END} 1080\nanchor = 0 1\nkeep = 0 1079 1 1\nmost = 0 {LOW}");
    // the text belongs to the program: a mistake shows in the tests
    Scene::read(name, &text).unwrap_or_else(|e| {
        eprintln!("room {name}: {e}");
        Scene::default()
    })
}

/// Where the picture of a room lies in this window.
pub fn cover(room: &Room) -> Cover {
    static ANY: LazyLock<Scene> = LazyLock::new(|| scene("road"));
    let n = ANY.choose(room).unwrap_or_else(|| ANY.nearest(room.screen));
    ANY.layouts[n].cover(room.screen)
}

pub fn scenes() -> Vec<Rc<Scene>> {
    ROOMS.iter().map(|r| Rc::new(scene(r.0))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_room_has_one_picture() {
        for (s, r) in scenes().iter().zip(ROOMS) {
            assert_eq!(s.layouts.len(), 2, "{}", r.0);
            assert_eq!(s.check(), Vec::<String>::new());
            assert_eq!(s.pictures(), [format!("village.{}", r.0), format!("village.{}-lamps", r.0)]);
        }
        assert_eq!(names().nth(of("campaign")), Some("harbour"));
        assert_eq!(names().nth(of("something new")), Some("road"));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Which page is in which house. A page keeps the picture of the one before
//! if both are in the same room.

use std::rc::Rc;
use wusel_ui::scene::Scene;

/// Name of the picture, and the pages.
const ROOMS: [(&str, &[&str]); 15] = [
    ("harbour", &["campaigns", "campaign"]),
    ("hall", &["free", "map", "maps", "starts", "repeat", "tribe"]),
    ("armoury", &["ranked"]),
    ("inn", &["people", "online", "seat"]),
    ("store", &["saves", "result"]),
    ("tower", &["replays"]),
    ("terrace", &["editor", "new-map", "generator", "symmetry"]),
    ("stall", &["library"]),
    ("lab", &["minds", "mind"]),
    ("toolmaker", &["options", "preset", "presets", "numbers", "controls"]),
    ("treasury", &["honours"]),
    ("garden", &["credits"]),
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

/// The room as a picture behind its pages: 2400 x 1080, of which narrower
/// windows show the left part. In the evening it is dark, but for what its
/// lamps light up.
fn scene(name: &str) -> Scene {
    let text = format!(
        "[layout all]\npicture = village.{name}\ndusk = 4a5088\nlamps = village.{name}-lamps\nsize = 2400 1080\nanchor = 0 0\nkeep = 0 0 1 1\nleast = 0 0\nfade = 0.15 0.3"
    );
    // the text belongs to the program: a mistake shows in the tests
    Scene::read(name, &text).unwrap_or_else(|e| {
        eprintln!("room {name}: {e}");
        Scene::default()
    })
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
            assert_eq!(s.layouts.len(), 1, "{}", r.0);
            assert_eq!(s.check(), Vec::<String>::new());
            assert_eq!(s.pictures(), [format!("village.{}", r.0), format!("village.{}-lamps", r.0)]);
        }
        assert_eq!(names().nth(of("campaign")), Some("harbour"));
        assert_eq!(names().nth(of("something new")), Some("road"));
    }
}

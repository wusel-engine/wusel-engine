// SPDX-License-Identifier: GPL-3.0-or-later
//! Which page is in which house. A page keeps the picture of the one before
//! if both are in the same room.

use std::rc::Rc;
use wusel_ui::scene::Scene;

/// Name of the picture, how bright each colour of it is in the evening, and
/// the pages.
const ROOMS: [(&str, &str, &[&str]); 15] = [
    ("harbour", "8c86a8", &["campaigns", "campaign"]),
    ("hall", "a88c86", &["free", "map", "maps", "starts", "tribe"]),
    ("armoury", "a08a90", &["ranked"]),
    ("inn", "b89478", &["people", "online", "seat"]),
    ("store", "9c8c98", &["saves", "result"]),
    ("tower", "7c7ca8", &["replays"]),
    ("terrace", "7c7ca8", &["editor", "new-map", "generator"]),
    ("stall", "8480a4", &["library"]),
    ("lab", "9c8c98", &["minds", "mind"]),
    ("toolmaker", "a88c80", &["options", "presets", "numbers", "controls"]),
    ("treasury", "a88c86", &["honours"]),
    ("garden", "7c7ca8", &["credits"]),
    ("beach", "7c7ca8", &["news"]),
    ("gate", "8480a4", &["files", "welcome"]),
    ("road", "7c7ca8", &["loading"]),
];

/// The names of all rooms.
pub fn names() -> impl Iterator<Item = &'static str> {
    ROOMS.iter().map(|r| r.0)
}

/// The room of a page. Pages nobody told this skin about are at the road.
pub fn of(kind: &str) -> usize {
    ROOMS.iter().position(|r| r.2.contains(&kind)).unwrap_or(ROOMS.len() - 1)
}

/// The room as a picture behind its pages: 2400 x 1080, of which narrower
/// windows show the left part.
fn scene((name, dusk, _): &(&str, &str, &[&str])) -> Scene {
    let c = [&dusk[..2], &dusk[2..4], &dusk[4..]].map(|c| u8::from_str_radix(c, 16).unwrap_or(160));
    let text = format!("[layout all]\npicture = village.{name}\nsize = 2400 1080\nanchor = 0 0\nkeep = 0 0 1 1\nleast = 0 0\nfade = 0.15 0.3");
    match Scene::read(name, &text) {
        Ok(mut s) => {
            s.layouts.iter_mut().for_each(|l| l.dusk = c);
            s
        }
        // the text belongs to the program: a mistake shows in the tests
        Err(e) => {
            eprintln!("room {name}: {e}");
            Scene::default()
        }
    }
}

pub fn scenes() -> Vec<Rc<Scene>> {
    ROOMS.iter().map(|r| Rc::new(scene(r))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_room_has_one_picture() {
        for (s, r) in scenes().iter().zip(ROOMS) {
            assert_eq!(s.layouts.len(), 1, "{}", r.0);
            assert_eq!(s.check(), Vec::<String>::new());
            assert_eq!(s.pictures(), [format!("village.{}", r.0)]);
            assert_ne!(s.layouts[0].dusk, [255; 3]);
        }
        assert_eq!(names().nth(of("campaign")), Some("harbour"));
        assert_eq!(names().nth(of("something new")), Some("road"));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! A skin for every page outside a match: a settlement. The start page is the
//! village itself, every way to go is a house in it, and each page is a room
//! of one of these houses with boards for what the page is about.
//!
//! ```no_run
//! use std::rc::Rc;
//! use wusel_skin_village::Village;
//! use wusel_ui::{screen::Screen, skin::Skin, text::Fonts, ui::Ui};
//! # let fonts = Fonts::default();
//! let skin: Rc<dyn Skin> = Rc::new(Village::new());
//! let mut ui = Ui::new(skin, fonts, Screen::new(2560.0, 1440.0));
//! ```
//!
//! What the application gives: the fonts `regular`, `bold` and `chinese` (for
//! what [Alegreya](Skin::fonts) does not have) and pictures of maps. Sounds
//! have the names `wood-focus`, `wood-press`, `wood-change`, `wood-back`,
//! `wood-key`, `wood-refused` and `wood-note`.
//!
//! All pictures are made with Blender from `art/menu/village`, see there.
//!
//! | Module | What |
//! |---|---|
//! | [`start`] | the village: a board before each house |
//! | [`rooms`] | which page is in which house |
//! | [`compose`], [`pieces`] | how any page is put on the boards of its room |
//! | [`measure`] | how much room words need |
#![forbid(unsafe_code)]

pub mod color;
pub mod compose;
pub mod measure;
mod pictures;
pub mod pieces;
pub mod rooms;
pub mod start;

use std::{borrow::Cow, rc::Rc};
use wusel_input::draw::Image;
use wusel_ui::{
    files::{self, Bytes},
    node::Node,
    page::Page,
    scene::Scene,
    screen::Room,
    skin::{Backdrop, Go, Skin},
    theme::Theme,
};

pub struct Village {
    theme: Theme,
    rooms: Vec<Rc<Scene>>,
    village: Rc<Scene>,
}

impl Default for Village {
    fn default() -> Self {
        Self::new()
    }
}

impl Village {
    pub fn new() -> Village {
        let mut theme = Theme::default();
        // the file belongs to the program: a mistake shows in the tests
        if let Err(e) = theme.read(include_str!("village.theme")) {
            eprintln!("village.theme, {e}");
        }
        let village = Scene::read("village", include_str!("village.scene")).unwrap_or_else(|e| {
            eprintln!("village.scene, {e}");
            Scene::default()
        });
        Village { theme, rooms: rooms::scenes(), village: Rc::new(village) }
    }
}

/// Names and sizes of the frames, without reading them: for tests at which
/// nobody looks.
pub fn frame_sizes() -> Vec<(String, u32, u32)> {
    let one = |(name, file): &pictures::File| files::size(file).map(|(w, h)| (format!("village.{name}"), w, h));
    pictures::FRAMES.iter().filter_map(one).collect()
}

impl Skin for Village {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // bars over a land that is worked on: the usual ones, in this look
        if matches!(&*page.kind, "land" | "choosing" | "files") {
            return None;
        }
        if matches!(&*page.kind, "choose" | "seat" | "message" | "behind") {
            return Some(compose::sheet(page, room));
        }
        let start = if &*page.kind == "start" { start::arrange(&self.village, page, room) } else { None };
        Some(start.unwrap_or_else(|| compose::Maker::new(page, room).compose()))
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        match &*page.kind {
            "land" | "choosing" => Backdrop::Live,
            "start" => Backdrop::Scene(self.village.clone()),
            kind => self.rooms.get(rooms::of(kind)).map_or(Backdrop::Live, |s| Backdrop::Scene(s.clone())),
        }
    }

    fn go(&self, _from: &str, _to: &str) -> Go {
        Go::Fade
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        vec![
            ("alegreya".into(), Cow::Borrowed(include_bytes!("../assets/Alegreya-ExtraBold.ttf"))),
            ("alegreya-sans".into(), Cow::Borrowed(include_bytes!("../assets/AlegreyaSans-Medium.ttf"))),
            ("alegreya-sans-bold".into(), Cow::Borrowed(include_bytes!("../assets/AlegreyaSans-Bold.ttf"))),
        ]
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        pictures::FRAMES
            .iter()
            .filter_map(|(name, file)| match files::decode(file) {
                Ok((w, h, rgba)) => Some((format!("village.{name}"), Image { w, h, rgba })),
                Err(e) => {
                    eprintln!("{name}: {e}");
                    None
                }
            })
            .collect()
    }

    fn files(&self) -> Vec<(String, Bytes)> {
        pictures::LARGE.iter().map(|(name, file)| (format!("village.{name}"), Cow::Borrowed(*file))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_data_has_no_mistakes() {
        assert_eq!(Theme::default().read(include_str!("village.theme")), Ok(()));
        let s = Scene::read("village", include_str!("village.scene")).unwrap();
        assert_eq!(s.check(), Vec::<String>::new());
    }

    #[test]
    fn every_picture_that_is_named_is_there() {
        let v = Village::new();
        let (frames, large) = (frame_sizes(), v.files());
        let mut named: Vec<String> = v.rooms.iter().chain([&v.village]).flat_map(|s| s.pictures().into_iter().map(String::from).collect::<Vec<_>>()).collect();
        for l in &v.theme.looks {
            named.extend([&l.picture, &l.picture_focus, &l.picture_chosen, &l.picture_down].into_iter().filter(|p| !p.is_empty()).cloned());
        }
        for n in named {
            assert!(frames.iter().any(|f| f.0 == n) || large.iter().any(|f| f.0 == n), "{n}");
        }
        for (n, f) in &large {
            assert!(files::size(f).is_some_and(|s| s.0 > 0), "{n}");
        }
    }
}

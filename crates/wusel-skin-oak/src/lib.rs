// SPDX-License-Identifier: GPL-3.0-or-later

//! A skin for every page outside a match: the carpenter's work. Beams, boards
//! and signs of oak stand before the running match; what is written on them
//! is burnt into the wood, painted or gilded; settlers sit on the beams, and
//! a lantern hangs beside whatever has the focus.
//!
//! ```no_run
//! use std::rc::Rc;
//! use wusel_skin_oak::Oak;
//! use wusel_ui::{screen::Screen, skin::Skin, text::Fonts, ui::Ui};
//! # let fonts = Fonts::default();
//! let skin: Rc<dyn Skin> = Rc::new(Oak::new());
//! let mut ui = Ui::new(skin, fonts, Screen::new(2560.0, 1440.0));
//! ```
//!
//! What the application gives: the fonts `regular`, `bold` and `chinese` (for
//! what [Vollkorn and Alegreya Sans](Skin::fonts) do not have), the running
//! match behind the page, and pictures of maps.
//!
//! | Module | What |
//! |---|---|
//! | [`pieces`] | the pictures: every board, beam, chain and settler by itself |
//! | [`wares`] | what is put together from them: buttons, planks, cards |
//! | [`hall`] | how any page hangs from its beam |
//! | `start`, `party` | the start page, and who is here |
#![forbid(unsafe_code)]

mod files;
pub mod hall;
mod life;
mod party;
pub mod pieces;
mod start;
pub mod wares;

use std::borrow::Cow;
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{List, Pic},
    node::{Id, Node, id},
    page::Page,
    screen::Room,
    skin::Skin,
    theme::{PLATES, Theme},
};

/// The games on the page about them, and the sign each has.
const GAMES: [(&str, &str); 5] = [("folder:s1", "free"), ("folder:s2", "campaigns"), ("folder:s3", "maps"), ("folder:s4", "ranked"), ("folder:wl", "online")];

pub struct Oak {
    theme: Theme,
}

impl Default for Oak {
    fn default() -> Self {
        Self::new()
    }
}

impl Oak {
    pub fn new() -> Oak {
        Oak::with(include_str!("oak.theme"))
    }

    /// With another theme file, to try one.
    pub fn with(text: &str) -> Oak {
        let mut theme = Theme::default();
        // our own file belongs to the program: a mistake shows in the tests
        if let Err(e) = theme.read(text) {
            eprintln!("oak.theme, {e}");
        }
        for (plate, _) in PLATES {
            let look = &mut theme.looks[plate as usize];
            let Some(p) = look.picture.strip_prefix("oak.").and_then(pieces::piece) else { continue };
            // both ends of a board keep their nails, its height is free
            let edge = p.edges[0].max(p.edges[1]).max(p.edges[2]).min(p.h / 2.0 - 2.0);
            (look.edge, look.edge_scale, look.shadow) = ((p.room + edge) * p.scale, 1.0 / p.scale, p.room);
        }
        Oak { theme }
    }
}

impl Skin for Oak {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // bars over a land that is worked on: the usual ones, in this look
        // (and the page about the games, with large letters for whoever sees it first)
        if matches!(&*page.kind, "land" | "choosing" | "files") {
            return None;
        }
        let make = hall::Maker::new(page, room, &self.theme);
        let own = match &*page.kind {
            "choose" | "seat" | "message" | "behind" => return Some(hall::sheet(page, room, &self.theme)),
            "start" => make.start(),
            "loading" => make.loading(),
            _ => None,
        };
        Some(own.unwrap_or_else(|| make.compose()))
    }

    fn emblem(&self, of: Id, _there: bool) -> Option<Pic> {
        let (_, name) = GAMES.iter().find(|g| id(g.0) == of)?;
        Some(id(&format!("oak.emblem-{name}")).into())
    }

    /// The settlers at their work.
    fn alive(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        life::go_on(list, now, calm)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        vec![
            ("vollkorn".into(), Cow::Borrowed(include_bytes!("../../wusel-skin-storybook/assets/Vollkorn-Black.ttf"))),
            ("alegreya".into(), Cow::Borrowed(include_bytes!("../assets/AlegreyaSans-Bold.ttf"))),
            ("alegreya-strong".into(), Cow::Borrowed(include_bytes!("../assets/AlegreyaSans-ExtraBold.ttf"))),
        ]
    }

    /// Reads them anew each time (a skin that is not worn needs no memory).
    fn pictures(&self) -> Vec<(String, Image)> {
        pieces::pictures()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_has_no_mistakes() {
        let mut t = Theme::default();
        assert_eq!(t.read(include_str!("oak.theme")), Ok(()));
        let names = |l: &wusel_ui::theme::Look| [l.picture.clone(), l.picture_focus.clone(), l.picture_chosen.clone(), l.picture_down.clone()];
        for n in t.looks.iter().flat_map(names).chain([t.marker.picture.clone(), t.marker.glow.clone()]).filter(|n| !n.is_empty()) {
            assert!(n.strip_prefix("oak.").and_then(pieces::piece).is_some(), "{n}");
        }
    }
}

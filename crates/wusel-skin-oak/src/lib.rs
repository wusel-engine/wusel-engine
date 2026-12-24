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

use std::{borrow::Cow, cell::Cell};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{List, Pic},
    node::{Id, Node, id, stack},
    page::Page,
    screen::Room,
    skin::{Backdrop, Skin},
    theme::{Plate, Theme},
};

/// The games on the page about them, and the sign each has.
const GAMES: [(&str, &str); 5] = [("folder:s1", "free"), ("folder:s2", "campaigns"), ("folder:s3", "maps"), ("folder:s4", "ranked"), ("folder:wl", "online")];
/// The frame of gold around what has the focus, compared to the one that was made.
const GOLD: f32 = 1.3;

pub struct Oak {
    theme: Theme,
    /// How much of a match was to be seen behind the pages, as last told.
    seen: Cell<f32>,
    /// That for the picture that is made now. Over a map that is worked on, or
    /// in a match, nobody tells it: our own land must not cover that.
    told: Cell<Option<f32>>,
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
        for look in theme.looks.iter_mut().chain(theme.named.iter_mut().map(|n| &mut n.1)) {
            let Some(p) = pieces::of(&look.picture) else { continue };
            // both ends of a board keep their nails; of a long one comes only a part
            (look.edges, look.edge_scale, look.shadow) = (Some(p.sides()), 1.0 / p.scale, p.room);
            if look.repeat.is_empty() {
                look.repeat = "x".into();
            }
            look.evening = Some(life::evening(p.name));
        }
        if let Some(p) = pieces::of(&theme.ring_picture) {
            // its shadow lies outside
            theme.ring_edges = Some(p.sides());
            theme.ring_scale = GOLD / p.scale;
            // (it grows outwards: words come close to its inside)
            theme.ring_gap += p.room * GOLD + 3.0;
        }
        Oak { theme, seen: Cell::new(0.0), told: Cell::new(None) }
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
        let made = own.unwrap_or_else(|| make.compose());
        // (once there is a match the next page does without it)
        let bare = self.seen.get() < 1.0 && self.backdrop(page) == Backdrop::Live;
        let all = if bare { stack(vec![wares::full(life::LAND).bleed(), made]).fill() } else { made };
        // (no paper around it if it is shown as a sheet over a map: it has its boards)
        Some(all.plate(Plate::Page))
    }

    fn ground(&self, room: &Room, high: f32) -> Option<Node> {
        let posts = hall::Stand::of(room).below(high);
        // (the same land goes on)
        let land = (self.seen.get() < 1.0).then(|| wares::full(life::LAND).bleed());
        let all: Vec<Node> = land.into_iter().chain(posts).collect();
        (!all.is_empty()).then(|| stack(all).fill())
    }

    /// Whoever comes for the first time has no match yet: our own land.
    fn backdrop(&self, page: &Page) -> Backdrop {
        if matches!(&*page.kind, "files" | "welcome") { Backdrop::Picture(life::LAND.into()) } else { Backdrop::Live }
    }

    fn behind(&self, seen: f32) {
        self.seen.set(seen);
        self.told.set(Some(seen));
    }

    /// Between the board and the toys of the start page.
    fn window(&self) -> Option<(f32, f32)> {
        Some((0.38, 0.47))
    }

    fn emblem(&self, of: Id, _there: bool) -> Option<Pic> {
        let (_, name) = GAMES.iter().find(|g| id(g.0) == of)?;
        Some(id(&format!("oak.emblem-{name}")).into())
    }

    /// The settlers at their work.
    fn alive(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        life::go_on(list, now, calm, self.told.take().unwrap_or(1.0), self.theme.off)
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

    fn files(&self) -> Vec<(String, wusel_ui::files::Bytes)> {
        pieces::files()
    }

    fn first(&self, page: &Page, _room: &Room) -> Vec<String> {
        pieces::first(&page.kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_that_is_worked_on_is_not_covered() {
        let page = || {
            let mut l = List { hour: 12.0, ..List::default() };
            l.picture(id(life::LAND), wusel_ui::geom::Rect::new(0.0, 0.0, 1920.0, 1080.0), 0.0, [255; 4]);
            l
        };
        let look = Oak::new();
        let lands = |l: &mut List| {
            look.alive(l, 0.0, true);
            l.cmds.len()
        };
        look.behind(0.0);
        assert_eq!(lands(&mut page()), 1, "no match in the menu");
        assert_eq!(lands(&mut page()), 0, "nobody said so: a map or a match is there");
    }

    #[test]
    fn the_theme_has_no_mistakes() {
        let mut t = Theme::default();
        assert_eq!(t.read(include_str!("oak.theme")), Ok(()));
        let names = |l: &wusel_ui::theme::Look| [l.picture.clone(), l.picture_focus.clone(), l.picture_chosen.clone(), l.picture_down.clone()];
        for n in t.looks.iter().flat_map(names).chain([t.marker.picture.clone(), t.marker.glow.clone(), t.ring_picture.clone(), t.token.picture.clone()]).filter(|n| !n.is_empty()) {
            assert!(pieces::of(&n).is_some(), "{n}");
        }
    }
}

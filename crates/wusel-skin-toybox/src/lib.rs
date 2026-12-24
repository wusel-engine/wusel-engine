// SPDX-License-Identifier: GPL-3.0-or-later

//! The skin "toy box": big thick pieces that lie on the running match, and
//! little settlers who stand, sit and wave on them.
//!
//! ```no_run
//! # fn f(ui: &mut wusel_ui::ui::Ui) {
//! let detail = ui.screen().unit();
//! ui.wear(std::rc::Rc::new(wusel_skin_toybox::Toybox::new("Wusel Engine", detail)));
//! # }
//! ```
//!
//! * White is where somebody is, yellow what is chosen, green go or done.
//!   Other strong colours are a game or a player.
//! * `Skin::alive` lets the settlers wave, blink and arrive; without it they
//!   stand still.
//! * All pictures are drawn when somebody asks for them ([`pieces`]), for the size
//!   of this screen; the settlers are in [`folk`].
//! * Sounds are names in `toybox.theme`; the client plays them. Everything is
//!   wood: `toybox.tick` a light touch (somebody goes on), `toybox.clack` a
//!   piece put down (pressed), `toybox.click` two small pieces (a value
//!   changes), `toybox.slide` a piece pushed away (back), `toybox.tap` a
//!   letter, `toybox.knock` a dull one (not possible now), `toybox.bell` a
//!   small bell (news).
//! * Pages: `pages.rs` has the start page, campaigns, the way through one
//!   campaign, the places of a match and the options; everything else, also
//!   pages this skin has never heard of, is arranged by its general rules.
#![forbid(unsafe_code)]

mod alive;
pub mod folk;
pub mod looks;
mod pages;
pub mod pieces;
pub mod raster;

use pieces::BLOCKS;
use std::{borrow::Cow, cell::RefCell};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{List, State},
    geom::Rect,
    node::Node,
    page::Page,
    screen::Room,
    skin::{Go, Skin},
    theme::{Plate, Theme},
};

const BOLD: &[u8] = include_bytes!("../assets/Rubik-Bold.ttf");
const BLACK: &[u8] = include_bytes!("../assets/Rubik-Black.ttf");
const THEME: &str = include_str!("toybox.theme");

pub struct Toybox {
    theme: Theme,
    /// Pixels per unit the pictures are drawn for.
    detail: f32,
    /// The name of the game; a start page with this title gets the logo.
    name: String,
    /// Width of the logo in units, 0: there is none.
    logo: f32,
    tellers: looks::Tellers,
    alive: RefCell<alive::Alive>,
    /// How wide letters of the text on buttons are, in parts of its size.
    letters: Vec<f32>,
}

impl Toybox {
    /// `name`: of the game, for its logo on the start page. `detail`:
    /// `Screen::unit()`; on a much larger or smaller screen make a new skin.
    pub fn new(name: &str, detail: f32) -> Toybox {
        let detail = detail.clamp(0.05, 2.0);
        let mut theme = Theme::default();
        if let Err(e) = theme.read(THEME) {
            debug_assert!(false, "toybox.theme, {e}");
        }
        let scale = 1.0 / detail;
        for b in &BLOCKS {
            let plate = wusel_ui::theme::PLATES.iter().find(|p| p.1 == b.name).map(|p| p.0);
            if let Some(p) = plate {
                let l = &mut theme.looks[p as usize];
                (l.edge, l.edge_scale) = (pieces::edge(b, detail) as f32, scale);
            }
        }
        let l = &mut theme.looks[Plate::Bar as usize];
        (l.edge, l.edge_scale) = (pieces::toy_edge(detail) as f32, scale);
        // the whole stone, stretched over its place
        let l = &mut theme.looks[Plate::Page as usize];
        (l.edge, l.edge_scale) = ((pieces::STONE.0.min(pieces::STONE.1) * detail / 2.0).floor(), scale);
        Toybox {
            theme,
            detail,
            name: name.into(),
            logo: pieces::logo_size(BLACK, name, detail).map_or(0.0, |s| s.0 as f32 / detail),
            tellers: looks::Tellers::new(),
            alive: RefCell::new(alive::Alive::new()),
            letters: pieces::advances(BOLD),
        }
    }

    /// About how wide a text is, in parts of the size of its letters.
    pub(crate) fn wide(&self, s: &str) -> f32 {
        s.chars().map(|c| self.letters.get(c as usize).copied().unwrap_or(1.0)).sum()
    }

}

impl Skin for Toybox {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // bars over a land that is worked on: the usual ones, in this look
        // (and the page about the games, with large letters for whoever sees it first)
        if matches!(&*page.kind, "land" | "choosing" | "files") {
            return None;
        }
        Some(pages::arrange(self, page, room))
    }

    fn go(&self, _from: &str, _to: &str) -> Go {
        Go::Own(0)
    }

    /// The settlers wave, blink and arrive. 0: something moves right now.
    fn alive(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        self.alive.borrow_mut().pass(list, now, calm)
    }

    /// Pieces are put down on the table: the new page drops in and settles,
    /// the old one is pushed off to the side it came from.
    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        if go != Go::Own(0) {
            return wusel_ui::skin::motion(go, t, leaving, back, screen);
        }
        let side = if back { -1.0 } else { 1.0 };
        if leaving {
            let t = (t * 1.8).min(1.0);
            return State { dx: -side * screen.w * 0.4 * t * t, alpha: 1.0 - t * t, ..State::default() };
        }
        // comes a little late, goes a little too far, and settles
        let t = ((t - 0.12) / 0.88).max(0.0);
        let u = t - 1.0;
        let e = 1.0 + 2.2 * u * u * u + 1.2 * u * u;
        let scale = 0.94 + 0.06 * e;
        let (cx, cy) = screen.center();
        State {
            scale,
            dx: side * screen.w * 0.35 * (1.0 - e) + cx * (1.0 - scale),
            dy: cy * (1.0 - scale),
            alpha: (t * 3.0).min(1.0),
            ..State::default()
        }
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        vec![("toybox-bold".into(), BOLD.into()), ("toybox-black".into(), BLACK.into())]
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        let mut all = pieces::all(BLACK, self.detail);
        all.extend(pieces::logo(BLACK, &self.name, self.detail).map(|i| ("toy.logo".to_string(), i)));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// The pages need its width before it is drawn.
    #[test]
    fn the_logo_is_as_wide_as_the_pages_think() {
        for detail in [0.67, 1.0, 1.7] {
            let s = Toybox::new("Wusel Engine", detail);
            let logo = s.pictures().into_iter().find(|p| p.0 == "toy.logo").unwrap().1;
            assert!(s.logo > 300.0 && s.logo == logo.w as f32 / detail, "{} {}", s.logo, logo.w);
        }
    }

    /// `cargo test --release -- made_quickly --nocapture` says how quickly.
    #[test]
    fn it_is_made_quickly() {
        for detail in [0.67, 1.0, 2.0] {
            let time = || {
                let begin = Instant::now();
                let s = Toybox::new("Wusel Engine", detail);
                assert!(!s.pictures().is_empty());
                begin.elapsed().as_millis()
            };
            let best = (0..3).map(|_| time()).min().unwrap_or(0);
            println!("{detail} pixels per unit: {best} ms");
            // tests are not built for speed, and other programs may be busy
            assert!(best < 6000);
        }
    }
}

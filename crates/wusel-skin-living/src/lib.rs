// SPDX-License-Identifier: GPL-3.0-or-later

//! *The living map*, a skin for `wusel-ui`: the menu is the world. What can
//! be chosen are places on a map that lives, campaigns are islands in one
//! sea, missions are stops along a road, and players are banners on the map
//! they will play. Texts are ink on morning mist.
//!
//! ```
//! use std::rc::Rc;
//! use wusel_skin_living::Living;
//! use wusel_ui::{node::id, page::*, screen::Screen, text::Fonts, ui::Ui};
//!
//! let mut ui = Ui::new(Rc::new(Living::new()), Fonts::default(), Screen::new(1920.0, 1080.0));
//! let places = vec![Item { rank: Rank::Main, ..Item::new("free", "Free play") }];
//! ui.open(Page::new("start", "start", "Wusel Engine").with("main", Body::Items(Items::new("places", places))));
//! ui.paint(0.0);
//! assert!(ui.live() && ui.rect(id("free")).is_some());
//! ```
//!
//! # One sign for "you are here"
//!
//! | What one sees | What it means |
//! |---|---|
//! | a bare pole or peg | can be chosen |
//! | a red flag on it, sunlight around it | somebody is here |
//! | a golden pennant, a red line below | chosen before |
//! | mist over it | not yet, or its files are missing |
//!
//! So the focus is shown by shape and size, not by colour alone. With several
//! people at one screen the toolkit adds a rope and a number in the colour of
//! each of them.
//!
//! # Pages
//!
//! `start`, `campaigns`, `campaign` and `free` have an arrangement of their
//! own where there is room for it. All other pages, also those nobody has
//! thought of yet, are laid on a bank of mist by the same rules (see
//! `general`): what the page is about on the left, what it says about it
//! and the large flag that does it on the right, ways to go at the foot. What
//! has no room is behind a button with the id `behind:<slot>`, or `behind:*`
//! for several.
//!
//! The world behind the pages is drawn by the application ([`Backdrop::Live`])
//! except on `campaigns`, and on `free` when the page has a picture of the
//! map: there it is the sea of this skin.
//!
//! # Sounds
//!
//! Only their names are here:
//!
//! | Name | When | What it should be |
//! |---|---|---|
//! | `living.cloth` | the focus moves | a flag snaps once in the wind, very short and quiet |
//! | `living.plant` | something is pressed | a pole is pushed into the ground |
//! | `living.peg` | a value changes | a wooden peg |
//! | `living.sail` | back | a sail is taken in |
//! | `living.tick` | a letter is typed | a finger on wood |
//! | `living.dull` | not possible | a dull knock |
//! | `living.horn` | a message | a horn, far away |
//!
//! # Pictures
//!
//! All of them are painted by this crate when the skin is put on; their names
//! begin with `living.`. Nothing comes from a game.
#![forbid(unsafe_code)]

mod figures;
mod frames;
mod pages;
mod pen;
mod sea;

use pen::Pen;
use std::borrow::Cow;
use wusel_input::draw::Image;
use wusel_ui::{
    draw::State,
    geom::Rect,
    node::Node,
    page::{Body, Page},
    screen::Room,
    skin::{Backdrop, Go, Skin, motion},
    theme::{Plate, Theme},
};

/// Frames: their corners and how far they reach out of what they are around,
/// in units, and their pixels per unit.
const FRAMES: [(Plate, f32, f32, f32); 12] = [
    (Plate::Bar, frames::PLACE_EDGE, frames::PLACE_OUT, frames::FINE),
    (Plate::Button, frames::ROW_EDGE, frames::ROW_OUT, frames::FINE),
    (Plate::Row, frames::ROW_EDGE, frames::ROW_OUT, frames::FINE),
    (Plate::Main, frames::SAIL_EDGE, frames::SAIL_OUT, frames::FINE),
    (Plate::Card, frames::CARD_EDGE, frames::CARD_OUT, frames::FINE),
    (Plate::Quiet, frames::TAB_EDGE, 0.0, frames::FINE),
    (Plate::Tab, frames::TAB_EDGE, 0.0, frames::FINE),
    (Plate::Field, frames::SLIP_EDGE, frames::SLIP_OUT, frames::FINE),
    (Plate::Key, frames::SLIP_EDGE, frames::SLIP_OUT, frames::FINE),
    (Plate::Bubble, frames::SLIP_EDGE, frames::SLIP_OUT, frames::FINE),
    (Plate::Strip, frames::LIT_EDGE, frames::LIT_OUT, frames::FINE),
    // stops on a road have a size of their own
    (Plate::Page, 50.0, 0.0, frames::FINE),
];

pub struct Living {
    theme: Theme,
}

impl Default for Living {
    fn default() -> Self {
        Self::new()
    }
}

impl Living {
    pub fn new() -> Living {
        let mut theme = Theme::default();
        // the file is part of the program, and a test reads it
        if let Err(e) = theme.read(include_str!("living.theme")) {
            debug_assert!(false, "living.theme, {e}");
        }
        for (plate, corner, out, fine) in FRAMES {
            let l = &mut theme.looks[plate as usize];
            (l.edge, l.edge_scale, l.shadow) = (corner * fine, 1.0 / fine, out);
        }
        Living { theme }
    }
}

/// Out to the sea and back.
const SAIL: Go = Go::Own(1);
/// From the sea to an island and back.
const ASHORE: Go = Go::Own(2);

impl Skin for Living {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // bars over a land that is worked on: the usual ones, in this look
        // (and the page about the games, with large letters for whoever sees it first)
        if matches!(&*page.kind, "land" | "choosing" | "files") {
            return None;
        }
        Some(pages::arrange(page, room, &self.theme))
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        let map = |b: &Body| matches!(b, Body::Items(l) if l.items.iter().any(|i| i.pic.is_some()));
        match &*page.kind {
            "campaigns" => Backdrop::Picture("living.sea".into()),
            "free" if page.part("map").is_some_and(map) => Backdrop::Picture("living.sea".into()),
            _ => Backdrop::Live,
        }
    }

    fn go(&self, from: &str, to: &str) -> Go {
        match (from, to) {
            ("start", "campaigns") => SAIL,
            ("campaigns", "campaign") => ASHORE,
            _ => Go::Flight,
        }
    }

    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        let s = State::default();
        let e = 1.0 - (1.0 - t).powi(3);
        // around the middle of the screen
        let zoom = |k: f32, alpha: f32| {
            let (x, y) = screen.center();
            State { scale: k, dx: x - x * k, dy: y - y * k, alpha, ..s }
        };
        match go {
            SAIL => {
                let side = if back { -1.0 } else { 1.0 };
                if leaving {
                    State { dx: -side * screen.w * 0.12 * e, alpha: 1.0 - e, ..s }
                } else {
                    State { dx: side * screen.w * 0.16 * (1.0 - e), alpha: e, ..s }
                }
            }
            // never smaller than the screen: one would see its edge
            ASHORE => match (leaving, back) {
                (true, false) => zoom(1.0 + 0.5 * e, 1.0 - e),
                (false, false) => zoom(1.0, e),
                (true, true) => zoom(1.0, 1.0 - e),
                (false, true) => zoom(1.5 - 0.5 * e, e),
            },
            _ => motion(go, t, leaving, back, screen),
        }
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        let font = |name: &str, file: &'static [u8]| (name.to_string(), Cow::Borrowed(file));
        vec![
            font("living-names", include_bytes!("../assets/Bitter-ExtraBold.ttf")),
            font("living-text", include_bytes!("../assets/NotoSans-Regular.ttf")),
            font("living-bold", include_bytes!("../assets/NotoSans-Bold.ttf")),
        ]
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        let jobs = jobs();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(2, |n| n.get()).clamp(1, 8);
        std::thread::scope(|s| {
            let work = || {
                let mut done = Vec::new();
                while let Some((name, paint)) = jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    done.push((format!("living.{name}"), paint().image()));
                }
                done
            };
            let all: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
            all.into_iter().filter_map(|t| t.join().ok()).flatten().collect()
        })
    }
}

type Job = (String, Box<dyn Fn() -> Pen + Send + Sync>);

/// Every picture and how it is painted, the longest work first.
fn jobs() -> Vec<Job> {
    use frames::{State::*, *};
    let mut all: Vec<Job> = Vec::new();
    let mut add = |name: &str, f: Box<dyn Fn() -> Pen + Send + Sync>| all.push((name.into(), f));
    add("sea", Box::new(|| sea::sea(1280, 720)));
    for (n, kind) in sea::LANDS.into_iter().enumerate() {
        add(&format!("land.{n}"), Box::new(move || sea::land(kind, n as u32 * 7 + 3)));
    }
    for n in 0..sea::SHORES {
        add(&format!("shore.{n}"), Box::new(move || sea::shore(n as u32 * 13 + 1)));
    }
    add("place", Box::new(|| place(false)));
    add("place.here", Box::new(|| place(true)));
    add("landed", Box::new(|| landed(false)));
    add("landed.down", Box::new(|| landed(true)));
    add("sail", Box::new(|| sail(Still)));
    add("sail.here", Box::new(|| sail(Here)));
    add("sail.down", Box::new(|| sail(Down)));
    for (name, state) in [("", Still), (".here", Here), (".chosen", Chosen), (".down", Down)] {
        add(&format!("row{name}"), Box::new(move || stop(state, true)));
        add(&format!("button{name}"), Box::new(move || stop(state, false)));
    }
    add("word", Box::new(|| word(Here)));
    add("word.down", Box::new(|| word(Down)));
    add("tab", Box::new(|| word(Chosen)));
    add("slip", Box::new(|| slip([255, 250, 236], figures::INK, 3.0, 0.0)));
    add("slip.here", Box::new(|| slip([255, 220, 130], figures::INK, 4.0, 0.0)));
    add("slip.high", Box::new(|| slip([255, 250, 236], figures::INK, 3.0, 2.0)));
    add("lit", Box::new(|| lit(false)));
    add("lit.down", Box::new(|| lit(true)));
    add("knob", Box::new(knob_picture));
    add("cloth", Box::new(|| cloth(false)));
    add("cloth.tail", Box::new(|| cloth(true)));
    add("mast", Box::new(|| mast(false)));
    add("mast.top", Box::new(|| mast(true)));
    add("stop.won", Box::new(|| stop_flag(Chosen)));
    add("stop.open", Box::new(|| stop_flag(Still)));
    add("stop.shut", Box::new(|| stop_flag(Down)));
    add("stop.here", Box::new(|| stop_here(Here)));
    add("stop.chosen", Box::new(|| stop_here(Chosen)));
    add("banner.own", Box::new(|| banner_picture(true)));
    add("banner", Box::new(|| banner_picture(false)));
    add("banner.free", Box::new(bare_picture));
    add("tent", Box::new(tent_picture));
    add("arrow", Box::new(arrow));
    add("dot", Box::new(dot));
    add("won", Box::new(won));
    add("veil", Box::new(veil));
    add("asleep", Box::new(asleep));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With `--nocapture`: how long each of them takes.
    #[test]
    fn every_picture_has_a_name_of_its_own() {
        let mut all = Vec::new();
        for (name, paint) in jobs() {
            let start = std::time::Instant::now();
            let i = paint().image();
            all.push((start.elapsed(), name.clone(), i.w, i.h));
            assert_eq!(i.rgba.len(), (i.w * i.h * 4) as usize, "{name}");
            assert!(i.rgba.chunks(4).any(|p| p[3] > 100), "nothing is on {name}");
        }
        all.sort();
        let sum: std::time::Duration = all.iter().map(|a| a.0).sum();
        println!("{sum:.0?} for {} pictures on one core", all.len());
        all.iter().rev().take(16).for_each(|a| println!("{:.1?} {} {}x{}", a.0, a.1, a.2, a.3));
        let names: std::collections::HashSet<_> = all.iter().map(|a| &a.1).collect();
        assert_eq!(names.len(), all.len());
    }
}

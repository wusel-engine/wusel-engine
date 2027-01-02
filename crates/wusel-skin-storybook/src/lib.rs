// SPDX-License-Identifier: GPL-3.0-or-later

//! A skin for every page outside a match: a cut-paper picture book that stands
//! in the running match. Index tabs lead to the parts of a page, all campaigns
//! are landmarks on one painted map, a gold sheet on white shows where
//! somebody is.
//!
//! ```no_run
//! use std::rc::Rc;
//! use wusel_skin_storybook::Storybook;
//! use wusel_ui::{screen::Screen, skin::Skin, text::Fonts, ui::Ui};
//! # let fonts = Fonts::default();
//! let screen = Screen::new(2560.0, 1440.0);
//! // the pictures are drawn when the skin is put on, sharp for this screen
//! let skin: Rc<dyn Skin> = Rc::new(Storybook::new(screen.unit()));
//! let mut ui = Ui::new(skin, fonts, screen);
//! ```
//!
//! What the application gives: the fonts `regular`, `bold` and `chinese` (for
//! what [Vollkorn and Literata](Skin::fonts) do not have), the running match
//! behind the page, and pictures of maps; [`land::relief`] cuts them from
//! paper. Sounds have the names `paper-focus`, `paper-press`, `paper-change`,
//! `paper-back`, `paper-key`, `paper-refused` and `paper-note`.
//!
//! | Module | What |
//! |---|---|
//! | [`cut`] | outlines, sheets with shadows and lit edges |
//! | [`drawings`] | landmarks, trees and icons from `assets/drawings.txt` |
//! | [`land`] | any map as layers of paper |
//! | [`world`], [`scene`] | the campaign map, the start page |
//! | [`frames`] | everything that is stretched: slips, tabs, leaves |
//! | [`book`], [`pieces`] | how any page is put into the book |
#![forbid(unsafe_code)]

pub mod book;
pub mod color;
pub mod cut;
pub mod drawings;
pub mod frames;
pub mod land;
mod party;
pub mod pieces;
pub mod scene;
mod start;
pub mod world;

use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{
        Mutex,
        atomic::{AtomicUsize, Ordering},
    },
};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{Pic, State},
    geom::Rect,
    node::{Id, Node, id},
    page::Page,
    screen::Room,
    skin::{Go, Skin, motion},
    theme::Theme,
};

/// Campaigns that have their own landmark. Others get one by their name.
const LANDMARKS: [(&str, &str); 40] = [
    ("s1:missions", "castle"),
    ("s1:training", "treehouse"),
    ("s2:roman", "gate"),
    ("s2:world", "ship"),
    ("s2:tutorial", "treehouse"),
    ("s3:tutorial", "hut"),
    ("s3:roman", "aqueduct"),
    ("s3:egyptian", "pyramid"),
    ("s3:asian", "pagoda"),
    ("s3:cd_roman", "colosseum"),
    ("s3:cd_egyptian", "pyramid"),
    ("s3:cd_asian", "torii"),
    ("s3:amazon", "stilt"),
    ("s3:gods", "lighthouse"),
    ("s4:tutorial", "treehouse"),
    ("s4:roman", "temple"),
    ("s4:viking", "longship"),
    ("s4:maya", "steps"),
    ("s4:dark", "mushroom"),
    ("s4:ao_roman", "colosseum"),
    ("s4:ao_viking", "dragon"),
    ("s4:ao_maya", "steps"),
    ("s4:ao_settle", "chest"),
    ("s4:trojan", "horse"),
    ("s4:md_dark", "aqueduct"),
    ("s4:md_historical", "steps"),
    ("s4:md_conquer", "dragon"),
    ("s4:md_eco", "chest"),
    ("s4:md_conflict", "castle"),
    ("s4:md_bonus", "lighthouse"),
    ("s4:md2_roman", "temple"),
    ("s4:md2_viking", "longship"),
    ("s4:md2_trojan", "horse"),
    ("s4:md2_maya", "steps"),
    ("s4:xmd3_roman", "colosseum"),
    ("s4:xmd3_viking", "dragon"),
    ("s4:xmd3_trojan", "horse"),
    ("wl:barbarians", "hall"),
    ("wl:frisians", "thatch"),
    ("wl:atlanteans", "trident"),
];

/// The games on the page about them.
const GAMES: [(&str, &str); 5] = [("folder:s1", "castle"), ("folder:s2", "gate"), ("folder:s3", "pyramid"), ("folder:s4", "temple"), ("folder:wl", "hall")];

/// The leaf of the book turns.
const TURN: u8 = 0;

pub struct Storybook {
    theme: Theme,
    /// Pixels of a picture per unit.
    scale: f32,
    marks: HashMap<Id, &'static str>,
}

impl Storybook {
    /// `scale`: pixels per unit of the screen, `Screen::unit`. Make a new one
    /// when the window has become much larger.
    pub fn new(scale: f32) -> Storybook {
        let scale = if scale.is_finite() { scale.clamp(1.0, 2.0) } else { 1.0 };
        let mut theme = Theme::default();
        // the file belongs to the program: a mistake shows in the tests
        if let Err(e) = theme.read(include_str!("storybook.theme")) {
            eprintln!("storybook.theme, {e}");
        }
        for (plate, edge, shadow) in frames::EDGES {
            let numbers = format!("{plate}.edge = {}\n{plate}.edge_scale = {}\n{plate}.shadow = {shadow}", edge * scale, 1.0 / scale);
            if let Err(e) = theme.read(&numbers) {
                eprintln!("{plate}, {e}");
            }
        }
        let mut marks = HashMap::new();
        for (name, mark) in LANDMARKS {
            marks.insert(id(&format!("campaign:{name}")), mark);
        }
        marks.extend(GAMES.map(|(name, mark)| (id(name), mark)));
        Storybook { theme, scale, marks }
    }

    /// Only the pictures whose name is wanted, drawn on so many processors: whoever shows one
    /// page first need not wait for all. (A landmark comes with its pale one, by its own name.)
    pub fn some(&self, wanted: impl Fn(&str) -> bool, threads: usize) -> Vec<(String, Image)> {
        draw(self.scale, wanted, threads)
    }
}

type Job<'a> = Box<dyn Fn() -> Vec<(String, Image)> + Send + Sync + 'a>;

/// Draws all pictures whose name is wanted, on so many processors.
fn draw(scale: f32, wanted: impl Fn(&str) -> bool, threads: usize) -> Vec<(String, Image)> {
    let d = &drawings::Drawings::new();
    // what is large is a little softer on very large screens
    let large = scale.min(1.35);
    fn one<'a>(name: &str, f: impl Fn() -> Image + Send + Sync + 'a) -> (String, Job<'a>) {
        let own = name.to_string();
        (name.to_string(), Box::new(move || vec![(own.clone(), f())]))
    }
    // the slowest first
    let mut jobs: Vec<(String, Job)> = vec![
        one("book.world.left", move || world::page(d, false, large)),
        one("book.world.right", move || world::page(d, true, large)),
        one("book.scene", move || scene::scenery(d, large)),
        one("book.ground", move || world::ground(large)),
        one("book.lying.deep", move || scene::lying(d, scene::DEEP, large)),
        one("book.lying", move || scene::lying(d, scene::BOOK.1, large)),
        one("book.paper", move || world::paper(large)),
        one("book.shore", move || world::shore(large)),
        one("book.deep", move || world::plain(large, color::SEA[0])),
        one("book.blank", move || world::plain(large, color::PALE)),
        one("book.flag", move || scene::flag(d, scale)),
        one("book.disc", move || scene::disc(scale)),
        one("book.person.own", move || party::figure_own(scale)),
        one("book.person", move || party::figure(scale)),
        one("book.person.free", move || party::figure_free(scale)),
        one("book.boat", move || party::boat(scale)),
        one("book.shield", move || scene::shield(scale, color::INK)),
        one("book.shield.light", move || scene::shield(scale, color::PAPER)),
    ];
    for icon in ["editor", "options", "quit"] {
        jobs.push(one(&format!("book.icon.{icon}"), move || scene::icon(d, &format!("icon.{icon}"), scale)));
    }
    jobs.extend(frames::frames().into_iter().map(|(name, f)| one(name, move || f(scale))));
    for m in world::marks() {
        let both = move || {
            let [bright, pale] = world::mark(d, m, large);
            vec![(format!("book.mark.{m}"), bright), (format!("book.mark.{m}.pale"), pale)]
        };
        jobs.push((format!("book.mark.{m}"), Box::new(both)));
    }
    jobs.retain(|j| wanted(&j.0));
    let (next, done) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    let work = || {
        while let Some((_, job)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
            let made = job();
            if let Ok(mut d) = done.lock() {
                d.extend(made);
            }
        }
    };
    std::thread::scope(|s| {
        for _ in 1..threads.min(12) {
            s.spawn(work);
        }
        work();
    });
    done.into_inner().unwrap_or_default()
}

impl Skin for Storybook {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // bars over a land that is worked on: the usual ones, in this look
        // (and the page about the games, with large letters for whoever sees it first)
        if matches!(&*page.kind, "land" | "choosing" | "files") {
            return None;
        }
        let make = book::Maker::new(page, room, &self.marks);
        let own = match &*page.kind {
            "choose" | "seat" | "message" | "behind" => return Some(book::sheet(page, room)),
            "start" => make.start(),
            "campaigns" => make.campaigns(),
            _ => None,
        };
        Some(own.unwrap_or_else(|| make.compose()))
    }

    fn go(&self, from: &str, to: &str) -> Go {
        // the scenery folds down and the book is held up, and back again
        if from == "start" || to == "start" { Go::Rise } else { Go::Own(TURN) }
    }

    /// A leaf turns: the book stands still, and the new pages are uncovered
    /// from the outer edge.
    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        if go != Go::Own(TURN) {
            return motion(go, t, leaving, back, screen);
        }
        // fast at first: the new page is there at once
        let w = (screen.w * (1.0 - (1.0 - t).powi(2))).round();
        let (new, old) = (Rect::new(if back { 0.0 } else { screen.w - w }, 0.0, w, screen.h), Rect::new(if back { w } else { 0.0 }, 0.0, screen.w - w, screen.h));
        State { clip: Some(if leaving { old } else { new }), ..State::default() }
    }

    /// The landmarks, without colour for what is missing.
    fn emblem(&self, of: Id, there: bool) -> Option<Pic> {
        let mark = self.marks.get(&of)?;
        Some(id(&format!("book.mark.{mark}{}", if there { "" } else { ".pale" })).into())
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        vec![
            ("vollkorn".into(), Cow::Borrowed(include_bytes!("../assets/Vollkorn-Black.ttf"))),
            ("literata".into(), Cow::Borrowed(include_bytes!("../assets/Literata-Regular.ttf"))),
            ("literata-bold".into(), Cow::Borrowed(include_bytes!("../assets/Literata-Bold.ttf"))),
        ]
    }

    /// Draws them anew each time (a skin that is not worn needs no memory).
    fn pictures(&self) -> Vec<(String, Image)> {
        self.some(|_| true, std::thread::available_parallelism().map_or(2, |n| n.get()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_has_no_mistakes() {
        let mut t = Theme::default();
        assert_eq!(t.read(include_str!("storybook.theme")), Ok(()));
        for (plate, edge, shadow) in frames::EDGES {
            let numbers = format!("{plate}.edge = {edge}\n{plate}.edge_scale = 1\n{plate}.shadow = {shadow}");
            assert_eq!(t.read(&numbers), Ok(()));
        }
    }

    #[test]
    fn landmarks_exist() {
        for (campaign, mark) in LANDMARKS.into_iter().chain(GAMES) {
            assert!(world::marks().any(|m| m == mark), "{campaign}: {mark}");
        }
    }
}

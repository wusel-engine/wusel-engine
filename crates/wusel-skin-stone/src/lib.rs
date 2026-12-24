// SPDX-License-Identifier: GPL-3.0-or-later

//! A skin for every page outside a match: what the masons of a people have
//! built. A gate leads back into the last match, reliefs under a frieze to
//! everything that can be played, and stones with their names carved in them
//! to the rest. Whatever somebody is at gets its paint.
//!
//! ```no_run
//! use std::rc::Rc;
//! use wusel_skin_stone::Stone;
//! use wusel_ui::{screen::Screen, skin::Skin, text::Fonts, ui::Ui};
//! # let fonts = Fonts::default();
//! let skin: Rc<dyn Skin> = Rc::new(Stone::new("s4-1"));
//! let mut ui = Ui::new(skin, fonts, Screen::new(1920.0, 1080.0));
//! ```
//!
//! What the application gives: the fonts `regular`, `bold` and `chinese`, the
//! running match behind the page, and [`Skin::alive`] called on every painted
//! list: that puts the walls and reliefs in their places.
//!
//! | Module | What |
//! |---|---|
//! | [`sheet`] | the finished pieces of each people |
//! | [`chisel`] | walls, reliefs, paint, letters, settlers at work |
//! | [`pages`] | how each page is built |
//!
//! The pictures come out of Blender: `art/menu/stone/`.
#![forbid(unsafe_code)]

pub mod chisel;
pub mod looks;
pub mod pages;
pub mod sheet;

use chisel::Chisel;
use sheet::{FOLKS, Folk, Table};
use std::{borrow::Cow, cell::Cell};
use wusel_input::draw::Image;
use wusel_ui::{
    draw::{List, Pic},
    files::Bytes,
    node::{Id, Node, picture},
    page::Page,
    screen::Room,
    skin::{Go, Skin},
    theme::{PLATES, Theme},
};

const THEME: &str = include_str!("stone.theme");
const SMALL_CAPS: &[u8] = include_bytes!("../assets/AlegreyaSC-ExtraBold.ttf");
const CAPITALS: &[u8] = include_bytes!("../assets/Cinzel.ttf");
const TEXT: &[u8] = include_bytes!("../assets/AlegreyaSans-Medium.ttf");
const STRONG: &[u8] = include_bytes!("../assets/AlegreyaSans-Bold.ttf");

/// How much of a plate's frame is not stretched, in units, and how far its
/// shadow reaches (as in `art/menu/stone/pieces.py`).
const EDGES: [(&str, f32); 18] = [
    ("panel", 30.0),
    ("sheet", 34.0),
    ("bar", 26.0),
    ("button", 28.0),
    ("main", 28.0),
    ("quiet", 20.0),
    ("card", 26.0),
    ("row", 20.0),
    ("field", 18.0),
    ("strip", 18.0),
    ("tab", 18.0),
    ("key", 20.0),
    ("bubble", 20.0),
    ("groove", 9.0),
    ("level", 5.0),
    ("knob", 23.0),
    ("rail", 8.0),
    ("grip", 7.0),
];

pub struct Stone {
    folk: &'static Folk,
    table: Table,
    theme: Theme,
    looks: looks::Medals,
    chisel: Chisel,
    /// How wide letters of the text on buttons are, in parts of their size.
    letters: Vec<f32>,
    /// The way through the gate, as parts of the screen.
    gate: Cell<Option<(f32, f32)>>,
    /// How much of a match there is behind the pages.
    seen: Cell<f32>,
}

/// The people whose masons build for whoever last played this tribe: its game
/// and number (`s4-1`) or a name (`viking`). Without pictures of their own the
/// nearest ones.
pub fn folk_of(played: &str) -> &'static str {
    const NEAREST: [(&str, &[&str]); 6] = [
        // the Vikings of both games, Barbarians and Frisians
        ("viking", &["s4-1", "s2-1", "wl-0", "wl-3"]),
        // the Dark Tribe has no masons of its own
        ("mayan", &["s4-2", "s4-3"]),
        // Atlanteans
        ("trojan", &["s4-4", "wl-2"]),
        // Nubians
        ("egyptian", &["s3-1", "s2-3"]),
        // Japanese
        ("asian", &["s3-2", "s2-2"]),
        ("amazon", &["s3-3", "wl-4"]),
    ];
    let name = NEAREST.iter().find(|n| n.0 == played || n.1.contains(&played)).map_or("roman", |n| n.0);
    FOLKS.iter().find(|f| f.name == name).map_or("roman", |f| f.name)
}

impl Stone {
    /// `played`: the people somebody played last, see [`folk_of`].
    pub fn new(played: &str) -> Stone {
        let name = folk_of(played);
        let folk = FOLKS.iter().find(|f| f.name == name).unwrap_or(&FOLKS[0]);
        let table = Table::read(folk);
        let mut theme = Theme::default();
        // the file belongs to the program: a mistake shows in the tests
        if let Err(e) = theme.read(THEME) {
            eprintln!("stone.theme, {e}");
        }
        for (name, edge) in EDGES {
            let Some((plate, _)) = PLATES.iter().find(|p| p.1 == name) else { continue };
            let l = &mut theme.looks[*plate as usize];
            let picture = if l.picture.is_empty() { &l.picture_focus } else { &l.picture };
            // (all shadows of the frames of one plate reach equally far)
            let out = picture.strip_prefix("stone:").and_then(|p| table.spots.get(if p == "stone" { "stone.a" } else { p })).map_or(0.0, |s| s.out);
            (l.edge, l.edge_scale, l.shadow) = (edge * table.scale + out, 1.0 / table.scale, out / table.scale);
        }
        for l in theme.looks.iter_mut().filter(|l| !l.picture.is_empty() || !l.picture_focus.is_empty()) {
            l.evening = Some(chisel::EVENING);
        }
        let chisel = Chisel::new(folk, &table);
        Stone { folk, theme, looks: looks::Medals::new(), chisel, letters: advances(SMALL_CAPS), gate: Cell::new(None), seen: Cell::new(0.0), table }
    }

    /// Which people's stones these are.
    pub fn folk(&self) -> &'static str {
        self.folk.name
    }

    /// About how wide a text is, in parts of the size of its letters.
    pub(crate) fn wide(&self, s: &str) -> f32 {
        s.chars().map(|c| self.letters.get(c as usize).copied().unwrap_or(1.0)).sum()
    }
}

/// How far each letter moves on, for the first of all of them; the others
/// count as one.
fn advances(font: &[u8]) -> Vec<f32> {
    let Ok(f) = ttf_parser::Face::parse(font, 0) else { return Vec::new() };
    let one = |c: u32| {
        let g = char::from_u32(c).filter(|c| !c.is_control()).and_then(|c| f.glyph_index(c))?;
        Some(f.glyph_hor_advance(g)? as f32 / f.units_per_em() as f32)
    };
    // (a soft hyphen is not seen)
    (0..0x530).map(|c| if c == 0xad { 0.0 } else { one(c).unwrap_or(1.0) }).collect()
}

impl Skin for Stone {
    fn theme(&self) -> &Theme {
        &self.theme
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // bars over a land that is worked on: the usual ones, in this look
        if matches!(&*page.kind, "land" | "choosing") {
            return None;
        }
        pages::arrange(self, page, room)
    }

    /// Elsewhere the help has a plate as wide as its words; here it is a strip.
    fn ground(&self, _room: &Room, _high: f32) -> Option<Node> {
        Some(picture(chisel::mark("told"), 2.0, 2.0))
    }

    fn go(&self, _from: &str, _to: &str) -> Go {
        Go::Fade
    }

    fn window(&self) -> Option<(f32, f32)> {
        self.gate.get()
    }

    fn alive(&self, list: &mut List, now: f64, calm: bool) -> f64 {
        self.chisel.pass(list, now, calm, 1.0 - self.seen.get(), self.gate.get())
    }

    fn behind(&self, seen: f32) {
        self.seen.set(seen.clamp(0.0, 1.0));
    }

    /// Medals with the head of a settler, for games and campaigns.
    fn emblem(&self, of: Id, there: bool) -> Option<Pic> {
        self.looks.known(of).map(|head| chisel::mark(&format!("medal.{head}{}", if there { ".lit" } else { "" })))
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        vec![("cinzel".into(), CAPITALS.into()), ("alegreya-sc".into(), SMALL_CAPS.into()), ("alegreya".into(), TEXT.into()), ("alegreya-bold".into(), STRONG.into())]
    }

    /// Cut out of the sheet each time (a skin that is not worn needs no memory).
    fn pictures(&self) -> Vec<(String, Image)> {
        let nothing = || Image { w: 1, h: 1, rgba: vec![0; 4] };
        let mut all = sheet::pictures(self.folk, &self.table);
        all.extend(chisel::marks().into_iter().map(|n| (n, nothing())));
        all
    }

    fn files(&self) -> Vec<(String, Bytes)> {
        sheet::files(self.folk)
    }

    /// The building stands there with the first picture of the program.
    fn first(&self, page: &Page, _room: &Room) -> Vec<String> {
        let start = ["gate", "hall", "painted", "things", "crew"];
        let other = ["room", "foot", "things", "crew"];
        let (all, more) = if &*page.kind == "start" { (&start[..], &["stone.land", "stone.street"][..]) } else { (&other[..], &["stone.land"][..]) };
        all.iter().map(|f| sheet::file_name(self.folk, f)).chain(more.iter().map(|f| f.to_string())).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_has_no_mistakes() {
        assert_eq!(Theme::default().read(THEME), Ok(()));
        for f in &FOLKS {
            let s = Stone::new(f.name);
            assert_eq!(s.folk(), f.name);
            let made: Vec<String> = s.pictures().into_iter().map(|p| p.0).collect();
            for l in &s.theme.looks {
                for p in [&l.picture, &l.picture_focus, &l.picture_chosen, &l.picture_down] {
                    assert!(p.is_empty() || made.contains(p) || l.variants >= 1.0 && made.contains(&format!("{p}.1")), "{}: no picture {p}", f.name);
                }
            }
        }
    }

    #[test]
    fn every_people_finds_its_masons() {
        for (played, folk) in [("viking", "viking"), ("s4-1", "viking"), ("s4-0", "roman"), ("s1-0", "roman"), ("", "roman")] {
            assert_eq!(folk_of(played), folk, "{played}");
        }
        // whoever has pictures wears them
        for f in &FOLKS {
            assert_eq!(folk_of(f.name), f.name);
        }
    }

    /// A page with a short list: the reliefs hang below it.
    #[test]
    fn a_page_with_little_on_it_has_reliefs() {
        use wusel_ui::{node::id, page::*, screen::Screen, ui::Ui};
        for f in &FOLKS {
            let mut ui = Ui::new(std::rc::Rc::new(Stone::new(f.name)), Default::default(), Screen::new(1920.0, 1080.0));
            let one = |n: usize| Entry::new(id("x").at(n), "Name", "", Value::Switch(true));
            ui.open(Page::new("new-map", "new-map", "New map").with("options", Body::Options((0..3).map(one).collect::<Vec<_>>().into())));
            let mut now = 0.0;
            ui.paint(now);
            while ui.large().1 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                now += 0.1;
                ui.paint(now);
            }
            let mut list = ui.paint(now + 3.0).list.clone();
            Stone::new(f.name).alive(&mut list, 5.0, false);
            let hall = id(&format!("{}.hall", f.name));
            assert_eq!(list.cmds.iter().filter(|c| matches!(c, wusel_ui::draw::Cmd::Picture { pic, .. } if *pic == hall)).count(), 1, "{}", f.name);
        }
    }
}

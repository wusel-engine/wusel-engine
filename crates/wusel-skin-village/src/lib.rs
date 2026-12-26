// SPDX-License-Identifier: GPL-3.0-or-later

//! A skin for every page outside a match: a settlement. The start page is the
//! village itself, every way to go is a house in it, and each page is a board
//! in a room of one of these houses. All but the start page and the setup have
//! the arrangement and the sizes of our menus for the games
//! ([`MEASURES`]): here are only wood, paper, colours and letters.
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
//! | [`party`] | the meeting place: everybody who plays together |
//! | [`rooms`] | which page is in which house |
//! | [`setup`] | the program puts itself on a computer |
//! | [`pieces`] | pictures as those two need them |
//! | [`measure`] | how much room words need |
#![forbid(unsafe_code)]

pub mod color;
pub mod measure;
pub mod party;
mod pictures;
pub mod pieces;
pub mod rooms;
pub mod setup;
pub mod start;

use std::{borrow::Cow, cell::Cell, rc::Rc};
use wusel_input::draw::Image;
use wusel_ui::{
    files::{self, Bytes},
    node::{Node, id},
    page::Page,
    scene::{Layout, Scene},
    screen::Room,
    skin::{Backdrop, Go, Skin},
    theme::{MEASURES, Theme},
};

/// The pages on which the settlers build the program.
fn builds(page: &Page) -> bool {
    [id("setup"), id("update")].contains(&page.id)
}

pub struct Village {
    theme: Theme,
    rooms: Vec<Rc<Scene>>,
    /// The start page, and the one whose boards are large enough for fingers.
    village: [Rc<Scene>; 2],
    /// Which of them was arranged last.
    touched: Cell<bool>,
}

impl Default for Village {
    fn default() -> Self {
        Self::new()
    }
}

impl Village {
    pub fn new() -> Village {
        Village::with_theme(include_str!("village.theme"))
    }

    /// With another text than `village.theme`, to try one.
    pub fn with_theme(text: &str) -> Village {
        let mut theme = Theme::default();
        // the files belong to the program: a mistake shows in the tests
        for text in [MEASURES, text] {
            if let Err(e) = theme.read(text) {
                eprintln!("village.theme, {e}");
            }
        }
        Village { theme, rooms: rooms::scenes(), village: village().map(Rc::new), touched: Cell::new(false) }
    }

    fn start(&self) -> &Rc<Scene> {
        &self.village[usize::from(self.touched.get())]
    }
}

/// The village for every shape of window. The file has what a table's screen
/// of 16:9 shows; there is more land around it, of which 16:10 shows what is
/// below and 21:9 what is at both sides. The second one is for fingers.
fn village() -> [Scene; 2] {
    let mut s = Scene::read("village", include_str!("village.scene")).unwrap_or_else(|e| {
        eprintln!("village.scene, {e}");
        Scene::default()
    });
    let mut take = |name: &str| {
        let n = s.layouts.iter().position(|l| l.name == name);
        n.map(|n| s.layouts.remove(n)).unwrap_or_default()
    };
    let (desk, small, touch) = (take("desk"), take("small"), take("touch"));
    let around = |l: &Layout| [land_around(l, "tall", 0.0, (1920.0, 1200.0)), land_around(l, "wide", 320.0, (2560.0, 1080.0))];
    [vec![desk.clone(), but(&desk, &small)], vec![but(&desk, &touch)]].map(|all| {
        let mut s = s.clone();
        s.layouts.extend(all.iter().flat_map(around));
        // the cell of the settler reaches a little below his feet
        for l in &mut s.layouts {
            let below = if l.name == "phone" { 26.0 } else { 17.0 };
            let on = l.places.iter_mut().filter_map(|p| p.stand.as_mut()).chain(l.roads.iter_mut().flat_map(|r| r.through.iter_mut()));
            on.for_each(|p| p.1 += below);
        }
        s
    })
}

/// A layout with the boards somewhere else.
fn but(desk: &Layout, other: &Layout) -> Layout {
    let mut l = Layout { least: other.least, ..desk.clone() };
    for p in &other.places {
        match l.places.iter_mut().find(|q| q.name == p.name) {
            Some(q) => (q.at, q.pin, q.line) = (p.at, p.pin, p.line),
            None => l.places.push(p.clone()),
        }
    }
    for b in &other.boxes {
        l.boxes.retain(|c| c.0 != b.0);
        l.boxes.push(b.clone());
    }
    l
}

/// The same layout on a larger picture, of which it begins `x` to the right.
fn land_around(desk: &Layout, name: &str, x: f32, size: (f32, f32)) -> Layout {
    let mut l = Layout { name: name.into(), size, picture: format!("{}-{name}", desk.picture), ..desk.clone() };
    for file in [&mut l.evening, &mut l.lamps, &mut l.near].into_iter().filter(|f| !f.is_empty()) {
        *file = format!("{file}-{name}");
    }
    l.anchor.1 = 0.0;
    l.keep.x += x;
    for p in &mut l.places {
        p.at.iter_mut().for_each(|q| q.0 += x);
        p.line.iter_mut().flatten().for_each(|q| q.0 += x);
        p.area.iter_mut().for_each(|q| q.0 += x);
        p.stand.iter_mut().for_each(|q| q.0 += x);
        p.shows.iter_mut().for_each(|r| r.x += x);
        [&mut p.lit, &mut p.pressed, &mut p.locked].into_iter().flatten().for_each(|s| s.at.x += x);
    }
    l.boxes.iter_mut().for_each(|b| b.1.x += x);
    l.roads.iter_mut().flat_map(|r| r.through.iter_mut()).for_each(|q| q.0 += x);
    l.moving.iter_mut().flat_map(|m| m.path.iter_mut()).for_each(|q| q.0 += x);
    l
}

/// The start page as from far away: a few pixels (width, height, RGBA) that become a blurred picture
/// in a window of this size, for the time until the pages are ready. `touch`: for fingers.
pub fn from_afar((w, h): (u32, u32), touch: bool) -> Option<(u32, u32, Vec<u8>)> {
    let shape = w as f32 / h.max(1) as f32;
    let name = match touch {
        true => "start-phone.tiny",
        false if shape > 2.0 => "start-wide.tiny",
        false => "start-tall.tiny",
    };
    let file = pictures::LARGE.iter().find(|f| f.0 == name)?.1;
    let (pw, ph, rgba) = wusel_ui::files::decode(file).ok()?;
    // (cut as the page cuts it: on both sides, or above and below)
    let (cw, ch) = (pw.min((ph as f32 * shape).round() as u32).max(1), ph.min((pw as f32 / shape).round() as u32).max(1));
    let (x, y) = ((pw - cw) / 2, (ph - ch) / 2);
    let row = |y: u32| &rgba[((y * pw + x) * 4) as usize..((y * pw + x + cw) * 4) as usize];
    Some((cw, ch, (y..y + ch).flat_map(row).copied().collect()))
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
        if builds(page) {
            return Some(setup::arrange(page, room));
        }
        // (every page but the first stands as in the menus of the games, in this look; and so does the
        // first one where somebody wants it plain: the village is only what one looks at then)
        if &*page.kind != "start" || page.is_plain() {
            return None;
        }
        self.touched.set(room.finger > 44.0);
        start::arrange(self.start(), page, room)
    }

    fn below(&self, page: &Page, room: &Room) -> Option<Node> {
        if &*page.kind != "start" || !page.is_plain() { None } else { start::easel(self.start(), room) }
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        match &*page.kind {
            _ if builds(page) => Backdrop::Picture(setup::GROUND.into()),
            "land" | "choosing" => Backdrop::Live,
            "start" => Backdrop::Scene(self.start().clone()),
            kind => self.rooms.get(rooms::of(kind)).map_or(Backdrop::Live, |s| Backdrop::Scene(s.clone())),
        }
    }

    fn first(&self, page: &Page, room: &Room) -> Vec<String> {
        if builds(page) {
            return setup::first(page);
        }
        // who walks behind the houses, and where those are
        let scene = if &*page.kind == "start" { self.start() } else { return Vec::new() };
        let near = scene.choose(room).map(|n| scene.layouts[n].near.clone());
        near.into_iter().filter(|n| !n.is_empty()).chain(["village.walker".to_string()]).collect()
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
    use wusel_ui::theme::Plate;

    /// The program begins with a picture in the shape of its window.
    #[test]
    fn the_start_is_seen_from_afar() {
        for (size, touch) in [((1920, 1080), false), ((3440, 1440), false), ((1280, 1024), false), ((2400, 1080), true), ((1080, 2400), true), ((1, 1), false)] {
            let (w, h, rgba) = from_afar(size, touch).unwrap();
            assert_eq!(rgba.len() as u32, w * h * 4, "{size:?}");
            let shape = |w: u32, h: u32| w as f32 / h as f32;
            assert!((shape(w, h) / shape(size.0, size.1) - 1.0).abs() < 0.1, "{size:?}: {w}x{h}");
            // (nobody takes it for black)
            let bright = rgba.chunks_exact(4).map(|p| u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2])).sum::<u32>() / (w * h * 3);
            assert!(bright > 40, "{size:?}: {bright}");
        }
    }

    #[test]
    fn the_data_has_no_mistakes() {
        assert_eq!(Theme::default().read(include_str!("village.theme")), Ok(()));
        // (a size of its own would move something away from where our menus for the games have it)
        let named = |text: &'static str| text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| Some(l.split_once(" = ")?.0)).collect::<Vec<_>>();
        let sizes = named(MEASURES);
        assert_eq!(named(include_str!("village.theme")).into_iter().filter(|k| sizes.contains(k)).collect::<Vec<_>>(), Vec::<&str>::new());
        assert!(Scene::read("village", include_str!("village.scene")).is_ok());
        let all = village();
        for s in &all {
            // (`files` stands where `continue` does if there is no game yet)
            let wrong: Vec<String> = s.check().into_iter().filter(|w| !w.ends_with(" to files")).collect();
            assert_eq!(wrong, Vec::<String>::new());
        }
        let names = all.map(|s| s.layouts.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join(" "));
        assert_eq!(names, ["phone tall wide tall wide", "phone tall wide"]);
    }

    /// The buttons of somebody alone, with the own name on one of them, all have their boards.
    #[test]
    fn the_start_page_of_one_person_is_the_village() {
        use wusel_ui::{page::{Body, Item, Items}, geom::Rect};
        let items = |ids: &[&str]| Body::Items(Items::new("all", ids.iter().map(|n| Item::new(*n, "Name")).collect()));
        let v = Village::new();
        for (w, h, finger) in [(1920.0, 1080.0, 0.0), (1920.0, 1080.0, 96.0), (1560.0, 860.0, 0.0), (1310.0, 590.0, 96.0)] {
            let room = Room { w, h, touch: finger > 0.0, finger, fine: 1.0, screen: Rect::new(0.0, 0.0, w, h) };
            v.touched.set(finger > 44.0);
            let page = Page::new("start", "start", "Wusel Engine").with("main", items(&["campaigns", "free"])).with("more", items(&["online", "saves", "options", "people", "extras", "quit"]));
            assert!(start::arrange(v.start(), &page, &room).is_some(), "{w} x {h}");
        }
    }

    /// Nothing lies between the boards and the picture behind them.
    #[test]
    fn the_rooms_are_as_bright_as_they_were_made() {
        let t = Village::new().theme;
        assert_eq!((t.veil[3], t.look(Plate::Page).fill[3], t.look(Plate::Page).fill2[3]), (0, 0, 0));
    }

    #[test]
    fn every_picture_that_is_named_is_there() {
        let v = Village::new();
        let (frames, large) = (frame_sizes(), v.files());
        let mut named: Vec<String> = v.rooms.iter().chain(&v.village).flat_map(|s| s.pictures().into_iter().map(String::from).collect::<Vec<_>>()).collect();
        for l in &v.theme.looks {
            named.extend([&l.picture, &l.picture_focus, &l.picture_chosen, &l.picture_down].into_iter().filter(|p| !p.is_empty()).cloned());
        }
        named.extend([v.theme.marker.picture.clone(), format!("{}.seat", v.theme.marker.picture)]);
        for n in named {
            assert!(frames.iter().any(|f| f.0 == n) || large.iter().any(|f| f.0 == n), "{n}");
        }
        for (n, f) in &large {
            assert!(files::size(f).is_some_and(|s| s.0 > 0), "{n}");
        }
    }
}

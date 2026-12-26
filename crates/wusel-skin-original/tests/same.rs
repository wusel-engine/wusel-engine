// SPDX-License-Identifier: GPL-3.0-or-later
//! The look Wusel and our menu for The Settlers IV differ only in what they are made of: on every page
//! everything stands at the same place and is as large. (Wusel's letters are a little wider, so that
//! here and there a name of it needs a second line: for this both have the same ones.) No files of a
//! game are needed.

#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;

use desk::{Desk, every_size};
use std::{path::Path, rc::Rc};
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, usual::Usual, world::World};
use wusel_skin_original::{Original, theme_of};
use wusel_skin_village::Village;
use wusel_ui::{
    geom::Rect,
    node::{Node, id},
    packed::Picture,
    page::Page,
    screen::Room,
    skin::{Backdrop, Go, Skin},
    theme::Theme,
};

/// The first page is the village itself (unless somebody wants it plain), and the settlers build the setup.
const OWN: [&str; 3] = ["start", "setup", "update"];

/// So many pixels may lie between the two.
const FAR: f32 = 1.0;

/// Wusel with the letters of the other menu.
struct Lettered(Village, Rc<dyn Skin>);

impl Lettered {
    fn new() -> Lettered {
        let fonts = |text: &str| text.lines().filter(|l| l.starts_with("text.") && (l.contains(".fonts = ") || l.contains(".strong = "))).map(|l| format!("{l}\n")).collect::<String>();
        let own = include_str!("../../wusel-skin-village/src/village.theme");
        Lettered(Village::with_theme(&format!("{own}\n{}", fonts(include_str!("../src/coat.theme")))), iv())
    }
}

impl Skin for Lettered {
    fn theme(&self) -> &Theme {
        self.0.theme()
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        self.0.arrange(page, room)
    }

    fn builds(&self, page: &Page) -> bool {
        self.0.builds(page)
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        self.0.backdrop(page)
    }

    fn go(&self, from: &str, to: &str) -> Go {
        self.0.go(from, to)
    }

    fn fonts(&self) -> Vec<(String, std::borrow::Cow<'static, [u8]>)> {
        self.1.fonts()
    }
}

fn worn(skin: Rc<dyn Skin>, sizes: Vec<(String, u32, u32)>) -> (Rc<dyn Skin>, Rc<dyn Skin>) {
    let pictures = move || sizes.iter().map(|(name, w, h)| (id(name), Picture::kept(*w, *h, Vec::new()).expect("a size"))).collect();
    (skin.clone(), Rc::new(Usual(skin, Some(Box::new(pictures)))))
}

fn iv() -> Rc<dyn Skin> {
    Rc::new(Original::with(GameId::S4, Path::new(""), "en", theme_of(GameId::S4)).drawn())
}

/// What is on the page, and where.
fn shape(d: &Desk) -> Vec<(String, Rect)> {
    let mut all = d.ui.boxes();
    all.extend(d.ui.places().into_iter().map(|(id, r)| (d.menu.name_of(id).to_string(), r)));
    all
}

fn compared(one: &[(String, Rect)], other: &[(String, Rect)]) -> Option<String> {
    if let Some(((a, _), (b, _))) = one.iter().zip(other).find(|(a, b)| a.0 != b.0) {
        return Some(format!("{a} here, {b} there"));
    }
    if one.len() != other.len() {
        return Some(format!("{} things here, {} there", one.len(), other.len()));
    }
    let far = |a: &Rect, b: &Rect| [a.x - b.x, a.y - b.y, a.right() - b.right(), a.bottom() - b.bottom()].map(f32::abs).into_iter().fold(0.0, f32::max);
    let worst = one.iter().zip(other).max_by(|a, b| far(&a.0.1, &a.1.1).total_cmp(&far(&b.0.1, &b.1.1)))?;
    let ((name, a), (_, b)) = worst;
    (far(a, b) > FAR).then(|| format!("{name}: {a:?} and {b:?}"))
}

/// The plain first page of Wusel is that of the menu of IV. (Only its name is
/// painted behind it in Wusel.)
#[test]
fn a_plain_first_page_stands_as_in_the_menu_of_iv() {
    let coat: Vec<(String, u32, u32)> = iv().pictures().into_iter().map(|(n, i)| (n, i.w, i.h)).collect();
    let wrong = every_size(|size, screen| {
        let mut out = Vec::new();
        for (name, world) in [("full", sample::plain as fn() -> World), ("new", sample::plain_new)] {
            for language in ["de", "en", "ru"] {
                let mut both = [worn(iv(), coat.clone()), worn(Rc::new(Lettered::new()), wusel_skin_village::frame_sizes())].map(|s| Desk::wearing(s, language, screen, world()));
                for kind in ["start", "single"] {
                    let [one, other] = both.each_mut().map(|d| {
                        d.show(kind);
                        let title = d.menu.shown().title.to_string();
                        shape(d).into_iter().filter(|(what, _)| !what.starts_with("Title ") || !what.contains(&title)).collect::<Vec<_>>()
                    });
                    out.extend(compared(&one, &other).map(|w| format!("{kind} {name} {size} {language}: {w}")));
                }
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} pages differ:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn every_page_stands_as_in_the_menu_of_iv() {
    let worlds: [(&str, fn() -> World); 3] = [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world)];
    let coat: Vec<(String, u32, u32)> = iv().pictures().into_iter().map(|(n, i)| (n, i.w, i.h)).collect();
    let wrong = every_size(|size, screen| {
        let mut out = Vec::new();
        for (name, world) in worlds {
            for language in ["de", "en", "ru"] {
                let mut both = [worn(iv(), coat.clone()), worn(Rc::new(Lettered::new()), wusel_skin_village::frame_sizes())].map(|s| Desk::wearing(s, language, screen, world()));
                for kind in KINDS.into_iter().filter(|k| *k != "mind" && !OWN.contains(k) && (name != "room" || ["free", "people"].contains(k))) {
                    let [one, other] = both.each_mut().map(|d| {
                        d.show(kind);
                        shape(d)
                    });
                    out.extend(compared(&one, &other).map(|w| format!("{kind} {name} {size} {language}: {w}")));
                }
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} pages differ:\n{}", wrong.len(), wrong.join("\n"));
}

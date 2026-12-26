// SPDX-License-Identifier: GPL-3.0-or-later
//! The look Wusel and our menu for The Settlers IV differ only in what they are made of: on every page
//! everything stands at the same place and is as large. (Their letters are not the same, so what is as
//! wide as its words may be a little wider in one of them.) No files of a game are needed.

#[path = "../examples/pictures/desk.rs"]
#[allow(dead_code)]
mod desk;

use desk::{Desk, every_size};
use std::{path::Path, rc::Rc};
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, usual::Usual, world::World};
use wusel_skin_original::{Original, theme_of};
use wusel_skin_village::Village;
use wusel_ui::{geom::Rect, packed::Picture, node::id, skin::Skin};

/// The first page is the village itself, and the settlers build the setup.
const OWN: [&str; 3] = ["start", "setup", "update"];

/// So many units may lie between the two: up and down, and to the side where words decide.
const HIGH: f32 = 3.0;
const WIDE: f32 = 60.0;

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

fn compared(one: &[(String, Rect)], other: &[(String, Rect)], k: f32) -> Option<String> {
    if let Some(((a, _), (b, _))) = one.iter().zip(other).find(|(a, b)| a.0 != b.0) {
        return Some(format!("{a} here, {b} there"));
    }
    if one.len() != other.len() {
        return Some(format!("{} things here, {} there", one.len(), other.len()));
    }
    let far = |a: &Rect, b: &Rect| {
        let high = (a.y - b.y).abs().max((a.bottom() - b.bottom()).abs());
        let wide = (a.x - b.x).abs().max((a.right() - b.right()).abs());
        (high / k / HIGH).max(wide / k / WIDE)
    };
    let worst = one.iter().zip(other).max_by(|a, b| far(&a.0.1, &a.1.1).total_cmp(&far(&b.0.1, &b.1.1)))?;
    let ((name, a), (_, b)) = worst;
    (far(a, b) > 1.0).then(|| format!("{name}: {a:?} and {b:?}"))
}

#[test]
fn every_page_stands_as_in_the_menu_of_iv() {
    let worlds: [(&str, fn() -> World); 3] = [("full", sample::full), ("empty", sample::empty), ("room", sample::room_world)];
    let coat: Vec<(String, u32, u32)> = iv().pictures().into_iter().map(|(n, i)| (n, i.w, i.h)).collect();
    let wrong = every_size(|size, screen| {
        let mut out = Vec::new();
        for (name, world) in worlds {
            for language in ["de", "en", "ru"] {
                let mut both = [worn(iv(), coat.clone()), worn(Rc::new(Village::new()), wusel_skin_village::frame_sizes())].map(|s| Desk::wearing(s, language, screen, world()));
                for kind in KINDS.into_iter().filter(|k| *k != "mind" && !OWN.contains(k) && (name != "room" || ["free", "people"].contains(k))) {
                    let [one, other] = both.each_mut().map(|d| {
                        d.show(kind);
                        shape(d)
                    });
                    out.extend(compared(&one, &other, screen.unit()).map(|w| format!("{kind} {name} {size} {language}: {w}")));
                }
            }
        }
        out
    });
    assert!(wrong.is_empty(), "{} pages differ:\n{}", wrong.len(), wrong.join("\n"));
}

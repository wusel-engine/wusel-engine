// SPDX-License-Identifier: GPL-3.0-or-later

//! The looks of the menu at a [`Desk`], for tests of all of them.
#![allow(dead_code)]

use crate::desk::Desk;
use std::{borrow::Cow, rc::Rc, sync::OnceLock};
use wusel_input::draw::Image;
use wusel_menu::{sample, usual::Usual};
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_stone::Stone;
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_skin_village::Village;
use wusel_ui::{
    draw::Pic,
    files::Large,
    node::{Id, Node},
    page::Page,
    screen::Room,
    skin::Skin,
    theme::Theme,
};

pub const LOOKS: [&str; 8] = ["paper", "night", "living", "storybook", "toybox", "village", "oak", "stone"];
pub const LANGUAGES: [&str; 6] = ["en", "de", "es", "fr", "ru", "zh-Hans"];

type Sizes = Vec<(String, u32, u32)>;

/// One of our looks. Nobody looks at its pictures here: only how large they are counts, and they
/// are painted once for all threads.
struct Blind(Box<dyn Skin>, &'static Sizes);

impl Blind {
    fn new(skin: impl Skin + 'static, sizes: &'static OnceLock<Sizes>) -> Rc<dyn Skin> {
        let sizes = sizes.get_or_init(|| skin.pictures().into_iter().map(|(name, i)| (name, i.w, i.h)).collect());
        Rc::new(Usual(Rc::new(Blind(Box::new(skin), sizes)), None))
    }
}

impl Skin for Blind {
    fn theme(&self) -> &Theme {
        self.0.theme()
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        self.0.arrange(page, room)
    }

    fn builds(&self, page: &Page) -> bool {
        self.0.builds(page)
    }

    fn backdrop(&self, page: &Page) -> wusel_ui::skin::Backdrop {
        self.0.backdrop(page)
    }

    fn ground(&self, room: &Room, high: f32) -> Option<Node> {
        self.0.ground(room, high)
    }

    fn emblem(&self, of: Id, there: bool) -> Option<Pic> {
        self.0.emblem(of, there)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        self.1.iter().map(|(name, w, h)| (name.clone(), Image { w: *w, h: *h, rgba: Vec::new() })).collect()
    }

    fn files(&self) -> Vec<(String, wusel_ui::files::Bytes)> {
        self.0.files()
    }

    fn alive(&self, list: &mut wusel_ui::draw::List, now: f64, calm: bool) -> f64 {
        self.0.alive(list, now, calm)
    }
}

static SIZES: [OnceLock<Sizes>; 6] = [const { OnceLock::new() }; 6];

thread_local! {
    static OURS: [Rc<dyn Skin>; 6] = [
        Blind::new(Living::new(), &SIZES[0]),
        Blind::new(Storybook::new(1.0), &SIZES[1]),
        Blind::new(Toybox::new("Wusel Engine", 0.06), &SIZES[2]),
        Blind::new(Village::new(), &SIZES[3]),
        Blind::new(Oak::new(), &SIZES[4]),
        Blind::new(Stone::new(""), &SIZES[5]),
    ];
}

/// Puts on a look and speaks a language. Nobody looks at its large pictures: they count as read.
pub fn wear(d: &mut Desk, look: &str, language: &str) {
    wear_all(d, look, language);
    for (name, _) in d.skin.files() {
        d.ui.give(&name, Large { w: 1, h: 1, levels: Vec::new() });
    }
}

/// The same, and what is in its files is read when it is seen.
pub fn wear_all(d: &mut Desk, look: &str, language: &str) {
    if let Some(n) = LOOKS[2..].iter().position(|l| *l == look) {
        d.skin = OURS.with(|o| o[n].clone());
        d.ui.wear(d.skin.clone());
    }
    d.ui.language = language.into();
    d.menu.speak(&mut d.ui, sample::say(language));
}

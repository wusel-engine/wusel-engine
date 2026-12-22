// SPDX-License-Identifier: GPL-3.0-or-later

//! The skin as the pictures and the tests wear it: it keeps what it was given
//! and made of it, and paints its pictures only once.

use std::{borrow::Cow, cell::Cell, cell::RefCell, collections::HashSet, sync::OnceLock};
use wusel_input::draw::Image;
use wusel_menu::usual::forgotten;
use wusel_skin_living::Living;
use wusel_ui::{
    draw::{Pic, State},
    geom::Rect,
    node::{Kind, Node},
    page::Page,
    screen::Room,
    skin::{Backdrop, Go, Skin},
    theme::Theme,
};

/// All pictures of the skin.
pub fn art() -> &'static [(String, Image)] {
    static ART: OnceLock<Vec<(String, Image)>> = OnceLock::new();
    ART.get_or_init(|| Living::new().pictures())
}

/// The skin, and what it was given and has made of it.
#[derive(Default)]
pub struct Watched {
    skin: Living,
    /// Say that nobody has ever heard of the kinds `options` and `maps`.
    pub strange: Cell<bool>,
    pub page: RefCell<Option<Page>>,
    pub lost: RefCell<Vec<String>>,
    /// Every picture it has asked for.
    pub asked: RefCell<HashSet<Pic>>,
}

fn walk(n: &Node, asked: &mut HashSet<Pic>) {
    if let Kind::Picture { pic, .. } = &n.kind {
        asked.insert(*pic);
    }
    n.kids.iter().for_each(|k| walk(k, asked));
}

impl Skin for Watched {
    fn theme(&self) -> &Theme {
        self.skin.theme()
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        // two of them as if nobody had ever heard of them
        let strange = |k: &str| Page { kind: k.into(), ..page.clone() };
        let n = match &*page.kind {
            "options" if self.strange.get() => self.skin.arrange(&strange("nobody"), room),
            "maps" if self.strange.get() => self.skin.arrange(&strange("nobody-list"), room),
            _ => self.skin.arrange(page, room),
        }?;
        self.lost.borrow_mut().extend(forgotten(page, &n).into_iter().map(|s| format!("{} forgets {s}", page.kind)));
        walk(&n, &mut self.asked.borrow_mut());
        *self.page.borrow_mut() = Some(page.clone());
        Some(n)
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        self.skin.backdrop(page)
    }

    fn go(&self, from: &str, to: &str) -> Go {
        self.skin.go(from, to)
    }

    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        self.skin.motion(go, t, leaving, back, screen)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.skin.fonts()
    }

    /// Only their sizes: that is enough to arrange pages.
    fn pictures(&self) -> Vec<(String, Image)> {
        art().iter().map(|(n, i)| (n.clone(), Image { w: i.w, h: i.h, rgba: Vec::new() })).collect()
    }
}

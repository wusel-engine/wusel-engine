// SPDX-License-Identifier: GPL-3.0-or-later

//! The real pages in this skin, with the made-up world of `wusel-menu` and
//! simulated devices, for the pictures and the tests.

use super::{
    desk::{Desk, pictures},
    watched::Watched,
};
use std::{collections::HashMap, rc::Rc};
use wusel_input::{device::PadButton, draw::Image};
use wusel_menu::{
    KINDS, sample,
    words::{self, Say},
    world::{Local, Picture},
};
use wusel_ui::{
    draw::{Cmd, List, Pic},
    geom::Rect,
    node::id,
    screen::Screen,
};

pub const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ru", "zh-Hans", "pl"];

/// What is opened for each picture that is no page of its own.
const MORE: [&str; 13] = ["room", "world", "nobody", "nobody-list", "choose", "colors", "seat", "message", "behind", "crowd", "crowd-all", "crowd-repeat", "crowd-end"];

thread_local! {
    pub static SKIN: Rc<Watched> = Rc::default();
}

/// How a page is looked at.
#[derive(Clone, Copy)]
pub struct Look {
    pub pad: bool,
    pub people: usize,
    /// The world with next to nothing in it.
    pub empty: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look { pad: true, people: 1, empty: false }
    }
}

pub fn kinds() -> impl Iterator<Item = &'static str> {
    // (the page about the games is the same in all looks, see `wusel_menu::first`, and so are the choice of the
    // game, the commands, the vote and the page over a match, see `wusel_menu::usual`: none of them ever asks
    // this look, and the menu's own tests try them all)
    KINDS.into_iter().filter(|k| !["mind", "files", "games", "commands", "vote", "saving"].contains(k)).chain(MORE)
}

/// The options of the made-up client are in English and German only: here
/// they are in the letters of the language, about as long as they would be.
fn letters(language: &str, text: &str) -> String {
    const RU: &str = "абцдефгхийклмнопкрстуввхыз";
    const ZH: &str = "的一是在不了有和人这中大为上个国我以要他时来用们生";
    let mut out = String::new();
    let mut n = 0;
    for c in text.chars() {
        let at = (c.to_ascii_lowercase() as usize).wrapping_sub('a' as usize);
        if at >= 26 {
            // no spaces between Chinese words
            if !(language == "zh-Hans" && c == ' ') {
                out.push(c);
            }
        } else if language == "zh-Hans" {
            n += 1;
            if n % 3 == 1 {
                out.push(ZH.chars().nth((at + n) % 25).unwrap());
            }
        } else {
            let r = RU.chars().nth(at).unwrap();
            out.extend(if c.is_ascii_uppercase() { r.to_uppercase().next() } else { Some(r) });
            n += 1;
            if n % 8 == 7 {
                out.push('ь');
            }
        }
    }
    out
}

/// The texts of the pages.
fn own(language: &str) -> &'static str {
    match language {
        "es" => include_str!("../../../wusel-menu/i18n/es.ftl"),
        "fr" => include_str!("../../../wusel-menu/i18n/fr.ftl"),
        "ru" => include_str!("../../../wusel-menu/i18n/ru.ftl"),
        "pl" => include_str!("../../../wusel-menu/i18n/pl.ftl"),
        _ => include_str!("../../../wusel-menu/i18n/zh-Hans.ftl"),
    }
}

pub fn say(language: &'static str) -> Say {
    if ["en", "de"].contains(&language) {
        return sample::say(language);
    }
    let english = sample::say("en");
    let client = wusel_catalog::messages::CATALOGS.iter().find(|c| c.0 == language).map_or("", |c| c.1);
    let all: HashMap<&str, &str> = words::lines(client).chain(words::lines(own(language))).collect();
    Rc::new(move |key, with| {
        let one = words::numbered(language, key, with);
        if let Some(t) = one.and_then(|k| all.get(&*k)).or_else(|| all.get(key)) {
            return Some(words::fill(t, with));
        }
        let text = english(key, with)?;
        Some(if ["ru", "zh-Hans"].contains(&language) { letters(language, &text) } else { text })
    })
}

pub fn sit(kind: &str, language: &'static str, screen: Screen, look: Look) -> Desk {
    let mut world = match kind {
        _ if look.empty => sample::empty(),
        "room" => sample::room_world(),
        "crowd" | "crowd-all" | "crowd-repeat" | "crowd-end" => sample::crowd_world(),
        _ => sample::full(),
    };
    if let (Some(first), true) = (world.people.first().cloned(), look.people > 1) {
        let one = |n: usize| Local { seat: n, name: PEOPLE[n].into(), ..first.clone() };
        world.people = (0..look.people).map(one).collect();
        world.can.people = 12;
    }
    SKIN.with(|s| s.strange.set(kind.starts_with("nobody")));
    let mut d = Desk::new("night", "en", screen, world);
    d.ui.language = language.into();
    d.ui.wear(SKIN.with(|s| s.clone()));
    d.menu.speak(&mut d.ui, say(language));
    if look.people > 1 {
        (d.input.seats.single, d.input.seats.open) = (false, true);
    }
    if look.pad {
        for n in 0..look.people as u64 {
            d.plug_pad(n + 1);
        }
        d.frame();
        if look.people > 1 {
            for n in 0..look.people as u64 {
                d.push(n + 1, PadButton::South);
            }
        }
    }
    go(&mut d, kind);
    d
}

const PEOPLE: [&str; 12] = ["Alba", "Bruno", "Chiara", "Dimitri", "Élodie", "Finn", "Greta", "Haruto", "Иван", "Jasper", "Kata Szabó", "小明"];

fn go(d: &mut Desk, kind: &str) {
    match kind {
        "room" | "crowd" => d.show("free"),
        "crowd-all" => {
            d.show("free");
            // (it may be behind another button)
            if d.ui.rect(id("everybody")).is_none() {
                press(d, "behind:*");
            }
            press(d, "everybody");
        }
        "crowd-repeat" => d.show("repeat"),
        "crowd-end" => d.show("result"),
        "world" => {
            d.menu.open_campaign(&mut d.ui, "s2:world");
            d.wait(1.0);
        }
        "nobody" => d.show("options"),
        "nobody-list" => d.show("maps"),
        "choose" | "colors" | "seat" => {
            // a match to choose in
            d.show("free");
            if kind == "colors" {
                d.show("people");
            }
            press(d, match kind {
                "choose" => "tribe:2",
                "colors" => "color:1",
                _ => "who:2",
            });
        }
        "message" => {
            d.show("saves");
            press(d, "delete");
        }
        "behind" => {
            d.show("maps");
            let part = ["behind:*", "behind:filter", "behind:story", "behind:act"].into_iter().find(|b| d.ui.rect(id(b)).is_some());
            match part {
                Some(b) => press(d, b),
                None => d.show("options"),
            }
        }
        _ => d.show(kind),
    }
}

fn press(d: &mut Desk, name: &str) {
    if d.ui.rect(id(name)).is_some() {
        d.click(name);
        d.wait(0.6);
    }
}

/// What stands for the pictures of the installed games.
pub fn picture(d: &Desk, pic: Pic) -> Option<Image> {
    let of = |s: &str| s.bytes().fold(7u32, |n, b| n.wrapping_mul(31).wrapping_add(b as u32)) % 97;
    Some(match d.menu.picture(pic)? {
        Picture::Campaign(c, _) => pictures::land(640, 480, of(&c)),
        Picture::Emblem(c) => pictures::land(640, 480, of(c)),
        Picture::Painting(c, _) => pictures::land(640, 480, of(&c)),
        Picture::Mission(c, m) | Picture::Briefing(c, m) => pictures::land(320, 200, of(&c) + of(&m)),
        Picture::Map(p) | Picture::MapLarge(p) | Picture::Walled(p, _) => pictures::land(640, 400, of(&p.to_string_lossy())),
        Picture::Save(s) | Picture::Replay(s) | Picture::Offer(s) => pictures::land(320, 200, of(&s)),
        _ => pictures::land(96, 96, pic.0 as u32 % 97),
    })
}

/// The colours of players.
pub fn colors() -> Vec<(Pic, Image)> {
    wusel_menu::Menu::new(sample::empty(), sample::say("en")).take_pictures()
}

/// Pictures in a list.
pub fn shown(list: &List) -> Vec<Pic> {
    let of = |c: &Cmd| if let Cmd::Picture { pic, .. } = c { Some(*pic) } else { None };
    list.cmds.iter().filter_map(of).collect()
}

/// What is behind the page, then the page.
pub fn paint(d: &mut Desk) -> List {
    let s = d.ui.screen();
    let mut list = List::default();
    if d.ui.live() {
        list.picture(id("live"), Rect::new(0.0, 0.0, s.w, s.h), 0.0, [255; 4]);
    }
    list.append(d.ui.paint(d.now).list);
    list
}

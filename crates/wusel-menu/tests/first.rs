// SPDX-License-Identifier: GPL-3.0-or-later

//! The first page of all, about the games: in every look, on every screen and
//! in every language it is whole, large enough to read on a phone, and every
//! button of it does something for a stick, a mouse and a finger.

mod desk;

use desk::{Desk, screens};
use std::{borrow::Cow, rc::Rc, sync::OnceLock};
use wusel_input::{device::PadButton as B, draw::Image};
use wusel_menu::{Menu, sample, usual::Usual, words};
use wusel_skin_living::Living;
use wusel_skin_storybook::Storybook;
use wusel_skin_toybox::Toybox;
use wusel_ui::{
    draw::Pic,
    node::{Id, Node},
    page::{Body, Page},
    screen::{Room, Screen},
    skin::Skin,
    theme::Theme,
    ui::What,
};

const LOOKS: [&str; 5] = ["paper", "night", "living", "storybook", "toybox"];
const LANGUAGES: [&str; 6] = ["en", "de", "es", "fr", "ru", "zh-Hans"];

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

    fn emblem(&self, of: Id, there: bool) -> Option<Pic> {
        self.0.emblem(of, there)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        self.1.iter().map(|(name, w, h)| (name.clone(), Image { w: *w, h: *h, rgba: Vec::new() })).collect()
    }
}

static SIZES: [OnceLock<Sizes>; 3] = [const { OnceLock::new() }; 3];

thread_local! {
    static OURS: [Rc<dyn Skin>; 3] = [
        Blind::new(Living::new(), &SIZES[0]),
        Blind::new(Storybook::new(1.0), &SIZES[1]),
        Blind::new(Toybox::new("Wusel Engine", 0.06), &SIZES[2]),
    ];
}

fn sit(look: &str, language: &str, screen: Screen, state: &str, root: bool) -> Desk {
    let mut d = Desk::new(if look == "paper" { look } else { "night" }, "en", screen, sample::first(state));
    if let Some(n) = LOOKS[2..].iter().position(|l| *l == look) {
        d.skin = OURS.with(|o| o[n].clone());
        d.ui.wear(d.skin.clone());
    }
    d.ui.language = language.into();
    let say = words::OTHERS.iter().find(|o| o.0 == language).map_or_else(|| sample::say(language), |o| words::of_file(o.1));
    if root {
        d.menu = Menu::new(sample::first(state), say);
        d.ui.forget_below();
        d.menu.open(&mut d.ui, "files");
        d.ui.forget_below();
    } else {
        d.menu.speak(&mut d.ui, say);
        d.menu.open(&mut d.ui, "files");
    }
    d.plug_pad(1);
    d.wait(1.0);
    d
}

/// One thread per screen.
fn everywhere(languages: &[&str], check: impl Fn(&mut Desk) -> Vec<String> + Sync) {
    let wrong: Vec<String> = std::thread::scope(|s| {
        let check = &check;
        let one = |(size, screen): (&'static str, Screen)| {
            s.spawn(move || {
                let mut out = Vec::new();
                for look in LOOKS {
                    for language in languages {
                        for state in sample::FIRST {
                            let mut d = sit(look, language, screen, state, true);
                            out.extend(check(&mut d).into_iter().map(|p| format!("{state} {look} {size} {language}: {p}")));
                        }
                    }
                }
                out
            })
        };
        let all: Vec<_> = more_screens().into_iter().map(one).collect();
        all.into_iter().flat_map(|t| t.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{} mistakes:\n{}", wrong.len(), wrong.iter().take(80).cloned().collect::<Vec<_>>().join("\n"));
}

/// Also phones with a coarser and a finer screen than the usual one.
fn more_screens() -> Vec<(&'static str, Screen)> {
    let mut all = screens();
    all.push(("cheap-phone", Screen::new(1600.0, 720.0).touched(10.6)));
    all.push(("fine-phone", Screen::new(2992.0, 1344.0).touched(19.3)));
    all.push(("tablet", Screen::new(2560.0, 1600.0).touched(10.4)));
    all
}

/// What is wrong with the page as it stands.
fn mistakes(d: &mut Desk) -> Vec<String> {
    let mut out = d.ui.problems();
    let s = d.ui.screen();
    if s.touch {
        out.extend(d.ui.texts().iter().filter(|t| t.size / s.mm < 2.45).map(|t| format!("{:.2} mm: {:?}", t.size / s.mm, t.text)));
    }
    if d.ui.rect(Id::from("all of it")).is_some() {
        out.push("there is too much of it".into());
    }
    out.extend(d.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {} to {}", d.menu.name_of(a), d.menu.name_of(b))));
    out
}

fn whole(languages: &[&str]) {
    everywhere(languages, |d| {
        let mut out = mistakes(d);
        // each of the games, and the explanation
        for name in ["folder:s1", "folder:s4", "folder:wl", "how"] {
            d.say(name, What::Press);
            d.wait(0.4);
            out.extend(mistakes(d).into_iter().map(|p| format!("{name}: {p}")));
        }
        out
    });
}

#[test]
fn it_is_whole_and_large() {
    whole(&LANGUAGES[..2]);
}

#[test]
fn also_in_spanish_and_french() {
    whole(&LANGUAGES[2..4]);
}

#[test]
fn also_in_other_letters() {
    whole(&LANGUAGES[4..]);
}

/// Everything on it does something where it is seen.
#[test]
fn a_mouse_and_a_finger_press_everything() {
    everywhere(&["de"], |d| {
        let mut out = Vec::new();
        d.quiet = true;
        let finger = d.screen.touch;
        for part in d.menu.shown().parts {
            let Body::Items(l) = &part.body else { continue };
            for i in l.items.iter() {
                let name = d.menu.name_of(i.id);
                // what is further down in a list is scrolled to first
                d.ui.focus(0, i.id, 0);
                d.wait(0.4);
                let Some(at) = d.at(i.id).filter(|at| *at != (0.0, 0.0)) else {
                    out.push(format!("{name} cannot be seen"));
                    continue;
                };
                let events = if finger { d.tap_at(at, 0.0) } else { d.click_at(at, 0.0) };
                if !events.iter().any(|e| e.id == i.id && e.what == What::Press) {
                    out.push(format!("{name} does nothing at {at:?}"));
                }
            }
        }
        out
    });
}

/// From the options there is a way back, and none to the menu.
#[test]
fn from_the_options() {
    let phone = screens().into_iter().find(|s| s.0 == "phone").unwrap().1;
    for look in LOOKS {
        let mut d = sit(look, "en", phone, "found", false);
        assert_eq!(mistakes(&mut d), Vec::<String>::new(), "{look}");
        let page = d.menu.shown();
        assert!(page.back.is_some() && page.item(Id::from("go-on")).is_none());
        d.push(1, B::East);
        d.wait(0.5);
        assert_eq!(d.menu.page(), "start");
        // the letters are as they were
        assert_eq!(d.ui.screen(), phone);
    }
}

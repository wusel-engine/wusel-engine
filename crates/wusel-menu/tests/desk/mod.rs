// SPDX-License-Identifier: GPL-3.0-or-later

//! The pages at a desk with simulated devices and a client that answers at
//! once: what a real program does every frame, for the tests and the pictures.
#![allow(dead_code)]

#[path = "../../../../crates/wusel-ui/examples/pages/paper.rs"]
mod paper;
#[path = "../../../../crates/wusel-ui/examples/pages/pictures.rs"]
pub mod pictures;

use std::{
    rc::Rc,
    sync::{
        LazyLock,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};
use wusel_input::{
    action::Actions,
    bindings::Bindings,
    defaults::{Game, Profile},
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadButton, TOUCH, TouchPhase},
    devices::{Devices, Found, Handle, Raw, Source, Unit},
    draw::Image,
    input::Input,
    key::Key,
};
use wusel_menu::{
    KINDS, Menu, Out,
    sample::{self, Client},
    usual::Usual,
    world::World,
};
use wusel_ui::{
    draw::Pic,
    node::Id,
    packed::Picture,
    page::{Body, Items},
    screen::Screen,
    skin::{Plain, Skin},
    text::Fonts,
    ui::{Event, Ui, What},
};

pub const SKINS: [&str; 2] = ["paper", "night"];
pub const LANGUAGES: [&str; 2] = ["en", "de"];

thread_local! {
    static KEPT: (Fonts, [Rc<dyn Skin>; 2]) = (load_fonts(), SKINS.map(load_skin));
}

pub fn skin(name: &str) -> Rc<dyn Skin> {
    KEPT.with(|k| k.1[(name != "paper") as usize].clone())
}

/// For tests that want the pictures of the paper too (before the first desk). Without it only
/// their sizes are known there: to unpack them for every page took a quarter of the time.
pub static WITH_PICTURES: AtomicBool = AtomicBool::new(false);

fn load_skin(name: &str) -> Rc<dyn Skin> {
    if name == "paper" {
        let paper = paper::Paper::new();
        let blind = cfg!(test) && !WITH_PICTURES.load(Relaxed);
        let sizes: Vec<_> = if blind { paper.packed().into_iter().map(|(pic, p)| (pic, p.size())).collect() } else { Vec::new() };
        let kept = move || sizes.iter().map(|(pic, (w, h))| (*pic, Picture::kept(*w, *h, Vec::new()).expect("a size"))).collect();
        return Rc::new(Usual(Rc::new(paper), if blind { Some(Box::new(kept)) } else { None }));
    }
    let night = include_str!("../../../../crates/wusel-ui/examples/pages/night.theme");
    Rc::new(Usual(Rc::new(Plain::read(night, Vec::new()).expect("the theme of the toolkit")), None))
}

/// The files are there once for all threads.
fn load_fonts() -> Fonts {
    static FILES: LazyLock<[&[u8]; 3]> = LazyLock::new(|| {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        ["LiberationSans-Regular.ttf", "LiberationSans-Bold.ttf", "NotoSansSC-Subset.otf"].map(|f| &*std::fs::read(dir.join(f)).expect("a font").leak())
    });
    let mut f = Fonts::default();
    for (name, file) in ["regular", "bold", "chinese"].into_iter().zip(*FILES) {
        f.add(name, file);
    }
    f
}

/// Name and size: those of the toolkit's own tests.
pub fn screens() -> Vec<(&'static str, Screen)> {
    let phone = Screen { safe: wusel_ui::geom::Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) };
    vec![
        ("handheld", Screen::new(1280.0, 720.0)),
        ("deck", Screen::new(1280.0, 800.0).touched(7.95)),
        ("desktop", Screen::new(1920.0, 1080.0)),
        ("tv", Screen::new(3840.0, 2160.0).tv()),
        ("uhd", Screen::new(3840.0, 2160.0).at_desk(1.0)),
        ("phone", phone.touched(15.7)),
        ("square", Screen::new(1024.0, 768.0)),
        ("large-text", Screen::new(1920.0, 1080.0).zoomed(1.5)),
        ("largest-text", Screen::new(1920.0, 1080.0).zoomed(2.0)),
    ]
}

/// The page over the land that somebody begins on.
pub fn over_land(skin_name: &str, language: &str, screen: Screen, c: &wusel_menu::choosing::Choosing, say: &wusel_menu::words::Say) -> Ui {
    alone(skin_name, language, screen, c.page(say))
}

/// A page that the client makes, without the menu.
pub fn alone(skin_name: &str, language: &str, screen: Screen, page: wusel_ui::page::Page) -> Ui {
    let mut ui = Ui::new(skin(skin_name), KEPT.with(|k| k.0.clone()), screen);
    ui.language = language.into();
    (ui.pointers, ui.pad_pointers) = (true, true);
    ui.open(page);
    for n in 1..20 {
        ui.tick(n as f64 * 0.1);
        ui.paint(n as f64 * 0.1);
    }
    ui
}

pub struct Desk {
    pub menu: Menu,
    pub client: Client,
    pub ui: Ui,
    pub skin: Rc<dyn Skin>,
    pub input: Input,
    pub now: f64,
    /// Before a page asks for larger letters.
    pub screen: Screen,
    /// Nothing is done about what is pressed.
    pub quiet: bool,
    /// The large pictures of a look, which a thread of its own reads, are waited for after every
    /// step, while the clock stands still: as on a machine that reads them at once.
    pub patient: bool,
    /// Pictures the pages made themselves.
    pub plain: Vec<(Pic, Image)>,
    /// Pictures somebody asked for.
    pub shown: Vec<Pic>,
}

impl Desk {
    pub fn new(skin_name: &str, language: &str, screen: Screen, world: World) -> Desk {
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let mut ui = Ui::new(skin(skin_name), KEPT.with(|k| k.0.clone()), screen);
        ui.language = language.into();
        ui.done_word = "OK".into();
        let menu = Menu::new(world, sample::say(language)).seeded(7);
        let mut d = Desk { menu, client: Client::default(), ui, skin: skin(skin_name), input: Input::new(Devices::simulated(), bindings, screen.touch), now: 10.0, screen, quiet: false, patient: false, plain: Vec::new(), shown: Vec::new() };
        for (pic, i) in d.menu.take_pictures() {
            d.ui.picture(pic, i.w as f32, i.h as f32);
            d.plain.push((pic, i));
        }
        d.menu.open(&mut d.ui, "start");
        d
    }

    /// From the beginning, without the start page.
    pub fn unmade(&mut self) {
        let mut ui = Ui::new(self.skin.clone(), KEPT.with(|k| k.0.clone()), self.screen);
        (ui.language, ui.done_word) = (self.ui.language.clone(), "OK".into());
        for (pic, i) in &self.plain {
            ui.picture(*pic, i.w as f32, i.h as f32);
        }
        self.ui = ui;
        self.menu.begin_unseen();
    }

    /// Straight to a page; the start page stays below it.
    pub fn show(&mut self, kind: &str) {
        assert!(KINDS.contains(&kind), "{kind}");
        if ["campaign", "briefing"].contains(&kind) && !self.menu.world.campaigns.is_empty() {
            self.menu.open_campaign(&mut self.ui, "s4:dark");
            if kind == "briefing" {
                self.menu.open(&mut self.ui, kind);
            }
        } else if kind != "start" {
            if kind == "welcome" {
                // as on a first start: nobody has a preset of their own yet
                self.menu.world.preset = 2;
            }
            self.menu.open(&mut self.ui, kind);
        }
        self.wait(1.0);
    }

    pub fn frame(&mut self) -> Vec<Event> {
        self.step(1.0 / 60.0)
    }

    fn step(&mut self, seconds: f64) -> Vec<Event> {
        self.now += seconds;
        let events = self.ui.run(&mut self.input, self.now);
        for e in events.iter().filter(|_| !self.quiet) {
            self.menu.event(&mut self.ui, e);
        }
        self.client.serve(&mut self.menu, &mut self.ui);
        self.ui.set_screen(wusel_menu::first::screen(self.menu.page(), self.screen));
        for pic in self.ui.take_wanted() {
            if self.menu.picture(pic).is_some() {
                self.ui.lend(pic, 640.0, 400.0);
                self.shown.push(pic);
            }
        }
        self.ui.paint(self.now);
        if self.patient {
            let begin = std::time::Instant::now();
            while self.ui.large().1 {
                assert!(begin.elapsed().as_secs() < 60, "a picture does not come");
                std::thread::sleep(std::time::Duration::from_millis(1));
                self.ui.paint(self.now);
            }
        }
        events
    }

    /// Time passes, in larger steps than on a screen: nobody watches.
    pub fn wait(&mut self, seconds: f64) -> Vec<Event> {
        let n = (seconds * 8.0).ceil().max(2.0);
        (0..n as usize).flat_map(|_| self.step(seconds / n)).collect()
    }

    pub fn plug_pad(&mut self, n: u64) {
        let (vendor, product) = (0x045eu16, 0x0b13u16);
        let guid = format!("03000000{:04x}0000{:04x}000000000000", vendor.swap_bytes(), product.swap_bytes());
        let unit = Unit::Port(format!("port {n}"));
        let found = Found { name: format!("pad {n}"), vendor, product, unit, guid, order: n as u32, ..Found::default() };
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
    }

    /// Press and release.
    pub fn push(&mut self, n: u64, button: PadButton) -> Vec<Event> {
        let mut out = Vec::new();
        for down in [true, false] {
            self.input.devices.feed(Handle(Source::Fed, n), Raw::Event(EventKind::Pad { button, down }));
            out.extend(self.frame());
        }
        out
    }

    /// Press and hold for so long.
    pub fn hold(&mut self, n: u64, button: PadButton, seconds: f64) {
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Event(EventKind::Pad { button, down: true }));
        self.wait(seconds);
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Event(EventKind::Pad { button, down: false }));
        self.frame();
    }

    pub fn key(&mut self, key: Key) -> Vec<Event> {
        let mut out = Vec::new();
        for down in [true, false] {
            let ch = key.us_char();
            self.input.devices.window(KEYBOARD, EventKind::Key { key, ch, down, repeat: false });
            if let Some(c) = ch.filter(|c| down && !c.is_control()) {
                self.input.devices.window(KEYBOARD, EventKind::Text(c.to_string()));
            }
            out.extend(self.frame());
        }
        out
    }

    pub fn cursor(&mut self, x: f32, y: f32) -> Vec<Event> {
        self.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
        self.frame()
    }

    pub fn click_at(&mut self, (x, y): (f32, f32), held: f64) -> Vec<Event> {
        let mut out = self.cursor(x, y);
        for down in [true, false] {
            self.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down });
            out.extend(self.frame());
            if down && held > 0.0 {
                out.extend(self.wait(held));
            }
        }
        out
    }

    pub fn tap_at(&mut self, (x, y): (f32, f32), held: f64) -> Vec<Event> {
        let mut out = Vec::new();
        for phase in [TouchPhase::Down, TouchPhase::Up] {
            self.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase, x, y });
            out.extend(self.frame());
            if phase == TouchPhase::Down && held > 0.0 {
                out.extend(self.wait(held));
            }
        }
        out
    }

    /// The middle of something, on the screen.
    pub fn at(&mut self, what: impl Into<Id>) -> Option<(f32, f32)> {
        self.ui.rect(what.into()).map(|r| r.center())
    }

    /// List and number of a row.
    pub fn row(&self, name: &str) -> Option<(Id, usize, String)> {
        let id = Id::from(name);
        self.menu.shown().parts.iter().find_map(|p| {
            let Body::Items(l) = &p.body else { return None };
            let n = l.items.iter().position(|i| i.id == id)?;
            Some((l.id, n, l.items[n].name.to_string()))
        })
    }

    /// Bring it into view if it is further down, and click it.
    pub fn click(&mut self, name: &str) {
        self.ui.focus(0, name, 0);
        self.wait(0.4);
        let at = self.at(name).or_else(|| {
            // a row of a long list has no place of its own: where its name is
            let (list, n, text) = self.row(name)?;
            self.ui.focus(0, list, n);
            self.wait(0.6);
            let r = self.ui.rect(list)?;
            let text = self.ui.texts().iter().find(|t| *t.text == *text && r.contains(t.at.center().0, t.at.center().1))?;
            Some(text.at.center())
        });
        let at = at.unwrap_or_else(|| panic!("{name} is not on {}", self.menu.page()));
        self.click_at(at, 0.0);
        self.wait(0.4);
    }

    /// Go to a row of a list and choose it, without doing what a press on a chosen one does.
    pub fn choose(&mut self, name: &str) {
        let id = Id::from(name);
        let (list, n, _) = self.row(name).unwrap_or_else(|| panic!("{name} is not on {}", self.menu.page()));
        self.ui.focus(0, list, n);
        self.wait(0.6);
        let chosen = |d: &Desk| {
            let of = |l: &Items| l.chosen.is_some_and(|n| l.items[n].id == id);
            d.menu.shown().parts.iter().any(|p| matches!(&p.body, Body::Items(l) if of(l)))
        };
        // (with a controller one is at what is chosen, others press)
        if !chosen(self) {
            self.say(name, What::Press);
        }
        assert!(chosen(self), "{name} is not chosen on {}", self.menu.page());
    }

    /// Something people do to a control: what the toolkit would report.
    pub fn say(&mut self, name: &str, what: What) {
        self.say_on(self.ui.page(), name, what);
    }

    /// The same on a sheet over the page.
    pub fn say_on(&mut self, page: impl Into<Id>, name: &str, what: What) {
        self.menu.event(&mut self.ui, &Event { seat: 0, page: page.into(), id: name.into(), index: 0, what });
        self.client.serve(&mut self.menu, &mut self.ui);
        self.wait(0.2);
    }

    pub fn asked(&self, f: impl Fn(&Out) -> bool) -> usize {
        self.client.done.iter().filter(|o| f(o)).count()
    }

    /// Words that can be read now.
    pub fn reads(&self, text: &str) -> bool {
        self.ui.texts().iter().any(|t| t.text.contains(text))
    }

    /// All that can be read, for messages.
    pub fn texts(&self) -> Vec<String> {
        self.ui.texts().iter().map(|t| t.text.to_string()).collect()
    }
}

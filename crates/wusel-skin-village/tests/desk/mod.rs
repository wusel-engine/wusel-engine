// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the menu, with its made-up world, in this skin: at a desk with
//! simulated devices and a client that answers at once.
#![allow(dead_code)]

#[path = "../../../wusel-ui/examples/pages/pictures.rs"]
pub mod pictures;

use std::rc::Rc;
use wusel_input::{
    action::Actions,
    bindings::Bindings,
    defaults::{Game, Profile},
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadButton},
    devices::{Devices, Found, Handle, Raw, Source, Unit},
    input::Input,
    key::Key,
    draw::Image,
};
use wusel_skin_village::Village;
use wusel_menu::{
    KINDS, Menu,
    sample::{self, Client},
    usual::Usual,
    words::Say,
    world::World,
};
use wusel_ui::{
    node::{Id, id},
    screen::Screen,
    skin::Skin,
    text::Fonts,
    ui::{Event, Ui},
};

thread_local! {
    static FONTS: Fonts = load_fonts();
}

fn load_fonts() -> Fonts {
    let mut f = Fonts::default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf"), ("chinese", "NotoSansSC-Subset.otf")] {
        f.add(name, std::fs::read(dir.join(file)).expect("a font"));
    }
    f
}

/// Name and size.
pub fn screens() -> Vec<(&'static str, Screen)> {
    let phone = Screen { safe: wusel_ui::geom::Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) };
    vec![
        ("handheld", Screen::new(1280.0, 720.0)),
        ("deck", Screen::new(1280.0, 800.0).touched(7.95)),
        ("desktop", Screen::new(1920.0, 1080.0)),
        ("tv", Screen::new(3840.0, 2160.0).tv()),
        ("phone", phone.touched(15.7)),
        ("wqhd", Screen::new(2560.0, 1440.0)),
        ("uhd", Screen::new(3840.0, 2160.0)),
        ("ultrawide", Screen::new(2560.0, 1080.0)),
        ("square", Screen::new(1024.0, 768.0)),
        ("large-text", Screen::new(1920.0, 1080.0).zoomed(1.5)),
        ("largest-text", Screen::new(1920.0, 1080.0).zoomed(2.0)),
    ]
}

/// English and German are the menu's own. Of the others only letters and
/// length are true: enough to see whether they fit and have a font.
pub fn say(language: &str) -> Say {
    let plain = sample::say(if language == "de" { "de" } else { "en" });
    match language {
        "ru" => Rc::new(move |key, with| Some(plain(key, with)?.chars().map(cyrillic).collect())),
        "zh-Hans" => Rc::new(move |key, with| Some(chinese(&plain(key, with)?))),
        _ => plain,
    }
}

fn cyrillic(c: char) -> char {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyz";
    const TO: [char; 26] = ['а', 'б', 'ц', 'д', 'е', 'ф', 'г', 'ж', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п', 'щ', 'р', 'с', 'т', 'у', 'в', 'ш', 'х', 'ы', 'з'];
    match FROM.find(c.to_ascii_lowercase()) {
        Some(n) if c.is_uppercase() => TO[n].to_uppercase().next().unwrap_or(c),
        Some(n) => TO[n],
        None => c,
    }
}

fn chinese(s: &str) -> String {
    const SIGNS: [char; 16] = ['战', '役', '地', '图', '设', '置', '游', '戏', '自', '由', '继', '续', '玩', '关', '的', '在'];
    let (mut out, mut n) = (String::new(), 0);
    for c in s.chars() {
        if c.is_alphabetic() {
            if n % 3 == 0 {
                out.push(SIGNS[(c as usize + n) % 16]);
            }
            n += 1;
        } else if c != ' ' {
            out.push(c);
        }
    }
    out
}

pub struct Desk {
    pub menu: Menu,
    pub client: Client,
    pub ui: Ui,
    pub skin: Rc<dyn Skin>,
    pub input: Input,
    pub now: f64,
    /// Pictures the pages have asked for.
    pub wanted: Vec<wusel_ui::draw::Pic>,
}

impl Desk {
    /// `seen`: with its pictures; without them only their sizes are known.
    pub fn new(seen: bool, language: &str, screen: Screen, world: World) -> Desk {
        let skin: Rc<dyn Skin> = Rc::new(Village::new());
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let pictures = if seen { skin.pictures() } else { Vec::new() };
        let mut ui = Ui::with_pictures(Rc::new(Usual(skin.clone())), pictures, FONTS.with(|f| f.clone()), screen);
        if !seen {
            for (name, w, h) in wusel_skin_village::frame_sizes() {
                ui.picture(id(&name), w as f32, h as f32);
            }
        }
        ui.language = language.into();
        ui.done_word = "OK".into();
        let menu = Menu::new(world, say(language)).seeded(7);
        let mut d = Desk { menu, client: Client::default(), ui, skin, input: Input::new(Devices::simulated(), bindings, screen.touch), now: 10.0, wanted: Vec::new() };
        for (pic, i) in d.menu.take_pictures() {
            d.ui.picture(pic, i.w as f32, i.h as f32);
        }
        d.menu.open(&mut d.ui, "start");
        d
    }

    /// Straight to a page; the start page stays below it.
    pub fn show(&mut self, kind: &str) {
        assert!(KINDS.contains(&kind), "{kind}");
        if kind == "campaign" {
            let id = self.menu.world.campaigns.first().map_or(String::new(), |_| "s4:dark".into());
            self.menu.open_campaign(&mut self.ui, &id);
        } else if kind != "start" {
            self.menu.open(&mut self.ui, kind);
        }
        self.wait(1.0);
    }

    pub fn frame(&mut self) -> Vec<Event> {
        self.now += 1.0 / 60.0;
        let events = self.ui.run(&mut self.input, self.now);
        for e in &events {
            self.menu.event(&mut self.ui, e);
        }
        self.client.serve(&mut self.menu, &mut self.ui);
        for pic in self.ui.take_wanted() {
            if self.menu.picture(pic).is_some() {
                self.ui.picture(pic, 480.0, 300.0);
                self.wanted.push(pic);
            }
        }
        self.ui.paint(self.now);
        events
    }

    /// At a third of the usual pace, to get on with it.
    pub fn wait(&mut self, seconds: f64) -> Vec<Event> {
        let more = |d: &mut Self| {
            d.now += 1.0 / 30.0;
            d.frame()
        };
        (0..(seconds * 20.0).ceil() as usize).flat_map(|_| more(self)).collect()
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

    pub fn click_at(&mut self, (x, y): (f32, f32)) {
        self.cursor(x, y);
        for down in [true, false] {
            self.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down });
            self.frame();
        }
    }

    /// The middle of something, on the screen.
    pub fn at(&mut self, what: impl Into<Id>) -> Option<(f32, f32)> {
        self.ui.rect(what.into()).map(|r| r.center())
    }

    /// Bring it into view if it is further down, and click it.
    pub fn click(&mut self, name: &str) {
        self.ui.focus(0, name, 0);
        self.wait(0.4);
        let at = self.at(name).unwrap_or_else(|| panic!("{name} is not on {}", self.menu.page()));
        self.click_at(at);
        self.wait(0.4);
    }
}

/// What the client would draw for a picture of the menu.
pub fn picture(d: &Desk, pic: wusel_ui::draw::Pic) -> Option<Image> {
    let p = d.menu.picture(pic)?;
    let n = id(&format!("{p:?}")).0 as u32 % 97;
    Some(pictures::land(480, 300, n + 2))
}

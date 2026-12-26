// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the menu, with its made-up world, in this skin: at a desk with
//! simulated devices and a client that answers at once.

use super::desk::{FONTS, blind, map_picture, sizes};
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
use wusel_menu::{
    KINDS, Menu,
    sample::{self, Client},
    usual::Usual,
    words::{self, Say},
    world::World,
};
use wusel_ui::{
    node::{Id, id},
    screen::Screen,
    skin::Skin,
    ui::{Event, Ui},
};

/// The menu's own texts in this language.
pub fn say(language: &str) -> Say {
    words::OTHERS.iter().find(|o| o.0 == language).map_or_else(|| sample::say(language), |o| words::of_file(o.1))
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
    /// `skin`: to be seen; without one nobody looks.
    pub fn new(skin: Option<Rc<dyn Skin>>, language: &str, screen: Screen, world: World) -> Desk {
        let skin = skin.unwrap_or_else(blind);
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        // (without files nobody looks: only the sizes count)
        let blind = skin.files().is_empty();
        let mut ui = Ui::new(Rc::new(Usual(skin.clone(), None)), FONTS.with(|f| f.clone()), screen);
        if blind {
            sizes(&mut ui);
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
        if ["campaign", "briefing"].contains(&kind) {
            let id = self.menu.world.campaigns.first().map_or(String::new(), |_| "s4:dark".into());
            self.menu.open_campaign(&mut self.ui, &id);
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

    /// In the largest steps the toolkit takes (a tenth of a second), to get on with it.
    pub fn wait(&mut self, seconds: f64) -> Vec<Event> {
        let n = (seconds * 10.0).ceil().max(2.0);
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
    Some(map_picture(n, 480, 300))
}

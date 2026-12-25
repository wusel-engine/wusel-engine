//! The example application at a desk with simulated devices: what a real
//! program does every frame, for the pictures and the tests.

use super::{app::App, paper::Paper, pictures, words};
use std::rc::Rc;
use wusel_input::{
    action::Actions,
    bindings::Bindings,
    defaults::{Game, Profile},
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadAxis, PadButton, TOUCH, TouchPhase},
    devices::{Devices, Found, Handle, Raw, Source, Unit},
    draw::Image,
    input::Input,
    key::Key,
};
use wusel_ui::{
    node::{Id, id},
    screen::Screen,
    skin::{Plain, Skin},
    text::Fonts,
    ui::{Event, Ui},
};

pub const SKINS: [&str; 2] = ["paper", "night"];

thread_local! {
    static KEPT: (Fonts, [Rc<dyn Skin>; 2]) = (load_fonts(), SKINS.map(load_skin));
}

pub fn skin(name: &str) -> Rc<dyn Skin> {
    KEPT.with(|k| k.1[(name != "paper") as usize].clone())
}

pub fn fonts() -> Fonts {
    KEPT.with(|k| k.0.clone())
}

fn load_skin(name: &str) -> Rc<dyn Skin> {
    if name == "paper" {
        return Rc::new(Paper::new());
    }
    match Plain::read(include_str!("night.theme"), Vec::new()) {
        Ok(s) => Rc::new(s),
        Err(e) => {
            eprintln!("night.theme, {e}");
            Rc::new(Plain::default())
        }
    }
}

fn load_fonts() -> Fonts {
    let mut f = Fonts::default();
    let dir = words::folder("assets/fonts").unwrap_or_default();
    for (name, file) in
        [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf"), ("chinese", "NotoSansSC-Subset.otf")]
    {
        f.add(name, std::fs::read(dir.join(file)).unwrap_or_default());
    }
    f
}

/// Name, size, and what is special about it.
pub fn screens() -> Vec<(&'static str, Screen)> {
    let phone = Screen { safe: wusel_ui::geom::Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) };
    vec![
        ("handheld", Screen::new(1280.0, 720.0)),
        ("deck", Screen::new(1280.0, 800.0).touched(7.95)),
        ("desktop", Screen::new(1920.0, 1080.0)),
        ("tv", Screen::new(3840.0, 2160.0).tv()),
        ("phone", phone.touched(15.7)),
        ("square", Screen::new(1024.0, 768.0)),
        ("large-text", Screen::new(1920.0, 1080.0).zoomed(1.5)),
        ("largest-text", Screen::new(1920.0, 1080.0).zoomed(2.0)),
    ]
}

pub struct Desk {
    pub app: App,
    pub ui: Ui,
    pub input: Input,
    pub now: f64,
}

impl Desk {
    pub fn new(skin_name: &str, language: &str, screen: Screen) -> Desk {
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let mut ui = Ui::new(skin(skin_name), fonts(), screen);
        ui.language = language.into();
        let app = App::new(language);
        ui.done_word = app.words.get("settings-ok").into();
        let mut d = Desk { app, ui, input: Input::new(Devices::simulated(), bindings, screen.touch), now: 10.0 };
        for (k, _) in pictures_of_campaigns() {
            d.ui.picture(id(k), 320.0, 200.0);
        }
        d.ui.open(d.app.page("start"));
        d
    }

    /// Straight to a page; the start page stays below it.
    pub fn show(&mut self, kind: &str) {
        if kind != "start" {
            let page = self.app.page(kind);
            self.ui.open(page);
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
            self.app.event(&mut self.ui, e);
        }
        self.ui.paint(self.now);
        events
    }

    /// In the largest steps the toolkit takes (a tenth of a second), to get on with it.
    pub fn wait(&mut self, seconds: f64) -> Vec<Event> {
        let n = (seconds * 10.0).ceil().max(2.0);
        (0..n as usize).flat_map(|_| self.step(seconds / n)).collect()
    }

    pub fn plug_pad(&mut self, n: u64, vendor: u16, product: u16) {
        let guid = format!("03000000{:04x}0000{:04x}000000000000", vendor.swap_bytes(), product.swap_bytes());
        let unit = Unit::Port(format!("port {n}"));
        let found = Found { name: format!("pad {n}"), vendor, product, unit, guid, order: n as u32, ..Found::default() };
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
    }

    pub fn raw(&mut self, n: u64, kind: EventKind) {
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Event(kind));
    }

    pub fn pad(&mut self, n: u64, button: PadButton, down: bool) {
        self.raw(n, EventKind::Pad { button, down });
    }

    pub fn axis(&mut self, n: u64, axis: PadAxis, value: f32) {
        self.raw(n, EventKind::Axis { axis, value });
    }

    /// Press and release.
    pub fn push(&mut self, n: u64, button: PadButton) -> Vec<Event> {
        self.pad(n, button, true);
        let mut out = self.frame();
        self.pad(n, button, false);
        out.extend(self.frame());
        out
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

    pub fn button(&mut self, down: bool) -> Vec<Event> {
        self.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down });
        self.frame()
    }

    pub fn click(&mut self, x: f32, y: f32) -> Vec<Event> {
        let mut out = self.cursor(x, y);
        out.extend(self.button(true));
        out.extend(self.button(false));
        out
    }

    pub fn finger(&mut self, phase: TouchPhase, x: f32, y: f32) -> Vec<Event> {
        self.input.devices.window(TOUCH, EventKind::Touch { finger: 1, phase, x, y });
        self.frame()
    }

    /// The middle of something, on the screen.
    pub fn at(&mut self, what: impl Into<Id>) -> (f32, f32) {
        self.ui.rect(what.into()).map_or((-1.0, -1.0), |r| r.center())
    }
}

/// What the application itself has to give the renderer.
pub fn pictures_of_campaigns() -> impl Iterator<Item = (&'static str, u32)> {
    super::app::CAMPAIGNS.iter().enumerate().map(|(n, c)| (c.0, n as u32))
}

pub fn campaign_picture(n: u32) -> Image {
    pictures::land(320, 200, n * 5 + n / 4)
}

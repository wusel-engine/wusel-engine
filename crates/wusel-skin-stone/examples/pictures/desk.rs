// SPDX-License-Identifier: GPL-3.0-or-later
//! The toolkit's example application in this skin, at a desk with simulated
//! devices: what a real program does every frame, for the pictures and tests.

use super::{app::App, words};
use std::{borrow::Cow, rc::Rc};
use wusel_skin_stone::Stone;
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
    skin::Skin,
    text::Fonts,
    ui::{Event, Ui},
};

thread_local! {
    pub static FONTS: Fonts = load_fonts();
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

/// Tells the pages how large the skin's pictures are.
pub fn sizes(ui: &mut Ui) {
    static KNOWN: std::sync::OnceLock<Vec<(String, f32, f32)>> = std::sync::OnceLock::new();
    let known = KNOWN.get_or_init(|| {
        let s = Stone::new("");
        let mut all: Vec<_> = s.pictures().into_iter().map(|(name, i)| (name, i.w as f32, i.h as f32)).collect();
        all.extend(s.files().into_iter().filter_map(|(name, b)| wusel_ui::files::size(&b).map(|(w, h)| (name, w as f32, h as f32))));
        all
    });
    for (name, w, h) in known {
        ui.picture(id(name), *w, *h);
    }
}

/// The skin without the work of cutting its pictures: nobody looks.
pub struct Blind(pub Stone);

/// One for all desks of a thread.
pub fn blind() -> Rc<dyn Skin> {
    thread_local! {
        static SKIN: Rc<Blind> = Rc::new(Blind(Stone::new("")));
    }
    SKIN.with(|s| s.clone())
}

impl Skin for Blind {
    fn theme(&self) -> &wusel_ui::theme::Theme {
        self.0.theme()
    }
    fn arrange(&self, page: &wusel_ui::page::Page, room: &wusel_ui::screen::Room) -> Option<wusel_ui::node::Node> {
        self.0.arrange(page, room)
    }
    fn go(&self, from: &str, to: &str) -> wusel_ui::skin::Go {
        self.0.go(from, to)
    }
    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }
    fn emblem(&self, of: Id, there: bool) -> Option<wusel_ui::draw::Pic> {
        self.0.emblem(of, there)
    }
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
        ("wqhd", Screen::new(2560.0, 1440.0).at_desk(1.0)),
        ("uhd", Screen::new(3840.0, 2160.0).at_desk(1.0)),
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
    pub fn new(skin: Rc<dyn Skin>, language: &str, screen: Screen) -> Desk {
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        // (without files nobody looks: only the sizes count)
        let blind = skin.files().is_empty();
        let mut ui = Ui::new(skin, FONTS.with(|f| f.clone()), screen);
        if blind {
            sizes(&mut ui);
        }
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

/// An invented map from above.
pub fn campaign_picture(n: u32) -> Image {
    map_picture(n, 320, 200)
}

pub fn map_picture(n: u32, w: u32, h: u32) -> Image {
    let wave = |a: f32, b: f32, c: f32| ((a * b + c + n as f32 * 1.7).sin() + (a * b * 2.3 + n as f32).cos() * 0.5) / 1.5;
    let height = |x: u32, y: u32| {
        let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
        0.3 + wave(u, 7.0, v * 5.0) * 0.32 + wave(v, 6.0, u * 4.0) * 0.32 + 0.03 * wave(u, 47.0, v * 39.0)
    };
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let z = height(x, y);
            let wood = wave(x as f32 / w as f32, 13.0, y as f32 / h as f32 * 9.0) > 0.45;
            let c: [f32; 3] = match z {
                z if z < 0.05 => [34.0, 84.0, 158.0],
                z if z < 0.12 => [52.0, 116.0, 184.0],
                z if z < 0.17 => [206.0, 184.0, 122.0],
                z if z > 0.72 => [132.0, 124.0, 114.0],
                _ if wood => [44.0, 92.0, 30.0],
                _ => [86.0, 138.0, 44.0],
            };
            let light = 1.0 + ((z - height(x + 2, y + 2)) * 9.0).clamp(-0.4, 0.4);
            rgba.extend(c.map(|c| (c * light).clamp(0.0, 255.0) as u8));
            rgba.push(255);
        }
    }
    Image { w, h, rgba }
}

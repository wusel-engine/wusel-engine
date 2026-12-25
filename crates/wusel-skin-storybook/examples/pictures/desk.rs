// SPDX-License-Identifier: GPL-3.0-or-later
//! The toolkit's example application in this skin, at a desk with simulated
//! devices: what a real program does every frame, for the pictures and tests.

use super::{app::App, words};
use std::{
    borrow::Cow,
    collections::BTreeMap,
    rc::Rc,
    sync::{Arc, Mutex},
};
use wusel_skin_storybook::{Storybook, land};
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

type Pictures = Arc<Vec<(String, Image)>>;

/// The skin with pictures that are drawn once for every size of screen.
pub struct Worn(Storybook, Pictures);

impl Worn {
    /// To be seen. Keep `pictures` (of the same unit) for the next one.
    #[allow(dead_code)]
    pub fn seen(unit: f32, pictures: &mut Option<(f32, Pictures)>) -> Rc<dyn Skin> {
        let skin = Storybook::new(unit);
        if pictures.as_ref().is_none_or(|p| p.0 != unit) {
            *pictures = Some((unit, Arc::new(skin.pictures())));
        }
        Rc::new(Worn(skin, pictures.as_ref().expect("made just now").1.clone()))
    }

    /// Nobody looks: only how large its pictures are.
    pub fn blind(unit: f32) -> Rc<dyn Skin> {
        static KEPT: Mutex<BTreeMap<u32, Pictures>> = Mutex::new(BTreeMap::new());
        let skin = Storybook::new(unit);
        let known = KEPT.lock().unwrap().get(&unit.to_bits()).cloned();
        let known = known.unwrap_or_else(|| {
            let made = skin.pictures().into_iter().map(|(name, i)| (name, Image { rgba: Vec::new(), ..i })).collect();
            KEPT.lock().unwrap().entry(unit.to_bits()).or_insert_with(|| Arc::new(made)).clone()
        });
        Rc::new(Worn(skin, known))
    }
}

impl Skin for Worn {
    fn theme(&self) -> &wusel_ui::theme::Theme {
        self.0.theme()
    }
    fn arrange(&self, page: &wusel_ui::page::Page, room: &wusel_ui::screen::Room) -> Option<wusel_ui::node::Node> {
        self.0.arrange(page, room)
    }
    fn go(&self, from: &str, to: &str) -> wusel_ui::skin::Go {
        self.0.go(from, to)
    }
    fn motion(&self, go: wusel_ui::skin::Go, t: f32, leaving: bool, back: bool, screen: wusel_ui::geom::Rect) -> wusel_ui::draw::State {
        self.0.motion(go, t, leaving, back, screen)
    }
    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }
    fn pictures(&self) -> Vec<(String, Image)> {
        self.1.to_vec()
    }
}

/// Phones on which not every page looks good yet: with the largest size of things in Android's
/// settings, and a cheap one.
pub fn small_phones() -> Vec<(&'static str, Screen)> {
    vec![("phone-large", Screen::new(2400.0, 1080.0).touched(21.3)), ("phone-low", Screen::new(1600.0, 720.0).touched(12.6))]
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
        let mut ui = Ui::new(skin, FONTS.with(|f| f.clone()), screen);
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

/// An invented map, cut from paper.
pub fn campaign_picture(n: u32) -> Image {
    map_picture(n, 320, 200)
}

pub fn map_picture(n: u32, w: u32, h: u32) -> Image {
    let (mw, mh) = (96usize, 60usize);
    let mut height = vec![0u8; mw * mh];
    let mut soil = vec![0u8; mw * mh];
    let wave = |a: f32, b: f32, c: f32| ((a * b + c + n as f32 * 1.7).sin() + (a * b * 2.3 + n as f32).cos() * 0.5) / 1.5;
    for y in 0..mh {
        for x in 0..mw {
            let (u, v) = (x as f32 / mw as f32, y as f32 / mh as f32);
            let z = 0.3 + wave(u, 7.0, v * 5.0) * 0.32 + wave(v, 6.0, u * 4.0) * 0.32;
            let i = y * mw + x;
            height[i] = (z.max(0.0) * 200.0) as u8;
            soil[i] = match z {
                z if z < 0.12 => land::Soil::Water,
                z if z < 0.18 => land::Soil::Beach,
                z if z > 0.72 => land::Soil::Rock,
                _ if wave(u, 13.0, v * 9.0) > 0.45 => land::Soil::Forest,
                _ => land::Soil::Grass,
            } as u8;
        }
    }
    match land::Ground::new(mw, mh, &height, &soil) {
        Some(g) => land::relief(&g, &land::Look::new(w as usize, h as usize)).image,
        None => Image { w: 1, h: 1, rgba: vec![128, 128, 128, 255] },
    }
}

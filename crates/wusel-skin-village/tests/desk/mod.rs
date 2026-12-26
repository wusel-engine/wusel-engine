// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the menu, with its made-up world, in this skin: at a desk with
//! simulated devices and a client that answers at once.
#![allow(dead_code)]

#[path = "../../../wusel-ui/examples/pages/pictures.rs"]
pub mod pictures;

use std::{borrow::Cow, rc::Rc, sync::LazyLock};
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
    words::{self, Say},
    world::World,
};
use wusel_ui::{
    node::{Id, Node, id},
    page::Page,
    screen::{Room, Screen},
    skin::{Backdrop, Go, Skin},
    text::Fonts,
    theme::Theme,
    ui::{Event, Ui},
};

thread_local! {
    static FONTS: Fonts = load_fonts();
    /// One for all desks of a thread.
    static BLIND: Rc<Blind> = Rc::new(Blind(Village::new()));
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

/// The look without its pixels: nobody sees them in a test, and reading them
/// takes most of the time and gigabytes of memory.
struct Blind(Village);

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

    fn backdrop(&self, page: &Page) -> Backdrop {
        self.0.backdrop(page)
    }

    fn go(&self, from: &str, to: &str) -> Go {
        self.0.go(from, to)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }
}

/// The look with its pixels. `TRY=folder`: with the `village.theme` in it, if there is one, and the
/// boards in it (`panel.webp`) in place of those of the same name, to see changes without a build.
fn tried() -> Rc<dyn Skin> {
    let Some(folder) = std::env::var_os("TRY").map(std::path::PathBuf::from) else { return Rc::new(Village::new()) };
    let village = std::fs::read_to_string(folder.join("village.theme")).map_or_else(|_| Village::new(), |t| Village::with_theme(&t));
    Rc::new(Tried(village, folder))
}

struct Tried(Village, std::path::PathBuf);

impl Skin for Tried {
    fn theme(&self) -> &Theme {
        self.0.theme()
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        self.0.arrange(page, room)
    }

    fn builds(&self, page: &Page) -> bool {
        self.0.builds(page)
    }

    fn backdrop(&self, page: &Page) -> Backdrop {
        self.0.backdrop(page)
    }

    fn go(&self, from: &str, to: &str) -> Go {
        self.0.go(from, to)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        let mut all = self.0.pictures();
        for file in std::fs::read_dir(&self.1).into_iter().flatten().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "webp")) {
            let name = format!("village.{}", file.file_stem().unwrap_or_default().to_string_lossy());
            if let Some((w, h, rgba)) = std::fs::read(&file).ok().and_then(|f| wusel_ui::files::decode(&f).ok()) {
                all.retain(|a| a.0 != name);
                all.push((name, Image { w, h, rgba }));
            }
        }
        all
    }

    fn files(&self) -> Vec<(String, wusel_ui::files::Bytes)> {
        self.0.files()
    }

    fn first(&self, page: &Page, room: &Room) -> Vec<String> {
        self.0.first(page, room)
    }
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
        ("tablet", Screen::new(2560.0, 1600.0).touched(10.4)),
        ("phone turned round", Screen { safe: wusel_ui::geom::Sides { right: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) }.touched(15.7)),
        ("upright", Screen { safe: wusel_ui::geom::Sides { top: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(1080.0, 2400.0) }.touched(15.7)),
        ("tablet upright", Screen::new(1600.0, 2560.0).touched(10.4)),
        ("wqhd", Screen::new(2560.0, 1440.0).at_desk(1.0)),
        ("uhd", Screen::new(3840.0, 2160.0).at_desk(1.0)),
        ("ultrawide", Screen::new(2560.0, 1080.0)),
        ("two screens", Screen::new(5120.0, 1440.0)),
        ("square", Screen::new(1024.0, 768.0)),
        ("large-text", Screen::new(1920.0, 1080.0).zoomed(1.5)),
        ("largest-text", Screen::new(1920.0, 1080.0).zoomed(2.0)),
    ]
}

/// The words of the menu in its six languages; what only the made-up world
/// has is English in four of them.
pub fn say(language: &str) -> Say {
    let plain = sample::say(if language == "de" { "de" } else { "en" });
    match words::OTHERS.iter().find(|o| o.0 == language) {
        Some(o) => {
            let own = words::of_file(o.1);
            Rc::new(move |key, with| own(key, with).or_else(|| plain(key, with)))
        }
        None => plain,
    }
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
    seen: bool,
}

impl Desk {
    /// `seen`: with its pictures; without them only their sizes are known.
    pub fn new(seen: bool, language: &str, screen: Screen, world: World) -> Desk {
        let skin: Rc<dyn Skin> = if seen { tried() } else { BLIND.with(|b| b.clone()) };
        Desk::with(skin, seen, language, screen, world)
    }

    pub fn with(skin: Rc<dyn Skin>, seen: bool, language: &str, screen: Screen, world: World) -> Desk {
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let pictures = if seen { wusel_ui::packed::all(&skin.pictures(), 4) } else { Vec::new() };
        let mut ui = Ui::with_pictures(Rc::new(Usual(skin.clone(), None)), pictures, FONTS.with(|f| f.clone()), screen);
        if !seen {
            for (name, w, h) in wusel_skin_village::frame_sizes() {
                ui.picture(id(&name), w as f32, h as f32);
            }
        }
        ui.language = language.into();
        ui.done_word = "OK".into();
        let menu = Menu::new(world, say(language)).seeded(7);
        let mut d = Desk { menu, client: Client::default(), ui, skin, input: Input::new(Devices::simulated(), bindings, screen.touch), now: 10.0, wanted: Vec::new(), seen };
        for (pic, i) in d.menu.take_pictures() {
            d.ui.picture(pic, i.w as f32, i.h as f32);
        }
        d.menu.open(&mut d.ui, "start");
        d
    }

    /// Straight to a page; the start page stays below it.
    pub fn show(&mut self, kind: &str) {
        if kind == "single" {
            // (what a plain start page has behind "Single player")
            self.menu.open(&mut self.ui, "start");
            self.wait(0.6);
            self.click("single");
            self.wait(0.6);
            return;
        }
        assert!(KINDS.contains(&kind), "{kind}");
        if ["campaign", "briefing"].contains(&kind) {
            let id = self.menu.world.campaigns.first().map_or(String::new(), |_| "s4:dark".into());
            self.menu.open_campaign(&mut self.ui, &id);
            if kind == "briefing" {
                self.menu.open(&mut self.ui, kind);
            }
        } else if kind != "start" {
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
        if !self.seen {
            // nobody draws them: they would wait here for ever, tens of megabytes for each page
            self.ui.take_large();
        }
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
    Some(pictures::land(480, 300, n + 2))
}

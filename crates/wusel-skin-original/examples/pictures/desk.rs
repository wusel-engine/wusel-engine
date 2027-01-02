// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the menu in the look of one original game, at a desk with simulated devices and a
//! client that answers at once: for the pictures and the tests.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex, OnceLock},
};
use wusel_input::{
    action::Actions,
    bindings::Bindings,
    defaults::{Game, Profile},
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadButton},
    devices::{Devices, Found, Handle, Raw, Source, Unit},
    draw::Image,
    input::Input,
    key::Key,
};
use wusel_match::GameId;
use wusel_menu::{
    KINDS, Menu,
    sample::{self, Client},
    usual::Usual,
    world::{Generator, Picture, World, tag},
};
use wusel_skin_original::{Original, Paintings, emblem, theme_of};
use wusel_ui::{
    draw::Pic,
    geom::Sides,
    node::{Id, id},
    packed::Picture as Packed,
    screen::Screen,
    skin::Skin,
    text::Fonts,
    ui::{Event, Ui, What},
};

thread_local! {
    pub static FONTS: Fonts = {
        let mut f = Fonts::default();
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
        for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf"), ("chinese", "NotoSansSC-Subset.otf")] {
            f.add(name, std::fs::read(dir.join(file)).unwrap_or_default());
        }
        f
    };
}

pub const LANGUAGES: [&str; 7] = ["en", "de", "fr", "es", "ru", "zh-Hans", "pl"];

/// Where the files of a game are, if they are here.
pub fn folder(game: GameId) -> Option<PathBuf> {
    let variable = match game {
        GameId::S1 => "WUSEL_DATA_S1",
        GameId::S2 => "WUSEL_DATA_S2",
        GameId::S3 => "WUSEL_DATA_S3",
        GameId::Wl => "WUSEL_DATA_WL",
        _ => "WUSEL_DATA",
    };
    let all = std::env::var_os(variable)?;
    // (the folder itself may have a colon in it on Windows)
    std::env::split_paths(&all).find(|f| if drawn() { f.is_dir() } else { Original::new(game, f, "en").is_some() })
}

/// The menu of a game that has all others as guests.
pub fn with_guests(game: GameId) -> World {
    let mut w = sample::original(game);
    w.options.iter_mut().filter(|o| o.key == "guests").for_each(|o| o.value = 1);
    w.games.iter_mut().filter(|g| g.folder.is_none()).for_each(|g| g.folder = Some("/games/settlers".into()));
    w
}

/// The pictures of the HD patch are asked for: `FINE=1`.
pub fn fine() -> bool {
    std::env::var("FINE").is_ok_and(|v| v == "1")
}

/// The look; `THEME=<file>` tries another theme.
pub fn look(game: GameId, folder: &Path, language: &str) -> Original {
    let theme = std::env::var("THEME").ok().and_then(|f| std::fs::read_to_string(f).ok());
    let look = Original::with(game, folder, language, theme.as_deref().unwrap_or(theme_of(game))).fine(fine());
    if drawn() { look.drawn() } else { look }
}

/// The boxes a look has besides the usual ones, by their names in its theme; its own pictures as such
/// are left out.
pub fn look_names(game: GameId, folder: &Path, language: &str) -> Vec<String> {
    let look = look(game, folder, language);
    let own: Vec<&str> = theme_of(game).lines().filter_map(|l| l.trim().strip_prefix("look.")?.split(['.', ' ', '=']).next()).collect();
    look.theme().named.iter().map(|l| l.0.clone()).filter(|n| own.contains(&n.as_str())).collect()
}

/// The name of the file its theme is in.
pub fn theme_file(game: GameId) -> &'static str {
    match game {
        GameId::S1 => "i",
        GameId::S2 => "ii",
        GameId::S3 => "iii",
        GameId::S4 => "iv",
        GameId::Wl => "wl",
    }
}

/// Our own menus for the games: `DRAWN=1`, and in the tests of this name.
pub fn drawn() -> bool {
    module_path!().starts_with("drawn") || std::env::var("DRAWN").is_ok_and(|v| v == "1")
}

/// The names of the pictures of a look and how large they are.
pub type Sizes = Arc<[(Pic, u32, u32)]>;

/// They are cut out of the files once for each language: that takes longer than everything else here
/// together.
pub fn sizes(game: GameId, folder: &Path, language: &str) -> Sizes {
    static KNOWN: Mutex<BTreeMap<(u8, String), Arc<OnceLock<Sizes>>>> = Mutex::new(BTreeMap::new());
    let one = KNOWN.lock().unwrap().entry((game as u8, language.into())).or_default().clone();
    // (who needs others does not wait for these)
    one.get_or_init(|| look(game, folder, language).pictures().into_iter().map(|(name, i)| (id(&name), i.w, i.h)).collect()).clone()
}

/// The look for the pages: nobody sees its pictures here, only how large they are counts. (A
/// program that shows them takes them from `look`.)
fn worn(game: GameId, folder: &Path, language: &str) -> (Rc<dyn Skin>, Rc<dyn Skin>) {
    thread_local! {
        // (reading a theme takes longer than showing a page)
        static LOOKS: RefCell<HashMap<(u8, String), Rc<dyn Skin>>> = RefCell::default();
    }
    let look = LOOKS.with_borrow_mut(|all| all.entry((game as u8, language.into())).or_insert_with(|| Rc::new(look(game, folder, language))).clone());
    let sizes = sizes(game, folder, language);
    let pictures = move || sizes.iter().map(|(pic, w, h)| (*pic, Packed::kept(*w, *h, Vec::new()).expect("a size"))).collect();
    (look.clone(), Rc::new(Usual(look, Some(Box::new(pictures)))))
}

/// Something for every size, on a few threads: each window needs memory.
pub fn every_size(check: impl Fn(&'static str, Screen) -> Vec<String> + Sync) -> Vec<String> {
    every_one(screens(), check)
}

/// The same for these sizes.
pub fn every_one(all: Vec<(&'static str, Screen)>, check: impl Fn(&'static str, Screen) -> Vec<String> + Sync) -> Vec<String> {
    let (next, out) = (std::sync::atomic::AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        let work = || {
            while let Some((name, screen)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let found = check(name, *screen);
                out.lock().unwrap().extend(found);
            }
        };
        (0..3).for_each(|_| _ = s.spawn(work));
    });
    out.into_inner().unwrap()
}

/// Name, size, and what is special about it.
pub fn screens() -> Vec<(&'static str, Screen)> {
    let phone = Screen { safe: Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) };
    vec![
        ("desktop", Screen::new(1920.0, 1080.0)),
        ("square", Screen::new(1024.0, 768.0)),
        ("ultrawide", Screen::new(3440.0, 1440.0)),
        ("phone", phone.touched(15.7)),
        ("handheld", Screen::new(1280.0, 720.0)),
        ("deck", Screen::new(1280.0, 800.0).touched(7.95)),
        ("tv", Screen::new(3840.0, 2160.0).tv()),
        ("large-text", Screen::new(1920.0, 1080.0).zoomed(1.5)),
        ("largest-text", Screen::new(1920.0, 1080.0).zoomed(2.0)),
    ]
}

pub struct Desk {
    pub menu: Menu,
    pub client: Client,
    pub ui: Ui,
    pub skin: Rc<dyn Skin>,
    pub input: Input,
    pub now: f64,
    /// Pictures the pages have asked for.
    pub wanted: Vec<Pic>,
}

impl Desk {
    pub fn new(game: GameId, folder: &Path, language: &str, screen: Screen, world: World) -> Desk {
        Desk::wearing(worn(game, folder, language), language, screen, world)
    }

    /// In another look: itself, and with every page that it leaves to the usual arrangement.
    pub fn wearing((skin, whole): (Rc<dyn Skin>, Rc<dyn Skin>), language: &str, screen: Screen, world: World) -> Desk {
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let mut ui = Ui::new(whole, FONTS.with(|f| f.clone()), screen);
        ui.language = language.into();
        ui.done_word = "OK".into();
        let menu = Menu::new(world, sample::say(language)).seeded(7);
        let mut d = Desk { menu, client: Client::default(), ui, skin, input: Input::new(Devices::simulated(), bindings, screen.touch), now: 10.0, wanted: Vec::new() };
        for (pic, i) in d.menu.take_pictures() {
            d.ui.picture(pic, i.w as f32, i.h as f32);
        }
        d.menu.open(&mut d.ui, "start");
        d
    }

    /// Straight to a page; the start page stays below it.
    pub fn show(&mut self, kind: &str) {
        if kind == "single" {
            // (what the start page has behind "Single player")
            self.menu.open(&mut self.ui, "start");
            self.wait(0.6);
            self.say("single", What::Press);
            self.wait(0.6);
            return;
        }
        if kind == "dials" {
            // (all settings of our own random maps, and as many groups as the client has)
            let more = sample::maps_world().generator;
            self.menu.world.generator = Generator { games: self.menu.world.generator.games.clone(), ..more };
            self.menu.open(&mut self.ui, "generator");
            self.wait(0.6);
            self.say("group", What::Choose(1));
            self.wait(0.6);
            return;
        }
        if kind == "random" {
            // (as a tab of the maps)
            self.menu.open(&mut self.ui, "maps");
            self.wait(0.6);
            for tab in 0..4 {
                if self.menu.page() == "maps" {
                    self.say("folders", What::Choose(tab));
                }
            }
            self.wait(0.6);
            return;
        }
        assert!(KINDS.contains(&kind), "{kind}");
        if ["campaign", "briefing"].contains(&kind) {
            // (one that has begun, if there is one)
            let all = &self.menu.world.campaigns;
            let mut of_it = all.iter().filter(|c| self.menu.world.only.is_none_or(|g| wusel_menu::world::tag(g) == c.source));
            let begun = of_it.clone().find(|c| self.menu.world.progress.campaigns.contains_key(&c.id));
            let id = begun.or(of_it.next()).map_or(String::new(), |c| c.id.clone());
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
            if let Some(p) = self.menu.picture(pic) {
                // (the names of the games have many shapes)
                let (w, h) = if let Picture::Game(_) = p { (480.0, 200.0) } else { (480.0, 300.0) };
                self.ui.picture(pic, w, h);
                self.wanted.push(pic);
            }
        }
        self.ui.paint(self.now);
        events
    }

    /// Time passes, in larger steps than on a screen: nobody watches.
    pub fn wait(&mut self, seconds: f64) -> Vec<Event> {
        let n = (seconds * 8.0).ceil().max(2.0);
        (0..n as usize).flat_map(|_| self.step(seconds / n)).collect()
    }

    /// Somebody has done that with this control.
    pub fn say(&mut self, name: &str, what: What) {
        let page = self.ui.page();
        self.menu.event(&mut self.ui, &Event { seat: 0, page, id: name.into(), index: 0, what });
        self.client.serve(&mut self.menu, &mut self.ui);
        self.wait(0.2);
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

/// What the client would draw for a picture of the menu: hills in some colour.
pub fn picture(d: &Desk, pic: Pic) -> Option<Image> {
    let p = d.menu.picture(pic)?;
    if let Picture::Game(t) = &p {
        // the real one, if this game is here
        let g = GameId::ALL.into_iter().find(|g| tag(*g) == &**t)?;
        return emblem(g, &[folder(g)?], "en", fine());
    }
    if let Picture::Painting(campaign, _) = &p
        && let Some(Ok(i)) = folder(GameId::S4).map(|f| Paintings::new(&f, fine()).get(campaign))
    {
        return Some(i);
    }
    Some(hills(480, 300, id(&format!("{p:?}")).0 as u32 % 97))
}

/// Some land; another one for each number.
pub fn hills(w: u32, h: u32, n: u32) -> Image {
    let mut rgba = Vec::new();
    for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x as f32 / 90.0, y as f32 / 90.0))) {
        let z = (x * 1.7 + n as f32).sin() + (y * 2.1 + x * 0.6 + n as f32 * 0.3).cos() + ((x - y) * 3.0).sin() * 0.3;
        let shade = 1.0 + (x * 1.7 + n as f32).cos() * 0.16;
        let c: [f32; 3] = if z < -0.7 { [38.0, 92.0, 140.0] } else if z < -0.5 { [196.0, 178.0, 120.0] } else if z > 1.2 { [126.0, 116.0, 106.0] } else { [82.0, 122.0, 52.0] };
        rgba.extend(c.map(|v| (v * shade).clamp(0.0, 255.0) as u8).into_iter().chain([255]));
    }
    Image { w, h, rgba }
}

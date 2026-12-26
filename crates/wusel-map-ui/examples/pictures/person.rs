// SPDX-License-Identifier: GPL-3.0-or-later

//! Somebody in front of the editor with simulated devices: what a real program does every frame,
//! for the pictures and the tests.

use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
use wusel_input::{
    device::{EventKind, KEYBOARD, MOUSE, MouseButton, PadAxis, PadButton, TouchPhase},
    devices::{Found, Handle, Raw, Source, Unit},
    key::Key,
};
use wusel_map::{
    doc::{Document, Game, Text, TextKind},
    edit::Editor,
    houses::Houses,
    rings::Grow,
    terrain::Table,
    tools::Tool,
};
use wusel_map_ui::{
    Desk, Out, With, Words,
    canvas::{Canvas, plain::Plain},
};
use wusel_mapgen::Recipe;
use wusel_menu::usual::Usual;
use wusel_skin_living::Living;
use wusel_skin_oak::Oak;
use wusel_skin_storybook::Storybook;
use wusel_skin_stone::Stone;
use wusel_skin_toybox::Toybox;
use wusel_skin_village::Village;
use wusel_ui::{
    geom::{Rect, Sides},
    node::{Id, id},
    screen::Screen,
    skin::Skin,
    text::Fonts,
};

pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const SKINS: [&str; 6] = ["living", "storybook", "toybox", "village", "oak", "stone"];
pub const LANGUAGES: [&str; 7] = ["en", "de", "es", "fr", "ru", "zh-Hans", "pl"];

thread_local! {
    static FONTS: Fonts = load_fonts();
}

fn load_fonts() -> Fonts {
    let mut f = Fonts::default();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for (name, file) in
        [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf"), ("chinese", "NotoSansSC-Subset.otf")]
    {
        f.add(name, std::fs::read(dir.join(file)).unwrap());
    }
    f
}

pub fn skin(name: &str, screen: Screen) -> Rc<dyn Skin> {
    let skin: Rc<dyn Skin> = match name {
        "living" => Rc::new(Living::new()),
        "storybook" => Rc::new(Storybook::new(screen.unit())),
        "village" => Rc::new(Village::new()),
        "oak" => Rc::new(Oak::new()),
        "stone" => Rc::new(Stone::new("")),
        _ => Rc::new(Toybox::new("toybox", screen.unit())),
    };
    Rc::new(Usual(skin, None))
}

/// Name and size: what people sit in front of.
pub fn screens() -> Vec<(&'static str, Screen)> {
    let phone = Screen { safe: Sides { left: 96.0, bottom: 40.0, ..Default::default() }, ..Screen::new(2400.0, 1080.0) };
    vec![("small", Screen::new(1280.0, 720.0)), ("large", Screen::new(1920.0, 1080.0)), ("phone", phone.touched(15.7))]
}

/// The number of a terrain of Settlers III and IV.
pub fn terrain(game: Game, key: &str) -> u16 {
    Table::of(game).unwrap().terrains.iter().find(|t| t.key == key).unwrap().id
}

/// An island of grass in the sea; for Settlers II only meadow.
pub fn island(game: Game, side: u16) -> Document {
    let mut e = Editor::new(Document::new(game, 0, side, side).unwrap());
    if game.has_rings() {
        let grid = *e.grid();
        let middle = grid.index(side / 2, side / 2).unwrap();
        let cells: Vec<usize> = (0..grid.len()).filter(|i| grid.distance(middle, *i) < i32::from(side) * 2 / 5).collect();
        let tool = Tool::Ground { mix: vec![(terrain(game, "grass"), 1)], grow: Grow::Auto };
        e.fill(&tool, &cells, 100, 1).unwrap();
    }
    e.edit_info("settings", |i| {
        i.title = "Island".into();
        // as long as people write them
        let text = "A quiet island with much wood and little iron. Everybody begins at the shore.\n\nWho finds the gold in the hills first?".into();
        i.texts.push(Text { kind: TextKind::Description, language: "*".into(), text });
    });
    e.doc().clone()
}

pub struct Person {
    pub words: Words,
    /// Seconds from one picture to the next.
    pub step: f64,
    /// Set where nobody looks at random maps: they are small, and what was drawn for one of them
    /// is kept here and taken again.
    pub drawn: Option<Rc<RefCell<Vec<Recipe>>>>,
    pub desk: Desk,
    pub now: f64,
    pub screen: Screen,
    pub out: Vec<Out>,
}

/// The first of a game's folders the environment names, for pictures that need its files.
pub fn data(game: Game) -> Option<PathBuf> {
    let list = std::env::var_os(match game {
        Game::S1 => "WUSEL_DATA_S1",
        Game::S2 => "WUSEL_DATA_S2",
        Game::S3 => "WUSEL_DATA_S3",
        Game::Widelands => "WUSEL_DATA_WL",
        Game::S4 => return None,
    })?;
    std::env::split_paths(&list).find(|p| p.is_dir())
}

impl Person {
    pub fn new(look: &str, language: &str, screen: Screen, doc: Document, folder: &Path) -> Person {
        Person::with(skin(look, screen), language, screen, doc, folder)
    }

    pub fn with(skin: Rc<dyn Skin>, language: &str, screen: Screen, doc: Document, folder: &Path) -> Person {
        Person::over(|_| Box::new(Plain::new(FORMAT)), skin, language, screen, doc, folder)
    }

    /// With another canvas under the interface.
    pub fn over(
        canvas: impl FnMut(&Document) -> Box<dyn Canvas> + 'static,
        skin: Rc<dyn Skin>,
        language: &str,
        screen: Screen,
        doc: Document,
        folder: &Path,
    ) -> Person {
        Person::knowing(None, canvas, skin, language, screen, doc, folder)
    }

    /// And with the rules for buildings.
    pub fn knowing(
        houses: Option<Arc<dyn Houses>>,
        canvas: impl FnMut(&Document) -> Box<dyn Canvas> + 'static,
        skin: Rc<dyn Skin>,
        language: &str,
        screen: Screen,
        doc: Document,
        folder: &Path,
    ) -> Person {
        let with = With {
            houses,
            fonts: FONTS.with(|f| f.clone()),
            screen,
            language: language.into(),
            folder: folder.into(),
            autosaves: Some(folder.join("autosave")),
            author: "Anna".into(),
            calm: true,
            ..With::new(skin, FORMAT, canvas)
        };
        let words = Words::new(language, Rc::new(|_| None));
        let mut p = Person { words, step: 1.0 / 60.0, drawn: None, desk: Desk::new(doc, None, with), now: 0.0, screen, out: Vec::new() };
        p.wait(0.5);
        p
    }

    pub fn size(&self) -> (u32, u32) {
        (self.screen.w as u32, self.screen.h as u32)
    }

    pub fn frame(&mut self) {
        let dt = self.step;
        self.now += dt;
        self.out.extend(self.desk.frame(dt as f32, self.size()));
        let now = self.now;
        self.desk.interface().paint(now);
    }

    pub fn wait(&mut self, seconds: f64) {
        (0..(seconds / self.step).ceil() as usize).for_each(|_| self.frame());
    }

    /// Until the thread behind the editor has answered.
    pub fn until(&mut self, mut what: impl FnMut(&mut Person) -> bool) {
        // long, for a computer that is busy with other things
        let begun = std::time::Instant::now();
        while begun.elapsed().as_secs() < 300 {
            if what(self) {
                return;
            }
            self.frame();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("that never happens: {:?}", self.texts());
    }

    // ---- mouse ----

    pub fn point(&mut self, x: f32, y: f32) {
        self.desk.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
        self.frame();
    }

    pub fn button(&mut self, button: MouseButton, down: bool) {
        self.desk.input.devices.window(MOUSE, EventKind::Button { button, down });
        self.frame();
    }

    pub fn press(&mut self, button: MouseButton, (x, y): (f32, f32)) {
        self.point(x, y);
        self.button(button, true);
        self.button(button, false);
        self.wait(0.1);
    }

    /// From one place to another with the button held.
    pub fn drag(&mut self, button: MouseButton, from: (f32, f32), to: (f32, f32)) {
        self.point(from.0, from.1);
        self.button(button, true);
        for n in 1..=12 {
            let part = n as f32 / 12.0;
            self.point(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
        }
        self.button(button, false);
    }

    /// A free place on the land, seen from the middle in parts of the height.
    pub fn land(&self, right: f32, down: f32) -> (f32, f32) {
        (self.screen.w / 2.0 + right * self.screen.h, self.screen.h / 2.0 + down * self.screen.h)
    }

    pub fn place_of(&mut self, what: impl Into<Id>) -> Option<Rect> {
        let what = what.into();
        let ui = self.desk.interface();
        // (the rows of a long list have their names only there)
        ui.rect(what).or_else(|| ui.places().into_iter().find(|p| p.0 == what).map(|p| p.1))
    }

    /// Moves the list something of the interface is in until it is in view.
    pub fn show(&mut self, what: impl Into<Id>) {
        let what = what.into();
        for _ in 0..30 {
            let r = self.place_of(what).unwrap_or_else(|| panic!("{what:?} is not there: {:?}", self.texts()));
            let (x, y) = r.center();
            let panels = self.desk.interface().panels();
            // what is half behind the edge of a list or under the title is not enough
            let low = self.screen.h * 0.06;
            if panels.iter().any(|p| p.contains(x, y) && (p.h < low * 4.0 || (p.y + low * 1.5..p.bottom() - low).contains(&y))) {
                break;
            }
            let Some(p) = panels.iter().find(|p| (p.x..p.right()).contains(&x)) else { break };
            self.point(x, p.center().1);
            self.wheel(if y > p.center().1 { -1.0 } else { 1.0 });
            self.wait(0.2);
        }
    }

    /// Clicks on something of the interface; first moves the list it is in, if need be.
    pub fn click(&mut self, what: impl Into<Id>) {
        let what = what.into();
        self.show(what);
        let r = self.place_of(what).unwrap();
        self.press(MouseButton::Left, r.center());
        self.wait(0.3);
    }

    /// Goes to something with the keyboard, wherever it is on a page that can be scrolled, and
    /// presses it. `index`: which one of a row.
    pub fn choose(&mut self, what: impl Into<Id>, index: usize) {
        let what = what.into();
        self.desk.interface().focus(0, what, index);
        self.wait(0.4);
        assert_eq!(self.desk.interface().focused(0).map(|s| s.id), Some(what), "{:?}", self.texts());
        self.key(Key::Enter);
        self.wait(0.4);
    }

    /// Clicks where the text with this key stands.
    pub fn click_text(&mut self, key: &str) {
        let word = self.words.say(key);
        self.click_word(&word);
    }

    /// Clicks where a word stands; looks for it further down in the list in the middle.
    pub fn click_word(&mut self, word: &str) {
        let find = |p: &mut Self| p.desk.interface().texts().iter().find(|t| &*t.text == word).map(|t| t.at);
        for _ in 0..20 {
            if find(self).is_some_and(|r| r.bottom() < self.screen.h * 0.9) {
                break;
            }
            self.point(self.screen.w / 2.0, self.screen.h / 2.0);
            self.wheel(-1.0);
            self.wait(0.2);
        }
        let at = find(self).unwrap_or_else(|| panic!("{word} is not there: {:?}", self.texts()));
        self.press(MouseButton::Left, at.center());
        self.wait(0.3);
    }

    /// Chooses what is called so from a list, however far down it is.
    pub fn pick(&mut self, list: &str, word: &str) {
        for _ in 0..30 {
            let all = self.place_of(id(list)).unwrap_or_else(|| panic!("{list} is not there: {:?}", self.texts()));
            let at = self.desk.interface().texts().iter().find(|t| &*t.text == word).map(|t| t.at.center());
            if let Some(at) = at.filter(|p| all.contains(p.0, p.1)) {
                self.press(MouseButton::Left, at);
                self.wait(0.3);
                return;
            }
            let (x, y) = all.center();
            self.point(x, y);
            self.wheel(-1.0);
            self.wait(0.2);
        }
        panic!("{word} is not in {list}: {:?}", self.texts());
    }

    pub fn wheel(&mut self, up: f32) {
        self.desk.input.devices.window(MOUSE, EventKind::Wheel { dx: 0.0, dy: up });
        self.wait(0.1);
    }

    // ---- keys ----

    pub fn hold(&mut self, key: Key, down: bool) {
        let ch = key.us_char();
        self.desk.input.devices.window(KEYBOARD, EventKind::Key { key, ch, down, repeat: false });
        self.frame();
    }

    pub fn key(&mut self, key: Key) {
        self.hold(key, true);
        self.hold(key, false);
        self.wait(0.1);
    }

    pub fn ctrl(&mut self, key: Key) {
        self.hold(Key::ControlLeft, true);
        self.key(key);
        self.hold(Key::ControlLeft, false);
    }

    pub fn write(&mut self, text: &str) {
        for c in text.chars() {
            self.desk.input.devices.window(KEYBOARD, EventKind::Text(c.to_string()));
            self.frame();
        }
    }

    // ---- fingers ----

    pub fn finger(&mut self, finger: u64, phase: TouchPhase, (x, y): (f32, f32)) {
        self.desk.input.devices.window(wusel_input::device::TOUCH, EventKind::Touch { finger, phase, x, y });
        self.frame();
    }

    pub fn tap(&mut self, at: (f32, f32)) {
        self.finger(1, TouchPhase::Down, at);
        self.finger(1, TouchPhase::Up, at);
        self.wait(0.3);
    }

    pub fn tap_on(&mut self, what: impl Into<Id>) {
        let what = what.into();
        let r = self.place_of(what).unwrap_or_else(|| panic!("{what:?} is not there: {:?}", self.texts()));
        self.tap(r.center());
    }

    // ---- controller ----

    pub fn plug_pad(&mut self) {
        let unit = Unit::Port("port 1".into());
        let guid = "030000005e040000130b000000000000".into();
        let found = Found { name: "pad 1".into(), vendor: 0x045e, product: 0x0b13, unit, guid, order: 1, ..Found::default() };
        self.desk.input.devices.feed(Handle(Source::Fed, 1), Raw::Plugged(found));
        self.frame();
    }

    pub fn pad(&mut self, button: PadButton, down: bool) {
        self.desk.input.devices.feed(Handle(Source::Fed, 1), Raw::Event(EventKind::Pad { button, down }));
        self.frame();
    }

    pub fn push(&mut self, button: PadButton) {
        self.pad(button, true);
        self.pad(button, false);
        self.wait(0.1);
    }

    pub fn stick(&mut self, axis: PadAxis, value: f32) {
        self.desk.input.devices.feed(Handle(Source::Fed, 1), Raw::Event(EventKind::Axis { axis, value }));
        self.frame();
    }

    /// Lets go of the sticks and triggers. What is held goes on counting on the next page.
    pub fn rest_pad(&mut self) {
        for axis in [PadAxis::LeftX, PadAxis::LeftY, PadAxis::RightX, PadAxis::RightY, PadAxis::LeftTrigger, PadAxis::RightTrigger] {
            self.stick(axis, 0.0);
        }
        self.wait(0.2);
    }

    // ---- looking ----

    pub fn texts(&mut self) -> Vec<String> {
        self.desk.interface().texts().iter().map(|t| t.text.to_string()).collect()
    }

    /// On the page or in a message above it.
    pub fn reads(&mut self, part: &str) -> bool {
        let ui = self.desk.interface();
        ui.texts().iter().chain(ui.floating()).any(|t| t.text.contains(part))
    }

    pub fn has(&mut self, what: &str) -> bool {
        self.place_of(id(what)).is_some()
    }
}

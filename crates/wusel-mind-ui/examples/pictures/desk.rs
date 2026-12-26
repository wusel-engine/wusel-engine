// SPDX-License-Identifier: GPL-3.0-or-later

//! The editor at a desk with simulated devices: what a real program does every frame, for the
//! pictures and the tests.

use std::path::Path;
use std::rc::Rc;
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
use wusel_mind::recipe::Recipe;
use wusel_mind::styles;
use wusel_mind_ui::{Editor, Out, With};
use wusel_ui::{
    draw::Pic,
    node::Id,
    geom::Rect,
    page::{Body, Page},
    screen::Screen,
    skin::{Plain, Skin},
    text::Fonts,
    ui::{Event, Ui},
};

pub const SKINS: [&str; 2] = ["paper", "night"];

thread_local! {
    static KEPT: (Fonts, [Rc<dyn Skin>; 2]) = (load_fonts(), [
        load_skin(include_str!("../../../wusel-ui/examples/pages/paper.theme")),
        load_skin(include_str!("../../../wusel-ui/examples/pages/night.theme")),
    ]);
}

fn load_skin(theme: &str) -> Rc<dyn Skin> {
    Rc::new(Plain::read(theme, Vec::new()).unwrap())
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

/// Name and size: what people sit in front of.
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

/// With a mistake in the last line.
const SCRIPT: &str = "-- strikes back, but only at whoever was seen
on(\"tower_lost\", function()
  memory.lost = (memory.lost or 0) + 1
  for _, e in ipairs(enemies) do
    if e.soldiers and e.soldiers < me.soldiers then
      me:attack(e, 60)
      return
    end
  end
end)

rule{ when = { { \"time\", \">\", 20 } }, does = { { \"expand\", me, 2 } }, pause = 10 }
me:want(\"sawmil\", 3)
";

/// A mind with a bit of everything.
pub fn sample() -> Recipe {
    let style = styles::all().into_iter().max_by_key(|s| s.rules.len()).unwrap();
    let mut r = style.copy("Otter", "Anna");
    r.set_cheat(wusel_match::ai::Cheat::Goods, true, None);
    r.set_cheat(wusel_match::ai::Cheat::Sight, true, None);
    r.character.insert("humour".into(), 90);
    r.plan[0].character.insert("attack".into(), 10);
    r.script = SCRIPT.into();
    r
}

pub struct Desk {
    pub editor: Editor,
    pub ui: Ui,
    pub input: Input,
    pub now: f64,
    pub done: bool,
    pub out: Vec<Out>,
    pub pictures: Vec<(Pic, Image)>,
}

impl Desk {
    pub fn new(skin: &str, language: &str, screen: Screen, recipe: Recipe) -> Desk {
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let (fonts, skin) = KEPT.with(|k| (k.0.clone(), k.1[usize::from(skin != "paper")].clone()));
        let mut ui = Ui::new(skin, fonts, screen);
        ui.language = language.into();
        ui.done_word = "OK".into();
        ui.open(Page::new("list", "minds", "Minds"));
        let with = With { language: language.into(), author: "Anna".into(), engine: "1.0".into(), book: None };
        let editor = Editor::new(recipe, with);
        let input = Input::new(Devices::simulated(), bindings, screen.touch);
        let mut d = Desk { editor, ui, input, now: 10.0, done: false, out: Vec::new(), pictures: Vec::new() };
        d.ui.open(d.editor.page());
        d.wait(1.0);
        d
    }

    /// Straight to a part of the editor.
    pub fn show(&mut self, tab: usize, path: &[(&str, usize)]) {
        self.editor.walk(tab, path);
        self.ui.set("mind", self.editor.page());
        self.wait(0.6);
    }

    pub fn frame(&mut self) -> Vec<Event> {
        self.step(1.0 / 60.0)
    }

    fn step(&mut self, seconds: f64) -> Vec<Event> {
        self.now += seconds;
        let events = self.ui.run(&mut self.input, self.now);
        for e in &events {
            if self.editor.event(&mut self.ui, e) {
                self.done = true;
                self.ui.back();
            }
        }
        self.editor.tick();
        for (pic, image) in self.editor.take_pictures() {
            self.ui.picture(pic, image.w as f32, image.h as f32);
            self.pictures.push((pic, image));
        }
        self.out.extend(self.editor.take());
        if self.editor.take_changed() {
            self.ui.set("mind", self.editor.page());
        }
        self.ui.paint(self.now);
        events
    }

    /// In the largest steps the toolkit takes (a tenth of a second), to get on with it.
    pub fn wait(&mut self, seconds: f64) -> Vec<Event> {
        let n = (seconds * 10.0).ceil().max(2.0);
        (0..n as usize).flat_map(|_| self.step(seconds / n)).collect()
    }

    pub fn plug_pad(&mut self) {
        let unit = Unit::Port("port 1".into());
        let guid = "030000005e040000130b000000000000".into();
        let found = Found { name: "pad 1".into(), vendor: 0x045e, product: 0x0b13, unit, guid, order: 1, ..Found::default() };
        self.input.devices.feed(Handle(Source::Fed, 1), Raw::Plugged(found));
    }

    /// Press and release a button of the controller.
    pub fn push(&mut self, button: PadButton) -> Vec<Event> {
        let mut out = Vec::new();
        for down in [true, false] {
            self.input.devices.feed(Handle(Source::Fed, 1), Raw::Event(EventKind::Pad { button, down }));
            out.extend(self.frame());
        }
        out
    }

    pub fn key(&mut self, key: Key) {
        for down in [true, false] {
            let ch = key.us_char();
            self.input.devices.window(KEYBOARD, EventKind::Key { key, ch, down, repeat: false });
            if let Some(c) = ch.filter(|c| down && !c.is_control()) {
                self.input.devices.window(KEYBOARD, EventKind::Text(c.to_string()));
            }
            self.frame();
        }
    }

    /// The focus to something; a card or row of a list has no place of its own.
    pub fn go(&mut self, what: Id) -> Option<Rect> {
        self.ui.focus(0, what, 0);
        self.wait(0.4);
        if let Some(r) = self.ui.rect(what) {
            return Some(r);
        }
        let page = self.editor.page();
        let (list, n, name) = page.parts.iter().find_map(|p| match &p.body {
            Body::Items(l) => l.items.iter().position(|i| i.id == what).map(|n| (l.id, n, l.items[n].name.clone())),
            _ => None,
        })?;
        self.ui.focus(0, list, n);
        self.wait(0.6);
        let r = self.ui.rect(list)?;
        // where its name is
        self.ui.texts().iter().find(|t| t.text == name && r.contains(t.at.center().0, t.at.center().1)).map(|t| t.at)
    }

    /// Put the mouse there, `part` of the way across, and click.
    pub fn click_at(&mut self, what: impl Into<Id>, part: f32) {
        let what = what.into();
        let r = self.go(what).unwrap_or_else(|| panic!("{what:?} is not there: {:?}", self.texts()));
        self.press_at(r, part);
    }

    /// Click where a word stands.
    pub fn click_word(&mut self, word: &str) {
        let at = self.ui.texts().iter().find(|t| &*t.text == word).map(|t| t.at);
        self.press_at(at.unwrap_or_else(|| panic!("{word} is not there: {:?}", self.texts())), 0.5);
    }

    fn press_at(&mut self, r: Rect, part: f32) {
        self.input.devices.window(MOUSE, EventKind::Cursor { x: r.x + r.w * part, y: r.y + r.h / 2.0, dx: 0.0, dy: 0.0 });
        self.frame();
        for down in [true, false] {
            self.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down });
            self.frame();
        }
        self.wait(0.3);
    }

    pub fn click(&mut self, what: impl Into<Id>) {
        self.click_at(what, 0.5);
    }

    pub fn texts(&self) -> Vec<String> {
        self.ui.texts().iter().map(|t| t.text.to_string()).collect()
    }

    pub fn reads(&self, part: &str) -> bool {
        self.texts().iter().any(|t| t.contains(part))
    }
}

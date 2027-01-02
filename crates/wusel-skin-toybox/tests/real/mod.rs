//! The real pages with their made-up world on a screen that does not exist:
//! for the tests and for the program that makes pictures.
#![allow(dead_code)]

use std::{borrow::Cow, cell::RefCell, path::Path, rc::Rc, sync::OnceLock};
use wusel_input::{
    action::Actions,
    bindings::Bindings,
    defaults::{Game, Profile},
    device::{EventKind, MOUSE, MouseButton, PadButton as B},
    devices::{Devices, Found, Handle, Raw, Source, Unit},
    draw::Image,
    input::Input,
};
use wusel_menu::{KINDS, Menu, sample, usual, words::Say, world::World};
use wusel_skin_toybox::Toybox;
use wusel_ui::{
    draw::{Pic, State},
    geom::{Rect, Sides},
    node::{Node, id, space},
    packed::{self, Picture},
    page::Page,
    screen::{Room, Screen},
    skin::{Go, Skin},
    text::Fonts,
    theme::Theme,
    tree::{Lay, Tree},
    ui::Ui,
};

pub const LANGUAGES: [&str; 4] = ["en", "de", "ru", "zh-Hans"];

/// The skin, and what its arrangements have left out; at last the sizes of its pictures, where
/// nobody looks at them.
pub struct Watched(pub Toybox, RefCell<Vec<String>>, RefCell<Node>, Option<Vec<(Pic, u32, u32)>>);

impl Watched {
    pub fn new(detail: f32) -> Watched {
        Watched(Toybox::new("Wusel Engine", detail), Default::default(), RefCell::new(space()), None)
    }

    /// Its pictures are drawn once, and only their sizes are known then.
    pub fn blind(detail: f32) -> Watched {
        static SIZES: OnceLock<Vec<(Pic, u32, u32)>> = OnceLock::new();
        let new = Watched::new(detail);
        let sizes = SIZES.get_or_init(|| new.0.pictures().into_iter().map(|(name, i)| (id(&name), i.w, i.h)).collect());
        Watched(new.0, new.1, new.2, Some(sizes.clone()))
    }
}

impl Skin for Watched {
    fn theme(&self) -> &Theme {
        self.0.theme()
    }

    fn arrange(&self, page: &Page, room: &Room) -> Option<Node> {
        let n = self.0.arrange(page, room)?;
        let lost = usual::forgotten(page, &n);
        if !lost.is_empty() {
            self.1.borrow_mut().push(format!("left out on {}: {}", page.kind, lost.join(", ")));
        }
        *self.2.borrow_mut() = n.clone();
        Some(n)
    }

    fn go(&self, from: &str, to: &str) -> Go {
        self.0.go(from, to)
    }

    fn motion(&self, go: Go, t: f32, leaving: bool, back: bool, screen: Rect) -> State {
        self.0.motion(go, t, leaving, back, screen)
    }

    fn fonts(&self) -> Vec<(String, Cow<'static, [u8]>)> {
        self.0.fonts()
    }

    fn pictures(&self) -> Vec<(String, Image)> {
        self.0.pictures()
    }

    fn packed(&self) -> Vec<(Pic, Picture)> {
        let Some(sizes) = &self.3 else { return packed::all(&self.pictures(), 4) };
        sizes.iter().map(|(pic, w, h)| (*pic, Picture::kept(*w, *h, Vec::new()).expect("a size"))).collect()
    }
}

pub fn sizes() -> Vec<(&'static str, Screen)> {
    let phone = Screen { safe: Sides { left: 96.0, bottom: 40.0, ..Sides::default() }, ..Screen::new(2400.0, 1080.0) };
    vec![
        ("desktop", Screen::new(1920.0, 1080.0)),
        ("phone", phone.touched(15.7)),
        ("handheld", Screen::new(1280.0, 720.0)),
        ("deck", Screen::new(1280.0, 800.0).touched(7.95)),
        ("wqhd", Screen::new(2560.0, 1440.0).at_desk(1.0)),
        ("uhd", Screen::new(3840.0, 2160.0).at_desk(1.0)),
        ("tv", Screen::new(3840.0, 2160.0).tv()),
        ("square", Screen::new(1024.0, 768.0)),
        ("large-text", Screen::new(1920.0, 1080.0).zoomed(1.5)),
        ("largest-text", Screen::new(1920.0, 1080.0).zoomed(2.0)),
    ]
}

/// What there is to see: its name, the page, and what is pressed there first;
/// `list:3` is a line of a list.
pub fn scenes() -> Vec<(String, &'static str, &'static [&'static str])> {
    // (these are the same in all looks, see `wusel_menu::first`, `before` and `usual`: the menu's own tests try them)
    let shared = ["mind", "files", "games", "setup", "bought", "anew", "missing", "landscape", "commands", "vote", "saving"];
    let mut all: Vec<(String, &str, &[&str])> = KINDS.iter().filter(|k| !shared.contains(k)).map(|k| (k.to_string(), *k, &[][..])).collect();
    let more: [(&str, &str, &[&str]); 21] = [
        ("empty-start", "start", &[]),
        ("empty-campaigns", "campaigns", &[]),
        ("empty-maps", "maps", &[]),
        ("lobby", "free", &[]),
        ("path", "campaigns", &["campaign-list:2"]),
        ("world", "campaigns", &["campaign-list:5"]),
        ("seat", "free", &["who:2"]),
        ("tribe", "free", &["tribe:1"]),
        ("delete", "saves", &["delete"]),
        ("rename", "saves", &["rename"]),
        ("rest-maps", "maps", &["behind:*"]),
        ("rest-free", "free", &["behind:*"]),
        ("rest-rules", "free", &["behind:rules"]),
        ("rest-lobby", "free", &["behind:*"]),
        ("twelve-start", "start", &[]),
        ("twelve-people", "people", &[]),
        ("twelve-options", "options", &[]),
        ("crowd-free", "free", &[]),
        ("crowd-all", "free", &["behind:*", "everybody"]),
        ("crowd-repeat", "repeat", &[]),
        ("crowd-end", "result", &[]),
    ];
    all.extend(more.into_iter().map(|m| (m.0.to_string(), m.1, m.2)));
    all
}

/// Without texts in a language: Russian letters as long as German ones, and
/// Chinese signs, about as many as a translation has.
pub fn say(language: &str) -> Say {
    let zh = language == "zh-Hans";
    if !zh && language != "ru" {
        return sample::say(language);
    }
    let of = sample::say(if zh { "en" } else { "de" });
    let han: Vec<char> = "的一是在有人这中大来上国个到说们为子和你地出道也时年得就那要下以生会自着去之过家学对可里后小心多天而能好都然没日于起还发成事只作当想看文无开手十用主行方又如前所本见经头面公同三已老从动两长知民样现分将外".chars().collect();
    let russian: Vec<char> = "абцдефгхийклмнопярстувшжыз".chars().collect();
    Rc::new(move |key, with| {
        let text = of(key, with)?;
        let mut out = String::new();
        if !zh {
            for c in text.chars() {
                let new = match c.to_lowercase().next().unwrap_or(c) {
                    'ä' => 'э',
                    'ö' => 'ё',
                    'ü' => 'ю',
                    'ß' => 'щ',
                    l @ 'a'..='z' => russian[l as usize - 'a' as usize],
                    _ => c,
                };
                if c.is_uppercase() { out.extend(new.to_uppercase()) } else { out.push(new) }
            }
            return Some(out);
        }
        let mut n = text.len();
        for word in text.split_inclusive(' ') {
            let letters = word.chars().filter(|c| c.is_alphabetic()).count();
            if letters < 2 || word.contains("II") || word.contains("IV") {
                out.push_str(word);
                continue;
            }
            for _ in 0..letters.div_ceil(4) {
                n = n * 31 % 9973 + 7;
                out.push(han[n % han.len()]);
            }
            let end = word.trim_end().chars().last();
            out.extend(end.and_then(|c| [('.', '。'), (',', '，'), (':', '：'), ('?', '？')].iter().find(|p| p.0 == c)).map(|p| p.1));
        }
        Some(out)
    })
}

pub fn fonts() -> Fonts {
    let mut f = Fonts::default();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");
    for (name, file) in [("regular", "LiberationSans-Regular.ttf"), ("bold", "LiberationSans-Bold.ttf"), ("chinese", "NotoSansSC-Subset.otf")] {
        f.add(name, std::fs::read(dir.join(file)).unwrap());
    }
    f
}

pub struct Desk {
    pub ui: Ui,
    pub input: Input,
    pub now: f64,
    pub menu: Menu,
    skin: Rc<Watched>,
    client: sample::Client,
}

impl Desk {
    pub fn new(skin: Rc<Watched>, fonts: Fonts, language: &str, screen: Screen, world: World) -> Desk {
        skin.1.borrow_mut().clear();
        let mut ui = Ui::new(skin.clone(), fonts, screen);
        ui.language = language.into();
        let bindings = Bindings::new(Profile::new(Game::S4), &Actions::new());
        let mut menu = Menu::new(world, say(language)).seeded(7);
        menu.open(&mut ui, "start");
        Desk { ui, input: Input::new(Devices::simulated(), bindings, screen.touch), now: 10.0, menu, skin, client: Default::default() }
    }

    /// One of the scenes, as a person with a controller or a mouse sees it.
    pub fn scene(skin: Rc<Watched>, fonts: Fonts, language: &str, screen: Screen, scene: &str, pad: bool) -> Desk {
        let all = scenes();
        let (_, page, presses) = all.iter().find(|s| s.0 == scene).unwrap_or_else(|| panic!("no scene {scene}"));
        let world = match scene {
            "lobby" | "rest-lobby" => sample::room_world(),
            s if s.starts_with("empty") => sample::empty(),
            s if s.starts_with("crowd") => sample::crowd_world(),
            _ => sample::full(),
        };
        let mut d = Desk::new(skin, fonts, language, screen, world);
        let twelve = scene.starts_with("twelve");
        if pad {
            d.plug(1);
        }
        d.wait(0.05);
        if twelve {
            (d.input.seats.single, d.input.seats.open) = (false, true);
            (1..=12).for_each(|n| d.plug(n));
            d.wait(0.02);
            (1..=12).for_each(|n| d.push(n, B::South));
        }
        if *page != "start" {
            d.menu.open(&mut d.ui, page);
        }
        d.wait(0.8);
        for p in *presses {
            match p.split_once(':') {
                Some((list, n)) if list == "campaign-list" => {
                    d.plug(1);
                    d.wait(0.02);
                    // the first push only shows where somebody is
                    d.push(1, B::Up);
                    d.ui.focus(0, id(list), n.parse().unwrap());
                    d.wait(0.02);
                    d.push(1, B::South);
                }
                // (one may have to scroll there)
                _ if *p == "everybody" => {
                    d.plug(1);
                    d.wait(0.02);
                    d.push(1, B::Up);
                    d.ui.focus(0, id(p), 0);
                    d.wait(0.3);
                    d.push(1, B::South);
                }
                _ => d.click(p),
            }
            d.wait(0.8);
        }
        if pad {
            d.push(1, B::Down);
            d.push(1, B::Down);
        }
        if twelve {
            for n in 2..=12u64 {
                (0..n).for_each(|k| d.push(n, if k % 3 == 1 { B::Right } else { B::Down }));
            }
        }
        d.wait(0.6);
        d
    }

    /// In the largest steps the toolkit takes (a tenth of a second), to get on with it.
    pub fn wait(&mut self, s: f64) {
        let n = (s * 10.0).ceil().max(if s < 0.05 { 1.0 } else { 2.0 });
        for _ in 0..n as usize {
            self.now += s / n;
            for e in self.ui.run(&mut self.input, self.now) {
                self.menu.event(&mut self.ui, &e);
            }
            self.client.serve(&mut self.menu, &mut self.ui);
            self.ui.paint(self.now);
        }
    }

    pub fn plug(&mut self, n: u64) {
        let guid = format!("03000000{:04x}0000{:04x}000000000000", 0x045eu16.swap_bytes(), 0x0b13u16.swap_bytes());
        let found = Found { name: format!("pad {n}"), vendor: 0x045e, product: 0x0b13, unit: Unit::Port(format!("port {n}")), guid, order: n as u32, ..Found::default() };
        self.input.devices.feed(Handle(Source::Fed, n), Raw::Plugged(found));
    }

    pub fn push(&mut self, pad: u64, button: B) {
        for down in [true, false] {
            self.input.devices.feed(Handle(Source::Fed, pad), Raw::Event(EventKind::Pad { button, down }));
            self.wait(0.01);
        }
    }

    pub fn click(&mut self, name: &str) {
        let Some(r) = self.ui.rect(id(name)) else { return };
        let (x, y) = r.center();
        self.input.devices.window(MOUSE, EventKind::Cursor { x, y, dx: 0.0, dy: 0.0 });
        self.wait(0.01);
        for down in [true, false] {
            self.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down });
            self.wait(0.01);
        }
    }

    /// Everything the toolkit and the menu find wrong now.
    pub fn wrong(&mut self) -> Vec<String> {
        let mut out = self.ui.problems();
        out.append(&mut self.skin.1.borrow_mut());
        out.extend(self.ui.unreachable(0).into_iter().map(|(a, b)| format!("no way from {a:?} to {b:?}")));
        // too high: the toolkit makes a window of the whole page, and its
        // name slides away
        if self.ui.rect(id("all of it")).is_some() {
            out.push(format!("all of it scrolls: {}", self.needs()));
        }
        out.sort();
        out.dedup();
        out
    }

    /// The least heights of what the last page is made of, in units.
    fn needs(&self) -> String {
        let m = self.ui.measures();
        let mut t = Tree::new(self.skin.2.borrow().clone());
        let mut fonts = self.ui.fonts().clone();
        let mut lay = Lay { t: &mut t, fonts: &mut fonts, th: self.ui.theme(), m };
        lay.wanted((m.area.w, m.area.h));
        let all = lay.height(0, m.area.w) / m.k;
        let mut out = format!("{all:.0} of {:.0}", m.area.h / m.k);
        // and into the highest, down to where it comes from
        lay.run(m.area);
        let mut i = 0;
        for _ in 0..7 {
            let kids = lay.t.items[i].kids.clone();
            let mut high = Vec::new();
            for k in kids.iter() {
                let w = lay.t.items[*k].rect.w;
                high.push(lay.height(*k, w) / m.k);
            }
            let Some(most) = (0..kids.len()).max_by(|a, b| high[*a].total_cmp(&high[*b])) else { break };
            if kids.len() > 1 {
                out += &format!(", {:?}: {}", lay.t.items[i].node.kind, high.iter().map(|h| format!("{h:.0}")).collect::<Vec<_>>().join(" "));
            }
            i = kids[most];
        }
        out
    }
}

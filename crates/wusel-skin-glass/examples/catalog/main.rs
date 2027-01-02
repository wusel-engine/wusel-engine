// SPDX-License-Identifier: GPL-3.0-or-later
//! The catalogue of the interface: one page with every building block of the menus and every page, in
//! the look of our menu for each game that is here (`WUSEL_DATA`, `WUSEL_DATA_S1` …), and how to add one:
//! `cargo run --release -p wusel-skin-glass --example catalog -- <folder> [s4 s3 …] [de]`, then open
//! `<folder>/index.html`.
//!
//! Nothing in it is kept by hand: blocks come from `wusel_ui::examples`, plates, letters and signs from the
//! theme, pages from `wusel_menu::KINDS`, and which page uses what is counted while they are drawn.
//!
//! **The folder has graphics of the games in it. It stays on your computer**: never into a repository, a
//! release or the net.

#[allow(dead_code)]
#[path = "../pictures/desk.rs"]
mod desk;
#[path = "../pictures/studio.rs"]
mod studio;
mod walk;

use desk::{Desk, LANGUAGES};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
};
use studio::Studio;
use wusel_gpu::shot::save;
use wusel_input::{
    device::{EventKind, MOUSE, MouseButton, PadButton},
    draw::Image,
};
use wusel_match::GameId;
use wusel_menu::{KINDS, sample, world::tag};
use wusel_skin_glass::GAMES;
use wusel_ui::{
    examples::{BLOCKS, Example, PARTS, PICTURE, USED, VALUES},
    geom::Rect,
    node::{Align, Id, Kind, Len, Node, SIGNS, column, id, label, note, press, row, sign, space, text},
    page::{Body, Page, Told},
    screen::Screen,
    theme::{PLATES, Plate, ROLES},
    ui::Ui,
};

/// Around the example whose place is asked for.
const FRAME: Id = id("the example");
/// What can be seen around an example.
const AROUND: f32 = 14.0;
/// Pages stand on a screen of this size: large enough for all of them, and quick to draw.
const SIZE: (f32, f32) = (1280.0, 720.0);
const STATES: [&str; 5] = ["usual", "focus", "pressed", "chosen", "off"];

/// A picture that is to be written, and one of the page.
type File = (PathBuf, Image);
/// What it shows, where it lies, how large it is.
type Shot = (String, String, u32, u32);

/// One thing of the catalogue.
#[derive(Default)]
struct Entry {
    group: &'static str,
    name: String,
    says: String,
    place: String,
    pages: BTreeSet<&'static str>,
    /// By the look.
    shots: BTreeMap<&'static str, Vec<Shot>>,
}

struct Catalog {
    s: Studio,
    all: Vec<Entry>,
    files: mpsc::Sender<File>,
    language: String,
    /// The way through the menu, as the page takes it.
    walk: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(args.next().ok_or("where to?")?);
    let wanted: Vec<String> = args.collect();
    let language = wanted.iter().find(|w| LANGUAGES.contains(&w.as_str())).map_or("en", String::as_str).to_string();
    let games: Vec<&str> = wanted.iter().map(String::as_str).filter(|w| !LANGUAGES.contains(w)).collect();
    fs::create_dir_all(&out)?;
    let (files, came) = mpsc::channel::<File>();
    let to = out.clone();
    // (packing a picture takes as long as drawing it)
    let writer = std::thread::spawn(move || came.into_iter().try_for_each(|(name, i)| save(&to.join(name), (i.w, i.h), &i.rgba)));
    let here: Vec<(GameId, PathBuf)> = GAMES.into_iter().filter(|g| games.is_empty() || games.contains(&tag(*g))).filter_map(|g| Some((g, desk::folder(g)?))).collect();
    // (each look on a thread of its own)
    let done: Vec<Result<(Vec<Entry>, String), String>> = std::thread::scope(|s| {
        let one = |(game, folder): &(GameId, PathBuf)| {
            let (files, language, game, folder) = (files.clone(), language.clone(), *game, folder.clone());
            s.spawn(move || {
                let start = std::time::Instant::now();
                let made = Studio::new().map(|s| Catalog { s, all: listed(), files, language, walk: String::new() }).and_then(|mut c| c.look(game, &folder).map(|_| (c.all, c.walk)));
                println!("{game:?} in {:.0?}", start.elapsed());
                made.map_err(|e| format!("{game:?}: {e}"))
            })
        };
        let all: Vec<_> = here.iter().map(one).collect();
        all.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("a look gave up".into()))).collect()
    });
    drop(files);
    let looks: Vec<&str> = here.iter().map(|h| tag(h.0)).collect();
    let (mut all, mut walks) = (listed(), Vec::new());
    for (made, look) in done.into_iter().zip(&looks) {
        let (made, walk) = made?;
        walks.push(format!("{}:{walk}", quoted(look)));
        for e in made {
            match all.iter_mut().find(|a| a.group == e.group && a.name == e.name) {
                Some(a) => {
                    a.pages.extend(e.pages);
                    a.shots.extend(e.shots);
                }
                None => all.push(e),
            }
        }
    }
    writer.join().map_err(|_| "nobody writes the pictures")??;
    fs::write(out.join("index.html"), include_str!("page.html").replace("/*DATA*/", &data(&looks, &all, &walks)))?;
    println!("{}", out.join("index.html").display());
    Ok(())
}

// ---- what there is ----

/// The line of a file that begins with one of these words, after the line that has `after` in it.
fn line_of(file: &str, after: &str, words: &[String]) -> String {
    let text = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file)).unwrap_or_default();
    let from = text.lines().position(|l| l.contains(after)).unwrap_or(0);
    let is = |l: &str| words.iter().any(|w| l.trim_start().strip_prefix(w.as_str()).is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric())));
    let at = text.lines().enumerate().skip(from).find(|(_, l)| is(l)).map_or(from, |l| l.0);
    format!("{file}:{}", at + 1)
}

fn capital(s: &str) -> String {
    s[..1].to_uppercase() + &s[1..]
}

/// Where a page is made: the first `Page::new` with its kind.
fn page_place(kind: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../wusel-menu/src/pages");
    let mut files: Vec<PathBuf> = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path()).collect();
    files.sort();
    let quoted = format!("\"{kind}\"");
    for with in ["Page::new(", ""] {
        for f in &files {
            let text = fs::read_to_string(f).unwrap_or_default();
            if let Some(n) = text.lines().position(|l| l.contains(&quoted) && l.contains(with)) {
                return format!("crates/wusel-menu/src/pages/{}:{}", f.file_name().unwrap_or_default().display(), n + 1);
            }
        }
    }
    "crates/wusel-menu/src/menu.rs".into()
}

/// Everything, still without pictures.
fn listed() -> Vec<Entry> {
    fn of<T>(group: &'static str, all: &[Example<T>], file: &str, list: &str) -> Vec<Entry> {
        let one = |e: &Example<T>| Entry { group, name: e.name().into(), says: e.says.into(), place: line_of(file, list, &[e.name().into()]), ..Entry::default() };
        all.iter().map(one).collect()
    }
    let theme = "crates/wusel-ui/src/theme.rs";
    let mut all = of("parts", PARTS, "crates/wusel-ui/src/page.rs", "pub enum Body");
    all.extend(of("values", VALUES, "crates/wusel-ui/src/page.rs", "pub enum Value"));
    all.extend(of("blocks", BLOCKS, "crates/wusel-ui/src/node.rs", "pub enum Kind"));
    all.extend(PLATES.map(|(_, name)| Entry { group: "plates", name: name.into(), place: line_of(theme, "pub enum Plate", &[capital(name)]), ..Entry::default() }));
    all.extend(ROLES.map(|(_, name)| Entry { group: "roles", name: name.into(), place: line_of(theme, "pub enum Role", &[capital(name)]), ..Entry::default() }));
    all.push(Entry { group: "signs", name: "signs".into(), says: "All small signs. They have the colour of the text beside them; a look may bring its own (`sign.<name>`).".into(), place: line_of("crates/wusel-ui/src/node.rs", "pub enum Sign", &[]), ..Entry::default() });
    all.extend(KINDS.iter().filter(|k| **k != "mind").map(|k| Entry { group: "pages", name: (*k).into(), place: page_place(k), ..Entry::default() }));
    all
}

/// Without anything behind its name: `Slider`.
fn plain(k: &Kind) -> String {
    let name = format!("{k:?}");
    name[..name.find(|c: char| !c.is_alphanumeric()).unwrap_or(name.len())].into()
}

fn body_name(b: &Body) -> &'static str {
    PARTS.iter().find(|e| (e.fits)(b)).map_or("", |e| e.name())
}

// ---- pictures ----

/// Whatever is to be used in it has the name that is asked for.
fn used(n: &mut Node) -> Option<&mut Node> {
    if n.id == USED {
        return Some(n);
    }
    n.kids.iter_mut().find_map(used)
}

fn in_state(mut n: Node, state: &str) -> Node {
    if used(&mut n).is_none() {
        n.id = USED;
    }
    if let Some(u) = used(&mut n) {
        (u.chosen, u.off) = (u.chosen || state == "chosen", state == "off");
    }
    column(vec![column(vec![n]).id(FRAME)]).align(Align::Start, Align::Start)
}

/// Somebody can be at it.
fn takes_focus(ui: &mut Ui) -> bool {
    ui.focus(0, USED, 0);
    ui.focused(0).is_some_and(|s| s.id == USED)
}

/// The part of a picture inside of this.
fn cut(i: &Image, r: Rect) -> Image {
    let (x, y) = ((r.x - AROUND).max(0.0) as u32, (r.y - AROUND).max(0.0) as u32);
    let (right, low) = (((r.x + r.w + AROUND) as u32).min(i.w), ((r.y + r.h + AROUND) as u32).min(i.h));
    let (w, h) = (right.saturating_sub(x).max(1), low.saturating_sub(y).max(1));
    let line = |y: u32| &i.rgba[((y * i.w + x) * 4) as usize..((y * i.w + x + w) * 4) as usize];
    Image { w, h, rgba: (y..y + h).flat_map(line).copied().collect() }
}

impl Catalog {
    fn entry(&mut self, group: &str, name: &str) -> Option<&mut Entry> {
        self.all.iter_mut().find(|e| e.group == group && e.name == name)
    }

    fn keep(&mut self, game: GameId, group: &'static str, name: &str, what: &str, i: Image) -> Result<(), Box<dyn Error>> {
        let file = format!("{}/{group}-{name}-{what}.png", tag(game));
        let shot = (what.to_string(), file.clone(), i.w, i.h);
        if self.entry(group, name).is_none() {
            self.all.push(Entry { group, name: name.into(), ..Entry::default() });
        }
        if let Some(e) = self.entry(group, name) {
            e.shots.entry(tag(game)).or_default().push(shot);
        }
        Ok(self.files.send((file.into(), i))?)
    }

    fn look(&mut self, game: GameId, folder: &Path) -> Result<(), Box<dyn Error>> {
        self.s.clear();
        let language = self.language.clone();
        self.s.dress(game, folder, &language);
        let screen = Screen::new(SIZE.0, SIZE.1);
        let new = || Desk::new(game, folder, &language, screen, sample::original(game));
        let mut d = new();
        let hills = desk::hills(480, 300, 3);
        self.s.give(PICTURE, &hills);
        d.ui.picture(PICTURE, hills.w as f32, hills.h as f32);
        d.plug_pad(1);
        d.push(1, PadButton::Down);

        for e in BLOCKS {
            self.block(&mut d, game, ("blocks", e.name()), &STATES, e.make)?;
        }
        for (plate, name) in PLATES {
            // (some are only pieces of a slider or a bar: nothing is written on them)
            let piece = [Plate::Groove, Plate::Level, Plate::Knob, Plate::Rail, Plate::Grip].contains(&plate);
            let make = move || match piece {
                true => space().plate(plate).width(Len::Units(if plate == Plate::Knob { 40.0 } else { 260.0 })).height(Len::Units(40.0)),
                false => press(USED, row(vec![label(&capital(name)).wide()])).plate(plate).width(Len::Units(260.0)).least(0.0, 40.0),
            };
            self.block(&mut d, game, ("plates", name), if piece { &STATES[..1] } else { &STATES }, make)?;
        }
        for name in desk::look_names(game, folder, &language) {
            let make = || column(vec![label("Name"), note("and a note")]).look(&name).width(Len::Units(300.0)).least(0.0, 60.0);
            self.block(&mut d, game, ("looks", &name), &["usual"], make)?;
            if let Some(e) = self.entry("looks", &name) {
                e.place = line_of("crates/wusel-skin-glass/src/coat.theme", "", &[format!("look.{name}")]);
            }
        }
        for (role, name) in ROLES {
            self.block(&mut d, game, ("roles", name), &["usual"], || text("Wusel Engine 1234").role(role).width(Len::Units(620.0)))?;
        }
        let signs = || {
            let one = |(s, name): &(_, &str)| row(vec![sign(*s, 32.0), note(name)]).gap(8.0).width(Len::Units(150.0));
            column(SIGNS.chunks(7).map(|line| row(line.iter().map(one).collect())).collect()).gap(6.0)
        };
        self.block(&mut d, game, ("signs", "signs"), &["usual"], signs)?;
        for e in PARTS {
            // (a story stands beside something else, a search over a list)
            let slot = match e.name() {
                "People" => "people",
                "Story" | "Own" => "story",
                "Search" => "search",
                "Explain" => "help",
                _ => "main",
            };
            d.ui.open(Page::new("example", "example", e.name()).back("Back").with(slot, (e.make)()));
            d.wait(1.0);
            let i = self.s.shoot(&mut d)?;
            self.keep(game, "parts", e.name(), "usual", i)?;
        }
        for e in VALUES {
            d.ui.open(Page::new("example", "example", "").with("main", Body::Options(vec![(e.make)()].into())));
            d.wait(1.0);
            let of = (e.make)().id;
            let (i, at) = (self.s.shoot(&mut d)?, d.ui.rect(of));
            // (the line is as wide as the page: its name stands at one end, what it sets at the other)
            let r = at.map_or(Rect::new(80.0, 110.0, SIZE.0 - 160.0, 30.0), |r| Rect::new(80.0, r.y, SIZE.0 - 160.0, r.h));
            self.keep(game, "values", e.name(), "usual", cut(&i, r))?;
        }
        for kind in KINDS.into_iter().filter(|k| *k != "mind") {
            let mut d = new();
            d.show(kind);
            let i = self.s.shoot(&mut d)?;
            self.count(&d.ui, kind);
            self.keep(game, "pages", kind, "usual", i)?;
        }
        let stops = walk::walk(&new);
        let mut told = Vec::new();
        for (n, stop) in stops.iter().enumerate() {
            let i = self.s.shoot(&mut walk::stand(&new, stop))?;
            let file = format!("{}/walk-{n}.png", tag(game));
            let ways: Vec<String> = stop.ways.iter().map(|(r, to)| format!("[{:.0},{:.0},{:.0},{:.0},{}]", r.x, r.y, r.w, r.h, to.map_or(-1, |t| t as i32))).collect();
            told.push(format!("{{\"page\":{},\"title\":{},\"file\":{},\"ways\":[{}]}}", quoted(&stop.page), quoted(&stop.title), quoted(&file), ways.join(",")));
            self.files.send((file.into(), i))?;
        }
        self.walk = format!("[{}]", told.join(","));
        Ok(())
    }

    /// One thing on a page of its own, in all its states.
    fn block(&mut self, d: &mut Desk, game: GameId, (group, name): (&'static str, &str), states: &[&str], make: impl Fn() -> Node) -> Result<(), Box<dyn Error>> {
        let (mut usual, mut can) = (None, false);
        for state in states {
            let n = in_state(make(), state);
            // (this one says something only where there is more to hear)
            let told = (group, name) == ("blocks", "More");
            let told = told.then(|| Told { idle: "Nobody is at anything.".into(), more: [USED].into(), word: "More".into(), mouse: "Right click: more".into(), touch: "Hold: more".into() });
            d.ui.open(Page { told, ..Page::new("example", "example", "") }.with("main", Body::Own(Rc::new(move |_| n.clone()))));
            d.wait(0.6);
            // (what is off cannot have the focus: it was asked before)
            can |= takes_focus(&mut d.ui);
            if !can && *state != "usual" {
                continue;
            }
            let middle = d.at(USED);
            match (*state, middle) {
                ("focus", _) => {
                    // (it is shown to whoever moves it)
                    d.push(1, PadButton::Up);
                    d.ui.focus(0, USED, 0);
                }
                ("pressed", Some((x, y))) => {
                    d.cursor(x, y);
                    d.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: true });
                }
                // (nobody is at it)
                _ => _ = d.cursor(2.0, 2.0),
            }
            d.wait(0.5);
            let (i, at) = (self.s.shoot(d)?, d.ui.rect(FRAME));
            if *state == "pressed" {
                d.cursor(2.0, 2.0);
                d.input.devices.window(MOUSE, EventKind::Button { button: MouseButton::Left, down: false });
                d.frame();
            }
            let i = at.map_or_else(|| cut(&i, Rect::new(0.0, 0.0, SIZE.0, SIZE.1)), |r| cut(&i, r));
            // (a state nobody can see is none)
            if usual.as_ref() == Some(&i.rgba) {
                continue;
            }
            if *state == "usual" {
                usual = Some(i.rgba.clone());
            }
            self.keep(game, group, name, state, i)?;
        }
        Ok(())
    }

    /// What this page is made of.
    fn count(&mut self, ui: &Ui, page: &'static str) {
        let mut found: BTreeSet<(&str, String)> = BTreeSet::new();
        for n in ui.blocks() {
            found.insert(("blocks", plain(&n.kind)));
            found.extend(n.plate.and_then(|p| PLATES.iter().find(|x| x.0 == p)).map(|p| ("plates", p.1.to_string())));
            found.extend(n.look.as_ref().map(|l| ("looks", l.to_string())));
            if let Kind::Text(t) = &n.kind {
                found.extend(ROLES.iter().find(|r| r.0 == t.role).map(|r| ("roles", r.1.to_string())));
            }
        }
        for p in ui.offers().into_iter().flat_map(|p| &p.parts) {
            found.insert(("parts", body_name(&p.body).to_string()));
            if let Body::Options(all) = &p.body {
                found.extend(all.iter().filter_map(|e| VALUES.iter().find(|v| (v.fits)(e))).map(|v| ("values", v.name().to_string())));
            }
        }
        for (group, name) in found {
            if let Some(e) = self.entry(group, &name) {
                e.pages.insert(page);
            }
        }
    }
}

// ---- the page ----

fn quoted(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            // (it stands in a script)
            '<' => out.push_str("\\u003c"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out + "\""
}

fn data(looks: &[&str], all: &[Entry], walks: &[String]) -> String {
    let list = |all: Vec<String>| format!("[{}]", all.join(","));
    let shot = |(what, file, w, h): &Shot| format!("[{},{},{w},{h}]", quoted(what), quoted(file));
    let entry = |e: &Entry| {
        let shots: Vec<String> = e.shots.iter().map(|(g, s)| format!("{}:{}", quoted(g), list(s.iter().map(shot).collect()))).collect();
        let pages = list(e.pages.iter().map(|p| quoted(p)).collect());
        format!("{{\"group\":{},\"name\":{},\"says\":{},\"place\":{},\"pages\":{pages},\"shots\":{{{}}}}}", quoted(e.group), quoted(&e.name), quoted(&e.says), quoted(&e.place), shots.join(","))
    };
    format!("{{\"walks\":{{{}}},\"looks\":{},\"all\":{}}}", walks.join(","), list(looks.iter().map(|l| quoted(l)).collect()), list(all.iter().map(entry).collect()))
}

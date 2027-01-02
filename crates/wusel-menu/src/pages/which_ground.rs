// SPDX-License-Identifier: GPL-3.0-or-later

//! A game is set up: one page that comes once, when somebody opens the menu of a game for the first time. Everything on it
//! has a good answer already, so one press goes on. What it asks: which way the map goes when the mouse pulls it, how loud the
//! music and the sounds are (the music begins after this page, [`Menu::is_quiet`]), and the whole screen or a window; for
//! Settlers IV also where the wheel zooms to, which of its two grounds one wants to see, among pictures of the same piece of
//! land, and how fine its graphics are. What the program makes of the games meanwhile ([`World::getting`]) fills the button,
//! and the game begins when that is there, or cannot be made.
//!
//! The grounds are never seen without their pictures: whoever is faster waits where they are ([`Menu::waits_for_grounds`]), and if
//! they cannot be made that line is left out and each map stays as it is.

use super::{bought::percent, shelf::is_strict};
use crate::{
    before::{Size, volume},
    menu::Menu,
    out::Out,
    usual::front::Stage,
    world::*,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    draw::Pic,
    geom::Sides,
    node::*,
    page::*,
    screen::Room,
    theme::Plate,
    ui::{Event, Ui, What},
};

/// The kind of the page.
pub const KIND: &str = "landscape";
/// The grounds; its values are the pictures from the left.
const OPTION: &str = "ground_set";
const WORDS: [&str; 4] = ["landscape-map", "landscape-first", "landscape-new-world", "landscape-snow"];
/// Which way the map goes: against the mouse, or with it.
const DRAG: &str = "drag_land";
/// The keys of the original, or the same in all games.
const KEYS: &str = "keys";
/// The whole screen, or a window.
const SCREEN: &str = "fullscreen";
/// Where the wheel of the mouse zooms to.
const WHEEL: &str = "zoom_to_pointer";
/// The finer pictures of Settlers IV.
const FINE: &str = "hd_graphics";
/// How loud it is.
const LOUD: [&str; 2] = ["music_volume", "fx_volume"];
/// As loud as somebody hears it again who never had it louder.
const USUAL: i32 = 70;

/// What somebody has chosen on the page and not said yet.
#[derive(Default)]
pub struct Settling {
    ground: i32,
    /// The wheel zooms to the pointer.
    pointer: bool,
    /// 0 to 2: as the original has them, finer, and sharp. `None`: nothing said, so the best that there is.
    graphics: Option<u8>,
    /// How loud they were before they were silent.
    was: [i32; 2],
}

/// One of the things to choose from.
struct Choice {
    id: Id,
    name: String,
    help: String,
    pic: Option<Pic>,
    on: bool,
}

/// What is chosen, and from what.
type Group = (String, Vec<Choice>);

struct View {
    note: String,
    drag: Group,
    wheel: Group,
    grounds: Group,
    graphics: Group,
    screen: Group,
    /// How loud something is, and the button that makes it silent.
    loud: Vec<(Entry, Item)>,
    /// What the game looks like, and what is still to come of that.
    scene: Option<Pic>,
    comes: Option<String>,
    /// Beside the button: why there is no copy, or who has made what is loaded.
    below: Option<(String, bool)>,
    act: Item,
    scrolls: Id,
}

impl Menu {
    /// The page that somebody without another aim begins with: the start page, or before it this one.
    pub fn opening(&self) -> &'static str {
        match () {
            _ if self.asks_bought() => "bought",
            _ if self.settles().is_some() => KIND,
            _ => "start",
        }
    }

    /// The game that is to be set up now.
    fn settles(&self) -> Option<GameId> {
        let w = &self.world;
        let asks = |g: &GameId| self.may_settle(*g) || w.grounds == Grounds::There && self.may_ask_ground(*g);
        w.only.or(w.home).filter(asks)
    }

    /// Whoever wants everything as it was is not asked.
    fn may_settle(&self, g: GameId) -> bool {
        let w = &self.world;
        let strict = w.presets.get(w.preset).is_some_and(is_strict);
        w.over.is_none() && !w.starts_over && w.unsettled.iter().any(|t| t == tag(g)) && w.installed(tag(g)) && !strict
    }

    /// Nobody has said yet which ground they want to see, and this is Settlers IV.
    fn may_ask_ground(&self, g: GameId) -> bool {
        let w = &self.world;
        let there = w.options.iter().any(|o| o.key == OPTION && o.off.is_none());
        let strict = w.presets.get(w.preset).is_some_and(is_strict);
        w.ground_is_open && w.over.is_none() && !w.starts_over && there && g == GameId::S4 && w.installed(tag(g)) && !strict
    }

    /// The question may be next, so it is time to make its pictures.
    pub fn wants_grounds(&self) -> bool {
        self.world.grounds == Grounds::Away && ["games", "files", "bought"].contains(&self.page()) && self.may_ask_ground(GameId::S4)
    }

    /// The menu of this game would begin with the question, but its pictures are not there yet: they
    /// stay on the page they are on until then ([`Menu::grounds`]).
    pub(crate) fn waits_for_grounds(&mut self, ui: &mut Ui, g: GameId) -> bool {
        let waits = self.world.grounds == Grounds::Coming && self.may_ask_ground(g);
        self.at.awaits = waits.then_some(g);
        if waits {
            ui.notify(&self.t("chains-coming"), 3.0);
        }
        waits
    }

    /// How it is with the pictures of the grounds.
    pub fn grounds(&mut self, ui: &mut Ui, now: Grounds) {
        self.world.grounds = now;
        let Some(g) = self.at.awaits.take_if(|_| now != Grounds::Coming) else { return };
        match self.page() {
            "games" => self.choose_game(ui, g),
            "files" | "bought" => self.first_step(ui),
            _ => {}
        }
    }

    /// Nobody has heard the music yet who is still asked how loud it shall be.
    pub fn is_quiet(&self) -> bool {
        let before = ["loading", "welcome", "setup", "bought", "anew", "missing", KIND];
        self.world.first || before.contains(&self.page()) || self.settles().is_some()
    }

    fn option(&self, key: &str) -> Option<&Opt> {
        self.world.options.iter().find(|o| o.key == key && o.off.is_none())
    }

    fn set_if_new(&mut self, ui: &mut Ui, key: &str, value: i32) {
        if self.option(key).is_some_and(|o| self.option_value(o) != value) {
            self.set_option(ui, key, value);
        }
    }

    /// The game that the page is about.
    fn about(&self) -> GameId {
        self.settles().or(self.world.only).or(self.world.home).unwrap_or(GameId::S4)
    }

    /// The page opens: the program begins with what it does by itself for this game.
    pub(crate) fn begin_settling(&mut self) {
        let (g, new) = (self.about(), self.settles().filter(|g| self.may_settle(*g)));
        let zooms = self.option(WHEEL).is_some_and(|o| self.option_value(o) != 0);
        self.at.settling = Settling {
            // (whoever comes for the first time has the pointer, until they say something else)
            pointer: zooms || g == GameId::S4 && new.is_some(),
            was: LOUD.map(|key| self.option(key).map_or(0, |o| self.option_value(o))),
            // (said before they went to another game, while the pictures were still on their way)
            graphics: self.at.settling.graphics,
            ..Settling::default()
        };
        if let Some(g) = new {
            self.out(Out::Settling(g));
        }
    }

    /// The finer pictures of Settlers IV can be had and nobody has been asked yet. (On a phone only whoever wants them loads
    /// gigabytes.)
    pub(super) fn ask_finer_once(&mut self, ui: &mut Ui) {
        let asks = self.page() == KIND && self.world.settling.is_some() && self.about() == GameId::S4 && self.sheets.is_empty();
        if asks && !self.world.can.phone && self.world.getting.finer == Some(Fetch::Away) && !self.finer_was_asked() {
            self.ask_finer(ui, None);
        }
    }

    /// How fine the graphics of Settlers IV will be.
    fn graphics(&self) -> u8 {
        let there = match self.world.getting.finer {
            Some(Fetch::Here) => true,
            Some(Fetch::Coming(_)) => false,
            _ => return 0,
        };
        match self.at.settling.graphics {
            Some(n) => n,
            None if there => self.option(FINE).map_or(0, |hd| self.graphics_step(hd) as u8),
            None => self.option(FINE).map_or(2, |_| self.graphics_then() as u8),
        }
    }

    /// Now that the pictures are there.
    fn settle_graphics(&mut self, ui: &mut Ui) {
        if let Some(n) = self.at.settling.graphics.filter(|_| self.world.getting.finer == Some(Fetch::Here) && self.option(FINE).is_some()) {
            self.set_graphics(ui, n.into());
        }
    }

    fn press_graphics(&mut self, ui: &mut Ui, n: u8) {
        self.at.settling.graphics = Some(n);
        match self.world.getting.finer {
            Some(Fetch::Here) => self.settle_graphics(ui),
            // (this is how one does without them after all)
            Some(Fetch::Coming(_)) if n == 0 => self.finer_answered(ui, false),
            Some(Fetch::Away | Fetch::Failed(_)) if n > 0 => self.ask_finer(ui, None),
            _ => {}
        }
    }

    /// A picture that is made of the player's own files: the ground that is chosen, or a map.
    fn scene(&self, g: GameId) -> Option<Pic> {
        if g == GameId::S4 && self.world.grounds == Grounds::There {
            return self.pic(Picture::Ground(self.at.settling.ground as u8));
        }
        let map = self.world.maps.iter().filter(|m| m.game == g).find_map(|m| m.path())?;
        self.pic(Picture::MapLarge(map.into()))
    }

    pub(crate) fn landscape(&self) -> Page {
        let g = self.about();
        let (now, t, phone) = (&self.at.settling, tag(g), self.world.can.phone);
        let choice = |id: &str, name: &str, on: bool| Choice { id: self.id(id), name: self.t(name), help: String::new(), pic: None, on };
        let pulls = self.option(DRAG).map(|o| self.option_value(o) != 0);
        let drag = |with: bool| {
            let (id, name, help) = if with { ("drag:with", "settle-drag-with", "settle-drag-with-text") } else { ("drag:against", "settle-drag-against", "settle-drag-against-text") };
            Choice { help: self.t(help), pic: self.pic(Picture::Drag(with)), ..choice(id, name, pulls == Some(with)) }
        };
        // (a finger always pulls the map along)
        let drags = if pulls.is_some() && !phone { vec![drag(false), drag(true)] } else { Vec::new() };
        let wheel = match self.option(WHEEL).filter(|_| g == GameId::S4 && !phone) {
            Some(_) => vec![choice("wheel:pointer", "settle-wheel-pointer", now.pointer), choice("wheel:middle", "settle-wheel-middle", !now.pointer)],
            None => Vec::new(),
        };
        let asks = self.world.grounds == Grounds::There && self.may_ask_ground(g);
        let ground = |(n, word): (i32, &str)| Choice { pic: self.pic(Picture::Ground(n as u8)), ..choice(&format!("ground:{n}"), word, now.ground == n) };
        let grounds = if asks { (0..).zip(WORDS).map(ground).collect() } else { Vec::new() };
        let finer = self.world.getting.finer.as_ref().filter(|_| g == GameId::S4);
        let fine = self.graphics();
        let graphics = match finer {
            Some(_) => vec![choice("graphics:0", "original", fine == 0), choice("graphics:1", "settle-hd", fine == 1), choice("graphics:2", "settle-hd-sharp", fine == 2)],
            None => Vec::new(),
        };
        let screen = match self.option(SCREEN).map(|o| self.option_value(o) != 0) {
            Some(full) => vec![choice("screen:full", "settle-screen-full", full), choice("screen:window", "settle-screen-window", !full)],
            None => Vec::new(),
        };
        let loud = LOUD.iter().filter_map(|key| {
            let o = self.option(key)?;
            let OptKind::Amount { from, to, step, unit } = &o.kind else { return None };
            let v = Value::Slider { v: self.option_value(o) as f32, from: *from as f32, to: *to as f32, step: *step as f32, unit: unit.as_str().into() };
            let quiet = Item { note: self.t("settle-silent").into(), ..Item::new(self.id(&format!("quiet:{key}")), &self.t("settle-quiet")) };
            Some((Entry::new(self.id(&format!("loud:{key}")), &self.option_name(o), &self.option_help(o, self.option_value(o)), v), quiet))
        });
        let coming = finer.and_then(|f| if let Fetch::Coming(part) = f { Some(*part) } else { None });
        let failed = self.world.settling.as_ref().and_then(|s| if let Some(Fetch::Failed(why)) = &s.copy { Some(why.clone()) } else { None });
        let credit = coming.map(|_| self.tw("settle-by", &[("size", &self.in_gigabytes(self.world.getting.finer_bytes))]));
        let waits = self.world.own_copies.as_ref().is_some_and(|c| c.waits) && self.awaits_copy();
        let act = match self.work_on(g) {
            Some((part, fine)) => {
                let says = self.tw(if fine { "bought-bar-finer" } else { "bought-bar" }, &[("part", &percent(part))]);
                Item { name: says.into(), progress: Some(part), locked: true, ..self.main("settle-ok", "settle-ok", None) }
            }
            None => self.main("settle-ok", "settle-ok", None),
        };
        let view = View {
            note: self.t("settle-note"),
            drag: (self.t("settle-drag"), drags),
            wheel: (self.t("settle-wheel"), wheel),
            grounds: (self.t("landscape"), grounds),
            graphics: (self.t("settle-graphics"), graphics),
            screen: (self.t("settle-screen"), screen),
            loud: loud.collect(),
            scene: self.scene(g),
            comes: coming.map(|part| self.tw("settle-loads", &[("part", &percent(part))])),
            below: match () {
                _ if waits => Some((self.t("own-waits"), true)),
                _ => failed.map(|why| (self.tw("settle-copy-failed", &[("why", &why)]), true)).or(credit.map(|c| (c, false))),
            },
            act,
            scrolls: self.id("landscape-all"),
        };
        let title = self.tw("settle", &[("game", &self.t(&format!("game-{t}")))]);
        // (somebody who opens another game later is not in the middle of anything)
        let step = if self.at.newcomer || self.world.first { self.step(3) } else { String::new() };
        let mut p = Page::new(KIND, KIND, &title).note(&step).with("people", Body::Own(Rc::new(move |room: &Room| arrange(&view, room))));
        p.first = self.id("settle-ok");
        p.back(&self.t("back")).hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn on_landscape(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name.split_once(':')) {
            (What::Press, None) if name == "settle-ok" && self.work_on(self.about()).is_some() => return,
            (What::Press, None) if name == "settle-ok" => return self.settled(ui),
            (What::Press, Some(("ground", n))) => self.at.settling.ground = n.parse().unwrap_or(0),
            (What::Press, Some(("wheel", to))) => self.at.settling.pointer = to == "pointer",
            (What::Press, Some(("graphics", n))) => self.press_graphics(ui, n.parse().unwrap_or(0)),
            (What::Press, Some(("screen", which))) => self.set_option(ui, SCREEN, (which == "full").into()),
            (What::Press, Some(("drag", way))) => self.set_option(ui, DRAG, (way == "with").into()),
            (What::Press, Some(("quiet", key))) => self.silence(ui, key),
            (What::Slide(v), Some(("loud", key))) if LOUD.contains(&key) => self.set_if_new(ui, key, v.round() as i32),
            _ => return,
        }
        self.refresh(ui);
    }

    /// Silent, or as loud as it was.
    fn silence(&mut self, ui: &mut Ui, key: &str) {
        let Some((n, now)) = LOUD.iter().position(|k| *k == key).zip(self.option(key).map(|o| self.option_value(o))) else { return };
        let was = &mut self.at.settling.was[n];
        let to = if now > 0 { 0 } else if *was > 0 { *was } else { USUAL };
        if now > 0 {
            *was = now;
        }
        self.set_option(ui, key, to);
    }

    /// Our copy of the game is being made, and the game begins with that.
    fn awaits_copy(&self) -> bool {
        let t = tag(self.about());
        let coming = self.world.settling.as_ref().is_some_and(|s| matches!(s.copy, Some(Fetch::Coming(_))));
        let c = self.world.own_copies.as_ref();
        // (those before it in the line first; but nobody waits for one that cannot be made)
        coming || c.is_some_and(|c| c.failed.is_none()) && self.world.getting.waits.iter().any(|w| w == t)
    }

    /// How far what this game needs is, and whether its finer pictures are among that.
    fn work_on(&self, g: GameId) -> Option<(f32, bool)> {
        let of = |t: &str| self.world.own_copies.as_ref().and_then(|c| c.now.as_ref()).filter(|n| n.0 == t).map_or(0.0, |n| n.1);
        let copy = self.awaits_copy().then(|| match &self.world.settling {
            Some(Settles { copy: Some(Fetch::Coming(part)) }) => *part,
            _ => of(tag(g)),
        });
        let finer = match self.world.getting.finer {
            Some(Fetch::Coming(part)) if g == GameId::S4 => Some(part),
            _ => None,
        };
        match (copy, finer) {
            (None, None) => None,
            (Some(a), Some(b)) => Some(((a + b) / 2.0, true)),
            (a, b) => Some((a.or(b)?, b.is_some())),
        }
    }

    /// How the program is with the copy of this game, or nothing of that any more.
    pub fn settling(&mut self, ui: &mut Ui, now: Option<Settles>) {
        if self.world.settling != now {
            self.world.settling = now;
            self.ask_finer_once(ui);
            if self.page() == KIND {
                self.refresh(ui);
            }
        }
    }

    /// The answers; they are kept also if they are the usual ones, so nobody is asked again.
    pub(crate) fn settled(&mut self, ui: &mut Ui) {
        let Some(g) = self.settles() else { return self.open(ui, "start") };
        self.settle_graphics(ui);
        let Settling { ground, pointer, .. } = std::mem::take(&mut self.at.settling);
        if g == GameId::S4 && !self.world.can.phone {
            self.set_if_new(ui, WHEEL, pointer.into());
        }
        if self.world.grounds == Grounds::There && self.may_ask_ground(g) {
            self.world.ground_is_open = false;
            self.set_option(ui, OPTION, ground);
        }
        if self.may_settle(g) {
            self.world.unsettled.retain(|t| t != tag(g));
            self.set_if_new(ui, KEYS, 1);
            self.out(Out::Settled(g));
            // (the film the game begins with, once; later it is among the help)
            if self.world.games.iter().any(|x| x.tag == tag(g) && x.intro) {
                self.out(Out::Intro(g));
            }
        }
        self.open(ui, "start");
    }
}

/// How much wider than high a picture of the land is where there is no frame.
const SHAPE: f32 = 16.0 / 9.0;

/// The letters below a picture, as a part of their usual size.
const NAMED: f32 = 0.8;

/// How high a line of them is, in units.
fn line_high(size: &Size) -> f32 {
    size.px(24.0).max(if size.framed { 0.0 } else { 33.0 })
}

/// How many lines the longest name of these cards needs, each `w` wide.
fn lines_of(all: &[Choice], size: &Size, w: f32) -> f32 {
    all.iter().filter(|c| c.pic.is_some()).map(|c| f32::from(size.fits(&c.name, NAMED, w - 4.0 * size.px(5.0)).1)).fold(1.0, f32::max)
}

/// How something to choose looks: a card of this size, with its picture if it has one.
/// `lines`: so many the longest name beside it needs, for all pictures are equally high.
fn card(c: &Choice, size: &Size, (w, h): (f32, f32), lines: f32) -> Node {
    let pad = size.px(5.0);
    let name = size.fitting(&c.name, if c.pic.is_some() { NAMED } else { 0.9 }, w - 4.0 * pad).wide();
    let n = match c.pic {
        Some(p) => {
            let words = lines * line_high(size);
            let pic = picture(p, w - 2.0 * pad, (h - words - 2.5 * pad).max(10.0)).fitted(Fit::Cover);
            press(c.id, column(vec![pic, column(vec![name]).align(Align::Stretch, Align::Center).fill()]).gap(0.0))
        }
        None => press(c.id, row(vec![name]).align(Align::Center, Align::Center)),
    };
    n.plate(Plate::Card).rim(Sides::of(pad, if c.pic.is_some() { pad } else { 0.0 })).chosen(c.on).help(&c.help).width(Len::Units(w)).height(Len::Units(h))
}

/// The picture of the game, with what is still to come of it in its corner.
fn scene(v: &View, size: &Size, (w, h): (f32, f32)) -> Option<Node> {
    let mut all = vec![picture(v.scene?, w, h).fitted(Fit::Cover)];
    if let Some(says) = &v.comes {
        let words = size.times(note(says), 0.9).lines(1);
        all.push(row(vec![words]).plate(Plate::Bubble).rim(Sides::of(size.px(10.0), size.px(4.0))).width(Len::Fit).height(Len::Fit).anchor(0.0, 1.0));
    }
    Some(stack(all).width(Len::Units(w)).height(Len::Units(h)))
}

fn act(v: &View, size: &Size, w: f32) -> Node {
    match v.act.progress {
        Some(part) => size.bar(&v.act, part, w).id(v.act.id),
        None => size.button(&v.act, w),
    }
}

/// Above it: what is chosen there.
fn name(s: &str, size: &Size) -> Node {
    size.times(label(s), 0.86).lines(1)
}

fn arrange(v: &View, room: &Room) -> Node {
    let size = Size::of(room, 48.0);
    if !size.framed {
        return in_columns(v, room, &size);
    }
    let mut stage = Stage::new(room);
    let mut put = |n: Node, x: f32, y: f32, w: f32, h: f32| size.put(&mut stage, n, x, y, w, h);
    // (the cards of a group from the left, each so wide, and one every so many)
    let mut cards = |(says, all): &Group, (x, y): (f32, f32), (w, h, step): (f32, f32, f32)| {
        if all.is_empty() {
            return;
        }
        put(name(says, &size), x, y, 560.0, 24.0);
        let lines = lines_of(all, &size, size.px(w));
        for (n, c) in all.iter().enumerate() {
            put(card(c, &size, (size.px(w), size.px(h)), lines), x + n as f32 * step, y + 28.0, w, h);
        }
    };
    let four = !v.graphics.1.is_empty() || !v.grounds.1.is_empty() || !v.wheel.1.is_empty();
    cards(&v.drag, (41.0, 142.0), (211.0, 160.0, 221.0));
    cards(&v.screen, (41.0, if four { 612.0 } else { 342.0 }), (211.0, 48.0, 221.0));
    if four {
        cards(&v.wheel, (41.0, 342.0), (211.0, 48.0, 221.0));
        cards(&v.grounds, (41.0, 430.0), (126.0, 148.0, 132.0));
        cards(&v.graphics, (586.0, 472.0 - 28.0), (211.0, 48.0, 221.0));
    }
    put(size.times(note(&v.note), 0.95).lines(1), 43.0, 92.0, 1190.0, 28.0);
    for (n, (e, quiet)) in v.loud.iter().enumerate() {
        let n = n as f32;
        let (x, y, w) = if four { (586.0 + n * 332.0, 534.0, 321.0) } else { (861.0, 142.0 + n * 92.0, 378.0) };
        put(name(&e.name, &size), x, y, w, 24.0);
        put(volume(e, quiet, &size, size.px(w)), x, y + 28.0, w, 48.0);
    }
    let (x, y, w, h) = if four { (586.0, 142.0, 653.0, 290.0) } else { (41.0, 438.0, 790.0, 250.0) };
    if let Some(n) = scene(v, &size, (size.px(w), size.px(h))) {
        put(n, x, y, w, h);
    }
    if let Some((says, bad)) = &v.below {
        let n = size.times(note(says), 0.85).lines(3).right().wide();
        let n = column(vec![if *bad { n.tone(Tone::Warn) } else { n }]).align(Align::Stretch, Align::Center);
        // (beside the button; where the picture is, above it)
        if four { put(n, 496.0, 612.0, 355.0, 84.0) } else { put(n, 861.0, 546.0, 378.0, 84.0) }
    }
    put(act(v, &size, size.px(378.0)), 861.0, 640.0, 378.0, 48.0);
    stage.done()
}

/// The same where the frame has no room: what is chosen goes below each other, and the button stays.
fn in_columns(v: &View, room: &Room, size: &Size) -> Node {
    let (high, w) = (size.high(), room.w);
    let group = |(says, all): &Group, most: f32| {
        let n = all.len() as f32;
        // (two beside each other where there is no room for all)
        let n = if (w + 10.0) / n.max(1.0) - 10.0 < 150.0 { 2.0 } else { n };
        let each = ((w + 10.0) / n - 10.0).min(most).floor();
        let h = if all.iter().any(|c| c.pic.is_some()) { (each / SHAPE).round() + 14.0 + lines_of(all, size, each) * line_high(size) } else { high };
        let lines = lines_of(all, size, each);
        let cards = turning(all.iter().map(|c| card(c, size, (each, h), lines)).collect()).gap(10.0).align(Align::Start, Align::Start).wide();
        (!all.is_empty()).then(|| column(vec![name(says, size), cards]).gap(4.0).wide())
    };
    let mut kids = vec![note(&v.note).lines(3).wide()];
    // (a low screen has no room for what only looks nice)
    if let Some(n) = scene(v, size, (w, (w * 0.4).min(room.h * 0.4))).filter(|_| room.h >= 900.0) {
        kids.push(n);
    }
    kids.extend([group(&v.drag, 300.0), group(&v.wheel, 300.0), group(&v.grounds, 240.0), group(&v.graphics, 300.0)].into_iter().flatten());
    let each = if w > 900.0 { (w - 20.0) / 2.0 } else { w };
    let loud = v.loud.iter().map(|(e, quiet)| column(vec![name(&e.name, size), volume(e, quiet, size, each)]).gap(4.0).width(Len::Units(each)));
    kids.push(turning(loud.collect()).gap(14.0).align(Align::Start, Align::Start).wide());
    kids.extend(group(&v.screen, 300.0));
    let all = scroll(v.scrolls, column(kids).gap(14.0).wide());
    let says = v.below.as_ref().map(|(says, bad)| {
        let n = note(says).lines(2).wide();
        if *bad { n.tone(Tone::Warn) } else { n }
    });
    let below = match room.w > room.h {
        true => row([says.unwrap_or_else(|| space().wide()), act(v, size, (w * 0.42).max(360.0).min(w))].into()).gap(18.0).align(Align::Center, Align::Center).wide(),
        false => column(says.into_iter().chain([act(v, size, w)]).collect()).gap(8.0).wide(),
    };
    column(vec![all, below]).gap(10.0).fill()
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! A game is set up: one page that comes once, when somebody opens the menu of a game for the first time. Everything on it
//! has a good answer already, so one press goes on. What it asks: our menu or the one the game had, for Settlers IV which of
//! its two grounds one wants to see, among pictures of the same piece of land, which way the map goes when the mouse pulls
//! it, and the whole screen or a window. Below that one sees how far the program is with what it does by itself meanwhile
//! ([`World::settling`]): the finer pictures of Settlers IV, which nothing waits for and which can be stopped, and a copy of the
//! game in our own folder. The game begins when that is there, or cannot be made.
//!
//! The grounds are never seen without their pictures: whoever is faster waits where they are ([`Menu::waits_for_grounds`]), and if
//! they cannot be made that line is left out and each map stays as it is.

use super::shelf::is_strict;
use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    world::*,
};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::*,
    page::*,
    screen::Room,
    theme::{Plate, Role},
    ui::{Event, Place, Ui, What},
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

/// How much wider than high the pictures are.
const SHAPE: f32 = 16.0 / 9.0;
const GAP: f32 = 12.0;

/// What somebody has chosen on the page and not said yet.
#[derive(Default)]
pub struct Settling {
    /// The menu that the game had.
    old: bool,
    ground: i32,
}

/// One of the things to choose from: a card with its picture.
struct Choice {
    id: Id,
    name: String,
    pic: Option<wusel_ui::draw::Pic>,
    on: bool,
}

/// What the program does meanwhile.
struct Work {
    name: String,
    says: String,
    part: Option<f32>,
    stands: String,
    act: Option<(Id, String)>,
}

struct View {
    note: String,
    looks: (String, Vec<Choice>),
    grounds: (String, Vec<Choice>),
    drag: (String, Vec<Choice>, String),
    /// The whole screen or a window, where there are windows.
    screen: Option<(String, [(Id, String, bool); 2])>,
    work: Vec<Work>,
    go_on: (Id, String),
    /// How far our copy of the game is, which the page waits for: what is said beside the button, and the part.
    copy: Option<(String, f32)>,
    /// Why there is no copy: the game is read from where it is.
    failed: Option<String>,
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
        w.ground_is_open && w.over.is_none() && there && g == GameId::S4 && w.installed(tag(g)) && !strict
    }

    /// The question may be next, so it is time to make its pictures.
    pub fn wants_grounds(&self) -> bool {
        self.world.grounds == Grounds::Away && ["games", "files"].contains(&self.page()) && self.may_ask_ground(GameId::S4)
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
            "files" => self.first_step(ui),
            _ => {}
        }
    }

    /// The page opens: the program begins with what it does by itself for this game.
    pub(crate) fn begin_settling(&mut self) {
        self.at.settling = Settling { old: !self.is_drawn() && self.switched("menus_drawn").is_some(), ground: 0 };
        if let Some(g) = self.settles().filter(|g| self.may_settle(*g)) {
            self.out(Out::Settling(g));
        }
    }

    pub(crate) fn landscape(&self) -> Page {
        let g = self.settles().or(self.world.only).or(self.world.home).unwrap_or(GameId::S4);
        let (now, t) = (&self.at.settling, tag(g));
        let choice = |id: &str, name: String, pic: Option<Picture>, on: bool| Choice { id: self.id(id), name, pic: pic.and_then(|p| self.pic(p)), on };
        let has = |key: &str| self.world.options.iter().find(|o| o.key == key && o.off.is_none());
        // (whoever has our menu is not asked for another one)
        let looks = match has("menus_drawn").filter(|_| !self.is_drawn()) {
            Some(_) => vec![
                choice("settle:ours", self.t("preset-recommended"), Some(Picture::Menu(t.into(), true)), !now.old),
                // (across its picture lies a ribbon that says it is experimental)
                choice("settle:old", self.t("original"), Some(Picture::Menu(t.into(), false)), now.old),
            ],
            None => Vec::new(),
        };
        let asks = self.world.grounds == Grounds::There && self.may_ask_ground(g);
        let ground = |(n, word): (i32, &str)| choice(&format!("ground:{n}"), self.t(word), Some(Picture::Ground(n as u8)), now.ground == n);
        let grounds = if asks { (0..).zip(WORDS).map(ground).collect() } else { Vec::new() };
        let pulls = has(DRAG).map(|o| self.option_value(o) != 0);
        let drag = |with: bool| choice(if with { "drag:with" } else { "drag:against" }, self.t(if with { "settle-drag-with" } else { "settle-drag-against" }), Some(Picture::Drag(with)), pulls == Some(with));
        let drags = if pulls.is_some() { vec![drag(false), drag(true)] } else { Vec::new() };
        let screen = |o: &Opt, full: bool| {
            let name = if full { "settle-screen-full" } else { "settle-screen-window" };
            (self.id(if full { "screen:full" } else { "screen:window" }), self.t(name), (self.option_value(o) != 0) == full)
        };
        let mut work = Vec::new();
        if let Some(s) = &self.world.settling {
            let bytes = self.decimal(&format!("{:.1}", s.finer_bytes as f64 / 1e9));
            work.extend(s.finer.as_ref().map(|f| self.work("finer", f, self.tw("settle-finer-text", &[("size", &bytes)]))));
        }
        let copy = self.world.settling.as_ref().and_then(|s| if let Some(Fetch::Coming(part)) = s.copy { Some(part) } else { None });
        let failed = self.world.settling.as_ref().and_then(|s| if let Some(Fetch::Failed(why)) = &s.copy { Some(why.clone()) } else { None });
        let name = copy.map_or_else(|| self.t("settle-ok"), |part| self.tw("settle-copying", &[("part", &((part * 100.0) as i32).to_string())]));
        let view = View {
            copy: copy.map(|part| (self.t(if self.world.own_copies.as_ref().is_some_and(|c| c.waits) { "own-waits" } else { "settle-copy-text" }), part)),
            failed: failed.map(|why| self.tw("settle-copy-failed", &[("why", &why)])),
            note: self.t("settle-note"),
            looks: (self.t("settle-look"), looks),
            grounds: (self.t("landscape"), grounds),
            drag: (self.t("settle-drag"), drags, self.t(if pulls == Some(true) { "settle-drag-with-text" } else { "settle-drag-against-text" })),
            screen: has(SCREEN).map(|o| (self.t("settle-screen"), [screen(o, true), screen(o, false)])),
            work,
            go_on: (self.id("settle-ok"), name),
            scrolls: self.id("landscape-all"),
        };
        let title = self.tw("settle", &[("game", &self.t(&format!("game-{t}")))]);
        let mut p = Page::new(KIND, KIND, &title).with("people", Body::Own(Rc::new(move |room: &Room| arrange(&view, room))));
        p.first = self.id("settle-ok");
        p.hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// A line about what goes on meanwhile.
    fn work(&self, what: &str, f: &Fetch, says: String) -> Work {
        let line = |part: Option<f32>, stands: String, act: Option<&str>| Work {
            name: self.t(&format!("settle-{what}")),
            says: says.clone(),
            part,
            stands,
            act: act.map(|a| (self.id(&format!("settle-{a}:{what}")), self.t(&format!("settle-{a}")))),
        };
        match f {
            Fetch::Away => line(None, String::new(), Some("load")),
            Fetch::Coming(part) => line(Some(*part), format!("{} %", (part * 100.0) as i32), Some("stop")),
            Fetch::Here => line(None, self.t("settle-there"), None),
            Fetch::Failed(why) => Work { says: why.clone(), ..line(None, String::new(), Some("load")) },
        }
    }

    pub(crate) fn on_landscape(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if e.what != What::Press {
            return;
        }
        match name.split_once(':') {
            None if name == "settle-ok" && self.awaits_copy() => return,
            None if name == "settle-ok" => return self.settled(ui),
            Some(("settle", which)) => self.at.settling.old = which == "old",
            Some(("ground", n)) => self.at.settling.ground = n.parse().unwrap_or(0),
            Some(("screen", which)) => self.set_option(ui, SCREEN, (which == "full").into()),
            Some(("drag", way)) => self.set_option(ui, DRAG, (way == "with").into()),
            Some((way @ ("settle-load" | "settle-stop"), what)) => self.out(Out::Fetch { finer: what == "finer", on: way == "settle-load" }),
            _ => return,
        }
        self.refresh(ui);
    }

    /// Our copy of the game is being made, and the game begins with that.
    pub(crate) fn awaits_copy(&self) -> bool {
        self.world.settling.as_ref().is_some_and(|s| matches!(s.copy, Some(Fetch::Coming(_))))
    }

    /// How the program is with what it does meanwhile, or nothing of that any more.
    pub fn settling(&mut self, ui: &mut Ui, now: Option<Settles>) {
        if self.world.settling != now {
            // (the one thing that is asked about: gigabytes, and the game can be played without)
            let asks = self.page() == KIND && !self.world.can.phone && self.sheets.is_empty() && self.world.settling.is_none() && now.as_ref().is_some_and(|s| s.finer == Some(Fetch::Away));
            self.world.settling = now;
            if asks {
                self.ask_finer(ui);
            }
            if self.page() == KIND {
                self.refresh(ui);
            }
        }
    }

    fn ask_finer(&mut self, ui: &mut Ui) {
        let bytes = self.world.settling.as_ref().map_or(0, |s| s.finer_bytes);
        let text = self.tw("settle-finer-long", &[("size", &self.decimal(&format!("{:.1}", bytes as f64 / 1e9)))]);
        let q = Question { text, ..self.question("settle-finer-ask", "", &["settle-finer-no", "settle-finer-yes"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::Fetch { finer: true, on: true }])));
    }

    /// The answers; they are kept also if they are the usual ones, so nobody is asked again.
    pub(crate) fn settled(&mut self, ui: &mut Ui) {
        let Some(g) = self.settles() else { return self.open(ui, "start") };
        let Settling { old, ground } = std::mem::take(&mut self.at.settling);
        if self.world.grounds == Grounds::There && self.may_ask_ground(g) {
            self.world.ground_is_open = false;
            self.set_option(ui, OPTION, ground);
        }
        if self.may_settle(g) {
            self.world.unsettled.retain(|t| t != tag(g));
            // (who takes the old menu wants the keys of that game, too)
            for (key, value) in [("menus_drawn", i32::from(!old)), (KEYS, i32::from(!old))] {
                if self.world.options.iter().any(|o| o.key == key && self.option_value(o) != value) {
                    self.set_option(ui, key, value);
                }
            }
            self.out(Out::Settled(g));
            // (the film the game begins with, once; later it is among the help)
            if self.world.games.iter().any(|x| x.tag == tag(g) && x.intro) {
                self.out(Out::Intro(g));
            }
        }
        self.open(ui, "start");
    }
}

/// What belongs together, with its name above it.
fn group(name: &str, cards: Vec<Node>) -> Node {
    column(vec![label(name), row(cards).gap(GAP).align(Align::Start, Align::Stretch)]).gap(4.0).width(Len::Fit)
}

fn arrange(v: &View, room: &Room) -> Node {
    let low = room.h < 700.0;
    // (six cards beside each other in Settlers IV, and all others are as large)
    let wide = ((room.w - 150.0) / 6.0).clamp(150.0, if low { 190.0 } else { 236.0 });
    let high = (wide / SHAPE).round();
    let card = |c: &Choice| {
        let pic = match c.pic {
            Some(p) => {
                let mut n = picture(p, wide, high);
                if let Kind::Picture { fit, .. } = &mut n.kind {
                    *fit = Fit::Cover;
                }
                n
            }
            None => space().width(Len::Units(wide)).height(Len::Units(high)),
        };
        let mut name = vec![label(&c.name).role(Role::Note).lines(1).centered()];
        if c.on {
            name.insert(0, sign(Sign::Check, 20.0));
        }
        let name = row(name).gap(6.0).align(Align::Center, Align::Center).wide();
        press(c.id, column(vec![pic, name]).gap(4.0)).plate(Plate::Card).pad(6.0, 5.0).chosen(c.on)
    };
    let cards = |all: &[Choice]| all.iter().map(card).collect::<Vec<Node>>();
    let mut first = Vec::new();
    for (name, all) in [&v.looks, &v.grounds] {
        if !all.is_empty() {
            first.push(group(name, cards(all)));
        }
    }
    let mut kids = vec![note(&v.note).lines(2).wide()];
    if !first.is_empty() {
        kids.push(turning(first).gap(30.0).align(Align::Start, Align::Start).wide());
    }
    // (a finger always pulls the map along)
    if !v.drag.1.is_empty() && !room.touch {
        let says = text(&v.drag.2).lines(3).width(Len::Units(330.0)).own(Align::Center);
        kids.push(turning(vec![group(&v.drag.0, cards(&v.drag.1)), says]).gap(24.0).wide());
    }
    if let Some((name, ways)) = &v.screen {
        let way = |(id, name, on): &(Id, String, bool)| {
            let sign = on.then(|| sign(Sign::Check, 20.0));
            let inside = row(sign.into_iter().chain([label(name).lines(1)]).collect()).gap(6.0).align(Align::Center, Align::Center);
            press(*id, inside).plate(Plate::Card).pad(14.0, 6.0).chosen(*on)
        };
        let all = vec![label(name).width(Len::Units(190.0)), way(&ways[0]), way(&ways[1])];
        kids.push(row(all).gap(16.0).align(Align::Start, Align::Center).wide());
    }
    for w in &v.work {
        let mut line = vec![label(&w.name).width(Len::Units(190.0)), note(&w.says).lines(2).wide()];
        line.extend(w.part.map(|p| progress(p).width(Len::Units(240.0))));
        if !w.stands.is_empty() {
            line.push(label(&w.stands).lines(1).least(60.0, 0.0));
        }
        line.extend(w.act.as_ref().map(|(id, name)| button(*id, name)));
        kids.push(row(line).gap(16.0).align(Align::Center, Align::Center).plate(Plate::Row).wide());
    }
    let name = label(&v.go_on.1).role(Role::Head).lines(1).centered().wide();
    let mut below = vec![space().wide()];
    let go_on = match &v.copy {
        // (the button is the bar: one place to look at, and it becomes the way on)
        Some((says, part)) => {
            below = vec![note(says).lines(2).wide()];
            press(v.go_on.0, column(vec![name.times(0.8), progress(*part).wide()]).gap(4.0).align(Align::Stretch, Align::Center)).off(true)
        }
        None => press(v.go_on.0, row(vec![name])),
    };
    if let Some(why) = &v.failed {
        below = vec![note(why).lines(2).tone(Tone::Warn).wide()];
    }
    below.push(go_on.plate(Plate::Main).width(Len::Units(if low { 360.0 } else { 430.0 })).height(Len::Units(68.0)).first());
    let all = scroll(v.scrolls, column(kids).gap(if low { 8.0 } else { 14.0 }));
    column(vec![all, row(below).gap(18.0).align(Align::Center, Align::Center)]).gap(10.0).fill()
}

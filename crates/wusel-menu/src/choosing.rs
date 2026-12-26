// SPDX-License-Identifier: GPL-3.0-or-later

//! What stands over the land while people choose where they begin (`wusel_match::starts`): how long
//! it lasts, who is there and how far they are, what is wrong with a place, the small map, chat.
//! The client draws the land with everything on it; several people at one screen have one such page
//! each, in their own view.
//!
//! It is no page of the [`Menu`](crate::Menu): the client makes it from what it knows and does what
//! is pressed: [`READY`], [`BACK`], [`CHAT`], [`SAY`], [`MINI`], [`HOME`].

use crate::words::{Say, plain};
use std::rc::Rc;
use wusel_input::action::Action;
use wusel_ui::{
    draw::Color,
    node::{Id, Plot, Sign, id, plot},
    page::{self, *},
};

pub const PAGE: Id = id("choosing");
/// Ready, or not any more.
pub const READY: Id = id("ready");
/// The host goes back to the settings, a guest leaves.
pub const BACK: Id = id("choosing-back");
/// The line for chat comes or goes.
pub const CHAT: Id = id("choosing-chat");
/// That line.
pub const SAY: Id = id("choosing-say");
/// The small map: `What::Point`.
pub const MINI: Id = id("choosing-mini");
/// Show the own place or area.
pub const HOME: Id = id("choosing-home");

/// Somebody who gets a place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chooser {
    pub player: u8,
    pub name: String,
    pub color: Color,
    /// He has a place that whoever looks at this may know of.
    pub placed: bool,
    pub ready: bool,
}

/// What the line at the lower edge says.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Note {
    #[default]
    Nothing,
    /// Nobody has pointed at anything yet.
    Point,
    /// There is room where he points.
    Fits,
    /// He has a place.
    Yours,
    /// He begins where the map says, like it or not.
    Map,
    /// Press again to leave.
    Again,
    /// Why something is not possible.
    Why(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Choosing {
    /// Seconds; `None`: until all are ready.
    pub left: Option<u16>,
    pub people: Vec<Chooser>,
    /// The player of whoever looks at this; `None`: somebody who watches.
    pub me: Option<u8>,
    /// How many people have to say that they are ready, and have done so.
    pub ready: (usize, usize),
    /// About the place somebody points at, or what to do.
    pub note: Note,
    pub mini: Plot,
    /// Who and what, the newest last. `None`: nobody to talk to.
    pub chat: Option<Vec<(String, String)>>,
    /// The line somebody writes.
    pub writing: Option<String>,
    /// This machine arranges the match.
    pub host: bool,
    /// A controller is used: which button does what.
    pub pad: bool,
}

/// `1:05`
pub fn clock(seconds: u16) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// There is room for so many letters of a name. What stands in brackets at its end (how good a
/// computer player is) goes first.
pub fn short(name: &str) -> String {
    let wide = |c: char| if c >= '\u{2e80}' { 2 } else { 1 };
    let fits = |s: &str| s.chars().map(wide).sum::<i32>() <= 20;
    if fits(name) {
        return name.to_owned();
    }
    let bare = name.rfind(['(', '（']).map_or(name, |n| name[..n].trim_end());
    if !bare.is_empty() && fits(bare) {
        return bare.to_owned();
    }
    let mut left = 19;
    let kept: String = name.chars().take_while(|c| { left -= wide(*c); left >= 0 }).collect();
    format!("{}…", kept.trim_end_matches([' ', ',', '(', '（']))
}

impl Choosing {
    pub fn page(&self, say: &Say) -> Page {
        let tw = |key: &str, with: &[(&str, &str)]| say(&format!("page-{key}"), with).unwrap_or_else(|| key.to_owned());
        let t = |key: &str| tw(key, &[]);
        let sign = |id: Id, key: &str, sign: Sign| Item { sign: Some(sign), help: t(&format!("{key}-help")).into(), ..Item::new(id, &t(key)) };
        let mine = self.me.and_then(|n| self.people.iter().find(|p| p.player == n));

        let mut p = Page::new(PAGE, "choosing", &t(if mine.is_some() { "choosing" } else { "choosing-watch" }));
        let time = self.left.map_or_else(|| "–".to_owned(), clock);
        let (ready, all) = (self.ready.0.to_string(), self.ready.1.to_string());
        let text = tw("choosing-ready", &[("n", &ready), ("all", &all)]);
        p = p.with("clock", Body::Story { title: time.into(), text: text.into(), pic: None });

        let row = |c: &Chooser| {
            let far = if c.ready { Cell::Sign(Sign::Ready) } else if c.placed { Cell::Sign(Sign::Flag) } else { Cell::Empty };
            let cells = vec![Cell::Place { number: c.player.into(), color: c.color }, Cell::Name(plain(&short(&c.name)).into()), far];
            page::Person { id: id("chooser").at(c.player.into()), seat: None, who: Default::default(), cells, under: None }
        };
        p = p.with("crowd", Body::People(People { id: id("crowd"), columns: Vec::new(), rows: self.people.iter().map(row).collect() }));

        let mut quick = Vec::new();
        if mine.is_some() {
            quick.push(sign(HOME, "choosing-home", Sign::House));
        }
        if self.chat.is_some() {
            quick.push(sign(CHAT, "choosing-chat", Sign::Keyboard));
        }
        quick.push(sign(BACK, if self.host { "choosing-cancel" } else { "choosing-leave" }, Sign::Cross));
        p = p.with("quick", Body::Items(Items::new("choosing-quick", quick)));

        let (mini, help) = (self.mini.clone(), t("choosing-mini-help"));
        p = p.with("mini", Body::Own(Rc::new(move |_| plot(MINI, mini.clone()).help(&help))));

        let note = match &self.note {
            Note::Nothing => String::new(),
            Note::Point => t("choosing-point"),
            Note::Fits => t("choosing-fits"),
            Note::Yours => t("choosing-yours"),
            Note::Map => t("starts-map"),
            Note::Again => t("choosing-again"),
            Note::Why(text) => text.clone(),
        };
        if !note.is_empty() {
            p = p.with("say", Body::Story { title: note.into(), text: "".into(), pic: None });
        }
        if let Some(chat) = &self.chat {
            let lines: Vec<String> = chat.iter().map(|(n, l)| format!("*{}:* {}", plain(n), plain(l))).collect();
            if !lines.is_empty() {
                p = p.with("chat", Body::Story { title: "".into(), text: lines.join("\n").into(), pic: None });
            }
            if let Some(line) = &self.writing {
                p = p.with("write", Body::Search { id: SAY, text: line.as_str().into(), hint: t("chat-hint").into() });
            }
        }
        if let Some(me) = mine {
            let help = t(if me.placed { "choosing-go-help" } else { "choosing-go-anywhere" });
            let go = Item { sign: Some(if me.ready { Sign::Ready } else { Sign::Unready }), help: help.into(), ..Item::new(READY, &t(if me.ready { "choosing-waits" } else { "choosing-go" })) };
            p = p.with("go", Body::Items(Items { chosen: me.ready.then_some(0), ..Items::new("choosing-go", vec![go]) }));
            if self.pad {
                p = p.hint(Action::Paint, &t("choosing-take")).hint(Action::GameMenu, &t("choosing-go")).hint(Action::Erase, &t("choosing-remove"));
            }
        }
        p
    }
}

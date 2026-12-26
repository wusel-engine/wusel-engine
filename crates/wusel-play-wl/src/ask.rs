// SPDX-License-Identifier: GPL-3.0-or-later

//! What windows get to know, and words for it. All words are the original's own
//! English ones, in the language of its translations.

use crate::act::{Act, Switch, Topic};
use crate::art::{Image, Rgb};
use crate::client::Client;
use crate::keys::Keys;
use crate::node::{Kind, Node, button, column, picture, row, text, wrapped};
use crate::options::Options;
use crate::window::Window;
use wusel_formats_wl::model::{BuildingId, Data, Item, WareId, Wares, WorkerId};
use wusel_formats_wl::po::Texts;
use wusel_s2::geometry::Pt;
use wusel_view_wl::minimap::Layers;
use wusel_wl::script::{self, words::Words};
use wusel_wl::state::{Class, What};
use wusel_wl::{Id, State};

/// One of the players of a match.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Who {
    pub name: String,
    pub color: Rgb,
    pub computer: bool,
}

/// How the client lets time pass, for what the interface shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub paused: bool,
    /// Times the normal speed.
    pub speed: f32,
    /// What the machine reaches of that, if it is less.
    pub reached: Option<f32>,
    /// So many minutes the match still goes ahead.
    pub ahead: Option<u32>,
    /// With other machines: nobody can load, or change the speed alone.
    pub network: bool,
    /// Somebody else can read what is written here.
    pub chat: bool,
    /// Nobody plays: a replay, or somebody else's match.
    pub watches: bool,
    /// Whoever plays here plays alone and may try things in the match ([`crate::Out::TryThings`]).
    pub tries: bool,
}

impl Default for Mode {
    fn default() -> Self {
        Mode { paused: false, speed: 1.0, reached: None, ahead: None, network: false, chat: false, watches: false, tries: false }
    }
}

/// What a seat shows on the land.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub places: bool,
    pub names: bool,
    pub status: bool,
    pub soldiers: bool,
    /// Buildings whose working area is shown.
    pub areas: Vec<Id>,
    pub layers: Layers,
    /// Observation windows whose view follows somebody.
    pub following: Vec<u32>,
}

impl Shown {
    pub fn switch(&mut self, s: Switch) -> &mut bool {
        match s {
            Switch::Places => &mut self.places,
            Switch::Names => &mut self.names,
            Switch::Status => &mut self.status,
            Switch::Soldiers => &mut self.soldiers,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Ask<'a> {
    pub state: &'a State,
    pub texts: &'a Texts,
    /// From 1 on; nobody: watches.
    pub player: Option<u8>,
    pub who: &'a [Who],
    pub mode: Mode,
    pub client: &'a Client,
    /// Of the scenario, in the data: its own pictures are there.
    pub folder: &'a str,
    pub options: &'a Options,
    pub keys: &'a Keys,
    pub shown: &'a Shown,
    /// Messages this seat has read or put away.
    pub read: &'a crate::seat::Read,
    /// Somebody writes.
    pub typing: Option<&'a crate::seat::Typing>,
    pub window: &'a Window,
}

/// Puts values into the places of a text: `%s`, `%u`, `%1$s`, `%2%` …
pub fn fill(text: &str, values: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = text;
    let mut next = 0;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        if let Some(r) = rest.strip_prefix('%') {
            out.push('%');
            rest = r;
            continue;
        }
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let number: Option<usize> = rest[..digits].parse().ok();
        let after = &rest[digits..];
        let named = after.strip_prefix('%').or_else(|| after.strip_prefix('$').map(|a| a.trim_start_matches(|c: char| c.is_ascii_alphabetic())));
        let (n, tail) = match (number, named) {
            (Some(n), Some(tail)) => (n - 1, tail),
            _ => {
                next += 1;
                (next - 1, after.trim_start_matches(['l', 'i', 'd', 'u', 's']))
            }
        };
        out.push_str(values.get(n).copied().unwrap_or(""));
        rest = tail;
    }
    out + rest
}

/// Hours, minutes and seconds.
pub fn clock(ms: u32) -> String {
    let s = ms / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

impl<'a> Ask<'a> {
    pub fn t(&self, english: &str) -> String {
        self.texts.get(english)
    }

    pub fn f(&self, english: &str, values: &[&str]) -> String {
        fill(&self.t(english), values)
    }

    pub fn count(&self, one: &str, many: &str, n: u32) -> String {
        fill(&self.texts.count(one, many, n), &[&n.to_string()])
    }

    pub fn data(&self) -> &'a Data {
        &self.state.data
    }

    /// Whose buildings can be opened.
    pub fn sees_into(&self, owner: u8) -> bool {
        self.player.is_none_or(|p| p == owner)
    }

    pub fn rules(&self, owner: u8) -> bool {
        self.player == Some(owner) && self.state.players.get(usize::from(owner)).is_some_and(|p| p.plays)
    }

    /// Whose numbers the windows show; who watches sees the first player's.
    pub fn subject(&self) -> u8 {
        self.player.or_else(|| (1u8..).zip(self.state.players.iter().skip(1)).find(|p| p.1.plays).map(|p| p.0)).unwrap_or(1)
    }

    pub fn color(&self, player: u8) -> Rgb {
        self.who.get(usize::from(player).wrapping_sub(1)).map_or([200; 3], |w| w.color)
    }

    pub fn name(&self, player: u8) -> String {
        match self.who.get(usize::from(player).wrapping_sub(1)) {
            Some(w) => w.name.clone(),
            None => self.f("Player %u", &[&player.to_string()]),
        }
    }

    pub fn building(&self, b: BuildingId) -> &'a wusel_formats_wl::model::Building {
        &self.data().buildings[b.index()]
    }

    pub fn building_icon(&self, b: BuildingId) -> Image {
        Image::file(self.building(b).object.icon.clone().unwrap_or_default())
    }

    pub fn ship_icon(&self) -> Image {
        let ship = self.state.tribe(self.subject()).ship;
        Image::file(self.data().ships[ship.index()].object.icon.clone().unwrap_or_default())
    }

    /// What something looks like, by the name that the data has for it.
    pub fn portrait(&self, name: &str) -> Option<Image> {
        let data = self.data();
        if let Some(n) = data.buildings.iter().position(|b| b.object.name == name) {
            return Some(Image::House(BuildingId(n as u16), self.color(self.subject())));
        }
        let icons = data.wares.iter().map(|w| &w.object).chain(data.workers.iter().map(|w| &w.object));
        if let Some(icon) = icons.filter(|o| o.name == name).find_map(|o| o.icon.clone()) {
            return Some(Image::file(icon));
        }
        data.immovables.iter().position(|i| i.object.name == name).map(|n| Image::Thing(n as u32))
    }

    /// The field for the name of a ship or a warehouse; who cannot change it only reads it.
    pub fn name_field(&self, id: Id, name: &str) -> Node {
        let written = self.typing.filter(|t| t.name.is_some_and(|n| n.0 == id));
        let kind = Kind::Field { text: written.map_or(name, |t| &t.text).to_owned(), on: written.is_some() };
        Node::new(kind).least(200.0, 24.0).wide().act_if(self.rules(self.state.owner(id)), Act::Write(id))
    }

    pub fn item_icon(&self, item: Item) -> Image {
        Image::file(self.item(item).icon.clone().unwrap_or_default())
    }

    pub fn item(&self, item: Item) -> &'a wusel_formats_wl::model::Object {
        match item {
            Item::Ware(w) => &self.data().wares[w.index()].object,
            Item::Worker(w) => &self.data().workers[w.index()].object,
        }
    }

    /// Wares with their numbers, side by side.
    pub fn wares(&self, all: &Wares) -> Node {
        let one = |(w, n): &(WareId, u32)| row(2.0, vec![text(format!("{n}×")).plain().center(), picture(self.item_icon(Item::Ware(*w)))]);
        let lines = all.chunks(6).map(|c| row(8.0, c.iter().map(one).collect()));
        column(2.0, lines.collect())
    }

    /// What it is and what it costs, for the help beside the pointer.
    pub fn cost_tip(&self, name: String, heading: &str, all: &Wares) -> Node {
        let mut lines = vec![text(name)];
        if !all.is_empty() {
            lines.push(text(self.t(heading)).px(11.0));
            lines.push(self.wares(all));
        }
        column(4.0, lines)
    }

    pub fn has_tab(&self, n: usize) -> bool {
        self.window.tab == n
    }

    /// How far a building works, from the nearest ring on.
    pub fn reach(&self, kind: BuildingId) -> Vec<u32> {
        reach(self.data(), kind)
    }

    /// Everything of a tribe in the order of its windows.
    pub fn order(&self, player: u8, class: Class) -> Vec<Vec<Item>> {
        let tribe = self.state.tribe(player);
        match class {
            Class::Wares => tribe.wares.iter().map(|c| c.iter().map(|w| Item::Ware(w.ware)).collect()).collect(),
            Class::Workers => tribe.workers.iter().map(|c| c.iter().map(|w| Item::Worker(w.worker)).collect()).collect(),
        }
    }

    /// How many there are of everything in a player's warehouses, by number.
    pub fn stock(&self, player: u8, class: Class) -> Vec<u32> {
        let mut all = vec![0; if class == Class::Wares { self.data().wares.len() } else { self.data().workers.len() }];
        for (_, e) in self.state.economies(player).filter(|e| e.1.class == class) {
            all.iter_mut().zip(&e.stock).for_each(|(a, n)| *a += n);
        }
        all
    }

    pub fn houses(&self, player: u8) -> impl Iterator<Item = (Id, &'a wusel_wl::building::Building)> {
        self.state.things().filter(move |t| t.1.owner == player).filter_map(|(id, t)| match &t.what {
            What::Building(b) => Some((id, &**b)),
            _ => None,
        })
    }

    pub fn soldier_kind(&self, player: u8) -> WorkerId {
        self.state.tribe(player).soldier
    }

    /// The button with an arrow that shows a place on the land.
    pub fn goto(&self, p: Pt, tip: &str) -> Node {
        button(Image::file("images/wui/menus/goto.png")).act(Act::GoTo(p)).tip(self.t(tip))
    }

    /// Opens a window from a menu.
    pub fn entry(&self, image: &str, name: String, act: Act) -> Node {
        let icon = picture(Image::file(image)).center();
        let line = row(8.0, vec![row(0.0, vec![icon]).least(32.0, 32.0).center(), text(name).center()]);
        Node::new(crate::node::Kind::Entry { on: false }).with(vec![line]).wide().act(act)
    }

    pub fn paragraph(&self, words: &str, width: f32) -> Node {
        wrapped(crate::pages::plain(words), width)
    }

    /// What a script wrote, in the language of whoever reads it.
    pub fn spoken(&self, text: &str) -> String {
        script::words::spoken(text, self)
    }

    pub fn open(&self, topic: Topic) -> Act {
        Act::Then(Box::new(Act::Open(topic)))
    }
}

impl Words for Ask<'_> {
    fn text(&self, _: &str, context: &str, english: &str) -> String {
        if context.is_empty() { self.t(english) } else { self.texts.in_context(context, english) }
    }

    fn count(&self, _: &str, _: &str, one: &str, many: &str, n: u32) -> String {
        self.texts.count(one, many, n)
    }

    fn player(&self, number: u8) -> String {
        self.name(number)
    }

    fn key(&self, name: &str) -> String {
        self.keys.shown(name, &self.keys.bindings(self.options.pad, self.options.quick_orders, false))
    }

    fn thing(&self, class: &str, name: &str) -> String {
        script::thing_name(self.data(), class, name).unwrap_or(name).to_owned()
    }
}

/// See [`Ask::reach`].
pub fn reach(data: &Data, kind: BuildingId) -> Vec<u32> {
    data.reach(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_in_texts() {
        assert_eq!(fill("%u soldiers", &["3"]), "3 soldiers");
        assert_eq!(fill("%1$s (%2$s)", &["a", "b"]), "a (b)");
        assert_eq!(fill("%2% of %1%", &["a", "b"]), "b of a");
        assert_eq!(fill("%s: %u %%", &["a", "5"]), "a: 5 %");
        assert_eq!(fill("%1$s (%2$s)", &["a"]), "a ()");
        assert_eq!(fill("100%", &[]), "100");
    }

    #[test]
    fn time() {
        assert_eq!(clock(3_723_000), "1:02:03");
    }
}

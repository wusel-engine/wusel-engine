// SPDX-License-Identifier: GPL-3.0-or-later

//! What the windows ask before something that cannot be taken back: a page of its own on top of the one with the button.
//! It closes when there is nothing to ask about any more.

use super::answers::Answers;
use super::names::Word;
use super::orders;
use super::pages::{line, paragraphs, press};
use super::{point, pt};
use wusel_formats_s2::content::io;
use wusel_formats_wl::model::BuildingId;
use wusel_ui_s2::game::{Extra, Line, Order, Page, Point};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::look::Pic;
use wusel_wl::Id;
use wusel_wl::building::Use;
use wusel_wl::ship::Phase;

// Which question, in `Extra::kind`.
/// `at`: the building.
pub const DISMANTLE: u16 = Extra::QUESTION;
/// `number`: what it becomes.
pub const ENHANCE: u16 = Extra::QUESTION + 1;
/// A ship, see [`orders::about`].
pub const SINK: u16 = Extra::QUESTION + 2;
/// The end of its expedition.
pub const HOME: u16 = Extra::QUESTION + 3;
/// The words are in [`super::Memo::load`].
pub const LOAD: u16 = Extra::QUESTION + 4;
/// To give up the match.
pub const RESIGN: u16 = Extra::QUESTION + 5;
/// Another name for a ship, or for the store or market at `at`.
pub const NAME_SHIP: u16 = Extra::QUESTION + 6;
pub const NAME_HOUSE: u16 = Extra::QUESTION + 7;
/// `number`: an agreement with another player.
pub const END_TRADE: u16 = Extra::QUESTION + 8;

/// Whether letters go into it.
pub fn is_written(kind: u16) -> bool {
    matches!(kind, NAME_SHIP | NAME_HOUSE)
}

impl Answers<'_> {
    /// A question, or `None` if the match has gone on without an answer.
    pub(super) fn question(&self, of: Extra) -> Option<Page> {
        if of.kind == LOAD {
            let [question, about, keys] = self.memo.load.as_ref()?;
            let mut lines = vec![line(Pic::io(io::LOAD), question, "")];
            lines.extend([about, keys].into_iter().flat_map(|t| paragraphs(t)));
            lines.push(self.yes_or_no(orders::note(orders::LOAD, Point::default(), 0, 0)));
            return Some(Page { title: self.book.look.texts.game(129).into(), lines });
        }
        if !self.rules {
            return None;
        }
        match of.kind {
            DISMANTLE => self.dismantles(of.at),
            ENHANCE => self.enhances(of.at, BuildingId(of.number as u16)),
            RESIGN => Some(self.resigns()),
            NAME_SHIP => self.names_ship(orders::meant(of.number, of.at)),
            NAME_HOUSE => self.names_house(of.at),
            END_TRADE => self.ends_trade(of),
            SINK | HOME => self.leaves(of.kind, orders::meant(of.number, of.at)),
            _ => None,
        }
    }

    /// The last line. Yes closes the question, too.
    pub(super) fn yes_or_no(&self, yes: Act) -> Line {
        let text = |n: usize| self.book.look.texts.game(n);
        Line { presses: vec![press(io::YES, text(216), false, Act::All(vec![Act::Close, yes])), press(io::NO, text(217), false, Act::Close)], ..Line::default() }
    }

    fn own_house(&self, at: Point) -> Option<Id> {
        orders::house_at(self.a.state, pt(at)).filter(|id| self.a.state.owner(*id) == self.me)
    }

    /// Whether the wares inside are saved, if there are any.
    fn keeps(&self, id: Id) -> Option<Line> {
        let b = self.a.state.as_building(id)?;
        if b.site().is_some() || (b.warehouse().is_none() && b.queues.iter().all(|q| q.filled() == 0)) {
            return None;
        }
        let keep = self.memo.keeps(b.at);
        let turn = press(io::STOCK, self.word(Word::KeepWares), keep, orders::note(orders::KEEP, point(b.at), 0, i32::from(!keep)));
        let words = self.word(if keep { Word::KeptWares } else { Word::LostWares });
        Some(Line { name: self.word(Word::KeepWares), words, presses: vec![turn], ..Line::default() })
    }

    fn resigns(&self) -> Page {
        let mut lines = paragraphs(&self.word(Word::AskResign));
        lines.push(self.yes_or_no(orders::act(orders::RESIGN, Point::default(), 0, 0)));
        Page { title: self.word(Word::Resign), lines }
    }

    fn names_ship(&self, ship: Id) -> Option<Page> {
        let s = self.a.state.as_ship(ship).filter(|_| self.a.state.owner(ship) == self.me)?;
        let (what, value) = orders::who(ship);
        Some(self.names(&s.name, Order { kind: orders::NAME_SHIP, what, value, ..Order::default() }))
    }

    fn names_house(&self, at: Point) -> Option<Page> {
        let id = self.own_house(at)?;
        let b = self.a.state.as_building(id).filter(|b| b.warehouse().is_some() || b.market().is_some())?;
        let order = Order { kind: orders::NAME_HOUSE, at: point(b.at), ..Order::default() };
        Some(self.names(self.a.state.warehouse_name(id), order))
    }

    fn names(&self, now: &str, order: Order) -> Page {
        let rename = self.word(Word::Rename);
        Page { title: now.into(), lines: vec![Line { name: rename, words: now.into(), write: Some(order), ..Line::default() }] }
    }

    fn dismantles(&self, at: Point) -> Option<Page> {
        let id = self.own_house(at).filter(|id| self.a.state.may_dismantle(*id))?;
        let kind = self.a.state.as_building(id)?.meant();
        let mut lines = vec![line(self.icon(kind), self.word(Word::TakeDown), "")];
        lines.extend(paragraphs(&self.word(Word::AskTakeDown)));
        lines.extend(self.keeps(id));
        lines.push(self.yes_or_no(orders::act(orders::DISMANTLE, at, 0, 0)));
        Some(Page { title: self.house_name(kind), lines })
    }

    fn enhances(&self, at: Point, into: BuildingId) -> Option<Page> {
        let state = self.a.state;
        let id = self.own_house(at)?;
        let b = state.as_building(id).filter(|b| !matches!(b.part, Use::Dismantling(_)))?;
        let kind = b.meant();
        state.data.buildings[kind.index()].enhancement.as_ref().filter(|e| e.building == into)?;
        let mut lines = vec![line(self.icon(into), self.word(Word::Enhance).replace("{}", &self.house_name(into)), "")];
        // (a site only becomes another one)
        let words = if b.site().is_some() { Word::AskOtherSite } else { Word::AskEnhance };
        lines.extend(paragraphs(&self.word(words)));
        lines.extend(self.keeps(id));
        lines.push(self.yes_or_no(orders::act(orders::ENHANCE, at, into.0.into(), 0)));
        Some(Page { title: self.house_name(kind), lines })
    }

    fn leaves(&self, kind: u16, ship: Id) -> Option<Page> {
        let state = self.a.state;
        let s = state.as_ship(ship).filter(|_| state.owner(ship) == self.me)?;
        let (may, pic, name, words, order) = match kind {
            SINK => (!matches!(s.phase, Phase::Doomed | Phase::Sinking | Phase::Landing), io::DEMOLISH, Word::GiveUp, Word::AskSink, orders::SINK),
            _ => (matches!(s.phase, Phase::Waiting | Phase::Scouting | Phase::SpaceFound), io::HOME, Word::Home, Word::AskHome, orders::HOME),
        };
        let (what, value) = orders::who(ship);
        let mut lines = vec![line(Pic::io(pic), self.word(name), "")];
        lines.extend(paragraphs(&self.word(words)));
        lines.push(self.yes_or_no(orders::act(order, Point::default(), what, value)));
        may.then(|| Page { title: s.name.clone(), lines })
    }
}

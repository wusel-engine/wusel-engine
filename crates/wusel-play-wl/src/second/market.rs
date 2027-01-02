// SPDX-License-Identifier: GPL-3.0-or-later

//! Trade with other players, as the windows of Settlers II show it: everything that somebody has offered or agreed on,
//! one of these trades, and an offer that is being written.
//!
//! Anybody can be sent an offer. It can be accepted at a market from which people can walk to the other one.

use super::answers::Answers;
use super::names::Word;
use super::pages::{OFFER, TRADE, TRADES, headline, if_so, line, open, paragraphs, press};
use super::{orders, point, pt, questions};
use crate::act::Draft;
use crate::pages::trades_here;
use wusel_formats_s2::content::io;
use wusel_formats_wl::model::{Item, WareId};
use wusel_s2::geometry::Pt;
use wusel_ui_s2::game::{Action, Extra, Line, Page, Point, Press, Tone};
use wusel_ui_s2::item::Act;
use wusel_ui_s2::look::Pic;
use wusel_ui_s2::window::Window;
use wusel_wl::Id;
use wusel_wl::market::{MOST, Trade};
use wusel_wl::state::Class;

/// What is still wrong with an offer. (No good is ever on both sides of it.)
fn fault(d: &Draft) -> Option<Word> {
    let sum = |all: &[(WareId, u32)]| all.iter().map(|x| x.1).sum::<u32>();
    match (sum(&d.gives), sum(&d.wants)) {
        (0, _) | (_, 0) => Some(Word::BothSides),
        (g, w) if g > MOST || w > MOST => Some(Word::TooMany),
        _ => None,
    }
}

/// How much of a ware is given (more than nothing) or wanted (less).
fn amount(d: &Draft, ware: WareId) -> i32 {
    let of = |all: &[(WareId, u32)]| all.iter().find(|x| x.0 == ware).map_or(0, |x| x.1 as i32);
    of(&d.gives) - of(&d.wants)
}

/// The next number for the button with more. (One by one back: so every number can be had.)
fn more(n: u32) -> u32 {
    (n + if n >= 20 { 5 } else { 1 }).min(MOST)
}

fn times(n: Option<u32>) -> String {
    n.map_or_else(|| "∞".to_string(), |n| n.to_string())
}

impl Answers<'_> {
    fn markets(&self, player: u8) -> Vec<(Id, Pt)> {
        self.ask().houses(player).filter(|h| h.1.market().is_some()).map(|(id, b)| (id, b.at)).collect()
    }

    /// Goods in a few words.
    fn goods(&self, all: &[(WareId, u32)]) -> String {
        all.iter().map(|(w, n)| format!("{n} {}", self.item_name(Item::Ware(*w)))).collect::<Vec<_>>().join(", ")
    }

    /// One trade in a list.
    fn in_short(&self, t: &Trade, side: usize, tone: Tone) -> Line {
        let pic = t.gives[1 - side].first().map_or(Pic::io(io::STOCK), |g| self.pic(Item::Ware(g.0)));
        let words = format!("{} → {}", self.goods(&t.gives[side]), self.goods(&t.gives[1 - side]));
        let name = self.ask().name(t.players[1 - side]);
        let see = press(io::OBSERVE, name.clone(), false, open(TRADE, t.id, Point::default()));
        Line { tone, presses: vec![see], ..line(pic, name, words) }
    }

    /// What was offered and agreed on, at one of the markets or at all of them.
    fn trades(&self, player: u8, at: Option<Id>) -> Vec<Line> {
        let all = self.a.state.trades();
        let here = |t: &Trade, side: usize| at.is_none() || t.markets[side] == at;
        let mut lines = Vec::new();
        let mut part = |word: Word, some: Vec<Line>| {
            if !some.is_empty() {
                lines.push(headline(self.word(word)));
                lines.extend(some);
            }
        };
        // (an offer that came belongs to no market yet)
        part(Word::OffersCame, all.iter().filter(|t| !t.runs && t.players[1] == player).map(|t| self.in_short(t, 1, Tone::Good)).collect());
        part(Word::OffersSent, all.iter().filter(|t| !t.runs && t.players[0] == player && here(t, 0)).map(|t| self.in_short(t, 0, Tone::Usual)).collect());
        let runs = all.iter().filter(|t| t.runs).filter_map(|t| Some((t, t.side(player)?))).filter(|(t, side)| here(t, *side));
        let tone = |t: &Trade| if t.sides.iter().any(|s| s.paused) { Tone::Middle } else { Tone::Usual };
        part(Word::Agreed, runs.map(|(t, side)| self.in_short(t, side, tone(t))).collect());
        lines
    }

    pub(super) fn all_trades(&self, player: u8) -> Page {
        let mut lines = self.trades(player, None);
        let markets = self.markets(player);
        if !markets.is_empty() {
            lines.push(headline(self.word(Word::NewOffer)));
        }
        lines.extend(markets.into_iter().filter_map(|m| self.begin_offer(m.0)));
        Page { title: self.word(Word::Trade), lines }
    }

    /// The way to an offer that goes out from this market.
    fn begin_offer(&self, market: Id) -> Option<Line> {
        let state = self.a.state;
        let b = state.as_building(market)?;
        let may = self.rules && !orders::partners(state, self.me).is_empty();
        let write = press(io::NOTE, self.word(Word::NewOffer), false, if_so(may, || open(OFFER, 0, point(b.at))));
        Some(Line { presses: vec![write], ..line(self.icon(b.kind), state.warehouse_name(market), self.word(Word::NewOffer)) })
    }

    /// The page in the window of a market.
    pub(super) fn at_market(&self, id: Id) -> Option<Page> {
        self.a.state.as_market(id)?;
        let mut lines: Vec<Line> = self.begin_offer(id).into_iter().collect();
        lines.extend(self.trades(self.a.state.owner(id), Some(id)));
        Some(Page { title: self.word(Word::Trade), lines })
    }

    /// The way to all trades from elsewhere, for whoever can have some.
    pub(super) fn to_trades(&self, player: u8) -> Option<Line> {
        let all = self.a.state.trades();
        let came = all.iter().filter(|t| !t.runs && t.players[1] == player).count();
        if all.iter().all(|t| t.side(player).is_none()) && !trades_here(&self.ask(), player) {
            return None;
        }
        let words = if came > 0 { format!("{}: {came}", self.word(Word::OffersCame)) } else { String::new() };
        let see = press(io::OBSERVE, self.word(Word::Trade), false, open(TRADES, 0, Point::default()));
        let tone = if came > 0 { Tone::Good } else { Tone::Usual };
        Some(Line { tone, presses: vec![see], ..line(Pic::io(io::STOCK), self.word(Word::Trade), words) })
    }

    /// How many times, as the player has chosen it for an offer or for more of a trade.
    fn how_often(&self, word: Word, mut presses: Vec<Press>) -> Line {
        let d = &self.memo.draft;
        let set = |n: u32| orders::note(orders::DRAFT_TIMES, Point::default(), 0, n as i32);
        let may = self.rules && !d.endless;
        presses.insert(0, press(io::NEXT, self.word(Word::NoEnd), d.endless, if_so(self.rules, || set(0))));
        Line {
            count: Some((times(d.batches()), if_so(may && d.count > 1, || set(d.count - 1)), if_so(may && d.count < MOST, || set(more(d.count))))),
            presses,
            ..line(Pic::io(io::NEXT), self.word(word), "")
        }
    }

    /// An offer that is being written, from the market at a place.
    pub(super) fn offer(&self, player: u8, at: Point) -> Option<Page> {
        let state = self.a.state;
        let market = orders::house_at(state, pt(at)).filter(|id| state.owner(*id) == player && state.as_market(*id).is_some())?;
        let (ask, d) = (self.ask(), &self.memo.draft);
        let all = orders::partners(state, player);
        let to = orders::partner(state, player, self.memo)?;
        let place = all.iter().position(|p| *p == to)?;
        let other = |by: usize| if_so(self.rules && all.len() > 1, || orders::note(orders::DRAFT_TO, Point::default(), all[(place + by) % all.len()].into(), 0));
        let partner = self.word(Word::Partner);
        let turn = vec![press(io::PREVIOUS, partner.clone(), false, other(all.len() - 1)), press(io::NEXT, partner.clone(), false, other(1))];
        let wrong = fault(d);
        let send = press(io::YES, self.word(Word::NewOffer), false, if_so(self.rules && wrong.is_none(), || orders::act(orders::OFFER, at, 0, 0)));
        let list = |word: Word, all: &[(WareId, u32)]| Line { name: self.word(word), words: if all.is_empty() { "–".into() } else { self.goods(all) }, ..Line::default() };
        let (words, tone) = wrong.map_or_else(|| (String::new(), Tone::Usual), |w| (self.word(w), Tone::Middle));
        let mut lines = vec![
            Line { presses: turn, ..line(Pic::io(io::STOCK), ask.name(to), partner) },
            self.how_often(Word::HowOften, Vec::new()),
            list(Word::YouGive, &d.gives),
            list(Word::YouGet, &d.wants),
            Line { tone, presses: vec![send], ..line(Pic::io(io::NOTE), self.word(Word::NewOffer), words) },
            headline(self.word(Word::EachTime)),
        ];
        // (only what both of them know)
        let theirs: Vec<Item> = ask.order(to, Class::Wares).into_iter().flatten().collect();
        for item in ask.order(player, Class::Wares).into_iter().flatten().filter(|i| theirs.contains(i)) {
            if let Item::Ware(w) = item {
                lines.push(self.offered(w, amount(d, w)));
            }
        }
        Some(Page { title: state.warehouse_name(market).into(), lines })
    }

    /// One good in it.
    fn offered(&self, ware: WareId, now: i32) -> Line {
        let item = Item::Ware(ware);
        let set = |n: i32| orders::note(orders::DRAFT_WARE, Point::default(), ware.0.into(), n);
        let (n, sign) = (now.unsigned_abs(), if now < 0 { -1 } else { 1 });
        let (gives, wants) = (now > 0, now < 0);
        // (once more: not at all)
        let side = |pic: usize, word: Word, on: bool, sign: i32| press(pic, self.word(word), on, if_so(self.rules, || set(if on { 0 } else { sign * n.max(1) as i32 })));
        let words = if gives { self.word(Word::YouGive) } else if wants { self.word(Word::YouGet) } else { String::new() };
        Line {
            tone: if gives { Tone::Middle } else if wants { Tone::Good } else { Tone::Usual },
            count: Some((n.to_string(), if_so(self.rules && n > 0, || set(sign * (n as i32 - 1))), if_so(self.rules && n < MOST, || set(sign * more(n) as i32)))),
            presses: vec![side(io::UP, Word::YouGive, gives, 1), side(io::DOWN, Word::YouGet, wants, -1)],
            ..line(self.pic(item), self.item_name(item), words)
        }
    }

    /// One trade: what it is about, and what can be done with it.
    pub(super) fn trade(&self, player: u8, id: u32) -> Option<Page> {
        let state = self.a.state;
        let t = state.trade(id)?;
        let side = t.side(player)?;
        let (own, other) = (t.sides[side], t.sides[1 - side]);
        let partner = self.ask().name(t.players[1 - side]);
        let paused = |name: String| self.word(Word::Paused).replace("{}", &name);
        let (words, tone) = match (t.runs, own.paused, other.paused) {
            (false, ..) => (self.word(if side == 1 { Word::OffersCame } else { Word::OffersSent }), Tone::Good),
            (true, false, false) => (self.word(Word::Agreed), Tone::Usual),
            (true, true, false) => (paused(self.ask().name(player)), Tone::Middle),
            (true, false, true) => (paused(partner.clone()), Tone::Middle),
            (true, true, true) => (paused(format!("{}, {partner}", self.ask().name(player))), Tone::Middle),
        };
        let often = if t.runs { format!("{}/{}", own.done, times(t.batches)) } else { times(t.batches) };
        let mut lines = vec![Line { tone, ..line(Pic::io(io::STOCK), partner.clone(), words) }, line(Pic::io(io::NEXT), self.word(Word::HowOften), often)];
        let deal = |what: i32| orders::act(orders::DEAL, Point::default(), id, what);
        if let Some((m, b)) = t.markets[side].and_then(|m| Some((m, state.as_building(m)?))) {
            let name = state.warehouse_name(m);
            let goto = press(io::GO_TO_PLACE, name, false, Act::Game(Action::GoTo(point(b.at))));
            let see = press(io::OBSERVE, name, false, Act::Open(Window::House(point(b.at))));
            lines.push(Line { presses: vec![goto, see], ..line(self.icon(b.kind), name, "") });
        }
        if t.runs {
            let (pic, word, what) = if own.paused { (io::YES, Word::Resume, orders::RESUME) } else { (io::NO, Word::Pause, orders::PAUSE) };
            let pause = press(pic, self.word(word), own.paused, if_so(self.rules, || deal(what)));
            let end = press(io::DEMOLISH, self.word(Word::EndTrade), false, if_so(self.rules, || open(questions::END_TRADE, id, Point::default())));
            lines.push(Line { presses: vec![pause, end], ..line(Pic::io(io::NOTE), self.word(word), "") });
        } else if side == 0 {
            let back = press(io::NO, self.word(Word::Retract), false, if_so(self.rules, || deal(orders::RETRACT)));
            lines.push(Line { presses: vec![back], ..line(Pic::io(io::NOTE), self.word(Word::Retract), "") });
        } else {
            lines.extend(self.to_accept(player, t));
            let no = press(io::NO, self.word(Word::Reject), false, if_so(self.rules, || deal(orders::REJECT)));
            lines.push(Line { presses: vec![no], ..line(Pic::io(io::NOTE), self.word(Word::Reject), "") });
        }
        lines.push(headline(self.word(Word::YouGive)));
        lines.extend(self.gathered(t, side));
        lines.push(headline(self.word(Word::YouGet)));
        lines.extend(t.gives[1 - side].iter().map(|(w, n)| line(self.pic(Item::Ware(*w)), self.item_name(Item::Ware(*w)), n.to_string())));
        if t.runs {
            lines.extend(self.longer(t, player));
        }
        if t.runs || side == 0 {
            lines.extend(self.elsewhere(player, t, side));
        }
        Some(Page { title: self.word(Word::Trade), lines })
    }

    /// The markets at which an offer can be accepted, the nearest one first.
    fn to_accept(&self, player: u8, t: &Trade) -> Vec<Line> {
        let state = self.a.state;
        let from = t.markets[0].and_then(|m| Some((m, state.as_building(m)?.at)));
        let mut all: Vec<(u32, Id, Pt)> = from.map_or_else(Vec::new, |(there, at)| {
            self.markets(player).into_iter().filter(|m| self.minis.can_trade(state, m.0, there)).map(|m| (state.ground.size.distance(m.1, at), m.0, m.1)).collect()
        });
        if all.is_empty() {
            return paragraphs(&self.word(Word::NoMarket));
        }
        all.sort_by_key(|m| m.0);
        let one = |(_, m, at): (u32, Id, Pt)| {
            let yes = press(io::YES, self.word(Word::AcceptAt), false, if_so(self.rules, || orders::act(orders::ACCEPT, point(at), t.id, 0)));
            let kind = state.as_building(m).map_or(Pic::io(io::STOCK), |b| self.icon(b.kind));
            Line { tone: Tone::Good, presses: vec![yes], ..line(kind, state.warehouse_name(m), self.word(Word::AcceptAt)) }
        };
        all.into_iter().map(one).collect()
    }

    /// What goes to the other one each time, and how much of it waits at the market already, with the people who carry it.
    fn gathered(&self, t: &Trade, side: usize) -> Vec<Line> {
        let here = t.markets[side].and_then(|m| self.a.state.as_building(m)).filter(|_| t.runs);
        let Some(b) = here else {
            return t.gives[side].iter().map(|(w, n)| line(self.pic(Item::Ware(*w)), self.item_name(Item::Ware(*w)), n.to_string())).collect();
        };
        // (only while it rests somebody can want less)
        let may = self.rules && t.sides[side].paused;
        let one = |q: &wusel_wl::building::Queue| {
            let set = |n: u32| orders::act(orders::SHARE, orders::spot(q.item), t.id, n as i32);
            let less = if_so(may && q.wanted > 0, || set(q.wanted - 1));
            let more = if_so(may && q.wanted < q.size, || set(q.wanted + 1));
            Line {
                tone: if q.filled() < q.size { Tone::Middle } else { Tone::Good },
                count: Some((format!("{}/{}", q.filled(), q.wanted), less, more)),
                ..line(self.pic(q.item), self.item_name(q.item), q.size.to_string())
            }
        };
        b.queues.iter().filter(|q| q.trade == Some(t.id)).map(one).collect()
    }

    /// What both have said about going on longer.
    fn longer(&self, t: &Trade, player: u8) -> Vec<Line> {
        if t.batches.is_none() {
            return Vec::new();
        }
        let more = |which: u16, n: Option<u32>| if_so(self.rules, || orders::act(orders::LONGER, Point { x: which, y: 0 }, t.id, n.unwrap_or(0) as i32));
        let ask = press(io::YES, self.word(Word::Longer), false, more(orders::PROPOSE, self.memo.draft.batches()));
        let mut lines = vec![headline(self.word(Word::Longer)), self.how_often(Word::HowOften, vec![ask])];
        for e in self.a.state.trade_extensions().iter().filter(|e| e.trade == t.id) {
            let presses = if e.player == player {
                vec![press(io::NO, self.word(Word::Retract), false, more(orders::TAKE_BACK, e.batches))]
            } else {
                vec![
                    press(io::YES, self.word(Word::Accept), false, more(orders::AGREE, e.batches)),
                    press(io::NO, self.word(Word::Reject), false, more(orders::REFUSE, e.batches)),
                ]
            };
            let words = format!("{}: +{}", self.word(Word::Longer), times(e.batches));
            lines.push(Line { tone: Tone::Good, presses, ..line(Pic::io(io::NOTE), self.ask().name(e.player), words) });
        }
        lines
    }

    /// The player's other markets, which could take it over.
    fn elsewhere(&self, player: u8, t: &Trade, side: usize) -> Vec<Line> {
        let state = self.a.state;
        let others = self.markets(player).into_iter().filter(|m| t.markets[side] != Some(m.0));
        let one = |(m, at): (Id, Pt)| {
            let kind = state.as_building(m).map_or(Pic::io(io::STOCK), |b| self.icon(b.kind));
            let take = press(io::NEXT, self.word(Word::MoveHere), false, if_so(self.rules, || orders::act(orders::MOVE, point(at), t.id, 0)));
            Line { presses: vec![take], ..line(kind, state.warehouse_name(m), self.word(Word::MoveHere)) }
        };
        others.map(one).collect()
    }

    /// The question before an agreement ends.
    pub(super) fn ends_trade(&self, of: Extra) -> Option<Page> {
        let t = self.a.state.trade(of.number).filter(|t| t.runs)?;
        let side = t.side(self.me)?;
        let mut lines = vec![self.in_short(t, side, Tone::Usual)];
        lines[0].presses.clear();
        lines.extend(paragraphs(&self.word(Word::AskEndTrade)));
        lines.push(self.yes_or_no(orders::act(orders::DEAL, Point::default(), t.id, orders::CANCEL)));
        Some(Page { title: self.word(Word::EndTrade), lines })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_that_can_be_sent() {
        let (wood, iron) = (WareId(1), WareId(2));
        let mut d = Draft::default();
        assert_eq!(fault(&d), Some(Word::BothSides));
        d.gives = vec![(wood, 3)];
        assert_eq!(fault(&d), Some(Word::BothSides));
        d.wants = vec![(iron, 100)];
        assert_eq!((fault(&d), amount(&d, wood), amount(&d, iron), amount(&d, WareId(3))), (None, 3, -100, 0));
        d.wants.push((WareId(3), 1));
        assert_eq!(fault(&d), Some(Word::TooMany));
    }

    #[test]
    fn numbers_end_at_the_most() {
        let mut n = 0;
        for _ in 0..200 {
            n = more(n);
        }
        assert_eq!((more(0), more(19), more(20), n), (1, 20, 25, MOST));
        assert_eq!((times(None), times(Some(7))), ("∞".to_string(), "7".to_string()));
    }
}

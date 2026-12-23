// Copyright (C) 2006-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Trade between players.
//!
//! Two markets agree on batches: so many wares from here, so many from
//! there. Each side collects its own share and as many carriers. When both
//! are ready the carriers of both set out at once, bring their wares to the
//! other market and walk home again.

use crate::arena::Id;
use crate::bob::{Force, Signal, Task};
use crate::building::Use;
use crate::economy::Purpose;
use crate::ground::{Dir, Pt, Steps, Wish, caps};
use crate::immovable::NO_ANIMATION;
use crate::player::News;
use crate::state::{Class, State};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingId, BuildingKind, Item, WareId};

/// In a batch and in all, and batches of one trade.
pub const MOST: u32 = 100;
/// No building has more queues.
const QUEUES: usize = 250;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Market {
    /// Its place in the tribe's list, and a number if the list was used up.
    pub(crate) name: (u16, u16),
    pub(crate) own_name: String,
    request: Option<Id>,
    /// Brings to the flag what came from others.
    pub carrier: Option<Id>,
    /// Wares at the flag that it shall fetch.
    fetch: u32,
    /// Wares that it shall bring to the flag.
    out: Vec<WareId>,
}

impl Market {
    pub(crate) fn request(&self) -> Option<Id> {
        self.request
    }

    pub(crate) fn out(&self) -> &[WareId] {
        &self.out
    }
}

/// One market's part in a trade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename = "TradeSide")]
pub struct Side {
    /// Batches that arrived.
    pub done: u32,
    /// Wares of the present batch that came in here.
    pub came: u32,
    pub paused: bool,
}

/// An offer, or an agreement once somebody accepted it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trade {
    pub id: u32,
    /// Who offered it, and to whom.
    pub players: [u8; 2],
    pub markets: [Option<Id>; 2],
    /// What each of the two gives in a batch, sorted.
    pub gives: [Vec<(WareId, u32)>; 2],
    /// `None`: for ever.
    pub batches: Option<u32>,
    pub runs: bool,
    pub sides: [Side; 2],
}

impl Trade {
    /// Which of the two this player is.
    pub fn side(&self, player: u8) -> Option<usize> {
        self.players.iter().position(|p| *p == player)
    }

    /// Wares in a batch, and as many carriers.
    pub fn size(&self, side: usize) -> u32 {
        self.gives[side].iter().map(|g| g.1).sum()
    }

    fn fulfilled(&self) -> bool {
        self.batches.is_some_and(|b| self.sides[0].done >= b)
    }
}

/// One side would like the trade to go on longer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extension {
    pub trade: u32,
    pub player: u8,
    pub batches: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deal {
    /// With this market.
    Accept(Id),
    Reject,
    Retract,
    Cancel,
    Pause(bool),
    /// To another market of the same player.
    Move(Id),
    /// So many batches more. `None`: for ever.
    Extend(Option<u32>),
    AcceptMore(Option<u32>),
    RejectMore(Option<u32>),
    RetractMore(Option<u32>),
}

/// What players are told of trades. The other player comes along with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Told {
    Offered,
    Accepted,
    Rejected,
    Retracted,
    Cancelled,
    Complete,
    Paused,
    Resumed,
    More,
    MoreAccepted,
    MoreRejected,
    MoreRetracted,
}

/// On the way with a ware of a trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Errand {
    trade: u32,
    leg: Leg,
    /// The trade is over: it does not come back.
    last: bool,
    to: Id,
    /// The flag where it began.
    from: Pt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Leg {
    Out,
    There,
    Deliver,
    Back,
    Home,
}

impl State {
    pub fn as_market(&self, id: Id) -> Option<&Market> {
        self.as_building(id)?.market()
    }

    fn market_mut(&mut self, id: Id) -> &mut Market {
        match &mut self.building_mut(id).part {
            Use::Market(m) => m,
            _ => panic!("no market"),
        }
    }

    /// Offers and agreements, the oldest one first.
    pub fn trades(&self) -> &[Trade] {
        &self.trades
    }

    pub fn trade(&self, id: u32) -> Option<&Trade> {
        self.trades.iter().find(|t| t.id == id)
    }

    fn trade_mut(&mut self, id: u32) -> Option<&mut Trade> {
        self.trades.iter_mut().find(|t| t.id == id)
    }

    pub fn trade_extensions(&self) -> &[Extension] {
        &self.extensions
    }

    /// Everything that goes on at a market, and which side it is.
    pub fn trades_at(&self, market: Id) -> impl Iterator<Item = (&Trade, usize)> {
        self.trades.iter().filter(|t| t.runs).filter_map(move |t| Some((t, t.markets.iter().position(|m| *m == Some(market))?)))
    }

    /// Carriers can walk from one to the other.
    pub fn can_trade(&self, a: Id, b: Id) -> bool {
        let at = |m: Id| self.as_market(m).map(|_| self.flag(self.building(m).flag).at);
        let (Some(a), Some(b)) = (at(a), at(b)) else { return false };
        self.ground.path(a, b, Steps::Usual(caps::WALK), Wish::default()).is_some()
    }

    // ------------------------------------------------------------ the building

    pub(crate) fn new_market(&mut self, owner: u8) -> Market {
        Market { name: self.pick_house_name(owner), ..Default::default() }
    }

    pub(crate) fn begin_market(&mut self, id: Id) {
        self.ask_for_market_carrier(id);
        self.message_from(id, News::NewMarket(self.building(id).kind));
    }

    fn market_people(&self, kind: BuildingId) -> [Item; 2] {
        match self.data.buildings[kind.index()].kind {
            BuildingKind::Market { local_carrier, trade_carrier } => [local_carrier, trade_carrier].map(Item::Worker),
            _ => panic!("no market"),
        }
    }

    fn ask_for_market_carrier(&mut self, id: Id) {
        let kind = self.market_people(self.building(id).kind)[0];
        let r = self.create_request(id, kind, Purpose::MarketCarrier);
        self.market_mut(id).request = Some(r);
    }

    pub(crate) fn market_carrier_came(&mut self, id: Id, worker: Id) {
        let m = self.market_mut(id);
        (m.request, m.carrier) = (None, Some(worker));
        self.reset_tasks(worker);
        self.start_work(worker);
    }

    pub(crate) fn clean_market(&mut self, id: Id) {
        let owner = self.owner(id);
        let all: Vec<(u32, bool)> = self.trades.iter().filter(|t| t.markets.contains(&Some(id))).map(|t| (t.id, t.runs)).collect();
        for (t, _) in all.iter().filter(|t| t.1) {
            self.cancel_trade(*t, false, owner);
        }
        for (t, _) in all.iter().filter(|t| !t.1) {
            self.retract_trade(*t);
        }
        let m = self.market_mut(id);
        m.carrier = None;
        if let Some(r) = m.request.take() {
            self.drop_request(r);
        }
    }

    pub(crate) fn market_loses(&mut self, id: Id, worker: Id) {
        if self.market_mut(id).carrier.take_if(|c| *c == worker).is_some() {
            self.ask_for_market_carrier(id);
        }
        // (a queue with too few of them asks for others)
        for n in 0..self.building(id).queues.len() {
            if matches!(self.building(id).queues[n].item, Item::Worker(_)) {
                self.update_queue(id, n);
            }
        }
    }

    pub(crate) fn market_fetches(&mut self, id: Id) {
        self.market_mut(id).fetch += 1;
        self.wake_market(id);
    }

    fn wake_market(&mut self, id: Id) {
        if let Some(c) = self.as_market(id).and_then(|m| m.carrier) {
            self.update_work(c);
        }
    }

    /// What its own carrier does next.
    pub(crate) fn market_work(&mut self, id: Id, worker: Id) -> bool {
        let m = self.market_mut(id);
        if m.fetch > 0 {
            m.fetch -= 1;
            self.push(worker, Task::Fetch { been: false });
            return true;
        }
        let kind = if !m.out.is_empty() {
            let kind = m.out.remove(0);
            if let Some(e) = self.economy_of(id, Class::Wares) {
                self.economy_remove(e, kind.index(), 1);
            }
            kind
        } else {
            let too_much = self.building(id).queues.iter().position(|q| matches!(q.item, Item::Ware(_)) && q.filled() > q.wanted);
            let Some(n) = too_much else { return false };
            let q = &self.building(id).queues[n];
            let (Item::Ware(kind), filled) = (q.item, q.filled()) else { return false };
            self.fill_queue(id, n, filled - 1);
            kind
        };
        let ware = self.create_ware(kind);
        self.start_dropoff(worker, ware);
        true
    }

    fn market_drops(&mut self, id: Id, kind: WareId) {
        self.market_mut(id).out.push(kind);
        if let Some(e) = self.economy_of(id, Class::Wares) {
            self.economy_add(e, kind.index(), 1, None);
        }
    }

    // ------------------------------------------------------------ offers

    /// The number of the offer.
    pub fn offer_trade(&mut self, market: Id, to: u8, gives: &[(WareId, u32)], wants: &[(WareId, u32)], batches: Option<u32>) -> Option<u32> {
        self.as_market(market)?;
        let from = self.owner(market);
        let there = self.players.get(usize::from(to)).is_some_and(|p| p.plays) && to != 0;
        if !there || from == to || batches.is_some_and(|b| b == 0 || b > MOST) {
            return None;
        }
        let sorted = |all: &[(WareId, u32)]| {
            let mut out: Vec<(WareId, u32)> = all.to_vec();
            out.sort_unstable();
            let once = out.windows(2).all(|w| w[0].0 != w[1].0);
            let fits = out.iter().all(|(w, n)| w.index() < self.data.wares.len() && (1..=MOST).contains(n));
            (once && fits && !out.is_empty() && out.iter().map(|w| w.1).sum::<u32>() <= MOST).then_some(out)
        };
        let gives = [sorted(gives)?, sorted(wants)?];
        self.last_trade += 1;
        let id = self.last_trade;
        self.trades.push(Trade { id, players: [from, to], markets: [Some(market), None], gives, batches, runs: false, sides: Default::default() });
        self.tell_trade(to, Told::Offered, from, None);
        Some(id)
    }

    /// Of a trade at one's own market, if it has one.
    fn tell_trade(&mut self, player: u8, told: Told, other: u8, market: Option<Id>) {
        let market = market.filter(|m| self.as_market(*m).is_some());
        let at = market.map(|m| self.building(m).at);
        let name = market.map_or_else(String::new, |m| self.warehouse_name(m).to_owned());
        self.tell(player, News::Trade { told, other, market: name }, at);
    }

    /// `false`: that was not possible.
    pub fn deal(&mut self, player: u8, id: u32, deal: Deal) -> bool {
        let Some(t) = self.trade(id) else { return false };
        let Some(side) = t.side(player) else { return false };
        let runs = t.runs;
        let my_market = |s: &State, m: Id| s.owner(m) == player && s.as_market(m).is_some();
        match deal {
            Deal::Accept(market) => side == 1 && my_market(self, market) && self.accept_trade(id, market),
            Deal::Reject if side == 1 && !runs => self.reject_trade(id),
            Deal::Retract if side == 0 && !runs => self.retract_trade(id),
            Deal::Cancel if runs => self.cancel_trade(id, false, player),
            Deal::Pause(on) if runs => self.pause_trade(id, side, on),
            Deal::Move(market) => my_market(self, market) && self.move_trade(id, side, market),
            Deal::Extend(more) if runs => self.ask_for_more(player, id, more),
            Deal::AcceptMore(more) | Deal::RejectMore(more) => self.answer_more(player, id, more, matches!(deal, Deal::AcceptMore(_))),
            Deal::RetractMore(more) => self.retract_more(player, id, more),
            _ => false,
        }
    }

    pub(crate) fn accept_trade(&mut self, id: u32, market: Id) -> bool {
        let Some(i) = self.trades.iter().position(|t| t.id == id && !t.runs) else { return false };
        let Some(first) = self.trades[i].markets[0].filter(|m| self.as_market(*m).is_some()) else {
            self.trades.remove(i);
            return false;
        };
        let full = |s: &State, m: Id, side: usize| s.building(m).queues.len() + s.trades[i].gives[side].len() + 1 > QUEUES;
        if full(self, first, 0) || full(self, market, 1) {
            return false;
        }
        let t = &mut self.trades[i];
        (t.markets[1], t.runs) = (Some(market), true);
        let [from, to] = t.players;
        self.open_trade(id, 0);
        self.open_trade(id, 1);
        self.tell_trade(from, Told::Accepted, to, Some(first));
        true
    }

    /// The stores for one side's share.
    fn open_trade(&mut self, id: u32, side: usize) {
        let Some(t) = self.trade(id) else { return };
        let (Some(market), gives, size) = (t.markets[side], t.gives[side].clone(), t.size(side)) else { return };
        let carrier = self.market_people(self.building(market).kind)[1];
        for (item, n) in std::iter::once((carrier, size)).chain(gives.into_iter().map(|(w, n)| (Item::Ware(w), n))) {
            self.add_trade_queue(market, item, n, id);
        }
    }

    pub(crate) fn reject_trade(&mut self, id: u32) -> bool {
        let Some(i) = self.trades.iter().position(|t| t.id == id && !t.runs) else { return false };
        let t = self.trades.remove(i);
        self.tell_trade(t.players[0], Told::Rejected, t.players[1], t.markets[0]);
        true
    }

    pub(crate) fn retract_trade(&mut self, id: u32) -> bool {
        let Some(i) = self.trades.iter().position(|t| t.id == id && !t.runs) else { return false };
        let t = self.trades.remove(i);
        self.tell_trade(t.players[1], Told::Retracted, t.players[0], None);
        true
    }

    /// `by`: who ends it, and need not be told.
    pub(crate) fn cancel_trade(&mut self, id: u32, complete: bool, by: u8) -> bool {
        let Some(i) = self.trades.iter().position(|t| t.id == id) else { return false };
        let t = self.trades.remove(i);
        self.extensions.retain(|e| e.trade != id);
        for side in 0..2 {
            let Some(m) = t.markets[side].filter(|m| t.runs && self.as_market(*m).is_some()) else { continue };
            if complete || t.players[side] != by {
                self.tell_trade(t.players[side], if complete { Told::Complete } else { Told::Cancelled }, t.players[1 - side], Some(m));
            }
            self.close_trade(m, id);
        }
        true
    }

    /// Its wares and carriers go back to the others.
    fn close_trade(&mut self, market: Id, id: u32) {
        while let Some(n) = self.building(market).queues.iter().position(|q| q.trade == Some(id)) {
            let q = &mut self.building_mut(market).queues[n];
            let (item, filled, workers) = (q.item, q.filled(), std::mem::take(&mut q.workers));
            for w in workers {
                if self.has_task(w, |t| matches!(t, Task::Errand(_))) {
                    self.signal(w, Signal::Trade);
                } else {
                    self.reset_tasks(w);
                    self.start_leave(w, true);
                }
            }
            if let Item::Ware(kind) = item {
                (0..filled).for_each(|_| self.market_drops(market, kind));
            }
            self.remove_queue(market, n);
        }
        self.wake_market(market);
    }

    fn move_trade(&mut self, id: u32, side: usize, to: Id) -> bool {
        let Some(t) = self.trade(id) else { return false };
        let (Some(old), runs, more) = (t.markets[side], t.runs, t.gives[side].len() + 1) else { return false };
        if old == to || (runs && self.building(to).queues.len() + more > QUEUES) {
            return false;
        }
        if runs {
            self.close_trade(old, id);
        }
        if let Some(t) = self.trade_mut(id) {
            t.markets[side] = Some(to);
        }
        if runs {
            self.open_trade(id, side);
        }
        true
    }

    /// Goes on only with everything that belongs to a batch.
    pub fn can_resume(&self, market: Id, id: u32) -> bool {
        self.building(market).queues.iter().filter(|q| q.trade == Some(id)).all(|q| q.wanted >= q.size)
    }

    fn pause_trade(&mut self, id: u32, side: usize, on: bool) -> bool {
        let Some(t) = self.trade(id) else { return false };
        let (Some(market), players, other) = (t.markets[side], t.players, t.markets[1 - side]) else { return false };
        if t.sides[side].paused == on || (!on && !self.can_resume(market, id)) {
            return false;
        }
        if let Some(t) = self.trade_mut(id) {
            t.sides[side].paused = on;
        }
        self.tell_trade(players[1 - side], if on { Told::Paused } else { Told::Resumed }, players[side], other);
        if !on {
            self.try_batch(market);
        }
        true
    }

    /// Less than a batch needs, while the trade rests.
    pub(crate) fn want_for_trade(&mut self, player: u8, market: Id, id: u32, item: Item, wanted: u32) -> bool {
        let rests = self.trade(id).is_some_and(|t| t.side(player).is_some_and(|s| t.markets[s] == Some(market) && t.sides[s].paused));
        let Some(n) = rests.then(|| self.building(market).queues.iter().position(|q| q.trade == Some(id) && q.item == item)).flatten() else { return false };
        self.want_in_queue(market, n, wanted);
        self.wake_market(market);
        true
    }

    // ------------------------------------------------------------ longer

    pub(crate) fn ask_for_more(&mut self, player: u8, id: u32, more: Option<u32>) -> bool {
        let Some(t) = self.trade(id) else { return false };
        let Some(side) = t.side(player) else { return false };
        if t.batches.is_none() || more.is_some_and(|m| m == 0 || m > MOST) {
            return false;
        }
        let other = t.players[1 - side];
        self.extensions.push(Extension { trade: id, player, batches: more });
        self.tell_trade(other, Told::More, player, None);
        true
    }

    fn take_extension(&mut self, id: u32, player: u8, own: bool, more: Option<u32>) -> Option<Extension> {
        let i = self.extensions.iter().position(|e| e.trade == id && e.batches == more && (e.player == player) == own)?;
        Some(self.extensions.remove(i))
    }

    pub(crate) fn retract_more(&mut self, player: u8, id: u32, more: Option<u32>) -> bool {
        let Some(t) = self.trade(id) else { return false };
        let Some(side) = t.side(player) else { return false };
        let other = t.players[1 - side];
        let known = self.take_extension(id, player, true, more).is_some();
        if known {
            self.tell_trade(other, Told::MoreRetracted, player, None);
        }
        known
    }

    pub(crate) fn answer_more(&mut self, player: u8, id: u32, more: Option<u32>, yes: bool) -> bool {
        if self.trade(id).is_none_or(|t| t.side(player).is_none()) {
            return false;
        }
        let Some(e) = self.take_extension(id, player, false, more) else { return false };
        if yes && let Some(t) = self.trade_mut(id) {
            t.batches = t.batches.zip(more).map(|(b, m)| b + m);
            if t.batches.is_none() {
                self.extensions.retain(|e| e.trade != id);
            }
        }
        self.tell_trade(e.player, if yes { Told::MoreAccepted } else { Told::MoreRejected }, player, None);
        true
    }

    // ------------------------------------------------------------ batches

    fn side_ready(&self, t: &Trade, side: usize) -> bool {
        let Some(b) = t.markets[side].and_then(|m| self.as_building(m)) else { return false };
        let inside = |w: &Id| self.as_bob(*w).is_some_and(|w| w.at == b.at && matches!(w.tasks.last(), None | Some(Task::Idle(_))));
        !t.sides[side].paused
            && b.queues.iter().filter(|q| q.trade == Some(t.id)).all(|q| match q.item {
                Item::Worker(_) => q.workers.len() as u32 >= t.size(side) && q.workers.iter().all(inside),
                Item::Ware(w) => t.gives[side].iter().any(|g| g.0 == w && q.filled() >= g.1),
            })
    }

    /// Something came for this market: maybe a batch can go.
    pub(crate) fn try_batch(&mut self, market: Id) {
        let ready = self.trades_at(market).find(|(t, side)| self.side_ready(t, *side) && self.side_ready(t, 1 - side)).map(|(t, side)| (t.id, side));
        if let Some((id, side)) = ready {
            self.send_batch(id, side);
            self.send_batch(id, 1 - side);
        }
    }

    fn send_batch(&mut self, id: u32, side: usize) {
        let Some(t) = self.trade(id) else { return };
        let (Some(market), Some(to), gives) = (t.markets[side], t.markets[1 - side], t.gives[side].clone()) else { return };
        let b = self.building(market);
        let from = self.flag(b.flag).at;
        let carriers = b.queues.iter().find(|q| q.trade == Some(id) && matches!(q.item, Item::Worker(_))).map_or_else(Vec::new, |q| q.workers.clone());
        let mut next = carriers.into_iter();
        for (kind, n) in gives {
            for carrier in next.by_ref().take(n as usize) {
                let ware = self.create_ware(kind);
                self.reset_tasks(carrier);
                self.carry(carrier, ware);
                // nobody else shall ask for it
                self.set_ware_economy(ware, None);
                self.push(carrier, Task::Errand(Errand { trade: id, leg: Leg::Out, last: false, to, from }));
            }
            if let Some(q) = self.building(market).queues.iter().position(|q| q.trade == Some(id) && q.item == Item::Ware(kind)) {
                let filled = self.building(market).queues[q].filled();
                self.fill_queue(market, q, filled - n);
            }
        }
    }

    pub(crate) fn do_errand(&mut self, id: Id, errand: Errand) {
        let mut e = errand;
        e.last |= self.heard(id) == Signal::Trade;
        let mut home = self.worker(id).location.filter(|l| self.as_market(*l).is_some());
        if e.leg == Leg::Out {
            e.leg = Leg::There;
            *self.top(id) = Task::Errand(e);
            if let Some(building) = home {
                return self.push(id, Task::Leave { building, change: false });
            }
        }
        let there = self.as_market(e.to).is_some();
        if !there && matches!(e.leg, Leg::There | Leg::Deliver) {
            e.leg = Leg::Back;
        }
        if e.leg == Leg::There {
            let flag = self.flag(self.building(e.to).flag).at;
            if self.bob(id).at == flag {
                e.leg = Leg::Deliver;
                *self.top(id) = Task::Errand(e);
                return self.start_move(id, Dir::NW, true);
            }
            *self.top(id) = Task::Errand(e);
            if self.walk_to(id, flag, 5, Force::No, None) {
                return;
            }
            self.cancel_trade(e.trade, false, self.owner(id));
            self.heard(id);
            (e.leg, e.last) = (Leg::Back, true);
            home = self.worker(id).location;
        }
        if e.leg == Leg::Deliver {
            e.leg = Leg::Back;
            *self.top(id) = Task::Errand(e);
            if let Some(ware) = self.unload(id) {
                let kind = self.ware(ware).kind;
                self.remove(ware);
                self.trade_arrives(e.trade, e.to, kind);
            }
            return self.start_move(id, Dir::SE, true);
        }
        if e.leg == Leg::Back {
            e.leg = Leg::Home;
            *self.top(id) = Task::Errand(e);
            if home.is_some() && !e.last {
                return self.push(id, Task::Return { drop: true });
            }
            if !self.walk_to(id, e.from, 5, Force::No, None) {
                self.reset_tasks(id);
            }
            return;
        }
        match home.filter(|_| !e.last) {
            Some(market) => {
                self.reset_tasks(id);
                self.wait_there(id, NO_ANIMATION, -1);
                self.try_batch(market);
            }
            None => self.reset_tasks(id),
        }
    }

    fn trade_arrives(&mut self, id: u32, market: Id, kind: WareId) {
        self.market_drops(market, kind);
        self.produced(self.owner(market), kind);
        self.wake_market(market);
        let Some(t) = self.trade_mut(id) else { return };
        let Some(side) = t.markets.iter().position(|m| *m == Some(market)) else { return };
        t.sides[side].came += 1;
        let complete = (0..2).all(|s| t.sides[s].came == t.size(1 - s));
        if complete {
            for s in &mut t.sides {
                (s.done, s.came) = (s.done + 1, 0);
            }
        }
        let (giver, over) = (t.players[1 - side], complete && t.fulfilled());
        self.consumed(giver, kind);
        if over {
            self.cancel_trade(id, true, 0);
        }
    }
}

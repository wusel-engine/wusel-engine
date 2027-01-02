// SPDX-License-Identifier: GPL-3.0-or-later

//! From what somebody does in the windows to an order for the rules of Widelands.

use super::{Memo, pt};
use crate::act::Draft;
use std::cmp::Reverse;
use wusel_formats_wl::model::{BuildingId, Item, WareId, WorkerId};
use wusel_s2::geometry::{Dir, Pt};
use wusel_ui_s2::game::{self, Action, Direction, Kept, Point, StoreCommand};
use wusel_ui_s2::item::Act;
use wusel_wl::economy::{Policy, Priority};
use wusel_wl::market::{Deal, MOST};
use wusel_wl::ship::Goal;
use wusel_wl::soldier::Preference;
use wusel_wl::{Id, Order, State};

// What only Widelands has, in `game::Order::kind`. `at`: the building, if it is about one.
/// `what`: the economy's number, `at`: the item, `value`: how much.
pub const TARGET: u16 = 1;
/// `what`: the item.
pub const QUEUE: u16 = 2;
pub const PRIORITY: u16 = 3;
pub const ENDLESS: u16 = 4;
/// `what`: the building that it becomes.
pub const ENHANCE: u16 = 5;
pub const DISMANTLE: u16 = 6;
pub const SOLDIERS: u16 = 7;
pub const PREFER: u16 = 8;
/// `what`, `value`: somebody, see [`who`].
pub const DROP_SOLDIER: u16 = 9;
pub const EVICT: u16 = 10;
/// Ships: `what`, `value`: which, `at.x`: the direction.
pub const COURSE: u16 = 12;
pub const AROUND: u16 = 13;
pub const LAND: u16 = 14;
pub const HOME: u16 = 15;
pub const SINK: u16 = 16;
/// `at`: a port, or a place for one.
pub const SAIL: u16 = 17;
pub const EXPEDITION: u16 = 18;
pub const LUGGAGE: u16 = 19;
/// The chosen soldiers go.
pub const ATTACK: u16 = 20;
// Notes, which only change [`Memo`].
/// `what`: a soldier's number, `value`: with them or not.
pub const CHOOSE: u16 = 21;
/// `value`: everybody or nobody.
pub const CHOOSE_ALL: u16 = 22;
pub const DESTROY: u16 = 23;
/// Yes, load the match saved last.
pub const LOAD: u16 = 24;
/// `value`: whether the wares in the house at `at` are saved before it is taken down or rebuilt.
pub const KEEP: u16 = 25;
// Orders again.
pub const RESIGN: u16 = 26;
/// A flag or a road with its dead ends.
pub const CLEAR: u16 = 27;
/// `what`, `value`: which, `at.x`: how many.
pub const FLEET: u16 = 28;
pub const FERRIES: u16 = 29;
/// A ship to another one: `at.x` is its place in [`ships`].
pub const FOLLOW: u16 = 30;
/// Or nowhere.
pub const NOT_THERE: u16 = 31;
/// With a name: a ship, see [`who`], or the building at `at`.
pub const NAME_SHIP: u16 = 32;
pub const NAME_HOUSE: u16 = 33;
/// What [`Memo::draft`] says, from the market at `at`.
pub const OFFER: u16 = 34;
/// `what`: the trade, `at`: a market of one's own.
pub const ACCEPT: u16 = 35;
pub const MOVE: u16 = 36;
/// `what`: the trade, `value`: one of those below.
pub const DEAL: u16 = 37;
pub const REJECT: i32 = 0;
pub const RETRACT: i32 = 1;
pub const CANCEL: i32 = 2;
pub const PAUSE: i32 = 3;
pub const RESUME: i32 = 4;
/// `what`: the trade, `value`: how many times more (0: without end), `at.x`: one of those below.
pub const LONGER: u16 = 38;
pub const PROPOSE: u16 = 0;
pub const AGREE: u16 = 1;
pub const REFUSE: u16 = 2;
pub const TAKE_BACK: u16 = 3;
/// `what`: the trade, `at`: the item, `value`: how much of it waits at the market.
pub const SHARE: u16 = 39;
// Notes again, for [`Memo::draft`].
/// `what`: the player.
pub const DRAFT_TO: u16 = 40;
/// `what`: the ware, `value`: how much is given, or wanted if it is less than nothing.
pub const DRAFT_WARE: u16 = 41;
/// `value`: how many times; 0: without end, or as often as before.
pub const DRAFT_TIMES: u16 = 42;

/// A button that gives such an order.
pub fn act(kind: u16, at: Point, what: u32, value: i32) -> Act {
    Act::Game(Action::Other(game::Order { kind, at, what, value }))
}

/// A button that only changes what the windows show.
pub fn note(kind: u16, at: Point, what: u32, value: i32) -> Act {
    Act::Game(Action::Note(game::Order { kind, at, what, value }))
}

/// An item as one number.
pub fn code(item: Item) -> u32 {
    match item {
        Item::Ware(w) => u32::from(w.0),
        Item::Worker(w) => 1 << 16 | u32::from(w.0),
    }
}

/// Who can be sent an offer: everybody else who plays.
pub fn partners(state: &State, player: u8) -> Vec<u8> {
    (1u8..).zip(state.players.iter().skip(1)).filter(|(n, p)| *n != player && p.plays).map(|p| p.0).collect()
}

/// The one that an offer is being written for.
pub fn partner(state: &State, player: u8, memo: &Memo) -> Option<u8> {
    let all = partners(state, player);
    all.iter().find(|p| **p == memo.draft.to).or(all.first()).copied()
}

fn item(code: u32) -> Item {
    if code >> 16 == 0 { Item::Ware(WareId(code as u16)) } else { Item::Worker(WorkerId(code as u16)) }
}

/// An item as a place.
pub fn spot(item: Item) -> Point {
    let code = code(item);
    Point { x: code as u16, y: (code >> 16) as u16 }
}

/// Somebody in two numbers.
pub fn who(id: Id) -> (u32, i32) {
    let n = id.packed();
    (n as u32, (n >> 32) as i32)
}

/// Somebody as `number` and `at` of a page about them.
pub fn about(id: Id) -> (u32, Point) {
    let (what, value) = who(id);
    (what, Point { x: value as u16, y: (value as u32 >> 16) as u16 })
}

/// The same back.
pub fn meant(number: u32, at: Point) -> Id {
    id(number, (u32::from(at.y) << 16 | u32::from(at.x)) as i32)
}

fn id(what: u32, value: i32) -> Id {
    Id::unpacked(u64::from(value as u32) << 32 | u64::from(what))
}

pub fn item_of(kept: Kept) -> Option<Item> {
    match kept {
        Kept::Good(g) => Some(Item::Ware(WareId(g.other()?))),
        Kept::Job(j) => Some(Item::Worker(WorkerId(j.other()?))),
        Kept::Donkey => None,
    }
}

pub fn dir(d: Direction) -> Dir {
    match d {
        Direction::East => Dir::E,
        Direction::SouthEast => Dir::SE,
        Direction::SouthWest => Dir::SW,
        Direction::West => Dir::W,
        Direction::NorthWest => Dir::NW,
        Direction::NorthEast => Dir::NE,
    }
}

pub fn direction(d: Dir) -> Direction {
    match d {
        Dir::E => Direction::East,
        Dir::SE => Direction::SouthEast,
        Dir::SW => Direction::SouthWest,
        Dir::W => Direction::West,
        Dir::NW => Direction::NorthWest,
        Dir::NE => Direction::NorthEast,
    }
}

/// The ways a ship can go, as the windows of Settlers II show them: clockwise from the one at the top. (There a ship goes
/// straight up and down, here to both sides.)
pub const WAYS: [Dir; 6] = [Dir::NW, Dir::NE, Dir::E, Dir::SE, Dir::SW, Dir::W];

pub const PRIORITIES: [Priority; 5] = [Priority::VeryLow, Priority::Low, Priority::Normal, Priority::High, Priority::VeryHigh];
pub const PREFERENCES: [Preference; 3] = [Preference::Any, Preference::Rookies, Preference::Heroes];

/// Everybody who plays, by number. The windows count them from nought on.
pub fn playing(state: &State) -> Vec<u8> {
    (0..state.players.len()).filter(|n| state.players[*n].plays && !state.players[*n].hidden).map(|n| n as u8).collect()
}

/// The building at a place.
pub fn house_at(state: &State, p: Pt) -> Option<Id> {
    let id = state.thing_at(p)?.0;
    state.as_building(id).map(|_| id)
}

pub fn flag_at(state: &State, p: Pt) -> Option<Id> {
    let id = state.thing_at(p)?.0;
    state.as_flag(id).map(|_| id)
}

/// A player's ships in the order of the windows.
pub fn ships(state: &State, player: u8) -> Vec<Id> {
    state.ships(player).collect()
}

/// Who can attack a building, the strongest first.
pub fn attackers(state: &State, player: u8, target: Id) -> Vec<Id> {
    let Some(b) = state.as_building(target) else { return Vec::new() };
    let owner = state.owner(target);
    if !state.hostile(player, owner) || !state.attackable(target) || !state.sees(player, b.at) {
        return Vec::new();
    }
    let mut all = state.attackers(player, state.ground.next(b.at, Dir::SE));
    all.sort_by_key(|id| (Reverse(state.as_soldier(*id).map_or(0, |s| s.levels.iter().map(|l| u32::from(*l)).sum::<u32>())), id.number));
    all
}

/// What has to be done first: a trade goes on only when everything for it is asked for again.
pub fn before(state: &State, player: u8, action: &Action) -> Vec<Order> {
    let trade = match action {
        Action::Other(o) if o.kind == DEAL && o.value == RESUME => state.trade(o.what),
        _ => None,
    };
    let here = trade.and_then(|t| Some((t.id, t.markets[t.side(player)?]?)));
    let Some((trade, market, b)) = here.and_then(|(t, m)| Some((t, m, state.as_building(m)?))) else { return Vec::new() };
    let short = b.queues.iter().filter(|q| q.trade == Some(trade) && q.wanted < q.size);
    short.map(|q| Order::Share { market, trade, item: q.item, wanted: q.size }).collect()
}

/// What the rules have to do, if that is possible here.
pub fn order(state: &State, player: u8, memo: &Memo, action: &Action) -> Option<Order> {
    let mine = |id: &Id| state.owner(*id) == player;
    let house = |p: Point| house_at(state, pt(p)).filter(mine);
    let flag = |p: Point| flag_at(state, pt(p)).filter(mine);
    Some(match action {
        Action::SetFlag(p) => Order::Flag(pt(*p)),
        Action::PullDownFlag(p) => Order::Remove { id: flag(*p)?, all: false },
        Action::DigUpRoad(p) => {
            let id = state.thing_at(pt(*p))?.0;
            state.as_road(id)?;
            Order::Remove { id, all: false }
        }
        Action::BuildRoad(r) => Order::Road { from: pt(r.start), dirs: r.route.iter().map(|d| dir(*d)).collect(), waterway: r.water },
        Action::Build(p, kind) => Order::Build { at: pt(*p), kind: BuildingId(kind.other()?) },
        Action::Demolish(p) => Order::Remove { id: house(*p)?, all: false },
        Action::CallGeologist(p) => Order::Geologist(flag(*p)?),
        Action::SendScout(p) => Order::Scout(flag(*p)?),
        Action::Attack { at, soldiers, strong, .. } => {
            let target = house_at(state, pt(*at))?;
            let mut all = attackers(state, player, target);
            if !strong {
                all.reverse();
            }
            all.truncate(usize::from(*soldiers));
            Order::Attack { target, soldiers: Some(all).filter(|a| !a.is_empty())?, take: true }
        }
        Action::Production { at, stopped } => Order::Stop { building: house(*at)?, on: *stopped },
        Action::Store { at, item, command, on } => {
            let policy = match (on, command) {
                (false, _) => Policy::Normal,
                (true, StoreCommand::TakeOut) => Policy::Remove,
                (true, StoreCommand::Stop) => Policy::DontStock,
                (true, StoreCommand::Collect) => Policy::Prefer,
            };
            Order::Policy { house: house(*at)?, item: item_of(*item)?, policy }
        }
        Action::Expedition { at, .. } => Order::Expedition(house(*at)?),
        Action::ShipWay { ship, way } => Order::Course { ship: *ships(state, player).get(*ship)?, dir: Some(*WAYS.get(usize::from(*way))?) },
        Action::ShipLand { ship } => Order::Land(*ships(state, player).get(*ship)?),
        // (one gives peace or takes it back; who is in a team with whom stays as it is)
        Action::Treaty { player: with, alliance: false, .. } => {
            let with = *playing(state).get(*with)?;
            Order::Peace { player: with, on: !state.players[usize::from(player)].peace.contains(&with) }
        }
        Action::Other(o) => return own(state, player, memo, o),
        Action::Named(o, name) => {
            let id = if o.kind == NAME_HOUSE { house(o.at)? } else { id(o.what, o.value) };
            Order::Rename { id, name: name.clone() }
        }
        _ => return None,
    })
}

fn own(state: &State, player: u8, memo: &Memo, o: &game::Order) -> Option<Order> {
    let building = || house_at(state, pt(o.at)).filter(|id| state.owner(*id) == player);
    let (this, amount) = (id(o.what, o.value), o.value.max(0) as u32);
    let market = || building().filter(|id| state.as_market(*id).is_some());
    Some(match o.kind {
        TARGET => {
            let economy = state.economies(player).find(|e| e.0.number == o.what)?.0;
            Order::Target { economy, item: item(u32::from(o.at.y) << 16 | u32::from(o.at.x)), amount }
        }
        QUEUE => Order::Queue { building: building()?, item: item(o.what), wanted: amount },
        PRIORITY => Order::Priority { building: building()?, ware: WareId(o.what as u16), priority: *PRIORITIES.get(amount as usize)? },
        ENDLESS => Order::Endless { building: building()?, on: o.value != 0 },
        ENHANCE => Order::Enhance { building: building()?, into: BuildingId(o.what as u16), keep: memo.keeps(pt(o.at)) },
        DISMANTLE => Order::Dismantle { building: building()?, keep: memo.keeps(pt(o.at)) },
        SOLDIERS => Order::Soldiers { building: building()?, wanted: amount },
        PREFER => Order::Prefer { building: building()?, preference: *PREFERENCES.get(amount as usize)? },
        DROP_SOLDIER => Order::DropSoldier { building: building()?, soldier: this },
        EVICT => Order::Evict(this),
        COURSE => Order::Course { ship: this, dir: (o.at.x < 6).then(|| Dir::from_index(u32::from(o.at.x))) },
        AROUND => Order::Around { ship: this, clockwise: o.at.x != 0 },
        LAND => Order::Land(this),
        HOME => Order::Return(this),
        SINK => Order::Sink(this),
        SAIL => {
            let port = building().and_then(|port| state.dock_of(port));
            Order::Sail { ship: this, goal: Some(port.map_or(Goal::Space(pt(o.at)), Goal::Dock)) }
        }
        FOLLOW => {
            let other = *ships(state, player).get(usize::from(o.at.x))?;
            Order::Sail { ship: this, goal: Some(Goal::Ship(other)) }
        }
        NOT_THERE => Order::Sail { ship: this, goal: None },
        RESIGN => Order::GiveUp,
        CLEAR => {
            let id = state.thing_at(pt(o.at))?.0;
            (state.as_road(id).is_some() || state.as_flag(id).is_some()).then_some(())?;
            Order::Remove { id, all: true }
        }
        FLEET => Order::Fleet { fleet: this, ships: o.at.x.into() },
        FERRIES => Order::Ferries { boats: this, ferries: o.at.x.into() },
        OFFER => {
            let d = &memo.draft;
            Order::Offer { market: market()?, to: partner(state, player, memo)?, gives: d.gives.clone(), wants: d.wants.clone(), batches: d.batches() }
        }
        ACCEPT => {
            let (market, there) = (market()?, state.trade(o.what)?.markets[0]?);
            state.can_trade(market, there).then_some(Order::Deal { trade: o.what, deal: Deal::Accept(market) })?
        }
        MOVE => Order::Deal { trade: o.what, deal: Deal::Move(market()?) },
        DEAL => {
            let deal = match o.value {
                REJECT => Deal::Reject,
                RETRACT => Deal::Retract,
                CANCEL => Deal::Cancel,
                PAUSE => Deal::Pause(true),
                RESUME => Deal::Pause(false),
                _ => return None,
            };
            Order::Deal { trade: o.what, deal }
        }
        LONGER => {
            let more = Some(amount).filter(|n| *n > 0);
            let deal = match o.at.x {
                PROPOSE => Deal::Extend(more),
                AGREE => Deal::AcceptMore(more),
                REFUSE => Deal::RejectMore(more),
                TAKE_BACK => Deal::RetractMore(more),
                _ => return None,
            };
            Order::Deal { trade: o.what, deal }
        }
        SHARE => {
            let trade = state.trade(o.what)?;
            let market = trade.markets[trade.side(player)?]?;
            Order::Share { market, trade: o.what, item: item(u32::from(o.at.y) << 16 | u32::from(o.at.x)), wanted: amount }
        }
        EXPEDITION => Order::Expedition(building()?),
        LUGGAGE => Order::Luggage { port: building()?, item: item(o.what), add: o.value != 0 },
        ATTACK => {
            let target = house_at(state, pt(o.at))?;
            let mut soldiers = attackers(state, player, target);
            soldiers.retain(|s| memo.target == Some(pt(o.at)) && memo.chosen.contains(&s.number));
            Order::Attack { target, soldiers: Some(soldiers).filter(|s| !s.is_empty())?, take: !memo.destroy }
        }
        _ => return None,
    })
}

/// What a note changes.
pub fn remember(state: &State, player: u8, memo: &mut Memo, o: &game::Order) {
    let at = pt(o.at);
    if matches!(o.kind, CHOOSE | CHOOSE_ALL | DESTROY) && memo.target != Some(at) {
        (memo.target, memo.destroy) = (Some(at), false);
        memo.chosen.clear();
    }
    match o.kind {
        CHOOSE => {
            memo.chosen.retain(|n| *n != o.what);
            if o.value != 0 {
                memo.chosen.push(o.what);
            }
        }
        CHOOSE_ALL => {
            let all = house_at(state, at).filter(|_| o.value != 0).map_or_else(Vec::new, |target| attackers(state, player, target));
            memo.chosen = all.iter().map(|id| id.number).collect();
        }
        DESTROY => memo.destroy = o.value != 0,
        KEEP => memo.lose = (o.value == 0).then_some(at),
        // (another tribe may not know all of these wares)
        DRAFT_TO if partner(state, player, memo) != Some(o.what as u8) => {
            let Draft { count, endless, .. } = memo.draft;
            memo.draft = Draft { to: o.what as u8, count, endless, ..Draft::default() };
        }
        DRAFT_WARE => write_down(&mut memo.draft, WareId(o.what as u16), o.value),
        DRAFT_TIMES if o.value > 0 => (memo.draft.count, memo.draft.endless) = ((o.value as u32).min(MOST), false),
        DRAFT_TIMES => memo.draft.endless = !memo.draft.endless,
        _ => {}
    }
}

/// So much of a ware belongs to an offer now, on one of its sides.
fn write_down(draft: &mut Draft, ware: WareId, n: i32) {
    for (all, n) in [(&mut draft.gives, n), (&mut draft.wants, -n)] {
        all.retain(|x| x.0 != ware);
        if n > 0 {
            all.push((ware, (n as u32).min(MOST)));
        }
        all.sort_unstable();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goods_of_an_offer() {
        let mut d = Draft::default();
        let (a, b) = (WareId(4), WareId(2));
        write_down(&mut d, a, 3);
        write_down(&mut d, b, 200);
        assert_eq!((&d.gives, d.wants.len()), (&vec![(b, MOST), (a, 3)], 0));
        // never on both sides
        write_down(&mut d, a, -5);
        assert_eq!((&d.gives, &d.wants), (&vec![(b, MOST)], &vec![(a, 5)]));
        write_down(&mut d, a, 0);
        assert!(d.wants.is_empty());
    }

    #[test]
    fn numbers_and_back() {
        for i in [Item::Ware(WareId(7)), Item::Worker(WorkerId(300))] {
            assert_eq!(item(code(i)), i);
            let p = spot(i);
            assert_eq!(item(u32::from(p.y) << 16 | u32::from(p.x)), i);
        }
        let somebody = Id::unpacked(0x0000_0102_0000_0304);
        let (what, value) = who(somebody);
        assert_eq!(id(what, value), somebody);
        for n in [0x0000_0102_0000_0304, 0xfedc_ba98_7654_3210] {
            let (number, at) = about(Id::unpacked(n));
            assert_eq!(meant(number, at), Id::unpacked(n));
        }
        let mut memo = Memo::default();
        assert!(memo.keeps(Pt::new(3, 4)));
        memo.lose = Some(Pt::new(3, 4));
        assert!(!memo.keeps(Pt::new(3, 4)) && memo.keeps(Pt::new(4, 4)));
        for d in Dir::ALL {
            assert_eq!(dir(direction(d)), d);
            assert!(WAYS.contains(&d));
        }
    }
}

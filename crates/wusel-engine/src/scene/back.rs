// SPDX-License-Identifier: GPL-3.0-or-later

//! The option `take_back` for Settlers IV: the last orders for houses and for the whole settlement
//! are taken back and given again, and a house is torn down and built once more in its place.
//! Everything becomes ordinary orders, so the others in a network match notice nothing of it.

use std::time::{Duration, Instant};

use wusel_game::entity::{Id, Kind};
use wusel_game::game::{Command, Game, PlayerState, PriorityMove};
use wusel_game::grid::Pos;
use wusel_game::ids::building;
use wusel_game::workshop::ordered;

use super::Scene;
use super::like::{Settings, for_sites, soldiers};

/// So many orders can be taken back.
const MOST: usize = 100;
/// Orders for the same thing that come so soon after each other are taken back together.
const TOGETHER: Duration = Duration::from_millis(1500);
/// How long (ticks) it is tried to build where a house was: without the option `small_repairs` its
/// goods lie there until somebody needs them.
const CLEARED: u32 = 6000;
/// How long the ordered site is waited for.
const PATIENCE: u32 = 600;

/// Nothing was torn down there: no house has this number.
const NONE: u32 = u32::MAX;

/// Where a house stands, and its kind ([`building::plain`]): what is built there again is the
/// same to the player.
type Place = (Pos, u16);

/// A house as it stands now.
#[derive(Clone, Copy, PartialEq)]
struct House {
    id: Id,
    /// No later one has the same.
    uid: u32,
    built: bool,
}

/// How to take back one order.
#[derive(Clone, Debug, PartialEq)]
enum Step {
    /// A site that was ordered goes again, unless it is finished by now.
    Away(Place),
    /// What was torn down (this one) is built again, and set as it was.
    Again(Place, u32, Box<Settings>),
    /// An order for a house that says how something was (the id is that of now).
    At(Place, Command),
    /// A site was, or was not, one of the first.
    First(Place, bool),
    Soldiers(Place, [u8; 2]),
    /// So many more were ordered: vehicles of a workshop,
    Vehicles(Place, u8, i16),
    /// soldiers in the barracks,
    Recruits(Place, u8, i16),
    /// specialists.
    Specialists(u16, i16),
    /// What a market or port sends of a good: before and after,
    Sends(Place, u8, [u8; 2]),
    /// and the same for tools and weapons.
    Tools(u8, [u8; 2]),
    Weapons(u8, [u8; 2]),
    /// The order of the goods, and of the tools.
    Transport(Vec<u8>),
    ToolLine(Vec<u8>),
    /// An order for the settlement that says how something was.
    Own(Command),
}

/// What an order was about: two for the same thing are taken back together.
#[derive(PartialEq)]
enum Thing {
    House(Place, u8, u8),
    Own(u8, u16, u8),
}

/// The player's house at a place.
fn house_at(g: &Game, player: u8, (at, btype): Place) -> Option<House> {
    g.entities.iter().filter(|e| e.alive && e.owner == player && e.pos == at).find_map(|e| match &e.kind {
        Kind::Building(b) if building::plain(b.btype) == btype => Some(House { id: e.id, uid: e.uid, built: b.site.is_none() }),
        _ => None,
    })
}

fn settlement(g: &Game, player: u8) -> Option<&PlayerState> {
    g.players.get(usize::from(player.checked_sub(1)?))
}

/// The number that brings back what was there before one order: what was made or sent since then
/// stays made. 100 is "always".
fn number([before, after]: [u8; 2], now: u8) -> u8 {
    if before >= 100 || after >= 100 {
        return before;
    }
    (i16::from(now) + i16::from(before) - i16::from(after)).clamp(0, 99) as u8
}

/// The orders that bring a line from one order into another.
fn line(now: &[u8], wish: &[u8], one: impl Fn(u8, PriorityMove) -> Command) -> Vec<Command> {
    let same = now.iter().zip(wish).take_while(|(a, b)| a == b).count();
    wish[same.min(wish.len())..].iter().filter(|good| now.contains(good)).map(|good| one(*good, PriorityMove::Bottom)).collect()
}

impl Step {
    /// How to take back an order that is given now. Nothing for those that change nothing, and
    /// for those to settlers.
    fn of(g: &Game, player: u8, c: &Command) -> Option<Self> {
        let place = |id: Id| {
            let (e, b) = (g.entities.get(id).filter(|e| e.owner == player && e.alive)?, g.entities.building(id)?);
            Some(((e.pos, building::plain(b.btype)), e, b))
        };
        let own = settlement(g, player)?;
        let count = |all: &[u8], good: u8| all.get(usize::from(good)).copied();
        Some(match *c {
            Command::Build { btype, at, .. } => Step::Away((at, building::plain(btype))),
            Command::Demolish { id } => {
                let (place, e, _) = place(id)?;
                Step::Again(place, e.uid, Box::new(Settings::of(g, id)?))
            }
            Command::SetWorking { id, on } => {
                let (place, _, b) = place(id)?;
                (b.working != on).then_some(Step::At(place, Command::SetWorking { id, on: b.working }))?
            }
            Command::SitePriority { id } => {
                let (place, _, b) = place(id)?;
                Step::First(place, b.priority)
            }
            Command::SetStorageAccept { id, good, on } => {
                let (place, _, b) = place(id)?;
                let was = b.accept.checked_shr(good.into())? & 1 != 0;
                (was != on).then_some(Step::At(place, Command::SetStorageAccept { id, good, on: was }))?
            }
            Command::SetWorkArea { id, at } => {
                let (place, e, b) = place(id)?;
                let was = e.pos.offset(b.work_center.0, b.work_center.1);
                (was != at).then_some(Step::At(place, Command::SetWorkArea { id, at: was }))?
            }
            Command::TowerCommand { id, .. } => Step::Soldiers(place(id)?.0, g.mil.towers.get(&id)?.wish),
            Command::WorkshopOrder { id, vtype, delta } => {
                let place = place(id)?.0;
                let now = g.workshop(id).and_then(|w| w.orders.get(usize::from(vtype)).copied()).unwrap_or(0);
                let more = i16::from(ordered(now, delta)) - i16::from(now);
                (more != 0).then_some(Step::Vehicles(place, vtype, more))?
            }
            Command::RecruitOrder { id, slot, delta } => {
                let place = place(id)?.0;
                let now = i16::from(count(&g.mil.players.get(usize::from(player) - 1)?.recruit, slot)?);
                let more = now.saturating_add(delta).clamp(0, 100) - now;
                (more != 0).then_some(Step::Recruits(place, slot, more))?
            }
            Command::SetTradeTarget { id, target } => {
                let place = place(id)?.0;
                let was = g.trade_target(id);
                (was != target).then_some(Step::At(place, Command::SetTradeTarget { id, target: was }))?
            }
            Command::SetTradeOrder { id, good, count: after } => {
                let place = place(id)?.0;
                let before = g.trade_state(id).and_then(|t| count(&t.leave, good)).unwrap_or(0);
                (before != after).then_some(Step::Sends(place, good, [before, after]))?
            }
            Command::WantSpecialists { stype, delta, .. } => (delta != 0).then_some(Step::Specialists(stype, delta))?,
            Command::SetToolOrder { good, count: after, .. } => {
                let before = count(&own.tool_orders, good)?;
                (before != after).then_some(Step::Tools(good, [before, after]))?
            }
            Command::SetWeaponOrder { good, count: after, .. } => {
                let before = count(&own.weapon_orders, good)?;
                (before != after).then_some(Step::Weapons(good, [before, after]))?
            }
            Command::MoveTransportPriority { .. } => Step::Transport(own.transport.clone()),
            Command::MoveToolOrder { .. } => Step::ToolLine(own.tool_line()),
            _ => {
                let was = match *c {
                    Command::SetWeaponPercent { good, .. } => Command::SetWeaponPercent { player, good, percent: count(&own.weapon_pct, good)? },
                    Command::SetAutoWeapons { .. } => Command::SetAutoWeapons { player, on: own.auto_weapons },
                    Command::SetSupplyWeight { btype, good, .. } => {
                        Command::SetSupplyWeight { player, btype, good, weight: *own.supply.get(&(btype, good))? }
                    }
                    Command::SetMinCarriers { .. } => Command::SetMinCarriers { player, count: own.min_carriers },
                    Command::SetTarget { good, .. } => Command::SetTarget { player, good, amount: count(&own.targets, good).unwrap_or(0) },
                    _ => return None,
                };
                (was != *c).then_some(Step::Own(was))?
            }
        })
    }

    /// What it is about. Building and tearing down are always taken back one by one.
    fn thing(&self) -> Option<Thing> {
        Some(match *self {
            Step::Away(_) | Step::Again(..) => return None,
            Step::At(place, ref c) => match *c {
                Command::SetWorking { .. } => Thing::House(place, 0, 0),
                Command::SetWorkArea { .. } => Thing::House(place, 1, 0),
                Command::SetTradeTarget { .. } => Thing::House(place, 2, 0),
                Command::SetStorageAccept { good, .. } => Thing::House(place, 3, good),
                _ => return None,
            },
            Step::First(place, _) => Thing::House(place, 4, 0),
            Step::Soldiers(place, _) => Thing::House(place, 5, 0),
            Step::Vehicles(place, vtype, _) => Thing::House(place, 6, vtype),
            Step::Recruits(place, slot, _) => Thing::House(place, 7, slot),
            Step::Sends(place, good, _) => Thing::House(place, 8, good),
            Step::Specialists(stype, _) => Thing::Own(0, stype, 0),
            Step::Tools(good, _) => Thing::Own(1, 0, good),
            Step::Weapons(good, _) => Thing::Own(2, 0, good),
            Step::Transport(_) => Thing::Own(3, 0, 0),
            Step::ToolLine(_) => Thing::Own(4, 0, 0),
            Step::Own(ref c) => match *c {
                Command::SetWeaponPercent { good, .. } => Thing::Own(5, 0, good),
                Command::SetAutoWeapons { .. } => Thing::Own(6, 0, 0),
                Command::SetSupplyWeight { btype, good, .. } => Thing::Own(7, btype, good),
                Command::SetMinCarriers { .. } => Thing::Own(8, 0, 0),
                Command::SetTarget { good, .. } => Thing::Own(9, 0, good),
                _ => return None,
            },
        })
    }

    /// A later order for the same thing: this one takes back both.
    fn join(&mut self, later: &Step) {
        match (self, later) {
            (Step::Vehicles(.., a), Step::Vehicles(.., b)) | (Step::Recruits(.., a), Step::Recruits(.., b)) | (Step::Specialists(_, a), Step::Specialists(_, b)) => {
                *a = a.saturating_add(*b);
            }
            (Step::Sends(.., a), Step::Sends(.., b)) | (Step::Tools(_, a), Step::Tools(_, b)) | (Step::Weapons(_, a), Step::Weapons(_, b)) => a[1] = b[1],
            // (what was before the first one)
            _ => {}
        }
    }

    /// The orders that take it back as things are now, none if there is nothing to do any more.
    /// Building again needs a free place: see [`Scene::turn`].
    fn orders(&self, g: &Game, player: u8) -> Vec<Command> {
        let house = |place: Place| house_at(g, player, place);
        let one = |c: Option<Command>| c.into_iter().collect();
        let Some(own) = settlement(g, player) else { return Vec::new() };
        let count = |all: &[u8], good: u8| all.get(usize::from(good)).copied().unwrap_or(0);
        match *self {
            Step::Again(..) => Vec::new(),
            Step::Away(place) => one(house(place).filter(|h| !h.built).map(|h| Command::Demolish { id: h.id })),
            Step::At(place, ref c) => one(house(place).and_then(|House { id, .. }| {
                Some(match *c {
                    Command::SetWorking { on, .. } => Command::SetWorking { id, on },
                    Command::SetWorkArea { at, .. } => Command::SetWorkArea { id, at },
                    Command::SetStorageAccept { good, on, .. } => Command::SetStorageAccept { id, good, on },
                    Command::SetTradeTarget { target, .. } if target == 0 || g.trade_possible(id, target) => Command::SetTradeTarget { id, target },
                    _ => return None,
                })
            })),
            Step::First(place, first) => {
                let site = house(place).filter(|h| g.entities.building(h.id).is_some_and(|b| b.site.is_some() && b.priority != first));
                one(site.map(|h| Command::SitePriority { id: h.id }))
            }
            Step::Soldiers(place, wish) => {
                let tower = house(place).and_then(|h| Some((h.id, g.mil.towers.get(&h.id)?.wish)));
                tower.map_or(Vec::new(), |(id, now)| soldiers(id, now, wish))
            }
            Step::Vehicles(place, vtype, more) => one(house(place).map(|h| Command::WorkshopOrder { id: h.id, vtype, delta: -more })),
            Step::Recruits(place, slot, more) => one(house(place).map(|h| Command::RecruitOrder { id: h.id, slot, delta: -more })),
            Step::Specialists(stype, more) => vec![Command::WantSpecialists { player, stype, delta: -more }],
            Step::Sends(place, good, numbers) => one(house(place).map(|h| {
                let now = g.trade_state(h.id).map_or(0, |t| count(&t.leave, good));
                Command::SetTradeOrder { id: h.id, good, count: number(numbers, now) }
            })),
            Step::Tools(good, numbers) => vec![Command::SetToolOrder { player, good, count: number(numbers, count(&own.tool_orders, good)) }],
            Step::Weapons(good, numbers) => vec![Command::SetWeaponOrder { player, good, count: number(numbers, count(&own.weapon_orders, good)) }],
            Step::Transport(ref wish) => line(&own.transport, wish, |good, to| Command::MoveTransportPriority { player, good, to }),
            Step::ToolLine(ref wish) => line(&own.tool_line(), wish, |good, to| Command::MoveToolOrder { player, good, to }),
            Step::Own(ref c) => vec![c.clone()],
        }
    }
}

/// Put it to the others; one for the same thing takes back both.
fn add(all: &mut Vec<Step>, step: Step) {
    let thing = step.thing();
    match all.iter_mut().find(|s| thing.is_some() && s.thing() == thing) {
        Some(first) => first.join(&step),
        None => all.push(step),
    }
}

/// A house that shall stand again where one was, or a new one, and be set like one that is known.
struct Waiting {
    place: Place,
    /// The one that is torn down.
    old: u32,
    set: Box<Settings>,
    /// The tick of the last thing that happened.
    since: u32,
    stage: Stage,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// The old one goes, and its place becomes free.
    Clear,
    /// The new one is ordered.
    Ordered,
    /// It is built (this one), and has what a site can be told.
    Site(u32),
}

impl Waiting {
    fn new(g: &Game, place: Place, old: u32, set: Box<Settings>) -> Self {
        Waiting { place, old, set, since: g.tick, stage: Stage::Clear }
    }

    /// What there is to order now; false: there is nothing more to wait for.
    fn go_on(&mut self, g: &Game, player: u8, orders: &mut Vec<Command>) -> bool {
        let (at, btype) = self.place;
        let since = self.since;
        let late = |ticks: u32| g.tick.saturating_sub(since) > ticks;
        let there = house_at(g, player, self.place);
        match (self.stage, there) {
            (Stage::Clear, Some(h)) => h.uid == self.old && !late(PATIENCE),
            (Stage::Clear, None) => {
                if g.check_build(player, btype, at).is_some() {
                    orders.push(Command::Build { player, btype, at });
                    (self.stage, self.since) = (Stage::Ordered, g.tick);
                    return true;
                }
                !late(CLEARED)
            }
            (Stage::Ordered, None) => !late(PATIENCE),
            (Stage::Site(uid), h) if h.is_none_or(|h| h.uid != uid) => false,
            (_, None) => false,
            (stage, Some(h)) => {
                let all = self.set.orders(g, h.id);
                if h.built && self.set.too_early(g, h.id) {
                    self.stage = Stage::Site(h.uid);
                    return true;
                }
                // (what a site was told already the player may have changed since)
                let new = stage == Stage::Ordered;
                orders.extend(all.into_iter().filter(|c| if for_sites(g, c) { new } else { h.built }));
                self.stage = Stage::Site(h.uid);
                !h.built
            }
        }
    }
}

#[derive(Default)]
pub struct Back {
    /// The orders of this picture.
    now: Vec<Step>,
    /// Those before, the last one at the end, and when they were given (never: they were taken
    /// back once and given again).
    done: Vec<(Vec<Step>, Option<Instant>)>,
    /// Those that were taken back.
    undone: Vec<Vec<Step>>,
    waiting: Vec<Waiting>,
}

impl Back {
    /// A site was ordered whose house shall be set like another one.
    pub fn set_new(&mut self, g: &Game, at: Pos, set: Settings) {
        self.waiting.push(Waiting { stage: Stage::Ordered, ..Waiting::new(g, (at, set.btype), NONE, Box::new(set)) });
    }

    fn note(&mut self, step: Step) {
        add(&mut self.now, step);
    }

    /// The picture is over: what was ordered in it is one thing to the player.
    fn close(&mut self, when: Instant) {
        if self.now.is_empty() {
            return;
        }
        let now = std::mem::take(&mut self.now);
        self.undone.clear();
        if let Some((last, Some(then))) = self.done.last_mut().filter(|d| d.1.is_some_and(|t| when.duration_since(t) < TOGETHER)) {
            let same = |a: &[Step], b: &[Step]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.thing().is_some() && a.thing() == b.thing());
            if same(last, &now) {
                last.iter_mut().zip(&now).for_each(|(a, b)| a.join(b));
                *then = when;
                return;
            }
        }
        self.done.push((now, Some(when)));
        if self.done.len() > MOST {
            self.done.remove(0);
        }
    }

    /// Take back the last thing that can still be taken back, or give again the last one that was.
    fn turn(&mut self, g: &Game, player: u8, again: bool, when: Instant) -> Vec<Command> {
        loop {
            let last = if again { self.undone.pop().map(|steps| (steps, None)) } else { self.done.pop() };
            let Some((steps, then)) = last else { return Vec::new() };
            // (the site that was ordered this moment is not there yet: it, and nothing before it)
            let recent = then.is_some_and(|t| when.duration_since(t) < TOGETHER);
            let coming = |s: &Step| match s {
                Step::Away(place) if house_at(g, player, *place).is_none() => match self.waiting.iter().find(|w| w.place == *place) {
                    Some(w) => w.stage == Stage::Ordered,
                    None => recent,
                },
                _ => false,
            };
            if steps.iter().any(coming) {
                if again {
                    self.undone.push(steps);
                } else {
                    self.done.push((steps, then));
                }
                return Vec::new();
            }
            let (mut all, mut back) = (Vec::new(), Vec::new());
            for step in steps.into_iter().rev() {
                match step {
                    Step::Again(place, old, set) => {
                        if house_at(g, player, place).is_none_or(|h| h.uid == old) && !self.waiting.iter().any(|w| w.place == place) {
                            self.waiting.push(Waiting::new(g, place, old, set));
                            back.push(Step::Away(place));
                        }
                    }
                    // (it may not even stand there yet)
                    Step::Away(place) if self.waiting.iter().any(|w| w.place == place && !matches!(w.stage, Stage::Site(_))) => {
                        let at = self.waiting.iter().position(|w| w.place == place).unwrap_or(0);
                        let w = self.waiting.remove(at);
                        let site = house_at(g, player, place).filter(|h| h.uid != w.old && !h.built);
                        all.extend(site.map(|h| Command::Demolish { id: h.id }));
                        back.push(Step::Again(place, w.old, w.set));
                    }
                    step => {
                        let orders = step.orders(g, player);
                        // (a site that goes gets no settings any more)
                        if let (Step::Away(place), false) = (&step, orders.is_empty()) {
                            self.waiting.retain(|w| w.place != *place);
                        }
                        for c in orders {
                            if let Some(step) = Step::of(g, player, &c) {
                                add(&mut back, step);
                                all.push(c);
                            }
                        }
                    }
                }
            }
            if back.is_empty() {
                continue;
            }
            if again {
                self.done.push((back, None));
            } else {
                self.undone.push(back);
            }
            return all;
        }
    }
}

impl Scene {
    /// An order goes out: remember how to take it back.
    pub(super) fn note_order(&mut self, c: &Command) {
        if !crate::options::on("take_back") {
            return;
        }
        if let Some(step) = Step::of(self.session.game(), self.player, c) {
            self.hand.back.note(step);
        }
    }

    /// Once per picture, after its orders went out.
    pub(super) fn follow_orders(&mut self) {
        self.hand.back.close(Instant::now());
        if self.hand.back.waiting.is_empty() {
            return;
        }
        let (mut waiting, mut orders) = (std::mem::take(&mut self.hand.back.waiting), Vec::new());
        waiting.retain_mut(|w| w.go_on(self.session.game(), self.player, &mut orders));
        self.hand.back.waiting = waiting;
        for c in orders {
            self.send_order(c);
        }
    }

    /// Take back the last orders, or give them again.
    pub(super) fn turn_orders(&mut self, again: bool) -> bool {
        if !crate::options::on("take_back") || self.looked.is_some() {
            return false;
        }
        let back = &mut self.hand.back;
        back.close(Instant::now());
        let before = (back.done.len(), back.undone.len());
        let all = back.turn(self.session.game(), self.player, again, Instant::now());
        for c in all {
            self.send_order(c);
        }
        before != (self.hand.back.done.len(), self.hand.back.undone.len())
    }

    /// The house whose page is open and all that are chosen with it are torn down and built again
    /// in their places, with the same settings. The panel asks first as it does before it pulls one down.
    pub(super) fn build_again(&mut self) -> bool {
        let all: Vec<Id> = self.for_anew().into_iter().map(|h| h.0).collect();
        // (none of them is the last tower, but all of them together may be the last ones)
        let last = self.session.game().last_towers(&all);
        !all.is_empty() && (self.ui.ask_anew(last) || self.tear_down_anew())
    }

    /// Without asking, or after the yes.
    pub(super) fn tear_down_anew(&mut self) -> bool {
        let all = self.for_anew();
        let done = !all.is_empty();
        for (id, w) in all {
            self.hand.back.waiting.push(w);
            self.send_order(Command::Demolish { id });
        }
        done
    }

    /// Those of the chosen houses that can be built again, and how they are.
    fn for_anew(&self) -> Vec<(Id, Waiting)> {
        if !crate::options::on("take_back") || self.looked.is_some() {
            return Vec::new();
        }
        let (g, mut all) = (self.session.game(), Vec::new());
        for id in self.chosen_houses() {
            let (Some(e), Some(set)) = (g.entities.get(id), Settings::of(g, id)) else { continue };
            let place = (e.pos, set.btype);
            // (a tower with enemies about cannot be pulled down, and with the last one goes the land)
            if !g.besieged(id) && !g.last_tower(id) && !self.hand.back.waiting.iter().any(|w| w.place == place) {
                all.push((id, Waiting::new(g, place, e.uid, Box::new(set))));
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::super::many::tests::with;
    use super::*;
    use wusel_game::ids::good;

    /// Player 1 with what they have ordered; every order in a picture of its own, long after the
    /// one before.
    struct Desk {
        g: Game,
        back: Back,
        now: Instant,
    }

    impl Desk {
        fn new(g: Game) -> Self {
            Self { g, back: Back::default(), now: Instant::now() }
        }

        fn give(&mut self, all: &[Command], after: Duration) {
            for c in all {
                if let Some(step) = Step::of(&self.g, 1, c) {
                    self.back.note(step);
                }
            }
            self.now += after;
            self.back.close(self.now);
            self.go(all.to_vec());
        }

        fn order(&mut self, c: Command) {
            self.give(&[c], TOGETHER * 2);
        }

        fn go(&mut self, all: Vec<Command>) {
            let all: Vec<_> = all.into_iter().map(|c| (1, c)).collect();
            self.g.step(&all);
        }

        fn turn(&mut self, again: bool) -> usize {
            self.now += TOGETHER * 2;
            let all = self.back.turn(&self.g, 1, again, self.now);
            let many = all.len();
            self.go(all);
            many
        }

        /// The match goes on, and with it what waits.
        fn run(&mut self, most: u32, there: impl Fn(&Game) -> bool) -> bool {
            for _ in 0..most {
                let mut orders = Vec::new();
                self.back.waiting.retain_mut(|w| w.go_on(&self.g, 1, &mut orders));
                self.go(orders);
                if there(&self.g) {
                    return true;
                }
            }
            false
        }

        fn accepts(&self, id: Id, good: u8) -> bool {
            self.g.entities.building(id).unwrap().accept >> good & 1 != 0
        }
    }

    #[test]
    fn settings_become_what_they_were() {
        let Some((g, ids)) = with(&[(building::WOODCUTTERHUT, true), (building::STORAGEAREA, true)]) else { return };
        let [hut, store] = ids[..] else { unreachable!() };
        let mut d = Desk::new(g);
        d.order(Command::SetWorking { id: hut, on: false });
        d.order(Command::SetStorageAccept { id: store, good: good::BOARD, on: true });
        let shares = |g: &Game| g.players[0].transport.clone();
        let first = shares(&d.g);
        let last = *first.last().unwrap();
        d.order(Command::MoveTransportPriority { player: 1, good: last, to: PriorityMove::Top });
        assert_ne!(shares(&d.g), first);
        // (an order that changes nothing is none)
        d.order(Command::SetWorking { id: hut, on: false });
        assert_eq!(d.back.done.len(), 3);

        assert!(d.turn(false) > 0);
        assert_eq!(shares(&d.g), first);
        assert!(d.accepts(store, good::BOARD));
        d.turn(false);
        assert!(!d.accepts(store, good::BOARD) && !d.g.entities.building(hut).unwrap().working);
        d.turn(false);
        assert!(d.g.entities.building(hut).unwrap().working);
        assert_eq!(d.turn(false), 0, "nothing is left");
        // and all of it again
        for _ in 0..3 {
            assert!(d.turn(true) > 0);
        }
        assert_eq!(d.turn(true), 0);
        assert_eq!(shares(&d.g)[0], last);
        assert!(d.accepts(store, good::BOARD) && !d.g.entities.building(hut).unwrap().working);
        // a new order: what was taken back before is gone
        d.turn(false);
        d.order(Command::SetWorking { id: hut, on: true });
        assert_eq!(d.turn(true), 0);
    }

    #[test]
    fn numbers_that_are_turned_quickly_are_one_order() {
        let Some((g, _)) = with(&[]) else { return };
        let mut d = Desk::new(g);
        let axes = |g: &Game| g.players[0].tool_orders[usize::from(good::AXE)];
        d.order(Command::SetToolOrder { player: 1, good: good::AXE, count: 2 });
        for count in 3..=8 {
            d.give(&[Command::SetToolOrder { player: 1, good: good::AXE, count }], TOGETHER / 10);
        }
        assert_eq!((axes(&d.g), d.back.done.len()), (8, 1));
        d.order(Command::SetToolOrder { player: 1, good: good::AXE, count: 12 });
        // two are made
        d.g.players[0].tool_orders[usize::from(good::AXE)] = 10;
        d.turn(false);
        assert_eq!(axes(&d.g), 6, "eight were wished, and two are made");
        d.turn(false);
        assert_eq!(axes(&d.g), 0);
        d.turn(true);
        assert_eq!(axes(&d.g), 6);
        d.turn(true);
        assert_eq!(axes(&d.g), 10);
        assert_eq!([number([100, 5], 3), number([5, 100], 100), number([0, 3], 1)], [100, 5, 0]);
    }

    #[test]
    fn a_site_goes_and_a_house_comes_back() {
        let Some((g, ids)) = with(&[(building::WOODCUTTERHUT, true)]) else { return };
        let hut = ids[0];
        let mut d = Desk::new(g);
        // (what is left of a house lies beside its place)
        d.g.tweaks.small_repairs = true;
        let place = (d.g.entities.get(hut).unwrap().pos, building::WOODCUTTERHUT);
        let middle = d.g.work_center(hut, place.0.offset(4, 4)).unwrap();
        d.order(Command::SetWorkArea { id: hut, at: middle });
        // a house by mistake
        let near = wusel_game::grid::Spiral::get().up_to(40).iter().map(|s| place.0.offset(s.dx.into(), s.dy.into()));
        let at = near.into_iter().find(|p| d.g.world.inside(*p) && d.g.check_build(1, building::STORAGEAREA, *p).is_some()).unwrap();
        d.order(Command::Build { player: 1, btype: building::STORAGEAREA, at });
        let store = (at, building::STORAGEAREA);
        assert!(house_at(&d.g, 1, store).is_some());
        d.turn(false);
        assert!(house_at(&d.g, 1, store).is_none());

        // torn down, and built again
        d.order(Command::Demolish { id: hut });
        assert!(house_at(&d.g, 1, place).is_none());
        d.turn(false);
        assert!(d.run(CLEARED, |g| house_at(g, 1, place).is_some()), "the place is free");
        d.run(3, |_| false);
        let site = house_at(&d.g, 1, place).unwrap();
        let b = d.g.entities.building(site.id).unwrap();
        assert!(!site.built);
        assert_eq!(place.0.offset(b.work_center.0, b.work_center.1), middle);
        // the area is the older order: it is taken back at the new house
        d.turn(false);
        let b = d.g.entities.building(site.id).unwrap();
        assert_ne!(place.0.offset(b.work_center.0, b.work_center.1), middle);
        d.turn(true);
        // and the house goes again
        d.turn(true);
        assert!(house_at(&d.g, 1, place).is_none());
        d.run(10, |_| false);
        assert!(d.back.waiting.is_empty());
    }

    #[test]
    fn what_waits_for_its_place_can_be_taken_back() {
        let Some((g, ids)) = with(&[(building::WOODCUTTERHUT, true)]) else { return };
        let mut d = Desk::new(g);
        let place = (d.g.entities.get(ids[0]).unwrap().pos, building::WOODCUTTERHUT);
        d.order(Command::Demolish { id: ids[0] });
        d.turn(false);
        assert_eq!(d.back.waiting.len(), 1);
        d.turn(true);
        assert!(d.back.waiting.is_empty());
        assert!(!d.run(200, |g| house_at(g, 1, place).is_some()));
        d.turn(false);
        assert_eq!(d.back.waiting.len(), 1);
    }

    #[test]
    fn a_new_house_is_set_like_another_one() {
        let (store, board) = (building::STORAGEAREA, good::BOARD);
        let Some((g, ids)) = with(&[(store, true)]) else { return };
        let mut d = Desk::new(g);
        d.g.tweaks.site_settings = true;
        let takes = d.accepts(ids[0], board);
        d.order(Command::SetStorageAccept { id: ids[0], good: board, on: !takes });
        let set = Settings::of(&d.g, ids[0]).unwrap().for_new();
        let first = d.g.entities.get(ids[0]).unwrap().pos;
        let near = wusel_game::grid::Spiral::get().up_to(40).iter().map(|s| first.offset(s.dx.into(), s.dy.into()));
        let at = near.into_iter().find(|p| d.g.world.inside(*p) && d.g.check_build(1, store, *p).is_some()).unwrap();
        let build = Command::Build { player: 1, btype: store, at };
        d.back.note(Step::of(&d.g, 1, &build).unwrap());
        d.back.set_new(&d.g, at, set);
        d.now += TOGETHER * 2;
        d.back.close(d.now);
        // the order is still on its way: neither it nor the one before is taken back
        assert_eq!(d.turn(false), 0);
        assert_eq!(d.accepts(ids[0], board), !takes);
        d.go(vec![build]);
        d.run(3, |_| false);
        let site = house_at(&d.g, 1, (at, store)).unwrap();
        assert_eq!(d.accepts(site.id, board), !takes);
        // now it can go, and come again
        assert_eq!(d.turn(false), 1);
        assert!(house_at(&d.g, 1, (at, store)).is_none());
        d.turn(true);
        assert!(d.run(PATIENCE, |g| house_at(g, 1, (at, store)).is_some()));
        d.run(3, |_| false);
        assert_eq!(d.accepts(house_at(&d.g, 1, (at, store)).unwrap().id, board), !takes);
    }
}

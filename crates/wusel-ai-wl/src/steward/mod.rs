// SPDX-License-Identifier: GPL-3.0-or-later

//! The Steward: a computer player for all tribes of Widelands.
//!
//! It knows no tribe by name. What each building makes, needs, gathers and
//! plants is read from the data files ([`book`]), so tribes of add-ons work,
//! too. It sees only what its people have seen, and finds ore with geologists.
//!
//! | What | Where |
//! |---|---|
//! | the tribe's buildings and recipes | [`book`] |
//! | its own houses and goods | [`town`] |
//! | what to build next, back from what is missing | [`plan`] |
//! | where | [`land`] |
//! | roads | [`roads`] |
//! | new land, garrisons, attacks | [`army`] |
//! | geologists, houses of no use | [`upkeep`] |
//! | offers of others | [`trade`] |
//!
//! It has something to do in every tick, but only one thing, so no tick takes
//! long. What it cannot do yet: ships, ferries, and buildings that stand on
//! something special.

pub mod army;
pub mod book;
pub mod land;
pub mod plan;
pub mod roads;
pub mod town;
pub mod trade;
pub mod upkeep;

use book::{Book, Role};
use land::{Longing, Look};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use town::Town;
use wusel_ai::chance::Chance;
use wusel_match::ai::{About, Ai, Brain, Cheat, Seat, Temper, tribes_of};
use wusel_match::{GameId, Match, Order};
use wusel_wl::{Order as Wl, STEP_MS, State};

/// How strong a level plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub name: &'static str,
    /// Houses in ten minutes that the material should be enough for.
    pub pace: u32,
    /// Seconds between two buildings.
    pub pause: u32,
    /// Sites at the same time, and one more for so many finished houses.
    pub sites: u32,
    pub more_sites: u32,
    /// The same for soldiers' houses.
    pub watches: u32,
    /// So many without a house are enough.
    pub soldiers: u32,
    /// Different places to train soldiers.
    pub schools: u32,
    /// Attacks when it is so many tenths as strong as it thinks the others are.
    pub caution: u32,
    /// Seconds between two attacks, and before the first one.
    pub rest: u32,
    pub peace: u32,
    /// Which of the limits in the data files counts.
    pub limit: usize,
}

pub const LEVELS: [Level; 3] = [
    Level { name: "easy", pace: 4, pause: 14, sites: 2, more_sites: 14, watches: 1, soldiers: 8, schools: 0, caution: 18, rest: 240, peace: 3600, limit: 1 },
    Level { name: "normal", pace: 8, pause: 6, sites: 4, more_sites: 8, watches: 2, soldiers: 25, schools: 1, caution: 13, rest: 90, peace: 1500, limit: 2 },
    Level { name: "hard", pace: 14, pause: 2, sites: 8, more_sites: 5, watches: 4, soldiers: 80, schools: 4, caution: 10, rest: 30, peace: 0, limit: 3 },
];

type Place = (u16, u16);

/// What has to be known again after a savegame was loaded. Times are seconds of the match.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Memory {
    /// Since when a house has been finished.
    pub finished: BTreeMap<Place, u32>,
    /// Signs of geologists: a resource and how much, or nothing.
    pub signs: BTreeMap<Place, Option<(u16, u32)>>,
    /// Where a geologist went.
    pub sent: BTreeMap<Place, u32>,
    /// Places where something could not be built, until when.
    pub bad: BTreeMap<Place, u32>,
    /// Buildings for which there was no place, until when.
    pub nowhere: BTreeMap<u16, u32>,
    /// Flags without a way to the town: how often it was tried, and when again.
    pub unreached: BTreeMap<Place, (u32, u32)>,
    /// Attacks: with how much, and when.
    pub tried: BTreeMap<Place, (u32, u32)>,
    pub attacked: u32,
}

pub struct Steward(About);

impl Steward {
    pub fn new() -> Self {
        Self(About {
            id: "wl-steward".into(),
            name: "Steward".into(),
            author: "Wusel Engine".into(),
            text: "Reads from the tribe's own files what it needs, and plays every tribe.".into(),
            tribes: tribes_of(&[GameId::Wl]),
            levels: LEVELS.iter().map(|l| l.name.into()).collect(),
            cheats: Vec::new(),
            choices: vec![Cheat::Sight],
            original: false,
        })
    }
}

impl Default for Steward {
    fn default() -> Self {
        Self::new()
    }
}

impl Ai for Steward {
    fn about(&self) -> &About {
        &self.0
    }

    fn has_tempers(&self) -> bool {
        true
    }

    fn begin(&self, seat: Seat, _m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        let memory = memory.and_then(|m| bincode::deserialize(m).ok()).unwrap_or_default();
        let mut level = LEVELS[usize::from(seat.level.max(1) - 1).min(LEVELS.len() - 1)];
        match seat.temper {
            Temper::Usual => {}
            Temper::Peaceful => level.peace = u32::MAX,
            Temper::Aggressive => {
                (level.rest, level.peace) = ((level.rest / 2).max(1), level.peace / 3);
                level.caution = level.caution * 3 / 4;
            }
        }
        Box::new(Mind { seat, level, chance: Chance(seat.seed), memory, book: None, town: Town::default(), looked: false, longing: Longing::default(), cramped: 0 })
    }
}

/// What the Steward would like to build for a player, to look into its head: name, urgency and
/// whether it finds a place.
pub fn wishes(m: &Match, player: u8, level: u8) -> Vec<(String, i32, bool)> {
    let Some(s) = m.wl() else { return Vec::new() };
    let book = Book::new(&s.data, usize::from(s.players[usize::from(player)].tribe));
    let mut memory = Memory::default();
    let town = Town::look(s, player, &mut memory, None);
    let look = Look { s, player, sees_all: false, book: &book, town: &town, memory: &memory };
    let level = &LEVELS[usize::from(level.max(1) - 1).min(LEVELS.len() - 1)];
    let flows = plan::Flows::new(look, level);
    let mut chance = Chance(1);
    let mut told = |w: &plan::Wish| {
        let place = book.get(w.kind).is_some_and(|e| w.of.is_some() || look.place(e, Longing::default(), &mut chance).is_some());
        (s.data.buildings[w.kind.index()].object.name.clone(), w.urgency, place)
    };
    plan::wishes(look, level, &flows).iter().map(&mut told).collect()
}

struct Mind {
    seat: Seat,
    level: Level,
    chance: Chance,
    memory: Memory,
    book: Option<Book>,
    town: Town,
    looked: bool,
    longing: Longing,
    /// When there was no room for something the last time, in seconds.
    cramped: u32,
}

impl Brain for Mind {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let Some(s) = m.wl() else { return Vec::new() };
        let me = self.seat.player;
        if s.defeated(me) || !s.players.get(usize::from(me)).is_some_and(|p| p.plays) {
            return Vec::new();
        }
        let tribe = usize::from(s.players[usize::from(me)].tribe);
        let book = self.book.take().unwrap_or_else(|| Book::new(&s.data, tribe));
        let orders = self.act(s, &book);
        self.book = Some(book);
        orders.into_iter().map(Order::Wl).collect()
    }

    fn memory(&self) -> Vec<u8> {
        bincode::serialize(&self.memory).unwrap_or_default()
    }

    fn plans(&self, m: &Match) -> Vec<String> {
        const MOST: usize = 12;
        let (Some(s), Some(book)) = (m.wl(), &self.book) else { return Vec::new() };
        let now = s.time / 1000;
        let name = |kind: wusel_formats_wl::model::BuildingId| s.data.buildings[kind.index()].object.name.as_str();
        let look = Look { s, player: self.seat.player, sees_all: self.seat.sees_all, book, town: &self.town, memory: &self.memory };
        let wishes = plan::wishes(look, &self.level, &plan::Flows::new(look, &self.level));
        let (nowhere, there): (Vec<&plan::Wish>, Vec<_>) = wishes.iter().partition(|w| self.memory.nowhere.get(&w.kind.0).is_some_and(|t| *t > now));
        let mut lines = Vec::new();
        for (what, all) in [("wants (of 100)", there), ("no place for", nowhere)] {
            if !all.is_empty() {
                let more = if all.len() > MOST { " …" } else { "" };
                let all: Vec<String> = all.iter().take(MOST).map(|w| format!("{} {}", name(w.kind), w.urgency)).collect();
                lines.push(format!("{what}: {}{more}", all.join(", ")));
            }
        }
        if self.longing.mountains || self.longing.enemies {
            lines.push(format!("wants land: {:?}", self.longing));
        }
        if self.cramped > 0 && self.cramped + 60 > now {
            lines.push("has no room".into());
        }
        if !self.memory.unreached.is_empty() {
            lines.push(format!("flags without a way to the town: {}", self.memory.unreached.len()));
        }
        let last = self.memory.tried.iter().max_by_key(|t| t.1.1).map(|(at, (force, when))| format!(", the last one with {force} at {at:?} {} s ago", now.saturating_sub(*when)));
        lines.push(format!("{} attacks{}", self.memory.attacked, last.unwrap_or_default()));
        if self.level.peace == u32::MAX {
            lines.push("never attacks first".into());
        } else if self.level.peace > now {
            lines.push(format!("peace for another {} s", self.level.peace - now));
        }
        lines
    }
}

macro_rules! look {
    ($mind:ident, $s:ident, $book:ident, $memory:ident) => {
        Look { s: $s, player: $mind.seat.player, sees_all: $mind.seat.sees_all, book: $book, town: &$mind.town, memory: $memory }
    };
}

impl Mind {
    /// One thing in every tick.
    fn act(&mut self, s: &State, book: &Book) -> Vec<Wl> {
        // (several players do not think hard in the same tick)
        let tick = s.time / STEP_MS + u32::from(self.seat.player) * 7;
        let now = s.time / 1000;
        if !self.looked {
            // (the first time it is the whole map: with hundreds of players not all in one tick)
            if s.time / STEP_MS < u32::from(self.seat.player) / 4 {
                return Vec::new();
            }
            self.looked = true;
            self.town = Town::look(s, self.seat.player, &mut self.memory, None);
            return Vec::new();
        }
        // each job has its own twentieth of a second, in every so many seconds
        let (slot, second) = (tick % (1000 / STEP_MS), tick / (1000 / STEP_MS));
        let every = |seconds: u32| second.is_multiple_of(seconds);
        if slot == 0 {
            // (with many players the whole map is a lot to look at)
            let before = (!every(60)).then(|| std::mem::take(&mut self.town.land));
            self.town = Town::look(s, self.seat.player, &mut self.memory, before);
            self.memory.bad.retain(|_, until| *until > now);
        }
        if slot == 0 || self.town.joined.is_empty() {
            return Vec::new();
        }
        let mut chance = self.chance;
        let mut memory = std::mem::take(&mut self.memory);
        macro_rules! eyes {
            () => {
                Look { s, player: self.seat.player, sees_all: self.seat.sees_all, book, town: &self.town, memory: &memory }
            };
        }
        let out = match slot {
            1 => self.join(s, book, &mut memory),
            2 if every(self.level.pause) => self.build(s, book, &mut memory, &mut chance),
            3 if every(self.level.pause.max(3)) => self.expand(s, book, &mut memory, &mut chance),
            4 if every(5) => {
                let signs: Vec<_> = upkeep::signs(eyes!()).collect();
                memory.signs.extend(signs);
                Vec::new()
            }
            5 if every(3) => roads::shorten(eyes!(), &mut chance).unwrap_or_default(),
            6 if every(2) => roads::more_flags(eyes!(), &mut chance).into_iter().collect(),
            7 if every(7) => army::garrisons(eyes!(), &mut chance),
            8 if every(4) => plan::hurry(eyes!()),
            9 if every(6) => plan::stores(eyes!()),
            10 if every(10) => upkeep::clear(eyes!(), &mut chance).into_iter().collect(),
            14 if every(40) && self.cramped + 60 > now => upkeep::make_room(eyes!()).into_iter().collect(),
            15 if every(120) && now > 900 => plan::rescue(eyes!()).into_iter().collect(),
            11 if every(5) => roads::useless(eyes!(), &mut chance).into_iter().collect(),
            12 if every(15) && self.wants_ore(book) => upkeep::explore(eyes!(), &mut chance).map_or_else(Vec::new, |(sent, out)| {
                if let Some(p) = sent {
                    memory.sent.insert((p.x, p.y), now);
                }
                out
            }),
            13 if every(self.level.rest) && now >= self.level.peace => army::attack(eyes!(), &self.level).map_or_else(Vec::new, |(at, force, order)| {
                memory.tried.insert((at.x, at.y), (force, now));
                memory.attacked += 1;
                vec![order]
            }),
            16 if every(10) && !s.trades().is_empty() => trade::answer(eyes!()).into_iter().collect(),
            _ => Vec::new(),
        };
        self.memory = memory;
        self.chance = chance;
        out
    }

    /// Some mine has no place yet.
    fn wants_ore(&self, book: &Book) -> bool {
        book.all.iter().any(|e| e.role == Role::Mine && e.from.is_none() && self.town.all(e.id) == 0)
    }

    /// Roads for those who have none.
    fn join(&self, s: &State, book: &Book, memory: &mut Memory) -> Vec<Wl> {
        let now = s.time / 1000;
        let look = look!(self, s, book, memory);
        let Some(p) = upkeep::lonely(look, memory) else { return Vec::new() };
        let road = roads::join(look, p);
        let tries = memory.unreached.entry((p.x, p.y)).or_default();
        *tries = (tries.0 + 1, now + 3 + 10 * tries.0.min(6));
        if tries.0 > 8
            && let Some(h) = self.town.houses.iter().find(|h| h.flag == p && !h.done && !h.leaves)
        {
            // nobody will ever come here
            memory.bad.insert((h.at.x, h.at.y), now + 1200);
            memory.unreached.remove(&(p.x, p.y));
            return vec![Wl::Remove { id: h.id, all: false }];
        }
        road.unwrap_or_default()
    }

    fn build(&mut self, s: &State, book: &Book, memory: &mut Memory, chance: &mut Chance) -> Vec<Wl> {
        let now = s.time / 1000;
        let look = look!(self, s, book, memory);
        let role = |kind| book.get(kind).map(|e| e.role);
        let sites = self.town.sites().filter(|h| role(h.kind) != Some(Role::Military)).count() as u32;
        let done = self.town.houses.iter().filter(|h| h.done).count() as u32;
        let room = self.level.sites + done / self.level.more_sites;
        let flows = plan::Flows::new(look, &self.level);
        let wishes = plan::wishes(look, &self.level, &flows);
        // more would only wait for each other
        let enough = |e: &book::Entry| flows.enough(&self.town, e);
        let mut nowhere = Vec::new();
        let mut found = None;
        for w in &wishes {
            // what everything waits for may always be begun
            if sites >= if w.urgency >= 90 { room + 2 } else { room } || memory.nowhere.get(&w.kind.0).is_some_and(|t| *t > now) {
                continue;
            }
            let Some(e) = book.get(w.kind) else { continue };
            let there = |c: &(wusel_formats_wl::model::WareId, u32)| self.town.ware(c.0) > 0 || book.makers(c.0).any(|m| self.town.count(m.id).0 > 0);
            if w.urgency < 90 && !e.cost.iter().all(there) || w.urgency < 74 && !enough(e) || w.urgency < 90 && !flows.spare(&self.town, e) {
                continue;
            }
            if let Some(base) = w.of {
                // the one that does the least
                let old = self.town.of(base).filter(|h| h.done).min_by_key(|h| h.productivity);
                if let Some(h) = old {
                    found = Some(vec![Wl::Enhance { building: h.id, into: w.kind, keep: false }]);
                    break;
                }
                continue;
            }
            match look.place(e, self.longing, chance) {
                Some((_, p)) => {
                    found = Some(vec![Wl::Build { at: p, kind: w.kind }]);
                    break;
                }
                None => {
                    nowhere.push(w.kind);
                    if w.urgency >= 40 && (2..=3).contains(&s.building_size(w.kind)) {
                        self.cramped = now;
                    }
                    // nothing grows there yet
                    let helpers = book.helpers(e).filter(|h| w.urgency > 70 && h.from.is_none() && self.town.all(h.id) < 2 + self.town.count(w.kind).0);
                    if let Some((_, p, kind)) = helpers.filter_map(|h| look.place(h, self.longing, chance).map(|(n, p)| (n, p, h.id))).max_by_key(|h| h.0) {
                        found = Some(vec![Wl::Build { at: p, kind: kind }]);
                        break;
                    }
                }
            }
            if nowhere.len() > 3 {
                break;
            }
        }
        self.longing.mountains = !upkeep::has_mountain(look);
        for kind in nowhere {
            memory.nowhere.insert(kind.0, now + 45);
        }
        found.unwrap_or_default()
    }

    fn expand(&mut self, s: &State, book: &Book, memory: &mut Memory, chance: &mut Chance) -> Vec<Wl> {
        let look = look!(self, s, book, memory);
        let flows = plan::Flows::new(look, &self.level);
        // the land is all taken: then the others' land
        let all = self.town.land.len();
        let edge = self.town.land.iter().filter(|p| s.ground[**p].border).count();
        self.longing.enemies = edge * 6 < all;
        match army::expand(look, &flows, &self.level, self.longing, chance) {
            Some((kind, p)) => vec![Wl::Build { at: p, kind: kind }],
            None => Vec::new(),
        }
    }
}

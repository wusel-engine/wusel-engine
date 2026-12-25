// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The computer player of Return to the Roots ("AIJH").
//!
//! It keeps a list of how many buildings of each kind it wants ([`plan`]), looks for places
//! around its warehouses and military buildings ([`places`]), puts up what it wants and joins
//! it to the roads ([`build`], [`roads`]), and reacts to what happens ([`news`]).
//!
//! | Here | In Return to the Roots |
//! |---|---|
//! | [`plan`] | `BuildingPlanner` |
//! | [`places`] | `AIResourceMap`, `AIMap`, the `Find…` functions of `AIPlayerJH` |
//! | [`build`] | `AIConstruction`, `Jobs` |
//! | [`roads`] | the road functions of `AIPlayerJH` and `AIConstruction` |
//! | [`news`] | `AIEvents` and the `Handle…` functions |
//! | [`army`] | `tryToAttack`, `milUpgradeOptim` and what belongs to them |
//! | [`sea`] | `trySeaAttack`, `checkExpeditions`, `Handle…` for ships and harbours |
//! | [`goods`] | the distribution functions, `AdjustSettings` |
//! | [`upkeep`] | the `Check…` functions |
//!
//! # Variants
//!
//! Every decision is a function in a [`Style`]: what to build, where, which military building,
//! whom to attack. A variant is another `Style` with some of them replaced, see
//! [`Aijh::variant`]. Two are ready: [`army::strongest_target`] by JelteVrijhoef, and
//! [`Options::relieve_roads`] by tost11.
//!
//! # Differences
//!
//! | What | Here |
//! |---|---|
//! | Sight | without the cheat it knows ore only from the signs of its geologists, whom it sends out itself ([`survey`]), and hopes for fish wherever there is water |
//! | Levels | "beginner" is new, and weaker than the easy one |
//! | Roads | one search finds the ways to all flags around; flags are only ordered where there is room for one |
//! | Can people walk to the animals, stones or fish? | one search for all of them, that does not go far away; there one for each |
//! | Waiting for an order to be carried out | until its effect is seen, some ticks at most; there until the next network frame |
//! | Finished, occupied and lost buildings | found by comparing lists, so that nothing is missed after loading |
//! | Fields of two farms that overlap | stay reserved when one of them is torn down |
//! | Soldiers of inland buildings | their limits are set once, and lifted when the front comes near; there they are set and lifted again all the time |
//! | Strength of an enemy building | without the cheat it is guessed from the flags on the roof |
//! | Leather and wine | with these options it makes armor, wine and a temple ([`plan`]); there it builds none of them |
//! | "No more military sites than buildings plus three" | left out, the condition can never be true |
//! | What to do when a tree is felled or the border moves | left out, nothing calls it there any more |

pub mod army;
pub mod build;
pub mod goods;
pub mod news;
pub mod places;
pub mod plan;
pub mod roads;
pub mod sea;
pub mod steer;
pub mod survey;
pub mod upkeep;

use news::Event;
use plan::{Counts, Wanted};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use wusel_ai::budget::Budget;
use wusel_ai::chance::Chance;
use wusel_ai::jobs::Jobs;
use wusel_ai::ratings::Ratings;
use wusel_ai::sparse::Sparse;
use wusel_ai::s2::roads::RoadFinder;
use wusel_ai::s2::walks::Walks;
use wusel_ai::s2::worth::Worth;
use wusel_ai::s2::{Known, View};
use wusel_match::ai::{About, Ai, Brain, Cheat, Seat, Temper, Thought, tribes_of};
use wusel_match::{GameId, Match, Order};
use wusel_s2::commands::Command;
use wusel_s2::data::{BUILDINGS, BuildingType};
use wusel_s2::geometry::{Dir, Pt, Size};
use wusel_s2::ground::ResourceKind;
use wusel_s2::path::Finder;
use wusel_s2::table::Table;

/// How fast and how well a level plays. Times in frames, 20 a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// Thinks about new buildings this often.
    pub build: u32,
    /// Building sites at the same time.
    pub sites: u32,
    /// Sites of military buildings among them.
    pub military_sites: u32,
    /// Looks for something to attack this often.
    pub attack: u32,
    /// Share of the soldiers who may attack, out of 5.
    pub attackers: u8,
    /// Attacks military buildings only where it is stronger.
    pub careful: bool,
    /// With [`army::strongest_target`]: percent of the enemy's strength that it needs.
    pub margin: u32,
    /// Has a building where soldiers are promoted, and sends them there.
    pub promotes: bool,
}

impl Pace {
    pub fn with(self, temper: Temper) -> Pace {
        if temper != Temper::Aggressive {
            return self;
        }
        let attackers = (self.attackers + 1).min(5);
        Pace { attack: (self.attack / 2).max(1), margin: self.margin * 3 / 4, attackers, ..self }
    }
}

const HARD: Pace = Pace {
    build: 200,
    sites: 40,
    military_sites: 40,
    attack: 100,
    attackers: 4,
    careful: false,
    margin: 100,
    promotes: false,
};

/// The levels, from weak to strong. The last three are those of Return to the Roots.
pub const LEVELS: [(&str, Pace); 4] = [
    ("beginner", Pace { build: 2000, sites: 6, military_sites: 1, attack: 6000, attackers: 2, margin: 200, ..HARD }),
    ("easy", Pace { build: 1000, attack: 2500, margin: 150, ..HARD }),
    ("normal", Pace { build: 400, attack: 750, margin: 120, promotes: true, ..HARD }),
    ("hard", Pace { careful: true, promotes: true, ..HARD }),
];

/// Things that are not in Return to the Roots (yet).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Looks for flags full of goods, and gives long roads there more flags or a shorter way.
    /// By tost11, see [`roads`].
    pub relieve_roads: bool,
}

/// The decisions. Each can be replaced.
#[derive(Clone, Copy)]
pub struct Style {
    /// How many of each building it wants, the finished ones included.
    pub wanted: fn(&Mind, View, &mut Wanted),
    /// Where to put a building, not far from a place.
    pub place: fn(&mut Mind, View, BuildingType, Pt) -> Option<Pt>,
    /// Which military building (or catapult) shall be near a place.
    pub military: fn(&mut Mind, View, Pt) -> Option<BuildingType>,
    /// Whom to attack and with how many soldiers. The targets are all within reach.
    pub target: fn(&mut Mind, View, &[army::Target]) -> Option<army::Attack>,
    /// What a new road costs, from its length and the way onwards to the next warehouse.
    pub road_cost: fn(new: u32, onwards: u32) -> u32,
    pub options: Options,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            wanted: plan::wanted,
            place: places::place,
            military: build::military,
            target: army::first_target,
            // Existing roads are better than new ones.
            road_cost: |new, onwards| 2 * new + onwards,
            options: Options::default(),
        }
    }
}

pub struct Aijh {
    about: About,
    style: Style,
}

impl Default for Aijh {
    fn default() -> Self {
        Self::new()
    }
}

impl Aijh {
    pub fn new() -> Self {
        let about = About {
            id: "aijh".into(),
            name: "Return to the Roots".into(),
            author: "Settlers Freaks".into(),
            text: "The computer player of Return to the Roots. Builds a broad economy and attacks when it can.".into(),
            tribes: tribes_of(&[GameId::S2, GameId::S1]),
            levels: LEVELS.map(|(name, _)| name.to_owned()).to_vec(),
            cheats: Vec::new(),
            choices: vec![Cheat::Sight],
            original: false,
        };
        Self::variant(about, Style::default())
    }

    /// The same with other decisions, under another name.
    pub fn variant(about: About, style: Style) -> Self {
        Self { about, style }
    }
}

impl Ai for Aijh {
    fn about(&self) -> &About {
        &self.about
    }

    fn has_tempers(&self) -> bool {
        true
    }

    fn begin(&self, seat: Seat, m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Mind::new(seat, m, memory, self.style))
    }
}

/// So much work in a tick, in nodes looked at. Most ticks need far less.
const WORK: u32 = 4000;
/// It looks around before it begins.
const IDLE: u32 = 10;
/// It waits so long for an order to show its effect. Some ticks pass in a network game.
const PATIENCE: u32 = 60;

/// An order that has been given, and what shows that it has been carried out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Awaited {
    Site(BuildingType),
    Road(Dir),
    Flag,
    /// The flag or building is gone.
    Gone,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Underway {
    pub at: Pt,
    pub what: Awaited,
    pub since: u32,
}

/// Something it has found out about the ground.
pub(crate) enum Lesson {
    FishedOut(Pt),
    MinedOut(Pt, ResourceKind),
}

/// One computer player at work. A [`Style`] gets it to decide something.
pub struct Mind {
    pub seat: Seat,
    /// Its number in the rules, from 0.
    pub me: u8,
    pub(crate) size: Size,
    pub pace: Pace,
    pub style: Style,
    pub chance: Chance,
    /// Its buildings and sites by kind.
    pub counts: Counts,
    pub wanted: Wanted,
    /// Something important has no place on the own land.
    pub must_expand: bool,

    pub(crate) ratings: Vec<Ratings>,
    pub(crate) reach: places::Reach,
    /// How many farms want each node for their fields.
    pub(crate) farmed: Sparse<u8>,
    pub(crate) known: Known,
    pub(crate) lessons: Vec<Lesson>,

    /// (These three are empty between two turns, see [`Notes`].)
    pub(crate) finder: Finder,
    pub(crate) roads: RoadFinder,
    pub(crate) walks: Walks,
    pub(crate) budget: Budget,

    pub(crate) build_jobs: Jobs<build::Build>,
    /// Flags that shall be joined to the roads.
    pub(crate) connect_jobs: Jobs<Pt>,
    pub(crate) underway: Vec<Underway>,
    pub(crate) events: VecDeque<Event>,
    /// The own buildings as they were when it looked last.
    pub(crate) buildings: BTreeMap<usize, news::Building>,
    /// An inland tower or fortress where soldiers are promoted.
    pub upgrade: Option<Pt>,
    /// What somebody else wants of it.
    pub steer: steer::Steer,
    /// So often in a row there was no place for a kind of building.
    pub(crate) no_place: Table<u32, BUILDINGS>,

    pub(crate) orders: Vec<Command>,
    pub(crate) last_tick: u32,
    pub(crate) ticks: u32,
}

/// What a savegame keeps. A later version may add another variant; what cannot be read is
/// forgotten, and the computer player looks at the match with fresh eyes.
#[derive(Serialize, Deserialize)]
enum Memory {
    V1 {
        chance: u64,
        ore: Vec<(u32, ResourceKind, u8)>,
        fished_out: Vec<u32>,
        /// By place in [`Worth::ALL`].
        avoided: Vec<(u8, u32)>,
        /// Kind of building and the place around which it is wanted.
        jobs: Vec<(BuildingType, u32)>,
    },
}

impl Mind {
    pub fn new(seat: Seat, m: &Match, memory: Option<&[u8]>, style: Style) -> Self {
        let level = usize::from(seat.level).clamp(1, LEVELS.len()) - 1;
        let size = m.s2().map(|s| s.world.size()).unwrap_or_default();
        let places = size.count();
        let mut mind = Self {
            seat,
            me: seat.player.saturating_sub(1),
            size,
            pace: LEVELS[level].1.with(seat.temper),
            style,
            chance: Chance(seat.seed),
            counts: Counts::default(),
            wanted: Wanted::default(),
            must_expand: false,
            ratings: Worth::ALL.map(|w| Ratings::new(places, w.radius())).into(),
            reach: places::Reach::new(places),
            farmed: Sparse::new(places),
            known: Known::default(),
            lessons: Vec::new(),
            finder: Finder::default(),
            roads: RoadFinder::default(),
            walks: Walks::default(),
            budget: Budget::new(WORK),
            build_jobs: Jobs::new(1000),
            connect_jobs: Jobs::new(1000),
            underway: Vec::new(),
            events: VecDeque::new(),
            buildings: BTreeMap::new(),
            upgrade: None,
            steer: steer::Steer::default(),
            no_place: Table::default(),
            orders: Vec::new(),
            last_tick: m.tick(),
            ticks: 0,
        };
        // Damaged or from another version: it does without.
        if let Some(memory) = memory.and_then(|bytes| bincode::deserialize(bytes).ok()) {
            mind.remember(memory);
        }
        mind
    }

    fn remember(&mut self, memory: Memory) {
        let size = self.size;
        let Memory::V1 { chance, ore, fished_out, avoided, jobs } = memory;
        let on_map = |at: u32| ((at as usize) < size.count()).then(|| size.point(at as usize));
        self.chance = Chance(chance);
        self.known = Known::from_numbers(size, &ore, &fished_out);
        for (which, at) in avoided {
            if let (Some(ratings), Some(p)) = (self.ratings.get_mut(usize::from(which)), on_map(at)) {
                ratings.avoid(size, p);
            }
        }
        for (typ, at) in jobs {
            if let Some(around) = on_map(at) {
                self.build_jobs.push(build::Build { typ, around, target: None });
            }
        }
    }

    fn to_memory(&self) -> Memory {
        let size = self.size;
        let number = |p: Pt| size.index(p) as u32;
        let (ore, fished_out) = self.known.to_numbers();
        let avoided = |(i, r): (usize, &Ratings)| r.avoided(size).map(|p| (i as u8, number(p))).collect::<Vec<_>>();
        Memory::V1 {
            chance: self.chance.0,
            ore,
            fished_out,
            avoided: self.ratings.iter().enumerate().flat_map(avoided).collect(),
            jobs: self.build_jobs.iter().filter(|j| j.target.is_none()).map(|j| (j.typ, number(j.around))).collect(),
        }
    }

    /// Gives an order.
    pub fn order(&mut self, order: Command) {
        self.orders.push(order);
    }

    /// Once every `interval` frames; every seat has its own moment, so that they do not all
    /// think at once.
    fn is_time(&self, v: View, interval: u32, shift: u32) -> bool {
        (v.now() + u32::from(self.me) * shift).is_multiple_of(interval)
    }

    pub(crate) fn update_wanted(&mut self, v: View) {
        let mut wanted = std::mem::take(&mut self.wanted);
        (self.style.wanted)(self, v, &mut wanted);
        // Two at a time, and only when the boards for them do not run out.
        let wood = [BuildingType::Woodcutter, BuildingType::Sawmill];
        let begun = wood.iter().all(|&typ| v.finished(typ) > 0);
        for &(typ, count) in self.steer.buildings.iter().filter(|(typ, _)| begun || wood.contains(typ)) {
            wanted[typ] = wanted[typ].max(count.min(v.finished(typ) + 2));
        }
        self.wanted = wanted;
    }

    fn turn(&mut self, v: View) {
        self.ticks += 1;
        if self.ticks == 1 {
            self.sit_down(v);
            self.share_out_goods();
        }
        if self.ticks <= IDLE {
            return;
        }
        if v.state().wants_castle(self.me) {
            // (when it takes the place of a person)
            if self.ticks % PATIENCE == IDLE + 1
                && let Some(at) = v.state().best_castle()
            {
                self.order(Command::PlaceCastle { at });
            }
            return;
        }
        if v.own().warehouses.is_empty() {
            // Without a warehouse nothing can be built any more.
            self.order(Command::Surrender);
            return;
        }
        let now = v.now();
        self.budget.next_tick();
        self.look_at_orders(v);
        if now.is_multiple_of(10) {
            self.compare_buildings(v);
        }
        self.counts = Counts::of(v);
        self.must_expand = self.has_to_expand(v, now > 500 && now.is_multiple_of(500));
        if now.is_multiple_of(100) {
            self.update_wanted(v);
        }
        self.handle_events(v);
        self.run_jobs(v);
        if !self.steer.peace && self.seat.temper != Temper::Peaceful {
            if self.is_time(v, self.pace.attack, 17) {
                self.try_to_attack(v);
            }
            // Not both at once.
            if (now + 41 + u32::from(self.me) * 17).is_multiple_of(self.pace.attack) {
                self.try_sea_attack(v);
            }
        }
        if self.pace.promotes && self.is_time(v, 73, 17) {
            self.look_after_promotions(v);
        }
        if self.is_time(v, 1500, 13) {
            self.check_expeditions(v);
            self.check_foresters(v);
            self.check_granite_mines(v);
        }
        if self.is_time(v, 150, 11) {
            self.choose_tools(v);
            self.choose_military_settings(v);
            self.check_sawmills(v);
        }
        if self.style.options.relieve_roads && self.is_time(v, 510, 13) {
            self.relieve_roads(v);
        }
        if self.is_time(v, self.pace.build, 7) {
            self.connect_lonely_sites(v);
            self.settle_warehouses(v);
            self.plan_buildings(v);
            if !v.sees_all() {
                self.survey(v);
            }
        }
    }
}

/// What searches write down on the way: up to 68 bytes for each node of the map. Nothing in it
/// is needed after a search, so all computer players of a thread share it.
#[derive(Default)]
struct Notes {
    finder: Finder,
    roads: RoadFinder,
    walks: Walks,
}

thread_local! {
    static NOTES: RefCell<Notes> = RefCell::default();
}

impl Mind {
    /// Takes the shared notes, or gives them back.
    fn swap_notes(&mut self) {
        NOTES.with_borrow_mut(|notes| {
            std::mem::swap(&mut notes.finder, &mut self.finder);
            std::mem::swap(&mut notes.roads, &mut self.roads);
            std::mem::swap(&mut notes.walks, &mut self.walks);
        });
    }

    /// Does something with the match as this player sees it. `None` if there is no such player.
    pub fn with_view<R>(&mut self, m: &Match, act: impl FnOnce(&mut Self, View) -> R) -> Option<R> {
        let state = m.s2().filter(|s| s.players.len() > usize::from(self.me))?;
        // The view looks into it as long as it lives; what is learned is added next time.
        let mut known = std::mem::take(&mut self.known);
        let size = state.world.size();
        for lesson in self.lessons.drain(..) {
            match lesson {
                Lesson::FishedOut(p) => known.fished_out(size, p, state.numbers().house(BuildingType::Fishery).radius),
                Lesson::MinedOut(p, kind) => known.mined_out(size, p, kind),
            }
        }
        self.swap_notes();
        let result = act(self, View::new(state, self.me, self.seat.sees_all, &known));
        self.swap_notes();
        self.known = known;
        Some(result)
    }

    /// The orders it has given since the last time.
    pub fn take_orders(&mut self) -> Vec<Order> {
        self.orders.drain(..).map(Order::from).collect()
    }
}

impl Brain for Mind {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        const SIGNS_AT_ONCE: usize = 64;
        if let Some(state) = m.s2().filter(|_| !self.seat.sees_all) {
            self.known.look(state, self.me, SIGNS_AT_ONCE);
        }
        self.with_view(m, |mind, view| {
            mind.hear(view, m.s2_news(mind.last_tick));
            mind.last_tick = m.tick();
            mind.turn(view);
        });
        self.take_orders()
    }

    fn memory(&self) -> Vec<u8> {
        bincode::serialize(&self.to_memory()).unwrap_or_default()
    }

    fn thoughts(&self) -> Vec<Thought> {
        let mut all = vec![Thought::Jobs(self.build_jobs.len() as u32)];
        all.extend(self.build_jobs.iter().next().map(|job| Thought::Next(job.typ, job.target.unwrap_or(job.around))));
        all.extend(self.must_expand.then_some(Thought::NeedsLand));
        let kinds = || BuildingType::ALL.into_iter();
        all.extend(kinds().filter(|&typ| self.no_place[typ] > 0).map(Thought::NoPlace));
        let missing = kinds().filter(|&typ| self.wanted[typ] > self.counts.all(typ));
        all.extend(missing.map(|typ| Thought::Wants(typ, self.counts.all(typ), self.wanted[typ])));
        all
    }

    fn plans(&self, m: &Match) -> Vec<String> {
        const MOST: usize = 12;
        let mut lines = Vec::new();
        let mut line = |what: &str, all: Vec<String>| {
            if !all.is_empty() {
                let more = if all.len() > MOST { " …" } else { "" };
                lines.push(format!("{what}: {}{more}", all[..all.len().min(MOST)].join(", ")));
            }
        };
        let place = |job: &build::Build| job.target.map_or_else(|| format!("near {:?}", job.around), |p| format!("at {p:?}"));
        line("builds", self.build_jobs.iter().map(|job| format!("{:?} {}", job.typ, place(job))).collect());
        let kinds = || BuildingType::ALL.into_iter();
        let missing = kinds().filter(|&typ| self.wanted[typ] > self.counts.all(typ));
        line("wants", missing.map(|typ| format!("{typ:?} {} of {}", self.counts.all(typ), self.wanted[typ])).collect());
        line("no place for", kinds().filter(|&typ| self.no_place[typ] > 0).map(|typ| format!("{typ:?}")).collect());
        line("roads from", self.connect_jobs.iter().map(|p| format!("{p:?}")).collect());
        if self.must_expand {
            lines.push("needs more land".into());
        }
        if let Some(p) = self.upgrade {
            lines.push(format!("soldiers are promoted at {p:?}"));
        }
        // its attacks are orders of a moment: what counts is who is on the way
        let marching = m.s2().map_or(0, |s| {
            let away = |o: &wusel_s2::object::Object| matches!(&o.kind, wusel_s2::object::Kind::Figure(f) if f.player == self.me && f.job.rank().is_some());
            s.objects().filter(|(_, o)| away(o)).count()
        });
        lines.push(format!("{marching} soldiers outside"));
        lines
    }
}

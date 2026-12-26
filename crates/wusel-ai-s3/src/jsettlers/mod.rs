// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The computer player of JSettlers.
//!
//! Every ten seconds it looks at its land, works out how many buildings of each kind the map
//! has room for, and builds the first one that is missing. Pioneers fetch what the land lacks,
//! soldiers guard it, and when there are more of them than the weakest enemy has, they attack.
//!
//! | Here | In JSettlers |
//! |---|---|
//! | [`Mind::think`] | `AiExecutor`, `WhatToDoAiFactory` |
//! | [`home`], [`world`] | `AiStatistics`, `PlayerStatistic` |
//! | [`plan`] | `AiMapInformation`, `AiBuildingConstants` |
//! | [`minister`] | `BuildingListEconomyMinister` |
//! | [`build`] | `WhatToDoAi` |
//! | [`shortage`], [`iron`] | new |
//! | [`sites`] | the `…ConstructionPositionFinder`s |
//! | [`pioneers`] | `PioneerAi`, `PioneerGroup`, the `…TargetFinder`s |
//! | [`explore`] | `WhatToDoAi.sendGeologists`; the rest is new |
//! | [`army`], [`healing`], [`regroup`] | the `ArmyModule`s |
//!
//! # Differences
//!
//! Its known faults are repaired, each by a switch in [`Fixes`], so that both ways can be
//! compared. Besides:
//!
//! | What | Here |
//! |---|---|
//! | Sight | without the cheat it knows only explored land, ore from the signs of its geologists, and those soldiers it has seen ([`explore`]) |
//! | Looking at the map | in small pieces, so that no tick takes long; the land of nobody once a minute instead of every ten seconds |
//! | One building every ten seconds | the same, but the places are searched in the ticks in between, one kind of building in each |
//! | A kind that finds no place | is left out for half a minute |
//! | The first towers are on different islands | it lives where most carriers are |
//! | An empty house | is one everybody has moved out of |
//! | Swordsmen sent to the site of a tower | left out, towers call them |
//! | Orders that change nothing | are not given again |
//! | How many a player is limited by | the same, for the weakest level only |
//!
//! What it still cannot do: ships, donkeys, trade, spells and catapults. The original does none
//! of these either.

pub mod army;
pub mod build;
pub mod explore;
pub mod healing;
pub mod home;
pub mod iron;
pub mod minister;
pub mod pioneers;
pub mod plan;
pub mod regroup;
pub mod shortage;
pub mod sites;
pub mod world;

use crate::mono::first_of;
use build::Wish;
use explore::Explorers;
use healing::Patients;
use home::{Census, Home};
use minister::{Goods, Share};
use pioneers::Pioneers;
use plan::PerKind;
use regroup::Guards;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::mem;
use wusel_ai::s3::{Known, View};
use wusel_match::ai::{About, Ai, Brain, Cheat, Seat, Temper, tribes_of};
use wusel_match::{GameId, Match, Order};
use wusel_s3::arena::BuildingId;
use wusel_s3::building::mine;
use wusel_s3::command::Command;
use wusel_s3::kinds::BuildingKind::{Farm, Fisher};
use wusel_s3::state::State;
use world::World;

/// How strong a level plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub name: &'static str,
    /// Of the weapon smiths there could be, and of the buildings for wood and stones.
    pub smiths: Share,
    pub industry: Share,
    /// No more buildings of a kind than its enemies have on average.
    pub like_enemies: bool,
    /// Attacks when its soldiers times this are more than those of the enemy, in tenths.
    pub eagerness: u32,
    /// So many out of ten wounded soldiers go to a hospital.
    pub healing: u32,
}

/// The levels, from weak to strong.
pub const LEVELS: [Level; 4] = [
    Level {
        name: "very easy",
        smiths: Share(1, 10),
        industry: Share(1, 5),
        like_enemies: true,
        eagerness: 11,
        healing: 0,
    },
    Level {
        name: "easy",
        smiths: Share(1, 4),
        industry: Share(1, 2),
        like_enemies: false,
        eagerness: 10,
        healing: 3,
    },
    Level {
        name: "hard",
        smiths: Share(1, 2),
        industry: Share(3, 4),
        like_enemies: false,
        eagerness: 9,
        healing: 7,
    },
    Level {
        name: "very hard",
        smiths: Share(1, 1),
        industry: Share(1, 1),
        like_enemies: false,
        eagerness: 8,
        healing: 10,
    },
];

pub(crate) const EASY: &Level = &LEVELS[1];

/// Where it does better than the original. Without any of them it plays like that one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fixes {
    /// Makes swords, spears and bows all the time. The original makes hardly anything but bows
    /// after its first ten swordsmen, but bowmen take no towers.
    pub mixed_army: bool,
    /// Marches only to where one can walk. The original also attacks across water, where nobody
    /// arrives.
    pub dry_marches: bool,
    /// Keeps other buildings off the fields of farms, the hives and the saplings of foresters.
    /// The original does so only for some of them, or if there is another place.
    pub keep_work_areas: bool,
    /// Builds towers from the beginning, where they win land. The original builds its first one
    /// with its third weapon smith, next to the one it has.
    pub early_towers: bool,
    /// Begins no more buildings than it has material, tools and work for, and keeps something
    /// for the next lumberjack, stonecutter, sawmill and forester. Limits diggers, bricklayers
    /// and pioneers, so that carriers and hammers are left. The original begins whatever is on
    /// its list, and may use up its stones before it has a stonecutter.
    pub measured_building: bool,
    /// Lumberjacks and stonecutters come before houses, where most trees are, and one more of
    /// them whenever planks or stones run out. Looks for what keeps its smiths from making
    /// weapons, see [`shortage`], and builds or orders that first; temples wait. Strong players
    /// begin with what an easy one builds. The original goes through its list, whatever happens.
    pub quick_start: bool,
    /// Sends the nearest soldiers to where some are needed, not the farthest.
    pub nearest_first: bool,
    /// Plans temples and the first buildings on small maps, too. The original mixes temples up
    /// with gem mines there, or plans nothing at all.
    pub right_counts: bool,
    /// Puts fishers where most fish are, tears down empty mines and fishers who catch nothing,
    /// and digs no mine where there is next to nothing.
    pub clear_used_up: bool,
    /// Gives coal miners bread and iron miners meat, which last them five times as long as other
    /// food, and has the first of both made as soon as there are mines. Fish is for whoever makes
    /// what the smiths lack. The original gives everybody the same and has pigs late, see [`iron`].
    pub right_food: bool,
    /// Makes only tools somebody needs for food, wood or ore while there is little iron, not
    /// more shovels and hammers for the sites.
    pub saves_iron: bool,
    /// Without coal or iron in its land it goes there first, before trees and more stones.
    pub ore_first: bool,
    /// Builds a tower beside mines that none holds, and sends pioneers first to land that is cut
    /// off with buildings on it. Otherwise pioneers of an enemy take the way to the mines, and
    /// whatever is dug there stays there.
    pub holds_mines: bool,
    /// Without any stonecutter nor stones in its land it sends pioneers for some, however few
    /// carriers are left. The original always keeps ten of them, and may stand still for ever.
    pub gets_stones: bool,
    /// Builds houses as soon as all carriers are busy. The original waits for its eighth
    /// lumberjack or its first weapon smith, and until then its goods may lie where they are made.
    pub gets_carriers: bool,
    /// Without room for a waterworks beside the rivers in its land it goes on to where there is more
    /// water, or fish. Otherwise it waits for bread and meat for ever, with a mill and a baker.
    pub finds_water: bool,
    /// Builds more farms than planned while miners are hungry and there is no corn. The plan counts
    /// on fishers, who empty the water, and on more corn from every farm than it brings.
    pub grows_corn: bool,
    /// The more soldiers it has, the less it waits for being superior. In the original two who are
    /// as strong as each other stand there for hours with hundreds of soldiers.
    pub breaks_peace: bool,
}

/// Every switch by its name, for programs that compare them.
pub const SWITCHES: [(&str, fn(&mut Fixes) -> &mut bool); 18] = [
    ("mixed_army", |f| &mut f.mixed_army),
    ("dry_marches", |f| &mut f.dry_marches),
    ("keep_work_areas", |f| &mut f.keep_work_areas),
    ("early_towers", |f| &mut f.early_towers),
    ("measured_building", |f| &mut f.measured_building),
    ("quick_start", |f| &mut f.quick_start),
    ("nearest_first", |f| &mut f.nearest_first),
    ("right_counts", |f| &mut f.right_counts),
    ("clear_used_up", |f| &mut f.clear_used_up),
    ("right_food", |f| &mut f.right_food),
    ("saves_iron", |f| &mut f.saves_iron),
    ("ore_first", |f| &mut f.ore_first),
    ("holds_mines", |f| &mut f.holds_mines),
    ("gets_stones", |f| &mut f.gets_stones),
    ("gets_carriers", |f| &mut f.gets_carriers),
    ("finds_water", |f| &mut f.finds_water),
    ("grows_corn", |f| &mut f.grows_corn),
    ("breaks_peace", |f| &mut f.breaks_peace),
];

impl Fixes {
    pub const ALL: Self = Self::with(true);
    pub const NONE: Self = Self::with(false);

    /// All but these.
    pub fn without(names: &[&str]) -> Self {
        let mut fixes = Self::ALL;
        SWITCHES.iter().filter(|s| names.contains(&s.0)).for_each(|s| *s.1(&mut fixes) = false);
        fixes
    }

    const fn with(on: bool) -> Self {
        Self {
            mixed_army: on,
            dry_marches: on,
            keep_work_areas: on,
            early_towers: on,
            measured_building: on,
            quick_start: on,
            nearest_first: on,
            right_counts: on,
            clear_used_up: on,
            right_food: on,
            saves_iron: on,
            ore_first: on,
            holds_mines: on,
            gets_stones: on,
            gets_carriers: on,
            finds_water: on,
            grows_corn: on,
            breaks_peace: on,
        }
    }
}

impl Default for Fixes {
    fn default() -> Self {
        Self::ALL
    }
}

pub struct JSettlers {
    about: About,
    fixes: Fixes,
}

impl Default for JSettlers {
    fn default() -> Self {
        Self::new()
    }
}

impl JSettlers {
    pub fn new() -> Self {
        let about = About {
            id: "jsettlers".into(),
            name: "JSettlers".into(),
            author: "codingberlin and the JSettlers team".into(),
            text: "The computer player of JSettlers. It builds a big economy first and comes with \
                   a big army later."
                .into(),
            tribes: tribes_of(&[GameId::S3]),
            levels: LEVELS.map(|l| l.name.to_owned()).into(),
            cheats: Vec::new(),
            choices: vec![Cheat::Sight],
            original: false,
        };
        Self { about, fixes: Fixes::default() }
    }

    /// The same with another id and other switches, to compare them.
    pub fn variant(id: &str, fixes: Fixes) -> Self {
        let mut ai = Self::new();
        ai.about.id = id.into();
        ai.about.name = format!("JSettlers ({id})");
        ai.fixes = fixes;
        ai
    }
}

impl Ai for JSettlers {
    fn about(&self) -> &About {
        &self.about
    }

    fn has_tempers(&self) -> bool {
        true
    }

    fn begin(&self, seat: Seat, _: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        Box::new(Mind::new(seat, self.fixes, memory))
    }
}

/// Times in milliseconds of the game: what has to happen soon, and everything else.
const LIGHT: u32 = 1_000;
const HEAVY: u32 = 10_000;
/// Tiles of the own land to look at in a tick.
const TILES: i32 = 3_000;

/// When the player begins to act: one after the other, so that not all think in the same tick, but
/// also of a crowd the last one after half a minute.
fn turn(v: View) -> u32 {
    1250.min(30_000 / v.state().players.len().max(1) as u32) * u32::from(v.me())
}

/// What it is doing. In every tick there is time for a part of it only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    #[default]
    Rest,
    Look,
    Clear,
    Pioneers,
    Army,
    Explore,
    Build,
}

/// One computer player, with everything it remembers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mind {
    /// From 0.
    me: u8,
    level: u8,
    sees_all: bool,
    #[serde(skip)]
    fixes: Fixes,
    #[serde(skip)]
    temper: Temper,
    /// For [`wusel_ai::chance::Chance`].
    chance: u64,
    known: Known,
    world: World,
    home: Home,
    /// The own land while it is looked at again.
    looking: Home,
    phase: Phase,
    next_light: u32,
    next_heavy: u32,
    /// How many of each building there may be in the end.
    counts: PerKind,
    goods: Option<Goods>,
    wishes: VecDeque<Wish>,
    /// All of them at the beginning of the last round: only for [`Brain::plans`].
    #[serde(skip)]
    wanted: VecDeque<Wish>,
    /// What found no place, and until when it is not tried again.
    pauses: Vec<(Wish, u32)>,
    pioneers: Pioneers,
    explorers: Explorers,
    patients: Patients,
    guards: Guards,
    /// When each fisher had a fish the last time.
    catches: BTreeMap<BuildingId, u32>,
    /// It has told its soldiers to attack.
    attacks: bool,
}

/// What decisions are made on.
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub v: View<'a>,
    pub home: &'a Home,
    pub world: &'a World,
    pub census: &'a Census<'a>,
}

#[derive(Serialize, Deserialize)]
enum Memory {
    V1(Mind),
}

impl Mind {
    /// Goes on with `memory`; if that cannot be read, it begins anew with what is there.
    pub fn new(seat: Seat, fixes: Fixes, memory: Option<&[u8]>) -> Self {
        let me = seat.player.saturating_sub(1);
        let level = seat.level.clamp(1, LEVELS.len() as u8);
        let old = memory.and_then(|m| bincode::deserialize(m).ok());
        if let Some(Memory::V1(mut old)) = old
            && old.counts.fits()
        {
            return Self { me, level, sees_all: seat.sees_all, fixes, temper: seat.temper, ..old };
        }
        Self {
            me,
            level,
            sees_all: seat.sees_all,
            fixes,
            temper: seat.temper,
            chance: seat.seed,
            known: Known::default(),
            world: World::default(),
            home: Home::default(),
            looking: Home::default(),
            phase: Phase::Rest,
            next_light: 0,
            next_heavy: 0,
            counts: PerKind::default(),
            goods: None,
            wishes: VecDeque::new(),
            wanted: VecDeque::new(),
            pauses: Vec::new(),
            pioneers: Pioneers::default(),
            explorers: Explorers::default(),
            patients: Patients::new(),
            guards: Guards::new(),
            catches: BTreeMap::new(),
            attacks: false,
        }
    }

    pub fn level(&self) -> &'static Level {
        &LEVELS[usize::from(self.level).clamp(1, LEVELS.len()) - 1]
    }

    /// Whether its soldiers are on the way to an enemy.
    pub fn attacks(&self) -> bool {
        self.attacks
    }

    fn act(&mut self, state: &State) -> Vec<Command> {
        let mut commands = Vec::new();
        if self.phase == Phase::Rest && state.now >= self.next_heavy {
            learn(&mut self.known, state, self.me);
        }
        if state.now >= self.next_light {
            shortage::watch_fishers(state, self.me, &mut self.catches, &mut self.known);
        }
        let known = mem::take(&mut self.known);
        if let Some(v) = View::new(state, self.me, self.sees_all, &known).filter(|v| !v.own().lost) {
            self.go_on(v, &mut commands);
        }
        self.known = known;
        commands
    }

    fn go_on(&mut self, v: View, commands: &mut Vec<Command>) {
        let now = v.now();
        if self.world.is_for_another(v.size()) {
            self.world = World::new(v.size());
        }
        self.world.look(v);
        // not everybody at the same time
        if self.next_light == 0 {
            self.next_light = now + turn(v) * 2 / 25 + 1;
            self.next_heavy = now + turn(v) + 1;
        }
        if now >= self.next_light {
            self.next_light = now + LIGHT;
            self.heal(v, commands);
        }
        if self.phase == Phase::Rest {
            if now >= self.next_heavy && self.world.is_complete() {
                self.next_heavy = now + HEAVY;
                self.looking = Home::begin(v, &self.home);
                self.phase = Phase::Look;
            }
            return;
        }
        // without any building there is nothing to do but to hope
        let Some(census) = Census::new(v) else { return self.phase = Phase::Rest };
        if self.phase == Phase::Look {
            self.looking.look(v, census.base, TILES);
            if self.looking.is_complete() {
                self.home = mem::take(&mut self.looking);
                self.phase = Phase::Clear;
            }
            return;
        }
        let (home, world) = (mem::take(&mut self.home), mem::take(&mut self.world));
        self.decide(&Scene { v, home: &home, world: &world, census: &census }, commands);
        (self.home, self.world) = (home, world);
    }

    fn decide(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        self.phase = match self.phase {
            Phase::Clear => {
                self.plan(s);
                commands.extend(self.clear(s));
                if self.fixes.measured_building {
                    build::limit_builders(s, self.spares_iron(s), commands);
                    build::hurry(s, commands);
                }
                self.share_alike(s, commands);
                self.share_food(s, commands);
                if self.fixes.quick_start {
                    let first_farms = if self.fixes.saves_iron { iron::FIRST_FARMS } else { 0 };
                    shortage::order_tools(s, first_farms, self.most_farms(), commands);
                }
                Phase::Pioneers
            }
            Phase::Pioneers => {
                self.command_pioneers(s, commands);
                Phase::Army
            }
            Phase::Army => {
                self.command_army(s, commands);
                Phase::Explore
            }
            Phase::Explore => {
                self.explorers.explore(s, &BTreeSet::new(), commands);
                self.wish(s);
                self.wanted.clone_from(&self.wishes);
                Phase::Build
            }
            _ => {
                commands.extend(self.build(s));
                if self.wishes.is_empty() { Phase::Rest } else { Phase::Build }
            }
        };
    }
}

/// Remembers what the player sees now.
pub fn learn(known: &mut Known, state: &State, me: u8) {
    known.look(state, me);
    for b in state.buildings.iter().filter(|b| b.player == me && b.is_finished() && b.cannot_work) {
        if b.kind == Fisher && !known.is_fished_out(b.work_center) {
            known.fished_out(b.work_center, state.numbers().house_of(b.people, b.kind).radius);
        } else if let Some((resource, _)) = b.kind.mined() {
            known.mined_out(mine::reach(b.data(), b.pos, state.numbers()).into_iter(), resource);
        }
    }
}

impl Brain for Mind {
    fn think(&mut self, m: &Match) -> Vec<Order> {
        let Some(state) = m.s3() else { return Vec::new() };
        self.act(state).into_iter().map(Order::from).collect()
    }

    fn memory(&self) -> Vec<u8> {
        bincode::serialize(&Memory::V1(self.clone())).unwrap_or_default()
    }

    fn plans(&self, _m: &Match) -> Vec<String> {
        let mut lines = vec![format!("{:?}", self.phase)];
        if !self.wanted.is_empty() {
            lines.push(format!("wants: {}", first_of(self.wanted.iter())));
        }
        if !self.pauses.is_empty() {
            lines.push(format!("no place for: {}", first_of(self.pauses.iter().map(|p| p.0))));
        }
        lines.push(if self.attacks { "its soldiers attack" } else { "its soldiers wait" }.into());
        lines
    }
}

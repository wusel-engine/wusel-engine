// Copyright (c) 2026 Marian (meue)
//
// Ported from monogameSettlers (https://github.com/meue/monogameSettlers), commit 95df2da3d0d2
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! The computer players of monoSettlers.
//!
//! Every second they look at who is where, follow their fights, and build at most one
//! building: first what is missing right now, then the next one of their list, then more of
//! whatever others have been waiting for. Towers go towards what the land lacks. Who guards
//! what, and how they attack, is what makes them different, see [`characters`].
//!
//! | Here | In monoSettlers (`Homestead.Simulation/Ai`) |
//! |---|---|
//! | [`Mind`] | `AiPlayer` |
//! | [`characters`] | `ai.json`, `AiCharacter`, `EarlyArmyTrait` |
//! | [`economy`], [`food`], [`growth`], [`expand`] | `AiPlayer`, `AiPlayer.Smiths`, `AiPlayer.Growth`, `MapSurvey` |
//! | [`field`], [`strikes`] | `AiPlayer.Military`, `AiPlayer.Allies` |
//! | [`campaign`] | `AiPlayer.Campaign`, `AiPlayer.Superiority`, `PincerTrait`, `WavesTrait` |
//! | [`tactics`], [`magic`] | `AiPlayer.Tactics`, `AiPlayer.Magic`, `SummonerTrait` |
//! | [`guard`], [`formation`], [`thief`] | the other traits |
//!
//! # Differences
//!
//! | What | Here |
//! |---|---|
//! | Sight | without the cheat it knows only explored land and those soldiers it sees. It takes all of them to be healthy and as well paid as its own, and every tower to be full |
//! | Exploring | new, as in [`crate::jsettlers::explore`] |
//! | Numbers | prices, times, soldiers and spells are those of the match, whatever they are |
//! | Where buildings stand | as in [`crate::jsettlers::sites`], for the rules are the same ones |
//! | Big temple | after the first small one, which our rules make more of |
//! | Mines | three for coal and two for iron at once, for miners bring a meal along |
//! | Food | fishers, bread and meat with the first mines, and every mine gets the food its miners like best |
//! | Shares of goods | its own ones for everything, whatever a match begins with |
//! | Building material | lumberjacks and stonecutters before all others, and more as soon as there is too little |
//! | Garrisons | towers far from any enemy are full only while there are soldiers to spare |
//! | Tools, bricklayers | ordered and limited as in [`crate::jsettlers::shortage`] |
//! | Decisions | in several ticks, so that none takes long |
//! | Pioneers | carriers without work take land |
//! | Mana | with the first weapons, and twice as much of it |
//! | Attacks | as soon as the first weapons have become soldiers, with most of the army, on towers close to the own land first, and on somebody at home only when the whole army is stronger |
//! | Strength | the root of health times damage, for that is what adds up in a fight of many |
//! | Raids | only on enemies who have no more soldiers than itself, as far as it knows, and without the cheat not on their own land |
//! | Weapons | mostly swords or what the pikemen carry, whichever is worth more by the numbers of the match, and bows |
//! | Spells | soldiers become better without paying for it, so mana is for spells from the beginning; the peoples of The Settlers IV have spells of their own |
//! | Peoples | those of The Settlers IV build like the native one that needs as much wood and stone, and have the character that fits them |
//! | Defence at home | begins when it is as strong as the attackers, not only when it is stronger |
//!
//! What it cannot do: ships, donkeys, trade and machines of war. The original does none of these
//! either. The original's offers of alliances and its chat are left out.

pub mod campaign;
pub mod characters;
pub mod economy;
pub mod expand;
pub mod field;
pub mod food;
pub mod formation;
pub mod growth;
pub mod guard;
pub mod magic;
pub mod strikes;
pub mod tactics;
pub mod thief;

use crate::jsettlers::Scene;
use crate::jsettlers::explore::Explorers;
use crate::jsettlers::home::{Census, Home};
use crate::jsettlers::world::World;
use crate::jsettlers::{learn, shortage};
use campaign::War;
use characters::{Character, Habit, STANDARD};
use economy::Books;
use field::{Field, Post};
use growth::Growth;
use guard::Guards;
use magic::Magic;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::mem;
use strikes::Strikes;
use tactics::Care;
use thief::Thieves;
use wusel_ai::s3::{Known, View};
use wusel_match::ai::{About, Ai, Brain, Cheat, Seat, Temper, tribes_of};
use wusel_match::{GameId, Match, Order};
use wusel_s3::arena::BuildingId;
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::{BuildingKind, People};
use wusel_s3::state::State;

/// How strong a level plays. The original has only one, which is `hard`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Level {
    pub name: &'static str,
    /// Milliseconds between two decisions.
    pub pause: u32,
    /// Fewest and most building sites at the same time; between them the character decides.
    pub sites: (u32, u32),
    /// Sites of towers at the same time.
    pub towers: u32,
    /// So much of the list of buildings it builds, in percent.
    pub list: usize,
    /// Builds more of what others have been waiting for so many milliseconds; 0: never.
    pub window: u32,
    /// Plays with the habits of its character.
    pub habits: bool,
    /// It wants to be so much stronger than the character does, in percent.
    pub caution: u32,
    /// Attacks no towers in the first minutes.
    pub calm: u32,
}

/// The levels, from weak to strong.
pub const LEVELS: [Level; 4] = [
    Level {
        name: "very easy",
        pause: 5_000,
        sites: (1, 1),
        towers: 1,
        list: 40,
        window: 0,
        habits: false,
        caution: 200,
        calm: 40,
    },
    Level {
        name: "easy",
        pause: 2_500,
        sites: (2, 2),
        towers: 1,
        list: 70,
        window: 0,
        habits: false,
        caution: 150,
        calm: 20,
    },
    Level {
        name: "hard",
        pause: 1_000,
        sites: (0, 99),
        towers: 1,
        list: 100,
        window: 120_000,
        habits: true,
        caution: 100,
        calm: 0,
    },
    Level {
        name: "very hard",
        pause: 500,
        sites: (8, 99),
        towers: 2,
        list: 100,
        window: 60_000,
        habits: true,
        caution: 90,
        calm: 0,
    },
];

/// The id of the one that plays another character with every people.
pub const BY_TRIBE: &str = "monosettlers";

pub struct Mono {
    about: About,
    /// `None`: the one its people have in the original.
    character: Option<&'static Character>,
}

impl Mono {
    pub fn new(character: &'static Character) -> Self {
        Self { about: about(character.id, character.name, character.text), character: Some(character) }
    }

    pub fn by_tribe() -> Self {
        let text = "Plays every tribe in its own way: Legion with the Romans, Hothead with the Egyptians, Unyielding \
                    with the Asians and Skirmisher with the Amazons. Weaker than JSettlers on the same level.";
        Self { about: about(BY_TRIBE, "monoSettlers", text), character: None }
    }

    /// All of them, in the order in which they are offered.
    pub fn all() -> impl Iterator<Item = Self> {
        [Self::by_tribe()].into_iter().chain(characters::ALL.into_iter().map(Self::new))
    }
}

fn about(id: &str, name: &str, text: &str) -> About {
    About {
        id: id.into(),
        name: name.into(),
        author: "Marian (meue), monoSettlers".into(),
        text: text.into(),
        tribes: tribes_of(&[GameId::S3]),
        levels: LEVELS.map(|l| l.name.to_owned()).into(),
        cheats: Vec::new(),
        choices: vec![Cheat::Sight],
        original: false,
    }
}

impl Ai for Mono {
    fn about(&self) -> &About {
        &self.about
    }

    fn has_tempers(&self) -> bool {
        true
    }

    fn begin(&self, seat: Seat, m: &Match, memory: Option<&[u8]>) -> Box<dyn Brain> {
        let player = m.s3().and_then(|s| s.players.get(usize::from(seat.player.saturating_sub(1))));
        let people = player.map_or(People::Roman, |p| p.people);
        let character = self.character.unwrap_or_else(|| characters::of_people(people));
        Box::new(Mind::new(seat, character, memory))
    }
}

/// How often the own land is looked at, and how many tiles of it in a tick.
const LOOK: u32 = 10_000;
const TILES: i32 = 3_000;

/// What it is doing. In every tick there is time for a part of it only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Phase {
    #[default]
    Rest,
    /// What is there to build?
    Wish,
    /// Looks for a place for the first wish.
    Build,
    Expand,
    /// What needs no more than a look every ten seconds.
    Tidy,
}

fn standard() -> &'static Character {
    &STANDARD
}

/// One computer player, with everything it remembers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mind {
    /// From 0.
    me: u8,
    level: u8,
    sees_all: bool,
    #[serde(skip, default = "standard")]
    character: &'static Character,
    #[serde(skip)]
    temper: Temper,
    /// For [`wusel_ai::chance::Chance`].
    chance: u64,
    known: Known,
    world: World,
    home: Home,
    /// The own land while it is looked at again.
    looking: Option<Home>,
    /// Where the economy is.
    center: Option<Pos>,
    phase: Phase,
    next_think: u32,
    next_look: u32,
    /// The land was looked at again since the last [`Phase::Tidy`].
    is_new: bool,
    books: Books,
    growth: Growth,
    wishes: VecDeque<BuildingKind>,
    /// All of them at the beginning of the last round: only for [`Brain::plans`].
    #[serde(skip)]
    wanted: VecDeque<BuildingKind>,
    explorers: Explorers,
    /// Nobody could go into another tower.
    needs_soldiers: bool,
    /// When each fisher had a fish the last time.
    catches: BTreeMap<BuildingId, u32>,
    post: Post,
    strikes: Strikes,
    war: War,
    care: Care,
    guards: Guards,
    magic: Magic,
    thieves: Thieves,
}

#[derive(Serialize, Deserialize)]
enum Memory {
    V1(Mind),
}

impl Mind {
    /// Goes on with `memory`; if that cannot be read, it begins anew with what is there.
    pub fn new(seat: Seat, character: &'static Character, memory: Option<&[u8]>) -> Self {
        let me = seat.player.saturating_sub(1);
        let level = seat.level.clamp(1, LEVELS.len() as u8);
        if let Some(Memory::V1(old)) = memory.and_then(|m| bincode::deserialize(m).ok()) {
            return Self { me, level, sees_all: seat.sees_all, character, temper: seat.temper, ..old };
        }
        Self {
            me,
            level,
            sees_all: seat.sees_all,
            character,
            temper: seat.temper,
            chance: seat.seed,
            known: Known::default(),
            world: World::default(),
            home: Home::default(),
            looking: None,
            center: None,
            phase: Phase::Rest,
            next_think: 0,
            next_look: 0,
            is_new: false,
            books: Books::default(),
            growth: Growth::default(),
            wishes: VecDeque::new(),
            wanted: VecDeque::new(),
            explorers: Explorers::default(),
            needs_soldiers: false,
            catches: BTreeMap::new(),
            post: Post::default(),
            strikes: Strikes::default(),
            war: War::default(),
            care: Care::default(),
            guards: Guards::default(),
            magic: Magic::default(),
            thieves: Thieves::default(),
        }
    }

    pub fn level(&self) -> &'static Level {
        &LEVELS[usize::from(self.level).clamp(1, LEVELS.len()) - 1]
    }

    fn has(&self, habit: Habit) -> bool {
        // what is built first is no question of cleverness
        self.character.has(habit) && (self.level().habits || habit == Habit::EarlyArmy)
    }

    /// Whether its soldiers are on the way to a tower of an enemy.
    pub fn attacks(&self) -> bool {
        self.war.is_on()
    }

    fn act(&mut self, state: &State) -> Vec<Command> {
        let mut commands = Vec::new();
        if state.now >= self.next_look {
            learn(&mut self.known, state, self.me);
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
        if self.next_think == 0 {
            self.next_think = now + 50 * u32::from(self.me) + 1;
            self.next_look = now + 1250 * u32::from(self.me) + 1;
        }
        self.look(v);
        let thinks = self.phase == Phase::Rest;
        if thinks && now < self.next_think {
            return;
        }
        // without any building there is nothing to do but to hope
        let Some(census) = Census::new(v) else {
            self.next_think = now + self.level().pause;
            return self.phase = Phase::Rest;
        };
        self.center = Some(census.center);
        let (home, world) = (mem::take(&mut self.home), mem::take(&mut self.world));
        let s = Scene { v, home: &home, world: &world, census: &census };
        if thinks {
            self.next_think = now + self.level().pause;
            self.fight(&s, commands);
            self.growth.note(&s, self.level().window);
            let is_known = home.room.area.count() > 0;
            self.phase = if is_known { Phase::Wish } else { Phase::Rest };
        } else {
            self.decide(&s, commands);
        }
        (self.home, self.world) = (home, world);
    }

    /// Looks at a part of the own land.
    fn look(&mut self, v: View) {
        let Some(center) = self.center else {
            self.center = Census::new(v).map(|c| c.center);
            return;
        };
        if self.looking.is_none() && v.now() >= self.next_look && self.world.is_complete() {
            self.next_look = v.now() + LOOK;
            self.looking = Some(Home::begin(v, &self.home));
        }
        let Some(mut looking) = self.looking.take() else { return };
        looking.look(v, v.reader().partition_at(center), TILES);
        if looking.is_complete() {
            self.home = looking;
            self.is_new = true;
        } else {
            self.looking = Some(looking);
        }
    }

    fn decide(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        self.phase = match self.phase {
            Phase::Wish => {
                self.wishes = self.wish(s);
                self.wanted.clone_from(&self.wishes);
                if self.wishes.is_empty() { Phase::Expand } else { Phase::Build }
            }
            Phase::Build => {
                self.build(s, commands);
                if self.wishes.is_empty() { Phase::Expand } else { Phase::Build }
            }
            Phase::Expand => {
                self.expand(s, commands);
                if mem::take(&mut self.is_new) { Phase::Tidy } else { Phase::Rest }
            }
            _ => {
                self.tidy(s, commands);
                Phase::Rest
            }
        };
    }

    /// Everything about soldiers, in the order of what is most important.
    fn fight(&mut self, s: &Scene, commands: &mut Vec<Command>) {
        let f = Field::new(*s);
        let mut free = f.soldiers.clone();
        self.post.forget(&f);
        self.tend_wounded(&f, &mut free);
        self.staff(&f, &mut free, commands);
        self.follow_strikes(&f, &mut free);
        self.follow_campaign(&f, &mut free);
        if !s.v.reader().peace() {
            self.defend(&f, &mut free);
            self.raid(&f, &mut free);
        }
        self.begin_campaign(&f, &mut free);
        self.send_to_hospital(&f, &mut free);
        self.guard(&f, &free);
        self.command_mages(&f, commands);
        self.command_thieves(&f, commands);
        self.post.deliver(commands);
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

    fn plans(&self, m: &Match) -> Vec<String> {
        let Some(state) = m.s3() else { return Vec::new() };
        let mut lines = vec![format!("{}, {:?}", self.character.name, self.phase)];
        if !self.wanted.is_empty() {
            lines.push(format!("wants: {}", first_of(self.wanted.iter())));
        }
        if let Some(house) = self.books.wants_house {
            lines.push(format!("saves for: {house:?}"));
        }
        if !self.books.no_place.is_empty() {
            lines.push(format!("no place for: {}", first_of(self.books.no_place.keys())));
        }
        if self.needs_soldiers {
            lines.push("has no soldiers for another tower".into());
        }
        lines.extend(self.war.plans(state));
        for s in self.strikes.list.iter().take(MOST_PLANS) {
            lines.push(format!("{} soldiers against {} at ({}, {})", s.members.len(), s.targets.len(), s.at.x, s.at.y));
        }
        lines
    }
}

/// So many of a kind are told in [`Brain::plans`].
pub(crate) const MOST_PLANS: usize = 12;

pub(crate) fn first_of<T: std::fmt::Debug>(all: impl ExactSizeIterator<Item = T>) -> String {
    let more = if all.len() > MOST_PLANS { " …" } else { "" };
    let first: Vec<String> = all.take(MOST_PLANS).map(|t| format!("{t:?}")).collect();
    first.join(", ") + more
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_an_id_of_its_own() {
        let mut ids: Vec<String> = Mono::all().map(|ai| ai.about.id).collect();
        assert_eq!(ids.len(), 7);
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 7);
        assert!(Mono::all().all(|ai| ai.about.cheats.is_empty() && !ai.about.text.is_empty()));
    }
}

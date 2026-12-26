// SPDX-License-Identifier: GPL-3.0-or-later

//! The whole game in one value, and the way to change it.
//!
//! [`State`] is plain data. The rules are methods of [`World`], which is a
//! `State` together with the land. Where the land lives is not their business:
//!
//! * A state of its own has its land inside: [`State::step`],
//!   [`State::apply`] and [`State::with`] use it.
//! * On a land shared with other games the caller brings it along:
//!   [`State::step_on`], [`State::apply_on`], [`State::with_ground`].

use crate::agreed::Agreed;
use crate::save_layout;
use crate::arena::{Arena, BuildingId, MovableId, PartitionId};
use crate::building::{Building, Part};
use crate::command::{Command, CommandError};
use crate::crowd::Crowd;
use crate::data;
use crate::economy::Economy;
use crate::economy::settings::Settings;
use crate::fog::Fog;
use crate::geo::Pos;
use crate::goals::{self, Goals};
use crate::ground::{Ground, Standing};
use crate::history::History;
use crate::kinds::{BuildingKind, MovableKind, People};
use crate::land::S3Ground;
use crate::mono;
use crate::movable::{self, Movable};
use crate::notify::{Fight, Notice};
use crate::numbers::Numbers;
use crate::objects::Objects;
use crate::player::{MAX_PLAYERS, Player};
use crate::rng::Rng;
use crate::read::Reader;
use crate::timer::{SLICE, Task, Timer};
use crate::war::War;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::Write;
use wusel_players::Handicap;
use wusel_stats::Changes;
use wusel_threads::pieces::Pieces;

/// Largest width and height of a map: as far as numbers for places go ([`crate::geo::Pos`]).
pub const MAX_SIZE: i32 = i16::MAX as i32;

/// Rules that can be switched. The default is how JSettlers plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Options {
    pub fog: bool,
    /// Players without a finished tower or castle lose.
    pub players_lose: bool,
    /// The last team that is left wins. Off when players of other games are in
    /// the match: then the match has to decide. Missions have [`Goals`]
    /// instead.
    pub last_team_wins: bool,
    /// Players may make alliances and end them, also those of their team.
    pub treaties: bool,
    /// The economy, or the war and the magic, with the balancing of monoSettlers:
    /// see [`crate::mono`]. Has to be set before the game begins.
    pub mono_economy: bool,
    pub mono_military: bool,
    /// Everybody is quicker on trails.
    pub fast_trails: bool,
    /// Everybody walks as in the first versions of these rules, a third faster
    /// than in the original.
    pub quick_steps: bool,
    /// Players can say how much of a good they want in stock, see
    /// [`crate::economy::targets`].
    pub stock_targets: bool,
    /// The peoples of the game itself may build a mine for stones. Only for land with
    /// granite in its mountains. Has to be set before the game begins.
    pub stone_mine: bool,
    /// Who carries what first: 0 as in the original, 1 balanced, see `wusel_haul`.
    pub transport_order: u8,
    /// Signs of geologists stay until somebody builds there.
    pub signs_stay: bool,
    /// What the players agreed on before the match.
    pub agreed: Agreed,
}

impl Options {
    /// The usual numbers, whatever was chosen ([`crate::mono`]). The pace stays.
    pub fn without_bases(&mut self) {
        (self.mono_economy, self.mono_military, self.fast_trails) = (false, false, false);
    }
}

impl Default for Options {
    fn default() -> Self {
        Options { fog: true, players_lose: true, last_team_wins: true, treaties: false, mono_economy: false, mono_military: false, fast_trails: false, quick_steps: false, stock_targets: false, stone_mine: false, transport_order: 0, signs_stay: false, agreed: Agreed::default() }
    }
}

/// A game of The Settlers III.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub options: Options,
    size: (i32, i32),
    /// Milliseconds since the start.
    pub now: u32,
    pub(crate) rng: Rng,
    pub(crate) timer: Timer,
    pub players: Vec<Player>,
    /// What has to be done in a mission; `None` in ordinary games.
    pub goals: Option<Goals>,
    pub movables: Arena<Movable>,
    pub buildings: Arena<Building>,
    pub objects: Objects,
    pub economy: Economy,
    pub war: War,
    pub(crate) fog: Fog,
    /// Changes when land changes hands, so that borders are drawn anew.
    pub border_changes: u32,
    /// Describes the behaviour trees the game was saved with.
    trees: Vec<u64>,
    /// The land, if it is not shared.
    land: Option<S3Ground>,
    /// The numbers of buildings and units.
    pub(crate) numbers: Numbers,
    /// Fights going on, so that each is told once.
    pub(crate) fights: Vec<Fight>,
    pub(crate) history: History,
    /// The base of the numbers, as it was when the game began: a later version may
    /// have another one. What people changed is in `numbers`.
    pub(crate) base: Changes,
    /// When somebody hit a tower the last time, as long as its door is damaged.
    /// Only if doors are mended ([`Numbers::door_mend`]).
    pub(crate) hits: BTreeMap<BuildingId, u32>,

    // what follows from the rest or is of no importance for the game
    #[serde(skip)]
    pub(crate) notices: Vec<Notice>,
    /// Changes when towers begin or cease to hold land, for the match.
    #[serde(skip)]
    pub(crate) guard_changes: u32,
    /// See [`State::set_guest_army`].
    #[serde(skip)]
    pub(crate) guest_armies: Vec<u32>,
    /// Who stands where, roughly.
    #[serde(skip)]
    pub(crate) crowd: Crowd,
    /// The building on every tile, its number + 1.
    #[serde(skip)]
    sites: Pieces<u32>,
}

/// A saved game cannot be loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("this is not a saved game of The Settlers III rules")]
    Unknown,
    #[error("the saved game has version {0}, this program knows versions up to {SAVE_VERSION}")]
    Version(u16),
    #[error("the saved game is damaged: {0}")]
    Damaged(String),
}

const SAVE_MAGIC: &[u8; 4] = b"WS3S";
/// Length of magic, version and checksum.
const HEAD: usize = 14;
/// Rises with every change of what is saved. Older versions are converted in
/// [`State::load`].
pub const SAVE_VERSION: u16 = 8;

impl State {
    /// A game with a land of its own.
    pub fn new(land: S3Ground, players: Vec<Player>, options: Options, seed: u64) -> Self {
        let mut state = Self::on_shared(land.size(), players, options, seed);
        state.land = Some(land);
        state
    }

    /// A game on a land that others use, too. It is given with every call.
    pub fn on_shared(size: (i32, i32), mut players: Vec<Player>, options: Options, seed: u64) -> Self {
        players.truncate(MAX_PLAYERS);
        let size = (size.0.clamp(1, MAX_SIZE), size.1.clamp(1, MAX_SIZE));
        let tiles = (size.0 * size.1) as usize;
        let peoples: Vec<_> = players.iter().map(|p| p.people).collect();
        let playing: Vec<_> = players.iter().map(|p| p.playing).collect();
        let mut timer = Timer::default();
        for task in [Task::Objects, Task::Professions, Task::Fog, Task::Players] {
            timer.add(task, SLICE);
        }
        let base = mono::base(&options);
        let numbers = Numbers::new(&base, Changes::default());
        let settings = |people| Settings::new(people, &numbers, mono::transport(&options), options.stone_mine);
        State {
            options,
            size,
            now: 0,
            rng: Rng::new(seed),
            timer,
            players,
            goals: None,
            movables: Arena::default(),
            buildings: Arena::default(),
            objects: Objects::new(tiles),
            economy: Economy::new(tiles, &peoples, settings),
            war: War::default(),
            fog: Fog::new(tiles, &playing),
            border_changes: 0,
            trees: movable::tree_shapes(),
            land: None,
            numbers,
            base,
            hits: BTreeMap::new(),
            fights: Vec::new(),
            history: History::default(),
            notices: Vec::new(),
            guard_changes: 0,
            guest_armies: Vec::new(),
            crowd: Crowd::new(size),
            sites: Pieces::of(0, tiles),
        }
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    /// The numbers of buildings and units this game is played with.
    pub fn numbers(&self) -> &Numbers {
        &self.numbers
    }

    /// The health somebody of this player begins with, in
    /// [`HEALTH_UNIT`](crate::kinds::HEALTH_UNIT)s.
    pub fn full_health(&self, player: u8, kind: MovableKind) -> i32 {
        let who = self.players.get(player as usize);
        let usual = self.numbers.health(who.map_or(People::Roman, |p| p.people), kind);
        match who {
            Some(p) if kind.is_soldier() => p.handicap.health(usual, crate::kinds::HEALTH_UNIT),
            _ => usual,
        }
    }

    /// People who live in a residence of this player.
    pub fn residents(&self, player: u8, people: People, kind: BuildingKind) -> u8 {
        let usual = self.numbers.house_of(people, kind).residents;
        let handicap = self.players.get(player as usize).map_or(Handicap::NONE, |p| p.handicap);
        handicap.settlers(usual.into()).min(u8::MAX.into()) as u8
    }

    /// An advantage or a burden for a player, from the beginning of the match. (Soldiers who are
    /// there already get the health that goes with it.)
    pub fn set_handicap(&mut self, player: u8, handicap: Handicap) {
        let own: Vec<_> = self.movables.iter().filter(|m| m.player == player && m.kind.is_soldier()).map(|m| (m.id, m.kind)).collect();
        let before: Vec<i32> = own.iter().map(|&(_, kind)| self.full_health(player, kind)).collect();
        let Some(p) = self.players.get_mut(usize::from(player)) else { return };
        p.handicap = handicap.limited();
        for ((id, kind), before) in own.into_iter().zip(before) {
            let full = self.full_health(player, kind);
            if let Some(m) = self.movables.get_mut(id) {
                m.health = if m.health >= before { full } else { m.health.min(full) };
            }
        }
    }

    /// Changes the numbers. Only for a game that has not begun: before anybody
    /// has a building or a settler.
    pub fn set_numbers(&mut self, changes: &Changes) {
        debug_assert!(self.buildings.iter().next().is_none() && self.movables.iter().next().is_none());
        self.base = mono::base(&self.options);
        self.numbers = Numbers::new(&self.base, changes.clone());
        for id in self.economy.partitions.ids::<PartitionId>() {
            let owner = self.economy.partitions.get(id).and_then(|p| p.player);
            let settings = self.first_settings(owner.map_or(People::Roman, |p| self.players[p as usize].people));
            if let Some(p) = self.economy.partitions.get_mut(id) {
                p.settings = settings;
            }
        }
    }

    /// The numbers the match's changes lie upon; empty: the usual ones.
    pub fn base(&self) -> &Changes {
        &self.base
    }

    /// The settings a people begins with on new land.
    pub(crate) fn first_settings(&self, people: People) -> Settings {
        Settings::new(people, &self.numbers, mono::transport(&self.options), self.options.stone_mine)
    }

    /// The land, if the state has its own.
    pub fn land(&self) -> Option<&S3Ground> {
        self.land.as_ref()
    }

    #[inline]
    pub(crate) fn land_of_state(&mut self) -> Option<&mut S3Ground> {
        self.land.as_mut()
    }

    /// Runs `f` with the rules on the state's own land. On a shared land
    /// (which is not here) it returns `None`.
    pub fn with<R>(&mut self, f: impl FnOnce(&mut World<'_>) -> R) -> Option<R> {
        let mut land = self.land.take()?;
        let result = f(&mut World { s: self, g: &mut land });
        self.land = Some(land);
        Some(result)
    }

    /// Runs `f` with the rules on a shared land.
    pub fn with_ground<R>(&mut self, g: &mut dyn Ground, f: impl FnOnce(&mut World<'_>) -> R) -> R {
        f(&mut World { s: self, g })
    }

    /// One step of [`SLICE`] milliseconds on the own land.
    pub fn step(&mut self) {
        let now = self.now + SLICE;
        if let Some(land) = &mut self.land {
            land.tick(now);
        }
        self.with(|w| w.step());
    }

    /// One step on a shared land. The caller calls `Ground::tick` once for
    /// all games.
    pub fn step_on(&mut self, g: &mut dyn Ground) {
        self.with_ground(g, |w| w.step());
    }

    /// Carries out a command of a player.
    pub fn apply(&mut self, player: u8, command: &Command) -> Result<(), CommandError> {
        self.with(|w| w.apply(player, command)).unwrap_or(Err(CommandError::NoLand))
    }

    pub fn apply_on(&mut self, g: &mut dyn Ground, player: u8, command: &Command) -> Result<(), CommandError> {
        self.with_ground(g, |w| w.apply(player, command))
    }

    /// What happened since the last call.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    // --- saving ---

    pub fn save(&self) -> Vec<u8> {
        let mut out = SAVE_MAGIC.to_vec();
        out.extend(SAVE_VERSION.to_le_bytes());
        out.extend([0; 8]);
        bincode::serialize_into(&mut out, self).expect("writing to memory does not fail");
        let sum = hash_bytes(&out[HEAD..]);
        out[6..HEAD].copy_from_slice(&sum.to_le_bytes());
        out
    }

    /// Loads a saved game. One with a shared land has to be completed with
    /// [`State::restore_on`].
    pub fn load(file: &[u8]) -> Result<State, LoadError> {
        let head = file.get(..HEAD).filter(|h| &h[..4] == SAVE_MAGIC).ok_or(LoadError::Unknown)?;
        let version = u16::from_le_bytes([head[4], head[5]]);
        if version > SAVE_VERSION || version < save_layout::HISTORY.layouts.last().map_or(0, |l| l.format as u16) {
            return Err(LoadError::Version(version));
        }
        let body = &file[HEAD..];
        if head[6..] != hash_bytes(body).to_le_bytes() {
            return Err(LoadError::Damaged("the checksum is wrong".into()));
        }
        let (mut state, from) = save_layout::HISTORY.read::<State>(body, version.into()).map_err(LoadError::Damaged)?;
        if let Some(from) = from {
            save_layout::upgrade(&mut state, from.format);
        }
        state.numbers = Numbers::new(&state.base, state.numbers.changes().clone());
        if from.is_some() {
            state.limit_health();
        }
        state.check().map_err(|e| LoadError::Damaged(e.into()))?;
        state.with(|w| w.restore());
        Ok(state)
    }

    /// Nobody has more health than there is, as pikemen and thieves of older versions had. (Only
    /// for their games: whoever changed sides may have more than the new people's soldiers.)
    fn limit_health(&mut self) {
        for id in self.movables.ids::<MovableId>() {
            let Some(full) = self.movables.get(id).map(|m| self.full_health(m.player, m.kind)) else { continue };
            if let Some(m) = self.movables.get_mut(id) {
                m.health = m.health.min(full);
            }
        }
    }

    /// Completes a loaded game that uses a shared land.
    pub fn restore_on(&mut self, g: &mut dyn Ground) {
        self.with_ground(g, |w| w.restore());
    }

    /// Looks for what a damaged file would make the rules fall over.
    fn check(&self) -> Result<(), &'static str> {
        let (width, height) = self.size;
        if !(1..=MAX_SIZE).contains(&width) || !(1..=MAX_SIZE).contains(&height) {
            return Err("size of the map");
        }
        let tiles = (width * height) as usize;
        if self.land.as_ref().is_some_and(|l| l.size() != self.size || !l.is_sound()) {
            return Err("land");
        }
        if self.players.len() > MAX_PLAYERS || !self.economy.is_sound(tiles, self.players.len()) {
            return Err("economy");
        }
        if self.goals.as_ref().is_some_and(|g| !goals::are_sound(g, self.players.len())) {
            return Err("goals");
        }
        if self.objects.things.tiles() != tiles {
            return Err("objects");
        }
        let is_player = |p: u8| (p as usize) < self.players.len();
        for m in self.movables.iter() {
            let is_there = self.movables.get(m.id).is_some_and(|n| std::ptr::eq(m, n));
            if !is_there || !is_player(m.player) || !m.is_sound() {
                return Err("movable");
            }
        }
        for b in self.buildings.iter() {
            let is_there = self.buildings.get(b.id).is_some_and(|n| std::ptr::eq(b, n));
            let is_sound = data::building(b.people, b.kind).is_some() && b.part.fits(b.kind) && b.is_sound(&self.numbers);
            if !is_there || !is_player(b.player) || !is_sound {
                return Err("building");
            }
        }
        Ok(())
    }

    /// A number that differs when anything in two games differs. Takes some
    /// milliseconds on large maps.
    pub fn hash(&self) -> u64 {
        hash_of(self)
    }

    /// The same without the land and its owners, for every few steps.
    pub fn quick_hash(&self) -> u64 {
        let e = &self.economy;
        let people = (&self.players, &self.movables, &self.buildings, &self.war);
        hash_of(&(self.now, &self.rng, people, &e.offers, &e.requests, self.border_changes))
    }
}

/// FNV over words of eight bytes, with a better mix.
struct Hasher {
    hash: u64,
    word: [u8; 8],
    filled: usize,
}

impl Hasher {
    fn add(&mut self, word: u64) {
        self.hash = (self.hash ^ word).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        self.hash ^= self.hash >> 32;
    }
}

impl Write for Hasher {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let mut rest = bytes;
        if self.filled > 0 {
            let n = rest.len().min(8 - self.filled);
            self.word[self.filled..self.filled + n].copy_from_slice(&rest[..n]);
            self.filled += n;
            rest = &rest[n..];
            if self.filled < 8 {
                return Ok(bytes.len());
            }
            self.add(u64::from_le_bytes(self.word));
            self.filled = 0;
        }
        let (words, end) = rest.as_chunks::<8>();
        for &word in words {
            self.add(u64::from_le_bytes(word));
        }
        self.word[..end.len()].copy_from_slice(end);
        self.filled = end.len();
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Hasher {
    fn new() -> Self {
        Hasher { hash: 0xcbf2_9ce4_8422_2325, word: [0; 8], filled: 0 }
    }

    fn finish(mut self) -> u64 {
        let end = self.filled;
        self.word[end..].fill(0);
        self.add(u64::from_le_bytes(self.word));
        self.add(end as u64);
        self.hash
    }
}

fn hash_of(value: &impl Serialize) -> u64 {
    // (thousands of single numbers are gathered first: the same hash, much sooner)
    let mut out = std::io::BufWriter::with_capacity(1 << 13, Hasher::new());
    bincode::serialize_into(&mut out, value).expect("the hasher takes everything");
    let Ok(hasher) = out.into_inner() else { unreachable!("the hasher takes everything") };
    hasher.finish()
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut hasher = Hasher::new();
    hasher.write_all(bytes).expect("the hasher takes everything");
    hasher.finish()
}


/// A state and its land: here are the rules.
pub struct World<'a> {
    pub s: &'a mut State,
    pub g: &'a mut dyn Ground,
}

impl<'a> Reader<'a> {
    /// Number of the tile of a place; `None` outside of the map.
    pub fn tile(self, p: Pos) -> Option<usize> {
        let (x, y) = self.g.wrap(p)?.xy();
        let (width, height) = self.s.size;
        ((0..width).contains(&x) && (0..height).contains(&y)).then(|| (x + y * width) as usize)
    }

    /// The place of a tile.
    pub fn place(self, tile: usize) -> Pos {
        let width = self.s.size.0;
        crate::geo::at(tile as i32 % width, tile as i32 / width)
    }

    #[inline]
    pub fn building_at(self, p: Pos) -> Option<BuildingId> {
        self.s.sites.get(self.tile(p)?).filter(|&&n| n > 0).map(|n| BuildingId(n - 1))
    }

    /// Movables of a kind.
    pub fn count_movables(self, player: u8, kind: MovableKind) -> usize {
        self.s.movables.iter().filter(|m| m.player == player && m.kind == kind).count()
    }
}

impl World<'_> {
    fn step(&mut self) {
        self.write_history();
        self.s.now += SLICE;
        self.peace_turn();
        for task in self.s.timer.next() {
            match task {
                Task::Movable(id, turn) => self.movable_turn(id, turn),
                Task::Building(id) => self.building_turn(id),
                Task::Partition(id) => self.partition_turn(id),
                Task::Professions => self.professions_turn(),
                Task::Objects => self.objects_turn(),
                Task::Fog => self.fog_turn(),
                Task::Players => self.players_turn(),
                Task::Arrow(arrow) => self.arrow_lands(arrow),
                Task::Shot(shot) => self.shot_lands(shot),
            }
        }
    }

    pub(crate) fn set_building_at(&mut self, p: Pos, building: Option<BuildingId>) {
        if let Some(tile) = self.tile(p) {
            self.s.sites[tile] = building.map_or(0, |b| b.0 + 1);
        }
    }

    /// Puts together what is not saved.
    fn restore(&mut self) {
        self.s.sites = Pieces::of(0, (self.s.size.0 * self.s.size.1) as usize);
        for id in self.s.buildings.ids::<BuildingId>() {
            let Some(b) = self.s.buildings.get(id) else { continue };
            let area: Vec<Pos> = b.data().area_at(b.pos).collect();
            for p in area {
                self.set_building_at(p, Some(id));
            }
        }
        self.s.crowd = Crowd::new(self.s.size);
        for id in self.s.movables.ids::<MovableId>() {
            let Some((p, player)) = self.s.movables.get(id).map(|m| (m.pos, m.player)) else { continue };
            if self.g.standing(p) == Standing::Own(id) {
                self.s.crowd.enter(p, player);
            }
        }
        let saved = std::mem::replace(&mut self.s.trees, movable::tree_shapes());
        if saved != self.s.trees {
            self.restart_trees(&saved);
        }
        self.restore_view();
    }
}

impl Part {
    /// Whether this is the part of a building of this kind.
    fn fits(&self, kind: crate::kinds::BuildingKind) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(&Part::new(kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However it is written: other machines and savegames have the values.
    #[test]
    fn a_hash_is_that_of_all_bytes_together() {
        let value = ((0..9000u32).collect::<Vec<_>>(), 7u8, "text", vec![(1u16, true, 3u64); 700], Some(5u8));
        let bytes = bincode::serialize(&value).unwrap();
        let mut one_by_one = Hasher::new();
        bytes.iter().for_each(|b| one_by_one.write_all(&[*b]).unwrap());
        assert_eq!((hash_of(&value), one_by_one.finish()), (hash_bytes(&bytes), hash_bytes(&bytes)));
    }
}

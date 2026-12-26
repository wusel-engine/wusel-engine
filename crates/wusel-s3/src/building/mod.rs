// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Buildings, from the site to the ruin.
//!
//! All buildings share [`Building`]; what only one kind has is in its
//! [`Part`], with a module for each:
//!
//! | module | buildings | state |
//! |---|---|---|
//! | [`residence`] | residences | complete |
//! | [`stock`] | storage areas | complete |
//! | [`mine`] | mines | complete |
//! | [`farm`] | pig and donkey farms | complete |
//! | [`tower`] | towers and castles | complete |
//! | [`barrack`] | barracks | complete |
//! | [`temple`] | temples | complete |
//! | [`market`], [`trade`] | market places | complete |
//! | [`harbor`], [`trade`], [`dock`] | harbours | complete |
//! | [`dockyard`], [`dock`] | dockyards | complete |
//! | [`machine_hall`] | halls for machines of war | not in JSettlers |
//!
//! Buildings in which one worker does all the work need nothing of their own:
//! see [`crate::movable::trades`] and [`crate::movable::crafts`]. Why a
//! building stands still is found out in [`status`].
//!
//! A part is called by `finished` (the building stands), `turn` (its time
//! has come) and `removed`.

pub mod barrack;
pub mod dock;
pub mod dockyard;
pub mod farm;
pub mod harbor;
pub mod machine_hall;
pub mod market;
pub mod mine;
pub mod piles;
pub mod residence;
pub mod status;
pub mod stock;
pub mod temple;
pub mod tower;
pub mod trade;

use crate::arena::{BuildingId, Key, MovableId};
use crate::data::{self, BuildingData};
use crate::economy::goods::NewRequest;
use crate::economy::settings::SITES;
use crate::geo::{Circle, Dir, Pos, rings};
use crate::kinds::{BuildingKind, People, Priority, STACK_SIZE};
use crate::notify::Notice;
use crate::numbers::Numbers;
use crate::objects::Effect;
use crate::read::Reader;
use crate::state::World;
use crate::timer::Task;
use serde::{Deserialize, Serialize};

/// How often a site looks whether it goes on.
const SITE_PERIOD: u32 = 1000;
const DUST_TIME: u32 = 1200;
/// How far the work area may be away, in work radii.
const FARTHEST_WORK: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    /// Nothing happened yet.
    Placed,
    Levelling,
    /// The ground is ready, but there is nothing to build with.
    WaitingForGoods,
    Bricklaying,
    Finished,
}

/// What only some buildings have.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    None,
    Residence(residence::Residence),
    Stock(stock::Stock),
    Mine(mine::Mine),
    Tower(tower::Tower),
    Barrack(barrack::Barrack),
    Temple(temple::Temple),
    Market(market::Market),
    Harbor(harbor::Harbor),
    Dockyard(dockyard::Dockyard),
    Farm(farm::Farm),
    MachineHall(machine_hall::MachineHall),
}

impl Part {
    pub(crate) fn new(kind: BuildingKind) -> Self {
        use BuildingKind as K;
        match kind {
            K::SmallResidence | K::MediumResidence | K::BigResidence => Part::Residence(Default::default()),
            K::Stock => Part::Stock(Default::default()),
            K::Barrack => Part::Barrack(Default::default()),
            K::Temple | K::BigTemple => Part::Temple(Default::default()),
            K::MarketPlace => Part::Market(Default::default()),
            K::Harbor => Part::Harbor(Default::default()),
            K::Dockyard => Part::Dockyard(Default::default()),
            K::PigFarm | K::DonkeyFarm => Part::Farm(Default::default()),
            K::MachineHall => Part::MachineHall(Default::default()),
            _ if kind.is_mine() => Part::Mine(Default::default()),
            _ if kind.is_military() => Part::Tower(Default::default()),
            _ => Part::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: BuildingId,
    pub kind: BuildingKind,
    pub people: People,
    pub player: u8,
    pub pos: Pos,
    pub phase: Phase,
    pub priority: Priority,
    /// The ground is levelled to this height.
    pub height: u8,
    /// Strokes of the hammer so far.
    strokes: u32,
    /// Strokes left of the plank or stone in use.
    strokes_left: u32,
    /// The stacks the building waits for, in the order of its data.
    pub(crate) stacks: Vec<Key>,
    pub worker: Option<MovableId>,
    /// Middle of the work area.
    pub work_center: Pos,
    /// The worker found nothing to do for some time, or the mine is empty.
    pub cannot_work: bool,
    /// Something turns or burns.
    pub busy: bool,
    pub part: Part,
    /// What machines of war broke of it, in [`crate::kinds::HEALTH_UNIT`]s. It
    /// falls down when this reaches [`crate::numbers::House::health`].
    pub damage: i32,
    /// Fishermen: whether the last trips brought something, the last one first
    /// (only for the page of the building, see [`Building::last_runs`]).
    pub(crate) catches: Vec<bool>,
}

impl Building {
    /// The fixed data of its kind.
    pub fn data(&self) -> &'static BuildingData {
        // checked when it is built and when a game is loaded
        data::building(self.people, self.kind).expect("only buildings the people have are built")
    }

    pub fn door(&self) -> Pos {
        self.pos.plus(self.data().door)
    }

    pub fn is_finished(&self) -> bool {
        self.phase == Phase::Finished
    }

    /// Progress of the construction in thousandths.
    pub fn progress(&self, numbers: &Numbers) -> u32 {
        if self.is_finished() {
            return 1000;
        }
        let all = numbers.builder_strokes() * numbers.build_amount(self.people, self.kind);
        (self.strokes * 1000).checked_div(all).map_or(0, |p| p.min(999))
    }

    /// Somebody works or lives here, so it flies its flag.
    pub fn is_occupied(&self) -> bool {
        self.is_finished()
            && match &self.part {
                Part::Tower(t) => t.is_manned(),
                _ => self.worker.is_some() || self.data().worker.is_none(),
            }
    }

    pub fn view_distance(&self, numbers: &Numbers) -> i32 {
        match self.phase {
            Phase::Finished if self.is_occupied() || self.data().worker.is_none() => numbers.sight(self.kind),
            Phase::Finished => numbers.empty_sight,
            _ => 0,
        }
    }

    /// The priorities the player can choose.
    pub fn priorities(&self) -> &'static [Priority] {
        if !self.is_finished() || self.part.trade().is_some() {
            &[Priority::Low, Priority::High, Priority::Stopped]
        } else if self.data().worker.is_none() {
            &[]
        } else if self.data().wants.is_empty() {
            &[Priority::Low, Priority::Stopped]
        } else {
            &[Priority::Low, Priority::High, Priority::Stopped]
        }
    }

    /// Whether the part fits the building; if not, a saved game was tampered
    /// with.
    pub(crate) fn is_sound(&self, numbers: &Numbers) -> bool {
        match &self.part {
            Part::Tower(t) => t.is_sound(numbers.garrison(self.people, self.kind).len()),
            _ => true,
        }
    }

    /// The places where it waits for goods.
    pub fn requests(&self) -> impl Iterator<Item = Key> + use<> {
        self.stacks.clone().into_iter()
    }
}

/// The building stands. Returns when it wants its first turn, if any.
fn finished(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    match w.s.buildings.get(id)?.part {
        Part::Residence(_) => residence::finished(w, id),
        Part::Tower(_) => tower::finished(w, id),
        Part::Temple(_) => temple::finished(w, id),
        Part::Market(_) => market::finished(w, id),
        Part::Harbor(_) => harbor::finished(w, id),
        Part::Dockyard(_) => dockyard::finished(w, id),
        Part::None | Part::Stock(_) | Part::Mine(_) | Part::Farm(_) | Part::Barrack(_) | Part::MachineHall(_) => None,
    }
}

/// A turn of a finished building. Returns when it wants the next one.
fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    match w.s.buildings.get(id)?.part {
        Part::Residence(_) => residence::turn(w, id),
        Part::Tower(_) => tower::turn(w, id),
        Part::Temple(_) => temple::turn(w, id),
        Part::Market(_) => market::turn(w, id),
        Part::Harbor(_) => harbor::turn(w, id),
        Part::Dockyard(_) => dockyard::turn(w, id),
        Part::None | Part::Stock(_) | Part::Mine(_) | Part::Farm(_) | Part::Barrack(_) | Part::MachineHall(_) => None,
    }
}

/// The building is gone, but its stacks are still there.
fn removed(w: &mut World<'_>, b: &Building) {
    match &b.part {
        Part::Residence(r) if b.is_finished() => residence::removed(w, b, r),
        Part::Stock(_) => stock::removed(w, b),
        Part::Tower(t) => tower::removed(w, b, t),
        Part::Market(_) => market::removed(w, b),
        Part::Harbor(_) => harbor::removed(w, b),
        Part::Dockyard(_) => dock::removed(w, b),
        Part::Temple(_) => temple::removed(w, b),
        Part::None | Part::Residence(_) | Part::Mine(_) | Part::Farm(_) | Part::Barrack(_) | Part::MachineHall(_) => {}
    }
}

impl<'a> Reader<'a> {
    pub fn can_build(self, player: u8, kind: BuildingKind, pos: Pos) -> bool {
        self.site_effort(player, kind, pos).is_some()
    }

    /// How much there is to dig at a place where the player can build: 0 to
    /// 127. `None`: impossible here.
    pub fn site_effort(self, player: u8, kind: BuildingKind, pos: Pos) -> Option<u8> {
        let people = self.s.players.get(player as usize)?.people;
        if kind == BuildingKind::StoneMine && !self.s.options.stone_mine {
            return None;
        }
        if !self.s.players[usize::from(player)].may_build(kind) {
            return None;
        }
        let data = data::building(people, kind)?;
        let home = self.partition_at(pos.plus(*data.area.first()?));
        if self.partition(home)?.player != Some(player) {
            return None;
        }
        self.effort_where(data, pos, |p| self.partition_at(p) == home)
    }

    /// Whether a script may put a building here: also what is forbidden, and towers on land that
    /// belongs to nobody.
    pub(crate) fn script_may_build(self, player: u8, kind: BuildingKind, pos: Pos) -> bool {
        let data = self.s.players.get(usize::from(player)).and_then(|p| data::building(p.people, kind));
        let is_free = |p| self.owner(p).map_or(kind.is_military(), |o| o == player);
        data.is_some_and(|data| self.effort_where(data, pos, is_free).is_some())
    }

    /// What it takes to build there, on land that is right as `is_home` says.
    pub(crate) fn effort_where(self, data: &data::BuildingData, pos: Pos, is_home: impl Fn(Pos) -> bool) -> Option<u8> {
        let fits = |&o: &(i32, i32)| {
            let p = pos.plus(o);
            self.g.inside(p)
                && !self.g.is_protected(p)
                && !self.g.is_blocked(p)
                && is_home(p)
                // goods lie in the way until somebody needs them
                && self.stacks_at(p).next().is_none()
                && data.allowed_ground(o).contains(&self.g.landscape(p))
        };
        let around = |&o: &(i32, i32)| {
            let p = pos.plus(o);
            !self.g.inside(p) || data.ground.contains(&self.g.landscape(p))
        };
        // (what lies beside a house does not matter: in the running original they stand right at rivers
        // and beaches)
        if !data.area.iter().all(fits) || data.mine && !data.border.iter().all(around) || !self.has_gap(data, pos) {
            return None;
        }
        if data.mine {
            return Some(0);
        }
        let heights: Vec<i64> = data.area_at(pos).map(|p| self.g.height(p) as i64).collect();
        let count = heights.len() as i64;
        let average = heights.iter().sum::<i64>() / count;
        let difference: i64 = heights.iter().map(|h| (h - average).abs()).sum();
        // The marks of the original have eight colours. Each stands for the
        // same sum of differences whatever the size of the building, and there
        // is an end behind the last one.
        u8::try_from(difference * 3 / 8).ok().filter(|&e| e <= 127)
    }

    /// Whether other buildings are as far away as they have to be.
    fn has_gap(self, data: &BuildingData, pos: Pos) -> bool {
        let gap = self.s.numbers.gap;
        let is_free = |p: Pos| rings(p, 1, gap).all(|q| self.building_at(q).is_none());
        gap == 0 || data.area_at(pos).all(is_free)
    }

    /// The closest place to `p` where the player can build.
    pub fn nearest_site(self, player: u8, kind: BuildingKind, p: Pos) -> Option<Pos> {
        const RADIUS: i32 = 3;
        let mut places: Vec<Pos> = Circle::new(p, RADIUS).places().collect();
        places.sort_by_key(|q| p.distance(*q));
        places.into_iter().find(|&q| self.can_build(player, kind, q))
    }

    fn average_height(self, data: &BuildingData, pos: Pos) -> u8 {
        let sum: u32 = data.area_at(pos).map(|p| self.g.height(p) as u32).sum();
        (sum / data.area.len().max(1) as u32) as u8
    }

    /// Whether a digger has something to do here. (On even ground he has not: in the original the
    /// bricklayers come at once, and the grass stays.)
    pub(crate) fn needs_levelling(self, p: Pos, height: u8) -> bool {
        self.g.height(p) != height
    }
}

impl World<'_> {
    // --- a new building ---

    /// Puts a building on the land if nothing is in the way. It is up to the
    /// caller to look whether the player may build here.
    pub(crate) fn add_building(
        &mut self,
        player: u8,
        kind: BuildingKind,
        pos: Pos,
        is_finished: bool,
    ) -> Option<BuildingId> {
        let people = self.s.players.get(player as usize)?.people;
        let data = data::building(people, kind)?;
        if data.area_at(pos).any(|p| !self.g.inside(p) || self.g.is_protected(p) || self.g.is_blocked(p)) {
            return None;
        }
        let mut part = Part::new(kind);
        if let Part::Mine(mine) = &mut part {
            *mine = mine::Mine::new(&self.s.numbers);
        }
        let id = BuildingId(self.s.buildings.next());
        self.s.buildings.add(Building {
            id,
            kind,
            people,
            player,
            pos,
            phase: Phase::Placed,
            priority: Priority::default(),
            height: self.read().average_height(data, pos),
            strokes: 0,
            strokes_left: 0,
            stacks: Vec::new(),
            worker: None,
            work_center: pos.plus(data.work_center),
            cannot_work: false,
            busy: false,
            part,
            damage: 0,
            catches: Vec::new(),
        });
        for p in data.area_at(pos) {
            self.g.set_protected(p, true);
            self.set_building_at(p, Some(id));
            if data.mine {
                self.remove_signs(p);
            }
        }
        if is_finished {
            self.block_area(id);
            // (the other game has made the ground of its towers flat)
            if !data.mine && !self.s.is_guest(player) {
                let height = self.read().average_height(data, pos);
                for p in data.area_at(pos) {
                    self.g.level(p, height);
                }
            }
            self.finish(id);
        } else {
            for (stack, (good, amount)) in data.build.iter().zip(self.s.numbers.build(people, kind)) {
                if amount > 0 {
                    let (at, amount) = (pos.plus(stack.at), Some(amount as u16));
                    self.add_stack(id, NewStack { at, good, amount, stock: None });
                }
            }
            self.s.timer.add(Task::Building(id), SITE_PERIOD);
        }
        Some(id)
    }

    fn block_area(&mut self, id: BuildingId) {
        let Some(b) = self.s.buildings.get(id) else { return };
        for p in b.data().blocked_at(b.pos) {
            self.g.set_blocked(p, true, true);
        }
    }

    // --- a building's turn ---

    pub(crate) fn building_turn(&mut self, id: BuildingId) {
        let Some(b) = self.s.buildings.get(id) else { return };
        let delay = if b.is_finished() { turn(self, id) } else { self.site_turn(id) };
        if let Some(delay) = delay {
            self.s.timer.add(Task::Building(id), delay);
        }
    }

    /// Building goes on by itself up to the point where bricklayers come.
    fn site_turn(&mut self, id: BuildingId) -> Option<u32> {
        let (data, pos, stopped) = {
            let b = self.s.buildings.get(id)?;
            (b.data(), b.pos, b.priority == Priority::Stopped)
        };
        if self.s.buildings.get(id)?.phase == Phase::Placed {
            if stopped {
                return Some(SITE_PERIOD);
            }
            let height = self.read().average_height(data, pos);
            let b = self.s.buildings.get_mut(id)?;
            (b.phase, b.height) = (Phase::Levelling, height);
            if !data.mine {
                self.call_diggers(id, pos, self.s.numbers.diggers(data.area.len()));
            }
        }
        if self.s.buildings.get(id)?.phase == Phase::Levelling {
            let height = self.s.buildings.get(id)?.height;
            if !data.mine && data.area_at(pos).any(|p| self.read().needs_levelling(p, height)) {
                return Some(SITE_PERIOD);
            }
            self.block_area(id);
            self.s.buildings.get_mut(id)?.phase = Phase::WaitingForGoods;
        }
        let has_goods = self.s.buildings.get(id)?.strokes_left > 0 || self.full_stack(id).is_some();
        if stopped || !has_goods {
            return Some(SITE_PERIOD);
        }
        self.s.buildings.get_mut(id)?.phase = Phase::Bricklaying;
        for stand in &data.bricklayers {
            self.call_bricklayer(id, pos, pos.plus(stand.at), stand.dir);
        }
        None
    }

    /// A stack of the building with something on it.
    fn full_stack(&self, id: BuildingId) -> Option<Key> {
        let full = |&k: &Key| self.s.economy.requests.get(k).is_some_and(|r| self.has_good(r.at, r.good));
        self.s.buildings.get(id)?.stacks.iter().copied().find(full)
    }

    /// A bricklayer strikes once; false when there is nothing to do any more.
    pub(crate) fn lay_brick(&mut self, id: BuildingId) -> bool {
        let Some(b) = self.s.buildings.get_mut(id).filter(|b| b.phase == Phase::Bricklaying) else { return false };
        b.strokes_left = b.strokes_left.saturating_sub(1);
        b.strokes += 1;
        if b.strokes_left > 0 {
            return true;
        }
        let used = self.full_stack(id).is_some_and(|key| self.use_good(key));
        let Some(b) = self.s.buildings.get_mut(id) else { return false };
        if used {
            b.strokes_left = self.s.numbers.builder_strokes();
            return true;
        }
        let requests = &self.s.economy.requests;
        if b.stacks.iter().all(|&k| requests.get(k).is_none_or(|r| r.missing == Some(0))) {
            let (player, at) = (b.player, b.pos);
            self.finish(id);
            self.notify(Notice::BuildingFinished { player, building: id, at });
        } else {
            b.phase = Phase::WaitingForGoods;
            self.s.timer.add(Task::Building(id), SITE_PERIOD);
        }
        false
    }

    pub(crate) fn digger_failed(&mut self, id: BuildingId) {
        if let Some(b) = self.s.buildings.get(id).filter(|b| b.phase == Phase::Levelling) {
            self.call_diggers(id, b.pos, 1);
        }
    }

    pub(crate) fn bricklayer_failed(&mut self, id: BuildingId, stand: Pos, dir: Dir) {
        if let Some(b) = self.s.buildings.get(id).filter(|b| b.phase == Phase::Bricklaying) {
            self.call_bricklayer(id, b.pos, stand, dir);
        }
    }

    fn finish(&mut self, id: BuildingId) {
        self.close_stacks(id);
        let Some(b) = self.s.buildings.get_mut(id) else { return };
        b.phase = Phase::Finished;
        b.priority = Priority::default();
        let (door, worker) = (b.door(), b.data().worker);
        match worker {
            Some(worker) => self.call_worker(id, door, worker),
            None => self.open_stacks(id),
        }
        if let Some(delay) = finished(self, id) {
            self.s.timer.add(Task::Building(id), delay);
        }
    }

    // --- stacks ---

    fn add_stack(&mut self, id: BuildingId, stack: NewStack) {
        let Some(b) = self.s.buildings.get(id) else { return };
        let NewStack { at, good, amount, stock } = stack;
        let kind = if b.is_finished() { b.kind } else { SITES };
        let request = NewRequest { at, good, building: id, kind, priority: b.priority, amount, stock };
        let key = self.request(request);
        if let Some(b) = self.s.buildings.get_mut(id) {
            b.stacks.push(key);
        }
    }

    /// The building asks for the goods it works with.
    fn open_stacks(&mut self, id: BuildingId) {
        let Some(b) = self.s.buildings.get(id) else { return };
        match b.part {
            Part::Stock(_) => return stock::open(self, id),
            Part::Market(_) | Part::Harbor(_) => return piles::open(self, id),
            Part::Dockyard(_) => return dockyard::open_stacks(self, id),
            Part::MachineHall(_) => return machine_hall::open_stacks(self, id),
            _ => {}
        }
        let (data, pos) = (b.data(), b.pos);
        for stack in &data.wants {
            if let Some(good) = stack.good {
                let at = pos.plus(stack.at);
                // what the last worker left
                self.withdraw_offers(at, good);
                self.add_stack(id, NewStack { at, good, amount: None, stock: None });
            }
        }
    }

    /// The building wants nothing any more. What is left is for everybody.
    fn close_stacks(&mut self, id: BuildingId) {
        let Some(b) = self.s.buildings.get_mut(id) else { return };
        let keys = std::mem::take(&mut b.stacks);
        self.release_stacks(keys);
    }

    /// What the building wants has changed.
    fn reopen_stacks(&mut self, id: BuildingId) {
        self.close_stacks(id);
        if self.s.buildings.get(id).is_some_and(|b| b.worker.is_some()) {
            self.open_stacks(id);
        }
    }

    fn release_stacks(&mut self, keys: Vec<Key>) {
        for key in keys {
            let Some(r) = self.s.economy.requests.get(key).copied() else { continue };
            self.drop_request(key);
            if r.stock.is_none() {
                self.offer_rest(r.at, r.good);
            }
        }
    }

    // --- workers ---

    pub(crate) fn worker_comes(&mut self, id: BuildingId, worker: MovableId) {
        let Some(b) = self.s.buildings.get_mut(id) else { return };
        b.worker = Some(worker);
        self.open_stacks(id);
    }

    pub(crate) fn worker_leaves(&mut self, id: BuildingId, worker: MovableId) {
        let Some(b) = self.s.buildings.get_mut(id).filter(|b| b.worker == Some(worker)) else { return };
        b.worker = None;
        b.busy = false;
        let (door, kind) = (b.door(), b.data().worker);
        self.close_stacks(id);
        if let Some(kind) = kind {
            self.call_worker(id, door, kind);
        }
    }

    /// Smoke rises from the building for some time; 0 ends it.
    pub(crate) fn smoke(&mut self, id: BuildingId, time: u32) {
        let Some(b) = self.s.buildings.get(id) else { return };
        let (at, player) = (b.pos.plus(b.data().smoke), b.player);
        let effect = if b.data().smoke_with_fire { Effect::SmokeWithFire } else { Effect::Smoke };
        self.remove_effect(at, effect);
        if time > 0 {
            self.put_effect(at, effect, player, time);
        }
    }

    // --- orders ---

    pub(crate) fn set_building_priority(&mut self, id: BuildingId, priority: Priority) -> bool {
        let Some(b) = self.s.buildings.get_mut(id) else { return false };
        if !b.priorities().contains(&priority) {
            return false;
        }
        b.priority = priority;
        if priority == Priority::Stopped {
            match b.phase {
                // it has a turn in any case
                Phase::Levelling => b.phase = Phase::Placed,
                Phase::Bricklaying => {
                    b.phase = Phase::WaitingForGoods;
                    self.s.timer.add(Task::Building(id), SITE_PERIOD);
                }
                _ => {}
            }
        }
        for key in b.requests() {
            self.set_request_priority(key, priority);
        }
        true
    }

    /// Moves the work area; false when it is too far away.
    pub(crate) fn set_work_center(&mut self, id: BuildingId, center: Pos) -> bool {
        let s = &mut *self.s;
        let Some(b) = s.buildings.get_mut(id) else { return false };
        if b.pos.distance(center) >= FARTHEST_WORK * s.numbers.house_of(b.people, b.kind).radius {
            return false;
        }
        b.work_center = center;
        b.cannot_work = false;
        if let Some(worker) = b.worker {
            crate::movable::worker::forget_vain_searches(self, worker);
        }
        true
    }

    /// Tears a building down. Half of what it was built of is left.
    pub(crate) fn destroy_building(&mut self, id: BuildingId, by: Option<u8>) {
        self.smoke(id, 0);
        let Some(b) = self.s.buildings.remove(id) else { return };
        let data = b.data();
        for p in data.area_at(b.pos) {
            self.set_building_at(p, None);
            let has_goods = self.stacks_at(p).next().is_some();
            self.g.set_blocked(p, false, has_goods);
        }
        self.put_effect(b.pos, Effect::Dust, b.player, DUST_TIME);
        self.notify(Notice::BuildingGone { player: b.player, building: id, kind: b.kind, at: b.pos, by });
        if !self.s.is_guest(b.player) {
            self.pay_back(&b);
        }
        removed(self, &b);
        self.release_stacks(b.stacks);
    }

    fn pay_back(&mut self, b: &Building) {
        let places: Vec<Pos> = b.data().blocked_at(b.pos).collect();
        let mut place = 0;
        let put = |w: &mut Self, place: usize, good, amount: u8| {
            let Some(&p) = places.get(place % places.len().max(1)) else { return };
            for _ in 0..amount {
                w.drop_good(p, good);
            }
        };
        if b.is_finished() {
            for (good, amount) in self.s.numbers.build(b.people, b.kind) {
                let mut left = amount / 2;
                while left > 0 {
                    let amount = left.min(STACK_SIZE);
                    put(self, place, good, amount);
                    left -= amount;
                    place += 4;
                }
            }
        } else {
            for &key in &b.stacks {
                place += 4;
                let Some(r) = self.s.economy.requests.get(key).copied() else { continue };
                put(self, place, r.good, (r.used / 2).min(STACK_SIZE as u16) as u8);
            }
        }
    }
}

struct NewStack {
    at: Pos,
    good: crate::kinds::Good,
    /// `None`: as many as there is room for, for ever.
    amount: Option<u16>,
    /// Number of the stack in a stock.
    stock: Option<u8>,
}

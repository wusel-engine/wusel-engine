// SPDX-License-Identifier: GPL-3.0-or-later

//! From what the interface wants to commands of the rules.

use crate::names;
use crate::selection::Selection;
use wusel_s3::state::State;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::building::trade;
use wusel_s3::building::{Part, stock};
use wusel_s3::command::Command;
use wusel_s3::geo::Pos;
use wusel_s3::kinds::{Good, MovableKind, People, Priority};
use wusel_s3::movable::units::Mode;
use wusel_ui_s3::game::{Action, Good as Shown, Settler, Go, Id, Product, Setting, Task, UNLIMITED, Work};

/// Whose order it is and what it is about.
pub struct Desk<'a> {
    pub state: &'a State,
    pub player: u8,
    pub selection: &'a Selection,
    /// A place on the player's land whose settings the pages show.
    pub home: Pos,
    /// The middle of the view: carriers from there become specialists.
    pub middle: Pos,
}

pub fn building_id(id: Id) -> BuildingId {
    BuildingId(id as u32)
}

pub fn priority(work: Work) -> Priority {
    match work {
        Work::Stopped => Priority::Stopped,
        Work::Normal => Priority::Low,
        Work::Urgent => Priority::High,
    }
}

pub fn work(priority: Priority) -> Work {
    match priority {
        Priority::Stopped => Work::Stopped,
        Priority::Low => Work::Normal,
        Priority::High => Work::Urgent,
    }
}

impl Desk<'_> {
    fn people(&self) -> People {
        self.state.players.get(self.player as usize).map_or(People::Roman, |p| p.people)
    }

    fn settler(&self, kind: Settler) -> Option<MovableKind> {
        names::own_settler(kind, self.people())
    }

    fn good(&self, kind: Shown) -> Option<Good> {
        names::own_good(kind, self.people())
    }

    /// The commands for an action, in this order. `at`: the place on the map it
    /// is about, if it has one. Empty if there is nothing to do, or if the rules
    /// cannot do it.
    pub fn commands(&self, action: &Action, at: Option<Pos>) -> Vec<Command> {
        let home = self.home;
        let one = |command| vec![command];
        match action {
            Action::Build { house, .. } => match (names::own_house(*house, self.people()), at) {
                (Some(kind), Some(at)) => one(Command::Build { kind, at }),
                _ => Vec::new(),
            },
            Action::Crush(id) => self.crush(*id),
            Action::SetWork { building, work } => {
                one(Command::SetPriority { building: building_id(*building), priority: priority(*work) })
            }
            Action::SetWorkArea { building, .. } => {
                at.map_or(Vec::new(), |center| one(Command::SetWorkCenter { building: building_id(*building), center }))
            }
            Action::FillGarrison { building, full } => {
                let building = building_id(*building);
                one(if *full { Command::FillTower { building } } else { Command::EmptyTower { building } })
            }
            Action::SetStored { store, good, on } => match self.good(*good) {
                Some(good) => {
                    let building = store.map(building_id);
                    one(Command::SetStock { at: home, building, good, accept: *on })
                }
                None => Vec::new(),
            },
            Action::ShareStoreSettings(id) => self.share_store(building_id(*id)),
            Action::SetTransport(goods) => {
                let first: Vec<Good> = goods.iter().filter_map(|&g| self.good(g)).collect();
                one(Command::SetGoodPriorities { at: home, order: self.complete(first) })
            }
            Action::Convert { from, to, count } => match (self.settler(*from), self.settler(*to)) {
                (Some(from), Some(to)) => {
                    let at = if from == MovableKind::Bearer { self.recruits_at() } else { self.middle };
                    one(Command::Convert { from, to, count: *count, at })
                }
                _ => Vec::new(),
            },
            Action::Promote(arm) => one(Command::Promote { arm: names::arm(*arm) }),
            Action::Miracle { miracle, .. } => match (names::spell(*miracle), at) {
                (Some(spell), Some(at)) => {
                    self.priest(at).map_or(Vec::new(), |mage| one(Command::Cast { mage, spell, at }))
                }
                _ => Vec::new(),
            },
            Action::Make { building, product, on } => {
                let building = building_id(*building);
                let ship = |ship| if *on { one(Command::OrderShip { building, ship }) } else { Vec::new() };
                let hall = || self.state.buildings.get(building).and_then(|b| b.machine_hall());
                match product {
                    Product::TransportShip => ship(MovableKind::Ferry),
                    Product::TradeShip => ship(MovableKind::CargoShip),
                    Product::Machine => hall().map_or(Vec::new(), |h| {
                        one(Command::SetHall { building, machine: *on, ammunition: h.ammunition })
                    }),
                    Product::Ammunition => hall().map_or(Vec::new(), |h| {
                        one(Command::SetHall { building, machine: h.machine, ammunition: *on })
                    }),
                }
            }
            Action::RecruitAutomatically(on) => one(Command::SetRecruiting { automatic: *on }),
            // Whoever offers a second time takes the offer back.
            Action::SetAlly { player, on } => {
                let offered = self.state.read().is_some_and(|r| r.offers_alliance(self.player, *player));
                one(Command::SetAlly { player: *player, on: *on && !offered })
            }
            Action::PlaceDock { building, .. } => {
                at.map_or(Vec::new(), |at| one(Command::SetDock { building: building_id(*building), at }))
            }
            Action::SetTradePlace { building, number, .. } => {
                one(Command::SetWaypoint { building: building_id(*building), number: *number, at })
            }
            Action::Go { how, .. } => at.map_or(Vec::new(), |at| self.go(at, *how)),
            Action::Do(task) => self.task(*task),
            Action::Unload(id) => one(Command::Unload { ferries: vec![MovableId(*id as u32)] }),
            Action::Set(setting, value) => self.set(*setting, *value),
            // The rules promote at once.
            _ => Vec::new(),
        }
    }

    fn crush(&self, id: Id) -> Vec<Command> {
        let building = building_id(id);
        if self.selection.has_building(building) || self.selection.movables().is_empty() {
            return vec![Command::DestroyBuilding { building }];
        }
        vec![Command::DestroyMovables { movables: self.selection.movables().to_vec() }]
    }

    /// Every good of the rules once: the given ones first, then the others as
    /// they were.
    fn complete(&self, first: Vec<Good>) -> Vec<Good> {
        let settings = self.state.read().and_then(|r| Some(&r.partition(r.partition_at(self.home))?.settings));
        let old = settings.map_or(Good::DEFAULT_PRIORITIES.to_vec(), |s| s.priorities.clone());
        let mut order: Vec<Good> = Vec::with_capacity(Good::DROPPABLE);
        for good in first.into_iter().chain(old) {
            if good.is_droppable() && !order.contains(&good) {
                order.push(good);
            }
        }
        order
    }

    /// What one store takes, all take.
    fn share_store(&self, id: BuildingId) -> Vec<Command> {
        let Some(reader) = self.state.read() else { return Vec::new() };
        let Some(b) = self.state.buildings.get(id) else { return Vec::new() };
        let all = Good::droppable().iter().map(|&good| {
            let accept = stock::accepts(reader, id, good);
            Command::SetStock { at: b.pos, building: None, good, accept }
        });
        all.collect()
    }

    /// Carriers are taken from the land in view, or from the own land if that
    /// belongs to somebody else.
    fn recruits_at(&self) -> Pos {
        let own = |p: Pos| self.state.read().is_some_and(|r| r.owner(p) == Some(self.player));
        if own(self.middle) { self.middle } else { self.home }
    }

    /// Who casts a spell: a selected priest, else any; the nearest one who has
    /// nothing else to do.
    pub fn priest(&self, at: Pos) -> Option<MovableId> {
        let all = self.state.movables.iter();
        let own = all.filter(|m| m.player == self.player && m.kind == MovableKind::Mage && m.visible);
        own.min_by_key(|m| (!self.selection.has_movable(m.id), m.target().is_some(), m.pos.distance(at), m.id))
            .map(|m| m.id)
    }

    fn go(&self, to: Pos, how: Go) -> Vec<Command> {
        let movables = self.selection.movables().to_vec();
        if movables.is_empty() {
            return Vec::new();
        }
        let first = self.state.movables.get(movables[0]).map(|m| m.kind);
        let specialists = first.is_some_and(|k| k.is_specialist() && k != MovableKind::Mage);
        // On board of an own ferry, by pointing at it.
        let is_ship = first.is_some_and(|k| k.is_ship());
        if !is_ship && let Some(ferry) = self.ferry_at(to) {
            return vec![Command::Board { movables, ferry }];
        }
        vec![match how {
            Go::Normal => Command::Move { movables, to },
            Go::Straight => Command::MoveAs { movables, to, mode: Mode::Walk },
            Go::Then => Command::MoveFurther { movables, to },
            Go::Patrol if specialists => Command::Work { movables, at: Some(to) },
            Go::Patrol => Command::MoveAs { movables, to, mode: Mode::Patrol },
        }]
    }

    /// An own ferry at a place on the water or close to it.
    fn ferry_at(&self, p: Pos) -> Option<MovableId> {
        let reader = self.state.read()?;
        let near = reader.ferry_near(self.player, p)?;
        let ferry = self.state.movables.get(near)?;
        (ferry.pos.distance(p) <= 3).then_some(near)
    }

    fn task(&self, task: Task) -> Vec<Command> {
        let movables = self.selection.movables().to_vec();
        if movables.is_empty() {
            return Vec::new();
        }
        let of = |kind| {
            let is = |id: &MovableId| self.state.movables.get(*id).is_some_and(|m| m.kind == kind);
            let movables: Vec<MovableId> = movables.iter().copied().filter(is).collect();
            if movables.is_empty() { Vec::new() } else { vec![Command::Work { movables, at: None }] }
        };
        match task {
            Task::TakeLand => of(MovableKind::Pioneer),
            Task::FindResources => of(MovableKind::Geologist),
            Task::StealGoods => of(MovableKind::Thief),
            Task::HoldPosition => vec![Command::Halt { movables }],
            Task::CollectAmmunition => vec![Command::LoadMachines { movables }],
        }
    }

    fn set(&self, setting: Setting, value: u16) -> Vec<Command> {
        let at = self.home;
        let limit = |kind| Command::SetProfessionLimit { at, kind, relative: true, target: value as i32 };
        let command = match setting {
            Setting::Share(good, house) => match (self.good(good), names::own_house(house, self.people())) {
                (Some(good), Some(building)) => Command::SetShare { at, good, building, share: value as u32 },
                _ => return Vec::new(),
            },
            Setting::Production(good) => match self.good(good) {
                Some(good) => Command::SetProductionShare { at, good, share: value as u32 },
                None => return Vec::new(),
            },
            Setting::Ordered(good) => match self.good(good) {
                Some(good) => Command::OrderGoods { at, good, amount: value as u32 },
                None => return Vec::new(),
            },
            Setting::Target(building, good) => match self.good(good) {
                Some(good) => {
                    let house = building.and_then(|id| self.state.buildings.get(building_id(id)));
                    let at = house.map_or(at, |b| b.door());
                    Command::SetTarget { at, good, amount: value.min(200) as u8 }
                }
                None => return Vec::new(),
            },
            Setting::Recruit(arm) => Command::OrderSoldiers { arm: names::arm(arm), count: value.min(99) as u8 },
            Setting::Carriers => limit(MovableKind::Bearer),
            Setting::Diggers => limit(MovableKind::Digger),
            Setting::Builders => limit(MovableKind::Bricklayer),
            Setting::Trade(id, good) => match self.good(good) {
                Some(good) => {
                    let amount =
                        if value == UNLIMITED { trade::Amount::Unlimited } else { trade::Amount::Set(value as u32) };
                    Command::OrderTrade { building: building_id(id), good, amount }
                }
                None => return Vec::new(),
            },
            Setting::Garrison(id, arm) => return self.garrison(building_id(id), names::arm(arm), value),
            _ => return Vec::new(),
        };
        vec![command]
    }

    /// The interface wants so many of an arm in a tower; the rules call or send
    /// away one at a time.
    fn garrison(&self, building: BuildingId, arm: wusel_s3::kinds::Arm, wanted: u16) -> Vec<Command> {
        let now = garrison_count(self.state, building, arm) as i32;
        let (more, steps) = (wanted as i32 > now, (wanted as i32 - now).unsigned_abs().min(20));
        let step = || match more {
            true => Command::CallSoldier { building, arm },
            false => Command::DismissSoldier { building, arm },
        };
        (0..steps).map(|_| step()).collect()
    }
}

/// Soldiers of an arm in a tower, called or on the way.
pub fn garrison_count(state: &State, building: BuildingId, arm: wusel_s3::kinds::Arm) -> u8 {
    use wusel_s3::building::tower::{Place, Wish};
    let Some(Part::Tower(tower)) = state.buildings.get(building).map(|b| &b.part) else { return 0 };
    let is = |place: &&Place| match place {
        Place::Empty => false,
        Place::Wanted(wish) => *wish == Wish::Arm(arm),
        _ => place.soldier().and_then(|id| state.movables.get(id)).is_some_and(|m| m.kind.arm() == Some(arm)),
    };
    tower.places.iter().filter(is).count() as u8
}

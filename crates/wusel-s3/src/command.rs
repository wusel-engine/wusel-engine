// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! What players can do. Commands come over the network, so everything in them
//! is checked before anything is changed.

use crate::arena::{BuildingId, MovableId};
use crate::building::trade::Amount;
use crate::building::{Building, Part, barrack, dock, dockyard, machine_hall, stock, tower, trade};
use crate::economy::Partition;
use crate::geo::Pos;
use crate::kinds::{Arm, BuildingKind, Good, MovableKind, Priority};
use crate::magic::Spell;
use crate::movable::mage::send_to_cast;
use crate::movable::units::{self, Mode};
use crate::movable::{ferry, machine, specialists, transport};
use crate::notify::Notice;
use crate::search::Goal;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Most movables in one command.
pub const MOST_MOVABLES: usize = 10_000;

/// A command of a player. New ones are added at the end, so that recorded
/// games stay readable. The settings belong to the partition at `at`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Build { kind: BuildingKind, at: Pos },
    DestroyBuilding { building: BuildingId },
    /// How urgently a building is built or supplied; `Stopped` halts it.
    SetPriority { building: BuildingId, priority: Priority },
    SetWorkCenter { building: BuildingId, center: Pos },
    /// Sends units somewhere. They spread out around the place.
    Move { movables: Vec<MovableId>, to: Pos },
    /// Units stop where they are.
    Halt { movables: Vec<MovableId> },
    DestroyMovables { movables: Vec<MovableId> },
    /// Up to `count` carriers close to `at` become specialists, or
    /// pioneers become carriers again.
    Convert { from: MovableKind, to: MovableKind, count: u16, at: Pos },
    /// The share of a good one kind of building gets, 0 to 1000.
    SetShare { at: Pos, good: Good, building: BuildingKind, share: u32 },
    /// All goods, the most urgent first.
    SetGoodPriorities { at: Pos, order: Vec<Good> },
    /// Whether stocks take a good: one of them, or all of the partition.
    SetStock { at: Pos, building: Option<BuildingId>, good: Good, accept: bool },
    /// Tools or weapons to be made before all others, 0 to 99.
    OrderGoods { at: Pos, good: Good, amount: u32 },
    /// Share of a tool or weapon in what the smiths make, 0 to 1000.
    SetProductionShare { at: Pos, good: Good, share: u32 },
    /// Least carriers, or most diggers or bricklayers, in percent of all
    /// workers or as a number.
    SetProfessionLimit { at: Pos, kind: MovableKind, relative: bool, target: i32 },
    /// Geologists, pioneers and thieves go to a place and work around it;
    /// `None`: where they are. Any other order ends their work.
    Work { movables: Vec<MovableId>, at: Option<Pos> },
    /// As `Move`, which is [`Mode::Attack`], in another way.
    MoveAs { movables: Vec<MovableId>, to: Pos, mode: Mode },
    /// Units go there after the places they were sent to before.
    MoveFurther { movables: Vec<MovableId>, to: Pos },
    /// A tower takes in as many soldiers as there are places.
    FillTower { building: BuildingId },
    /// All soldiers but one leave a tower.
    EmptyTower { building: BuildingId },
    /// A tower wants one more, or one less.
    CallSoldier { building: BuildingId, arm: Arm },
    DismissSoldier { building: BuildingId, arm: Arm },
    /// New soldiers of an arm are better from now on; takes that much mana has
    /// been made, but costs none.
    Promote { arm: Arm },
    /// A priest goes to `at`, if the spell needs that, and casts it.
    Cast { mage: MovableId, spell: Spell, at: Pos },
    /// Puts the dock of a harbour or dockyard on the shore near `at`, which
    /// must be water.
    SetDock { building: BuildingId, at: Pos },
    /// A dockyard with a dock builds a ferry or trade ship.
    OrderShip { building: BuildingId, ship: MovableKind },
    /// Goods a market place or harbour sends to its destination.
    OrderTrade { building: BuildingId, good: Good, amount: Amount },
    /// Where they go: waypoint 0 to 2, or 3 for the destination. `None`
    /// removes it. A new destination clears the waypoints.
    SetWaypoint { building: BuildingId, number: u8, at: Option<Pos> },
    /// Units go on board of a ferry.
    Board { movables: Vec<MovableId>, ferry: MovableId },
    /// Ferries put everybody on land where they are.
    Unload { ferries: Vec<MovableId> },
    /// Whether every weapon in a barrack gets a soldier, or only as many as
    /// are ordered.
    SetRecruiting { automatic: bool },
    /// So many soldiers of an arm shall come from the barracks, 0 to 99, when
    /// they do not come by themselves.
    OrderSoldiers { arm: Arm, count: u8 },
    /// Offers an alliance to another player, or accepts theirs; `on: false`
    /// ends it, or takes the offer back.
    SetAlly { player: u8, on: bool },
    /// What a hall for machines of war makes: one machine, and ammunition as
    /// long as there is room for it.
    SetHall { building: BuildingId, machine: bool, ammunition: bool },
    /// Machines of war go to a hall for ammunition.
    LoadMachines { movables: Vec<MovableId> },
    /// So much of a good shall lie in stock, 0 to 200; 0: whatever comes. See
    /// [`crate::economy::targets`].
    SetTarget { at: Pos, good: Good, amount: u8 },
    /// The player gives up and has lost.
    GiveUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CommandError {
    #[error("this player does not play")]
    NoPlayer,
    #[error("the land of this game is somewhere else")]
    NoLand,
    #[error("nothing can be built here")]
    CannotBuild,
    #[error("the building is gone or belongs to somebody else")]
    NoBuilding,
    #[error("none of these units is there or can do this")]
    NoMovable,
    #[error("the place is outside of the map or too far away")]
    BadPlace,
    #[error("this land belongs to somebody else")]
    NotYourLand,
    #[error("this cannot be set")]
    BadValue,
    #[error("there is not enough mana")]
    NoMana,
    #[error("there is no room left")]
    NoRoom,
    #[error("there is peace")]
    Peace,
    #[error("the script of this match does not allow it")]
    Forbidden,
}

use CommandError as E;

impl<'a> Reader<'a> {
    /// Whether a place in the work area of a building offers what its worker
    /// looks for, for showing it to the player.
    pub fn is_work_place(self, building: BuildingId, goal: Goal, p: Pos) -> bool {
        self.s.buildings.get(building).is_some_and(|b| {
            let who = crate::path::Walker { pos: b.door(), player: b.player, own_ground: true, ship: false, large: false };
            self.fits(goal, p, who)
        })
    }
}

impl World<'_> {
    /// Carries out a command, or changes nothing and says why.
    pub fn apply(&mut self, player: u8, command: &Command) -> Result<(), CommandError> {
        if !self.s.players.get(player as usize).is_some_and(|p| p.playing && !p.lost) {
            return Err(E::NoPlayer);
        }
        let ok = |done: bool| if done { Ok(()) } else { Err(E::BadValue) };
        match command {
            &Command::Build { kind, at } => {
                if !self.can_build(player, kind, at) {
                    return Err(E::CannotBuild);
                }
                let building = self.add_building(player, kind, at, false).ok_or(E::CannotBuild)?;
                self.notify(Notice::BuildingPlaced { player, building, at });
                Ok(())
            }
            &Command::DestroyBuilding { building } => {
                self.own_building(player, building)?;
                self.destroy_building(building, None);
                Ok(())
            }
            &Command::SetPriority { building, priority } => {
                self.own_building(player, building)?;
                ok(self.set_building_priority(building, priority))
            }
            &Command::SetWorkCenter { building, center } => {
                self.own_building(player, building)?;
                if !self.g.inside(center) || !self.set_work_center(building, center) {
                    return Err(E::BadPlace);
                }
                Ok(())
            }
            Command::Move { movables, to } => {
                self.order_units(player, movables, *to, |w, id, p| w.send(id, p, Mode::Attack))
            }
            Command::Halt { movables } => {
                let units = self.units_to_send(player, movables)?;
                ferry::expect_no_more(self, &units);
                for id in units {
                    if let Some(at) = self.s.movables.get(id).map(|m| m.pos) {
                        // soldiers forget the enemies they were sent to
                        self.send(id, at, Mode::Walk);
                    }
                }
                Ok(())
            }
            Command::DestroyMovables { movables } => {
                for id in self.own_units(player, movables)? {
                    self.kill(id);
                }
                Ok(())
            }
            &Command::Convert { from, to, count, at } => self.convert(player, from, to, count, at),
            &Command::SetShare { at, good, building, share } => {
                ok(self.own_partition(player, at)?.settings.set_share(good, building, share))
            }
            Command::SetGoodPriorities { at, order } => {
                ok(self.own_partition(player, *at)?.settings.set_priorities(order))
            }
            &Command::SetStock { at, building, good, accept } => {
                if !good.is_droppable() {
                    return Err(E::BadValue);
                }
                if let Some(building) = building {
                    self.own_building(player, building)?;
                    return ok(stock::set_accepted(self, building, good, accept));
                }
                self.own_partition(player, at)?.settings.stock[good.slot()] = accept;
                let home = self.partition_at(at);
                for id in self.s.buildings.ids() {
                    let is_there = |b: &Building| b.kind == BuildingKind::Stock && self.partition_at(b.pos) == home;
                    if self.s.buildings.get(id).is_some_and(is_there) {
                        stock::update_offers(self, id, good);
                    }
                }
                Ok(())
            }
            &Command::OrderGoods { at, good, amount } => {
                ok(self.own_partition(player, at)?.settings.production.order(good, amount))
            }
            &Command::SetProductionShare { at, good, share } => {
                ok(self.own_partition(player, at)?.settings.production.set_share(good, share))
            }
            &Command::SetProfessionLimit { at, kind, relative, target } => {
                let professions = &mut self.own_partition(player, at)?.settings.professions;
                ok(professions.set_relative(kind, relative) && professions.set(kind, target, false))
            }
            Command::Work { movables, at } => {
                if at.is_some_and(|at| !self.g.inside(at)) {
                    return Err(E::BadPlace);
                }
                if at.is_some_and(|at| self.beyond_axis(player, at)) {
                    return Err(E::Peace);
                }
                let mut units = self.own_units(player, movables)?;
                ferry::expect_no_more(self, &units);
                units.retain(|&id| self.s.movables.get(id).is_some_and(|m| m.kind.is_specialist()));
                if units.is_empty() {
                    return Err(E::NoMovable);
                }
                if let Some(at) = *at {
                    self.send_units(&units, at, specialists::send_to_work);
                    return Ok(());
                }
                for id in units {
                    if let Some(at) = self.s.movables.get(id).map(|m| m.pos) {
                        specialists::send_to_work(self, id, at);
                    }
                }
                Ok(())
            }
            Command::MoveAs { movables, to, mode } => {
                self.order_units(player, movables, *to, |w, id, p| w.send(id, p, *mode))
            }
            Command::MoveFurther { movables, to } => self.order_units(player, movables, *to, |w, id, p| {
                w.send_further(id, p);
            }),
            &Command::FillTower { building } => {
                self.own_tower(player, building)?;
                tower::fill(self, building);
                Ok(())
            }
            &Command::EmptyTower { building } => {
                self.own_tower(player, building)?;
                tower::empty(self, building);
                Ok(())
            }
            &Command::CallSoldier { building, arm } => {
                self.own_tower(player, building)?;
                ok(tower::want(self, building, arm))
            }
            &Command::DismissSoldier { building, arm } => {
                self.own_tower(player, building)?;
                ok(tower::send_out(self, building, arm))
            }
            &Command::Promote { arm } => {
                let numbers = &self.s.numbers;
                let mana = &mut self.s.players[player as usize].mana;
                if mana.promote(arm, numbers) { Ok(()) } else { Err(E::NoMana) }
            }
            &Command::Cast { mage, spell, at } => {
                self.own_units(player, &[mage])?;
                if self.s.movables.get(mage).is_none_or(|m| m.kind != MovableKind::Mage) {
                    return Err(E::NoMovable);
                }
                if !self.g.inside(at) {
                    return Err(E::BadPlace);
                }
                let owner = &self.s.players[player as usize];
                if !spell.is_known_to(owner.people) {
                    return Err(E::BadValue);
                }
                if !owner.mana.can_pay(spell, &self.s.numbers) {
                    return Err(E::NoMana);
                }
                if self.breaks_peace(player, spell, at) || spell.needs_presence() && self.beyond_axis(player, at) {
                    return Err(E::Peace);
                }
                ferry::expect_no_more(self, &[mage]);
                send_to_cast(self, mage, spell, at);
                Ok(())
            }
            &Command::SetDock { building, at } => {
                self.own_building(player, building)?;
                dock::place(self, building, at)
            }
            &Command::OrderShip { building, ship } => {
                self.own_building(player, building)?;
                if !self.s.players[usize::from(player)].may_have(ship) {
                    return Err(E::Forbidden);
                }
                dockyard::order(self, building, ship)
            }
            &Command::OrderTrade { building, good, amount } => {
                self.own_building(player, building)?;
                trade::order(self, building, good, amount)
            }
            &Command::SetWaypoint { building, number, at } => {
                self.own_building(player, building)?;
                trade::set_waypoint(self, building, number as usize, at)
            }
            Command::Board { movables, ferry } => {
                let units = self.own_units(player, movables)?;
                self.board(player, &units, *ferry)
            }
            Command::Unload { ferries } => {
                let landed: usize = self.own_units(player, ferries)?.into_iter().map(|id| self.unload(id)).sum();
                if landed == 0 { Err(E::BadPlace) } else { Ok(()) }
            }
            &Command::SetRecruiting { automatic } => {
                barrack::set_automatic(self, player, automatic);
                Ok(())
            }
            &Command::OrderSoldiers { arm, count } => ok(barrack::order(self, player, arm, count)),
            &Command::SetAlly { player: other, on } => ok(self.set_ally(player, other, on)),
            &Command::SetHall { building, machine, ammunition } => {
                self.own_building(player, building)?;
                let p = &self.s.players[usize::from(player)];
                if machine && !p.may_have(MovableKind::machine_of(p.people)) {
                    return Err(E::Forbidden);
                }
                machine_hall::order(self, building, machine, ammunition)
            }
            Command::LoadMachines { movables } => {
                let units = self.own_units(player, movables)?;
                ferry::expect_no_more(self, &units);
                let sent = units.into_iter().filter(|&id| machine::send_for_ammo(self, id)).count();
                if sent == 0 { Err(E::NoMovable) } else { Ok(()) }
            }
            &Command::SetTarget { at, good, amount } => self.set_target(player, at, good, amount),
            Command::GiveUp => {
                self.give_up(player);
                Ok(())
            }
        }
    }

    fn own_building(&self, player: u8, id: BuildingId) -> Result<&Building, CommandError> {
        self.s.buildings.get(id).filter(|b| b.player == player).ok_or(E::NoBuilding)
    }

    fn own_tower(&self, player: u8, id: BuildingId) -> Result<(), CommandError> {
        let is_tower = |b: &Building| b.is_finished() && matches!(b.part, Part::Tower(_));
        self.own_building(player, id).and_then(|b| if is_tower(b) { Ok(()) } else { Err(E::NoBuilding) })
    }

    fn own_partition(&mut self, player: u8, at: Pos) -> Result<&mut Partition, CommandError> {
        self.partition_mut(at).filter(|p| p.player == Some(player)).ok_or(E::NotYourLand)
    }

    /// Those of the movables the player can order about, each once.
    fn own_units(&self, player: u8, movables: &[MovableId]) -> Result<Vec<MovableId>, CommandError> {
        if movables.len() > MOST_MOVABLES {
            return Err(E::BadValue);
        }
        let is_own = |id: &MovableId| {
            self.s.movables.get(*id).is_some_and(|m| m.player == player && m.kind.is_controllable() && m.visible && units::obeys(m))
        };
        let mut units: Vec<MovableId> = movables.iter().copied().filter(is_own).collect();
        units.sort();
        units.dedup();
        if units.is_empty() { Err(E::NoMovable) } else { Ok(units) }
    }

    /// The same without those who do not go where the player wants.
    fn units_to_send(&self, player: u8, movables: &[MovableId]) -> Result<Vec<MovableId>, CommandError> {
        let mut units = self.own_units(player, movables)?;
        units.retain(|&id| {
            self.s.movables.get(id).is_some_and(|m| m.transport().is_none() || transport::can_be_sent(m))
        });
        if units.is_empty() { Err(E::NoMovable) } else { Ok(units) }
    }

    fn send(&mut self, id: MovableId, to: Pos, mode: Mode) {
        if self.s.movables.get(id).is_some_and(|m| m.kind.is_ship()) {
            transport::send(self, id, to);
        } else {
            units::send_as(self, id, to, mode);
        }
    }

    fn send_further(&mut self, id: MovableId, to: Pos) {
        if self.s.movables.get(id).is_some_and(|m| m.kind.is_ship()) {
            transport::send_further(self, id, to);
        } else {
            units::send_further(self, id, to);
        }
    }

    /// Everyone gets a place of their own, on every other tile around `to`.
    fn order_units(
        &mut self,
        player: u8,
        movables: &[MovableId],
        to: Pos,
        send: impl Fn(&mut Self, MovableId, Pos),
    ) -> Result<(), CommandError> {
        if !self.g.inside(to) {
            return Err(E::BadPlace);
        }
        if self.beyond_axis(player, to) {
            return Err(E::Peace);
        }
        let units = self.units_to_send(player, movables)?;
        ferry::expect_no_more(self, &units);
        self.send_units(&units, to, send);
        Ok(())
    }

    /// The same for units that are chosen already. Those who cannot get there
    /// stay where they are.
    pub(crate) fn send_units(&mut self, units: &[MovableId], to: Pos, send: impl Fn(&mut Self, MovableId, Pos)) {
        const FARTHEST: i32 = 100;
        let mut left = units.to_vec();
        for p in crate::geo::rings(to, 0, FARTHEST).filter(|p| (p.x - to.x) % 2 == 0 && (p.y - to.y) % 2 == 0) {
            let can_go = |&id: &MovableId| {
                let Some(who) = self.s.movables.get(id).map(|m| m.walker()) else { return false };
                !who.is_blocked(&*self.g, p) && self.g.connected(who.pos, p, who.ship) && !self.beyond_axis(who.player, p)
            };
            if let Some(i) = left.iter().position(can_go) {
                send(self, left.remove(i), p);
            }
            if left.is_empty() {
                break;
            }
        }
    }

    fn convert(
        &mut self,
        player: u8,
        from: MovableKind,
        to: MovableKind,
        count: u16,
        at: Pos,
    ) -> Result<(), CommandError> {
        use MovableKind::{Bearer, Geologist, Pioneer, Thief};
        if !matches!((from, to), (Bearer, Geologist | Pioneer | Thief) | (Pioneer, Bearer)) {
            return Err(E::BadValue);
        }
        if !self.s.players[usize::from(player)].may_have(to) {
            return Err(E::Forbidden);
        }
        if !self.g.inside(at) {
            return Err(E::BadPlace);
        }
        // carriers are taken from the partition only, others from anywhere
        let home = self.partition_at(at);
        if from == Bearer {
            self.own_partition(player, at)?;
        }
        let mut found: Vec<(i32, MovableId)> = self
            .s
            .movables
            .iter()
            .filter(|m| m.player == player && m.kind == from && m.aboard.is_none())
            .filter(|m| from != Bearer || self.partition_at(m.pos) == home)
            // a carrier could not live anywhere else
            .filter(|m| self.g.owner(m.pos) == Some(player))
            .map(|m| (m.pos.square(at), m.id))
            .collect();
        found.sort();
        found.truncate(count as usize);
        if found.is_empty() {
            return Err(E::NoMovable);
        }
        for (_, id) in found {
            self.change_kind(id, to);
            if to != Bearer {
                self.made(id);
            }
        }
        Ok(())
    }
}

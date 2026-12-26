// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Dockyards build ships, one at a time and only when the player orders one.
//! The dockworker fetches planks and iron one by one and works them into the
//! ship that lies at the dock: see [`crate::movable::dockworker`].

use super::dock::{self, Dock};
use super::{Building, NewStack, Part};
use crate::arena::BuildingId;
use crate::command::CommandError;
use crate::geo::{Dir, Pos};
use crate::ground::Standing;
use crate::kinds::{Good, MovableKind, Passage, People};
use crate::notify::Notice;
use crate::numbers::Numbers;
use crate::state::World;
use serde::{Deserialize, Serialize};

const PERIOD: u32 = 1000;
/// Ships are built this far from the shore.
pub const BUILDING_DISTANCE: i32 = 5;
/// Strokes of the hammer for each plank or piece of iron.
pub(crate) const STROKES: u32 = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dockyard {
    pub dock: Option<Dock>,
    /// The ship that is built.
    pub order: Option<MovableKind>,
    /// Strokes of the hammer so far.
    strokes: u32,
    /// Goods that are part of the ship already.
    used: Vec<(Good, u8)>,
}

/// A ship under construction, for drawing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipSite {
    pub kind: MovableKind,
    pub at: Pos,
    pub dir: Dir,
    /// In thousandths.
    pub progress: u32,
}

/// What a ship is usually made of; a game asks [`Numbers::ship_cost`]. JSettlers has the prices of the Romans for
/// everybody; these are the ones of the original manual.
pub fn ship_cost(people: People, ship: MovableKind) -> [(Good, u8); 2] {
    let (planks, iron) = match (people, ship) {
        (People::Roman | People::Amazon, MovableKind::Ferry) => (4, 1),
        (People::Egyptian, MovableKind::Ferry) => (7, 0),
        (People::Asian, MovableKind::Ferry) => (5, 0),
        (People::Roman | People::Amazon, _) => (6, 1),
        (People::Egyptian, _) => (8, 2),
        (People::Asian, _) => (4, 0),
        (People::Viking | People::Trojan, _) if ship == MovableKind::Ferry => (5, 0),
        (People::Mayan | People::RomanFour, _) if ship == MovableKind::Ferry => (4, 1),
        (People::Viking, _) => (5, 1),
        (People::Mayan | People::Trojan, _) => (7, 1),
        (People::RomanFour, _) => (6, 1),
    };
    [(Good::Plank, planks), (Good::Iron, iron)]
}

impl Dockyard {
    fn used(&self, good: Good) -> u8 {
        self.used.iter().find(|u| u.0 == good).map_or(0, |u| u.1)
    }

    /// Strokes left until the good in use is part of the ship.
    pub(crate) fn strokes_left(&self) -> u32 {
        STROKES - self.strokes % STROKES
    }
}

fn state<'a>(w: &'a World<'_>, id: BuildingId) -> Option<(&'a Building, &'a Dockyard)> {
    let b = w.s.buildings.get(id)?;
    match &b.part {
        Part::Dockyard(d) => Some((b, d)),
        _ => None,
    }
}

fn state_mut<'a>(w: &'a mut World<'_>, id: BuildingId) -> Option<&'a mut Dockyard> {
    match &mut w.s.buildings.get_mut(id)?.part {
        Part::Dockyard(d) => Some(d),
        _ => None,
    }
}

impl Building {
    /// The ship a dockyard works on.
    pub fn ship_site(&self, numbers: &Numbers) -> Option<ShipSite> {
        let Part::Dockyard(d) = &self.part else { return None };
        let (kind, dock) = (d.order?, d.dock?);
        let all: u32 = numbers.ship_cost(self.people, kind).iter().map(|c| c.1 as u32 * STROKES).sum();
        let progress = (d.strokes * 1000 / all.max(1)).min(1000);
        Some(ShipSite { kind, at: dock.ship_place(BUILDING_DISTANCE), dir: dock.dir.turned(-1), progress })
    }

    /// How many of a good are still to be worked into the ship.
    pub(crate) fn ship_needs(&self, good: Good, numbers: &Numbers) -> u8 {
        let Part::Dockyard(d) = &self.part else { return 0 };
        let Some(ship) = d.order else { return 0 };
        let cost = numbers.ship_cost(self.people, ship).iter().find(|c| c.0 == good).map_or(0, |c| c.1);
        cost.saturating_sub(d.used(good))
    }

    fn is_ship_complete(&self, numbers: &Numbers) -> bool {
        self.ship_site(numbers).is_some_and(|s| s.progress == 1000)
    }
}

pub(super) fn finished(_w: &mut World<'_>, _id: BuildingId) -> Option<u32> {
    Some(PERIOD)
}

pub(super) fn turn(w: &mut World<'_>, id: BuildingId) -> Option<u32> {
    dock::look_after(w, id);
    if state(w, id)?.0.is_ship_complete(&w.s.numbers) {
        launch(w, id);
    } else if state(w, id)?.1.order.is_some() {
        clear_site(w, id);
        if is_out_of_goods(w, id) {
            w.reopen_stacks(id);
        }
    }
    Some(PERIOD)
}

/// Something is missing, but nobody will bring it: the worker had to leave it
/// behind on the way.
fn is_out_of_goods(w: &World<'_>, id: BuildingId) -> bool {
    let Some((b, _)) = state(w, id) else { return false };
    let Some(worker) = b.worker.and_then(|id| w.s.movables.get(id)) else { return false };
    let requests = &w.s.economy.requests;
    !worker.visible
        && b.requests().filter_map(|k| requests.get(k)).all(|r| {
            let comes = r.missing != Some(0) || r.coming > 0;
            !comes && !w.has_good(r.at, r.good)
        })
}

/// Asks for what the ship still needs. The worker must be there.
pub(super) fn open_stacks(w: &mut World<'_>, id: BuildingId) {
    let Some((b, _)) = state(w, id) else { return };
    let mut stacks = Vec::new();
    for stack in &b.data().wants {
        let Some(good) = stack.good else { continue };
        let needed = b.ship_needs(good, &w.s.numbers);
        if needed > 0 {
            stacks.push((b.pos.plus(stack.at), good, needed));
        }
    }
    for (at, good, needed) in stacks {
        w.withdraw_offers(at, good); // left from before
        let amount = needed.saturating_sub(w.stack_size(at, good));
        w.add_stack(id, NewStack { at, good, amount: Some(amount as u16), stock: None });
    }
}

/// Asks the ship that lies where one is built to go away.
fn clear_site(w: &mut World<'_>, id: BuildingId) {
    let Some(site) = state(w, id).and_then(|(b, _)| b.ship_site(&w.s.numbers)) else { return };
    if let Standing::Own(ship) = w.g.standing(site.at) {
        w.ask_to_leave(ship);
    }
}

/// The player orders a ship.
pub(crate) fn order(w: &mut World<'_>, id: BuildingId, ship: MovableKind) -> Result<(), CommandError> {
    let d = state_mut(w, id).filter(|_| ship.is_ship()).ok_or(CommandError::BadValue)?;
    if d.order.is_some() {
        return Err(CommandError::BadValue);
    }
    if d.dock.is_none() {
        return Err(CommandError::BadPlace);
    }
    (d.order, d.strokes, d.used) = (Some(ship), 0, Vec::new());
    w.reopen_stacks(id);
    clear_site(w, id);
    Ok(())
}

/// The dock is lost, and the ship with it. Goods that are not used yet are
/// for everybody.
pub(super) fn give_up(w: &mut World<'_>, id: BuildingId) {
    let Some(d) = state_mut(w, id) else { return };
    (d.order, d.strokes, d.used) = (None, 0, Vec::new());
    w.reopen_stacks(id);
}

/// One stroke of the hammer; false when there is nothing to do any more.
pub(crate) fn strike(w: &mut World<'_>, id: BuildingId, good: Good) -> bool {
    if state(w, id).is_none_or(|(b, _)| b.ship_needs(good, &w.s.numbers) == 0) {
        return false;
    }
    let Some(d) = state_mut(w, id) else { return false };
    d.strokes += 1;
    if d.strokes.is_multiple_of(STROKES) {
        match d.used.iter_mut().find(|u| u.0 == good) {
            Some(u) => u.1 += 1,
            None => d.used.push((good, 1)),
        }
    }
    if state(w, id).is_some_and(|(b, _)| b.is_ship_complete(&w.s.numbers)) {
        launch(w, id);
    }
    true
}

/// The ship is finished and swims as soon as there is room for it.
fn launch(w: &mut World<'_>, id: BuildingId) {
    let Some((b, _)) = state(w, id) else { return };
    let (Some(site), player) = (b.ship_site(&w.s.numbers), b.player) else { return };
    if w.g.passage(site.at) != Passage::Sea || w.g.standing(site.at) != Standing::Nobody {
        return clear_site(w, id);
    }
    let ship = w.add_movable(site.kind, player, site.at);
    if let Some(m) = w.s.movables.get_mut(ship) {
        m.dir = site.dir;
    }
    if let Some(d) = state_mut(w, id) {
        (d.order, d.strokes, d.used) = (None, 0, Vec::new());
    }
    w.reopen_stacks(id);
    w.notify(Notice::ShipFinished { player, movable: ship, at: site.at });
    w.made(ship);
}

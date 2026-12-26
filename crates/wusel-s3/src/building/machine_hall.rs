// SPDX-License-Identifier: GPL-3.0-or-later

//! Halls build the machine of war of their people, one for each order, and its
//! ammunition, as long as the player wants some and there is room for it. A
//! machine comes first. Goods are brought only for what is ordered.
//!
//! JSettlers has no such building. What it makes and of what follows the manual
//! of the game; the numbers are in [`crate::numbers::Machine`].

use super::{Building, NewStack, Part};
use crate::arena::{BuildingId, Key};
use crate::command::CommandError;
use crate::geo::{Pos, rings};
use crate::ground::Standing;
use crate::kinds::{Good, MovableKind};
use crate::movable::machine;
use crate::notify::Notice;
use crate::numbers::Machine;
use crate::path::Walker;
use crate::state::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Product {
    Machine,
    Ammunition,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineHall {
    /// The player ordered a machine.
    pub machine: bool,
    /// The player wants ammunition, again and again.
    pub ammunition: bool,
    /// What is made now. Its goods are used up already.
    pub works_on: Option<Product>,
    /// Finished ammunition.
    pub ammo: u8,
}

impl MachineHall {
    /// What comes next, if nothing is missing.
    fn next(&self, numbers: &Machine) -> Option<Product> {
        let has_room = self.ammo < numbers.ammo_store;
        match self.works_on {
            Some(product) => Some(product),
            None if self.machine => Some(Product::Machine),
            None => (self.ammunition && has_room).then_some(Product::Ammunition),
        }
    }

    /// Whether goods of this kind are for something that is ordered.
    fn wants(&self, numbers: &Machine, good: Good) -> bool {
        let is_part = |cost: &[(Good, u8)]| cost.iter().any(|c| c.0 == good && c.1 > 0);
        (self.machine && is_part(&numbers.cost)) || (self.ammunition && is_part(&numbers.ammo_cost))
    }
}

fn cost(numbers: &Machine, product: Product) -> &[(Good, u8)] {
    match product {
        Product::Machine => &numbers.cost,
        Product::Ammunition => &numbers.ammo_cost,
    }
}

fn state<'a>(w: &'a World<'_>, id: BuildingId) -> Option<(&'a Building, &'a MachineHall)> {
    let b = w.s.buildings.get(id)?;
    b.machine_hall().map(|hall| (b, hall))
}

fn state_mut<'a>(w: &'a mut World<'_>, id: BuildingId) -> Option<&'a mut MachineHall> {
    match &mut w.s.buildings.get_mut(id)?.part {
        Part::MachineHall(hall) => Some(hall),
        _ => None,
    }
}

impl Building {
    pub fn machine_hall(&self) -> Option<&MachineHall> {
        match &self.part {
            Part::MachineHall(hall) => Some(hall),
            _ => None,
        }
    }

    /// The ammunition a hall has.
    pub(crate) fn ammo_left(&self) -> u8 {
        self.machine_hall().map_or(0, |hall| hall.ammo)
    }

    /// Whether this is the machine of the people who live here.
    pub(crate) fn people_builds(&self, machine: MovableKind) -> bool {
        MovableKind::machine_of(self.people) == machine
    }

    /// The goods a hall waits for: those its next piece of work needs, with the
    /// number of each. `None`: there is nothing to do.
    pub(crate) fn hall_needs(&self, numbers: &crate::numbers::Numbers) -> Option<Vec<(Good, u8)>> {
        let numbers = numbers.machine(self.people);
        let product = self.machine_hall()?.next(numbers)?;
        Some(cost(numbers, product).iter().copied().filter(|c| c.1 > 0).collect())
    }
}

/// Asks for the goods of everything that is ordered.
pub(super) fn open_stacks(w: &mut World<'_>, id: BuildingId) {
    let Some((b, hall)) = state(w, id) else { return };
    let numbers = w.s.numbers.machine(b.people);
    let stacks = b.data().wants.iter().filter_map(|s| s.good.map(|good| (b.pos.plus(s.at), good)));
    let stacks: Vec<(Pos, Good)> = stacks.filter(|s| hall.wants(numbers, s.1)).collect();
    for (at, good) in stacks {
        w.withdraw_offers(at, good); // left from before
        w.add_stack(id, NewStack { at, good, amount: None, stock: None });
    }
}

/// The player orders a machine, or takes the order back, and says whether there
/// shall be ammunition. A hall that is not finished begins with it later.
pub(crate) fn order(w: &mut World<'_>, id: BuildingId, machine: bool, ammunition: bool) -> Result<(), CommandError> {
    let hall = state_mut(w, id).ok_or(CommandError::BadValue)?;
    if (hall.machine, hall.ammunition) != (machine, ammunition) {
        (hall.machine, hall.ammunition) = (machine, ammunition);
        // a site waits for other goods
        if w.s.buildings.get(id).is_some_and(|b| b.is_finished()) {
            w.reopen_stacks(id);
        }
    }
    Ok(())
}

/// Takes the goods for the next piece of work; false if there is none, or
/// something is missing.
pub(crate) fn begin(w: &mut World<'_>, id: BuildingId) -> bool {
    let Some((b, hall)) = state(w, id) else { return false };
    if hall.works_on.is_some() {
        return true; // somebody else began it
    }
    let numbers = w.s.numbers.machine(b.people);
    let Some(product) = hall.next(numbers) else { return false };
    let mut taken: Vec<(Key, u8)> = Vec::new();
    for &(good, amount) in cost(numbers, product).iter().filter(|c| c.1 > 0) {
        let is_full = |&k: &Key| {
            w.s.economy.requests.get(k).is_some_and(|r| r.good == good && w.stack_size(r.at, good) >= amount)
        };
        let Some(key) = b.requests().find(is_full) else { return false };
        taken.push((key, amount));
    }
    for (key, amount) in taken {
        for _ in 0..amount {
            w.use_good(key);
        }
    }
    if let Some(hall) = state_mut(w, id) {
        hall.works_on = Some(product);
    }
    true
}

/// How long the piece of work takes that was begun.
pub(crate) fn work_time(w: &World<'_>, id: BuildingId) -> u32 {
    let Some((b, hall)) = state(w, id) else { return 0 };
    let numbers = w.s.numbers.machine(b.people);
    match hall.works_on {
        Some(Product::Machine) => numbers.time,
        Some(Product::Ammunition) => numbers.ammo_time,
        None => 0,
    }
}

pub(crate) fn finish(w: &mut World<'_>, id: BuildingId) {
    let Some((b, _)) = state(w, id) else { return };
    let (player, door, kind) = (b.player, b.door(), MovableKind::machine_of(b.people));
    let numbers = *w.s.numbers.machine(b.people);
    let Some(hall) = state_mut(w, id) else { return };
    match hall.works_on.take() {
        Some(Product::Machine) => {
            hall.machine = false;
            w.reopen_stacks(id);
            let at = place_for(w, player, door);
            let movable = w.add_movable(kind, player, at);
            machine::fill(w, movable);
            w.notify(Notice::MachineFinished { player, movable, at });
            w.made(movable);
        }
        Some(Product::Ammunition) => {
            hall.ammo = hall.ammo.saturating_add(numbers.ammo_output).min(numbers.ammo_store);
        }
        None => {}
    }
    for m in machine::machines_at(w, player, door) {
        machine::supply(w, m, id);
    }
}

/// A free place in front of the hall that is large enough for a machine.
fn place_for(w: &World<'_>, player: u8, door: Pos) -> Pos {
    const FARTHEST: i32 = 30;
    let who = Walker { pos: door, player, own_ground: false, ship: false, large: true };
    let is_open = |p: Pos| w.g.inside(p) && w.g.standing(p) == Standing::Nobody && w.g.connected(door, p, false);
    let is_wide = |&p: &Pos| is_open(p) && !who.is_blocked(&*w.g, p) && !w.g.is_protected(p);
    rings(door, 0, FARTHEST).find(is_wide).unwrap_or(door)
}

/// A machine gets up to `wanted` pieces, if they fit it.
pub(crate) fn take_ammo(w: &mut World<'_>, id: BuildingId, machine: MovableKind, wanted: u8) -> u8 {
    if state(w, id).is_none_or(|(b, _)| !b.people_builds(machine)) {
        return 0;
    }
    let Some(hall) = state_mut(w, id) else { return 0 };
    let taken = wanted.min(hall.ammo);
    hall.ammo -= taken;
    taken
}

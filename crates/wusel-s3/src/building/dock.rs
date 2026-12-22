// Copyright (c) 2015 - 2018
//
// Ported from JSettlers (https://github.com/paulwedeck/settlers-remake), commit 6ad8c4230a4a
//
// SPDX-License-Identifier: GPL-3.0-or-later AND MIT

//! Docks: the piers of harbours and dockyards. A dock begins on a tile of the
//! shore and makes land of two tiles of water, so that people can walk on it.

use super::{Building, Part, dockyard, harbor, trade};
use crate::arena::{BuildingId, MovableId};
use crate::command::CommandError;
use crate::geo::{Dir, Pos, rings};
use crate::ground::Standing;
use crate::kinds::Passage;
use crate::notify::Notice;
use crate::read::Reader;
use crate::state::World;
use serde::{Deserialize, Serialize};

/// Tiles of water a dock covers.
const LENGTH: i32 = 2;
/// The shore may be this far from where the player wants the dock.
const SHORE_RADIUS: i32 = 10;
/// How far from its building a dock may be.
pub const FARTHEST: i32 = 25;
/// Somebody who stands on a dock that vanishes swims this far.
const SWIM_RADIUS: i32 = 20;

/// The pier of a harbour or dockyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dock {
    /// The tile on the shore where it begins.
    pub at: Pos,
    /// Leads from there out on the water.
    pub dir: Dir,
}

impl Dock {
    /// The tiles of water it covers.
    pub fn pier(&self) -> impl Iterator<Item = Pos> + use<> {
        let dock = *self;
        (1..=LENGTH).map(move |n| dock.at.steps(dock.dir, n))
    }

    /// Where a ship is, `distance` steps from the shore.
    pub fn ship_place(&self, distance: i32) -> Pos {
        self.at.steps(self.dir, distance)
    }
}

impl Building {
    pub fn dock(&self) -> Option<Dock> {
        match &self.part {
            Part::Harbor(h) => h.dock,
            Part::Dockyard(d) => d.dock,
            _ => None,
        }
    }

    /// How far from the shore its ships are.
    fn ship_distance(&self) -> i32 {
        if matches!(self.part, Part::Dockyard(_)) { dockyard::BUILDING_DISTANCE } else { harbor::LOADING_DISTANCE }
    }
}

fn store(w: &mut World<'_>, id: BuildingId, dock: Option<Dock>) {
    match w.s.buildings.get_mut(id).map(|b| &mut b.part) {
        Some(Part::Harbor(h)) => h.dock = dock,
        Some(Part::Dockyard(d)) => d.dock = dock,
        _ => {}
    }
}

impl<'a> Reader<'a> {
    /// Where the dock of a building would be if the player pointed at `p`,
    /// which must be water. `None`: there is no place for it.
    pub fn dock_site(self, building: BuildingId, p: Pos) -> Option<Dock> {
        let b = self.s.buildings.get(building).filter(|b| b.is_finished())?;
        if !matches!(b.part, Part::Harbor(_) | Part::Dockyard(_)) || !is_sea(self, p) {
            return None;
        }
        let shore = |q: &Pos| self.g.passage(*q) == Passage::Land && b.pos.distance(*q) <= FARTHEST;
        let docks = rings(p, 1, SHORE_RADIUS).filter(shore).map(|q| Dock { at: q, dir: Dir::towards(q, p) });
        let mut docks = docks.filter(|d| fits(self, b, *d));
        docks.next()
    }
}

fn is_sea(w: Reader<'_>, p: Pos) -> bool {
    w.g.inside(p) && w.g.passage(p) == Passage::Sea
}

fn fits(w: Reader<'_>, b: &Building, dock: Dock) -> bool {
    let open_shore = !w.g.is_blocked(dock.at) && !w.g.is_protected(dock.at);
    if !open_shore || !belongs_to(w, b, dock) {
        return false;
    }
    let is_free = |p: Pos| {
        let guarded = w.tile(p).is_none_or(|t| w.s.economy.is_guarded(t));
        let foreign = w.g.owner(p) != Some(b.player) && (guarded || w.g.owner(p).is_some_and(|o| !is_here(w, o)));
        w.g.standing(p) == Standing::Nobody && !foreign && !is_ship_place(w, p)
    };
    (1..=b.ship_distance()).all(|n| is_sea(w, dock.at.steps(dock.dir, n))) && dock.pier().all(is_free)
}

/// Land of players of other games is not ours to build on.
fn is_here(w: Reader<'_>, player: u8) -> bool {
    w.s.players.get(player as usize).is_some_and(|p| p.playing)
}

/// Whether ships of any dock need this place.
fn is_ship_place(w: Reader<'_>, p: Pos) -> bool {
    w.s.buildings.iter().any(|b| b.dock().is_some_and(|d| d.ship_place(b.ship_distance()) == p))
}

/// Whether the people of the building can walk to the dock.
fn belongs_to(w: Reader<'_>, b: &Building, dock: Dock) -> bool {
    let home = w.partition_at(b.door());
    w.partition(home).is_some_and(|h| h.player == Some(b.player)) && w.partition_at(dock.at) == home
}

/// Puts the dock of a building near `p`; the old one is removed.
pub(crate) fn place(w: &mut World<'_>, id: BuildingId, p: Pos) -> Result<(), CommandError> {
    let b = w.s.buildings.get(id).ok_or(CommandError::NoBuilding)?;
    if matches!(&b.part, Part::Dockyard(d) if d.order.is_some()) {
        return Err(CommandError::BadValue);
    }
    let (player, old) = (b.player, b.dock());
    let dock = w.dock_site(id, p).ok_or(CommandError::BadPlace)?;
    if let Some(old) = old {
        store(w, id, None);
        vanish(w, old);
    }
    store(w, id, Some(dock));
    w.g.set_protected(dock.at, true);
    let pier: Vec<Pos> = dock.pier().collect();
    for &p in &pier {
        w.g.set_passage(p, Passage::Land);
        w.g.set_blocked(p, false, true);
    }
    w.take_tiles(player, &pier);
    trade::start_moved(w, id);
    Ok(())
}

/// Gives the water its tiles back.
fn vanish(w: &mut World<'_>, dock: Dock) {
    let has_goods = w.stacks_at(dock.at).next().is_some() || w.building_at(dock.at).is_some();
    w.g.set_protected(dock.at, has_goods);
    let pier: Vec<Pos> = dock.pier().collect();
    for &p in &pier {
        w.g.set_passage(p, Passage::Sea);
        w.g.set_blocked(p, true, true);
    }
    for &p in &pier {
        if let Some(owner) = w.g.owner(p) {
            w.take_tiles(owner, &[p]);
        }
        if let Standing::Own(id) = w.g.standing(p) {
            swim_ashore(w, id);
        }
    }
}

/// Whoever stood on the dock gets on land if there is a place, or drowns.
fn swim_ashore(w: &mut World<'_>, id: MovableId) {
    let Some(m) = w.s.movables.get(id) else { return };
    let who = m.walker();
    let place = rings(m.pos, 1, SWIM_RADIUS).find(|&p| w.fits(crate::search::Goal::FreePlace, p, who));
    match place {
        Some(place) => w.put_down_at(id, place),
        None => w.kill(id),
    }
}

/// A dock is lost with the land it stands on.
pub(super) fn look_after(w: &mut World<'_>, id: BuildingId) {
    let Some(b) = w.s.buildings.get(id) else { return };
    let Some(dock) = b.dock().filter(|&d| !belongs_to(w.read(), b, d)) else { return };
    let (player, at) = (b.player, dock.at);
    store(w, id, None);
    vanish(w, dock);
    dockyard::give_up(w, id);
    w.notify(Notice::DockLost { player, building: id, at });
}

pub(super) fn removed(w: &mut World<'_>, b: &Building) {
    if let Some(dock) = b.dock() {
        vanish(w, dock);
    }
}

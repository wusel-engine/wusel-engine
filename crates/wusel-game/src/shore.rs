//! Ports and shipyards at the shore: which way they face the water, and the
//! water they take.
//!
//! The game's files have eight of each, one for every direction to the sea,
//! with their own ground plan, places of the piles, berth and picture. Whoever
//! builds only asks for "a port" (32) or "a shipyard" (31); the shore decides
//! which of the eight it becomes. Maps and scripts name one of the eight.

use crate::build::builds_on;
use crate::entity::{Id, Kind};
use crate::game::Game;
use crate::grid::{DIRS, Pos, Spiral, turn_right};
use crate::ids::building;
use crate::vehicle::is_water_cell;
use crate::world::{World, flag, ground};
use wusel_formats::gamedata::BuildingInfo;

/// The ports and the shipyards by their letter, A to H.
const PORTS: [u16; 8] = [52, 53, 54, 55, 56, 57, 78, 79];
const SHIPYARDS: [u16; 8] = [58, 59, 60, 61, 62, 63, 76, 77];

/// By letter: the neighbour that lies nearer to the water. The next one clockwise does, too.
const SEAWARD: [u8; 8] = [2, 3, 3, 5, 5, 0, 4, 1];

/// By letter: how a new ship lies at a shipyard; `None` = any way.
const SHIP_LIES: [Option<u8>; 8] = [Some(4), None, Some(5), Some(1), None, Some(2), Some(0), Some(3)];

/// Water this far from land and rocks is not open.
const SHALLOWS: usize = 4;

/// All directions of what is asked for as "a port" or "a shipyard".
fn directions(btype: u16) -> Option<&'static [u16; 8]> {
    match btype {
        32 => Some(&PORTS),
        31 => Some(&SHIPYARDS),
        _ => None,
    }
}

/// Does a building of this type stand at the shore (whichever way it faces)?
pub fn at_shore(btype: u16) -> bool {
    matches!(building::canonical(btype), building::PORTA | building::SHIPYARDA)
}

/// The direction of a new ship at a shipyard; `None` = any.
pub fn ship_lies(btype: u16) -> Option<u8> {
    SHIPYARDS.iter().position(|&t| t == btype).and_then(|k| SHIP_LIES[k])
}

/// The water of a port or shipyard that is closed to ships once its walls stand.
fn basin(info: &BuildingInfo, at: Pos) -> impl Iterator<Item = Pos> + '_ {
    info.water.cells(info.hotspot).chain(info.water_block.cells(info.hotspot)).map(move |(dx, dy)| at.offset(dx, dy))
}

/// The strip beside it where ships come and go.
fn fairway(info: &BuildingInfo, at: Pos) -> impl Iterator<Item = Pos> + '_ {
    info.water_free.cells(info.hotspot).map(move |(dx, dy)| at.offset(dx, dy))
}

/// Where ships lie at a port, and where a shipyard builds them.
fn berth(info: &BuildingInfo, at: Pos) -> Pos {
    at.offset(info.working_pos.0.into(), info.working_pos.1.into())
}

/// The reefs that stop ships. The other two kinds lie flat in the water.
const REEFS: [u16; 2] = [107, 109];

/// Water closed to ships: reefs, and the basin of a port or shipyard.
pub(crate) fn is_shut(w: &World, i: usize) -> bool {
    ground::is_water(w.ground[i]) && (w.flags[i] & flag::REPELLING != 0 || REEFS.contains(&w.deco[i]))
}

/// Water that the map itself closes, around its reefs. To ships it is like land: it has shallows.
pub(crate) fn is_rock(w: &World, i: usize) -> bool {
    w.flags[i] & (flag::REPELLING | flag::BUILDING) == flag::REPELLING && ground::is_water(w.ground[i])
}

impl Game {
    /// Which of the eight a port (32) or shipyard (31) becomes at `at`: the one with the most
    /// water at its side. `None` if none fits, or if the same one would fit nearer to the water.
    pub(crate) fn shore_direction(&self, player: u8, btype: u16, at: Pos) -> Option<u16> {
        let all = directions(btype)?;
        if !self.shore_ground(player, at) {
            return None;
        }
        let rules = self.rules();
        let infos = rules.data.buildings.get(self.tribe_of(player) as usize)?;
        let mut best = None;
        let mut most = 0;
        for (k, id) in all.iter().enumerate() {
            let Some(info) = infos.get(&i32::from(*id)) else { continue };
            if let Some(n) = self.water_beside(player, info, at, most) {
                (best, most) = (Some((k, info)), n);
            }
        }
        let (k, info) = best?;
        let nearer = [SEAWARD[k], turn_right(SEAWARD[k])].into_iter().map(|d| at.step(d));
        for c in nearer {
            if self.world.inside(c) && self.shore_ground(player, c) && self.water_beside(player, info, c, 0).is_some() {
                return None;
            }
        }
        Some(all[k])
    }

    /// What a port or shipyard would look like at `at` if it could stand there: the one with the
    /// most water at its side. Every other building is what it is.
    pub fn facing(&self, player: u8, btype: u16, at: Pos) -> u16 {
        let Some(all) = directions(btype) else { return btype };
        let rules = self.rules();
        let infos = rules.data.buildings.get(self.tribe_of(player) as usize);
        let wet = |id: u16| {
            let info = infos.and_then(|m| m.get(&i32::from(id)));
            info.map_or(0, |b| b.water.cells(b.hotspot).filter(|&(dx, dy)| self.is_water(at.offset(dx, dy))).count())
        };
        // (of several the first)
        all.iter().rev().copied().max_by_key(|&id| wet(id)).unwrap_or(all[0])
    }

    /// Own land for a building at the shore: free grass, or a beach with free cells around it
    /// (the water itself is not free).
    fn shore_ground(&self, player: u8, c: Pos) -> bool {
        let w = &self.world;
        let i = w.idx(c);
        w.owner[i] == player
            && self.shore_land(player, i)
            && (w.ground[i] >> 4 != 3 || DIRS.iter().map(|&(dx, dy)| c.offset(dx, dy)).all(|q| !w.inside(q) || w.flags[w.idx(q)] & flag::PLACEMENT == 0))
    }

    fn shore_land(&self, player: u8, i: usize) -> bool {
        let g = self.world.ground[i];
        self.world.flags[i] & flag::PLACEMENT == 0 && matches!(g >> 4, 1 | 3) && builds_on(self.tribe_of(player), g)
    }

    /// The number of water cells beside a port or shipyard with these masks, if it fits at `at`
    /// and they are more than `least`.
    fn water_beside(&self, player: u8, info: &BuildingInfo, at: Pos, least: u32) -> Option<u32> {
        let w = &self.world;
        let there = |c: Pos| w.inside(c) && !w.near_edge(c, 1);
        let free = |c: Pos| {
            let i = w.idx(c);
            is_water_cell(self, i) && w.flags[i] & flag::BUILDING == 0 && !is_shut(w, i)
        };
        let berth = berth(info, at);
        if !there(berth) || !free(berth) {
            return None;
        }
        let mut n = 0;
        for c in info.water.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)) {
            if !there(c) {
                return None;
            }
            let i = w.idx(c);
            if ground::is_water(w.ground[i]) {
                if !free(c) {
                    return None;
                }
                n += 1;
            } else if !self.shore_land(player, i) {
                return None;
            }
        }
        if n <= least {
            return None;
        }
        let fits = info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).all(|c| there(c) && self.shore_ground(player, c))
            && info.water_block.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).all(|c| there(c) && free(c))
            && self.open_water(berth)
            && fairway(info, at).all(|c| there(c) && free(c) && w.map_obj[w.idx(c)] == 0 && self.open_water(c));
        fits.then_some(n)
    }

    /// Deep enough for every ship: no land and no rocks near it.
    fn open_water(&self, c: Pos) -> bool {
        let w = &self.world;
        let near = || Spiral::get().up_to(SHALLOWS).iter().map(|e| c.offset(e.dx.into(), e.dy.into()));
        !w.near_edge(c, 2) && !is_shut(w, w.idx(c)) && near().all(|q| !w.inside(q) || is_water_cell(self, w.idx(q)))
    }

    /// Where ships lie at port or shipyard `b`.
    pub fn berth_of(&self, b: Id) -> Option<Pos> {
        let e = self.entities.get(b)?;
        let btype = self.entities.building(b)?.btype;
        let info = self.building_info(e.tribe, btype).filter(|_| at_shore(btype))?;
        Some(berth(&info, e.pos))
    }

    /// The water in front of a port or shipyard belongs to it from the first day; ships are kept
    /// out of its basin once the walls stand (`shut`).
    pub(crate) fn take_shore(&mut self, info: &BuildingInfo, at: Pos, shut: bool) {
        for c in basin(info, at).chain(fairway(info, at)) {
            if self.world.inside(c) {
                let i = self.world.idx(c);
                self.world.flags[i] |= flag::BUILDING;
            }
        }
        if !shut {
            return;
        }
        for c in basin(info, at) {
            if self.world.inside(c) {
                let i = self.world.idx(c);
                if ground::is_water(self.world.ground[i]) && self.world.flags[i] & flag::REPELLING == 0 {
                    self.world.flags[i] |= flag::REPELLING;
                    self.world.note_ground(i);
                }
            }
        }
    }

    /// The water of a port or shipyard that is gone. What others have there stays theirs (two of
    /// a map or of an old savegame may share some of it).
    pub(crate) fn leave_shore(&mut self, info: &BuildingInfo, at: Pos) {
        let mut left = Vec::new();
        for c in basin(info, at).chain(fairway(info, at)) {
            if self.world.inside(c) {
                let i = self.world.idx(c);
                self.world.flags[i] &= !flag::BUILDING;
                if is_shut(&self.world, i) {
                    self.world.flags[i] &= !flag::REPELLING;
                    self.world.note_ground(i);
                }
                left.push(c);
            }
        }
        if left.is_empty() {
            return;
        }
        let rules = self.rules();
        let mut others = Vec::new();
        for e in self.entities.iter().filter(|e| e.alive && e.pos.dist(at) <= 80) {
            let Kind::Building(b) = &e.kind else { continue };
            let Some(info) = rules.data.buildings.get(e.tribe as usize).and_then(|m| m.get(&i32::from(b.btype))) else { continue };
            others.extend(info.footprint.cells(info.hotspot).map(|(dx, dy)| e.pos.offset(dx, dy)));
        }
        left.sort_unstable();
        for c in others {
            if left.binary_search(&c).is_ok() {
                let i = self.world.idx(c);
                self.world.flags[i] |= flag::BUILDING;
            }
        }
        self.take_all_shores();
    }

    /// Marks the water of all ports and shipyards. Changes nothing where that is done:
    /// savegames of older versions know nothing of it.
    pub(crate) fn take_all_shores(&mut self) {
        let shores: Vec<_> = (self.entities.iter().filter(|e| e.alive))
            .filter_map(|e| match &e.kind {
                Kind::Building(b) if at_shore(b.btype) => Some((e.tribe, b.btype, e.pos, b.site.as_ref().is_none_or(|s| s.stage >= 5))),
                _ => None,
            })
            .collect();
        for (tribe, btype, at, shut) in shores {
            if let Some(info) = self.building_info(tribe, btype) {
                self.take_shore(&info, at, shut);
            }
        }
    }

    /// Is a ship on water that a site at the shore wants to close?
    pub(crate) fn ship_in_basin(&self, info: &BuildingInfo, at: Pos) -> bool {
        let w = &self.world;
        basin(info, at).any(|c| w.inside(c) && ground::is_water(w.ground[w.idx(c)]) && w.map_obj[w.idx(c)] != 0)
    }

    /// Water where a ship without anything to do does not stay: the basin of a port or shipyard,
    /// and the place where a shipyard builds the next one.
    pub(crate) fn ship_in_the_way(&self, c: Pos) -> bool {
        let w = &self.world;
        if !w.inside(c) || w.flags[w.idx(c)] & flag::BUILDING == 0 {
            return false;
        }
        let rules = self.rules();
        self.entities.iter().any(|e| {
            let Kind::Building(b) = &e.kind else { return false };
            let raised = b.site.as_ref().is_none_or(|s| s.stage >= 4);
            if !e.alive || !raised || !at_shore(b.btype) || e.pos.dist(c) > 60 {
                return false;
            }
            let info = rules.data.buildings.get(e.tribe as usize).and_then(|m| m.get(&i32::from(b.btype)));
            info.is_some_and(|info| {
                basin(info, e.pos).any(|q| q == c) || crate::workshop::is_shipyard(b.btype) && berth(info, e.pos) == c
            })
        })
    }

    /// The nearest place for a ship that is in somebody's way at `from`.
    pub(crate) fn out_of_the_way(&self, id: Id, from: Pos) -> Option<Pos> {
        let ships: Vec<Pos> = (self.veh.ids.keys().filter(|&&o| o != id))
            .filter(|&&o| self.entities.vehicle(o).is_some_and(|v| crate::vehicle::is_ship(v.vtype)))
            .filter_map(|&o| self.entities.get(o).filter(|e| e.alive).map(|e| e.pos))
            .filter(|p| p.dist(from) <= 20)
            .collect();
        let sea = self.sea(from);
        (Spiral::get().up_to(15).iter().skip(1).map(|e| from.offset(e.dx.into(), e.dy.into())))
            .filter(|&c| self.ship_nav(c) > 0 && (sea == 0 || self.sea(c) == sea))
            .filter(|&c| ships.iter().all(|s| s.dist(c) > 4))
            .find(|&c| !self.ship_in_the_way(c))
    }
}

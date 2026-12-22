// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What the players see.

use crate::State;
use crate::arena::ObjId;
use crate::data::{BuildingType, Nation};
use crate::flags::FlagLook;
use crate::geometry::{Dir, Pt};
use crate::object::Kind;
use crate::settings::Exploration;
use crate::world::RoadLook;
use serde::{Deserialize, Serialize};

/// What a player knows of a node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fog {
    Unseen,
    /// Seen once, but not now.
    Remembered(Box<Memory>),
    Visible,
}

/// A node as it was when the player saw it last.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Memory {
    /// Game frame.
    pub seen_at: u32,
    pub object: Option<Seen>,
    pub roads: [RoadLook; 3],
    pub owner: u8,
    pub stones: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seen {
    Building { typ: BuildingType, nation: Nation },
    /// `built` counts from 0 to the steps of the building; levelling sites have `None`.
    Site { typ: BuildingType, nation: Nation, built: Option<u8> },
    Flag { player: u8, nation: Nation, look: FlagLook },
    Tree { kind: u8, size: u8 },
    Granite { kind: u8, size: u8 },
}

impl State {
    pub fn fog(&self, p: Pt, player: u8) -> &Fog {
        &self.world.fog[usize::from(player)][self.world.index(p)]
    }

    pub fn sees(&self, p: Pt, player: u8) -> bool {
        *self.fog(p, player) == Fog::Visible
    }

    fn remember(&self, p: Pt) -> Memory {
        let object = self.object_at(p).and_then(|id| match &self.get(id).kind {
            Kind::Building(b) => Some(Seen::Building { typ: b.typ, nation: b.nation }),
            Kind::Site(s) => {
                let nation = self.players[usize::from(s.node.player)].nation;
                Some(Seen::Site { typ: s.typ, nation, built: (!s.planing).then_some(s.progress) })
            }
            Kind::Flag(f) => {
                let nation = self.players[usize::from(f.node.player)].nation;
                Some(Seen::Flag { player: f.node.player, nation, look: f.look })
            }
            Kind::Tree(t) => Some(Seen::Tree { kind: t.kind, size: t.size }),
            Kind::Granite(g) => Some(Seen::Granite { kind: g.kind, size: g.size }),
            _ => None,
        });
        Memory {
            seen_at: self.events.now(),
            object,
            roads: self.world.roads(p),
            owner: self.world.owner(p),
            stones: self.world.stones(p),
        }
    }

    pub(crate) fn make_visible(&mut self, p: Pt, player: u8) {
        self.mission_sees(p, player);
        let i = self.world.index(p);
        self.world.fog[usize::from(player)][i] = Fog::Visible;
    }

    pub(crate) fn make_visible_around(&mut self, p: Pt, radius: u32, player: u8) {
        self.make_visible(p, player);
        for q in self.world.size().around(p, radius) {
            self.make_visible(q, player);
        }
    }

    /// With explored fog of war the players remember the map as it is before the start.
    pub(crate) fn remember_all(&mut self) {
        let count = self.world.size().count();
        for i in 0..count {
            let memory = Fog::Remembered(Box::new(self.remember(self.world.size().point(i))));
            for fog in &mut self.world.fog {
                if !matches!(fog[i], Fog::Visible) {
                    fog[i] = memory.clone();
                }
            }
        }
    }

    /// Something that could see this node may be gone; `except` counts as gone already.
    fn recalc_visibility(&mut self, p: Pt, player: u8, except: Option<ObjId>) {
        if !self.sees(p, player) {
            // Only what is seen now can be lost from sight, and new sight is always set
            // directly; but look again, sight may have been missed.
            if self.in_sight(p, player, except) {
                self.make_visible(p, player);
            }
            return;
        }
        if matches!(self.settings.exploration, Exploration::Disabled | Exploration::Classic)
            || self.in_sight(p, player, except)
        {
            return;
        }
        let memory = self.remember(p);
        let i = self.world.index(p);
        self.world.fog[usize::from(player)][i] = Fog::Remembered(Box::new(memory));
    }

    pub(crate) fn recalc_visibility_around(&mut self, p: Pt, radius: u32, player: u8, except: Option<ObjId>) {
        self.recalc_visibility(p, player, except);
        for q in self.world.size().around(p, radius) {
            self.recalc_visibility(q, player, except);
        }
    }

    /// Does anything of the player see this node?
    fn in_sight(&self, p: Pt, player: u8, except: Option<ObjId>) -> bool {
        let size = self.world.size();
        for id in self.world.military_near(p, 3) {
            let building = self.building(id);
            if building.node.player == player
                && Some(id) != except
                && !building.never_occupied()
                && size.distance(p, self.pos(id)) <= self.numbers.house(building.typ).territory + self.numbers.border_sight
            {
                return true;
            }
        }
        let harbor = self.numbers.house(BuildingType::HarborBuilding).territory;
        for &id in &self.harbor_sites_from_sea {
            if self.node(id).player == player
                && Some(id) != except
                && size.distance(p, self.pos(id)) <= harbor + self.numbers.border_sight
            {
                return true;
            }
        }
        let own = &self.players[usize::from(player)];
        for &id in &own.usual[BuildingType::LookoutTower] {
            if self.building(id).has_worker()
                && Some(id) != except
                && size.distance(p, self.pos(id)) <= self.numbers.lookout_sight
            {
                return true;
            }
        }
        let far = self.numbers.scout_sight.max(self.numbers.soldier_sight);
        if self.scouted_from(p, player, 0) || size.rings(p, far).any(|(q, d)| self.scouted_from(q, player, d)) {
            return true;
        }
        self.seen_by_ship(p, player)
    }

    /// Is there a scout or a soldier on `p` who sees `distance` nodes far?
    fn scouted_from(&self, p: Pt, player: u8, distance: u32) -> bool {
        self.world.figures(p).iter().any(|&id| match &self.get(id).kind {
            Kind::Figure(f) => f.player == player && f.scouts() && distance <= f.sight(&self.numbers),
            Kind::Fight(fight) => distance <= self.numbers.soldier_sight && self.fights_here(fight, player),
            _ => false,
        })
    }

    fn seen_by_ship(&self, p: Pt, player: u8) -> bool {
        let size = self.world.size();
        let ships = &self.players[usize::from(player)].ships;
        ships.iter().any(|&ship| size.distance(p, self.pos(ship)) <= self.ship(ship).sight(&self.numbers))
    }

    /// Someone who sees `radius` nodes far has made a step in direction `dir` and now stands
    /// on `p`. Returns a node of enemy land that was not known before.
    pub fn move_sight(&mut self, p: Pt, player: u8, radius: u32, dir: Dir) -> Option<Pt> {
        let size = self.world.size();
        let ahead = (0..radius).fold(p, |q, _| size.neighbour(q, dir));
        self.make_visible(ahead, player);
        let mut found = None;
        for turn in [2, 4] {
            let mut q = ahead;
            for _ in 0..radius {
                q = size.neighbour(q, dir.turn(turn));
                let owner = self.world.owner(q);
                let new = match self.fog_with_allies(q, player) {
                    Fog::Unseen => true,
                    Fog::Remembered(_) => {
                        !matches!(self.fog(q, player), Fog::Remembered(own) if own.owner == owner)
                    }
                    Fog::Visible => false,
                };
                self.make_visible(q, player);
                if owner != 0 && new && self.can_attack(player, owner - 1) {
                    found = Some(q);
                }
            }
        }
        let back = dir.opposite();
        let behind = (0..=radius).fold(p, |q, _| size.neighbour(q, back));
        self.recalc_visibility(behind, player, None);
        for turn in [2, 4] {
            let mut q = behind;
            for _ in 0..radius {
                q = size.neighbour(q, back.turn(turn));
                self.recalc_visibility(q, player, None);
            }
        }
        found
    }

    /// The best view a player or (with a shared view) his allies have of a node.
    pub fn fog_with_allies(&self, p: Pt, player: u8) -> &Fog {
        let rank = |fog: &Fog| match fog {
            Fog::Unseen => 0,
            Fog::Remembered(_) => 1,
            Fog::Visible => 2,
        };
        let mut best = self.fog(p, player);
        if self.settings.shared_view {
            for other in 0..self.players.len() as u8 {
                if other != player && self.is_ally(player, other) {
                    let fog = self.fog(p, other);
                    if rank(fog) > rank(best) {
                        best = fog;
                    }
                }
            }
        }
        best
    }
}

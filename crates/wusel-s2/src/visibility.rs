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
use crate::world::{RoadLook, World};
use serde::{Deserialize, Serialize};
use wusel_threads::pieces::Pieces;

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

/// What one player knows of the land, in pieces of [`Sight::PIECE`] nodes: with many players
/// each of them never sees most of it, and that shall cost next to nothing.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Sight(Pieces<Piece, 64>);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Piece {
    Unseen,
    /// As everybody remembers it from before the start (`World::first_look`).
    First,
    Visible,
    Mixed(Vec<Fog>),
}

impl Sight {
    const PIECE: usize = 32;

    pub fn new(nodes: usize, visible: bool) -> Self {
        Self(Pieces::of(if visible { Piece::Visible } else { Piece::Unseen }, nodes.div_ceil(Self::PIECE)))
    }

    /// From a list of all nodes.
    pub fn of(nodes: &[Fog]) -> Self {
        let piece = |nodes: &[Fog]| {
            if nodes.iter().all(|f| *f == Fog::Unseen) {
                return Piece::Unseen;
            }
            if nodes.iter().all(|f| *f == Fog::Visible) {
                return Piece::Visible;
            }
            let mut nodes = nodes.to_vec();
            nodes.resize(Self::PIECE, Fog::Unseen);
            Piece::Mixed(nodes)
        };
        Self(nodes.chunks(Self::PIECE).map(piece).collect())
    }

    fn get<'a>(&'a self, node: usize, first: &'a Pieces<Fog>) -> &'a Fog {
        match &self.0[node / Self::PIECE] {
            Piece::Unseen => &Fog::Unseen,
            Piece::First => &first[node],
            Piece::Visible => &Fog::Visible,
            Piece::Mixed(nodes) => &nodes[node % Self::PIECE],
        }
    }

    fn set(&mut self, node: usize, fog: Fog, first: &Pieces<Fog>) {
        let piece = &mut self.0[node / Self::PIECE];
        let mut nodes = match piece {
            Piece::Unseen => vec![Fog::Unseen; Self::PIECE],
            Piece::Visible if fog == Fog::Visible => return,
            Piece::Visible => vec![Fog::Visible; Self::PIECE],
            Piece::First => {
                let from = node - node % Self::PIECE;
                (from..from + Self::PIECE).map(|i| first.get(i).cloned().unwrap_or(Fog::Unseen)).collect()
            }
            Piece::Mixed(nodes) => std::mem::take(nodes),
        };
        let place = &mut nodes[node % Self::PIECE];
        let new = *place != fog;
        *place = fog;
        *piece = if new && nodes.iter().all(|f| *f == Fog::Visible) { Piece::Visible } else { Piece::Mixed(nodes) };
    }

    pub fn see_everything(&mut self) {
        self.0.fill(Piece::Visible);
    }

    #[cfg(test)]
    pub fn forget_everything(&mut self) {
        self.0.fill(Piece::Unseen);
    }

    /// What was not seen up to now is remembered as it was at the start.
    fn know_everything(&mut self, first: &Pieces<Fog>) {
        for (n, piece) in self.0.iter_mut().enumerate() {
            match piece {
                Piece::Mixed(nodes) => {
                    for (i, node) in nodes.iter_mut().enumerate().filter(|(_, node)| **node != Fog::Visible) {
                        if let Some(first) = first.get(n * Self::PIECE + i) {
                            node.clone_from(first);
                        }
                    }
                }
                Piece::Unseen => *piece = Piece::First,
                Piece::First | Piece::Visible => {}
            }
        }
    }
}

impl World {
    pub(crate) fn fog(&self, node: usize, player: usize) -> &Fog {
        self.sight[player].get(node, &self.first_look)
    }

    pub(crate) fn set_fog(&mut self, node: usize, player: usize, fog: Fog) {
        self.sight[player].set(node, fog, &self.first_look);
    }
}

impl State {
    pub fn fog(&self, p: Pt, player: u8) -> &Fog {
        self.world.fog(self.world.index(p), usize::from(player))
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
        self.world.set_fog(i, usize::from(player), Fog::Visible);
    }

    pub(crate) fn make_visible_around(&mut self, p: Pt, radius: u32, player: u8) {
        self.make_visible(p, player);
        for q in self.world.size().around(p, radius) {
            self.make_visible(q, player);
        }
    }

    /// With explored fog of war the players remember the map as it is before the start.
    pub(crate) fn remember_all(&mut self) {
        let first: Pieces<_> = self.world.size().points().map(|p| Fog::Remembered(Box::new(self.remember(p)))).collect();
        for sight in self.world.sight.iter_mut() {
            sight.know_everything(&first);
        }
        self.world.first_look = first;
    }

    /// Something that could see this node may be gone; `except` counts as gone already.
    pub(crate) fn recalc_visibility(&mut self, p: Pt, player: u8, except: Option<ObjId>) {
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
        self.world.set_fog(i, usize::from(player), Fog::Remembered(Box::new(memory)));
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
                && building.holds_land()
                && size.distance(p, self.pos(id)) <= self.military_sight(self.numbers.house(building.typ).territory)
            {
                return true;
            }
        }
        let harbor = self.numbers.house(BuildingType::HarborBuilding).territory;
        for &id in &self.harbor_sites_from_sea {
            if self.node(id).player == player
                && Some(id) != except
                && size.distance(p, self.pos(id)) <= self.military_sight(harbor)
            {
                return true;
            }
        }
        if self.lookouts.iter().any(|l| l.player == player && size.distance(p, l.at) <= u32::from(l.radius)) {
            return true;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn memory(frame: u32) -> Fog {
        Fog::Remembered(Box::new(Memory { seen_at: frame, ..Memory::default() }))
    }

    /// The pieces say the same as a plain list, whatever is done to them.
    #[test]
    fn pieces_are_like_a_list() {
        const NODES: usize = 5 * Sight::PIECE + 7;
        let mut rng = crate::rng::Rng::new(7);
        for known in [false, true] {
            let mut list = vec![Fog::Unseen; NODES];
            let mut sight = Sight::new(NODES, false);
            let mut first = Pieces::default();
            let mut turn = 0;
            for around in [40, 100, 40, 170, 10] {
                for _ in 0..600 {
                    turn += 1;
                    let node = (around + rng.rand(50) as usize) % NODES;
                    let fog = if rng.rand(5) > 0 { Fog::Visible } else { memory(turn) };
                    list[node] = fog.clone();
                    sight.set(node, fog, &first);
                }
                if known && first.is_empty() {
                    first = (0..NODES as u32).map(|i| memory(1000 + i)).collect();
                    for (fog, first) in list.iter_mut().zip(&first).filter(|(f, _)| **f != Fog::Visible) {
                        *fog = first.clone();
                    }
                    sight.know_everything(&first);
                }
                assert!((0..NODES).all(|i| *sight.get(i, &first) == list[i]), "{known} {around}");
                let again = Sight::of(&list);
                assert!((0..NODES).all(|i| *again.get(i, &first) == list[i]), "{known} {around}");
            }
            (0..NODES).for_each(|i| sight.set(i, Fog::Visible, &first));
            assert!(sight.0.iter().take(5).all(|p| *p == Piece::Visible), "a piece in full view needs no list");
        }
    }
}

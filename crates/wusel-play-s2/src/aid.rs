// Copyright (C) 2005 - 2025 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Marks on the map that help to decide: how far a building reaches, where
//! military buildings can stand and what can be attacked.

use std::cell::RefCell;
use wusel_s2::State;
use wusel_s2::data::{BuildingType, Quality};
use wusel_s2::geometry::Pt;
use wusel_s2::object::Kind;
use wusel_s2::path::Finder;
use wusel_s2::visibility::{Fog, Seen};

/// Which places the map marks with a sword.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Military {
    #[default]
    Off,
    /// Where a military building may stand, while the building aid is shown.
    Building,
    /// Also buildings the player could attack now.
    Attack,
}

/// The building a player knows of at a node, also from memory.
pub fn known(state: &State, player: Option<u8>, p: Pt) -> Option<BuildingType> {
    let fog = player.map(|player| state.fog_with_allies(p, player));
    match fog {
        None | Some(Fog::Visible) => match &state.obj(state.object_at(p)?)?.kind {
            Kind::Building(b) => Some(b.typ),
            Kind::Site(s) => Some(s.typ),
            _ => None,
        },
        Some(Fog::Remembered(memory)) => match memory.object {
            Some(Seen::Building { typ, .. } | Seen::Site { typ, .. }) => Some(typ),
            _ => None,
        },
        Some(Fog::Unseen) => None,
    }
}

/// The outermost nodes a building reaches. Not on maps where the ring would meet itself.
pub fn ring(state: &State, center: Pt, reach: u32) -> Vec<Pt> {
    let size = state.world.size();
    if reach == 0 || 2 * reach >= u32::from(size.w.min(size.h)) {
        return Vec::new();
    }
    size.rings(center, reach).filter(|&(_, far)| far == reach).map(|(p, _)| p).collect()
}

/// Could a military building stand here? Others of the player must not be too near.
pub fn military_site(state: &State, p: Pt, player: u8) -> bool {
    let large = matches!(state.quality(p, player), Quality::Hut | Quality::House | Quality::Castle | Quality::Harbor);
    large && !state.military_building_near(p, player)
}

/// Buildings a player could attack; what was found is kept for a moment, because the soldiers'
/// ways have to be searched.
#[derive(Debug, Default)]
pub struct Targets(RefCell<Vec<(Pt, u32, bool)>>);

/// Game frames until a building is looked at again.
const KEPT: u32 = 40;

impl Targets {
    pub fn attackable(&self, state: &State, finder: &mut Finder, player: u8, p: Pt) -> bool {
        let Some(id) = state.building_at(p) else { return false };
        // Quick to say, and at once when a building falls or gets out of sight.
        if state.node(id).player == player || !crate::answers::attackable(state, player, p) {
            return false;
        }
        let now = state.now();
        let mut kept = self.0.borrow_mut();
        kept.retain(|&(_, since, _)| since <= now && now - since < KEPT);
        if let Some(&(.., yes)) = kept.iter().find(|k| k.0 == p) {
            return yes;
        }
        let yes = state.attackers_for(finder, player, p) > 0;
        kept.push((p, now, yes));
        yes
    }
}

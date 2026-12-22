// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What a node is worth for a kind of building, for [`Ratings`](crate::ratings::Ratings).

use super::{Stands, View};
use wusel_s2::data::BuildingType;
use wusel_s2::geometry::Pt;
use wusel_s2::ground::{Ground, ResourceKind};
use wusel_s2::settings::MineBehavior;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Worth {
    Gold,
    Iron,
    Coal,
    Granite,
    Fish,
    /// Trees for woodcutters. Other woodcutters nearby are bad, foresters are good.
    Wood,
    /// Stones for quarries.
    Stones,
    /// Free fertile ground for farms and foresters.
    Fields,
    /// Land beyond the border: where a military building brings something.
    Frontier,
}

impl Worth {
    pub const ALL: [Self; 9] = [
        Self::Gold,
        Self::Iron,
        Self::Coal,
        Self::Granite,
        Self::Fish,
        Self::Wood,
        Self::Stones,
        Self::Fields,
        Self::Frontier,
    ];

    /// So far around a building it counts, and also what one node is worth.
    pub fn radius(self) -> u32 {
        match self {
            Self::Gold | Self::Iron | Self::Coal | Self::Granite => 2,
            Self::Fish | Self::Frontier => 5,
            Self::Wood | Self::Stones => 8,
            Self::Fields => 3,
        }
    }

    /// Can there be more of it later than now?
    pub fn grows_back(self) -> bool {
        matches!(self, Self::Wood | Self::Fields | Self::Frontier)
    }

    /// The ore of a mine and its place among the options of the match.
    fn ore(self) -> Option<(ResourceKind, usize)> {
        Some(match self {
            Self::Granite => (ResourceKind::Granite, 0),
            Self::Coal => (ResourceKind::Coal, 1),
            Self::Iron => (ResourceKind::Iron, 2),
            Self::Gold => (ResourceKind::Gold, 3),
            _ => return None,
        })
    }
}

/// What a node is worth by itself.
pub fn worth(view: View, of: Worth, p: Pt) -> i16 {
    let state = view.state();
    let full = of.radius() as i16;
    let below = || state.world.land.below(p);
    // Two kinds of buildings that matter, with their values.
    let buildings = |a: (BuildingType, i16), b: (BuildingType, i16)| match view.own_building(p) {
        Some(typ) if typ == a.0 => a.1,
        Some(typ) if typ == b.0 => b.1,
        _ => 0,
    };
    match of {
        Worth::Wood => match view.stands(p) {
            Stands::Tree if below().walkable() => full,
            Stands::Other => buildings((BuildingType::Woodcutter, -40), (BuildingType::Forester, 20)),
            _ => 0,
        },
        Worth::Stones if view.stands(p) == Stands::Granite && below().walkable() => full,
        Worth::Stones => 0,
        Worth::Fields => match view.stands(p) {
            Stands::Nothing if below().fertile() => full,
            Stands::Other => buildings((BuildingType::Forester, -40), (BuildingType::Farm, -20)),
            _ => 0,
        },
        Worth::Frontier => {
            if view.is_own(p) && !view.is_border(p) {
                return 0;
            }
            // What nobody has seen may be land as well.
            let land = !view.has_seen(p) || below().walkable() || state.world.land.lower_right(p).walkable();
            if land { full } else { 0 }
        }
        Worth::Fish => if view.resource(p).has(ResourceKind::Fish) { full } else { 0 },
        Worth::Gold | Worth::Iron | Worth::Coal | Worth::Granite => {
            let Some((kind, option)) = of.ore() else { return 0 };
            let found = view.resource(p);
            match state.settings.options.mines[option] {
                MineBehavior::WorksEverywhere if state.world.around(p).iter().any(|s| s.allows == wusel_s2::ground::Use::Mine) => full,
                MineBehavior::SlowExhaustion if found.has(kind) => i16::from(found.amount).min(full),
                _ if found.has(kind) => full,
                _ => 0,
            }
        }
    }
}

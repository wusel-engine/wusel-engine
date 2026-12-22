// SPDX-License-Identifier: GPL-3.0-or-later

//! For others who decide while this computer player does the work: scripts, player-made
//! computer players, people who give advice.
//!
//! They keep a [`Mind`] and let it think every tick. In between they look at the match with
//! [`Mind::with_view`] and change [`Mind::steer`], [`Mind::pace`] or
//! [`Mind::style`](super::Style), or ask for something once with the functions here.

use super::Mind;
use wusel_ai::s2::View;
use wusel_s2::data::BuildingType;

/// What it shall do differently from now on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steer {
    /// At least so many of these, besides what it wants itself.
    pub buildings: Vec<(BuildingType, u32)>,
    /// No attacks of its own accord.
    pub peace: bool,
    /// Enough nodes of land: no more military buildings.
    pub land: Option<u32>,
}

impl Mind {
    /// Does it look for places for this kind of building in vain?
    pub fn has_no_place(&self, v: View, typ: BuildingType) -> bool {
        let centers = v.own().warehouses.len() + v.own().military.len();
        self.no_place[typ] as usize >= centers.max(1)
    }

    /// Tears down some buildings of a kind, the youngest first, but keeps one. Answers how
    /// many go.
    pub fn tear_down_some(&mut self, v: View, typ: BuildingType, count: usize) -> usize {
        let all = v.workplaces(typ);
        let places = all.iter().skip(1).rev().map(|&id| v.state().pos(id));
        let places: Vec<_> = places.filter(|&p| !self.is_going(p)).take(count).collect();
        for &p in &places {
            self.tear_down(v, p);
        }
        places.len()
    }
}

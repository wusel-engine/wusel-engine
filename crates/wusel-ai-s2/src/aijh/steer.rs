// SPDX-License-Identifier: GPL-3.0-or-later

//! For others who decide while this computer player does the work: scripts, player-made
//! computer players, people who give advice.
//!
//! They keep a [`Mind`] and let it think every tick. In between they look at the match with
//! [`Mind::with_view`] and change [`Mind::steer`], [`Mind::pace`] or
//! [`Mind::style`](super::Style), or ask for something once with the functions here.

use super::Mind;
use wusel_ai::s2::View;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, TRANSPORT_GROUP, TRANSPORT_GROUPS};
use wusel_s2::geometry::Pt;

/// What it shall do differently from now on.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Steer {
    /// At least so many of these, besides what it wants itself.
    pub buildings: Vec<(BuildingType, u32)>,
    /// No attacks of its own accord.
    pub peace: bool,
    /// Enough nodes of land: no more military buildings.
    pub land: Option<u32>,
    /// It trains no more soldiers when it has so many.
    pub soldiers: Option<u32>,
    /// No attack of its own accord with fewer soldiers.
    pub least_attackers: u32,
}

impl Mind {
    /// Does it look for places for this kind of building in vain?
    pub fn has_no_place(&self, v: View, typ: BuildingType) -> bool {
        let centers = v.own().warehouses.len() + v.own().military.len();
        self.no_place[typ] as usize >= centers.max(1)
    }

    /// Wants some more military buildings: around those at the edge of its land, or around the
    /// warehouses as long as there are none.
    pub fn expand(&mut self, v: View, count: usize) {
        let size = v.size();
        let place = |id| v.state().pos(id);
        let is_edge = |p: &Pt| size.around(*p, EDGE).any(|q| v.is_border(q));
        const EDGE: u32 = 8;
        let mut around: Vec<Pt> = v.military().map(place).filter(is_edge).collect();
        if around.is_empty() {
            around = v.warehouses().map(place).collect();
        }
        for _ in 0..count {
            if let Some(center) = self.chance.pick(&around) {
                self.want_military(v, center);
            }
        }
    }

    /// Carriers take this good first, with those that share its place in the window. Answers
    /// whether that is new.
    pub fn carry_first(&mut self, v: View, good: Good) -> bool {
        let mut places = [0; TRANSPORT_GROUPS];
        for (good, group) in Good::ALL.into_iter().zip(TRANSPORT_GROUP) {
            places[usize::from(group)] = v.own().transport[good];
        }
        let group = usize::from(TRANSPORT_GROUP[good.counted() as usize]);
        let old = places[group];
        for place in places.iter_mut().filter(|p| **p < old) {
            *place += 1;
        }
        places[group] = 0;
        if old > 0 {
            self.order(Command::Transport { places });
        }
        old > 0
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

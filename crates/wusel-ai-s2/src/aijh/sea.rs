// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Harbours, ships, expeditions and attacks across the sea.

use super::Mind;
use super::army::Target;
use wusel_ai::s2::View;
use wusel_s2::ObjId;
use wusel_s2::commands::{Command, ShipOrder};
use wusel_s2::data::BuildingType;
use wusel_s2::geometry::Pt;
use wusel_s2::seas::ShipDir;
use wusel_s2::settings::SeaAttack;
use wusel_s2::ships::ShipState;

use BuildingType as B;

impl Mind {
    /// A harbour collects for an expedition as long as there is a free place for another one.
    fn is_expedition_useful(&self, v: View, harbor: ObjId) -> bool {
        // The window of the harbour tells everybody as much.
        !v.state().colonies_from(harbor).is_empty()
    }

    fn set_expedition(&mut self, v: View, harbor: ObjId, start: bool) {
        if v.state().harbor(harbor).expedition.is_some() != start {
            self.order(Command::Expedition { harbor: v.state().pos(harbor), start });
        }
    }

    pub(crate) fn check_expeditions(&mut self, v: View) {
        for &harbor in &v.own().harbors {
            let start = self.is_expedition_useful(v, harbor);
            self.set_expedition(v, harbor, start);
        }
        for &ship in &v.own().ships {
            self.guide_expedition(v, ship);
        }
    }

    /// A new harbour, by its own work or by an expedition.
    pub(crate) fn harbor_finished(&mut self, v: View, p: Pt) {
        // Somebody has to defend it.
        self.order(Command::Reserve { at: p, rank: 0, count: 1 });
        if let Some(harbor) = v.state().building_at(p)
            && self.is_expedition_useful(v, harbor)
        {
            self.set_expedition(v, harbor, true);
        }
    }

    /// Tells a waiting expedition what to do: settle if possible, else look elsewhere.
    pub(crate) fn guide_expedition(&mut self, v: View, ship: ObjId) {
        let state = v.state();
        let Some(number) = v.own().ships.iter().position(|&s| s == ship) else { return };
        if state.ship(ship).state != ShipState::ExpeditionWaiting {
            return;
        }
        let order = if state.can_settle(ship) {
            ShipOrder::Settle
        } else {
            let mut directions = ShipDir::ALL;
            self.chance.shuffle(&mut directions);
            let free = directions.into_iter().find(|&dir| state.next_harbor_place(ship, dir).is_some());
            free.map_or(ShipOrder::Cancel, ShipOrder::Sail)
        };
        self.order(Command::Ship { ship: number as u32, order });
    }

    /// There is another ship. The shipyard stops when there are enough.
    pub(crate) fn ship_built(&mut self, v: View, ship: ObjId) {
        const NEAR: u32 = 12;
        let yards = v.workplaces(B::Shipyard);
        let ships = v.own().ships.len();
        let more = match self.seas_with_harbors(v) {
            0 => false,
            1 => ships <= v.state().world.seas.harbors.len(),
            _ => ships < (3 * yards.len()).min(7),
        };
        let at = v.state().pos(ship);
        let far = |&yard: &ObjId| v.distance(v.state().pos(yard), at);
        let yard = yards.iter().copied().filter(|y| far(y) < NEAR).min_by_key(far);
        if let Some(yard) = yard.filter(|_| !more) {
            self.order(Command::Production { at: v.state().pos(yard), on: false });
        }
    }

    /// Like [`Mind::try_to_attack`], but by ship. Buildings with nobody inside come first.
    pub(crate) fn try_sea_attack(&mut self, v: View) {
        /// Places for harbours it looks at each time.
        const LOOKS: usize = 15;
        /// So far around them it looks for enemies.
        const AROUND: u32 = 40;
        let state = v.state();
        let own = v.own();
        if state.settings.options.sea_attack == SeaAttack::Off || own.ships.is_empty() || own.harbors.is_empty() {
            return;
        }
        let mut seas: Vec<u16> = own.ships.iter().map(|&s| state.ship(s).sea).collect();
        seas.sort_unstable();
        seas.dedup();
        self.budget.spend(300 * seas.len());
        if seas.iter().all(|&sea| state.sea_force(&mut self.finder, self.me, sea).soldiers == 0) {
            return;
        }
        let mut places: Vec<Pt> = state.world.seas.harbors.iter().map(|h| h.pos).filter(|&p| v.has_seen(p)).collect();
        self.chance.shuffle(&mut places);
        let (mut empty, mut others): (Vec<Target>, Vec<Target>) = Default::default();
        for p in places.into_iter().take(LOOKS) {
            for building in v.enemies_near(p, AROUND) {
                let target = Target { building, at: state.pos(building) };
                if !v.is_attackable(building) || empty.contains(&target) || others.contains(&target) {
                    continue;
                }
                if v.is_empty_warehouse(building) { empty.push(target) } else { others.push(target) }
            }
        }
        self.chance.shuffle(&mut others);
        // The search for landing places is long; a few will do, there is another time.
        const TRIES: usize = 5;
        for (target, one) in empty.iter().map(|t| (t, true)).chain(others.iter().map(|t| (t, false))).take(TRIES) {
            self.budget.spend(1500);
            let soldiers = state.sea_attackers_for(&mut self.finder, self.me, target.at);
            if soldiers > 0 {
                let soldiers = if one { 1 } else { soldiers };
                self.order(Command::SeaAttack { at: target.at, soldiers, strong: true });
                return;
            }
        }
    }
}

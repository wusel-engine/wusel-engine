// Copyright (C) 2005 - 2021 Settlers Freaks (sf-team at siedler25.org)
//
// Ported from s25client (https://github.com/Return-To-The-Roots/s25client), commit ae98f3f488e6
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Things it looks after now and then.

use super::Mind;
use wusel_ai::s2::View;
use wusel_s2::buildings::military::Border;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good};
use wusel_s2::geometry::Pt;

use BuildingType as B;

impl Mind {
    /// A single forester rests as long as there is little land and all of it is needed.
    pub(crate) fn check_foresters(&mut self, v: View) {
        let foresters = v.workplaces(B::Forester);
        let own = v.own();
        let rests = foresters.len() == 1 && own.military.len() < 3 && own.sites.len() < 3;
        if let Some(&first) = foresters.first()
            && v.state().usual(first).stopped != rests
        {
            self.order(Command::Production { at: v.state().pos(first), on: !rests });
        }
    }

    /// Granite mines eat for nothing when there are stones enough.
    pub(crate) fn check_granite_mines(&mut self, v: View) {
        let stones = v.in_stock(Good::Stones);
        let on = stones < 100 || stones < 15 * v.own().warehouses.len() as u32;
        for &mine in v.workplaces(B::GraniteMine) {
            if v.state().usual(mine).stopped == on {
                self.order(Command::Production { at: v.state().pos(mine), on });
            }
        }
    }

    /// Tears down sawmills that never get any wood, but not the last three.
    pub(crate) fn check_sawmills(&mut self, v: View) {
        const ENOUGH: usize = 3;
        let state = v.state();
        let sawmills = v.workplaces(B::Sawmill);
        let idle = |&id: &wusel_s2::ObjId| {
            let usual = state.usual(id);
            state.building(id).has_worker() && usual.productivity == 0 && usual.goods[0] == 0
        };
        let spare = sawmills.len().saturating_sub(ENOUGH);
        for id in sawmills.iter().copied().filter(idle).take(spare) {
            let p = state.pos(id);
            if !self.is_going(p) {
                self.tear_down(v, p);
            }
        }
    }

    /// A tower or fortress far from every border, where soldiers get their coins in peace.
    pub(crate) fn find_upgrade(&mut self, v: View) -> Option<Pt> {
        let state = v.state();
        let inland = |id: &wusel_s2::ObjId| {
            matches!(state.building(*id).typ, B::Watchtower | B::Fortress) && state.military(*id).border == Border::Far
        };
        let candidates: Vec<_> = v.military().filter(inland).collect();
        self.upgrade = candidates.iter().find(|&&id| state.is_connected(id)).map(|&id| state.pos(id));
        if self.upgrade.is_none() {
            for id in candidates {
                self.want_connection(v.flag_place(id));
            }
        }
        self.upgrade
    }
}

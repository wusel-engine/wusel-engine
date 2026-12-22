// SPDX-License-Identifier: GPL-3.0-or-later

//! Sends geologists to the mountains. Return to the Roots has nothing like it, for its
//! computer player knows all ore from the beginning. This is for one who does not.

use super::{Awaited, Mind};
use wusel_ai::grid::Grid;
use wusel_ai::s2::View;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, Job};
use wusel_s2::geometry::Pt;
use wusel_s2::ground::Use;

use BuildingType as B;

/// Geologists on their way or at work at the same time.
const AT_ONCE: usize = 2;
/// A geologist digs in the rings next to the flag.
const DIGS: u32 = 3;
/// It looks so far around one of its buildings.
const AROUND: u32 = 15;
/// So many good nodes are worth a geologist.
const WORTHWHILE: i32 = 10;

impl Mind {
    /// Could somebody go? A hammer more or less does not matter then.
    pub(crate) fn has_geologist(&self, v: View) -> bool {
        const HAMMERS: u32 = 3;
        v.own().flag_workers.len() < AT_ONCE
            && (v.people_in_stock(Job::Geologist) > 0 || v.in_stock(Good::Hammer) > HAMMERS)
    }

    /// If it wants mines and does not know where, somebody has to look.
    pub(crate) fn survey(&mut self, v: View) {
        let mines = [B::GoldMine, B::IronMine, B::CoalMine, B::GraniteMine];
        if !self.has_geologist(v) || !mines.iter().any(|&m| self.is_wanted(v, m)) {
            return;
        }
        let places: Vec<_> = v.military().chain(v.warehouses()).collect();
        let Some(center) = self.chance.pick(&places).map(|id| v.state().pos(id)) else { return };
        let world = &v.state().world;
        let is_mountain = |p: &Pt| world.around(*p).iter().all(|s| s.allows == Use::Mine);
        let mountain: Vec<Pt> = Grid::disc(v.size(), center, AROUND + DIGS).filter(is_mountain).collect();
        self.budget.spend(2000);
        if (mountain.len() as i32) < WORTHWHILE {
            return;
        }
        // Unknown nodes nearby; the known ones say that somebody was here.
        let worth = |p: Pt| -> i32 {
            let near = mountain.iter().filter(|&&q| v.distance(p, q) <= DIGS);
            near.map(|&q| if v.is_surveyed(q) { -3 } else { 1 }).sum()
        };
        let home = self.home_flag(v, center);
        let homes = home.map(|home| wusel_ai::s2::roads::Distances::from(v, home));
        let is_joined = |p: Pt| v.own_flag(p).is_some_and(|f| homes.as_ref().is_some_and(|h| h.to(f).is_some()));
        let flags = Grid::disc(v.size(), center, AROUND).filter(|&p| is_joined(p));
        let best = flags.map(|p| (worth(p), p)).max_by_key(|&(worth, _)| worth).filter(|b| b.0 >= WORTHWHILE);
        if let Some((_, flag)) = best {
            self.order(Command::CallSpecialist { flag, job: Job::Geologist });
            return;
        }
        // No flag up there yet: a road to a good place first.
        const LOOKS: usize = 40;
        let mut best = None;
        for _ in 0..LOOKS {
            let Some(p) = self.chance.pick(&mountain) else { break };
            let good = self.is_quiet(p) && self.reach.is_reached(v, p) && v.flag_fits(p);
            let worth = if good { worth(p) } else { 0 };
            if worth >= WORTHWHILE && best.is_none_or(|(most, _)| worth > most) {
                best = Some((worth, p));
            }
        }
        self.budget.spend(LOOKS * 20);
        if let Some((_, p)) = best {
            self.order(Command::SetFlag { at: p });
            self.wait_for(v, p, Awaited::Flag);
            self.want_connection(p);
        }
    }
}

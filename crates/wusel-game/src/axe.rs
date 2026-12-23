//! Viking axe warriors against military buildings.
//!
//! Immediate check: the enemy military building (warrior type 12, not Dark
//! Tribe) within 15 cells with the nearest builder spot (buildingInfo
//! `builder` offsets), at most 2 cells from the warrior, is attacked directly.
//! Scan: such buildings within 21 cells with a builder spot within 8 → the
//! warrior walks to the nearest builder spot. Otherwise he fights units
//! like a swordsman (class A, combat.rs). The hit goes through the
//! building's Decrease (`(d−5)/2`, military.rs).

use crate::entity::Id;
use crate::game::Game;
use crate::grid::Pos;
use crate::military::{DARK_TRIBE, bt, tf, wt};

/// What an axe warrior does about buildings.
pub enum AxeAct {
    Attack(Id),
    /// To a builder's spot at a building.
    Walk(Id, Pos),
}

pub const IMMEDIATE_RANGE: i32 = 15;
pub const IMMEDIATE_SPOT: i32 = 2;
pub const SCAN_RANGE: i32 = 21;
pub const SCAN_SPOT: i32 = 8;

impl Game {
    /// Building checks of axe warrior `id` (run at his full checks).
    pub(crate) fn axe_vs_buildings(&self, id: Id) -> Option<AxeAct> {
        let e = self.entities.get(id)?;
        let (pos, owner) = (e.pos, e.owner);
        if !self.enemy_near(pos, owner) {
            return None;
        }
        // (building distance, spot distance, building, spot)
        let mut cands: Vec<(i32, i32, Id, Pos)> = Vec::new();
        for (&b, t) in &self.mil.towers {
            let Some(be) = self.entities.get(b).filter(|x| x.alive && x.uid == t.uid) else {
                continue;
            };
            let d = be.pos.dist(pos);
            if d > SCAN_RANGE || be.tribe == DARK_TRIBE || !self.enemies(owner, be.owner) {
                continue;
            }
            let Some(bl) = self.entities.building(b) else {
                continue;
            };
            if !bt::is_tower(bl.btype) || bl.site.is_some() {
                continue;
            }
            if !matches!(self.target_props(b), Some((w, f)) if w == wt::MIL_BUILDING && f & tf::MELEE != 0)
            {
                continue;
            }
            let Some(info) = self.building_info(be.tribe, bl.btype) else {
                continue;
            };
            let spot = info
                .builders
                .iter()
                .map(|&(dx, dy, _)| be.pos.offset(dx, dy))
                .filter(|&c| self.world.inside(c) && !self.world.blocked(c))
                .min_by_key(|&c| (c.dist(pos), c.y, c.x));
            if let Some(s) = spot {
                cands.push((d, s.dist(pos), b, s));
            }
        }
        if let Some(c) = cands
            .iter()
            .filter(|c| c.0 <= IMMEDIATE_RANGE && c.1 <= IMMEDIATE_SPOT)
            .min_by_key(|c| (c.1, c.0, c.2))
        {
            return Some(AxeAct::Attack(c.2));
        }
        cands
            .iter()
            .filter(|c| c.1 <= SCAN_SPOT)
            .min_by_key(|c| (c.1, c.0, c.2))
            .map(|c| AxeAct::Walk(c.2, c.3))
    }
}

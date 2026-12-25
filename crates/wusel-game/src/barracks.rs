//! Barracks and recruitment: carriers plus weapons (plus gold bars,
//! armour) become soldiers.

use crate::entity::{Activity, Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::Pos;
use crate::ids::{good, settler};
use crate::military::{Barracks, RecruitJob, Unit};

/// One recruitment entry.
pub struct RecruitNeed {
    pub stype: u16,
    /// 0 sword, 1 bow, 2 special.
    pub class: u8,
    pub level: u8,
    pub weapon: u8,
    pub extra: u8,
}

/// Recruitment entry `slot` (0..9) of a tribe, if the tribe has it.
pub fn recruit_need(tribe: u8, slot: usize) -> Option<RecruitNeed> {
    let lvl = (slot % 3) as u8 + 1;
    let (stype, class, weapon) = match slot {
        0..=2 => (29 + lvl as u16 - 1, 0, good::SWORD),
        3..=5 => (32 + lvl as u16 - 1, 1, good::BOW),
        6..=8 => {
            let (base, weapon) = match tribe {
                0 => (35, good::SWORD),
                1 => (38, good::BATTLEAXE),
                2 => (41, good::BLOWGUN),
                4 => (61, good::BACKPACKCATAPULT),
                _ => {
                    let f = crate::folk::get(tribe)?;
                    (f.fighter, f.weapon)
                }
            };
            (base + lvl as u16 - 1, 2, weapon)
        }
        9 => {
            return Some(RecruitNeed {
                stype: crate::military::SQUAD_LEADER,
                class: 0,
                level: 4,
                weapon: good::SWORD,
                extra: good::ARMOR,
            });
        }
        _ => return None,
    };
    Some(RecruitNeed {
        stype,
        class,
        level: lvl,
        weapon,
        extra: 0,
    })
}

impl Game {
    /// Input pile of the barracks holding `g`.
    fn barracks_pile(&self, id: Id, g: u8) -> Option<Id> {
        let b = self.entities.building(id)?;
        b.piles.iter().copied().find(|&p| {
            self.entities
                .pile(p)
                .is_some_and(|pl| pl.role == PileRole::Deliver && pl.good == g)
        })
    }

    fn pile_available(&self, p: Option<Id>) -> u8 {
        p.and_then(|p| self.entities.pile(p))
            .map_or(0, |p| p.available())
    }

    /// Barracks logic update.
    pub fn update_barracks(&mut self, id: Id) {
        let Some(e) = self.entities.get(id).filter(|e| e.alive) else {
            return;
        };
        let (uid, owner, at, tribe) = (e.uid, e.owner, e.pos, e.tribe);
        if !self.mil.barracks.get(&id).is_some_and(|b| b.uid == uid) {
            self.mil.barracks.insert(
                id,
                Barracks {
                    uid,
                    next: 0,
                    last_class: 2,
                },
            );
        }
        // no inhabitant: its input piles always request goods
        if let Some(b) = self.entities.building_mut(id) {
            b.worker_inside = true;
        }
        let delay = self.numbers().barracks_ticks as u32 + (self.rng.next() & 2);
        self.sched.register(id, delay);
        if !self.entities.building(id).is_some_and(|b| b.working) {
            return;
        }
        let orders = self
            .mil
            .players
            .get(owner as usize - 1)
            .map_or([0; 10], |p| p.recruit);
        if orders.iter().all(|&o| o == 0) {
            self.mil.barracks.get_mut(&id).unwrap().last_class = 2;
            return;
        }
        let last = self.mil.barracks[&id].last_class;
        let mut best: Option<((u8, u8), usize)> = None;
        for (k, &o) in orders.iter().enumerate() {
            if o == 0 {
                continue;
            }
            let Some(need) = recruit_need(tribe, k).filter(|n| !self.is_forbidden_unit(owner, n.stype)) else {
                continue;
            };
            let cost = self.numbers().recruit(need.stype);
            let ok = self.pile_available(self.barracks_pile(id, need.weapon)) as i32 >= cost.weapon
                && (need.extra == 0
                    || self.pile_available(self.barracks_pile(id, need.extra)) as i32 >= cost.armor)
                && self.pile_available(self.barracks_pile(id, good::GOLDBAR)) as i32 >= cost.gold;
            if !ok {
                continue;
            }
            let rot = (last + 3 - need.class) % 3;
            let key = (need.level, rot);
            if best.is_none_or(|b| key > b.0) {
                best = Some((key, k));
            }
        }
        let Some((_, k)) = best else {
            return;
        };
        let need = recruit_need(tribe, k).unwrap();
        let Some(c) = self.recruit_carrier(id, owner, at) else {
            self.notice_for(id, crate::notices::Notice::NoSettler);
            return;
        };
        self.mil.barracks.get_mut(&id).unwrap().last_class = need.class;
        if let Some(p) = self.mil_player(owner) {
            if p.recruit[k] < 100 {
                p.recruit[k] -= 1;
            }
        }
        let mut goods = Vec::new();
        let cost = self.numbers().recruit(need.stype);
        for (g, n) in [
            (need.weapon, cost.weapon as u8),
            (need.extra, cost.armor as u8),
            (good::GOLDBAR, cost.gold as u8),
        ] {
            if g == 0 || n == 0 {
                continue;
            }
            if let Some(p) = self.barracks_pile(id, g) {
                self.entities.pile_mut(p).unwrap().leaving += n;
                goods.push((p, n));
            }
        }
        let cuid = self.entities.get(c).unwrap().uid;
        let mut u = Unit::new(cuid);
        u.recruit = Some(RecruitJob {
            barracks: id,
            stype: need.stype,
            goods,
        });
        self.mil.units.insert(c, u);
        self.start_activity(c, Activity::Military);
    }

    /// Free carrier nearest to the barracks, if the sector has more than
    /// the minimum. (Nearest to its middle, which may be behind the house, or to the door where
    /// he has to go, `Tweaks::small_repairs`.)
    fn recruit_carrier(&self, id: Id, owner: u8, at: Pos) -> Option<Id> {
        let door = || {
            let (tribe, btype) = (self.entities.get(id)?.tribe, self.entities.building(id)?.btype);
            self.building_info(tribe, btype).map(|i| at.offset(i.door.0, i.door.1))
        };
        let at = if self.tweaks.small_repairs { door().unwrap_or(at) } else { at };
        let eco = self.entity_eco(id);
        if eco == 0 {
            return None;
        }
        let mut free: Vec<(i32, Id)> = Vec::new();
        for e in self.entities.of(owner) {
            let Kind::Settler(s) = &e.kind else { continue };
            if e.alive
                && e.owner == owner
                && s.stype == settler::CARRIER
                && s.is_idle()
                && s.home == 0
                && s.carrying == 0
                && !s.strike
                && self.eco_of(e.pos) == eco
            {
                free.push((e.pos.dist(at), e.id));
            }
        }
        // (counting is only worth it if somebody could go)
        let (_, first) = *free.iter().min()?;
        (self.may_take_carriers(owner, Some(eco)) && self.ai_spares_a_soldier(owner)).then_some(first)
    }

    /// Change a recruitment order.
    pub fn recruit_order(&mut self, barracks: Id, slot: u8, delta: i16) {
        let Some((owner, tribe)) = self.entities.get(barracks).map(|e| (e.owner, e.tribe)) else {
            return;
        };
        if delta > 0 && recruit_need(tribe, slot.into()).is_some_and(|n| self.is_forbidden_unit(owner, n.stype)) {
            return;
        }
        if let Some(p) = self.mil_player(owner) {
            if let Some(o) = p.recruit.get_mut(slot as usize) {
                *o = i16::from(*o).saturating_add(delta).clamp(0, 100) as u8;
            }
        }
    }
}

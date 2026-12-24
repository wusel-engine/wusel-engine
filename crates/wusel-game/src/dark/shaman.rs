//! Shamans (class S): a mana pool of their own (`DTShamanManaPool`),
//! refilled on dark land; they enslave enemy civilians in range 1..3
//! (`DTManaCostEnslave`; the civilian becomes a slave 5 ticks later), rot
//! crops (Dark spell 2, `DTManaCostRot`) and teleport piles of boards / iron
//! bars to their manakopter hall (Dark spell 7, `DTManaCostTeleport`).
//! Shaman spells cost no player mana.

use super::{DarkEvent, Pending, SLAVE, Shaman, ShamanSpell, Task, Worker};
use crate::entity::{Activity, Id, Kind, PileRole};
use crate::game::Game;
use crate::grid::{Pos, Spiral, direction_of};
use crate::ids::good;
use crate::military::{Class, DOOR_TYPE, Mode, warrior_type};
use crate::walk::wflag;

/// Delay between the cast and the civilian becoming a slave.
const ENSLAVE_DELAY: u32 = 5;
/// "Enemy territory within 9 cells" gate.
const GATE_RADIUS: usize = 9;
/// Aggro scan of class S: rings 1..3 attack, scan 10.
const RANGE: i32 = 3;
const SCAN: i32 = 10;
/// Range of the rot and teleport spells (cast at a target cell).
const SPELL_RANGE: i32 = 8;
const FULL_UPDATE: u32 = 30;

impl Game {
    fn shaman_pool(&self) -> i32 {
        self.ai_cfg("DTShamanManaPool", 10).max(0)
    }

    fn shaman_cost(&self, s: ShamanSpell) -> i32 {
        match s {
            ShamanSpell::Enslave => self.ai_cfg("DTManaCostEnslave", 5),
            ShamanSpell::Rot => self.ai_cfg("DTManaCostRot", 5),
            ShamanSpell::Teleport => self.ai_cfg("DTManaCostTeleport", 5),
        }
        .max(0)
    }

    /// Shaman mana (for the UI / AI).
    pub fn shaman_mana(&self, id: Id) -> Option<i32> {
        let uid = self.entities.get(id)?.uid;
        self.dark
            .shamans
            .get(&id)
            .filter(|s| s.uid == uid)
            .map(|s| s.mana)
    }

    fn shaman_rec(&mut self, id: Id) -> Option<&mut Shaman> {
        let uid = self.entities.get(id)?.uid;
        let pool = self.shaman_pool();
        let tick = self.tick;
        let s = self.dark.shamans.entry(id).or_insert(Shaman {
            uid,
            mana: pool,
            next_full: tick,
            cast: None,
            cast_until: 0,
            chase: None,
            order: None,
        });
        if s.uid != uid {
            *s = Shaman {
                uid,
                mana: pool,
                next_full: tick,
                cast: None,
                cast_until: 0,
                chase: None,
                order: None,
            };
        }
        Some(s)
    }

    /// Player/AI order: cast `spell` at `at` (walks into range first).
    pub fn shaman_order(&mut self, id: Id, spell: ShamanSpell, at: Pos) {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        if self.unit(id).is_none_or(|u| u.inside) || !self.world.inside(at) || self.spared(owner, at) {
            return;
        }
        if let Some(s) = self.shaman_rec(id) {
            s.order = Some((spell, at));
            s.chase = None;
        }
        self.sched.register(id, 1);
    }

    /// Shaman hook of the unit state machine (combat.rs). Returns false to
    /// let the normal unit logic (walking orders) run this update.
    pub(crate) fn update_shaman(&mut self, id: Id) -> bool {
        let handled = self.shaman_logic(id);
        if !handled {
            // standing shamans wait for their next full update
            let nf = self
                .dark
                .shamans
                .get(&id)
                .map_or(self.tick, |s| s.next_full);
            if let Some(u) = self.unit_mut(id) {
                u.next_full = nf;
            }
        }
        handled
    }

    fn shaman_logic(&mut self, id: Id) -> bool {
        let tick = self.tick;
        let Some((pos, owner)) = self.entities.get(id).map(|e| (e.pos, e.owner)) else {
            return false;
        };
        if self
            .unit(id)
            .is_some_and(|u| u.frozen_until > tick || u.frightened_until > tick)
        {
            return false;
        }
        let pool = self.shaman_pool();
        let on_dark = self.is_dark(pos);
        let Some(s) = self.shaman_rec(id) else {
            return false;
        };
        if on_dark {
            s.mana = pool;
        }
        // a cast in progress
        if let Some((spell, t, tuid, at)) = s.cast {
            if tick < s.cast_until {
                let w = s.cast_until - tick;
                self.sched.register(id, w);
                return true;
            }
            s.cast = None;
            self.shaman_effect(id, owner, spell, t, tuid, at);
            self.sched.register(id, 1);
            return true;
        }
        // an explicit order
        if let Some((spell, at)) = s.order {
            let range = if spell == ShamanSpell::Enslave {
                RANGE
            } else {
                SPELL_RANGE
            };
            if pos.dist(at) <= range {
                let mana = s.mana;
                s.order = None;
                if self.tribe_is_led(owner) && spell != ShamanSpell::Enslave && self.shaman_task(owner, at).is_none() {
                    // somebody was faster
                    self.sched.register(id, 1);
                    return true;
                }
                if mana > 0 {
                    let target = if spell == ShamanSpell::Enslave {
                        self.enslave_target(id, owner, pos, 1, RANGE)
                    } else {
                        None
                    };
                    if spell != ShamanSpell::Enslave || target.is_some() {
                        self.start_cast(id, spell, target.unwrap_or(0), at);
                        return true;
                    }
                }
                self.sched.register(id, 1);
                return true;
            }
            return self.shaman_walk(id, at, wflag::CLOSE_ENOUGH);
        }
        if self.unit(id).is_some_and(|u| u.mode == Mode::Forced) {
            return false;
        }
        // chasing a civilian between full updates
        let s = self.dark.shamans.get(&id).unwrap();
        let (chase, mana, next_full) = (s.chase, s.mana, s.next_full);
        if let Some((t, tuid)) = chase {
            if tick < next_full && self.target_alive(t, tuid) && self.enslaveable(owner, t) {
                let tp = self.entities.get(t).unwrap().pos;
                if pos.dist(tp) <= RANGE && mana > 0 {
                    self.dark.shamans.get_mut(&id).unwrap().chase = None;
                    self.start_cast(id, ShamanSpell::Enslave, t, tp);
                    return true;
                }
                return self.shaman_walk(id, tp, wflag::TARGET_OBJECT);
            }
            self.dark.shamans.get_mut(&id).unwrap().chase = None;
        }
        if tick < next_full {
            return false;
        }
        self.dark.shamans.get_mut(&id).unwrap().next_full = tick + FULL_UPDATE;
        if !self.enemy_land_near(pos, owner) {
            return false;
        }
        if mana > 0 {
            if let Some(t) = self.enslave_target(id, owner, pos, 1, RANGE) {
                let tp = self.entities.get(t).unwrap().pos;
                self.start_cast(id, ShamanSpell::Enslave, t, tp);
                return true;
            }
            if let Some(t) = self.enslave_target(id, owner, pos, RANGE + 1, SCAN) {
                let uid = self.entities.get(t).unwrap().uid;
                self.dark.shamans.get_mut(&id).unwrap().chase = Some((t, uid));
                let tp = self.entities.get(t).unwrap().pos;
                return self.shaman_walk(id, tp, wflag::TARGET_OBJECT);
            }
        }
        // (a computer player says what to do with piles and fields)
        if mana <= 0 || self.tribe_is_led(owner) {
            return false;
        }
        if mana >= self.shaman_cost(ShamanSpell::Teleport) {
            if let Some(at) = self.teleport_target(owner, pos) {
                self.start_cast(id, ShamanSpell::Teleport, 0, at);
                return true;
            }
        }
        if mana >= self.shaman_cost(ShamanSpell::Rot) {
            if let Some(at) = self.rot_target(owner, pos) {
                self.start_cast(id, ShamanSpell::Rot, 0, at);
                return true;
            }
        }
        false
    }

    /// One walking step of a shaman (unit walking speed).
    fn shaman_walk(&mut self, id: Id, to: Pos, flags: u32) -> bool {
        match self.unit_walk(id, to, flags | wflag::CLOSE_ENOUGH, false) {
            crate::job::Walked::Stepped(t) => self.sched.register(id, t),
            crate::job::Walked::Waiting => self.sched.register(id, 1),
            crate::job::Walked::Arrived => {
                if let Some(s) = self.entities.settler_mut(id) {
                    s.walker.stop();
                }
                self.sched.register(id, 1);
            }
            crate::job::Walked::Failed => {
                if let Some(s) = self.entities.settler_mut(id) {
                    s.walker.stop();
                }
                if let Some(s) = self.dark.shamans.get_mut(&id) {
                    s.chase = None;
                    s.order = None;
                }
                self.sched.register(id, 1 + self.rng.modulo(4));
            }
        }
        true
    }

    /// Enemy territory within 9 cells (the shaman's gate).
    fn enemy_land_near(&self, pos: Pos, owner: u8) -> bool {
        Spiral::get().up_to(GATE_RADIUS).iter().any(|e| {
            let o = self.world.owner_at(pos.offset(e.dx as i32, e.dy as i32));
            o != 0 && self.at_war(owner, o)
        })
    }

    /// An enemy civilian (warrior type 0) standing visible on the map.
    pub(crate) fn enslaveable(&self, owner: u8, t: Id) -> bool {
        let Some(e) = self.entities.get(t) else {
            return false;
        };
        let Kind::Settler(s) = &e.kind else {
            return false;
        };
        e.alive
            && s.visible
            && s.stype != DOOR_TYPE
            && s.stype != super::MANAKOPTER
            && warrior_type(s.stype) == 0
            && e.tribe != crate::military::DARK_TRIBE
            && self.at_war(owner, e.owner)
            && self.on_map(t)
            && self.valid_target(owner, Class::S, t).is_some()
    }

    /// First enslaveable civilian in hex rings `a..=b` around `pos`.
    fn enslave_target(&self, _id: Id, owner: u8, pos: Pos, a: i32, b: i32) -> Option<Id> {
        crate::combat::rings()
            .range(a, b)
            .iter()
            .map(|&(dx, dy)| pos.offset(dx, dy))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .find(|&o| o >= 7 && self.enslaveable(owner, o))
    }

    /// What a computer player's shamans do at `at`: they steal the enemy's boards or iron bars
    /// lying there (spell 7) or let a field rot (spell 2).
    pub(crate) fn shaman_task(&self, player: u8, at: Pos) -> Option<(u8, Pos)> {
        if !self.world.inside(at) {
            return None;
        }
        let pile = self.world.pile[self.world.idx(at)];
        let owner = self.world.owner_at(at);
        let goods = self.entities.pile(pile).is_some_and(|p| {
            p.available() > 0 && p.role != PileRole::Site && matches!(p.good, good::BOARD | good::IRONBAR)
        });
        if goods && owner != 0 && self.at_war(player, owner) {
            return Some((7, at));
        }
        self.field_near(at, 2).map(|p| (2, p))
    }

    /// The nearest field with something on it.
    pub(crate) fn field_near(&self, at: Pos, r: usize) -> Option<Pos> {
        let mut cells = Spiral::get().up_to(r).iter().map(|e| at.offset(e.dx as i32, e.dy as i32));
        cells.find(|&c| {
            self.world.inside(c) && {
                let i = self.world.idx(c);
                crate::crops::is_crop(self.world.deco[i]) && self.world.deco_stage[i] <= crate::crops::STAGE_RIPE
            }
        })
    }

    /// An enemy pile of boards / iron bars within spell range that the own
    /// hall still needs.
    fn teleport_target(&self, owner: u8, pos: Pos) -> Option<Pos> {
        let (_, boards, iron) = self.hall_needing(owner)?;
        Spiral::get()
            .up_to(SPELL_RANGE as usize)
            .iter()
            .map(|e| pos.offset(e.dx as i32, e.dy as i32))
            .find(|&c| {
                if !self.world.inside(c) {
                    return false;
                }
                let pid = self.world.pile[self.world.idx(c)];
                let Some(p) = self.entities.pile(pid) else {
                    return false;
                };
                let o = self.entities.get(pid).map_or(0, |e| e.owner);
                p.available() > 0
                    && p.role != PileRole::Site
                    && ((boards && p.good == good::BOARD) || (iron && p.good == good::IRONBAR))
                    && o != 0
                    && self.at_war(owner, o)
            })
    }

    /// Enemy crops (growing or ripe) on enemy land within spell range.
    fn rot_target(&self, owner: u8, pos: Pos) -> Option<Pos> {
        Spiral::get()
            .up_to(SPELL_RANGE as usize)
            .iter()
            .map(|e| pos.offset(e.dx as i32, e.dy as i32))
            .find(|&c| {
                if !self.world.inside(c) {
                    return false;
                }
                let i = self.world.idx(c);
                let o = self.world.owner[i];
                crate::crops::is_crop(self.world.deco[i])
                    && self.world.deco_stage[i] <= crate::crops::STAGE_RIPE
                    && o != 0
                    && self.at_war(owner, o)
            })
    }

    /// Start the cast animation; the mana is paid now.
    fn start_cast(&mut self, id: Id, spell: ShamanSpell, target: Id, at: Pos) {
        let tick = self.tick;
        let (pos, tribe) = self.entities.get(id).map(|e| (e.pos, e.tribe)).unwrap();
        let dir = if at != pos {
            direction_of(at.x - pos.x, at.y - pos.y)
        } else {
            self.entities.settler(id).map_or(0, |s| s.dir)
        };
        let n = self.node_ticks(tribe, "SHM_ENSLAVE", dir, 0).max(8);
        let tuid = self.entities.get(target).map_or(0, |e| e.uid);
        let cost = self.shaman_cost(spell);
        let part = self.part("SHM_ENSLAVE").max(0) as u16;
        if let Some(s) = self.entities.settler_mut(id) {
            s.dir = dir;
            s.anim = part;
            s.anim_start = tick;
            s.walker.stop();
            s.displacement = 10;
        }
        let rec = self.dark.shamans.get_mut(&id).unwrap();
        rec.mana -= cost;
        rec.cast = Some((spell, target, tuid, at));
        rec.cast_until = tick + n;
        if spell == ShamanSpell::Enslave {
            // the civilian turns 5 ticks after the cast starts
            self.dark.pending.push(Pending {
                at: tick + ENSLAVE_DELAY,
                target,
                uid: tuid,
                by: self.entities.get(id).map_or(0, |e| e.owner),
            });
        }
        let k = match spell {
            ShamanSpell::Enslave => 0,
            ShamanSpell::Rot => 2,
            ShamanSpell::Teleport => 7,
        };
        self.dark.events.push(DarkEvent::Spell {
            shaman: id,
            spell: k,
            at,
        });
        self.sched.register(id, n);
    }

    /// End of a cast: rot and teleport take effect (enslaving is pending).
    fn shaman_effect(
        &mut self,
        id: Id,
        owner: u8,
        spell: ShamanSpell,
        _t: Id,
        _tuid: u32,
        at: Pos,
    ) {
        if let Some(s) = self.entities.settler_mut(id) {
            s.anim = 0;
            s.displacement = 0;
        }
        match spell {
            ShamanSpell::Enslave => {}
            ShamanSpell::Rot => {
                // crops in the spell radius of Dark spell 2 rot
                let r = self.dark_spell_radius(2);
                for e in Spiral::get().up_to(r) {
                    let c = at.offset(e.dx as i32, e.dy as i32);
                    if !self.world.inside(c) {
                        continue;
                    }
                    let i = self.world.idx(c);
                    let o = self.world.owner[i];
                    if crate::crops::is_crop(self.world.deco[i])
                        && self.world.deco_stage[i] <= crate::crops::STAGE_RIPE
                        && (o == 0 || self.at_war(owner, o))
                    {
                        self.crop_to_stage(c, crate::crops::STAGE_ROT);
                    }
                }
            }
            ShamanSpell::Teleport => {
                let Some((hall, boards, iron)) = self.hall_needing(owner) else {
                    return;
                };
                if !self.world.inside(at) {
                    return;
                }
                let pid = self.world.pile[self.world.idx(at)];
                let Some(p) = self.entities.pile(pid).cloned() else {
                    return;
                };
                let take = p.available();
                let is_board = p.good == good::BOARD && boards;
                let is_iron = p.good == good::IRONBAR && iron;
                if take == 0 || !(is_board || is_iron) || p.role == PileRole::Site {
                    return;
                }
                if let Some(pm) = self.entities.pile_mut(pid) {
                    pm.amount -= take;
                }
                if let Some(h) = self.dark.halls.get_mut(&hall) {
                    if is_board {
                        h.boards = h.boards.saturating_add(take);
                    } else {
                        h.iron = h.iron.saturating_add(take);
                    }
                }
                match p.role {
                    PileRole::Anywhere | PileRole::Storage if p.amount == take && p.coming == 0 => {
                        self.remove_pile(pid);
                    }
                    PileRole::Trade => self.release_slot_if_empty(pid),
                    _ => {}
                }
            }
        }
    }

    /// `SpellRadiiDark[k]` (Magic.cfg, default 8, clamped 0..30).
    fn dark_spell_radius(&self, k: usize) -> usize {
        match self.rules().config.get("MAGIC", "SpellRadiiDark") {
            Some(wusel_formats::cfg::Value::Array(v)) => v.get(k).copied().unwrap_or(8),
            _ => 8,
        }
        .clamp(0, 30) as usize
    }

    /// Due enslavements.
    pub(crate) fn run_dark_pending(&mut self) {
        let tick = self.tick;
        let (due, keep): (Vec<Pending>, Vec<Pending>) = std::mem::take(&mut self.dark.pending)
            .into_iter()
            .partition(|p| p.at <= tick);
        self.dark.pending = keep;
        for p in due {
            if self.target_alive(p.target, p.uid) && self.enslaveable(p.by, p.target) {
                self.enslave(p.target, p.by);
            }
        }
    }

    /// The civilian `t` becomes a slave of `by` (Dark Tribe settler 55).
    pub fn enslave(&mut self, t: Id, by: u8) {
        self.detach_settler(t);
        let uid = self.entities.get(t).map_or(0, |e| e.uid);
        let tick = self.tick;
        self.entities.set_owner(t, by);
        let Some(e) = self.entities.get_mut(t) else {
            return;
        };
        let at = e.pos;
        e.tribe = crate::military::DARK_TRIBE;
        e.health = 0;
        if let Kind::Settler(s) = &mut e.kind {
            s.stype = SLAVE;
            s.activity = Activity::Dark;
            s.idle_since = tick;
            s.anim = 0;
        }
        self.dark.workers.insert(t, Worker::new(uid, Task::Search));
        self.dark.events.push(DarkEvent::Enslaved { at, by });
        self.sched.register(t, 1);
    }
}

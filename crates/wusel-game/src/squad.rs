//! Squad leaders and leader/follower walking: every 45 ticks a squad
//! leader re-forms his primary control group around his next waypoint;
//! while walking he waits for followers that fall far behind.

use crate::entity::Id;
use crate::game::Game;
use crate::grid::Pos;
use crate::military::{Mode, SQUAD_LEADER};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Re-forming period (ticks).
pub const REFORM_TICKS: u32 = 45;
/// Longest pause of a leader per walking order (ticks; deadlock guard,
/// our choice).
const MAX_PAUSE: u32 = 90;

/// State of a squad leader with a group.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Leader {
    pub uid: u32,
    /// The group has been formed at least once (since it last changed).
    pub formed: bool,
    /// Group members (incl. the leader) when last formed.
    pub members: Vec<Id>,
    /// The leader's recorded waypoint.
    pub waypoint: Option<Pos>,
    /// Ticks paused for the current waypoint.
    pub paused: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Squads {
    pub leaders: BTreeMap<Id, Leader>,
}

/// Integer square root (floor).
fn isqrt(v: usize) -> usize {
    let mut r = 0;
    while (r + 1) * (r + 1) <= v {
        r += 1;
    }
    r
}

/// `floor(0.75·√n + 3)` = `3 + floor(√(9n) / 4)`.
pub fn radius(n: usize) -> i32 {
    3 + (isqrt(9 * n) / 4) as i32
}

impl Game {
    /// The primary group of squad leader `id` (the one group he is in).
    pub fn leader_group(&self, id: Id) -> Option<Vec<Id>> {
        let owner = self.entities.get(id)?.owner;
        self.mil
            .players
            .get(owner.wrapping_sub(1) as usize)?
            .groups
            .iter()
            .find(|g| g.contains(&id))
            .cloned()
    }

    fn is_leader(&self, id: Id) -> bool {
        self.unit(id).is_some()
            && self
                .entities
                .settler(id)
                .is_some_and(|s| s.stype == SQUAD_LEADER)
    }

    /// Every 45 ticks: re-form the groups of all squad leaders.
    pub fn squads_tick(&mut self) {
        if self.tick % REFORM_TICKS != 0 {
            return;
        }
        // leaders with groups, in id order
        let mut found: Vec<(Id, Vec<Id>)> = Vec::new();
        for p in &self.mil.players {
            for g in &p.groups {
                if let Some(&l) = g.iter().find(|&&m| self.is_leader(m)) {
                    if g.len() > 1 {
                        found.push((l, g.clone()));
                    }
                }
            }
        }
        found.sort_by_key(|f| f.0);
        let ids: Vec<Id> = found.iter().map(|f| f.0).collect();
        self.squads.leaders.retain(|id, _| ids.contains(id));
        for (l, members) in found {
            self.reform(l, &members);
        }
    }

    /// One re-forming of leader `l`'s group.
    fn reform(&mut self, l: Id, members: &[Id]) {
        let tick = self.tick;
        let Some(e) = self.entities.get(l) else {
            return;
        };
        let (lpos, uid) = (e.pos, e.uid);
        let Some(lu) = self.unit(l).cloned() else {
            return;
        };
        if !lu.free() || lu.spell.is_some() || !self.on_map(l) {
            return;
        }
        let rec = self.squads.leaders.entry(l).or_default();
        if rec.uid != uid || rec.members != members {
            *rec = Leader {
                uid,
                members: members.to_vec(),
                ..Default::default()
            };
        }
        // the leader's own waypoint
        if let Some(d) = lu.dest {
            if rec.waypoint != Some(d) {
                rec.paused = 0;
            }
            rec.waypoint = Some(d);
        } else if let Some(w) = rec.waypoint {
            if lpos.dist(w) < 3 {
                rec.waypoint = None;
            } else if lu.target == 0
                && lu.attack_until == 0
                && self.tiling().sector(&self.world, lpos) == self.tiling().sector(&self.world, w)
            {
                // walking finished away from the waypoint: re-plan to it
                let u = self.unit_mut(l).unwrap();
                u.dest = Some(w);
                if u.mode == Mode::Idle {
                    u.mode = Mode::AttackMove;
                }
                self.sched.register(l, 1);
            }
        }
        let first = !self.squads.leaders[&l].formed;
        let n = members.len();
        let center = self.unit(l).and_then(|u| u.dest).unwrap_or(lpos);
        let slots = self.group_slots(center, n);
        let r = radius(n);
        let mode = if lu.mode == Mode::Forced {
            Mode::Forced
        } else {
            Mode::AttackMove
        };
        let mut k = 0;
        for &m in members {
            if m == l {
                continue;
            }
            k += 1;
            let slot = slots[k % slots.len()];
            let Some(mp) = self.entities.get(m).map(|e| e.pos) else {
                continue;
            };
            let Some(mu) = self.unit(m) else {
                continue;
            };
            if !mu.free() || mu.spell.is_some() || !self.on_map(m) {
                continue;
            }
            let cur = mu.dest.unwrap_or(mp);
            if !first && (cur.dist(lpos) <= r || cur.dist(slot) <= r) {
                continue;
            }
            let attacking = mu.attack_until != 0;
            let u = self.unit_mut(m).unwrap();
            u.dest = Some(slot);
            u.queue.clear();
            u.patrol = None;
            u.mode = mode;
            u.target = 0;
            u.chasing = false;
            u.next_full = tick;
            self.break_blow(m);
            if let Some(s) = self.entities.settler_mut(m) {
                s.walker.stop();
            }
            if !attacking {
                self.sched.register(m, 1);
            }
        }
        if let Some(rec) = self.squads.leaders.get_mut(&l) {
            rec.formed = true;
        }
    }

    /// a walking leader pauses while more than a quarter of his
    /// followers are still walking far behind him.
    pub(crate) fn leader_waits(&mut self, id: Id) -> bool {
        let Some(rec) = self.squads.leaders.get(&id) else {
            return false;
        };
        if rec.paused >= MAX_PAUSE || !rec.formed {
            return false;
        }
        let members = rec.members.clone();
        let Some(lpos) = self.entities.get(id).map(|e| e.pos) else {
            return false;
        };
        let n = members.len();
        let far = radius(n) + 2;
        let behind = members
            .iter()
            .filter(|&&m| m != id)
            .filter(|&&m| {
                self.unit(m).is_some_and(|u| u.dest.is_some() && !u.inside)
                    && self.entities.get(m).is_some_and(|e| e.pos.dist(lpos) > far)
                    && self.entities.settler(m).is_some_and(|s| {
                        !matches!(
                            s.walker.state,
                            crate::walk::State::Idle
                                | crate::walk::State::Failed
                                | crate::walk::State::Arrived
                        )
                    })
            })
            .count();
        if behind * 4 > n - 1 {
            if let Some(r) = self.squads.leaders.get_mut(&id) {
                r.paused += 4;
            }
            return true;
        }
        false
    }
}

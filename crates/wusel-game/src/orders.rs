//! Unit control: move orders with destination slots, patrol, append,
//! forced move, guard, garrisoning by move click, control groups and the
//! squad-leader bonus; the military command dispatcher.

use crate::entity::{Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{Pos, Spiral};
use crate::military::{Mode, SQUAD_LEADER, bt, warrior_type, wt};

/// Move flags.
pub mod mv {
    pub const PATROL: u8 = 1;
    pub const APPEND: u8 = 2;
    pub const FORCED: u8 = 4;
    pub const GUARD: u8 = 8;
}

pub const GROUPS: usize = 10;

impl Game {
    /// Military commands (called from `Game::apply`).
    pub fn apply_military(&mut self, cmd: &Command) {
        match cmd {
            Command::MoveUnits {
                player,
                ids,
                to,
                flags,
            } => self.move_units(*player, ids, *to, *flags),
            Command::TowerCommand { id, op } => self.tower_command(*id, *op),
            Command::RecruitOrder { id, slot, delta } => self.recruit_order(*id, *slot, *delta),
            Command::SetGroup { player, group, ids } => self.set_group(*player, *group, ids),
            Command::CastSpell { priest, spell, at } => self.order_spell(*priest, *spell, *at),
            Command::SetAlliance { player, alliance } => {
                if let Some(p) = self.mil_player(*player) {
                    p.alliance = *alliance;
                }
            }
            Command::SetFightingStrength { player, percent } => {
                if let Some(p) = self.mil_player(*player) {
                    p.strength_override = *percent as i32;
                }
                self.recompute_strength();
            }
            _ => {}
        }
    }

    /// Destination slots around `to`: the clicked cell, then spiral offsets scaled by 2, in-world
    /// and in the clicked cell's sector. As many as one order reaches at most.
    pub fn group_slots(&self, to: Pos, n: usize) -> Vec<Pos> {
        let sector = self.tiling().sector(&self.world, to);
        let most = n.min(self.max_group());
        let mut out = vec![to];
        for e in Spiral::get().entries.iter().skip(1) {
            if out.len() >= most {
                break;
            }
            let c = to.offset(2 * e.dx as i32, 2 * e.dy as i32);
            if self.world.inside(c)
                && !self.world.blocked(c)
                && self.tiling().sector(&self.world, c) == sector
            {
                out.push(c);
            }
        }
        out
    }

    fn move_units(&mut self, player: u8, ids: &[Id], to: Pos, flags: u8) {
        if !self.world.inside(to) {
            return;
        }
        let units: Vec<Id> = ids
            .iter()
            .copied()
            .filter(|&id| {
                self.entities.get(id).is_some_and(|e| e.owner == player)
                    && self.unit(id).is_some_and(|u| {
                        !u.inside && !u.guard && u.recruit.is_none() && u.spell.is_none()
                    })
                    && self.on_map(id)
            })
            .take(self.max_group())
            .collect();
        let Some(&first) = units.first() else {
            return;
        };
        let fpos = self.entities.get(first).unwrap().pos;
        let sector = self.tiling().sector(&self.world, fpos);
        // a click on/near an own military building garrisons
        let mut rest = Vec::new();
        let tower = Spiral::get()
            .up_to(5)
            .iter()
            .map(|s| to.offset(s.dx as i32, s.dy as i32))
            .filter(|c| self.world.inside(*c))
            .map(|c| self.world.map_obj[self.world.idx(c)])
            .find(|&o| {
                self.entities.get(o).is_some_and(|e| e.owner == player)
                    && self
                        .entities
                        .building(o)
                        .is_some_and(|b| bt::is_tower(b.btype) && b.site.is_none())
            });
        // ... in the same walking sector as the units
        let tower = tower.filter(|&t| {
            let e = self.entities.get(t).unwrap();
            let btype = self.entities.building(t).unwrap().btype;
            let same = self.building_info(e.tribe, btype).is_some_and(|i| {
                let flag = e.pos.offset(i.flag.0, i.flag.1);
                self.tiling().sector(&self.world, flag) == sector
            });
            same && self.ensure_tower(t)
        });
        // (nobody leaves it before all have their orders: once it is full it stays so)
        let mut full = [false; 2];
        for &u in &units {
            let kind = self.entities.settler(u).map(|s| warrior_type(s.stype));
            if let (Some(t), Some(k @ (wt::SWORD | wt::BOW))) = (tower, kind)
                && !full[(k - wt::SWORD) as usize]
            {
                let k = (k - wt::SWORD) as usize;
                let cap = self.mil.towers[&t]
                    .top
                    .iter()
                    .filter(|&&x| x == (k == 1))
                    .count();
                let used = self.mil.towers[&t]
                    .slots
                    .iter()
                    .enumerate()
                    .filter(|&(i, &s)| s != 0 && self.mil.towers[&t].top[i] == (k == 1))
                    .count()
                    + self
                        .mil
                        .units
                        .values()
                        .filter(|x| x.building == t && !x.inside)
                        .count();
                if used < cap {
                    let tw = self.mil.towers.get_mut(&t).unwrap();
                    if (tw.wish[k] as usize) <= used {
                        tw.wish[k] += 1;
                    }
                    self.order_into(u, t);
                    continue;
                }
                full[k] = true;
            }
            rest.push(u);
        }
        if rest.is_empty() {
            return;
        }
        let mut target = to;
        if self.tiling().sector(&self.world, to) != sector {
            let Some(c) = Spiral::get()
                .up_to(15)
                .iter()
                .map(|s| to.offset(s.dx as i32, s.dy as i32))
                .find(|&c| self.world.inside(c) && self.tiling().sector(&self.world, c) == sector)
            else {
                return;
            };
            target = c;
        }
        let slots = self.group_slots(target, rest.len());
        let tick = self.tick;
        for (k, &u) in rest.iter().enumerate() {
            let slot = slots[k % slots.len()];
            let pos = self.entities.get(u).unwrap().pos;
            let un = self.unit_mut(u).unwrap();
            un.building = 0;
            un.target = 0;
            un.chasing = false;
            un.mode = if flags & mv::FORCED != 0 {
                Mode::Forced
            } else if flags & mv::GUARD != 0 {
                Mode::Guard
            } else {
                Mode::AttackMove
            };
            let more = flags & mv::APPEND != 0 && un.dest.is_some();
            if more {
                un.queue.push_back(slot);
            } else {
                un.queue.clear();
                un.dest = Some(slot);
            }
            un.patrol = (flags & mv::PATROL != 0 && pos.dist(slot) >= 3).then_some(pos);
            un.next_full = tick;
            let attacking = un.attack_until != 0;
            if !more {
                self.break_blow(u);
            }
            self.sent_on(u);
            if !attacking {
                self.heed(u);
            }
        }
    }

    /// Unit `u` got something else to do in the middle of a blow (or of healing somebody):
    /// it is played to its end, but nothing comes of it (`Tweaks::blow_counts`). An order for
    /// afterwards, added to those he has, changes nothing.
    pub(crate) fn break_blow(&mut self, u: Id) {
        if self.tweaks.blow_counts {
            return;
        }
        if let Some(un) = self.unit_mut(u) {
            un.attack_target = 0;
        }
    }

    // ------------------------------------------------------- groups

    fn set_group(&mut self, player: u8, group: u8, ids: &[Id]) {
        let g = group as usize;
        if g >= GROUPS {
            return;
        }
        let Some(p) = self.mil.players.get(player as usize - 1) else {
            return;
        };
        let old = p.groups.get(g).cloned().unwrap_or_default();
        // empty the group first, from its last member on: the leader leaving clears the bonus of
        // all who came before him
        for id in old.into_iter().rev() {
            self.remove_from_group(player, g, id);
        }
        let mut there = std::collections::BTreeSet::new();
        for &id in ids {
            if there.len() >= self.max_group() {
                break;
            }
            // soldiers, specialists and vehicles
            let fits = self.entities.get(id).is_some_and(|e| {
                e.owner == player
                    && e.alive
                    && match &e.kind {
                        Kind::Settler(s) => match self.unit(id) {
                            Some(u) => !u.inside,
                            None => crate::specialists::is_specialist(s.stype),
                        },
                        Kind::Vehicle(_) => true,
                        _ => false,
                    }
            });
            if !fits {
                continue;
            }
            let is_leader = self
                .entities
                .settler(id)
                .is_some_and(|s| s.stype == SQUAD_LEADER);
            let groups = &self.mil.players[player as usize - 1].groups;
            if is_leader {
                // a group holds one leader, a leader is in one group
                let has_leader = groups.get(g).is_some_and(|m| {
                    m.iter().any(|&x| {
                        self.entities
                            .settler(x)
                            .is_some_and(|s| s.stype == SQUAD_LEADER)
                    })
                });
                let elsewhere = groups.iter().any(|m| m.contains(&id));
                if has_leader || elsewhere {
                    continue;
                }
            }
            let p = &mut self.mil.players[player as usize - 1];
            while p.groups.len() <= g {
                p.groups.push(Vec::new());
            }
            if !there.insert(id) {
                continue;
            }
            p.groups[g].push(id);
            if is_leader {
                // members already in the group get the bonus (later ones don't)
                let members = self.mil.players[player as usize - 1].groups[g].clone();
                for m in members {
                    if m != id {
                        if let Some(u) = self.unit_mut(m) {
                            u.squad = true;
                        }
                    }
                }
            }
        }
        if self.tweaks.agreed.leader_for_all {
            // whoever joined after him too
            let members = self.mil.players[player as usize - 1].groups.get(g).cloned().unwrap_or_default();
            let leads = |&&m: &&Id| self.entities.settler(m).is_some_and(|s| s.stype == SQUAD_LEADER);
            if let Some(&leader) = members.iter().find(leads) {
                for m in members {
                    if m != leader {
                        if let Some(u) = self.unit_mut(m) {
                            u.squad = true;
                        }
                    }
                }
            }
        }
    }

    fn remove_from_group(&mut self, player: u8, g: usize, id: Id) {
        let Some(p) = self.mil.players.get_mut(player as usize - 1) else {
            return;
        };
        let Some(m) = p.groups.get_mut(g) else {
            return;
        };
        if m.last() == Some(&id) {
            m.pop();
        } else {
            m.retain(|&x| x != id);
        }
        if self.entities.settler(id).is_some_and(|s| s.stype == SQUAD_LEADER) {
            for x in self.mil.players[player as usize - 1].groups[g].clone() {
                if let Some(u) = self.unit_mut(x) {
                    u.squad = false;
                }
            }
        } else if self.tweaks.agreed.leader_for_all {
            // (in the original somebody who leaves alone goes on with it)
            let led = self.is_led(player, id);
            if let Some(u) = self.unit_mut(id) {
                u.squad = led;
            }
        }
    }

    /// Whether `id` is in a group that has a squad leader.
    fn is_led(&self, player: u8, id: Id) -> bool {
        let leads = |&m: &Id| self.entities.settler(m).is_some_and(|s| s.stype == SQUAD_LEADER);
        let groups = self.mil.players.get(usize::from(player).wrapping_sub(1)).map_or(&[][..], |p| &p.groups);
        groups.iter().any(|g| g.contains(&id) && g.iter().any(leads))
    }

    /// A unit ordered into a building leaves all control groups.
    pub fn leave_groups(&mut self, id: Id) {
        let Some(owner) = self.entities.get(id).map(|e| e.owner) else {
            return;
        };
        let n = self
            .mil
            .players
            .get((owner as usize).wrapping_sub(1))
            .map_or(0, |p| p.groups.len());
        for g in 0..n {
            self.remove_from_group(owner, g, id);
        }
        if let Some(u) = self.unit_mut(id) {
            u.squad = false;
        }
    }
}

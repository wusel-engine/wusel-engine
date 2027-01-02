//! Military AI for the normal tribes: agent scheduler, defence and offence
//! evaluation, defence squads, recruitment and weapon orders, the attack
//! state machine and tower occupation.

use super::desk::Desk;
use super::there::{UnitThere, UnitsThere};
use super::{PlayerAi, pct, var};
use crate::entity::Id;
use crate::game::{Command, Game};
use crate::grid::Pos;
use crate::ids::good;
use crate::military::{bt, level, warrior_type, wt};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Bound;
use std::sync::Arc;

/// Agents of a normal sector AI, in the order they are added.
pub mod ag {
    pub const ATTACK: u8 = 0;
    pub const DEF_EVAL: u8 = 1;
    pub const OFF_EVAL: u8 = 2;
    pub const GARDENERS: u8 = 3;
    pub const GEOLOGISTS: u8 = 4;
    pub const INTRUDERS: u8 = 5;
    pub const MOVING_HOME: u8 = 6;
    pub const PIONEERS: u8 = 7;
    pub const RECRUIT: u8 = 8;
    pub const SUICIDE: u8 = 9;
    pub const SQUADS: u8 = 10;
    pub const THIEVES: u8 = 11;
    pub const OCCUPATION: u8 = 12;
}

const AGENT_DELAYS: [u32; 13] = [100, 5, 10, 100, 100, 37, 100, 100, 250, 100, 100, 100, 150];
const AGENT_COST: u32 = 256;
const BUDGET: u32 = 511;

const SQUAD_MIN_FIGHTERS: usize = 10;
const SQUAD_MIN_EXTRA: usize = 2;
const SQUAD_MAX_RECRUITS: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub kind: u8,
    pub due: u32,
}

/// Squad kinds (task force types).
pub mod sk {
    pub const HOME: u8 = 3;
    pub const DEFENCE: u8 = 5;
    pub const ATTACK: u8 = 6;
}

/// A squad task force.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Squad {
    pub id: u32,
    pub kind: u8,
    pub members: Vec<(Id, u32)>,
    /// Defended tower.
    pub tower: Id,
    pub tower_uid: u32,
    /// Attack target tower.
    pub target: Id,
    pub target_uid: u32,
    /// Current move destination and when it was ordered.
    pub dest: Option<Pos>,
    pub order_tick: u32,
    /// 1 idle, 2 moving, 3 attacking, 4 guarding, 5 arrived.
    pub status: u8,
    pub guard_since: u32,
    pub next_visit: u32,
    /// Sneaking toward the sneak-up position.
    pub sneaking: bool,
}

/// A defence goal: one own tower.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefGoal {
    pub uid: u32,
    pub pos: Pos,
    pub enemy: i32,
    pub own: i32,
    /// "defence influence" and "defence owner" values.
    pub infl: i64,
    pub owner: i64,
}

/// An offence goal: one enemy tower.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OffGoal {
    pub uid: u32,
    pub owner: u8,
    pub pos: Pos,
    pub distance: i64,
    pub influence: i64,
}

/// Attack state machine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attack {
    /// 0 idle, 1 sneak, 2 go, 3 attack.
    pub state: u8,
    pub chance: u32,
    pub next_check: u32,
    pub target: Id,
    pub target_uid: u32,
    pub target_pos: Pos,
    /// Restrict targets to this player (counter-attack), 0 = any.
    pub against: u8,
}

/// A priest.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Priest {
    pub id: Id,
    pub uid: u32,
    pub next: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MilAi {
    pub agents: Vec<Agent>,
    pub squads: Vec<Squad>,
    pub next_squad: u32,
    pub goals: BTreeMap<Id, DefGoal>,
    pub def_cursor: Id,
    pub off: BTreeMap<Id, OffGoal>,
    pub off_cursor: Id,
    pub attack: Attack,
    /// Tower occupation assignments: (tower, unit, unit uid).
    pub occupation: Vec<(Id, Id, u32)>,
    /// Roman medics are recruited only as long as there are fewer specialists than
    /// [`MilAi::weapon_orders`] wants; it decides that anew every time.
    pub want_specialists: bool,
    pub priests: Vec<Priest>,
    /// Own fighter count and value told to the attack agent.
    pub fighters: i32,
    pub value: i32,
    /// Towers seen as own (event 3 detection: lost towers).
    pub own_towers: Vec<(Id, u32)>,
    /// Statistics for tests/diagnostics.
    pub attacks: u32,
}

/// So long before an agreed peace ends it begins to call for leaders and specialists.
pub(super) const PREPARES: u32 = 15 * 840;

/// So long after an agreed peace it presses harder: each time it thinks of an attack it begins one
/// with this chance (percent), with all it has ([`super::skill`] says how much stronger it has to be).
const FRESH_WAR: u32 = 20 * 840;
const PRESSES: u32 = 50;
/// Bowmen for a hundred swordsmen.
const BOWS: i64 = 50;
/// So many weapons lie at a smith who stops then.
const SMITH_HOLDS: u32 = 8;
/// By then whoever has gold in the ground makes bars of it, or never will.
const GOLD_BY: u32 = 45 * 60 * 14;

/// Fighter weight of a unit type.
pub fn weight(stype: u16) -> i32 {
    let l = level(stype) as i32;
    match warrior_type(stype) {
        wt::SWORD | wt::BOW => 1 + l,
        wt::SPECIAL => 2 + l,
        wt::LEADER => 10,
        _ => 0,
    }
}

pub(super) fn is_fighter(stype: u16) -> bool {
    matches!(
        warrior_type(stype),
        wt::SWORD | wt::BOW | wt::SPECIAL | wt::LEADER
    )
}

impl MilAi {
    pub fn new(g: &mut Desk, player: u8) -> Self {
        let mut m = MilAi {
            agents: Vec::new(),
            squads: Vec::new(),
            next_squad: 1,
            goals: BTreeMap::new(),
            def_cursor: 0,
            off: BTreeMap::new(),
            off_cursor: 0,
            attack: Attack {
                state: 0,
                chance: pct(2),
                next_check: 0,
                target: 0,
                target_uid: 0,
                target_pos: Pos::default(),
                against: 0,
            },
            occupation: Vec::new(),
            want_specialists: false,
            priests: Vec::new(),
            fighters: 0,
            value: 0,
            own_towers: own_towers(g, player),
            attacks: 0,
        };
        // all agents start due at once; LIFO: the last added runs first
        for kind in 0..13u8 {
            m.insert(Agent { kind, due: g.tick });
        }
        // attack reset on creation
        m.attack.next_check = g.tick + (g.rng.next() & 127) + 512;
        m
    }

    /// Insert ordered by due tick; equal due → before existing (LIFO).
    fn insert(&mut self, a: Agent) {
        let i = self
            .agents
            .iter()
            .position(|x| x.due >= a.due)
            .unwrap_or(self.agents.len());
        self.agents.insert(i, a);
    }

    fn wake(&mut self, kind: u8, due: u32) {
        if let Some(i) = self.agents.iter().position(|a| a.kind == kind) {
            if self.agents[i].due > due {
                let mut a = self.agents.remove(i);
                a.due = due;
                self.insert(a);
            }
        }
    }

    pub fn execute(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) {
        let now = g.tick;
        // re-pick the base when it is lost (or every 256 ticks)
        if (now + player as u32) % 256 == 0 || g.world.owner_at(pa.base) != player {
            if let Some(b) = g.ai_pick_base(player) {
                pa.base = b;
            }
        }
        self.lost_towers(g, player, pa);
        // task forces: each squad about every 8 ticks
        for i in 0..self.squads.len() {
            if self.squads[i].next_visit <= now {
                let wait = self.visit_squad(g, player, pa, i);
                self.squads[i].next_visit = now + wait;
            }
        }
        self.squads
            .retain(|s| !s.members.is_empty() || s.kind == sk::DEFENCE && s.tower != 0);
        self.priests_tick(g, player, pa);
        // agent scheduler
        let mut budget = BUDGET;
        while let Some(first) = self.agents.first() {
            if first.due > now || AGENT_COST > budget {
                break;
            }
            let mut a = self.agents.remove(0);
            let (delay, cost) = self.run_agent(g, player, pa, a.kind);
            let delay = if delay == 0 {
                AGENT_DELAYS[a.kind as usize]
            } else {
                delay
            };
            let cost = if cost == 0 { AGENT_COST } else { cost };
            a.due = now + delay.max(1);
            self.insert(a);
            budget = budget.saturating_sub(cost);
            if budget == 0 {
                break;
            }
        }
    }

    /// Returns (delay, cost); 0 = default.
    fn run_agent(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi, kind: u8) -> (u32, u32) {
        match kind {
            ag::ATTACK => self.attack_agent(g, player, pa),
            ag::DEF_EVAL => self.defence_eval(g, player, pa),
            ag::OFF_EVAL => self.offence_eval(g, player, pa),
            ag::MOVING_HOME => self.moving_home(g, player, pa),
            // (weapons and training belong to the town)
            ag::RECRUIT if pa.only_fights() => (0, 0),
            ag::RECRUIT => self.recruit_agent(g, player, pa),
            ag::SQUADS => self.squad_agent(g, player, pa),
            ag::GARDENERS => self.gardeners(g, player, pa),
            ag::OCCUPATION => {
                // release assignments that became invalid
                self.occupation.retain(|&(t, u, uid)| {
                    g.entities.get(u).is_some_and(|e| e.alive && e.uid == uid)
                        && g.unit(u)
                            .is_some_and(|x| x.building == 0 || x.building == t)
                        && (g.mil.towers.get(&t).is_some_and(|tw| !tw.occupied) || Self::is_site(g, player, t))
                });
                (0, 0)
            }
            // thieves: no behaviour; geologists, intruders,
            // pioneers, suicide missions: not implemented
            _ => (0, 0),
        }
    }

    // ------------------------------------------------------------------ helpers

    fn sector(g: &Game, pa: &PlayerAi) -> u32 {
        if g.world.inside(pa.base) {
            g.tiling().sector(&g.world, pa.base)
        } else {
            0
        }
    }

    fn in_squad(&self, id: Id) -> bool {
        self.squads
            .iter()
            .any(|s| s.members.iter().any(|m| m.0 == id))
    }

    /// Free units of the player in the base sector that are in no squad
    /// (the sector pools): (id, stype, pos).
    pub(super) fn pool(&self, g: &Game, player: u8, pa: &PlayerAi) -> Vec<(Id, u16, Pos)> {
        let sector = Self::sector(g, pa);
        // whoever steers it has all of its soldiers, also those a script made; a sturdy one has
        // them if no script will ever call for them
        let kept = pa.steer.is_none() && g.has_script_units(player) && !(pa.sturdy(g) && !g.script_calls_units());
        let mut v = Vec::new();
        for (e, u, s) in g.units_of(player) {
            let id = e.id;
            if !u.free() || u.spell.is_some() {
                continue;
            }
            if !g.on_map(id)
                || self.in_squad(id)
                || self.occupation.iter().any(|o| o.1 == id)
                || kept && g.is_script_new_unit(player, id)
            {
                continue;
            }
            if g.tiling().sector(&g.world, e.pos) != sector {
                continue;
            }
            v.push((id, s.stype, e.pos));
        }
        v
    }

    fn member_valid(g: &Game, player: u8, m: (Id, u32)) -> bool {
        g.entities
            .get(m.0)
            .is_some_and(|e| e.alive && e.uid == m.1 && e.owner == player)
            && g.unit(m.0).is_some_and(|u| u.free())
            && g.on_map(m.0)
    }

    pub(super) fn squad_counts(g: &Game, s: &Squad) -> (usize, usize, usize, usize) {
        let mut c = (0, 0, 0, 0);
        for &(id, _) in &s.members {
            match g.entities.settler(id).map(|x| warrior_type(x.stype)) {
                Some(wt::SWORD) => c.0 += 1,
                Some(wt::BOW) => c.1 += 1,
                Some(wt::SPECIAL) => c.2 += 1,
                Some(wt::LEADER) => c.3 += 1,
                _ => {}
            }
        }
        c
    }

    fn sneak_from(g: &Game, player: u8, s: &Squad, target: Pos) -> Option<Pos> {
        sneak_position(g, player, Self::squad_center(g, s)?, target)
    }

    pub(super) fn squad_center(g: &Game, s: &Squad) -> Option<Pos> {
        let ps: Vec<Pos> = s
            .members
            .iter()
            .filter_map(|m| g.entities.get(m.0).map(|e| e.pos))
            .collect();
        if ps.is_empty() {
            return None;
        }
        let n = ps.len() as i32;
        Some(Pos::new(
            ps.iter().map(|p| p.x).sum::<i32>() / n,
            ps.iter().map(|p| p.y).sum::<i32>() / n,
        ))
    }

    pub(super) fn walking(g: &Game, s: &Squad) -> bool {
        s.members
            .iter()
            .any(|m| g.unit(m.0).is_some_and(|u| u.dest.is_some()))
    }

    pub(super) fn order(g: &mut Desk, player: u8, s: &mut Squad, to: Pos) {
        let ids: Vec<Id> = s.members.iter().map(|m| m.0).collect();
        if ids.is_empty() || !g.world.inside(to) {
            return;
        }
        g.ai_cmd(
            player,
            Command::MoveUnits {
                player,
                ids,
                to,
                flags: 0,
            },
        );
        s.dest = Some(to);
        s.order_tick = g.tick;
        s.status = 2;
    }

    /// Ensign (flag cell) of a building.
    pub(super) fn ensign(g: &Game, id: Id) -> Option<Pos> {
        // (a Dark Tribe's houses have none: in front of the door)
        if g.dark_stands(id) { g.ai_before(id) } else { super::building_offset(g, id, false) }
    }

    pub(super) fn door(g: &Game, id: Id) -> Option<Pos> {
        super::building_offset(g, id, true)
    }

    pub(super) fn tower_valid(g: &Game, id: Id, uid: u32) -> bool {
        g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid)
            && (g.entities
                .building(id)
                .is_some_and(|b| bt::is_tower(b.btype) && b.site.is_none())
                || g.dark_stands(id))
    }

    /// Event 3: an own tower changed owner → counter-attack.
    fn lost_towers(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let now = own_towers(g, player);
        let mut lost = None;
        for &(id, uid) in &self.own_towers {
            if let Some(e) = g.entities.get(id).filter(|e| e.alive && e.uid == uid) {
                if e.owner != player && e.owner != 0 {
                    lost = Some((id, uid, e.owner, e.pos));
                }
            }
        }
        self.own_towers = now;
        if let Some((id, uid, owner, pos)) = lost {
            self.off.insert(
                id,
                OffGoal {
                    uid,
                    owner,
                    pos,
                    distance: 0,
                    influence: i64::MAX / 2,
                },
            );
            if self.attack.state == 0 && self.send_squads(g, player, pa, 10, id, false) {
                self.attack.state = 1;
                self.attack.target = id;
                self.attack.target_uid = uid;
                self.attack.target_pos = pos;
                self.attack.against = owner;
                self.attacks += 1;
            }
        }
    }

    // --------------------------------------------------------------- evaluation

    /// All units, for all computer players that ask in this tick.
    pub(super) fn units(g: &Game) -> Arc<UnitsThere> {
        g.ai.units.get_or_init(|| Arc::new(UnitsThere::new(Self::look_for_units(g), (g.world.w, g.world.h)))).clone()
    }

    fn look_for_units(g: &Game) -> Vec<UnitThere> {
        let mut v = Vec::new();
        for (&id, u) in &g.mil.units {
            if u.inside || u.recruit.is_some() {
                continue;
            }
            let Some(e) = g.entities.get(id).filter(|e| e.alive && e.uid == u.uid) else {
                continue;
            };
            let Some(s) = g.entities.settler(id) else {
                continue;
            };
            if is_fighter(s.stype) {
                v.push((e.pos, e.owner, super::seats::worth(g, e.owner, s.stype), s.stype));
            }
        }
        v.extend(g.ai_gardeners_out());
        v
    }

    pub(super) fn influence(units: &UnitsThere, at: Pos, r: i32, f: impl Fn(u8) -> bool) -> i32 {
        units
            .near(at, r)
            .filter(|u| f(u.1))
            .map(|u| {
                let d = u.0.dist(at);
                if d > 12 { 16 * u.2 / d } else { 16 * u.2 }
            })
            .sum()
    }

    /// Defence evaluation, about 5 towers per run.
    fn defence_eval(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) -> (u32, u32) {
        let sector = Self::sector(g, pa);
        let towers: Vec<(Id, u32, Pos)> = own_towers(g, player)
            .into_iter()
            .filter_map(|(id, uid)| Some((id, uid, g.entities.get(id)?.pos)))
            .filter(|&(id, _, _)| {
                Self::ensign(g, id).is_some_and(|f| g.tiling().sector(&g.world, f) == sector)
            })
            .collect();
        self.goals
            .retain(|id, gl| towers.iter().any(|t| t.0 == *id && t.1 == gl.uid));
        if towers.is_empty() {
            return (0, 1);
        }
        let units = Self::units(g);
        let start = towers
            .iter()
            .position(|t| t.0 > self.def_cursor)
            .unwrap_or(0);
        let mut alarm = false;
        for k in 0..towers.len().min(5) {
            let (id, uid, pos) = towers[(start + k) % towers.len()];
            self.def_cursor = id;
            let own = Self::influence(&units, pos, 32, |o| !g.enemies(player, o) && o != 0);
            let enemy = Self::influence(&units, pos, 32, |o| g.enemies(player, o));
            let (et, ot) = territory_scores(g, player, pos);
            let enemy64 = enemy as i64;
            self.goals.insert(
                id,
                DefGoal {
                    uid,
                    pos,
                    enemy,
                    own,
                    infl: enemy64.min(4095) + ((4 * enemy64 - own as i64) << 12),
                    owner: 4 * et - ot,
                },
            );
            if enemy > 0 {
                alarm = true;
            }
            // tower occupation
            self.occupy(g, player, pa, id);
            self.man_well(g, player, pa, id, (et > 0, enemy > 0));
        }
        if pa.sturdy(g) {
            self.wait_at_sites(g, player, pa);
        }
        if alarm {
            let due = g.tick + 15;
            self.wake(ag::SQUADS, due);
        }
        (0, 0)
    }

    fn is_site(g: &Game, player: u8, tower: Id) -> bool {
        g.entities.get(tower).is_some_and(|e| e.alive && e.owner == player) && g.entities.building(tower).is_some_and(|b| bt::is_tower(b.btype) && b.site.is_some())
    }

    /// Somebody is there already when a tower is finished: until then its land is nobody's.
    fn wait_at_sites(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        const SOON: u8 = 50;
        // (whoever sees to the town wants the land at once: he sets out as soon as the tower is placed)
        let soon = if pa.only_fights() { 0 } else { SOON };
        let next = pa.census.buildings.iter().find(|x| {
            !x.built && x.progress >= soon && bt::is_tower(x.btype) && Self::is_site(g, player, x.id) && self.occupation.iter().all(|o| o.0 != x.id)
        });
        let Some((tower, btype, at)) = next.map(|x| (x.id, x.btype, x.pos)) else { return };
        let Some(info) = super::info(g, g.tribe_of(player), btype) else { return };
        let to = at.offset(info.flag.0, info.flag.1);
        // (only of those who have nothing else to do, and of them the one who is of the least use)
        let free = self.pool(g, player, pa);
        let who = free.iter().filter(|u| warrior_type(u.1) == wt::SWORD).min_by_key(|u| (u.1, u.2.dist(to), u.0));
        let Some(who) = who.map(|u| u.0) else { return };
        self.occupation.push((tower, who, g.entities.get(who).map_or(0, |e| e.uid)));
        g.ai_cmd(player, Command::MoveUnits { player, ids: vec![who], to, flags: 0 });
    }

    fn occupy(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, tower: Id) {
        let Some(t) = g.mil.towers.get(&tower) else {
            return;
        };
        if t.occupied || t.slots.iter().any(|&s| s != 0) {
            return;
        }
        if g.mil.units.values().any(|u| u.building == tower) {
            return;
        }
        let Some(tpos) = g.entities.get(tower).map(|e| e.pos) else {
            return;
        };
        if let Some(&(_, who, _)) = self.occupation.iter().find(|o| o.0 == tower) {
            // (he has waited outside until it was finished)
            if pa.sturdy(g) && g.unit(who).is_some_and(|u| u.free() && u.dest.is_none()) {
                g.ai_cmd(player, Command::MoveUnits { player, ids: vec![who], to: tpos, flags: 0 });
            }
            return;
        }
        let pool = self.pool(g, player, pa);
        let mut cand = pool
            .iter()
            .filter(|u| warrior_type(u.1) == wt::SWORD)
            // (the better ones are of more use outside)
            .min_by_key(|u| (if pa.sturdy(g) { u.1 } else { 0 }, u.2.dist(tpos), u.0))
            .map(|u| u.0);
        if cand.is_none() {
            // take one from a defence squad
            for s in self.squads.iter_mut().filter(|s| s.kind == sk::DEFENCE) {
                if let Some(i) = s.members.iter().position(|m| {
                    g.entities
                        .settler(m.0)
                        .is_some_and(|x| warrior_type(x.stype) == wt::SWORD)
                }) {
                    cand = Some(s.members.remove(i).0);
                    break;
                }
            }
        }
        let Some(u) = cand else { return };
        let uid = g.entities.get(u).map_or(0, |e| e.uid);
        self.occupation.push((tower, u, uid));
        g.ai_cmd(
            player,
            Command::MoveUnits {
                player,
                ids: vec![u],
                to: tpos,
                flags: 0,
            },
        );
    }

    /// Offence evaluation: one enemy tower per run.
    fn offence_eval(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) -> (u32, u32) {
        let sector = Self::sector(g, pa);
        self.off.retain(|&id, o| {
            g.entities
                .get(id)
                .is_some_and(|e| e.alive && e.uid == o.uid && g.enemies(player, e.owner))
        });
        let in_reach = |id: Id, uid: u32| {
            g.entities.get(id).is_some_and(|e| e.alive && e.uid == uid && g.enemies(player, e.owner) && pa.has_seen(g, super::sq_of(e.pos)))
                && Self::ensign(g, id).is_some_and(|f| g.tiling().sector(&g.world, f) == sector)
        };
        let seats = Self::enemy_seats(g, player, pa);
        self.off.retain(|&id, _| !g.dark_trains(id) || seats.iter().any(|s| s.0 == id));
        // (the next one after the last, and after all of them the first again)
        let last = self.off_cursor;
        let after = (Bound::Excluded(last), Bound::Unbounded);
        let mut in_turn = g.mil.towers.range(after).chain(g.mil.towers.range(..=last));
        let tower = in_turn.find(|(id, t)| in_reach(**id, t.uid)).map(|(&id, _)| id);
        let seat = seats.iter().filter(|s| in_reach(s.0, s.1)).map(|s| s.0);
        let Some(id) = tower.into_iter().chain(seat).min_by_key(|&id| (id <= last, id)) else {
            return (0, 1);
        };
        self.off_cursor = id;
        let e = g.entities.get(id).unwrap();
        let (pos, owner, uid) = (e.pos, e.owner, e.uid);
        let units = Self::units(g);
        let fighters = Self::influence(&units, pos, 32, |o| {
            o == owner || (o != 0 && !g.enemies(owner, o))
        });
        let fire = Self::fire(g, player, pos, 32).into_iter().map(|(_, s, d)| if d > 12 { 16 * s / i64::from(d) } else { 16 * s });
        let mut tower_score = fire.sum::<i64>();
        for (&tid, t) in &g.mil.towers {
            let Some(te) = g.entities.get(tid).filter(|x| x.alive && x.uid == t.uid) else {
                continue;
            };
            if g.enemies(player, te.owner) {
                let d = te.pos.dist(pos);
                if d > 32 {
                    continue;
                }
                let bt_ = g.entities.building(tid).map_or(0, |b| b.btype);
                let mut s = match bt_ {
                    bt::SMALL_TOWER => 1,
                    bt::BIG_TOWER => 2,
                    bt::CASTLE => 4,
                    _ => 0,
                } as i64;
                for &u in &t.slots {
                    match g.entities.settler(u).map(|x| warrior_type(x.stype)) {
                        Some(wt::BOW) => s += 2,
                        Some(wt::SWORD) => s += 1,
                        _ => {}
                    }
                }
                tower_score += if d > 12 { 16 * s / d as i64 } else { 16 * s };
            }
        }
        self.off.insert(
            id,
            OffGoal {
                uid,
                owner,
                pos,
                distance: -(pa.base.dist(pos) as i64),
                influence: -(fighters as i64 + tower_score),
            },
        );
        (0, 0)
    }

    // ------------------------------------------------------------------- squads

    /// Visit a squad's state machine; returns the wait in ticks.
    fn visit_squad(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, i: usize) -> u32 {
        let mut s = self.squads[i].clone();
        s.members.retain(|&m| Self::member_valid(g, player, m));
        let wait = match s.kind {
            sk::DEFENCE => {
                if !Self::tower_valid(g, s.tower, s.tower_uid)
                    || g.entities.get(s.tower).is_some_and(|e| e.owner != player)
                {
                    s.tower = 0;
                    8
                } else if let Some(f) = self.stands_at(g, player, pa, &s) {
                    let walking = Self::walking(g, &s);
                    let center = Self::squad_center(g, &s);
                    let away = center.is_some_and(|c| c.dist(f) > 8);
                    if s.dest != Some(f) || (!walking && away && g.tick >= s.order_tick + 40) {
                        Self::order(g, player, &mut s, f);
                        32
                    } else if !walking {
                        if s.status != 4 {
                            s.status = 4;
                            s.guard_since = g.tick;
                        }
                        20
                    } else {
                        32
                    }
                } else {
                    8
                }
            }
            sk::ATTACK => {
                if s.sneaking {
                    if s.status == 1 {
                        if let Some(p) = Self::sneak_from(g, player, &s, self.attack.target_pos) {
                            Self::order(g, player, &mut s, p);
                        } else {
                            s.sneaking = false;
                        }
                    }
                    if Self::walking(g, &s) { 32 } else { 8 }
                } else {
                    if Self::walking(g, &s) { 32 } else { 40 }
                }
            }
            sk::HOME => {
                if s.dest != Some(pa.base) {
                    Self::order(g, player, &mut s, pa.base);
                }
                32
            }
            _ => 8,
        };
        self.squads[i] = s;
        wait
    }

    /// The towers that somebody should guard: those most of the enemy's influence is around, then those that are worth
    /// most to it. For each: enemy's influence, own worth, enemies there.
    fn towers_to_guard(&self) -> Vec<(Id, i64, i64, i32)> {
        let mut threatened: Vec<(Id, &DefGoal)> = self.goals.iter().filter(|(_, x)| x.enemy > 0 || x.infl > 0).map(|(&k, v)| (k, v)).collect();
        threatened.sort_by(|a, b| b.1.infl.cmp(&a.1.infl).then(a.0.cmp(&b.0)));
        threatened.truncate(31);
        let mut dear: Vec<(Id, &DefGoal)> = self.goals.iter().map(|(&k, v)| (k, v)).collect();
        dear.sort_by(|a, b| b.1.owner.cmp(&a.1.owner).then(a.0.cmp(&b.0)));
        dear.truncate(31);
        let mut goals: Vec<(Id, i64, i64, i32)> = Vec::new();
        for (id, x) in threatened.into_iter().chain(dear) {
            if goals.len() < 48 && !goals.iter().any(|x| x.0 == id) {
                goals.push((id, x.infl, x.owner, x.enemy));
            }
        }
        goals
    }

    /// Squad management.
    fn squad_agent(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) -> (u32, u32) {
        let goals = self.towers_to_guard();
        for s in &mut self.squads {
            s.members.retain(|&m| Self::member_valid(g, player, m));
        }
        let guards = |s: &Squad| s.kind == sk::DEFENCE;
        let full = SQUAD_MIN_FIGHTERS + self.squads.iter().filter(|s| guards(s)).count() * SQUAD_MIN_EXTRA;
        self.squads.retain(|s| !guards(s) || goals.iter().any(|x| x.0 == s.tower));
        let mut pool = self.pool(g, player, pa);
        let fighters = |pool: &[(Id, u16, Pos)]| pool.iter().filter(|u| matches!(warrior_type(u.1), wt::SWORD | wt::BOW)).count();
        let free = fighters(&pool);
        let size = |g: &Game, s: &Squad| {
            let c = Self::squad_counts(g, s);
            c.0 + c.1
        };
        if let Some(tower) = self.nobody_guards(g, player, pa, &goals) {
            let sizes = self.squads.iter().enumerate().filter(|(_, s)| guards(s)).map(|(i, s)| (size(g, s), i));
            let largest = sizes.max_by_key(|&(n, i)| (n, usize::MAX - i));
            if let Some((_, i)) = largest.filter(|x| free < full && x.0 > 2 * full) {
                self.squads.remove(i);
                return (5, 0);
            }
            let missing: usize = self.squads.iter().filter(|s| guards(s)).map(|s| full.saturating_sub(size(g, s))).sum();
            let more = if largest.is_some() { full } else { full.min(free) };
            if free > 0 && free >= missing + more {
                self.new_guard(g, tower);
            }
        }
        // fill undersized squads
        let under: Vec<(usize, usize)> = self.squads.iter().enumerate().filter(|(_, s)| guards(s)).map(|(i, s)| (i, size(g, s))).filter(|x| x.1 < full).collect();
        if free > 0 && !under.is_empty() {
            let missing: usize = under.iter().map(|x| full - x.1).sum();
            let k = SQUAD_MAX_RECRUITS.min(missing.max(free) / under.len()).max(1);
            let (bows, led) = (Self::bows(g, player, pa) as usize, pa.skill_if_sturdy(g).led as usize);
            for &(i, _) in &under {
                self.recruit_into(g, player, i, k, &mut pool, (bows, led));
            }
        }
        if !self.meet_them(g, player, pa) || !goals.iter().any(|x| x.3 > 0) {
            self.rebalance(g, player, pa, &goals);
        }
        self.assign_priests(g, &pool);
        // tell the attack agent
        let ev = g.ai.eval.get(player as usize - 1).cloned().unwrap_or_default();
        self.fighters = (ev.swordsmen + ev.bowmen + ev.specialists + ev.leaders) as i32;
        self.value = ev.fighters;
        if !pa.only_fights() {
            self.weapon_orders(g, player, pa);
        }
        (if fighters(&pool) > 10 { 10 } else { 0 }, 0)
    }

    /// The tower that should have the next squad.
    fn nobody_guards(&self, g: &Game, player: u8, pa: &PlayerAi, goals: &[(Id, i64, i64, i32)]) -> Option<Id> {
        let guarded = |id: Id| self.squads.iter().any(|s| s.kind == sk::DEFENCE && s.tower == id);
        let calm = !goals.iter().any(|x| x.3 > 0 && !guarded(x.0));
        let chosen = if calm { self.next_to_guard(g, player, pa, goals, None).map(|x| x.0) } else { None };
        chosen.or_else(|| goals.iter().find(|x| !guarded(x.0)).map(|x| x.0))
    }

    /// A squad for that tower, with nobody in it yet.
    fn new_guard(&mut self, g: &Game, tower: Id) {
        self.squads.push(Squad {
            id: self.next_squad,
            kind: sk::DEFENCE,
            members: Vec::new(),
            tower,
            tower_uid: g.entities.get(tower).map_or(0, |e| e.uid),
            target: 0,
            target_uid: 0,
            dest: None,
            order_tick: 0,
            status: 1,
            guard_since: 0,
            next_visit: g.tick,
            sneaking: false,
        });
        self.next_squad += 1;
    }

    /// A squad takes `k` fighters nearest to its tower.
    fn recruit_into(
        &mut self,
        g: &mut Desk,
        _player: u8,
        i: usize,
        k: usize,
        pool: &mut Vec<(Id, u16, Pos)>,
        (bows, led): (usize, usize),
    ) {
        let Some(at) = Self::ensign(g, self.squads[i].tower) else {
            return;
        };
        pool.sort_by_key(|u| (u.2.dist(at), u.0));
        let (mut sw, mut bw, mut sp, ld) = Self::squad_counts(g, &self.squads[i]);
        let mut taken = 0;
        let take = |pool: &mut Vec<(Id, u16, Pos)>, f: &dyn Fn(u16) -> bool| -> Option<(Id, u16)> {
            let j = pool.iter().position(|u| f(u.1))?;
            let u = pool.remove(j);
            Some((u.0, u.1))
        };
        let mut new: Vec<Id> = Vec::new();
        while taken < k {
            let want_bow = bw * 100 < sw * bows;
            let pick = if want_bow {
                take(pool, &|t| warrior_type(t) == wt::BOW)
                    .or_else(|| take(pool, &|t| warrior_type(t) == wt::SWORD))
            } else {
                take(pool, &|t| warrior_type(t) == wt::SWORD)
                    .or_else(|| take(pool, &|t| warrior_type(t) == wt::BOW))
            };
            let Some((id, t)) = pick else { break };
            if warrior_type(t) == wt::BOW {
                bw += 1;
            } else {
                sw += 1;
            }
            new.push(id);
            taken += 1;
        }
        while sp < ((sw + bw) / 6).min(4) {
            let Some((id, _)) = take(pool, &|t| warrior_type(t) == wt::SPECIAL) else { break };
            sp += 1;
            new.push(id);
        }
        if ld == 0
            && sw + bw + sp >= led
            && let Some((id, _)) = take(pool, &|t| warrior_type(t) == wt::LEADER)
        {
            new.push(id);
        }
        if new.is_empty() {
            return;
        }
        let s = &mut self.squads[i];
        for id in new {
            let uid = g.entities.get(id).map_or(0, |e| e.uid);
            s.members.push((id, uid));
        }
        s.dest = None; // re-sent to defend at the next visit
        s.next_visit = g.tick;
    }

    /// Rebalancing.
    fn rebalance(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, goals: &[(Id, i64, i64, i32)]) {
        let protected: Vec<(usize, Id)> = self
            .squads
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == sk::DEFENCE)
            .map(|(i, s)| (i, s.tower))
            .collect();
        let unprot: Vec<&(Id, i64, i64, i32)> = goals
            .iter()
            .filter(|x| !protected.iter().any(|p| p.1 == x.0))
            .collect();
        if protected.is_empty() || unprot.is_empty() {
            return;
        }
        let goal = |id: Id| goals.iter().find(|x| x.0 == id).copied();
        let (from, to) = if unprot.iter().any(|x| x.3 > 0) {
            let from = protected
                .iter()
                .filter_map(|&(i, t)| goal(t).map(|x| (x.3, i)))
                .min_by_key(|x| (x.0, x.1));
            let to = unprot
                .iter()
                .max_by_key(|x| (x.1, std::cmp::Reverse(x.0)))
                .map(|x| x.0);
            (from.map(|x| x.1), to)
        } else if Self::at_the_border(g, pa) {
            let Some((from, to)) = self.spread_out(g, player, pa, goals) else { return };
            (Some(from), Some(to))
        } else {
            let mut from: Option<(u32, usize, Pos)> = None;
            for &(i, t) in &protected {
                let s = &self.squads[i];
                if s.status != 4 || g.tick <= s.guard_since + 75 {
                    continue;
                }
                let Some(x) = goal(t) else { continue };
                let v = (x.1 + x.2) as i64;
                let r = ((g.rng.next() as i64 + v).rem_euclid(256)) as u32;
                if from.is_none_or(|f| r < f.0) {
                    from = Some((r, i, self.goals.get(&t).map_or(Pos::default(), |d| d.pos)));
                }
            }
            let Some((_, fi, fpos)) = from else { return };
            let mut to: Option<(u32, Id)> = None;
            for x in &unprot {
                let Some(d) = self.goals.get(&x.0) else {
                    continue;
                };
                if d.pos.dist(fpos) > 100 {
                    continue;
                }
                let v = x.1 + x.2;
                let r = ((g.rng.next() as i64 + v).rem_euclid(256)) as u32;
                if to.is_none_or(|t| r > t.0) {
                    to = Some((r, x.0));
                }
            }
            (Some(fi), to.map(|t| t.1))
        };
        let (Some(fi), Some(t)) = (from, to) else {
            return;
        };
        let cur = goal(self.squads[fi].tower).map_or(0, |x| x.3);
        let new = goal(t).map_or(0, |x| x.3);
        if Self::walking(g, &self.squads[fi]) || new < 2 * cur {
            return;
        }
        let uid = g.entities.get(t).map_or(0, |e| e.uid);
        let s = &mut self.squads[fi];
        s.tower = t;
        s.tower_uid = uid;
        s.dest = None;
        s.next_visit = g.tick;
        let _ = player;
    }

    /// Bowmen for a hundred swordsmen: more than usual when its enemies have more.
    fn bows(g: &Game, player: u8, pa: &PlayerAi) -> i64 {
        if !pa.has_ways_of_its_own(g) {
            return BOWS;
        }
        let theirs = (1..).zip(&g.ai.eval).filter(|e| g.enemies(player, e.0)).fold((0, 0), |n, (_, e)| (n.0 + i64::from(e.swordsmen), n.1 + i64::from(e.bowmen)));
        BOWS.max(bows_against(theirs))
    }

    /// Weapon orders to the economy.
    fn weapon_orders(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let ev =
            g.ai.eval
                .get(player as usize - 1)
                .cloned()
                .unwrap_or_default();
        let sw = ev.swordsmen as i64;
        let bw = ev.bowmen as i64;
        let share = Self::bows(g, player, pa);
        let d = sw - bw * 100 / share;
        let (mut swords, mut bows) = match d {
            _ if share > BOWS => weapons_for((sw, bw), share),
            0..=6 => (12, 12),
            7..=12 => (4, 12),
            13.. => (0, 16),
            -6..=-1 => (12, 12),
            -12..=-7 => (12, 4),
            _ => (16, 0),
        };
        let tribe = g.tribe_of(player);
        let mut special = 0;
        self.want_specialists = false;
        // (while an agreed peace lasts there is nobody to lead or to heal: iron and coal go into weapons)
        let gathers = pa.sturdy(g) && g.peace_left() > PREPARES;
        let enough = match pa.dial(super::steer::dial::SPECIAL) {
            _ if gathers => 0,
            Some(percent) => (sw + bw) * i64::from(percent) / 100,
            None if pa.level != 1 => (sw + bw) / 8,
            None => 0,
        };
        if sw > 10 && (ev.specialists as i64) < enough {
            special = (g.rng.next() & 3) as i64 + 1;
            if matches!(tribe, 0 | crate::folk::ROMANS_3) {
                swords += special;
                special = 0;
                self.want_specialists = true;
            }
        }
        let leaders_pool = ev.leaders as i64;
        let led = pa.skill_if_sturdy(g).led as usize;
        let no_leader = self
            .squads
            .iter()
            .filter(|s| Self::squad_counts(g, s).3 == 0 && s.members.len() >= led)
            .count() as i64;
        let leaders = if gathers { 0 } else { pa.skill_if_sturdy(g).leaders };
        let armor = ((no_leader - leaders_pool) / 2).clamp(0, 2).min(leaders.into());
        // soldier limit
        let fighters = sw + bw + ev.specialists as i64 + ev.leaders as i64;
        let abs = pa.var(var::SOLDIER_LIMIT_ABSOLUTE) as i64;
        let rel = pa.var(var::SOLDIER_LIMIT_RELATIVE) as i64;
        let moderate =
            d.abs() <= 30 || (d.abs() <= 45 && fighters > 120) || (d.abs() <= 60 && fighters > 240);
        if sw > 15 && bw > 10 && moderate && abs > 0 && fighters > abs {
            let enemies: i64 = (1..=g.players.len() as u8)
                .filter(|&e| g.enemies(player, e))
                .filter_map(|e| g.ai.eval.get(e as usize - 1))
                .map(|e| (e.weapons + e.units) as i64)
                .sum();
            if rel <= 0 || fighters * 100 > rel * enemies {
                self.want_specialists = false;
                return self.set_weapon_orders(g, player, pa, 0, 0, 0, armor);
            }
        }
        // (what a script lets nobody carry is not made: the other weapon takes its share)
        if !g.weapon_is_of_use(player, good::SWORD) {
            bows += swords;
        } else if !g.weapon_is_of_use(player, good::BOW) {
            swords += bows;
        }
        self.set_weapon_orders(g, player, pa, swords, bows, special, armor);
    }

    #[allow(clippy::too_many_arguments)]
    fn set_weapon_orders(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &PlayerAi,
        swords: i64,
        bows: i64,
        special: i64,
        armor: i64,
    ) {
        let tribe = g.tribe_of(player);
        let mut list = vec![
            (good::SWORD, swords),
            (good::BOW, bows),
            (good::ARMOR, armor),
        ];
        if let Some(w) = crate::production::special_weapon(tribe) {
            list.push((w, special));
        }
        let cur = g.players[player as usize - 1].weapon_orders.clone();
        for (gd_, want) in list {
            let want = if g.weapon_is_of_use(player, gd_) { want } else { 0 };
            let n = (want - pa.census.stock(gd_) as i64).clamp(0, 99) as u8;
            if cur.get(gd_ as usize).copied() != Some(n) {
                g.ai_cmd(
                    player,
                    Command::SetWeaponOrder {
                        player,
                        good: gd_,
                        count: n,
                    },
                );
            }
        }
    }

    /// Barracks orders, every 250 ticks.
    fn recruit_agent(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) -> (u32, u32) {
        let mut parity = g.rng.next() & 1 != 0;
        let tribe = g.tribe_of(player);
        let barracks: Vec<Id> = pa
            .census
            .buildings
            .iter()
            .filter(|b| b.btype == bt::BARRACKS && b.built)
            .map(|b| b.id)
            .collect();
        let mut want = [0u8; 10];
        let skill = pa.skill_if_sturdy(g);
        for _ in &barracks {
            want = [12, 0, 0, 12, 0, 0, 0, 0, 0, skill.leaders as u8];
            if pa.level != 1 {
                if parity {
                    want[1] = 2;
                    want[4] = 8;
                    want[5] = 8;
                } else {
                    want[1] = 8;
                    want[2] = 8;
                    want[4] = 2;
                }
                parity = !parity;
                match tribe {
                    _ if crate::production::special_weapon(tribe).is_some() => {
                        want[6] = 12;
                        want[7] = 4;
                        if pa.dial(super::steer::dial::SPECIAL).is_some() {
                            (want[7], want[8]) = (8, 8);
                        }
                    }
                    0 | crate::folk::ROMANS_3 if self.want_specialists => {
                        want[6] = 1;
                        want[7] = 1;
                        want[8] = 1;
                    }
                    _ => {}
                }
            }
        }
        if pa.has_ways_of_its_own(g) && !barracks.is_empty() {
            self.levels(g, player, pa, &barracks, &mut want);
        }
        // not what a script does not let the player train
        let not = |slot: usize| crate::barracks::recruit_need(tribe, slot).is_none_or(|n| g.is_forbidden_unit(player, n.stype));
        for (slot, w) in want.iter_mut().enumerate() {
            if *w > 0 && not(slot) {
                *w = 0;
            }
        }
        if let Some(&b0) = barracks.first() {
            let cur = g.mil.players[player as usize - 1].recruit;
            for slot in 0..10 {
                let d = want[slot] as i16 - cur[slot] as i16;
                if d != 0 {
                    g.ai_cmd(
                        player,
                        Command::RecruitOrder {
                            id: b0,
                            slot: slot as u8,
                            delta: d,
                        },
                    );
                }
            }
        }
        (0, 0)
    }

    /// Which levels it trains, and how many leaders. Each of the three levels has one of its own, with
    /// a few of the next one among them ([`super::skill::Skill::mix`]). Only as long as there is no gold
    /// for one of these, and it must, those of the first are good enough: nobody makes gold yet, the
    /// enemy comes with more people than there are, or more weapons lie about than it saves up. (The
    /// hard one waits for its gold: before that it trains only those its towers want, and as many as its
    /// smiths need to go on.)
    /// Leaders only for the squads that have none.
    fn levels(&self, g: &mut Desk, player: u8, pa: &PlayerAi, barracks: &[Id], want: &mut [u8; 10]) {
        let skill = pa.skill();
        let in_barracks = |good: u8| -> u32 {
            let piles = barracks.iter().filter_map(|id| g.entities.building(*id)).flat_map(|b| &b.piles);
            piles.filter_map(|p| g.entities.pile(*p)).filter(|p| p.good == good).map(|p| u32::from(p.amount)).sum()
        };
        let weapons: u32 = [good::SWORD, good::BOW].map(|k| pa.census.stock(k) + in_barracks(k)).into_iter().sum();
        let smelts = pa.census.built(super::eco::b::SMELTGOLD) > 0;
        let in_danger = self.goals.values().any(|x| x.enemy > x.own);
        let gold = pa.census.stock(good::GOLDBAR) + in_barracks(good::GOLDBAR);
        let draw = g.rng.modulo(100);
        let [first, second, _] = skill.mix;
        let level = if draw < first { 0 } else if draw < first + second { 1 } else { 2 };
        // (of the last gold there is an ornament gets its share: a level less costs one soldier little, and all of
        // them are stronger for it)
        let shares = level == 2 && super::eco::EcoAi::ornament_waits(g, pa) && pa.eco.as_ref().is_some_and(|e| e.gold_is_taken(g, player, pa));
        let level = if shares { 1 } else { level };
        // (a smith whose store is full makes no more: whoever waits for gold loses all the weapons that
        // could have been made in the meantime)
        let saves_up = match pa.census.built(super::eco::b::WEAPONSMITH) as u32 {
            0 => skill.saves_up,
            smiths => skill.saves_up.min(SMITH_HOLDS * smiths - 2),
        };
        let too_many = weapons.saturating_sub(saves_up).min(99) as u8;
        let must = match gold {
            n if n as usize >= level => 0,
            _ if in_danger => u8::MAX,
            _ if skill.only_best > 0 && Self::gold_to_come(g, player, pa, smelts) => self.needed_at_once(g, player, pa).max(too_many),
            _ if !smelts => u8::MAX,
            _ => too_many,
        };
        for kind in want[..9].chunks_mut(3) {
            let most = kind.iter().copied().max().unwrap_or(0);
            kind.fill(0);
            kind[0] = most.min(must);
            kind[level] = most;
        }
        let leaders = |s: &Squad| Self::squad_counts(g, s).3 as i32;
        let alone = self.squads.iter().filter(|s| leaders(s) == 0 && s.members.len() >= (skill.led.max(1)) as usize).count() as i32;
        let free = g.ai.eval.get(usize::from(player) - 1).map_or(0, |e| e.leaders) - self.squads.iter().map(leaders).sum::<i32>();
        want[9] = (alone - free.max(0)).clamp(0, skill.leaders) as u8;
    }

    /// There will be gold: some lies in its land, and it makes bars of it or has not had the time to.
    fn gold_to_come(g: &Game, player: u8, pa: &PlayerAi, smelts: bool) -> bool {
        let lies = pa.eco.as_ref().is_none_or(|e| e.in_ground(g, player, super::needs::GOLD) > 0);
        lies && (smelts || g.tick < GOLD_BY)
    }

    /// So many soldiers it lacks for its towers, those that are being built, too.
    fn needed_at_once(&self, g: &Game, player: u8, pa: &PlayerAi) -> u8 {
        let empty = |x: &&super::Bld| bt::is_tower(x.btype) && g.mil.towers.get(&x.id).is_none_or(|t| !t.occupied);
        let towers = pa.census.buildings.iter().filter(empty).count();
        let free = self.pool(g, player, pa).iter().filter(|u| warrior_type(u.1) == wt::SWORD).count();
        towers.saturating_sub(free + self.occupation.len()).min(99) as u8
    }

    /// Moving-home agent: squads back home become defence squads.
    fn moving_home(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) -> (u32, u32) {
        let eco = g.eco_of(pa.base);
        let sector = Self::sector(g, pa);
        let tower = nearest_own_tower(g, player, pa.base);
        for s in &mut self.squads {
            if s.kind != sk::HOME {
                continue;
            }
            let home = s.members.iter().all(|m| {
                g.entities.get(m.0).is_some_and(|e| {
                    let c = g.eco_of(e.pos);
                    (c != 0 && c == eco)
                        || (g.tiling().sector(&g.world, e.pos) == sector
                            && e.pos.dist(pa.base) < 20)
                })
            });
            if home {
                s.kind = sk::DEFENCE;
                if let Some((t, uid)) = tower {
                    s.tower = t;
                    s.tower_uid = uid;
                }
                s.dest = None;
                s.status = 1;
            }
        }
        (0, 0)
    }

    // ------------------------------------------------------------------- attack

    /// The peace people have agreed on is over since a short time: everybody has had time for an
    /// army, and a sturdy computer player sends one attack after the other now.
    fn presses(g: &Game, pa: &PlayerAi) -> bool {
        let end = g.peace_ends();
        end > 0 && pa.sturdy(g) && (end.saturating_sub(crate::agreed::SET_OUT)..end + FRESH_WAR).contains(&g.tick)
    }

    /// Attack agent.
    fn attack_agent(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) -> (u32, u32) {
        match self.attack.state {
            0 => return (self.sets_out(g, player, pa), 0),
            1 => self.gathers(g, player, pa),
            2 if self.has_target(g, player) => self.goes_for_it(g, player),
            2 => self.all_home(g, player),
            _ => {
                if pa.skill_if_sturdy(g).whole > 0 {
                    self.campaign(g, player, pa);
                } else {
                    self.check_squads(g, player, pa);
                }
                if !self.squads.iter().any(|s| s.kind == sk::ATTACK) {
                    self.all_home(g, player);
                }
            }
        }
        (0, 0)
    }

    /// The tower it goes for still stands and belongs to an enemy.
    fn has_target(&self, g: &Game, player: u8) -> bool {
        Self::tower_valid(g, self.attack.target, self.attack.target_uid) && g.entities.get(self.attack.target).is_some_and(|e| g.enemies(player, e.owner))
    }

    /// Nobody is on his way: whether it attacks now, and when it thinks about it again.
    fn sets_out(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) -> u32 {
        let mode = pa.var(var::ATTACK_MODE);
        let presses = Self::presses(g, pa) && mode > 0;
        let waits = mode <= 0 || g.tick <= pa.waits(g) && !presses;
        // (somebody who has gone too far is attacked all the same, and nobody else)
        let provoked = pa.provoked_by(g);
        if g.tick <= self.attack.next_check || waits && provoked.is_none() {
            return 0;
        }
        if waits {
            self.attack.against = provoked.unwrap_or(0);
        }
        // in peace they gather their army and set out when it is nearly over (with an axis or a
        // wall they may not go near the enemy before)
        let early = if g.tweaks.agreed.axis || g.wall_stands() { 0 } else { crate::agreed::SET_OUT };
        if g.peace_left() > early {
            return 0;
        }
        let whole = pa.skill_if_sturdy(g).whole > 0;
        if presses || provoked.is_some() || whole {
            self.attack.chance = self.attack.chance.max(pct(PRESSES));
        }
        if g.rng.next() < self.attack.chance {
            let raids = pa.skill_if_sturdy(g).raids - 20 + pa.var(var::ATTACK_CHANCE_PARTIAL);
            // (what they have saved up in peace goes all at once)
            let partial = g.rng.next() < pct(raids.clamp(1, 100) as u32) && !presses && !whole;
            if (partial || mode > 1 || waits || whole)
                && self.find_target(g, player, pa, partial)
                && self.send_squads(g, player, pa, i32::from(partial), self.attack.target, false)
            {
                self.attack.state = 1;
                self.attacks += 1;
                return 0;
            }
        }
        if waits {
            self.attack.against = 0;
        }
        if self.attack.chance < pct(16) {
            self.attack.chance += pct(2);
        }
        512 + (g.rng.next() & 256)
    }

    /// Its squads gather near the enemy, until the last of them is there.
    fn gathers(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        if !self.has_target(g, player) && !self.find_target(g, player, pa, false) || !self.squads.iter().any(|s| s.kind == sk::ATTACK) {
            return self.all_home(g, player);
        }
        let on_the_way = self.squads.iter().any(|s| s.kind == sk::ATTACK && s.sneaking && Self::walking(g, s));
        if !on_the_way && !g.peace() {
            self.attack.state = 2;
        }
    }

    /// All of them attack at once.
    fn goes_for_it(&mut self, g: &mut Desk, player: u8) {
        let (target, uid) = (self.attack.target, self.attack.target_uid);
        let to = Self::way_to(g, player, target).unwrap_or(self.attack.target_pos);
        for s in self.squads.iter_mut().filter(|s| s.kind == sk::ATTACK) {
            (s.sneaking, s.target, s.target_uid) = (false, target, uid);
            Self::order(g, player, s, to);
            s.status = 3;
        }
        self.attack.state = 3;
    }

    /// Script `AI.AttackNow`: no strength check, no minimum army;
    /// ignored while an attack runs.
    pub fn attack_now(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, target: u8, n: u32) {
        if self.attack.state != 0 || g.peace() {
            return;
        }
        let mut goals: Vec<(&Id, &OffGoal)> = self
            .off
            .iter()
            .filter(|(_, o)| (target == 0 || o.owner == target) && g.enemies(player, o.owner))
            .collect();
        goals.sort_by(|a, b| b.1.influence.cmp(&a.1.influence).then(a.0.cmp(b.0)));
        let pick = goals
            .first()
            .map(|(id, o)| (**id, o.uid, o.pos, o.owner))
            .or_else(|| {
                // no evaluated goal yet: nearest enemy tower
                g.mil
                    .towers
                    .iter()
                    .map(|(&id, t)| (id, t.uid))
                    .chain(Self::enemy_seats(g, player, pa))
                    .filter_map(|(id, uid)| {
                        let e = g.entities.get(id)?;
                        (e.alive
                            && e.uid == uid
                            && g.enemies(player, e.owner)
                            && (target == 0 || e.owner == target)
                            && pa.has_seen(g, super::sq_of(e.pos)))
                            .then_some((e.pos.dist(pa.base), id, e.uid, e.pos, e.owner))
                    })
                    .min()
                    .map(|x| (x.1, x.2, x.3, x.4))
            });
        let Some((id, uid, pos, owner)) = pick else {
            return;
        };
        self.attack.target = id;
        self.attack.target_uid = uid;
        self.attack.target_pos = pos;
        self.attack.against = if target == 0 { 0 } else { owner };
        if self.send_squads(g, player, pa, n.max(1) as i32, id, pa.steer.is_some()) {
            self.attack.state = 1;
            self.attacks += 1;
        }
    }

    /// FindTarget: weakest-defended enemy towers first.
    fn find_target(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, partial: bool) -> bool {
        let ev =
            g.ai.eval
                .get(player as usize - 1)
                .cloned()
                .unwrap_or_default();
        let fighters = ev.swordsmen + ev.bowmen + ev.specialists + ev.leaders;
        if fighters < pa.dial(super::steer::dial::ARMY).unwrap_or(15) {
            return false;
        }
        let threshold = if partial {
            pa.var(var::ATTACK_THRESHOLD_PARTIAL)
        } else {
            pa.var(var::ATTACK_THRESHOLD_TOTAL)
        };
        let caution = pa.skill_if_sturdy(g).caution * if Self::presses(g, pa) { pa.skill().pressed } else { 100 } / 100;
        let whole = pa.skill_if_sturdy(g).whole;
        let threshold = if whole > 0 { Self::enough(g, pa) } else { (threshold * caution / 100).max(1) };
        let mut goals: Vec<(&Id, &OffGoal)> = self.off.iter().collect();
        goals.sort_by(|a, b| b.1.influence.cmp(&a.1.influence).then(a.0.cmp(b.0)));
        let mut excluded: Vec<u8> = Vec::new();
        for (&id, o) in goals {
            if excluded.contains(&o.owner) || !g.enemies(player, o.owner) {
                continue;
            }
            if self.attack.against != 0 && o.owner != self.attack.against {
                continue;
            }
            let ef = if pa.blind() {
                g.ai_fighters_in_sight(player, o.owner)
            } else {
                g.ai.eval
                    .get(o.owner as usize - 1)
                    .map_or(0, |e| e.fighters)
            };
            // (one of the three levels counts, too, how well they fight: its own abroad, the others at
            // home. Nobody fights well abroad in the first hour: whoever has provoked it is attacked
            // all the same.)
            let counts = pa.has_ways_of_its_own(g) && pa.provoked_by(g) != Some(o.owner);
            let strength = if counts { (g.offence(player), g.defence(o.owner)) } else { (1, 1) };
            let dares = if whole > 0 { self.is_enough(g, player, pa, (o.owner, o.pos), threshold) } else { dares((ev.fighters, ef), strength, threshold) };
            if !dares {
                excluded.push(o.owner);
                continue;
            }
            if !Self::tower_valid(g, id, o.uid) {
                continue;
            }
            self.attack.target = id;
            self.attack.target_uid = o.uid;
            self.attack.target_pos = o.pos;
            return true;
        }
        false
    }

    /// SendSquads: defence squads with swordsmen become attack squads. `all`: as many as were
    /// ordered, even if nobody stays at home.
    fn send_squads(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi, limit: i32, target: Id, all: bool) -> bool {
        let mut cands: Vec<(usize, usize)> = self
            .squads
            .iter()
            .enumerate()
            .filter(|(_, s)| s.kind == sk::DEFENCE)
            .map(|(i, s)| (Self::squad_counts(g, s).0, i))
            .filter(|x| x.0 > 0)
            .collect();
        cands.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let n = self.squads.iter().filter(|s| s.kind == sk::DEFENCE).count() as i32;
        let ours = pa.skill_if_sturdy(g);
        let home = pa.dial(super::steer::dial::HOME).unwrap_or(if ours.whole > 0 { 0 } else { 20 });
        let mut count = n - n * home / 100 - 1;
        if limit > 0 {
            count = count.min(limit);
        } else if limit < 0 {
            count = count.min(n + limit);
        }
        if all {
            count = limit.min(n);
        } else if ours.whole > 0 && limit >= 0 {
            // (who stands where enemies are near stays there)
            let at = g.entities.get(target).map_or(self.attack.target_pos, |e| e.pos);
            if let Some(stay) = self.stay_at_home(g, player, pa, at) {
                cands.retain(|x| !stay.contains(&x.1));
                count = cands.len() as i32;
            }
        }
        count = count.min(50);
        if count <= 0 || cands.is_empty() {
            return false;
        }
        let tpos = g
            .entities
            .get(target)
            .map_or(self.attack.target_pos, |e| e.pos);
        // (a whole army gathers at one place, where the nearest of its groups would)
        let nearest = cands.iter().filter_map(|x| Self::squad_center(g, &self.squads[x.1])).min_by_key(|c| (c.dist(tpos), c.y, c.x));
        let one_place = nearest.filter(|_| ours.whole > 0 && Self::has_one_place(g, pa)).and_then(|c| sneak_position(g, player, c, tpos));
        for &(_, i) in cands.iter().take(count as usize) {
            let s = &mut self.squads[i];
            s.kind = sk::ATTACK;
            s.sneaking = true;
            s.status = 1;
            s.target = target;
            s.next_visit = g.tick;
            if let Some(p) = one_place.or_else(|| Self::sneak_from(g, player, s, tpos)) {
                Self::order(g, player, s, p);
            }
        }
        true
    }

    /// CheckSquads.
    fn check_squads(&mut self, g: &mut Desk, player: u8, pa: &PlayerAi) {
        let now = g.tick;
        let seats = Self::enemy_seats(g, player, pa);
        let main = (self.attack.target, self.attack.target_uid);
        for i in 0..self.squads.len() {
            if self.squads[i].kind != sk::ATTACK {
                continue;
            }
            if Self::squad_counts(g, &self.squads[i]).0 == 0 {
                self.squads[i].kind = sk::HOME;
                self.squads[i].dest = None;
                continue;
            }
            let walking = Self::walking(g, &self.squads[i]);
            let old = now.saturating_sub(self.squads[i].order_tick);
            let check = if walking {
                old > 185 + g.rng.next() % 128
            } else {
                true
            };
            if !check {
                continue;
            }
            let center = Self::squad_center(g, &self.squads[i]).unwrap_or(self.attack.target_pos);
            let sector = g.tiling().sector(&g.world, center);
            let near = g
                .mil
                .towers
                .iter()
                .map(|(&id, t)| (id, t.uid))
                .chain(seats.iter().copied())
                .filter_map(|(id, uid)| {
                    let e = g.entities.get(id)?;
                    (e.alive
                        && e.uid == uid
                        && g.enemies(player, e.owner)
                        && e.pos.dist(center) <= 32)
                        .then_some((e.pos.dist(center), id, e.uid))
                })
                .filter(|&(_, id, _)| {
                    Self::ensign(g, id).is_some_and(|f| g.tiling().sector(&g.world, f) == sector)
                })
                .min();
            let (t, uid) = match near {
                Some((_, id, uid)) => (id, uid),
                None if Self::tower_valid(g, main.0, main.1)
                    && g.entities
                        .get(main.0)
                        .is_some_and(|e| g.enemies(player, e.owner)) =>
                {
                    main
                }
                None => {
                    self.squads[i].kind = sk::HOME;
                    self.squads[i].dest = None;
                    continue;
                }
            };
            let s = &mut self.squads[i];
            let changed = s.target != t || s.target_uid != uid;
            let failed = !walking && s.dest.is_some_and(|d| d.dist(center) > 6);
            if changed || failed || old > 1000 || !walking {
                s.target = t;
                s.target_uid = uid;
                if let Some(d) = Self::way_to(g, player, t) {
                    Self::order(g, player, s, d);
                    s.status = 3;
                }
            }
        }
    }

    pub(super) fn all_home(&mut self, g: &mut Desk, _player: u8) {
        for s in &mut self.squads {
            if s.kind == sk::ATTACK {
                s.kind = sk::HOME;
                s.dest = None;
                s.sneaking = false;
                s.next_visit = g.tick;
            }
        }
        self.attack.state = 0;
        self.attack.against = 0;
        self.attack.chance = pct(2);
        self.attack.next_check = g.tick + (g.rng.next() & 127) + 512;
    }
}

/// Whether its fighters are more than so many percent of the enemy's, each of them counted by what he
/// is worth in a fight.
fn dares((mine, theirs): (i32, i32), (offence, defence): (i32, i32), percent: i32) -> bool {
    let mine = 100 * i64::from(mine) * i64::from(offence) / i64::from(percent);
    mine / i64::from(defence) > i64::from(theirs)
}

/// Bowmen for a hundred swordsmen against an army of so many swordsmen and bowmen: as many as they
/// have, at most nine of ten.
fn bows_against((swords, bows): (i64, i64)) -> i64 {
    // (a handful of them says nothing)
    if bows < 10 { 0 } else { (bows * 100 / swords.max(1)).min(900) }
}

/// Swords and bows to make next, for so many bowmen for a hundred swordsmen.
fn weapons_for((swords, bows): (i64, i64), share: i64) -> (i64, i64) {
    const NEXT: i64 = 24;
    let of_them = (NEXT * 100 / (100 + share)).max(1);
    match swords * share - bows * 100 {
        1.. => (0, NEXT),
        d if d >= -NEXT * 100 => (of_them, NEXT - of_them),
        _ => (NEXT, 0),
    }
}

/// Own finished towers (id, uid), and the houses a Dark Tribe has to guard as others guard their towers.
fn own_towers(g: &Game, player: u8) -> Vec<(Id, u32)> {
    let uid = |id: &Id| g.entities.get(*id).map(|e| e.uid).filter(|uid| g.mil.towers.get(id).is_some_and(|t| t.uid == *uid));
    let mut own: Vec<(Id, u32)> = g.ai_towers(player).iter().filter_map(|id| Some((*id, uid(id)?))).collect();
    if g.dark_full(player) {
        use crate::dark::bt::{DARK_TEMPLE, FORTRESS, MUSHROOM_FARM};
        let houses = g.dark_buildings_of(player, &[DARK_TEMPLE, FORTRESS, MUSHROOM_FARM]);
        own.extend(houses.into_iter().filter_map(|id| Some((id, g.entities.get(id)?.uid))));
        own.sort_unstable();
    }
    own
}

fn nearest_own_tower(g: &Game, player: u8, p: Pos) -> Option<(Id, u32)> {
    own_towers(g, player)
        .into_iter()
        .filter_map(|(id, uid)| g.entities.get(id).map(|e| (e.pos.dist(p), id, uid)))
        .min()
        .map(|x| (x.1, x.2))
}

/// Enemy and own territory scores around a tower: 64·centre square
/// + 4·ring 1 + ring 2 (squares holding such land).
pub(super) fn territory_scores(g: &Game, player: u8, at: Pos) -> (i64, i64) {
    let (cx, cy) = super::sq_of(at);
    let mut e = 0i64;
    let mut o = 0i64;
    for dy in -2..=2i32 {
        for dx in -2..=2i32 {
            let Some(s) = g.ai.res.get(cx + dx, cy + dy) else {
                continue;
            };
            let w = match dx.abs().max(dy.abs()) {
                0 => 64,
                1 => 4,
                _ => 1,
            };
            if s.owned_by(player) > 0 {
                o += w;
            }
            if s.owners().any(|p| g.enemies(player, p)) {
                e += w;
            }
        }
    }
    (e, o)
}

/// Sneak-up position: from the target toward the squad, the first cell
/// outside enemy land, continued to at least 45 cells from the target.
pub(super) fn sneak_position(g: &Game, player: u8, from: Pos, target: Pos) -> Option<Pos> {
    let total = target.dist(from);
    if total == 0 {
        return Some(from);
    }
    let lerp = |k: i32| {
        Pos::new(
            target.x + (from.x - target.x) * k / total,
            target.y + (from.y - target.y) * k / total,
        )
    };
    let mut k0 = total;
    for k in 0..=total {
        let c = lerp(k);
        let o = g.world.owner_at(c);
        if o == 0 || !g.enemies(player, o) {
            k0 = k;
            break;
        }
    }
    let k = k0.max(45).min(total);
    let c = lerp(k);
    let sector = g.tiling().sector(&g.world, from);
    crate::grid::Spiral::get()
        .up_to(8)
        .iter()
        .map(|e| c.offset(e.dx as i32, e.dy as i32))
        .find(|&p| {
            g.world.inside(p) && !g.world.blocked(p) && g.tiling().sector(&g.world, p) == sector
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bows_against_bows() {
        assert_eq!(bows_against((2, 9)), 0, "a handful of them");
        assert_eq!(bows_against((40, 20)), 50, "as many as everybody has");
        assert_eq!(bows_against((20, 60)), 300);
        assert_eq!(bows_against((0, 60)), 900, "nine of ten");
    }

    /// Whoever makes weapons by the share comes to it, whatever the army looks like at first.
    #[test]
    fn weapons_come_to_their_share() {
        for (share, percent) in [(100, 50), (300, 75), (900, 90)] {
            for start in [(0, 0), (30, 0), (0, 30)] {
                let (mut swords, mut bows) = start;
                for _ in 0..40 {
                    let (s, b) = weapons_for((swords, bows), share);
                    // (a third of what was ordered is made until it orders again)
                    (swords, bows) = (swords + (s + 2) / 3, bows + (b + 2) / 3);
                }
                let of_all = 100 * bows / (swords + bows);
                assert!((percent - 4..=percent + 4).contains(&of_all), "{share}: {of_all} % after {start:?}");
            }
        }
    }

    #[test]
    fn strength_counts_before_an_attack() {
        // (as the original: more than 175 percent, rounded down)
        for mine in 0..200 {
            for theirs in 0..100 {
                assert_eq!(dares((mine, theirs), (1, 1), 175), 100 * mine / 175 > theirs);
                assert_eq!(dares((mine, theirs), (256, 256), 175), 100 * mine / 175 > theirs, "nobody has anything for it");
            }
        }
        assert!(!dares((60, 40), (256, 256), 175));
        assert!(dares((60, 40), (384, 256), 175), "half as strong again abroad");
        assert!(!dares((80, 40), (256, 384), 175), "or they at home");
        assert!(dares((80, 40), (384, 384), 175), "both");
    }
}

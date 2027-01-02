// SPDX-License-Identifier: GPL-3.0-or-later

//! Eyes and hands in Settlers IV. The computer player that is part of its rules does the work:
//! it finds the sites, brings the goods and leads the squads. A mind tells it how
//! ([`Command::SteerAi`]), sends it to war ([`Command::AiAttack`]) and gives some orders itself:
//! to scouts, to priests between the fights (`priests.rs`) and to war machines (`machines.rs`).
//!
//! Which of that computer player's own advantages it keeps depends on the cheats that its seat
//! shows (`wusel_match` sees to that). One is left: where its miners dig it chooses from what
//! lies in its own ground, without sending a geologist first.

mod machines;
mod priests;
#[cfg(test)]
mod tests;

use crate::mind::{Aims, Besides, Eyes, Hands, Object, Wish};
use crate::script::Rival;
use crate::words::{Act, Ask, GROUND, S4_DRINK, Thing, Trait, Whom, Why};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wusel_game::ai::mil::{self, sk};
use wusel_game::ai::steer::{Steer, dial};
use wusel_game::ai::{PlayerAi, VARS, sq_center, sq_of, var};
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game, PriorityMove};
use wusel_game::ids::settler::CARRIER;
use wusel_game::folk;
use wusel_game::grid::Pos;
use wusel_game::ids::{building, good};
use wusel_game::military::{DARK_TRIBE, bt};
use wusel_game::vehicle::shoots_with_mana;
use wusel_match::Order;

/// What is remembered of soldiers that somebody has seen.
const SEEN_SECONDS: u32 = 5 * 60;
/// "In the last ten minutes".
const LATELY: u32 = 10 * 60;
/// Counting everybody in sight takes a while.
const LOOK_SECONDS: u32 = 6;
const EXPAND_SECONDS: u32 = 8 * 60;
const SMALL_TEMPLE: u16 = 43;
const BIG_TEMPLE: u16 = 44;
/// Coal and iron in the squares of the land; with less of one of them it looks for more.
const COAL: usize = 1;
const IRON: usize = 2;
const LITTLE_ORE: u32 = 200;
/// What lies in the squares, and who digs for it.
const MINES: [(usize, u16); 4] = [(COAL, building::COALMINE), (IRON, building::IRONMINE), (3, building::GOLDMINE), (5, building::STONEMINE)];
/// Before that everybody has something better to do.
const SCOUT_FROM: u32 = 4 * 60;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Memory {
    land_at_start: u32,
    last_fight: u32,
    /// Military buildings by id, with their number that is never used again. The second list
    /// has those it has seen under construction.
    towers: Vec<(Id, u32)>,
    begun: Vec<(Id, u32)>,
    lost: Vec<u32>,
    conquered: Vec<u32>,
    /// By player: second, soldiers, weight.
    seen: BTreeMap<u8, Vec<(u32, u32, i32)>>,
    /// Small towers it shall have, until when.
    expand: Option<(u16, u32)>,
    torn_down: Vec<u32>,
    scout: Option<Scout>,
    /// Where scouts could not go.
    in_vain: Vec<(i32, i32)>,
}

/// A soldier who looks for the enemies.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct Scout {
    id: Id,
    uid: u32,
    /// Square he is on his way to, and where he was when somebody last looked.
    goal: Option<(i32, i32)>,
    was: (i32, i32),
}

/// The player's body in the match.
pub struct Body {
    player: u8,
    level: u8,
    sees_all: bool,
    /// It only says what is built ([`crate::recipe::Recipe::only_plan`]).
    only_plan: bool,
    memory: Memory,
    /// It wants to fight, so it has to know where the others are; and whether it was told to
    /// attack somebody.
    curious: bool,
    told: bool,
    /// What it knows now.
    now: u32,
    looked: u32,
    attackers: i64,
    /// Where one of those is, the nearest to home.
    attacked_at: Option<Pos>,
    /// When a priest was last asked for a spell, and what the war machines were told.
    blessed: u32,
    told_machines: Vec<machines::Told>,
    land: u32,
    land_of_others: BTreeMap<u8, u32>,
    sent: Option<Steer>,
    orders: Vec<Order>,
}

/// Buildings of Settlers IV behind a name, as far as the tribe has them: two for its drink, farm
/// and brewery, and the mine for its powder with whoever makes it.
fn types(g: &Game, thing: &Thing, tribe: u8) -> Vec<u16> {
    let powder = || matches!(tribe, 2 | 4 | folk::ASIANS);
    let all = match (thing.s4, folk::get(tribe)) {
        (0, _) => Vec::new(),
        (S4_DRINK, Some(f)) => f.brewing.clone(),
        (S4_DRINK, None) => match tribe {
            0 => vec![35],
            1 => vec![38, 39],
            2 => vec![36, 37],
            _ => vec![82, 81],
        },
        // (theirs make gold of the sulfur instead)
        (building::AMMOMAKERHUT, _) if tribe == folk::AMAZONS => vec![building::SULFURMINE, building::LABORATORY],
        (building::AMMOMAKERHUT, _) if shoots_with_mana(tribe) => Vec::new(),
        (building::AMMOMAKERHUT, _) if powder() => vec![building::SULFURMINE, building::AMMOMAKERHUT],
        (t, _) => folk::own_building(tribe, t).into_iter().collect(),
    };
    all.into_iter().filter(|&t| g.building_info(tribe, t).is_some()).collect()
}

fn is_military(btype: u16) -> bool {
    (bt::SMALL_TOWER..=bt::CASTLE).contains(&btype)
}

/// From `low` at 0 over `middle` at 50 to `high` at 100.
fn scale(v: i32, low: i32, middle: i32, high: i32) -> i32 {
    let v = v.clamp(0, 100);
    if v <= 50 { low + (middle - low) * v / 50 } else { middle + (high - middle) * (v - 50) / 50 }
}

impl Body {
    pub fn new(player: u8, level: u8, sees_all: bool, memory: &[u8]) -> Body {
        Body {
            player,
            level,
            sees_all,
            only_plan: false,
            memory: bincode::deserialize(memory).unwrap_or_default(),
            curious: false,
            told: false,
            now: 0,
            looked: 0,
            attackers: 0,
            attacked_at: None,
            blessed: 0,
            told_machines: Vec::new(),
            land: 0,
            land_of_others: BTreeMap::new(),
            sent: None,
            orders: Vec::new(),
        }
    }

    pub fn with_plan(self, only_plan: bool) -> Body {
        Body { only_plan, ..self }
    }

    pub fn memory(&self) -> Vec<u8> {
        bincode::serialize(&self.memory).unwrap_or_default()
    }

    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }

    fn order(&mut self, c: Command) {
        self.orders.push(c.into());
    }

    fn own<'g>(&self, g: &'g Game) -> Option<&'g PlayerAi> {
        g.ai.players.get(usize::from(self.player).checked_sub(1)?)
    }

    /// The order that sets the computer player of the rules to work.
    pub fn wake(&self) -> Order {
        // (before the first thought it shall not begin with a building of its own choice)
        let dials = if self.only_plan { vec![(dial::PLAN, dial::ONLY_WANTS)] } else { Vec::new() };
        Command::SteerAi { player: self.player, level: self.level, steer: Steer { dials, ..Steer::default() } }.into()
    }

    /// Is the computer player of the rules at work? The first order takes a moment.
    pub fn is_ready(&self, g: &Game) -> bool {
        g.ai_level(self.player) > 0
    }

    /// Once a second: what has changed since the last time.
    pub fn look(&mut self, g: &Game, now: u32) {
        self.now = now;
        let Some(own) = self.own(g) else { return };
        let me = usize::from(self.player);
        let squares = &g.ai.res;
        self.land = squares.sq.iter().map(|s| u32::from(s.owned_by(me))).sum();
        if self.memory.land_at_start == 0 {
            self.memory.land_at_start = self.land;
        }
        self.land_of_others.clear();
        for (i, s) in (0i32..).zip(&squares.sq) {
            if self.sees_all || own.has_seen(g, (i % squares.w, i / squares.w)) {
                for &(p, n) in s.owners.iter().filter(|o| g.enemies(self.player, o.0)) {
                    *self.land_of_others.entry(p).or_default() += u32::from(n);
                }
            }
        }
        // (own land is always in sight)
        let stands_here = |(&id, u): (&Id, &wusel_game::military::Unit)| {
            let e = g.entities.get(id).filter(|e| e.alive && e.uid == u.uid)?;
            (!u.inside && u.recruit.is_none() && g.enemies(self.player, e.owner) && g.world.owner_at(e.pos) == self.player).then_some(())
        };
        self.attackers = g.mil.units.iter().filter_map(stands_here).count() as i64;
        let near = |p: &Pos| (p.dist(own.base), p.y, p.x);
        self.attacked_at = g.mil.units.iter().filter(|u| stands_here(*u).is_some()).filter_map(|u| Some(g.entities.get(*u.0)?.pos)).min_by_key(near);
        if self.attackers > 0 || own.is_attacking() {
            self.memory.last_fight = now;
        }
        self.look_at_towers(g, own);
        if now >= self.looked + LOOK_SECONDS || self.looked == 0 {
            self.looked = now.max(1);
            self.look_at_enemies(g);
            self.look_around(g);
        }
    }

    /// There is hardly any coal or iron in the land it has seen and that is not somebody else's;
    /// or a mine has found no place in its own land, and it knows of none outside.
    fn lacks_ore(&self, g: &Game, own: &PlayerAi) -> bool {
        let squares = &g.ai.res;
        let known = |k: usize, outside: bool| -> u32 {
            let counts = |i: i32, s: &wusel_game::ai::SqStat| s.owners().all(|o| !outside && o == self.player) && own.has_seen(g, (i % squares.w, i / squares.w));
            (0i32..).zip(&squares.sq).filter(|(i, s)| s.res[k] > 0 && counts(*i, s)).map(|(_, s)| u32::from(s.res[k])).sum()
        };
        let has_no_place = |mine: u16| own.without_place().any(|t| t == mine);
        MINES.iter().any(|&(k, mine)| (k == COAL || k == IRON) && known(k, false) < LITTLE_ORE || has_no_place(mine) && known(k, true) < LITTLE_ORE)
    }

    /// As long as it knows no enemy, one soldier walks through the unknown, first away from
    /// home; and before that all around home if there is no coal or iron in sight. (Whoever sees
    /// everything need not look.)
    fn look_around(&mut self, g: &Game) {
        let Some(own) = self.own(g).filter(|_| !self.sees_all) else { return };
        let for_ore = self.lacks_ore(g, own);
        let for_enemies = self.curious && self.now > SCOUT_FROM && self.land_of_others.is_empty() && self.memory.seen.is_empty();
        if !for_ore && !for_enemies {
            self.memory.scout = None;
            return;
        }
        let place = |id: Id, uid: u32| {
            let u = g.mil.units.get(&id).filter(|u| u.uid == uid && !u.inside && u.building == 0 && u.recruit.is_none())?;
            let e = g.entities.get(id).filter(|e| e.alive && e.uid == uid && e.owner == self.player)?;
            Some((e.pos, u.dest))
        };
        let scout = self.memory.scout.filter(|s| place(s.id, s.uid).is_some());
        // (from where one does not come back nobody else goes)
        let fell = |s: &Scout| g.entities.get(s.id).is_none_or(|e| !e.alive || e.uid != s.uid);
        if scout.is_none() && let Some(goal) = self.memory.scout.take().filter(fell).and_then(|s| s.goal) {
            self.memory.in_vain.push(goal);
        }
        let someone = || {
            let all = g.mil.units.iter().filter(|(id, u)| place(**id, u.uid).is_some());
            // the least valuable one
            let who = all.filter_map(|(&id, u)| Some((mil::weight(g.entities.settler(id)?.stype), id, u.uid)));
            who.filter(|w| w.0 > 0).min().map(|(_, id, uid)| Scout { id, uid, goal: None, was: (0, 0) })
        };
        let Some(mut scout) = scout.or_else(someone) else { return };
        let Some((at, dest)) = place(scout.id, scout.uid) else { return };
        let here = sq_of(at);
        if let Some(goal) = scout.goal {
            if own.has_seen(g, goal) {
                scout.goal = None;
            } else if scout.was == (at.x, at.y) {
                self.memory.in_vain.push(goal);
                scout.goal = None;
            }
        }
        let far = |a: (i32, i32), b: (i32, i32)| (a.0 - b.0).abs().max((a.1 - b.1).abs());
        if scout.goal.is_none() {
            let (w, h) = (g.ai.res.w, g.ai.res.h);
            let home = sq_of(own.base);
            let unknown = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&q| !own.has_seen(g, q) && !self.memory.in_vain.contains(&q));
            let can_go = |q: &(i32, i32)| {
                let p = sq_center(q.0, q.1);
                g.world.inside(p) && !g.world.blocked(p) && g.eco_of(p) != 0
            };
            let first = |q: (i32, i32)| if for_ore { far(q, here) + 2 * far(q, home) } else { 2 * far(q, here) - far(q, home) };
            scout.goal = unknown.filter(can_go).min_by_key(|&q| (first(q), q));
        }
        scout.was = (at.x, at.y);
        self.memory.scout = Some(scout);
        if let Some(goal) = scout.goal.map(|q| sq_center(q.0, q.1)).filter(|p| dest != Some(*p)) {
            self.order(Command::MoveUnits { player: self.player, ids: vec![scout.id], to: goal, flags: 0 });
        }
    }

    fn look_at_towers(&mut self, g: &Game, own: &PlayerAi) {
        let m = &mut self.memory;
        let owner = |id: Id, uid: u32| g.entities.get(id).filter(|e| e.alive && e.uid == uid).map(|e| e.owner);
        let (now, me) = (self.now, self.player);
        m.towers.retain(|&(id, uid)| {
            let keeps = owner(id, uid) == Some(me);
            if !keeps && !m.torn_down.contains(&uid) {
                m.lost.push(now);
            }
            keeps
        });
        for b in own.census.buildings.iter().filter(|b| is_military(b.btype)) {
            if !b.built && !m.begun.contains(&(b.id, b.uid)) {
                m.begun.push((b.id, b.uid));
            }
        }
        for &t in &own.census.occupied {
            if owner(t.0, t.1) != Some(me) || m.towers.contains(&t) {
                continue;
            }
            // at the very beginning everything is there already
            if now > 60 && !m.begun.contains(&t) && g.entities.building(t.0).is_some_and(|b| is_military(b.btype)) {
                m.conquered.push(now);
            }
            m.towers.push(t);
        }
        m.begun.retain(|&(id, uid)| owner(id, uid) == Some(me) && !m.towers.contains(&(id, uid)));
        for times in [&mut m.lost, &mut m.conquered] {
            times.retain(|t| t + LATELY > now);
        }
        m.torn_down.truncate(50);
    }

    fn look_at_enemies(&mut self, g: &Game) {
        let (now, me) = (self.now, self.player);
        let players = 1..=g.players.len() as u8;
        let seen: Vec<(u8, u32, i32)> = if self.sees_all {
            let all = players.filter_map(|p| Some((p, g.ai.eval.get(usize::from(p) - 1)?)));
            all.map(|(p, e)| (p, (e.swordsmen + e.bowmen + e.specialists + e.leaders).max(0) as u32, e.fighters)).collect()
        } else {
            let sight = g.ai_soldiers_in_sight(me);
            players.filter_map(|p| sight.get(usize::from(p)).map(|s| (p, s.0, s.1))).filter(|s| s.1 > 0).collect()
        };
        self.memory.seen.retain(|p, _| !g.defeated(*p));
        for (p, soldiers, weight) in seen.into_iter().filter(|s| g.enemies(me, s.0) && !g.defeated(s.0)) {
            let list = self.memory.seen.entry(p).or_default();
            // who sees everything needs no memory
            list.retain(|s| !self.sees_all && s.0 + SEEN_SECONDS > now && (s.1 > soldiers || s.2 > weight));
            list.push((now, soldiers, weight));
        }
        for list in self.memory.seen.values_mut() {
            list.retain(|s| s.0 + SEEN_SECONDS > now);
        }
        self.memory.seen.retain(|_, l| !l.is_empty());
    }

    /// Soldiers and weight of an enemy, as far as known.
    fn army(&self, player: u8) -> Option<(u32, i32)> {
        let list = self.memory.seen.get(&player)?;
        Some((list.iter().map(|s| s.1).max()?, list.iter().map(|s| s.2).max()?))
    }

    fn own_army(&self, g: &Game) -> Option<(u32, i32)> {
        let e = g.ai.eval.get(usize::from(self.player) - 1)?;
        Some(((e.swordsmen + e.bowmen + e.specialists + e.leaders).max(0) as u32, e.fighters))
    }

    fn enemies<'g>(&self, g: &'g Game) -> impl Iterator<Item = u8> + use<'g> {
        let me = self.player;
        (1..=g.players.len() as u8).filter(move |p| g.enemies(me, *p) && !g.defeated(*p))
    }

    fn value(&self, g: &Game, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
        let own = self.own(g)?;
        let c = &own.census;
        let percent = |a: i64, b: i64| (b > 0).then(|| (a * 100 / b).min(10_000));
        Some(match ask {
            Ask::Soldiers => self.own_army(g)?.0.into(),
            Ask::EnemySoldiers => self.enemies(g).filter_map(|p| self.army(p)).map(|a| i64::from(a.0)).max()?,
            Ask::Strength => {
                let strongest = self.enemies(g).filter_map(|p| self.army(p)).map(|a| i64::from(a.1)).max()?;
                percent(self.own_army(g)?.1.into(), strongest.max(1))?
            }
            Ask::Attackers => self.attackers,
            Ask::Attacking => own.is_attacking().into(),
            Ask::Quiet => i64::from(self.now.saturating_sub(self.memory.last_fight) / 60),
            Ask::Lost => self.memory.lost.len() as i64,
            Ask::Conquered => self.memory.conquered.len() as i64,
            Ask::Land => percent(self.land.into(), self.memory.land_at_start.into())?,
            Ask::LandShare => percent(self.land.into(), (*self.land_of_others.values().max()?).into())?,
            Ask::Towers => self.memory.towers.len() as i64,
            Ask::Buildings => {
                let types = types(g, of?, g.tribe_of(self.player));
                types.iter().map(|t| c.built(*t) as i64).min()?
            }
            Ask::Sites => c.sites() as i64,
            Ask::Stock => c.stock(of.filter(|t| t.s4 != 0)?.s4 as u8).into(),
            Ask::Ground => {
                let name = of?.name;
                let kind = GROUND.iter().position(|x| x.0 == name)?;
                if !GROUND[kind].1 && !self.sees_all {
                    return None;
                }
                // the squares on both sides of a border count by their share
                let me = usize::from(self.player);
                let resource = [0, 1, 2, 3, 4, 6, 7][kind];
                let area = u32::from(256u16);
                let sum: u32 = g.ai.res.sq.iter().map(|s| u32::from(s.res[resource]) * u32::from(s.owned_by(me)).min(area) / area).sum();
                sum.into()
            }
            Ask::Idle => c.settlers(CARRIER).into(),
            Ask::Enemies => self.enemies(g).count() as i64,
            Ask::Mana => g.players.get(usize::from(self.player) - 1)?.mana.into(),
            // the mind knows these itself
            Ask::Time | Ask::StageTime | Ask::Stage | Ask::Chance => return None,
        })
    }

    // -------------------------------------------------------------- hands

    fn attack(&mut self, g: &Game, whom: Whom, share: i64) -> Result<(), Why> {
        let mil = self.own(g).and_then(|p| p.mil.as_ref()).ok_or(Why::NoSoldiers)?;
        if mil.attack.state != 0 {
            return Err(Why::Already);
        }
        // whose towers it knows, and that its soldiers can reach on foot
        let targets = || mil.off.values().filter(|o| g.enemies(self.player, o.owner) && !g.defeated(o.owner));
        let army = |o: &u8| (self.army(*o).map_or(0, |a| a.1), *o);
        let mut owners: Vec<u8> = targets().map(|o| o.owner).collect();
        owners.sort_unstable();
        owners.dedup();
        let target = match whom {
            Whom::Easiest if !owners.is_empty() => Some(0),
            Whom::Easiest => None,
            Whom::Weakest => owners.into_iter().min_by_key(army),
            Whom::Strongest => owners.into_iter().max_by_key(army),
            Whom::Nearest => targets().max_by_key(|o| (o.distance, o.owner)).map(|o| o.owner),
            Whom::Player(p) => Some(p).filter(|p| owners.contains(p)),
        };
        let target = target.ok_or(Why::NoEnemy)?;
        let squads = mil.squads.iter().filter(|s| s.kind == sk::DEFENCE).count() as i64;
        // (rounded: half of a single one is that one)
        let send = (squads * share.clamp(1, 100) + 50) / 100;
        if send < 1 {
            return Err(Why::NoSoldiers);
        }
        self.order(Command::AiAttack { player: self.player, target, squads: send.clamp(1, 250) as u8 });
        Ok(())
    }

    fn tear_down(&mut self, g: &Game, thing: &'static Thing, n: i64) -> Result<(), Why> {
        let own = self.own(g).ok_or(Why::Nothing)?;
        let types = types(g, thing, g.tribe_of(self.player));
        let mut there: Vec<(u32, Id)> = own.census.buildings.iter().filter(|b| b.built && types.contains(&b.btype)).map(|b| (b.uid, b.id)).collect();
        there.sort_unstable_by(|a, b| b.cmp(a));
        there.pop();
        if there.is_empty() {
            return Err(Why::Nothing);
        }
        for (uid, id) in there.into_iter().take(n.clamp(0, 20) as usize) {
            self.memory.torn_down.insert(0, uid);
            self.order(Command::Demolish { id });
        }
        Ok(())
    }

    fn do_it(&mut self, g: &Game, wish: &Wish) -> Result<(), Why> {
        match (wish.act, wish.of) {
            (Act::Attack, Object::Enemy(whom)) => {
                self.told = true;
                self.attack(g, whom, wish.n)
            }
            (Act::Retreat, _) => {
                if !self.own(g).is_some_and(PlayerAi::is_attacking) {
                    return Err(Why::Nothing);
                }
                self.order(Command::AiAttack { player: self.player, target: 0, squads: 0 });
                Ok(())
            }
            (Act::Expand, _) => {
                let has = self.own(g).map_or(0, |p| p.census.count(bt::SMALL_TOWER)) as i64;
                if self.memory.expand.is_some_and(|e| i64::from(e.0) > has && e.1 > self.now) {
                    return Err(Why::Already);
                }
                self.memory.expand = Some(((has + wish.n).clamp(0, 200) as u16, self.now + EXPAND_SECONDS));
                Ok(())
            }
            (Act::TearDown, Object::Thing(t)) => self.tear_down(g, t, wish.n),
            (Act::First, Object::Thing(t)) => {
                let good = Some(t.s4 as u8).filter(|_| t.s4 != 0).ok_or(Why::NotHere)?;
                let first = g.players.get(usize::from(self.player) - 1).and_then(|p| p.transport.first());
                if first == Some(&good) {
                    return Err(Why::Already);
                }
                self.order(Command::MoveTransportPriority { player: self.player, good, to: PriorityMove::Top });
                Ok(())
            }
            _ => Err(Why::NotHere),
        }
    }

    /// Whoever wants a big temple needs gold for it first, whether the plan says so or not: as
    /// long as there is none a site would only be in the way.
    fn want_gold(&self, g: &Game, wants: &mut Vec<(u16, u16)>) {
        let Some(c) = self.own(g).map(|p| &p.census) else { return };
        let Some(i) = wants.iter().position(|w| w.0 == BIG_TEMPLE) else { return };
        let costs = g.building_info(g.tribe_of(self.player), BIG_TEMPLE).map_or(0, |x| x.gold.max(0) as u32);
        if c.count(BIG_TEMPLE) > 0 || c.stock(good::GOLDBAR) >= costs {
            return;
        }
        wants.splice(i..=i, [(building::GOLDMINE, 1), (building::SMELTGOLD, 1)]);
    }

    /// It only gets a list of buildings, and does everything else as it always does.
    fn plan(&self, g: &Game, aims: &Aims) -> Steer {
        let tribe = g.tribe_of(self.player);
        let mut wants: Vec<(u16, u16)> = aims.wants.iter().flat_map(|(thing, n)| types(g, thing, tribe).into_iter().map(|t| (t, *n))).collect();
        self.want_gold(g, &mut wants);
        let plan = if aims.besides == Besides::Done { dial::AS_USUAL } else { dial::ONLY_WANTS };
        // (how quick it is to go to war the rules know already, but not what a rule of the plan says)
        let vars = if aims.peace { vec![(var::ATTACK_MODE as u8, 0)] } else { Vec::new() };
        Steer { vars, dials: vec![(dial::PLAN, plan)], wants }
    }

    /// Character, wishes and the like as numbers for the computer player of the rules.
    fn steer(&self, g: &Game, aims: &Aims) -> Steer {
        if aims.besides != Besides::All {
            return self.plan(g, aims);
        }
        let level = usize::from(self.level.clamp(1, 3)) - 1;
        // (a map's script may have set them, and the Dark Tribe has its own)
        let own = self.own(g);
        let usual = |v: usize| own.and_then(|p| p.vars.get(v)).map_or(VARS[v].3[level], |of| of[level]);
        let of = |t: Trait| aims.of(t);
        let (attack, patience, risk) = (of(Trait::Attack), of(Trait::Patience), of(Trait::Risk));
        let mode = match attack {
            _ if aims.peace => 0,
            0..5 => 0,
            5..20 => 1,
            _ => 2,
        };
        let first_attack = usual(var::ATTACK_DELAY);
        let first_attack = scale(attack, first_attack * 3, first_attack, 4) * scale(patience, 60, 100, 180) / 100;
        let mut vars = vec![
            (var::ATTACK_MODE, mode),
            (var::ATTACK_DELAY, first_attack),
            (var::ATTACK_CHANCE_PARTIAL, 20),
            (var::ATTACK_THRESHOLD_PARTIAL, scale(risk, 350, usual(var::ATTACK_THRESHOLD_PARTIAL), 60)),
            (var::ATTACK_THRESHOLD_TOTAL, scale(risk, 450, usual(var::ATTACK_THRESHOLD_TOTAL), 80)),
        ];
        if let Some(n) = aims.soldiers {
            // (0 is "no limit" there)
            vars.extend([(var::SOLDIER_LIMIT_ABSOLUTE, i32::from(n.max(1))), (var::SOLDIER_LIMIT_RELATIVE, 0)]);
        }
        let magic = of(Trait::Magic);
        if magic < 20 {
            vars.push((var::SPELL_MASK, 0));
        }
        let economy = of(Trait::Economy);
        let expansion = of(Trait::Expansion);
        let mut wait = if expansion <= 50 { scale(expansion, 600, 100, 100) } else { scale(expansion, 100, 100, 20) };
        if let Some(goal) = aims.land {
            let has = self.land.saturating_mul(100) / self.memory.land_at_start.max(1);
            wait = if has < u32::from(goal) { wait * 35 / 100 } else { wait * 4 };
        }
        let mut dials = vec![
            (dial::EXPAND, wait),
            (dial::SITES, scale(economy, 8, 15, 30)),
            (dial::WAR_GOODS, scale(economy, 150, 100, 60)),
            (dial::WAR_TIME, scale(economy, 40, 100, 200)),
            (dial::ARMY, scale(patience, 8, 15, 90)),
            (dial::HOME, scale(of(Trait::Defence), 5, 20, 65)),
            // (every tower takes one: whoever wants to march soon must not man too many)
            (dial::TROOP, if mode == 0 { 0 } else { scale(attack, 0, 0, 8) }),
            (dial::GROWTH, scale(economy, 0, 100, 170)),
        ];
        let tribe = g.tribe_of(self.player);
        if self.level > 1 {
            // (Roman medics do not fight themselves)
            let many = if matches!(tribe, 0 | folk::ROMANS_3) { 10 } else { 22 };
            dials.push((dial::SPECIAL, many));
        }
        let mut wants = Vec::new();
        if let Some((n, _)) = self.memory.expand.filter(|e| e.1 > self.now) {
            wants.push((bt::SMALL_TOWER, n));
        }
        for (thing, n) in &aims.wants {
            wants.extend(types(g, thing, tribe).into_iter().map(|t| (t, *n)));
        }
        if magic >= 60 {
            for t in [SMALL_TEMPLE, BIG_TEMPLE] {
                if !wants.iter().any(|w| w.0 == t) {
                    wants.push((t, 1));
                }
            }
        }
        self.want_gold(g, &mut wants);
        Steer { vars: vars.into_iter().map(|(i, v)| (i as u8, v)).collect(), dials, wants }
    }
}

/// Eyes of a player in a running match.
pub struct S4Eyes<'a> {
    pub game: &'a Game,
    pub body: &'a std::cell::RefCell<Body>,
}

impl Eyes for S4Eyes<'_> {
    fn answer(&mut self, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
        self.body.borrow().value(self.game, ask, of)
    }

    fn rivals(&mut self) -> Vec<Rival> {
        let body = self.body.borrow();
        let land = |p: u8| body.land_of_others.get(&p).filter(|_| body.land > 0).map(|n| (n.saturating_mul(100) / body.land).min(10_000));
        body.enemies(self.game).map(|p| Rival { player: p, soldiers: body.army(p).map(|a| a.0), land: land(p) }).collect()
    }
}

pub struct S4Hands<'a> {
    pub game: &'a Game,
    pub body: &'a std::cell::RefCell<Body>,
}

impl Hands for S4Hands<'_> {
    fn aim(&mut self, aims: &Aims) {
        let mut body = self.body.borrow_mut();
        body.curious = body.told || !aims.peace && aims.of(Trait::Attack) >= 20;
        let steer = body.steer(self.game, aims);
        if body.sent.as_ref() != Some(&steer) {
            let (player, level) = (body.player, body.level);
            body.order(Command::SteerAi { player, level, steer: steer.clone() });
            body.sent = Some(steer);
        }
        if self.game.tribe_of(body.player) != DARK_TRIBE {
            body.bless(self.game, aims.of(Trait::Magic));
            if body.level > 1 && !body.only_plan {
                body.machines(self.game, aims);
            }
        }
    }

    fn act(&mut self, wish: &Wish) -> Result<(), Why> {
        self.body.borrow_mut().do_it(self.game, wish)
    }

    fn has_no_place(&self, building: &'static Thing) -> bool {
        let body = self.body.borrow();
        let types = types(self.game, building, self.game.tribe_of(body.player));
        body.own(self.game).is_some_and(|p| p.without_place().any(|t| types.contains(&t)))
    }

    fn has_begun(&self, building: &'static Thing, count: u16) -> bool {
        let body = self.body.borrow();
        let types = types(self.game, building, self.game.tribe_of(body.player));
        body.own(self.game).is_some_and(|p| types.iter().all(|t| p.census.count(*t) + p.put_off(*t) >= usize::from(count)))
    }
}

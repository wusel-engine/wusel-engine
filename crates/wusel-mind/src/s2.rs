// SPDX-License-Identifier: GPL-3.0-or-later

//! Eyes and hands in Settlers II. The computer player of Return to the Roots
//! ([`wusel_ai_s2::aijh`]) does the work: it finds places, builds roads and shares out the
//! goods. A mind changes its pace and what it wants, and gives some orders itself.
//!
//! What a person could not know is asked through [`View`] only.

use crate::mind::{Aims, Eyes, Hands, Object, Wish};
use crate::script::Rival;
use crate::words::{Act, Ask, GROUND, Thing, Trait, Two, Whom, Why};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::BTreeSet;
use wusel_ai::s2::{Stands, View, troops_of};
use wusel_ai_s2::aijh::build::PLANTS;
use wusel_ai_s2::aijh::{LEVELS, Mind as Worker, Pace, Style};
use wusel_match::ai::{Brain, Seat};
use wusel_match::{Match, Order};
use wusel_s2::ObjId;
use wusel_s2::commands::Command;
use wusel_s2::data::{BuildingType, Good, Job, SOLDIERS, TRANSPORT_GROUP, TRANSPORT_GROUPS};
use wusel_s2::ground::ResourceKind;
use wusel_s2::object::Kind;
use wusel_s2::path::Finder;
use wusel_s2::queries::Target;
use wusel_s2::statistics::Stat;

/// "In the last ten minutes".
const LATELY: u32 = 10 * 60;
const EXPAND_SECONDS: u32 = 8 * 60;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Memory {
    worker: Vec<u8>,
    land_at_start: u32,
    last_fight: u32,
    /// Places of its military buildings, and of those it has under construction.
    towers: BTreeSet<u32>,
    begun: BTreeSet<u32>,
    lost: Vec<u32>,
    conquered: Vec<u32>,
    torn_down: Vec<u32>,
    /// So many military buildings it shall have, until when.
    expand: Option<(u32, u32)>,
}

/// The player's body in the match.
pub struct Body {
    level: usize,
    worker: Worker,
    memory: Memory,
    now: u32,
    attackers: i64,
    aims: Aims,
}

/// From `low` at 0 over `middle` at 50 to `high` at 100.
fn scale(v: i32, low: i32, middle: i32, high: i32) -> i32 {
    let v = v.clamp(0, 100);
    if v <= 50 { low + (middle - low) * v / 50 } else { middle + (high - middle) * (v - 50) / 50 }
}

fn building(thing: &Thing) -> Option<BuildingType> {
    if let Two::Building(b) = thing.s2 { Some(b) } else { None }
}

fn good(thing: &Thing) -> Option<Good> {
    if let Two::Good(g) = thing.s2 { Some(g) } else { None }
}

impl Body {
    pub fn new(seat: Seat, m: &Match, memory: &[u8]) -> Body {
        let memory: Memory = bincode::deserialize(memory).unwrap_or_default();
        // its lowest level is for beginners; a mind has the three above
        let level = seat.level.clamp(1, 3) + 1;
        let old = (!memory.worker.is_empty()).then_some(&*memory.worker);
        let worker = Worker::new(Seat { level, ..seat }, m, old, Style::default());
        Body { level: usize::from(level) - 1, worker, memory, now: 0, attackers: 0, aims: Aims::default() }
    }

    pub fn memory(&self) -> Vec<u8> {
        bincode::serialize(&Memory { worker: self.worker.memory(), ..self.memory.clone() }).unwrap_or_default()
    }

    /// Once a second: what has changed since the last time.
    pub fn look(&mut self, m: &Match, now: u32) {
        self.now = now;
        let memory = &mut self.memory;
        let attackers = self.worker.with_view(m, |_, v| {
            if memory.land_at_start == 0 {
                memory.land_at_start = v.land();
            }
            look_at_towers(memory, v, now);
            let stands_here = |(id, o): (ObjId, &wusel_s2::object::Object)| {
                let Kind::Figure(f) = &o.kind else { return false };
                let at = v.state().pos(id);
                f.job.rank().is_some() && v.is_enemy(f.player) && v.is_own(at) && v.sees(at)
            };
            v.state().objects().filter(|o| stands_here(*o)).count() as i64
        });
        self.attackers = attackers.unwrap_or(0);
        if self.attackers > 0 {
            self.memory.last_fight = now;
        }
    }

    pub fn plans(&self, m: &Match) -> Vec<String> {
        self.worker.plans(m)
    }

    /// Every tick: the work, with the orders it leads to.
    pub fn work(&mut self, m: &Match) -> Vec<Order> {
        self.worker.think(m)
    }

    fn value(&mut self, m: &Match, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
        let (memory, now, attackers) = (&self.memory, self.now, self.attackers);
        self.worker.with_view(m, |_, v| answer(memory, now, attackers, v, ask, of)).flatten()
    }

    /// Character and wishes as pace and wishes of whoever does the work.
    fn aim(&mut self, m: &Match) {
        let aims = &self.aims;
        let of = |t: Trait| aims.of(t);
        let usual: Pace = LEVELS[self.level].1.with(self.worker.seat.temper);
        let expanding = self.memory.expand.is_some_and(|e| e.1 > self.now && (self.memory.towers.len() + self.memory.begun.len()) < e.0 as usize);
        let busy = of(Trait::Economy).max(of(Trait::Expansion));
        let part = |n: u32, percent: i32| (n as i32 * percent / 100).max(1) as u32;
        self.worker.pace = Pace {
            build: part(usual.build, scale(busy, 300, 100, 50)),
            sites: scale(of(Trait::Economy), 8, usual.sites as i32, usual.sites as i32) as u32,
            military_sites: if expanding { usual.military_sites } else { scale(of(Trait::Expansion), 1, 8, usual.military_sites as i32) as u32 },
            attackers: scale(of(Trait::Defence), 5, i32::from(usual.attackers), 1) as u8,
            ..usual
        };
        let steer = &mut self.worker.steer;
        steer.buildings = aims.wants.iter().filter_map(|(t, n)| Some((building(t)?, u32::from(*n)))).collect();
        steer.land = aims.land.filter(|_| !expanding).map(|p| self.memory.land_at_start * u32::from(p) / 100);
        // when it may begin by itself: not before a time, and with enough soldiers
        let attack = of(Trait::Attack);
        let first = scale(attack, 90, 0, 0) as u32 * 60 * scale(of(Trait::Patience), 60, 100, 180) as u32 / 100;
        let army = scale(of(Trait::Patience), 0, 0, 80) as u32;
        let peace = aims.peace || attack < 5 || self.now < first;
        let enough = aims.soldiers.map(u32::from);
        let soldiers = self.worker.with_view(m, |worker, v| {
            let soldiers = v.soldiers();
            // it has enough: no more weapons for now
            for &id in v.workplaces(BuildingType::Armory) {
                let on = enough.is_none_or(|n| soldiers < n);
                if v.state().usual(id).stopped == on {
                    worker.order(Command::Production { at: v.state().pos(id), on });
                }
            }
            // what it only builds next to something else, or never by itself
            let wants: Vec<BuildingType> = worker.steer.buildings.iter().map(|w| w.0).filter(|t| !PLANTS.contains(t)).collect();
            for typ in wants {
                if worker.missing(typ) > 0 && worker.is_wanted(v, typ) {
                    for &w in &v.own().warehouses {
                        worker.want(typ, v.state().pos(w));
                    }
                }
            }
            soldiers
        });
        self.worker.steer.peace = peace || soldiers.unwrap_or(0) < army;
    }

    /// Soldiers against one building, as a player sends them from its window.
    fn attack(&mut self, m: &Match, whom: Whom, share: i64) -> Result<(), Why> {
        let send = |worker: &mut Worker, v: View| {
            let state = v.state();
            let targets = state.attack_targets(&mut Finder::default(), v.me());
            let targets = || targets.iter().filter(|t| t.by_land.soldiers > 0);
            let army_of = |t: &Target| (strength(v, t.owner), t.owner);
            let near = |t: &Target| v.military().chain(v.warehouses()).map(|id| v.distance(state.pos(id), t.at)).min();
            let owner = match whom {
                Whom::Easiest => None,
                Whom::Player(p) => match targets().find(|t| t.owner + 1 == p) {
                    None => return Err(Why::NoEnemy),
                    there => there,
                },
                Whom::Weakest => targets().min_by_key(|t| army_of(t)),
                Whom::Strongest => targets().max_by_key(|t| army_of(t)),
                Whom::Nearest => targets().min_by_key(|t| (near(t), t.owner)),
            };
            let chosen = targets().filter(|t| owner.is_none_or(|o| o.owner == t.owner));
            let Some(target) = chosen.min_by_key(|t| (guards(v, t), std::cmp::Reverse(t.by_land.soldiers), v.size().index(t.at))) else {
                let knows = (0..state.players.len() as u8).any(|p| v.is_enemy(p) && army(v, p).is_some());
                return Err(if knows { Why::NoSoldiers } else { Why::NoEnemy });
            };
            let soldiers = (target.by_land.soldiers * share.clamp(1, 100) as u32).div_ceil(100);
            worker.order(Command::Attack { at: target.at, soldiers, strong: true });
            Ok(())
        };
        self.worker.with_view(m, send).unwrap_or(Err(Why::NoSoldiers))
    }

    fn do_it(&mut self, m: &Match, wish: &Wish) -> Result<(), Why> {
        match (wish.act, wish.of) {
            (Act::Attack, Object::Enemy(whom)) => self.attack(m, whom, wish.n),
            (Act::Expand, _) => {
                let has = (self.memory.towers.len() + self.memory.begun.len()) as u32;
                if self.memory.expand.is_some_and(|e| e.0 > has && e.1 > self.now) {
                    return Err(Why::Already);
                }
                self.memory.expand = Some((has + wish.n.clamp(1, 200) as u32, self.now + EXPAND_SECONDS));
                Ok(())
            }
            (Act::TearDown, Object::Thing(t)) => {
                let typ = building(t).ok_or(Why::NotHere)?;
                let count = wish.n.clamp(0, 20) as usize;
                match self.worker.with_view(m, |worker, v| worker.tear_down_some(v, typ, count)) {
                    Some(1..) => Ok(()),
                    _ => Err(Why::Nothing),
                }
            }
            (Act::First, Object::Thing(t)) => {
                let good = good(t).ok_or(Why::NotHere)?;
                let ordered = |worker: &mut Worker, v: View| {
                    let places = first(&v.own().transport.0, good)?;
                    worker.order(Command::Transport { places });
                    Some(())
                };
                self.worker.with_view(m, ordered).flatten().ok_or(Why::Already)
            }
            _ => Err(Why::NotHere),
        }
    }
}

/// The order of the transport groups with that of a good at the top; `None`: it is there.
fn first(now: &[u8], good: Good) -> Option<[u8; TRANSPORT_GROUPS]> {
    let mut places = [0; TRANSPORT_GROUPS];
    for (g, place) in now.iter().enumerate() {
        places[usize::from(TRANSPORT_GROUP[g])] = *place;
    }
    let group = usize::from(TRANSPORT_GROUP[good as usize]);
    let old = places[group];
    if old == 0 {
        return None;
    }
    places.iter_mut().filter(|p| **p < old).for_each(|p| *p += 1);
    places[group] = 0;
    Some(places)
}

fn look_at_towers(memory: &mut Memory, v: View, now: u32) {
    let number = |id| v.size().index(v.state().pos(id)) as u32;
    let towers: BTreeSet<u32> = v.military().map(number).collect();
    let military = |id: &ObjId| v.state().site(*id).typ.is_military();
    let sites: BTreeSet<u32> = v.sites().filter(military).map(number).collect();
    // at the very beginning everything is there already
    if now > 60 {
        let taken = towers.iter().filter(|t| !memory.towers.contains(t) && !memory.begun.contains(t)).count();
        memory.conquered.extend(std::iter::repeat_n(now, taken));
        let lost = memory.towers.iter().filter(|t| !towers.contains(t) && !memory.torn_down.contains(t)).count();
        memory.lost.extend(std::iter::repeat_n(now, lost));
        if taken + lost > 0 {
            memory.last_fight = now;
        }
    }
    (memory.towers, memory.begun) = (towers, sites);
    for times in [&mut memory.lost, &mut memory.conquered] {
        times.retain(|t| t + LATELY > now);
    }
}

/// Strength of an army as the statistics show it to everybody.
fn strength(v: View, player: u8) -> u32 {
    v.state().players[usize::from(player)].statistics.current[Stat::Military].max(0) as u32
}

/// Soldiers of an enemy: all of them for those who see everything, else what fits into the
/// buildings that it has seen.
fn army(v: View, player: u8) -> Option<u32> {
    if v.sees_all() {
        let stock = &v.state().players[usize::from(player)].stock;
        return Some(SOLDIERS.iter().map(|&j| stock.people[j]).sum());
    }
    let buildings = v.state().players[usize::from(player)].military.iter();
    let seen: u32 = buildings.filter(|&&id| v.has_seen(v.state().pos(id))).map(|&id| troops_of(v.state(), v.state().building(id).typ)).sum();
    (seen > 0).then_some(seen)
}

/// Soldiers in a building of somebody else. There is a flag on the roof for each of them, but
/// not for more than four: then it can only guess.
fn guards(v: View, target: &Target) -> u32 {
    match target.inside.soldiers {
        4.. if !v.sees_all() => (4 + troops_of(v.state(), target.typ)).div_ceil(2).max(4),
        n => n,
    }
}

/// Its soldiers are on their way to an enemy, or fight there.
fn is_attacking(v: View) -> bool {
    let state = v.state();
    let is_mine = |id: &ObjId| matches!(state.obj(*id).map(|o| &o.kind), Some(Kind::Figure(f)) if f.player == v.me());
    let is_attacked = |id: &ObjId| state.building(*id).garrison.attackers.iter().any(is_mine);
    let others = (0..state.players.len() as u8).filter(|&p| v.is_enemy(p));
    others.map(|p| &state.players[usize::from(p)]).any(|p| p.military.iter().chain(&p.warehouses).any(is_attacked))
}

fn answer(memory: &Memory, now: u32, attackers: i64, v: View, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
    let percent = |a: u32, b: u32| (b > 0).then(|| (i64::from(a) * 100 / i64::from(b)).min(10_000));
    let enemies = || (0..v.state().players.len() as u8).filter(|&p| v.is_enemy(p) && !v.state().players[usize::from(p)].defeated);
    let strongest = || enemies().filter_map(|p| army(v, p)).max();
    Some(match ask {
        Ask::Soldiers => v.soldiers().into(),
        Ask::EnemySoldiers => strongest()?.into(),
        Ask::Strength => percent(strength(v, v.me()), enemies().map(|p| strength(v, p)).max()?)?,
        Ask::Attackers => attackers,
        Ask::Quiet => i64::from(now.saturating_sub(memory.last_fight) / 60),
        Ask::Lost => memory.lost.len() as i64,
        Ask::Conquered => memory.conquered.len() as i64,
        Ask::Land => percent(v.land(), memory.land_at_start)?,
        // (everybody can look that up in the statistics)
        Ask::LandShare => percent(v.land(), enemies().map(|p| v.land_of(p)).max()?)?,
        Ask::Towers => memory.towers.len() as i64,
        Ask::Buildings => v.finished(building(of?)?).into(),
        Ask::Sites => v.sites().count() as i64,
        Ask::Stock => v.in_stock(good(of?)?).into(),
        Ask::Ground => in_the_ground(v, of?)?,
        Ask::Idle => v.people_in_stock(Job::Helper).into(),
        Ask::Enemies => enemies().count() as i64,
        Ask::Attacking => is_attacking(v).into(),
        // the mind knows some of these itself; there is no mana here
        Ask::Mana | Ask::Time | Ask::StageTime | Ask::Stage | Ask::Chance => return None,
    })
}

/// What lies in the own land: trees and stones stand there for everybody to see, of ore it
/// knows what its geologists have found.
fn in_the_ground(v: View, thing: &'static Thing) -> Option<i64> {
    GROUND.iter().find(|g| g.0 == thing.name)?;
    let of = |stands: Stands| v.size().points().filter(|&p| v.is_own(p) && v.stands(p) == stands).count() as i64;
    let ore = |kind: ResourceKind| {
        let own = v.size().points().filter(|&p| v.is_own(p)).map(|p| v.resource(p));
        own.filter(|r| r.has(kind)).map(|r| i64::from(r.amount)).sum()
    };
    Some(match thing.name {
        "log" => of(Stands::Tree),
        "stone" => of(Stands::Granite),
        "fish" => ore(ResourceKind::Fish),
        "coal" => ore(ResourceKind::Coal),
        "iron-ore" => ore(ResourceKind::Iron),
        "gold-ore" => ore(ResourceKind::Gold),
        _ => return None,
    })
}

/// Eyes of a player in a running match.
pub struct S2Eyes<'a> {
    pub m: &'a Match,
    pub body: &'a RefCell<Body>,
}

impl Eyes for S2Eyes<'_> {
    fn answer(&mut self, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
        self.body.borrow_mut().value(self.m, ask, of)
    }

    fn rivals(&mut self) -> Vec<Rival> {
        let all = |_: &mut Worker, v: View| {
            let own = v.land();
            let there = (0..v.state().players.len() as u8).filter(|&p| v.is_enemy(p) && !v.state().players[usize::from(p)].defeated);
            let land = |p: u8| (own > 0).then(|| (v.land_of(p).saturating_mul(100) / own).min(10_000));
            there.map(|p| Rival { player: p + 1, soldiers: army(v, p), land: land(p) }).collect()
        };
        self.body.borrow_mut().worker.with_view(self.m, all).unwrap_or_default()
    }
}

pub struct S2Hands<'a> {
    pub m: &'a Match,
    pub body: &'a RefCell<Body>,
}

impl Hands for S2Hands<'_> {
    fn aim(&mut self, aims: &Aims) {
        let mut body = self.body.borrow_mut();
        body.aims.clone_from(aims);
        body.aim(self.m);
    }

    fn act(&mut self, wish: &Wish) -> Result<(), Why> {
        self.body.borrow_mut().do_it(self.m, wish)
    }

    fn has_no_place(&self, thing: &'static Thing) -> bool {
        let Some(typ) = building(thing) else { return false };
        self.body.borrow_mut().worker.with_view(self.m, |worker, v| worker.has_no_place(v, typ)).unwrap_or(false)
    }
}

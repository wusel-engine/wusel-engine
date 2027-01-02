//! Economic AI for Romans, Vikings, Maya and Trojans: a round-robin
//! schedule of managers, controllers and site events, and a planner that
//! turns "produce good G" / "build T near P" into reserved building sites.
//!
//! * `goods.rs`: what is made where and of what.
//! * `plan.rs`: the planner.
//! * `expand.rs`: new land.
//! * `sites.rs`: site events and controllers.

use super::desk::Desk;
use super::steer::dial;
use super::{PlayerAi, SQ, sq_center, sq_of};
use crate::entity::{Id, Kind};
use crate::game::Command;
use crate::game::Game;
use crate::grid::{Pos, Spiral, hex_dist};
use crate::ids::good;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

mod expand;
mod goods;
mod plan;
mod sites;

pub use goods::{b, prod};
pub(super) use goods::{chain, drink, gd};
use goods::{animal, producer};
use plan::{JOB_NEAR, count_cells};

/// Resource code → resource map kind (0..7) or land ground class.
enum ResKind {
    Res(usize),
    Ground(usize),
}

fn res_kind(code: i32) -> Option<ResKind> {
    Some(match code {
        0 | 16 | 32 | 48 | 64 | 80 | 96 | 112 => ResKind::Res((code >> 4) as usize),
        -2 | -3 | -4 => ResKind::Ground(1),
        -6 => ResKind::Ground(4),
        _ => return None,
    })
}

/// Amount of resource `code` in a square.
pub(super) fn sq_amount(g: &Game, sx: i32, sy: i32, code: i32) -> u32 {
    let Some(s) = g.ai.res.get(sx, sy) else {
        return 0;
    };
    match res_kind(code) {
        Some(ResKind::Res(k)) => s.res[k] as u32,
        Some(ResKind::Ground(c)) => s.ground[c] as u32,
        None => 0,
    }
}

/// Raw materials the expansion manager goes for one after the other: coal, stones, iron, gold,
/// trees.
pub(super) const EXPAND_CODES: [i32; 5] = [16, 96, 32, 48, 112];
/// A tower that shall just bring more land, wherever there is something of use.
const NEAR_BORDER: i32 = -5;
/// Its turns until it gives up a start it has heard nothing of.
const EXPAND_WAIT: u32 = 500;

/// Resource managers (initial order).
const RES_CODES: [i32; 14] = [112, 96, 0, 16, 32, -3, -4, 48, 64, -2, -6, 80, 0, 0];
const N_RES: usize = 12;

/// A request to the planner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Goal {
    /// Whole chain for a good (problem 10), optionally near a target.
    Chain { good: u8, target: Option<Pos> },
    /// Building near a position (problem 9).
    Near { btype: u16, at: Pos },
    /// Strengthen the weakest link of a good's production (problem 3).
    Weakest { good: u8 },
    /// Expansion: small tower near border squares toward a target (problem 11).
    Tower {
        target: Pos,
        squares: Vec<(i32, i32)>,
        /// These are all there are: it may stand where something else is planned.
        anywhere: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanReq {
    pub id: u32,
    pub goal: Goal,
}

/// Incremental site search for one building type.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Search {
    pub btype: u16,
    pub squares: Vec<(i32, i32)>,
    pub sq_i: usize,
    /// Squares so far that have any place for it (older saves: the next cell of the square).
    pub cell_i: u32,
    /// Only from older saves: today the places found are in [`PlanJob::chosen`].
    pub best: Option<(i64, Pos)>,
    pub reference: Pos,
    pub target: Option<Pos>,
    pub is_last: bool,
    /// See [`Goal::Tower`].
    pub anywhere: bool,
    /// Of a computer player that does more than the original's (`PlayerAi::sturdy`).
    pub sturdy: bool,
    /// Footprint bounding box offsets (min x, min y, max x, max y).
    pub bbox: (i32, i32, i32, i32),
    /// The result is there from this tick on (see [`EcoAi::search_ticks`]).
    pub ends: u32,
    /// The ground its farms and foresters keep for themselves (`ground.rs`), new in every tick; `None`: it
    /// does not look after that.
    #[serde(skip)]
    pub kept: Option<super::ground::Kept>,
    /// Its foresters go to the edge of a wood (`supply.rs`), new in every tick as well.
    #[serde(skip)]
    pub keeps_a_wood: bool,
    /// Its barracks stand as near as can be to where weapons and gold come from, new in every tick as well.
    #[serde(skip)]
    pub short_ways: bool,
    /// Its woods and houses keep away from rivers where they can, new in every tick as well.
    #[serde(skip)]
    pub off_rivers: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanJob {
    pub id: u32,
    /// Building types to place in order.
    pub steps: Vec<u16>,
    pub step: usize,
    pub kind: u8,
    pub target: Option<Pos>,
    /// Sites reserved by this plan, one for every step done; behind them, while a search goes on,
    /// the best places so far, the best first (type and 256 · level of the place). A plan for the
    /// weakest link keeps nothing for its steps but the best place of all of them, in front.
    pub chosen: Vec<(u16, Pos)>,
    pub search: Option<Search>,
    /// Tower plan: border squares to search around. Weakest link: for every step the position to
    /// look around.
    pub squares: Vec<(i32, i32)>,
    /// First position for problem 9.
    pub at: Pos,
    pub widened: bool,
    /// Not even in the wider surroundings: now on all the land (`PlayerAi::sturdy`).
    pub everywhere: bool,
}

/// A planned or placed site (building event).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteEv {
    pub btype: u16,
    pub pos: Pos,
    /// 1 planned, 2 waiting for the site, 4 placed, 5 placed and paused.
    pub state: u8,
    /// Turns waited, or (planned) that it will still wait until its place is free.
    pub wait: u8,
    pub id: Id,
    pub uid: u32,
    pub key: u32,
}

/// Productivity controller.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ctrl {
    pub id: Id,
    pub uid: u32,
    pub btype: u16,
    pub pos: Pos,
    pub pending: Option<u32>,
    pub done: bool,
    pub paused: bool,
}

/// Expansion event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpEv {
    pub code: i32,
    pub radius: i32,
    /// Concentrations: (square, amount), computed once.
    pub conc: Vec<((i32, i32), u32)>,
    pub computed: bool,
    pub pending: Option<u32>,
    /// Key of the manager to inform, 0 = none.
    pub requester: u32,
    /// The square the tower that is looked for shall go towards.
    pub aim: Option<(i32, i32)>,
    /// It has looked for a place at the whole border (`PlayerAi::sturdy`).
    pub anywhere: bool,
}

impl ExpEv {
    /// No tower fits towards the best square: `false` if it was the last one.
    fn next_best(&mut self) -> bool {
        let aim = self.aim.take();
        self.conc.retain(|c| Some(c.0) != aim);
        !self.conc.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Entry {
    People {
        pending: Option<u32>,
        exp: u32,
        /// It has ordered a residence and waits until all of them are empty.
        emptying: bool,
    },
    Building,
    Expansion {
        /// Turns since the last start.
        act: u32,
        /// The raw material it goes for, in the order of [`EXPAND_CODES`].
        cycle: u8,
        /// What became of the last start: 0 not known yet, 1 failed, 2 a tower is planned.
        outcome: u8,
        /// It may start again: a tower has got its first soldier since the last start.
        again: bool,
    },
    Resource {
        code: i32,
        countdown: u32,
        pending: Option<u32>,
    },
    Material {
        good: u8,
        act: u32,
        state: u8,
        pending: Option<u32>,
        exp: u32,
    },
    Controller(Ctrl),
    Site(SiteEv),
    Expand(ExpEv),
    Dead,
}

/// Economic AI of one player (one eco-sector controller).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcoAi {
    pub entries: Vec<(u32, Entry)>,
    pub cursor: usize,
    pub next_key: u32,
    pub requests: VecDeque<PlanReq>,
    pub job: Option<PlanJob>,
    /// A plan is ready: everybody else has a turn before the next one.
    pub others_first: bool,
    /// Finished requests: (id, success).
    pub results: Vec<(u32, bool)>,
    /// Finished expansions: (requester key, success).
    pub exp_results: Vec<(u32, bool)>,
    /// Alert mode: only this type may be built (0 = normal).
    pub alert: u16,
    pub alert_site: u32,
    /// Tick the current alert started; an alert type that never gets a
    /// site is suspended until the given tick.
    pub alert_since: u32,
    pub alert_blocked: Vec<(u16, u32)>,
    /// Resource manager lists: per manager index the 8 richest squares.
    pub lists: Vec<Vec<((i32, i32), u32)>>,
    /// Own border squares (expansion manager).
    pub border: Vec<(i32, i32)>,
    /// The eco-sector the AI works in (re-read from the base every tick).
    pub eco: u32,
    /// Occupied towers seen so far (event 10 detection).
    pub occupied: Vec<(Id, u32)>,
    /// The building of `Steer::wants` a place is looked for: type, request.
    pub wanted: Option<(u16, u32)>,
    /// Types of `Steer::wants` without a place, and since when.
    pub no_place: Vec<(u16, u32)>,
    /// Sites whose material comes first (`steer.rs`).
    pub(super) hurried: Vec<super::steer::Hurried>,
    /// Since when what would bring new stones (boards) cannot be built because there are none
    /// left, 0: not so (`steer.rs`).
    pub(super) starved: u32,
}

/// With so many iron bars its smelters rest until there is a smith, and the toolsmith gets the coal.
const BARS_FOR_TOOLS: u32 = 8;
/// One ranch for so many iron mines, and one more.
const RANCH_FEEDS: usize = 3;
/// By then a sturdy computer player digs for coal and iron, however few stones it gets.
const LATE: u32 = 9000;

/// With so many logs in stock nobody has to plant more trees than there are.
pub(super) const MUCH_WOOD: u32 = 60;
/// Houses for people, the smallest first.
pub(super) const HOMES: [u16; 3] = [40, b::RES_MEDIUM, b::RES_BIG];

/// Rounds before a manager of resources asks for a single building (hunter's hut, stone mine,
/// charcoal maker), again and at the start.
const SINGLE_BUILDINGS: u32 = 200;

/// The food whose lack makes a mine ask for more.
fn looked_for(mine: u16) -> Option<u8> {
    Some(match mine {
        b::STONEMINE | b::IRONMINE => good::MEAT,
        b::GOLDMINE | b::SULFURMINE => good::FISH,
        b::COALMINE => good::BREAD,
        _ => return None,
    })
}

fn is_mine(btype: u16) -> bool {
    (b::STONEMINE..=b::SULFURMINE).contains(&btype)
}

/// Buildings near each other that make a good together (see [`EcoAi::groups`]).
struct Group {
    /// How much of the good they can make.
    capacity: i32,
    /// What should be built, and near where.
    weakest: (u16, Pos),
}

impl Group {
    /// `types` and `twin`: the places in the production tree, and which two of them are the same
    /// type; what such a type makes is shared out by what the two places it is needed for can do.
    /// `makes`: what a building of a type can make.
    fn new(types: &[u16; 7], twin: &[Option<usize>; 7], all: &[(u16, Pos)], makes: impl Fn(u16) -> i32) -> Group {
        let sum = |i: usize| all.iter().filter(|b| b.0 == types[i]).count() as i32 * makes(types[i]);
        let mut able = [0i32; 7];
        let (mut weak, mut worst, mut lacks) = (0, 0, 0);
        let mut capacity = 0;
        for i in (0..7).rev().filter(|&i| types[i] != 0) {
            able[i] = match twin[i].filter(|_| i > 0) {
                None => sum(i),
                Some(k) if k == 0 => sum(i),
                Some(k) => {
                    let (here, there) = (sum((i - 1) / 2), sum((k - 1) / 2));
                    if here + there > 0 { sum(i) * here / (here + there) } else { sum(i) }
                }
            };
            if sum(i) == 0 && twin[i].is_none() {
                weak = i;
                break;
            }
            if i < 3 {
                for j in [2 * i + 1, 2 * i + 2].into_iter().filter(|&j| types[j] != 0) {
                    if able[j] < able[i] {
                        able[i] = able[j];
                        lacks = sum(i) - able[j];
                    }
                    if lacks > worst {
                        (worst, weak, lacks) = (lacks, j, 0);
                    }
                }
            }
            if i == 0 {
                capacity = able[0];
            }
        }
        // near those that wait for it, or near those that make what it needs
        let at = |places: &[usize]| {
            let v: Vec<Pos> = places.iter().filter(|&&i| types[i] != 0).flat_map(|&i| all.iter().filter(move |b| b.0 == types[i]).map(|b| b.1)).collect();
            mean(&v)
        };
        let near = if weak > 0 { at(&[(weak - 1) / 2]) } else { at(&[1, 2]) };
        let near = near.or_else(|| mean(&all.iter().map(|b| b.1).collect::<Vec<_>>())).unwrap_or(all[0].1);
        Group { capacity, weakest: (types[weak], near) }
    }
}

/// Middle of some positions.
pub(super) fn mean(v: &[Pos]) -> Option<Pos> {
    let n = v.len() as i32;
    (n > 0).then(|| Pos::new(v.iter().map(|p| p.x).sum::<i32>() / n, v.iter().map(|p| p.y).sum::<i32>() / n))
}

impl EcoAi {
    pub fn new(g: &mut Desk, player: u8, pa: &PlayerAi) -> Self {
        let tribe = g.tribe_of(player);
        let mut ai = EcoAi {
            entries: Vec::new(),
            cursor: 0,
            next_key: 1,
            requests: VecDeque::new(),
            job: None,
            others_first: false,
            results: Vec::new(),
            exp_results: Vec::new(),
            alert: 0,
            alert_site: 0,
            alert_since: 0,
            alert_blocked: Vec::new(),
            lists: vec![Vec::new(); N_RES],
            border: Vec::new(),
            eco: g.eco_of(pa.base),
            occupied: pa.census.occupied.clone(),
            wanted: None,
            no_place: Vec::new(),
            hurried: Vec::new(),
            starved: 0,
        };
        ai.add(Entry::People {
            pending: None,
            exp: 0,
            emptying: false,
        });
        ai.add(Entry::Building);
        ai.add(Entry::Expansion {
            act: EXPAND_WAIT,
            cycle: 0,
            outcome: 2,
            again: true,
        });
        for &code in &RES_CODES[..N_RES] {
            ai.add(Entry::Resource {
                code,
                countdown: SINGLE_BUILDINGS,
                pending: None,
            });
        }
        for good_ in [
            good::STONE,
            good::BOARD,
            good::SWORD,
            drink(tribe).0,
            good::GOLDBAR,
            good::BREAD,
            good::MEAT,
            good::FISH,
        ] {
            ai.add(Entry::Material {
                good: good_,
                act: 0,
                state: 1,
                pending: None,
                exp: 0,
            });
        }
        // settings pass
        for bl in &pa.census.buildings {
            if prod(bl.btype).is_none() {
                continue;
            }
            if !bl.built {
                let key = ai.next_key;
                ai.add(Entry::Site(SiteEv {
                    btype: bl.btype,
                    pos: bl.pos,
                    state: 4,
                    wait: 0,
                    id: bl.id,
                    uid: bl.uid,
                    key,
                }));
            }
            ai.add(Entry::Controller(Ctrl {
                id: bl.id,
                uid: bl.uid,
                btype: bl.btype,
                pos: bl.pos,
                pending: None,
                done: false,
                paused: false,
            }));
        }
        // the AI orders weapons explicitly
        g.ai_cmd(player, Command::SetAutoWeapons { player, on: false });
        ai
    }

    pub(super) fn add(&mut self, e: Entry) -> u32 {
        let k = self.next_key;
        self.next_key += 1;
        self.entries.push((k, e));
        k
    }

    pub(super) fn request(&mut self, goal: Goal) -> u32 {
        let id = self.next_key;
        self.next_key += 1;
        self.requests.push_back(PlanReq { id, goal });
        id
    }

    pub(super) fn take_result(&mut self, id: u32) -> Option<bool> {
        let i = self.results.iter().position(|r| r.0 == id)?;
        Some(self.results.remove(i).1)
    }

    /// Unbound planned sites (state 1/2) of a type.
    pub(super) fn planned(&self, btype: u16) -> usize {
        self.entries
            .iter()
            .filter(|(_, e)| matches!(e, Entry::Site(s) if s.btype == btype && s.state <= 2))
            .count()
    }

    /// Somebody asks for a place for a building of this type at present.
    pub(super) fn looked_for(&self, btype: u16) -> bool {
        self.requests.iter().any(|r| matches!(r.goal, Goal::Near { btype: t, .. } if t == btype))
            || self.job.as_ref().is_some_and(|j| j.kind == JOB_NEAR && j.steps.contains(&btype))
    }

    /// Sites that are planned, but not placed yet.
    pub(super) fn unplaced(&self) -> usize {
        self.entries.iter().filter(|(_, e)| matches!(e, Entry::Site(s) if s.state <= 2)).count()
    }

    /// Planned, under construction or built.
    pub(super) fn count_all(&self, pa: &PlayerAi, btype: u16) -> usize {
        pa.census.count(btype) + self.planned(btype)
    }

    pub(super) fn working(pa: &PlayerAi, btype: u16) -> usize {
        pa.census.built(btype)
    }

    /// Somebody of the player has learnt what a building needs, whether he has work or not.
    fn has_trained(g: &Game, player: u8, pa: &PlayerAi, btype: u16) -> bool {
        let who = super::info(g, g.tribe_of(player), btype).map_or(0, |i| i.inhabitant);
        who > 0 && pa.census.settlers(who as u16) > 0
    }

    /// Working, or a placed site with progress > p.
    fn progress_gt(pa: &PlayerAi, btype: u16, p: u8) -> bool {
        pa.census
            .buildings
            .iter()
            .any(|x| x.btype == btype && (x.built || x.progress > p))
    }

    /// Middle of the first two buildings of a type.
    pub(super) fn mean_pos(pa: &PlayerAi, btype: u16) -> Option<Pos> {
        let all = pa.census.buildings.iter().filter(|x| x.btype == btype);
        mean(&all.take(2).map(|x| x.pos).collect::<Vec<_>>())
    }

    pub fn execute(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) {
        let eco = g.eco_of(pa.base);
        if eco == 0 {
            if let Some(b) = g.ai_pick_base(player) {
                pa.base = b;
            }
            return;
        }
        self.eco = eco;
        // event 10: a tower got its first soldier → close expansions
        if pa
            .census
            .occupied
            .iter()
            .any(|o| !self.occupied.contains(o))
        {
            let mut closed = Vec::new();
            self.entries.retain(|(_, e)| match e {
                Entry::Expand(x) => {
                    if x.requester != 0 {
                        closed.push(x.requester);
                    }
                    false
                }
                _ => true,
            });
            for r in closed {
                self.exp_results.push((r, true));
            }
            if self.cursor > self.entries.len() {
                self.cursor = 0;
            }
            for (_, e) in &mut self.entries {
                if let Entry::Expansion { again, .. } = e {
                    *again = true;
                }
            }
        }
        self.occupied = pa.census.occupied.clone();
        // planner focus
        if self.job.is_some() || !self.requests.is_empty() && !self.others_first {
            self.plan_step(g, player, pa);
            return;
        }
        if self.entries.is_empty() {
            return;
        }
        if self.cursor >= self.entries.len() {
            self.cursor = 0;
            self.others_first = false;
        }
        let mut yields = 0;
        loop {
            let i = self.cursor;
            if i >= self.entries.len() {
                self.cursor = 0;
                self.others_first = false;
                return;
            }
            let key = self.entries[i].0;
            let mut e = std::mem::replace(&mut self.entries[i].1, Entry::Dead);
            let (yielded, dead) = self.run_entry(g, player, pa, key, &mut e);
            if dead {
                self.entries.remove(i);
                return;
            }
            self.entries[i].1 = e;
            self.cursor += 1;
            if !yielded {
                return;
            }
            yields += 1;
            if yields > 20 {
                return;
            }
        }
    }

    /// Run one entry; returns (yielded, dead).
    fn run_entry(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        key: u32,
        e: &mut Entry,
    ) -> (bool, bool) {
        match e {
            Entry::People { pending, exp, emptying } => {
                self.people(g, player, pa, key, pending, exp, emptying);
                (false, false)
            }
            Entry::Building => {
                self.building_manager(g, player, pa);
                (false, false)
            }
            Entry::Expansion { act, cycle, outcome, again } => {
                self.expansion_manager(g, player, pa, key, act, cycle, outcome, again);
                (false, false)
            }
            Entry::Resource {
                code,
                countdown,
                pending,
            } => {
                let y = self.resource_manager(g, player, pa, *code, countdown, pending);
                (y, false)
            }
            Entry::Material {
                good: gd_,
                act,
                state,
                pending,
                exp,
            } => {
                let y = self.material(g, player, pa, key, *gd_, act, state, pending, exp);
                (y, false)
            }
            Entry::Controller(c) => {
                let dead = self.controller(g, player, pa, c);
                (false, dead)
            }
            Entry::Site(s) => self.site_event(g, player, pa, s),
            Entry::Expand(x) => self.expand_event(g, player, pa, x),
            Entry::Dead => (true, true),
        }
    }

    // ---------------------------------------------------------------- managers

    /// Debit level of a good.
    pub(super) fn target(&self, g: &Game, pa: &PlayerAi, tribe: u8, good_: u8) -> i32 {
        let t = match pa.dial(dial::WAR_TIME) {
            Some(p) => (u64::from(g.tick) * 100 / p as u64).min(u32::MAX.into()) as u32,
            None => g.tick,
        };
        // (whoever has used up the rocks around it has no second stonecutter any more, but mines, and
        // without this goal it never digs for coal and iron)
        let stones = Self::working(pa, b::STONECUTTER) + if pa.sturdy(g) { Self::working(pa, b::STONEMINE) } else { 0 };
        let two_two = Self::working(pa, b::SAWMILL) >= 2 && (stones >= 2 || pa.sturdy(g) && stones > 0 && t > LATE);
        let (drink_good, drink_b) = drink(tribe);
        let barracks = Self::working(pa, b::BARRACKS) > 0;
        let temples =
            self.count_all(pa, b::BIGTEMPLE) > 0 && self.count_all(pa, b::SMALLTEMPLE) > 0;
        let mut v = 0;
        match good_ {
            good::STONE => {
                v = match crate::folk::kin(tribe) {
                    0 => 60,
                    1 => 40,
                    _ => 80,
                }
            }
            good::BOARD => {
                v = match crate::folk::kin(tribe) {
                    0 => 155,
                    1 => 160,
                    _ => 102,
                }
            }
            good::SWORD => {
                if t > 4000 && two_two {
                    v = 25;
                }
                if t > 10000 && barracks {
                    v = 50;
                }
                if t > 12000 && Self::working(pa, drink_b) > 0 {
                    v = 100;
                }
            }
            good::GOLDBAR => {
                if t > 5000 && barracks {
                    v = 25;
                }
            }
            good::BREAD => {
                if t > 5000 && self.count_all(pa, b::COALMINE) > 0 {
                    v = 20;
                }
                if t > 12000 && temples {
                    v = 40;
                }
            }
            good::MEAT => {
                if t > 5000 && self.count_all(pa, b::IRONMINE) > 0 {
                    v = 20;
                }
                if t > 12000 && temples {
                    v = 40;
                }
            }
            good::FISH => {
                if t > 5000 && two_two {
                    v = 50;
                }
            }
            x if x == drink_good => {
                if t > 20000 && Self::working(pa, b::SMELTGOLD) > 0 {
                    v = 25;
                }
            }
            _ => {}
        }
        if pa.sturdy(g) {
            v = Self::grown(g, pa, good_, t, v);
            // (the meat is for the iron mines: more animals only eat the corn)
            if good_ == good::MEAT && self.count_all(pa, b::RANCH) > pa.census.count(b::IRONMINE) / RANCH_FEEDS {
                v = 0;
            }
        }
        match pa.dial(dial::WAR_GOODS) {
            Some(p) if !matches!(good_, good::STONE | good::BOARD) => v * p / 100,
            _ => v,
        }
    }

    /// The groups of buildings that make a good: buildings of its production tree (the one that
    /// makes it, those that make what it needs, and what those need) of which each is near
    /// another one of the group. Every group has a weakest link.
    fn groups(&self, g: &Game, pa: &PlayerAi, tribe: u8, good_: u8) -> Vec<Group> {
        // place 0 is the last building, 1 and 2 make its two inputs, 3 to 6 the inputs of those
        let mut types = [0u16; 7];
        types[0] = match producer(good_, tribe) {
            Some(t) => t,
            None => return Vec::new(),
        };
        let mut twin = [None; 7];
        for i in 1..7 {
            let inp = prod(types[(i - 1) / 2]).map_or(0, |p| p.inputs[(i - 1) % 2]);
            let inp = if inp == gd::ANIMAL { animal(tribe) } else { inp };
            types[i] = match inp {
                0 | good::WATER => 0,
                _ => producer(inp, tribe).unwrap_or(0),
            };
            if types[i] != 0
                && let Some(k) = types[..i].iter().position(|&t| t == types[i])
            {
                (twin[i], twin[k]) = (Some(k), Some(i));
            }
        }
        let reach = prod(types[0]).map_or(0, |p| p.max_dist);
        let planned = self.entries.iter().filter_map(|(_, e)| match e {
            Entry::Site(s) if s.state <= 2 => Some((s.btype, s.pos)),
            _ => None,
        });
        let mut rest: Vec<(u16, Pos)> = pa
            .census
            .buildings
            .iter()
            .map(|b| (b.btype, b.pos))
            .chain(planned)
            .filter(|b| types.contains(&b.0))
            .collect();
        let mut groups = Vec::new();
        while !rest.is_empty() {
            let mut group = vec![rest.remove(0)];
            while let Some(k) = rest.iter().position(|b| group.iter().any(|m| m.1.dist(b.1) < reach)) {
                group.push(rest.remove(k));
            }
            groups.push(Group::new(&types, &twin, &group, |t| Self::makes(g, pa, t)));
        }
        groups
    }

    fn capacity(&self, g: &Game, pa: &PlayerAi, tribe: u8, good_: u8) -> i32 {
        self.groups(g, pa, tribe, good_).iter().map(|x| x.capacity).sum()
    }

    /// Material manager; returns "yielded".
    #[allow(clippy::too_many_arguments)]
    fn material(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        key: u32,
        good_: u8,
        act: &mut u32,
        state: &mut u8,
        pending: &mut Option<u32>,
        exp: &mut u32,
    ) -> bool {
        let tribe = g.tribe_of(player);
        // waiting for a plan or an expansion
        if let Some(id) = *pending {
            let Some(ok) = self.take_result(id) else {
                return true;
            };
            *pending = None;
            *state = if ok || *state >= 4 { 1 } else { *state + 1 };
        }
        if *exp != 0 {
            let Some(i) = self.exp_results.iter().position(|r| r.0 == key) else {
                return true;
            };
            let ok = self.exp_results.remove(i).1;
            *exp = 0;
            *state = if ok || *state >= 4 { 1 } else { *state + 1 };
        }
        // (a plan says what is built, not what is short)
        if pa.follows_a_plan() {
            return false;
        }
        // the first time it looks at once, then every fifth time
        let looks = *act % 5 == 0;
        *act += 1;
        if !looks {
            return false;
        }
        let mined = match good_ {
            // (whose miners have nothing to eat do not count)
            good::STONE if pa.sturdy(g) && pa.census.stock(good::STONE) >= super::steer::SCARCE => Self::working(pa, b::STONEMINE) as i32 * Self::makes(g, pa, b::STONEMINE),
            _ => 0,
        };
        if self.target(g, pa, tribe, good_) <= self.capacity(g, pa, tribe, good_) + mined {
            return false;
        }
        let single = matches!(good_, good::FISH | good::STONE | gd::WINE);
        if *state == 1 && single {
            *state = 2;
            return false;
        }
        // another coal mine, smelter and smith are of no use without any ore
        let no_ore = matches!(good_, good::SWORD | good::IRONBAR) && self.count_all(pa, b::COALMINE) > 0 && self.count_all(pa, b::IRONMINE) == 0;
        if *state == 2 && no_ore && pa.sturdy(g) {
            *state = 3;
        }
        match *state {
            // (as long as nothing of it stands or is planned only the whole chain helps)
            1 if self.groups(g, pa, tribe, good_).is_empty() => *state = 2,
            1 => *pending = Some(self.request(Goal::Weakest { good: good_ })),
            2 => {
                let key_type = match good_ {
                    good::BOARD => Some(b::SAWMILL),
                    good::BREAD => Some(b::COALMINE),
                    good::FISH => Some(b::GOLDMINE),
                    good::LOG => Some(b::WOODCUTTER),
                    good::MEAT => Some(b::IRONMINE),
                    _ => None,
                };
                let target = key_type.and_then(|t| Self::mean_pos(pa, t));
                *pending = Some(self.request(Goal::Chain {
                    good: good_,
                    target,
                }));
            }
            3 | 4 => {
                if self.expansion_running() {
                    *state = 1;
                    return false;
                }
                let code = if *state == 4 {
                    NEAR_BORDER
                } else {
                    match good_ {
                        good::BOARD => 112,
                        good::FISH => 0,
                        good::GOLDBAR => 48,
                        // (there may be coal, but no iron)
                        good::SWORD | good::IRONBAR if pa.sturdy(g) && pa.census.count(b::COALMINE) > 0 && pa.census.count(b::IRONMINE) == 0 => 32,
                        good::SWORD | good::IRONBAR => 16,
                        good::STONE => 96,
                        gd::SULFUR => 64,
                        gd::TEQUILA => -6,
                        _ => -4,
                    }
                };
                self.start_expansion(code, key);
                *exp = key;
            }
            _ => *state = 1,
        }
        false
    }

    /// A place for a tower is looked for (then no new expansion starts).
    fn expansion_running(&self) -> bool {
        self.entries.iter().any(|(_, e)| matches!(e, Entry::Expand(_)))
    }

    /// A tower is planned or being built (then no further one is planned).
    fn tower_site(&self) -> bool {
        self.entries.iter().any(|(_, e)| matches!(e, Entry::Site(s) if matches!(s.btype, b::SMALLTOWER | b::BIGTOWER)))
    }

    /// Either of the two; with enough to build with there may be two towers at once.
    pub(super) fn tower_underway(&self, pa: &PlayerAi) -> bool {
        self.expansion_running() || self.enough_begun(pa)
    }

    /// So many towers of a sturdy computer player are planned or being built that the next one
    /// waits.
    fn enough_begun(&self, pa: &PlayerAi) -> bool {
        let begun = self.entries.iter().filter(|(_, e)| matches!(e, Entry::Site(s) if matches!(s.btype, b::SMALLTOWER | b::BIGTOWER))).count();
        begun >= if super::steer::is_scarce(pa) || super::steer::begins(pa) { pa.skill().short_towers as usize } else { 2 }
    }

    pub(super) fn start_expansion(&mut self, code: i32, requester: u32) {
        self.add(Entry::Expand(ExpEv {
            code,
            radius: 0,
            conc: Vec::new(),
            computed: false,
            pending: None,
            requester,
            aim: None,
            anywhere: false,
        }));
    }

    /// Resource manager; returns "yielded".
    fn resource_manager(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        code: i32,
        countdown: &mut u32,
        pending: &mut Option<u32>,
    ) -> bool {
        let idx = RES_CODES[..N_RES]
            .iter()
            .position(|&c| c == code)
            .unwrap_or(0);
        // rebuild the 8 richest squares inside the eco-sector
        let users: Vec<Pos> = pa
            .census
            .buildings
            .iter()
            .filter(|x| prod(x.btype).is_some_and(|p| p.res == code))
            .map(|x| x.pos)
            .collect();
        let per_user = match code {
            96 => 20,
            112 => 5,
            _ => 1,
        };
        let mut list: Vec<((i32, i32), u32)> = Vec::new();
        for &(sx, sy) in &self.own_squares(g, player) {
            let a = sq_amount(g, sx, sy, code);
            if a == 0 {
                continue;
            }
            let c = sq_center(sx, sy);
            let used = users.iter().filter(|u| u.dist(c) <= 20).count() as u32 * per_user;
            let a = a.saturating_sub(used);
            if a > 0 {
                list.push(((sx, sy), a));
            }
        }
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        list.truncate(8);
        self.lists[idx] = list;
        // single buildings, a long time apart
        if let Some(id) = *pending {
            if self.take_result(id).is_none() {
                return true;
            }
            *pending = None;
        }
        // (`stone_mines` says when that one wants a mine)
        if code == 80 && pa.sturdy(g) || pa.follows_a_plan() {
            return false;
        }
        let tribe = g.tribe_of(player);
        // what to build, near what, and what has to work already
        let (btype, beside, needs) = match code {
            112 => (b::HUNTER, b::IRONMINE, b::WEAPONSMITH),
            80 => (b::STONEMINE, b::IRONMINE, b::WEAPONSMITH),
            16 if matches!(tribe, 1 | crate::folk::ROMANS_3) => (b::CHARCOAL, b::WOODCUTTER, b::BIGTEMPLE),
            _ => return false,
        };
        // (counts only while one is missing)
        if self.count_all(pa, btype) >= Self::cap(pa, tribe, g.ai.eco_flags, btype) {
            return false;
        }
        if *countdown > 0 {
            *countdown -= 1;
            return false;
        }
        let at = Self::mean_pos(pa, beside).unwrap_or(pa.base);
        if Self::working(pa, needs) > 0 {
            *pending = Some(self.request(Goal::Near { btype, at }));
            *countdown = SINGLE_BUILDINGS;
        }
        false
    }

    /// Dynamic building caps; usize::MAX = no cap.
    fn cap(pa: &PlayerAi, tribe: u8, flags: u32, t: u16) -> usize {
        let c = |x: u16| pa.census.count(x);
        match t {
            b::FORESTER => c(b::WOODCUTTER) / 2 + 1,
            b::WATERWORKS => (c(b::BAKERY) + c(b::RANCH) + c(b::MEAD) + c(b::TEQUILA) + c(b::BREWERY)) / 2 + 1,
            b::HUNTER => {
                if flags & 0x10 != 0 {
                    2
                } else {
                    0
                }
            }
            b::GRAINFARM => c(b::MILL) + c(b::RANCH) + c(b::BREWERY) + 1,
            b::STONEMINE => match (flags & 0x10 != 0, crate::folk::kin(tribe)) {
                (false, _) => 0,
                (true, 2) => 2,
                _ => 1,
            },
            b::CHARCOAL => {
                if matches!(tribe, 1 | crate::folk::ROMANS_3) {
                    2
                } else {
                    0
                }
            }
            _ => usize::MAX,
        }
    }

    /// Prerequisite rules.
    pub(super) fn prerequisite(g: &Game, pa: &PlayerAi, t: u16) -> bool {
        let w = |x: u16| Self::working(pa, x) > 0;
        let pg = |x: u16, p: u8| Self::progress_gt(pa, x, p);
        // (the first of its kind may follow as soon as that one is begun)
        let soon = if pa.census.count(t) == 0 { pa.skill_if_sturdy(g).soon } else { 0 };
        let begun = |x: u16| if soon > 0 { pa.census.count(x) > 0 } else { w(x) };
        match t {
            b::BAKERY | b::WATERWORKS if soon > 1 && begun(b::MILL) => true,
            b::WATERWORKS => w(b::MILL) || w(b::RANCH),
            b::SLAUGHTER => pg(b::RANCH, 10) && (w(b::WEAPONSMITH) || Self::mines_go_hungry(g, pa)),
            b::MILL | b::RANCH => w(b::GRAINFARM),
            b::BAKERY => pg(b::MILL, 5) && (w(b::WEAPONSMITH) || Self::mines_go_hungry(g, pa)),
            // (its first soldiers shall be good ones)
            b::GOLDMINE => w(b::BARRACKS) || w(b::SMELTIRON) && Self::gold_first(g, pa),
            b::SMELTGOLD => pg(b::GOLDMINE, 15),
            b::SMELTIRON => w(b::COALMINE) && w(b::IRONMINE),
            b::TOOLSMITH => pg(b::SMELTIRON, 15),
            b::WEAPONSMITH => begun(b::SMELTIRON),
            b::BARRACKS => begun(b::WEAPONSMITH),
            b::SMALLTEMPLE => w(b::SMELTGOLD),
            b::BIGTEMPLE => w(b::SMALLTEMPLE),
            _ => true,
        }
    }

    /// Construction materials still needed by planned and placed sites:
    /// (boards, stone, gold).
    fn material_needs(&self, g: &Game, player: u8, pa: &PlayerAi) -> [u32; 3] {
        let tribe = g.tribe_of(player);
        let mut need = [0u32; 3];
        for (_, e) in &self.entries {
            if let Entry::Site(s) = e {
                if s.state <= 2 {
                    if let Some(info) = super::info(g, tribe, s.btype) {
                        need[0] += info.boards.max(0) as u32;
                        need[1] += info.stone.max(0) as u32;
                        need[2] += info.gold.max(0) as u32;
                    }
                }
            }
        }
        for bl in pa.census.buildings.iter().filter(|x| !x.built) {
            if let Some(site) = g.entities.building(bl.id).and_then(|x| x.site.as_ref()) {
                for k in 0..3 {
                    let in_pile = g
                        .entities
                        .pile(site.piles[k])
                        .map_or(0, |p| p.amount as u32);
                    need[k] +=
                        (site.cost[k] as u32).saturating_sub(site.consumed[k] as u32 + in_pile);
                }
            }
        }
        need
    }

    /// Building manager.
    fn building_manager(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) {
        let others_wait = self.order_tools(g, player, pa);
        Self::call_hands(g, player, pa, others_wait);
        self.raise_alarm(g, player, pa);
        if pa.sturdy(g) {
            self.feed_mines(g, player, pa);
            self.want_buildings(g, player, pa);
            self.clear_wood(g, player, pa);
            let skill = pa.skill();
            if !g.tweaks.keeps_towers && skill.tears_down > 0 {
                self.tear_down(g, player, pa);
            }
            if skill.pioneers > 0 {
                let most = self.pioneers_wanted(g, pa);
                self.pioneers(g, player, pa, most);
            }
            if skill.geologists > 0 {
                self.geologists(g, player, pa, skill.geologists as u32);
            }
        }
    }

    /// Without boards or stones, and nobody to make them, the first building that does comes before everything else.
    fn raise_alarm(&mut self, g: &Desk, player: u8, pa: &PlayerAi) {
        if self.alert != 0 && self.alert_site != 0 {
            let goes_on = |(k, e): &(u32, Entry)| *k == self.alert_site && matches!(e, Entry::Site(s) if s.state != 7);
            if self.entries.iter().any(goes_on) {
                return;
            }
            self.alert = 0;
            self.alert_site = 0;
        }
        let now = g.tick;
        self.alert_blocked.retain(|b| b.1 > now);
        let mut alert = self.lacks_maker(g, player, pa);
        // (nor is there any use in waiting for one that has no place)
        if self.alert_blocked.iter().any(|b| b.0 == alert) || pa.sturdy(g) && self.count_all(pa, alert) == 0 && self.no_place.iter().any(|n| n.0 == alert) {
            alert = 0;
        }
        if alert != self.alert {
            self.alert = alert;
            self.alert_site = 0;
            self.alert_since = now;
        }
        if alert == 0 {
            return;
        }
        // no site of the alert type can be found: suspend the alert
        if now > self.alert_since + 2000 && self.planned(alert) == 0 && !pa.census.buildings.iter().any(|x| x.btype == alert) {
            self.alert_blocked.push((alert, now + 6000));
            self.alert = 0;
            self.alert_site = 0;
        } else if self.alert_site == 0 {
            // the first placed site of that type
            let placed = |e: &Entry| matches!(e, Entry::Site(s) if s.btype == alert && s.state >= 4);
            self.alert_site = self.entries.iter().find(|(_, e)| placed(e)).map_or(0, |x| x.0);
        }
    }

    /// Who would make the boards or the stones its sites wait for, if nobody does (0: it lacks nobody).
    fn lacks_maker(&self, g: &Game, player: u8, pa: &PlayerAi) -> u16 {
        let need = self.material_needs(g, player, pa);
        let census = &pa.census;
        let boards = census.stock(good::BOARD);
        if need[0] > boards {
            return match need[0] - boards > census.stock(good::LOG) && census.built(b::WOODCUTTER) == 0 {
                true => b::WOODCUTTER,
                false if census.built(b::SAWMILL) == 0 => b::SAWMILL,
                false => 0,
            };
        }
        if need[1] <= census.stock(good::STONE) || census.built(b::STONECUTTER) > 0 {
            return 0;
        }
        // (a mine brings stones, too, and where there are hardly any rocks left only that)
        match census.built(b::STONEMINE) {
            0 if pa.sturdy(g) && self.in_ground(g, player, super::needs::ROCKS) < super::needs::LITTLE => b::STONEMINE,
            1.. if pa.sturdy(g) => 0,
            _ => b::STONECUTTER,
        }
    }

    /// Permission for a site to be put down (planned) or to go on (put down). `key` = the site
    /// event.
    fn permission(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &PlayerAi,
        s: &SiteEv,
        key: u32,
    ) -> bool {
        let sturdy = pa.sturdy(g);
        if s.btype == b::SMALLTOWER && (sturdy || self.alert != 0) {
            return true;
        }
        if self.alert != 0 {
            // (whoever lacks nothing of what is so scarce takes nothing away)
            return s.btype == self.alert && (self.alert_site == 0 || self.alert_site == key) || sturdy && s.state >= 4 && self.is_no_burden(g, s.id);
        }
        // what a sturdy one has begun it brings to an end: each stop costs the ways of all who were
        // about to bring something
        let begun = sturdy && s.state >= 4;
        if s.state >= 4 {
            if pa
                .census
                .buildings
                .iter()
                .any(|x| x.id == s.id && x.progress > 1)
            {
                return true;
            }
        } else {
            let few = pa.census.sites() < super::steer::most_sites_for(g, player, pa, s.btype) || sturdy && Self::is_urgent(g, player, pa, s.btype);
            // All parts of a chain are put down at once, and those whose turn has not come rest:
            // what they need themselves can be planned in the meantime. A sturdy computer player
            // has only a few sites and puts down what it can go on with.
            if !few || !sturdy {
                return few;
            }
        }
        if let Some(t) = prod(s.btype).map(|p| p.tool).filter(|&t| t != 0) {
            let nobody = if sturdy { self.hands_left(g, player, pa, s.btype) <= 0 } else { pa.census.stock(t) == 0 && !Self::has_trained(g, player, pa, s.btype) };
            if nobody {
                let toolsmith = pa.census.built(b::TOOLSMITH) > 0;
                let first = self.is_poor(g, player, pa) || t != gd::PICKAXE && self.lacks_a_pickaxe(g, player, pa);
                if toolsmith && !first && g.players[player as usize - 1].tool_orders[t as usize] == 0 {
                    g.ai_cmd(player, Command::SetToolOrder { player, good: t, count: 1 });
                }
                if !begun && (sturdy || !toolsmith) {
                    return false;
                }
            }
        }
        begun || Self::is_wanted(pa, s.btype) || Self::prerequisite(g, pa, s.btype) || self.is_for_the_poor(g, player, pa, s.btype) || s.btype == crate::ids::building::STORAGEAREA
    }

    /// People manager.
    #[allow(clippy::too_many_arguments)]
    fn people(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        key: u32,
        pending: &mut Option<u32>,
        exp: &mut u32,
        emptying: &mut bool,
    ) {
        use crate::ids::settler::{BUILDER, CARRIER, DIGGER};
        let c = &pa.census;
        let need_c = c.stock(good::BOW) as i32
            + c.stock(good::SWORD) as i32
            + 10 * (c.count(b::WOODCUTTER) + c.count(b::STONECUTTER) + c.count(b::COALMINE)) as i32
            + 20;
        let n = ((need_c - 20) / 6 + 5).clamp(5, 15);
        let carriers = c.settlers(CARRIER) as i32;
        let working =
            (c.built(b::COALMINE) + c.built(b::STONECUTTER) + c.built(b::WOODCUTTER)) as i32;
        let min = (7 * working + 10).min(carriers - 10).clamp(5, pa.skill_if_sturdy(g).reserve.max(5) as i32) as u16;
        if g.players[player as usize - 1].min_carriers != min {
            g.ai_cmd(player, Command::SetMinCarriers { player, count: min });
        }
        if *exp != 0 {
            if let Some(i) = self.exp_results.iter().position(|r| r.0 == key) {
                self.exp_results.remove(i);
                *exp = 0;
            }
        }
        if let Some(id) = *pending {
            let Some(ok) = self.take_result(id) else {
                return;
            };
            *pending = None;
            *emptying = ok && !pa.sturdy(g);
            if !ok && !self.expansion_running() {
                self.start_expansion(-3, key);
                *exp = key;
            }
            return;
        }
        // how many it still needs shows when all who live in the new house have come out
        if *emptying {
            let full = |x: &super::Bld| {
                !x.built || g.entities.building(x.id).is_some_and(|h| h.to_release > 0)
            };
            let homes = |t: u16| (40..=b::RES_BIG).contains(&t);
            if self.planned(b::RES_MEDIUM) + self.planned(b::RES_BIG) > 0
                || pa.census.buildings.iter().any(|x| homes(x.btype) && full(x))
            {
                return;
            }
            *emptying = false;
        }
        let c = &pa.census;
        let missing =
            (n - c.settlers(DIGGER) as i32).max(0) + (n - c.settlers(BUILDER) as i32).max(0);
        // a residence plan or site still under construction
        let planning = HOMES.iter().any(|t| self.planned(*t) > 0)
            || c.buildings
                .iter()
                .any(|x| !x.built && (40..=42).contains(&x.btype));
        if pa.sturdy(g) {
            return self.homes(g, player, pa, pending);
        }
        let more = carriers < need_c + missing.min(10);
        if more && !planning {
            let at = Self::mean_pos(pa, b::SAWMILL)
                .or_else(|| Self::mean_pos(pa, b::SMALLTOWER))
                .unwrap_or(pa.base);
            let big = (c.count(b::SAWMILL) >= 2 && c.count(b::STONECUTTER) >= 2)
                || c.count(b::RES_MEDIUM) > 2;
            let btype = if big { b::RES_BIG } else { b::RES_MEDIUM };
            *pending = Some(self.request(Goal::Near { btype, at }));
            return;
        }
        // demolish surplus residences
        let tribe = g.tribe_of(player);
        let capa = |t: u16| super::info(g, tribe, t).map_or(0, |i| i32::from(g.residents(player, &i)));
        let space: i32 = c
            .buildings
            .iter()
            .filter(|x| x.built && (40..=42).contains(&x.btype))
            .map(|x| capa(x.btype))
            .sum();
        for t in [b::RES_BIG, b::RES_MEDIUM] {
            let cap = capa(t);
            if cap > 0 && space - (need_c + 50) > cap {
                if let Some(x) = c.buildings.iter().find(|x| x.built && x.btype == t) {
                    g.ai_cmd(player, Command::Demolish { id: x.id });
                    return;
                }
            }
        }
    }

    /// Own squares of the eco-sector (owner count > 0).
    pub(super) fn own_squares(&self, g: &Game, player: u8) -> Vec<(i32, i32)> {
        let n = g.ai.res.w;
        let mut v = Vec::new();
        for sy in 0..g.ai.res.h {
            for sx in 0..n {
                if g.ai.res.sq[(sy * n + sx) as usize].owned_by(player) > 0 {
                    v.push((sx, sy));
                }
            }
        }
        v
    }
}

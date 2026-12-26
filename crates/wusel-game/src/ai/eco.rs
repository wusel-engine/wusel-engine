//! Economic AI for Romans, Vikings, Maya and Trojans: a round-robin
//! schedule of managers, controllers and site events, and a planner that
//! turns "produce good G" / "build T near P" into reserved building sites
//! (site search spread over many ticks).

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

/// Building types used by the economic AI.
pub mod b {
    pub const WOODCUTTER: u16 = 1;
    pub const FORESTER: u16 = 2;
    pub const SAWMILL: u16 = 3;
    pub const STONECUTTER: u16 = 4;
    pub const WATERWORKS: u16 = 5;
    pub const FISHER: u16 = 6;
    pub const HUNTER: u16 = 7;
    pub const SLAUGHTER: u16 = 8;
    pub const MILL: u16 = 9;
    pub const BAKERY: u16 = 10;
    pub const GRAINFARM: u16 = 11;
    pub const RANCH: u16 = 12;
    pub const STONEMINE: u16 = 14;
    pub const IRONMINE: u16 = 15;
    pub const GOLDMINE: u16 = 16;
    pub const COALMINE: u16 = 17;
    pub const SULFURMINE: u16 = 18;
    pub const SMELTGOLD: u16 = 19;
    pub const SMELTIRON: u16 = 20;
    pub const TOOLSMITH: u16 = 21;
    pub const WEAPONSMITH: u16 = 22;
    pub const BARRACKS: u16 = 24;
    pub const CHARCOAL: u16 = 25;
    pub const AMMOMAKER: u16 = 28;
    pub const VINEYARD: u16 = 35;
    pub const AGAVEFARM: u16 = 36;
    pub const TEQUILA: u16 = 37;
    pub const BEEKEEPER: u16 = 38;
    pub const MEAD: u16 = 39;
    pub const RES_MEDIUM: u16 = 41;
    pub const RES_BIG: u16 = 42;
    pub const SMALLTEMPLE: u16 = 43;
    pub const BIGTEMPLE: u16 = 44;
    pub const SMALLTOWER: u16 = 46;
    pub const BIGTOWER: u16 = 47;
    pub const OILMAKER: u16 = 81;
    pub const BREWERY: u16 = crate::ids::building::BREWERY;
    pub const RICEFARM: u16 = crate::ids::building::RICEFARM;
    pub const DISTILLERY: u16 = crate::ids::building::DISTILLERY;
    pub const SUNFLOWERFARM: u16 = 82;
}

/// Goods not in `ids::good`.
mod gd {
    pub const AGAVE: u8 = 1;
    pub const GOAT: u8 = 13;
    pub const GOLDORE: u8 = 15;
    pub const HONEY: u8 = 19;
    pub const IRONORE: u8 = 21;
    pub const MEAD: u8 = 23;
    pub const PICKAXE: u8 = 25;
    pub const PIG: u8 = 26;
    pub const ROD: u8 = 27;
    pub const SAW: u8 = 28;
    pub const SCYTHE: u8 = 29;
    pub const SHEEP: u8 = 30;
    pub const SULFUR: u8 = 33;
    pub const TEQUILA: u8 = 35;
    pub const WINE: u8 = 37;
    pub const GOOSE: u8 = 39;
    pub const OIL: u8 = 41;
    pub const SUNFLOWER: u8 = 42;
    pub const FLOUR: u8 = 12;
    /// Placeholder: the tribe's animal (resolved by `animal`).
    pub const ANIMAL: u8 = 255;
}

/// The tribe's slaughter animal (note ¹).
fn animal(tribe: u8) -> u8 {
    match tribe {
        1 => gd::PIG,
        2 => gd::GOAT,
        4 => gd::GOOSE,
        // (all of the third game keep pigs)
        _ if crate::folk::get(tribe).is_some() => gd::PIG,
        _ => gd::SHEEP,
    }
}

/// Production data.
#[derive(Clone, Copy)]
pub struct Prod {
    pub btype: u16,
    pub max_dist: i32,
    pub min_wl: i32,
    pub inputs: [u8; 2],
    pub output: u8,
    pub tool: u8,
    /// Resource code, `NONE` = none.
    pub res: i32,
    pub cap: i32,
}

const NONE: i32 = i32::MIN;

const fn p(
    btype: u16,
    max_dist: i32,
    min_wl: i32,
    inputs: [u8; 2],
    output: u8,
    tool: u8,
    res: i32,
    cap: i32,
) -> Prod {
    Prod {
        btype,
        max_dist,
        min_wl,
        inputs,
        output,
        tool,
        res,
        cap,
    }
}

const PROD: &[Prod] = &[
    p(b::WOODCUTTER, 70, 20, [0, 0], good::LOG, good::AXE, 112, 22),
    p(b::FORESTER, 20, 5, [0, 0], 0, 0, NONE, 50),
    p(
        b::SAWMILL,
        70,
        0,
        [good::LOG, 0],
        good::BOARD,
        gd::SAW,
        NONE,
        51,
    ),
    p(
        b::STONECUTTER,
        40,
        0,
        [0, 0],
        good::STONE,
        gd::PICKAXE,
        96,
        20,
    ),
    p(b::WATERWORKS, 200, 0, [0, 0], good::WATER, 0, NONE, 83),
    p(b::FISHER, 20, 0, [0, 0], good::FISH, gd::ROD, 0, 42),
    p(b::HUNTER, 20, 10, [0, 0], good::MEAT, good::BOW, 112, 40),
    p(
        b::SLAUGHTER,
        140,
        0,
        [gd::ANIMAL, 0],
        good::MEAT,
        good::AXE,
        NONE,
        91,
    ),
    p(b::MILL, 40, 0, [good::GRAIN, 0], gd::FLOUR, 0, NONE, 111),
    p(
        b::BAKERY,
        140,
        0,
        [gd::FLOUR, good::WATER],
        good::BREAD,
        0,
        NONE,
        30,
    ),
    p(b::GRAINFARM, 40, 0, [0, 0], good::GRAIN, gd::SCYTHE, -3, 25),
    p(
        b::RANCH,
        40,
        0,
        [good::GRAIN, good::WATER],
        gd::ANIMAL,
        0,
        NONE,
        40,
    ),
    p(
        b::STONEMINE,
        80,
        0,
        [0, 0],
        good::STONE,
        gd::PICKAXE,
        80,
        50,
    ),
    p(
        b::IRONMINE,
        200,
        0,
        [0, 0],
        gd::IRONORE,
        gd::PICKAXE,
        32,
        59,
    ),
    p(
        b::GOLDMINE,
        200,
        0,
        [0, 0],
        gd::GOLDORE,
        gd::PICKAXE,
        48,
        71,
    ),
    p(b::COALMINE, 200, 0, [0, 0], good::COAL, gd::PICKAXE, 16, 77),
    p(
        b::SULFURMINE,
        20,
        0,
        [0, 0],
        gd::SULFUR,
        gd::PICKAXE,
        64,
        67,
    ),
    p(
        b::SMELTGOLD,
        200,
        0,
        [gd::GOLDORE, good::COAL],
        good::GOLDBAR,
        0,
        NONE,
        43,
    ),
    p(
        b::SMELTIRON,
        60,
        0,
        [good::COAL, gd::IRONORE],
        good::IRONBAR,
        0,
        NONE,
        48,
    ),
    p(
        b::TOOLSMITH,
        80,
        0,
        [good::COAL, gd::IRONORE],
        0,
        good::HAMMER,
        NONE,
        50,
    ),
    p(
        b::WEAPONSMITH,
        200,
        0,
        [good::IRONBAR, good::COAL],
        good::SWORD,
        good::HAMMER,
        NONE,
        37,
    ),
    p(b::BARRACKS, 20, 0, [0, 0], 0, 0, NONE, 500),
    p(b::CHARCOAL, 20, 0, [good::LOG, 0], good::COAL, 0, NONE, 500),
    p(b::AMMOMAKER, 20, 0, [0, 0], 0, 0, NONE, 500),
    p(b::VINEYARD, 20, 0, [0, 0], gd::WINE, 0, -2, 17),
    p(b::AGAVEFARM, 70, 0, [0, 0], gd::AGAVE, 0, -6, 500),
    p(
        b::TEQUILA,
        70,
        0,
        [gd::AGAVE, good::WATER],
        gd::TEQUILA,
        0,
        NONE,
        500,
    ),
    p(b::BEEKEEPER, 70, 0, [0, 0], gd::HONEY, 0, -4, 500),
    p(
        b::MEAD,
        70,
        0,
        [gd::HONEY, good::WATER],
        gd::MEAD,
        0,
        NONE,
        500,
    ),
    p(b::SUNFLOWERFARM, 70, 0, [0, 0], gd::SUNFLOWER, 0, -4, 500),
    p(
        b::OILMAKER,
        70,
        0,
        [gd::SUNFLOWER, 0],
        gd::OIL,
        0,
        NONE,
        500,
    ),
    p(b::BREWERY, 70, 0, [good::GRAIN, good::WATER], good::BEER, 0, NONE, 500),
    p(b::RICEFARM, 70, 0, [0, 0], good::RICE, 0, -4, 500),
    p(b::DISTILLERY, 70, 0, [good::RICE, good::COAL], good::LIQUOR, 0, NONE, 500),
    p(40, 20, 0, [0, 0], 0, 0, NONE, 500),
    p(b::RES_MEDIUM, 20, 0, [0, 0], 0, 0, NONE, 500),
    p(b::RES_BIG, 20, 0, [0, 0], 0, 0, NONE, 500),
    p(b::SMALLTEMPLE, 200, 0, [0, 0], 0, 0, NONE, 500),
    p(b::BIGTEMPLE, 200, 0, [0, 0], 0, 0, NONE, 500),
];

pub fn prod(btype: u16) -> Option<&'static Prod> {
    PROD.iter().find(|p| p.btype == btype)
}

/// The tribe's drink and its producer.
pub(super) fn drink(tribe: u8) -> (u8, u16) {
    if let Some(f) = crate::folk::get(tribe) {
        return (f.drink, f.brewing[f.brewing.len() - 1]);
    }
    match tribe {
        1 => (gd::MEAD, b::MEAD),
        2 => (gd::TEQUILA, b::TEQUILA),
        4 => (gd::OIL, b::OILMAKER),
        _ => (gd::WINE, b::VINEYARD),
    }
}

/// Production chain of a good, raw-material end first.
pub(super) fn chain(good_: u8, tribe: u8) -> Vec<u16> {
    match good_ {
        good::BOARD => vec![b::WOODCUTTER, b::SAWMILL],
        good::STONE => vec![b::STONECUTTER],
        good::SWORD => vec![b::COALMINE, b::SMELTIRON, b::WEAPONSMITH],
        good::IRONBAR => vec![b::COALMINE, b::SMELTIRON],
        good::GOLDBAR => vec![b::GOLDMINE, b::SMELTGOLD],
        good::FISH => vec![b::FISHER],
        good::BREAD => vec![b::GRAINFARM, b::MILL, b::BAKERY],
        good::MEAT => vec![b::GRAINFARM, b::RANCH, b::SLAUGHTER],
        good::LOG => vec![b::WOODCUTTER],
        gd::TEQUILA if tribe == 2 => vec![b::AGAVEFARM, b::TEQUILA],
        gd::WINE if tribe == 0 => vec![b::VINEYARD],
        gd::MEAD if tribe == 1 => vec![b::BEEKEEPER, b::MEAD],
        gd::OIL if tribe == 4 => vec![b::SUNFLOWERFARM, b::OILMAKER],
        _ => crate::folk::get(tribe).filter(|f| f.drink == good_).map_or_else(Vec::new, |f| f.brewing.clone()),
    }
}

/// Building type planned to produce a good (capacity trees).
fn producer(good_: u8, tribe: u8) -> Option<u16> {
    Some(match good_ {
        good::LOG => b::WOODCUTTER,
        good::BOARD => b::SAWMILL,
        good::STONE => b::STONECUTTER,
        good::COAL => b::COALMINE,
        gd::IRONORE => b::IRONMINE,
        gd::GOLDORE => b::GOLDMINE,
        good::IRONBAR => b::SMELTIRON,
        good::GOLDBAR => b::SMELTGOLD,
        good::SWORD => b::WEAPONSMITH,
        good::FISH => b::FISHER,
        good::MEAT => b::SLAUGHTER,
        gd::FLOUR => b::MILL,
        good::GRAIN => b::GRAINFARM,
        good::BREAD => b::BAKERY,
        good::WATER => b::WATERWORKS,
        gd::WINE => b::VINEYARD,
        gd::AGAVE => b::AGAVEFARM,
        gd::TEQUILA => b::TEQUILA,
        gd::HONEY => b::BEEKEEPER,
        gd::MEAD => b::MEAD,
        gd::SUNFLOWER => b::SUNFLOWERFARM,
        gd::OIL => b::OILMAKER,
        gd::SULFUR => b::SULFURMINE,
        good::BEER => b::BREWERY,
        good::RICE => b::RICEFARM,
        good::LIQUOR => b::DISTILLERY,
        x if x == animal(tribe) => b::RANCH,
        _ => return None,
    })
}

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

const JOB_CHAIN: u8 = 0;
const JOB_NEAR: u8 = 1;
const JOB_TOWER: u8 = 2;
/// The weakest link of a good: one step for every group of buildings that makes it, one site.
const JOB_WEAKEST: u8 = 3;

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
    /// Dry land for each player, in thousand cells; 0: not measured yet (`plan.rs`).
    pub(super) room: u16,
}

/// Fields a tower has to bring to be worth its material, and every which one is counted.
const NEW_LAND: usize = 150;
const NEW_LAND_STEP: usize = 7;

const SQUARES_PER_TICK: u32 = 4;
/// Squares around where it would like a mine in which a sturdy computer player looks for the best
/// place; further away than so many fields every one of them counts against it.
const MINE_REACH: i32 = 10;
const MINE_NEAR: i32 = 40;

/// Sites for which it wants builders and diggers, two and one and a half for each.
const MOST_MANNED: usize = 25;
/// By then a sturdy computer player digs for coal and iron, however few stones it gets.
const LATE: u32 = 9000;

/// With so many logs in stock nobody has to plant more trees than there are.
pub(super) const MUCH_WOOD: u32 = 60;
/// With fewer diggers or builders than this nothing gets built.
const FEW_HANDS: i32 = 5;

/// Houses for people, the smallest first.
pub(super) const HOMES: [u16; 3] = [40, b::RES_MEDIUM, b::RES_BIG];

/// Rounds before a manager of resources asks for a single building (hunter's hut, stone mine,
/// charcoal maker), again and at the start.
const SINGLE_BUILDINGS: u32 = 200;

fn bbox_of(g: &Game, tribe: u8, btype: u16) -> (i32, i32, i32, i32) {
    let Some(info) = super::info(g, tribe, btype) else {
        return (-3, -3, 3, 3);
    };
    let mut bb = (0, 0, 0, 0);
    for (dx, dy) in info.footprint.cells(info.hotspot) {
        bb.0 = bb.0.min(dx);
        bb.1 = bb.1.min(dy);
        bb.2 = bb.2.max(dx);
        bb.3 = bb.3.max(dy);
    }
    bb
}

fn boxes_overlap(a: Pos, ab: (i32, i32, i32, i32), c: Pos, cb: (i32, i32, i32, i32)) -> bool {
    a.x + ab.0 <= c.x + cb.2 + 1
        && c.x + cb.0 <= a.x + ab.2 + 1
        && a.y + ab.1 <= c.y + cb.3 + 1
        && c.y + cb.1 <= a.y + ab.3 + 1
}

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

/// Resource buildings value sites by resources.
fn is_resource_building(t: u16) -> bool {
    matches!(
        t,
        b::WOODCUTTER
            | b::STONECUTTER
            | b::FISHER
            | b::HUNTER
            | b::GRAINFARM
            | b::VINEYARD
            | b::AGAVEFARM
            | b::BEEKEEPER
            | b::SUNFLOWERFARM
            | b::RICEFARM
    ) || is_mine(t)
}

fn is_processing(t: u16) -> bool {
    matches!(
        t,
        b::FORESTER
            | b::SAWMILL
            | b::SLAUGHTER
            | b::MILL
            | b::BAKERY
            | b::RANCH
            | b::SMELTGOLD
            | b::SMELTIRON
            | b::TOOLSMITH
            | b::WEAPONSMITH
            | b::CHARCOAL
            | b::TEQUILA
            | b::MEAD
            | b::OILMAKER
            | b::BREWERY
            | b::DISTILLERY
            | b::SMALLTEMPLE
    )
}

/// Does the ground class of a cell allow normal buildings of the tribe
/// (/ check_build)?
fn tribe_ground(tribe: u8, class: u8) -> bool {
    crate::folk::builds_on(tribe, class)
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
fn mean(v: &[Pos]) -> Option<Pos> {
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
            room: 0,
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
    fn looked_for(&self, btype: u16) -> bool {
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
            None => (u64::from(g.tick) * pa.skill_if_sturdy(g).pace as u64 / 100) as u32,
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
            v = self.grown(g, pa, tribe, good_, t, v);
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
        if code == 80 && pa.sturdy(g) {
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
        match t {
            b::WATERWORKS => w(b::MILL) || w(b::RANCH),
            b::SLAUGHTER => pg(b::RANCH, 10) && w(b::WEAPONSMITH),
            b::MILL | b::RANCH => w(b::GRAINFARM),
            b::BAKERY => pg(b::MILL, 5) && w(b::WEAPONSMITH),
            // (its first soldiers shall be good ones)
            b::GOLDMINE => w(b::BARRACKS) || w(b::SMELTIRON) && Self::gold_first(g, pa),
            b::SMELTGOLD => pg(b::GOLDMINE, 15),
            b::SMELTIRON => w(b::COALMINE) && w(b::IRONMINE),
            b::TOOLSMITH => pg(b::SMELTIRON, 15),
            b::WEAPONSMITH => w(b::SMELTIRON),
            b::BARRACKS => w(b::WEAPONSMITH),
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
        let tribe = g.tribe_of(player);
        let census = &pa.census;
        // tools for upcoming workers
        let tools = [
            good::AXE,
            good::HAMMER,
            gd::PICKAXE,
            good::SHOVEL,
            gd::SAW,
            gd::SCYTHE,
            gd::ROD,
            good::BOW,
        ];
        let mut tool_need = [0u32; 8];
        for (_, e) in &self.entries {
            if let Entry::Site(s) = e {
                if let Some(t) = prod(s.btype).map(|p| p.tool) {
                    if let Some(k) = tools.iter().position(|&x| x == t) {
                        tool_need[k] += 1;
                    }
                }
            }
        }
        // (a house that was ready before there was a toolsmith stands empty until somebody thinks of it)
        if pa.sturdy(g) {
            for t in Self::empty_houses(g, pa).filter_map(|x| prod(x.btype)).map(|p| p.tool) {
                if let Some(k) = tools.iter().position(|&x| x == t) {
                    tool_need[k] += 1;
                }
            }
        }
        // (all tools are made in turn: as long as a mine waits for its pickaxe nobody else gets one
        // he can do without)
        let mine_waits = pa.sturdy(g) && tool_need[2] > census.stock(gd::PICKAXE);
        let toolsmith_working = census.built(b::TOOLSMITH) > 0;
        let toolsmith_known = self.count_all(pa, b::TOOLSMITH) > 0;
        let iron_smelter = self.count_all(pa, b::SMELTIRON) > 0;
        if toolsmith_known || !iron_smelter {
            if toolsmith_working {
                let orders = g.players[player as usize - 1].tool_orders.clone();
                for (k, &t) in tools.iter().enumerate() {
                    let short = tool_need[k].saturating_sub(census.stock(t)).min(99) as u8;
                    let cur = orders.get(t as usize).copied().unwrap_or(0);
                    let can_wait = mine_waits && matches!(t, good::HAMMER | good::SHOVEL);
                    if short > cur || can_wait && short < cur {
                        g.ai_cmd(
                            player,
                            Command::SetToolOrder {
                                player,
                                good: t,
                                count: short,
                            },
                        );
                    }
                }
            }
        } else if !self.requests.iter().any(|r| {
            matches!(
                r.goal,
                Goal::Near {
                    btype: b::TOOLSMITH,
                    ..
                }
            )
        }) {
            let at = Self::mean_pos(pa, b::SMELTIRON).unwrap_or(pa.base);
            self.request(Goal::Near {
                btype: b::TOOLSMITH,
                at,
            });
        }
        // diggers and builders
        let d = census.settlers(crate::ids::settler::DIGGER) as i32;
        let bl = census.settlers(crate::ids::settler::BUILDER) as i32;
        // (a grown one with many sites wants more hands for them)
        let sites = if pa.sturdy(g) && !Self::few_people(g, player, pa) { census.sites().min(MOST_MANNED) as i32 } else { 0 };
        let skill = pa.skill_if_sturdy(g);
        let (all_d, all_b) = ((sites * 3 / 2).max(skill.diggers), (sites * 2).max(skill.builders));
        let (td, tb) = if toolsmith_working {
            let orders = g.players[player as usize - 1].tool_orders.clone();
            // (pioneers want shovels, too)
            let pioneers = (skill.pioneers - census.settlers(crate::specialists::PIONEER) as i32).max(0);
            // (the original's count those they have twice, and never get more than half of what they want)
            let have = if pa.sturdy(g) { 1 } else { 2 };
            let want_sh = ((all_d - have * d).max(0) + pioneers).clamp(0, 99) as u8;
            let want_ha = (all_b - have * bl).clamp(0, 99) as u8;
            if orders[good::SHOVEL as usize] < want_sh && (!mine_waits || d < FEW_HANDS) {
                g.ai_cmd(
                    player,
                    Command::SetToolOrder {
                        player,
                        good: good::SHOVEL,
                        count: want_sh,
                    },
                );
            }
            if orders[good::HAMMER as usize] < want_ha && (!mine_waits || bl < FEW_HANDS) {
                g.ai_cmd(
                    player,
                    Command::SetToolOrder {
                        player,
                        good: good::HAMMER,
                        count: want_ha,
                    },
                );
            }
            (all_d - d, all_b - bl)
        } else {
            (7, 7)
        };
        // (one that keeps going lets no tools lie about while it lacks people for them)
        let (td, tb) = if pa.sturdy(g) { (all_d, all_b) } else { (td, tb) };
        // (also those somebody is on the way to: he is no builder yet, either)
        let lying = |g: &Game, good: u8| -> i32 {
            let pile = |e: &crate::entity::Entity| match &e.kind {
                Kind::Pile(p) if e.alive && e.owner == player && p.good == good && super::Census::counts(p.role) => p.amount as i32,
                _ => 0,
            };
            g.entities.iter().map(pile).sum()
        };
        let want_d = g.players[player as usize - 1].want_diggers;
        if d < td && want_d <= 0 {
            let shovels = lying(g, good::SHOVEL);
            if shovels > 0 {
                g.ai_cmd(
                    player,
                    Command::WantSpecialists {
                        player,
                        stype: crate::ids::settler::DIGGER,
                        delta: shovels.min(5) as i16,
                    },
                );
            }
        }
        let want_b = g.players[player as usize - 1].want_builders;
        if bl < tb && want_b <= 0 {
            let hammers = lying(g, good::HAMMER);
            if hammers - 2 > 0 {
                g.ai_cmd(
                    player,
                    Command::WantSpecialists {
                        player,
                        stype: crate::ids::settler::BUILDER,
                        delta: (hammers - 2).min(5) as i16,
                    },
                );
            }
        }
        // alert levels
        if self.alert != 0 {
            let alive = self
                .entries
                .iter()
                .any(|(k, e)| *k == self.alert_site && matches!(e, Entry::Site(s) if s.state != 7));
            if self.alert_site != 0 && !alive {
                self.alert = 0;
                self.alert_site = 0;
            }
        }
        if self.alert == 0 || self.alert_site == 0 {
            let need = self.material_needs(g, player, pa);
            let census = &pa.census;
            let mut alert = 0;
            if need[0] > census.stock(good::BOARD) {
                let short = need[0] - census.stock(good::BOARD);
                if short > census.stock(good::LOG) && census.built(b::WOODCUTTER) == 0 {
                    alert = b::WOODCUTTER;
                } else if census.built(b::SAWMILL) == 0 {
                    alert = b::SAWMILL;
                }
            } else if need[1] > census.stock(good::STONE) && census.built(b::STONECUTTER) == 0 {
                alert = b::STONECUTTER;
                // (a mine brings stones, too, and where there are hardly any rocks left only that)
                if pa.sturdy(g) {
                    alert = match census.built(b::STONEMINE) {
                        0 if self.in_ground(g, player, super::needs::ROCKS) < super::needs::LITTLE => b::STONEMINE,
                        0 => b::STONECUTTER,
                        _ => 0,
                    };
                }
            }
            let now = g.tick;
            self.alert_blocked.retain(|b| b.1 > now);
            // (nor is there any use in waiting for one that has no place)
            if self.alert_blocked.iter().any(|b| b.0 == alert) || pa.sturdy(g) && self.count_all(pa, alert) == 0 && self.no_place.iter().any(|n| n.0 == alert) {
                alert = 0;
            }
            if alert != self.alert {
                self.alert = alert;
                self.alert_site = 0;
                self.alert_since = now;
            }
            // no site of the alert type can be found: suspend the alert
            if self.alert != 0
                && now > self.alert_since + 2000
                && self.planned(self.alert) == 0
                && !pa.census.buildings.iter().any(|x| x.btype == alert)
            {
                self.alert_blocked.push((alert, now + 6000));
                self.alert = 0;
                self.alert_site = 0;
            }
            if self.alert != 0 && self.alert_site == 0 {
                // the first placed site of that type
                self.alert_site = self
                    .entries
                    .iter()
                    .find(|(_, e)| matches!(e, Entry::Site(s) if s.btype == alert && s.state >= 4))
                    .map_or(0, |x| x.0);
            }
        }
        let _ = tribe;
        if pa.sturdy(g) {
            self.feed_mines(g, player, pa);
            self.want_buildings(g, player, pa);
            self.clear_wood(g, player, pa);
            let skill = pa.skill();
            if !g.tweaks.keeps_towers {
                self.tear_down(g, player, pa);
            }
            if skill.pioneers > 0 {
                // (the first shovels are the diggers')
                let most = if (pa.census.settlers(crate::ids::settler::DIGGER) as i32) < skill.diggers { 0 } else { skill.pioneers };
                self.pioneers(g, player, pa, most as u32);
            }
            if skill.geologists > 0 {
                self.geologists(g, player, pa, skill.geologists as u32);
            }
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
            let few = pa.census.sites() < super::steer::most_sites(g, pa) || sturdy && Self::is_urgent(g, player, pa, s.btype);
            // All parts of a chain are put down at once, and those whose turn has not come rest:
            // what they need themselves can be planned in the meantime. A sturdy computer player
            // has only a few sites and puts down what it can go on with.
            if !few || !sturdy {
                return few;
            }
        }
        if let Some(t) = prod(s.btype).map(|p| p.tool).filter(|&t| t != 0) {
            let nobody = if sturdy { Self::hands_left(g, player, pa, s.btype) <= 0 } else { pa.census.stock(t) == 0 && !Self::has_trained(g, player, pa, s.btype) };
            if nobody {
                let toolsmith = pa.census.built(b::TOOLSMITH) > 0;
                if toolsmith && g.players[player as usize - 1].tool_orders[t as usize] == 0 {
                    g.ai_cmd(player, Command::SetToolOrder { player, good: t, count: 1 });
                }
                if !begun && (sturdy || !toolsmith) {
                    return false;
                }
            }
        }
        begun || Self::is_wanted(pa, s.btype) || Self::prerequisite(g, pa, s.btype)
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
        let min = (7 * working + 10).min(carriers - 10).clamp(5, 80) as u16;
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
        let capa = |t: u16| super::info(g, tribe, t).map_or(0, |i| i.dummy.max(0));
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

    /// Expansion manager: after every tower that got its first soldier it goes for the next one
    /// towards the same raw material, and for the next raw material if there was no place.
    #[allow(clippy::too_many_arguments)]
    fn expansion_manager(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        key: u32,
        act: &mut u32,
        cycle: &mut u8,
        outcome: &mut u8,
        again: &mut bool,
    ) {
        let own = self.own_squares(g, player);
        let p = player as usize;
        self.border = own
            .iter()
            .copied()
            .filter(|&(sx, sy)| {
                let full =
                    g.ai.res
                        .get(sx, sy)
                        .is_some_and(|s| s.owned_by(p) as i32 == SQ * SQ);
                !full
                    || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                        g.ai.res
                            .get(sx + dx, sy + dy)
                            .is_none_or(|s| (s.owned_by(p) as i32) < SQ * SQ)
                    })
            })
            .collect();
        while let Some(i) = self.exp_results.iter().position(|r| r.0 == key) {
            *outcome = if self.exp_results.remove(i).1 { 2 } else { 1 };
        }
        let wait = pa.dial(dial::EXPAND).map_or(EXPAND_WAIT, |p| (EXPAND_WAIT / 100 * p as u32).max(20));
        if *outcome != 0 {
            let sturdy = pa.sturdy(g);
            let aims = if sturdy { self.aims(g, player, pa) } else { EXPAND_CODES.to_vec() };
            if *outcome == 1 {
                // no tower: at once for the next one
                *again = true;
                *cycle += 1;
                if usize::from(*cycle) >= aims.len() {
                    *cycle = 0;
                }
            } else if sturdy {
                // (it lacks something else now)
                *cycle = 0;
            }
            if *again && *act > wait / 50 && !self.expansion_running() {
                self.start_expansion(aims[usize::from(*cycle) % aims.len()], key);
                *outcome = 0;
                *act = 0;
                *again = false;
            }
        } else if *act > wait - 10 {
            *outcome = 1;
            *act = 0;
            *cycle += 1;
        }
        *act = act.saturating_add(1);
    }

    /// Expansion event; returns (yielded, dead).
    fn expand_event(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        x: &mut ExpEv,
    ) -> (bool, bool) {
        if let Some(id) = x.pending {
            let Some(ok) = self.take_result(id) else {
                return (true, false);
            };
            x.pending = None;
            if !ok {
                let target = x.aim;
                if x.next_best() {
                    return (false, false);
                }
                if let Some((sx, sy)) = target.filter(|_| pa.sturdy(g) && !x.anywhere) {
                    // nowhere towards these: then anywhere at the border
                    x.anywhere = true;
                    x.pending = Some(self.request(Goal::Tower { target: sq_center(sx, sy), squares: self.border.clone(), anywhere: true }));
                    return (false, false);
                }
            }
            if x.requester != 0 {
                self.exp_results.push((x.requester, ok));
            }
            return (false, true);
        }
        if !x.computed {
            x.computed = true;
            x.conc = self.concentrations(g, player, pa, x.code);
            if x.conc.is_empty() {
                // (the expansion manager isn't told: it waits and gives up)
                let manager = self.entries.iter().any(|(k, e)| *k == x.requester && matches!(e, Entry::Expansion { .. }));
                if x.requester != 0 && (!manager || pa.sturdy(g)) {
                    self.exp_results.push((x.requester, false));
                }
                return (false, true);
            }
            // (it asks for the tower at its next turn, after those who asked meanwhile)
            return (false, false);
        }
        if self.border.is_empty() {
            return (false, false);
        }
        if !pa.sturdy(g) {
            if self.tower_site() {
                return (true, false);
            }
            // The five richest places, a little less for every square in between; then a tower at
            // the border towards the one it is nearest to.
            let border = |s: (i32, i32)| self.border.iter().map(|&b| (hex_dist(b.0 - s.0, b.1 - s.1), b)).min_by_key(|x| x.0);
            let mut best: Vec<((i32, i32), u32, (i32, i32))> = match x.code {
                NEAR_BORDER => x.conc.iter().map(|&(s, amount)| (s, amount, s)).collect(),
                _ => x.conc.iter().filter_map(|&(s, amount)| border(s).filter(|b| b.0 <= 40).map(|(d, from)| (s, amount + 1000 - 3 * d as u32, from))).collect(),
            };
            best.sort_by_key(|&(s, value, _)| (std::cmp::Reverse(value), s));
            best.truncate(5);
            x.conc.retain(|c| best.iter().any(|b| b.0 == c.0));
            let Some(&(to, _, from)) = best.iter().min_by_key(|b| sq_center(b.2.0, b.2.1).dist(sq_center(b.0.0, b.0.1))) else {
                // (nothing within reach: it stays, and nobody else starts one before a tower gets
                // its first soldier)
                return (false, false);
            };
            x.aim = Some(to);
            x.pending = Some(self.request(Goal::Tower { target: sq_center(to.0, to.1), squares: vec![from], anywhere: false }));
            return (false, false);
        }
        // the 5 best by amount + 1000 − 3·d, d ≤ radius + 40
        let mut best: Vec<(i64, (i32, i32), (i32, i32))> = Vec::new();
        for &(s, amount) in &x.conc {
            let c = sq_center(s.0, s.1);
            let (d, bsq) = self
                .border
                .iter()
                .map(|&bs| (sq_center(bs.0, bs.1).dist(c), bs))
                .min()
                .unwrap();
            if d <= x.radius + 40 {
                best.push((amount as i64 + 1000 - 3 * d as i64, s, bsq));
            }
        }
        best.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        best.truncate(5);
        if best.is_empty() {
            x.radius += 50;
            if x.radius > g.world.w + g.world.h {
                if x.requester != 0 {
                    self.exp_results.push((x.requester, false));
                }
                return (false, true);
            }
            return (false, false);
        }
        if self.enough_begun(pa) || self.enough_towers(pa) {
            return (true, false);
        }
        // these five it tries, and no others
        x.conc.retain(|c| best.iter().any(|b| b.1 == c.0));
        let (_, s, _) = best[0];
        let target = sq_center(s.0, s.1);
        x.aim = Some(s);
        // border squares nearest to the target
        let mut bs: Vec<(i32, (i32, i32))> = self
            .border
            .iter()
            .map(|&q| (sq_center(q.0, q.1).dist(target), q))
            .collect();
        bs.sort();
        bs.truncate(3);
        let squares = bs.into_iter().map(|x| x.1).collect();
        x.pending = Some(self.request(Goal::Tower { target, squares, anywhere: false }));
        (false, false)
    }

    /// The squares next to the border with the most stones, coal, iron and gold around: what the
    /// original game takes for a tower that shall just bring more land. It adds up the squares
    /// around one of the border without starting again for the next of them, so that the last ones
    /// win.
    fn near_border(&self, g: &Game, player: u8) -> Vec<((i32, i32), u32)> {
        let mut v: Vec<((i32, i32), u32)> = Vec::new();
        for &(bx, by) in &self.border {
            let mut sum = 0;
            for x in bx - 2..bx + 2 {
                for y in by - 2..by + 2 {
                    let c = sq_center(x, y);
                    if !g.world.inside(c) || g.world.owner[g.world.idx(c)] == player && g.eco_of(c) == self.eco {
                        continue;
                    }
                    sum += [16, 48, 32, 96, 80].iter().map(|&code| sq_amount(g, x, y, code)).sum::<u32>();
                    sum += 20 * u32::from(g.ai.res.get(x, y).is_some_and(|q| q.ground[6] > 0));
                    match v.iter_mut().find(|e| e.0 == (x, y)) {
                        Some(e) => e.1 = e.1.max(sum),
                        None => v.push(((x, y), sum)),
                    }
                }
            }
        }
        v
    }

    /// Resource concentrations outside own territory.
    fn concentrations(&self, g: &Game, player: u8, pa: &PlayerAi, code: i32) -> Vec<((i32, i32), u32)> {
        let n = g.ai.res.w;
        let p = player as usize;
        let mut v = Vec::new();
        if code == NEAR_BORDER && !pa.sturdy(g) {
            return self.near_border(g, player);
        }
        for sy in 0..g.ai.res.h {
            for sx in 0..n {
                let s = &g.ai.res.sq[(sy * n + sx) as usize];
                if s.owned_by(p) > 0 || !pa.has_seen(g, (sx, sy)) {
                    continue;
                }
                // foreign land is not expansion space (the original aims at it, too)
                if pa.sturdy(g) && s.owners().any(|k| usize::from(k) != p) {
                    continue;
                }
                let a = if code == NEAR_BORDER {
                    4 * s.res[1] as u32
                        + 3 * s.res[2] as u32
                        + 2 * s.res[6] as u32
                        + 2 * s.res[7] as u32
                } else {
                    sq_amount(g, sx, sy, code)
                };
                if a > 0 {
                    v.push(((sx, sy), a));
                }
            }
        }
        if v.is_empty() && pa.blind() {
            // nothing known: into the unknown
            v.extend((0..g.ai.res.h).flat_map(|y| (0..n).map(move |x| (x, y))).filter(|&q| !pa.has_seen(g, q)).map(|q| (q, 1)));
        }
        v
    }

    // ------------------------------------------------------------- site events

    /// Building event; returns (yielded, dead).
    fn site_event(
        &mut self,
        g: &mut Desk,
        player: u8,
        pa: &mut PlayerAi,
        s: &mut SiteEv,
    ) -> (bool, bool) {
        let key = s.key;
        match s.state {
            1 => {
                if g.check_build(player, s.btype, s.pos).is_none() {
                    // (an old house may still be there: `homes.rs`)
                    s.wait = s.wait.saturating_sub(1);
                    return (s.wait > 0, s.wait == 0);
                }
                if !self.permission(g, player, pa, s, key) {
                    return (true, false);
                }
                g.ai_cmd(
                    player,
                    Command::Build {
                        player,
                        btype: s.btype,
                        at: s.pos,
                    },
                );
                s.state = 2;
                s.wait = 0;
                (false, false)
            }
            2 => {
                let o = g.world.map_obj[g.world.idx(s.pos)];
                let ok = g
                    .entities
                    .get(o)
                    .is_some_and(|e| e.owner == player && e.pos == s.pos)
                    && g.entities.building(o).is_some_and(|x| x.btype == s.btype);
                if ok {
                    s.id = o;
                    s.uid = g.entities.get(o).unwrap().uid;
                    s.state = 4;
                    pa.census.dirty = true;
                    if prod(s.btype).is_some() {
                        self.add(Entry::Controller(Ctrl {
                            id: s.id,
                            uid: s.uid,
                            btype: s.btype,
                            pos: s.pos,
                            pending: None,
                            done: false,
                            paused: false,
                        }));
                    }
                    return (false, false);
                }
                s.wait += 1;
                (true, s.wait > 10)
            }
            _ => {
                let Some(e) = g.entities.get(s.id).filter(|e| e.alive && e.uid == s.uid) else {
                    return (false, true);
                };
                let _ = e;
                let Some(bld) = g.entities.building(s.id) else {
                    return (false, true);
                };
                if bld.site.is_none() {
                    return (false, true);
                }
                let allowed = self.permission(g, player, pa, s, key) || pa.sturdy(g) && Self::has_all(g, s.id);
                if !allowed && s.state == 4 {
                    g.ai_cmd(
                        player,
                        Command::SetWorking {
                            id: s.id,
                            on: false,
                        },
                    );
                    s.state = 5;
                } else if allowed && s.state == 5 {
                    g.ai_cmd(player, Command::SetWorking { id: s.id, on: true });
                    s.state = 4;
                }
                (false, false)
            }
        }
    }

    // ------------------------------------------------------------- controllers

    /// A building that runs low gets a larger share of what it uses; a mine
    /// short of the food it looks for takes a share of every food there is.
    fn supplies(g: &mut Desk, player: u8, pa: &PlayerAi, c: &Ctrl) {
        const SHARED: [u8; 8] = [good::BOARD, good::BREAD, good::COAL, good::FISH, good::GRAIN, good::IRONBAR, good::MEAT, good::WATER];
        const FEW: u32 = 3;
        let holds = |good: u8| -> u32 {
            let piles = g.entities.building(c.id).map(|b| &b.piles[..]).unwrap_or_default();
            piles.iter().filter_map(|p| g.entities.pile(*p)).filter(|p| p.good == good).map(|p| u32::from(p.amount)).sum()
        };
        if is_mine(c.btype) && pa.sturdy(g) {
            return; // (`feed_mines`)
        }
        let mut raise: Vec<u8> = Vec::new();
        let inputs = prod(c.btype).map_or([0; 2], |p| p.inputs);
        if let Some(&good) = inputs.iter().find(|i| SHARED.contains(i) && holds(**i) < FEW) {
            raise.push(good);
        } else if let Some(food) = looked_for(c.btype)
            && holds(food) < FEW
        {
            raise.extend([good::FISH, good::MEAT, good::BREAD].into_iter().filter(|f| pa.census.stock(*f) > 0));
        }
        for good in raise {
            let share = g.players.get(usize::from(player) - 1).and_then(|p| p.supply.get(&(c.btype, good))).copied().unwrap_or(0);
            if share < 100 {
                g.ai_cmd(player, Command::SetSupplyWeight { player, btype: c.btype, good, weight: share + 5 });
            }
        }
    }

    /// What square (sx, sy) holds for a building of `btype`: trees and stones only where one can
    /// stand on the land `eco` to fell or break them.
    fn content(g: &Game, btype: u16, sx: i32, sy: i32, eco: u32) -> u32 {
        let (kind, beside) = match btype {
            b::STONECUTTER => (6, 2),
            b::FISHER => return g.ai.res.get(sx, sy).map_or(0, |s| s.res[0].into()),
            _ => (7, 1),
        };
        let cells = (0..SQ * SQ).map(|k| Pos::new(sx * SQ + k % SQ, sy * SQ + k / SQ)).filter(|&p| g.world.inside(p));
        cells
            .map(|p| (p, g.world.resource[g.world.idx(p)]))
            .filter(|&(p, r)| r >> 4 == kind && r & 15 > 0 && g.eco_of(p.offset(beside, beside)) == eco)
            .map(|(_, r)| u32::from(r & 15))
            .sum()
    }

    /// The work area goes to the square around the building with the most in it, if that is more
    /// than in the present one. True if it was moved.
    fn best_work_area(&self, g: &mut Desk, player: u8, c: &Ctrl, now: Pos) -> bool {
        let eco = g.entity_eco(c.id);
        let (x, y) = sq_of(now);
        let mut most = Self::content(g, c.btype, x, y, eco);
        let mut best = None;
        let (x, y) = sq_of(c.pos);
        for (sx, sy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (x + dx, y + dy))) {
            // fish only at the border and in rivers
            let shore = || self.border.contains(&(sx, sy)) || g.ai.res.get(sx, sy).is_some_and(|s| s.ground[6] > 0);
            if c.btype == b::FISHER && !shore() {
                continue;
            }
            let there = Self::content(g, c.btype, sx, sy, eco);
            if there > most {
                (most, best) = (there, Some(sq_center(sx, sy)));
            }
        }
        if let Some(at) = best {
            g.ai_cmd(player, Command::SetWorkArea { id: c.id, at });
        }
        best.is_some()
    }

    /// A forester without room for new trees plants in the square nearby with the most of it.
    fn wood_elsewhere(&self, g: &mut Desk, player: u8, c: &Ctrl, now: Pos) {
        const LITTLE: i64 = 10;
        if Self::room_for_trees(g, player, now) >= LITTLE {
            return;
        }
        let (x, y) = sq_of(c.pos);
        let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| sq_center(x + dx, y + dy)));
        let best = around.filter(|at| g.world.inside(*at)).map(|at| (Self::room_for_trees(g, player, at), at.y, at.x)).max();
        if let Some((_, y, x)) = best.filter(|b| b.0 >= 3 * LITTLE) {
            g.ai_cmd(player, Command::SetWorkArea { id: c.id, at: Pos::new(x, y) });
        }
    }

    /// Productivity controller; returns "dead".
    fn controller(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi, c: &mut Ctrl) -> bool {
        let Some(e) = g
            .entities
            .get(c.id)
            .filter(|e| e.alive && e.uid == c.uid && e.owner == player)
        else {
            return true;
        };
        let tribe = e.tribe;
        let Some(bld) = g.entities.building(c.id) else {
            return true;
        };
        if let Some(id) = c.pending {
            if self.take_result(id).is_none() {
                return false;
            }
            c.pending = None;
        }
        let built = bld.site.is_none();
        if built {
            Self::supplies(g, player, pa, c);
        }
        let Some(bld) = g.entities.building(c.id) else {
            return true;
        };
        let work_center = c.pos.offset(bld.work_center.0, bld.work_center.1);
        let radius =
            super::info(g, tribe, c.btype).map_or(10, |i| i.working_area_radius.clamp(4, 30));
        match c.btype {
            // (areas are chosen and foresters asked for as soon as the site is there)
            b::WOODCUTTER => {
                self.best_work_area(g, player, c, work_center);
                let (sx, sy) = sq_of(c.pos);
                let trees = Self::content(g, c.btype, sx, sy, g.entity_eco(c.id));
                let near = |t: u16| pa.census.buildings.iter().filter(|x| x.btype == t && x.pos.dist(c.pos) < 50).count();
                // (those from state 4 on are among the buildings)
                let planned = |until: u8| {
                    let is = |e: &Entry| matches!(e, Entry::Site(s) if s.state <= until && s.btype == b::FORESTER && s.pos.dist(c.pos) < 50);
                    self.entries.iter().filter(|(_, e)| is(e)).count()
                };
                let enough = if pa.sturdy(g) {
                    // one forester does not keep more than one woodcutter going
                    near(b::FORESTER) + planned(2) >= (near(b::WOODCUTTER) * pa.skill().foresters as usize).div_ceil(100) || self.count_all(pa, b::FORESTER) > pa.census.count(b::WOODCUTTER)
                } else {
                    near(b::FORESTER) + planned(u8::MAX) > 0
                };
                let heaps = pa.together(g) > 1 && pa.census.stock(good::LOG) >= MUCH_WOOD;
                if !enough
                    && !heaps
                    && !self.looked_for(b::FORESTER)
                    && trees as i32 <= prod(b::WOODCUTTER).unwrap().min_wl
                {
                    c.pending = Some(self.request(Goal::Near {
                        btype: b::FORESTER,
                        at: c.pos,
                    }));
                }
            }
            b::FORESTER if built => {
                let trees = count_cells(g, work_center, radius, |g, i| {
                    crate::nature::is_tree(g.world.deco[i]) && g.world.deco_stage[i] <= 3
                });
                // (several plant in the same wood: each of them may have as many)
                let several = pa.census.buildings.iter().filter(|x| x.btype == b::FORESTER && x.built && x.pos.dist(c.pos) <= radius).count().clamp(1, 5);
                let sturdy = pa.sturdy(g);
                let most = if sturdy { 10 * several } else { 10 };
                if sturdy && !c.paused {
                    self.wood_elsewhere(g, player, c, work_center);
                }
                // (a sturdy one lets them plant as long as it could do with more wood, and does not
                // stop them for a few trees more or less)
                let wood = pa.census.stock(good::LOG);
                let (stop, on) = match sturdy {
                    true => (trees > 3 * most || trees > most && wood >= MUCH_WOOD, trees < most / 2 || trees < 2 * most && wood < MUCH_WOOD / 3),
                    false => (trees > most, trees < most / 2),
                };
                if stop && !c.paused {
                    c.paused = true;
                    g.ai_cmd(
                        player,
                        Command::SetWorking {
                            id: c.id,
                            on: false,
                        },
                    );
                } else if on && c.paused {
                    c.paused = false;
                    g.ai_cmd(player, Command::SetWorking { id: c.id, on: true });
                }
            }
            b::HUNTER => {
                self.best_work_area(g, player, c, work_center);
            }
            b::STONECUTTER | b::FISHER => {
                if !self.best_work_area(g, player, c, work_center) && built {
                    let (sx, sy) = sq_of(work_center);
                    if Self::content(g, c.btype, sx, sy, g.entity_eco(c.id)) == 0 {
                        g.ai_cmd(player, Command::Demolish { id: c.id });
                        return true;
                    }
                }
            }
            b::BAKERY | b::RANCH => {
                let ww = self.count_all(pa, b::WATERWORKS);
                let near = pa
                    .census
                    .buildings
                    .iter()
                    .any(|x| x.btype == b::WATERWORKS && x.pos.dist(c.pos) <= 150)
                    || self.planned(b::WATERWORKS) > 0;
                let near = if pa.sturdy(g) { self.enough_water(pa) } else { near };
                if ww < Self::cap(pa, tribe, g.ai.eco_flags, b::WATERWORKS) && !near {
                    c.pending = Some(self.request(Goal::Near {
                        btype: b::WATERWORKS,
                        at: c.pos,
                    }));
                }
            }
            t if is_mine(t) && built => {
                if let Some((kind, _)) = crate::production::mine_kind(t) {
                    let sum: u32 = Spiral::get()
                        .up_to(4)
                        .iter()
                        .map(|s| c.pos.offset(s.dx as i32, s.dy as i32))
                        .filter(|p| g.world.inside(*p))
                        .map(|p| g.world.resource[g.world.idx(p)])
                        .filter(|r| r >> 4 == kind)
                        .map(|r| (r & 15) as u32)
                        .sum();
                    if sum < 3 || pa.sturdy(g) && Self::gives_up(g, pa, t, c.id) {
                        g.ai_cmd(player, Command::Demolish { id: c.id });
                        return true;
                    }
                }
            }
            b::WEAPONSMITH => {
                if self.count_all(pa, b::BARRACKS) == 0 {
                    c.pending = Some(self.request(Goal::Near {
                        btype: b::BARRACKS,
                        at: c.pos,
                    }));
                }
            }
            b::BARRACKS if built && !c.done => {
                c.done = true;
                g.ai_cmd(
                    player,
                    Command::RecruitOrder {
                        id: c.id,
                        slot: 0,
                        delta: 2,
                    },
                );
            }
            b::VINEYARD | b::TEQUILA | b::MEAD | b::BREWERY | b::DISTILLERY => {
                if self.count_all(pa, b::SMALLTEMPLE) == 0 {
                    c.pending = Some(self.request(Goal::Near {
                        btype: b::SMALLTEMPLE,
                        at: c.pos,
                    }));
                }
            }
            b::SMALLTEMPLE => {
                let drink_b = drink(tribe).1;
                if Self::working(pa, drink_b) > 0 && self.count_all(pa, b::BIGTEMPLE) == 0 {
                    c.pending = Some(self.request(Goal::Near {
                        btype: b::BIGTEMPLE,
                        at: c.pos,
                    }));
                }
            }
            _ => {}
        }
        false
    }

    // ----------------------------------------------------------------- planner

    /// One planner step: start the next request or continue the
    /// current site search.
    fn plan_step(&mut self, g: &mut Desk, player: u8, pa: &mut PlayerAi) {
        let tribe = g.tribe_of(player);
        if self.job.is_none() {
            let Some(req) = self.requests.pop_front() else {
                return;
            };
            let job = match req.goal {
                Goal::Chain { good: gd_, target } => {
                    let mut steps = chain(gd_, tribe);
                    steps.retain(|t| Self::is_of_use(g, pa, *t));
                    if steps.is_empty() {
                        self.results.push((req.id, true));
                        return;
                    }
                    PlanJob {
                        id: req.id,
                        steps,
                        step: 0,
                        kind: JOB_CHAIN,
                        target,
                        chosen: Vec::new(),
                        search: None,
                        squares: Vec::new(),
                        at: pa.base,
                        widened: false,
                        everywhere: false,
                    }
                }
                Goal::Weakest { good: gd_ } => {
                    let links: Vec<(u16, Pos)> = self.groups(g, pa, tribe, gd_).iter().map(|x| x.weakest).filter(|x| Self::is_of_use(g, pa, x.0)).collect();
                    if links.is_empty() {
                        self.results.push((req.id, true));
                        return;
                    }
                    PlanJob {
                        id: req.id,
                        steps: links.iter().map(|x| x.0).collect(),
                        step: 0,
                        kind: JOB_WEAKEST,
                        target: None,
                        chosen: Vec::new(),
                        search: None,
                        squares: links.iter().map(|x| (x.1.x, x.1.y)).collect(),
                        at: pa.base,
                        widened: false,
                        everywhere: false,
                    }
                }
                Goal::Near { btype, at } => PlanJob {
                    id: req.id,
                    steps: vec![btype],
                    step: 0,
                    kind: JOB_NEAR,
                    target: None,
                    chosen: Vec::new(),
                    search: None,
                    squares: Vec::new(),
                    at,
                    widened: false,
                    everywhere: false,
                },
                Goal::Tower { target, squares, anywhere } => PlanJob {
                    id: req.id,
                    steps: vec![b::SMALLTOWER],
                    step: 0,
                    kind: JOB_TOWER,
                    target: Some(target),
                    chosen: Vec::new(),
                    search: None,
                    squares,
                    at: target,
                    widened: anywhere,
                    everywhere: false,
                },
            };
            // (nor what a script does not let him build)
            if job.steps.is_empty() || job.steps.iter().any(|&t| g.is_forbidden_house(player, t)) {
                self.results.push((job.id, false));
                return;
            }
            self.job = Some(job);
        }
        let mut job = self.job.take().unwrap();
        if job.search.is_none() {
            job.search = Some(self.start_search(g, player, pa, &job));
        }
        let mut search = job.search.take().unwrap();
        let done = self.search_step(g, player, &mut search, &mut job);
        if !done || g.tick < search.ends {
            job.search = Some(search);
            self.job = Some(job);
            return;
        }
        // of the five best squares, by another measure; the last one of equal ones
        let kept = job.kept();
        let found: Vec<(u16, Pos)> = job.chosen.drain(kept..).collect();
        let worth = |c: &(u16, Pos)| self.last_value(g, player, &search, job.kind, c.1, (c.0 >> 8) as u8);
        let others = if job.kind == JOB_NEAR { found.clone() } else { Vec::new() };
        let mut best = found.into_iter().max_by_key(worth).or(search.best.map(|b| (search.btype, b.1)));
        if job.kind == JOB_WEAKEST {
            // the best one of all groups
            if let Some(&(t, pos)) = job.chosen.first() {
                let before = self.last_value(g, player, &Search { btype: t & 255, ..search.clone() }, job.kind, pos, (t >> 8) as u8);
                if best.as_ref().is_none_or(|b| worth(b) < before) {
                    best = Some((t, pos));
                }
            }
            job.step += 1;
            job.chosen.clear();
            job.chosen.extend(best);
            job.widened = best.is_some();
            if job.step < job.steps.len() {
                self.job = Some(job);
                return;
            }
        }
        let Some((t, pos)) = best else {
            // the only one of its kind may stand anywhere, and so may a house: without people
            // everything stops sooner or later
            // (nor does a town that has grown up to its middle's edge stop there)
            let grows = pa.together(g) > 1 && self.wanted.is_some_and(|w| w.1 == job.id);
            let only = pa.sturdy(g) && job.kind == JOB_NEAR && (grows || HOMES.contains(&search.btype) || self.count_all(pa, search.btype) == 0);
            if only && !self.no_place.iter().any(|x| x.0 == search.btype) {
                if !job.everywhere {
                    job.everywhere = true;
                    self.job = Some(job);
                    return;
                }
                self.no_place.push((search.btype, g.tick));
            }
            self.results.push((job.id, false));
            self.others_first = true;
            return;
        };
        if job.kind == JOB_WEAKEST {
            job.chosen = vec![(t & 255, pos)];
        } else {
            job.chosen.push((t & 255, pos));
            job.step += 1;
            job.widened = false;
            if job.step < job.steps.len() {
                self.job = Some(job);
                return;
            }
        }
        if !others.is_empty() {
            // (the places of the other squares it has just found)
            let more = self.more_like_it(g, player, pa, search.btype);
            let mut others: Vec<(i64, Pos)> = others.iter().map(|c| (worth(c), c.1)).collect();
            others.sort_by_key(|c| std::cmp::Reverse(c.0));
            for (_, at) in others {
                if job.chosen.len() <= more && job.chosen.iter().all(|c| c.1.dist(at) >= 5 && !boxes_overlap(at, search.bbox, c.1, search.bbox)) {
                    job.chosen.push((search.btype, at));
                }
            }
        }
        for &(btype, pos) in &job.chosen {
            let key = self.next_key;
            self.add(Entry::Site(SiteEv {
                btype,
                pos,
                state: 1,
                wait: 0,
                id: 0,
                uid: 0,
                key,
            }));
        }
        self.results.push((job.id, true));
        self.others_first = true;
    }

    /// The squares a computer player looks at for a building, and whether that is all its land:
    /// for the raw materials what lies around the richest squares of them, for a link that is
    /// missing or the first building of a chain with a target what lies around that.
    fn region(&self, own: &[(i32, i32)], btype: u16, at: Option<Pos>) -> (Vec<(i32, i32)>, bool) {
        const REACH: i32 = 6;
        const FAR: i32 = 80;
        let centers: Vec<(i32, i32)> = match btype {
            b::WOODCUTTER | b::STONECUTTER | b::FISHER | b::STONEMINE | b::GOLDMINE | b::COALMINE | b::SULFURMINE => {
                let list = prod(btype)
                    .and_then(|p| RES_CODES[..N_RES].iter().position(|&c| c == p.res))
                    .map(|i| self.lists[i].iter().map(|x| x.0));
                let near = |q: &(i32, i32)| at.is_none_or(|p| sq_center(q.0, q.1).dist(p) <= FAR);
                list.into_iter().flatten().filter(near).collect()
            }
            b::WATERWORKS | b::IRONMINE | b::SMALLTEMPLE | b::BIGTEMPLE => Vec::new(),
            _ => at.map(sq_of).into_iter().collect(),
        };
        if centers.is_empty() {
            return (own.to_vec(), true);
        }
        let around = |c: &(i32, i32), q: &(i32, i32)| {
            let (dx, dy) = (q.0 - c.0, q.1 - c.1);
            (-REACH - 1..=REACH).contains(&dx) && (-REACH - 1..=REACH).contains(&dy)
        };
        (own.iter().copied().filter(|q| centers.iter().any(|c| around(c, q))).collect(), false)
    }

    /// How long a computer player looks for a place for a building. It goes through all the
    /// squares, one piece of a square per tick (pieces as large as the building), and does nothing
    /// else meanwhile: that is what sets its pace.
    fn search_ticks(&self, g: &Game, tribe: u8, btype: u16, squares: &[(i32, i32)], whole: Option<usize>) -> u32 {
        // (without a place to look around at it first has to find its land)
        let finding = whole.map_or(1, |own| own as u32 / 2);
        let size = super::info(g, tribe, btype).map_or(1, |i| i.footprint.cells(i.hotspot).count()).max(1);
        let class = if is_mine(btype) { 2 } else { 1 };
        let looking: u32 = squares
            .iter()
            .filter(|q| self.suitable(g, tribe, btype, q.0, q.1))
            .filter_map(|q| g.ai.res.get(q.0, q.1))
            .map(|s| (u32::from(s.ground[class]) / size as u32).max(1) + 1)
            .sum();
        finding + looking
    }

    /// Squares to search for the current step of a plan.
    fn start_search(&self, g: &Game, player: u8, pa: &PlayerAi, job: &PlanJob) -> Search {
        let tribe = g.tribe_of(player);
        let btype = job.steps[job.step];
        let p = player as usize;
        let own = self.own_squares(g, player);
        let link = |i: usize| job.squares.get(i).map(|&(x, y)| Pos::new(x, y));
        let middle = |p: Pos| sq_center(sq_of(p).0, sq_of(p).1);
        let at = match job.kind {
            JOB_CHAIN if job.step == 0 => job.target,
            JOB_WEAKEST => link(job.step).map(middle),
            _ => None,
        };
        let (mut region, whole) = self.region(&own, btype, at);
        region.retain(|q| self.suitable(g, tribe, btype, q.0, q.1));
        let squares: Vec<(i32, i32)>;
        let reference;
        match job.kind {
            JOB_TOWER => {
                let mut v = Vec::new();
                for &(sx, sy) in &job.squares {
                    for dx in -1..=1 {
                        for dy in -1..=1 {
                            let q = (sx + dx, sy + dy);
                            if g.ai.res.get(q.0, q.1).is_some_and(|s| s.owned_by(p) > 0) && !v.contains(&q) {
                                v.push(q);
                            }
                        }
                    }
                }
                squares = v;
                // the border square nearest to the target
                reference = job.squares.first().map_or(job.at, |q| sq_center(q.0, q.1));
            }
            JOB_CHAIN if job.step == 0 => {
                squares = region.clone();
                reference = Pos::new(0, 0);
            }
            _ => {
                reference = match job.kind {
                    JOB_CHAIN => job.chosen.last().map_or(job.at, |c| c.1),
                    JOB_WEAKEST => link(job.step).unwrap_or(job.at),
                    _ => job.at,
                };
                squares = match job.everywhere {
                    true => region.clone(),
                    // (a good mine may be further away)
                    false if is_mine(btype) && pa.sturdy(g) => near_squares(&region, reference, MINE_REACH),
                    false => near_squares(&region, reference, reach(job.kind, btype).0),
                };
            }
        }
        // (what an earlier group had it look at is known already)
        let mut fresh = region;
        for i in (0..job.step).filter(|&i| job.kind == JOB_WEAKEST && job.steps[i] == btype) {
            let (known, _) = self.region(&own, btype, link(i).map(middle));
            fresh.retain(|q| !known.contains(q));
        }
        Search {
            btype,
            squares,
            sq_i: 0,
            cell_i: 0,
            best: None,
            reference,
            target: job.target,
            is_last: job.step + 1 == job.steps.len(),
            anywhere: job.kind == JOB_TOWER && job.widened,
            sturdy: pa.sturdy(g),
            bbox: bbox_of(g, tribe, btype),
            ends: match job.everywhere {
                true => g.tick,
                false => g.tick + self.search_ticks(g, tribe, btype, &fresh, whole.then_some(own.len())) * self.thinks(g, player, pa) / 100,
            },
        }
    }

    /// Whether a building of this type fits into a square.
    fn suitable(&self, g: &Game, tribe: u8, btype: u16, sx: i32, sy: i32) -> bool {
        let Some(s) = g.ai.res.get(sx, sy) else {
            return false;
        };
        let res = &g.ai.res;
        if is_mine(btype) {
            let k = match btype {
                b::STONEMINE => 5,
                b::IRONMINE => 2,
                b::GOLDMINE => 3,
                b::COALMINE => 1,
                _ => 4,
            };
            return s.res[k] > 0 && s.ground[2] > 0;
        }
        if !(0..16).any(|c| tribe_ground(tribe, c as u8) && s.ground[c] > 0) {
            return false;
        }
        match btype {
            b::WOODCUTTER | b::HUNTER => res.res_around(sx, sy, 7, 2) > 0,
            b::STONECUTTER => res.res_around(sx, sy, 6, 2) > 0,
            b::WATERWORKS => (-1..=1).any(|dy| {
                (-1..=1).any(|dx| res.get(sx + dx, sy + dy).is_some_and(|q| q.ground[6] > 0))
            }),
            b::FISHER => res.res_around(sx, sy, 0, 2) > 0,
            b::VINEYARD | b::SUNFLOWERFARM | b::GRAINFARM | b::BEEKEEPER | b::RICEFARM => s.ground[1] > 32,
            b::AGAVEFARM => res.get(sx, sy).is_some_and(|q| q.ground[4] > 16),
            _ => true,
        }
    }

    /// Continue a site search; returns true when finished. It takes a few whole squares a tick, so
    /// that it is through in half the time it has. Of every square the best place counts, and of
    /// all squares the five best are kept (of equal ones the earlier ones).
    fn search_step(&self, g: &Game, player: u8, s: &mut Search, job: &mut PlanJob) -> bool {
        let tribe = g.tribe_of(player);
        let kept = job.kept();
        // reserved sites: other planned events and this plan's choices
        let own = if job.kind == JOB_WEAKEST { 0 } else { kept };
        let mut reserved: Vec<(Pos, (i32, i32, i32, i32))> = job.chosen[..own]
            .iter()
            .map(|&(t, p)| (p, bbox_of(g, tribe, t)))
            .collect();
        for (_, e) in &self.entries {
            if let Entry::Site(x) = e {
                // (the last place for a tower is not kept for something that may never come)
                let gives_way = x.state == 1 && s.anywhere;
                if x.state <= 2 && !gives_way {
                    reserved.push((x.pos, bbox_of(g, tribe, x.btype)));
                }
            }
        }
        let (left, time) = (s.squares.len().saturating_sub(s.sq_i) as u32, s.ends.saturating_sub(g.tick));
        for _ in 0..(2 * left).div_ceil(time + 1).clamp(1, SQUARES_PER_TICK) {
            let Some(&q) = s.squares.get(s.sq_i) else {
                break;
            };
            s.sq_i += 1;
            let places = self.places(g, player, s, q);
            s.cell_i += u32::from(!places.is_empty());
            let mut best: Option<(i64, u8, Pos)> = None;
            for &(c, level) in places.iter().step_by(places.len() / 20 + 1) {
                if reserved.iter().any(|&(p, bb)| p.dist(c) < 5 || boxes_overlap(c, s.bbox, p, bb)) {
                    continue;
                }
                let v = self.value(g, player, s, c, level);
                if v > best.map_or(0, |b| b.0) {
                    best = Some((v, level, c));
                }
            }
            if let Some((v, level, c)) = best {
                let found = &job.chosen[kept..];
                let i = found.iter().take_while(|x| self.value(g, player, s, x.1, (x.0 >> 8) as u8) >= v).count();
                job.chosen.insert(kept + i, (s.btype + 256 * u16::from(level), c));
                job.chosen.truncate(kept + 5);
            }
        }
        if s.sq_i < s.squares.len() {
            return false;
        }
        // too few squares with a place around the reference: once more, further away
        let (_, wider, enough) = reach(job.kind, s.btype);
        if matches!(job.kind, JOB_NEAR | JOB_CHAIN) && !(job.kind == JOB_CHAIN && job.step == 0) && !job.widened && !job.everywhere && s.cell_i < enough {
            job.widened = true;
            let own: Vec<(i32, i32)> = self.own_squares(g, player).into_iter().filter(|q| self.suitable(g, tribe, s.btype, q.0, q.1)).collect();
            s.squares = near_squares(&own, s.reference, wider);
            s.sq_i = 0;
            return s.squares.is_empty();
        }
        true
    }

    /// All places in a square for the building looked for, with their levels.
    fn places(&self, g: &Game, player: u8, s: &Search, (sx, sy): (i32, i32)) -> Vec<(Pos, u8)> {
        let tribe = g.tribe_of(player);
        let mine = is_mine(s.btype);
        let w = &g.world;
        let mut places = Vec::new();
        for k in 0..256 {
            let c = Pos::new(sx * SQ + k % 16, sy * SQ + k / 16);
            if !w.inside(c) {
                continue;
            }
            let i = w.idx(c);
            if w.owner[i] != player || w.flags[i] & crate::world::flag::PLACEMENT != 0 {
                continue;
            }
            let r = w.resource[i];
            if (r >> 4 == 6 || r >> 4 == 7) && r & 15 > 0 {
                continue;
            }
            let class = w.ground[i] >> 4;
            if mine {
                if class != 2 && w.ground[i] != 0x11 {
                    continue;
                }
            } else if !tribe_ground(tribe, class) || g.eco_of(c) != self.eco {
                continue;
            }
            let Some(chk) = g.check_build(player, s.btype, c) else {
                continue;
            };
            // the flag cell must be in the eco-sector (reachable)
            if mine
                && let Some(info) = super::info(g, tribe, s.btype)
                && g.eco_of(c.offset(info.flag.0, info.flag.1)) != self.eco
            {
                continue;
            }
            places.push((c, chk.level));
        }
        places
    }

    /// What decides between the five best squares: near a position only the distance counts then
    /// (and nothing at all for houses and barracks), for the weakest link only the ground.
    fn last_value(&self, g: &Game, player: u8, s: &Search, kind: u8, pos: Pos, level: u8) -> i64 {
        match (kind, s.btype) {
            (JOB_NEAR, t) if is_processing(t) => 4000 - 220 * i64::from(pos.dist(s.reference)) - self.lacks_room(g, player, s, pos),
            (JOB_NEAR, b::BARRACKS | 40 | b::RES_MEDIUM | b::RES_BIG | b::BIGTEMPLE) => 1000,
            (JOB_WEAKEST, t) if is_processing(t) => 3000 - 10 * i64::from(level),
            _ => self.value(g, player, s, pos, level),
        }
    }

    /// Site value.
    fn value(&self, g: &Game, player: u8, s: &Search, pos: Pos, level: u8) -> i64 {
        let t = s.btype;
        let level = level as i64;
        let (sx, sy) = sq_of(pos);
        if is_resource_building(t) {
            return 10 * self.resource_amount(g, s, pos) - 10 * self.penalty(g, t, sx, sy);
        }
        if is_processing(t) {
            let mut v = 2000 - 10 * level;
            let r = s.reference;
            v += 1000 - 10 * pos.dist(r) as i64;
            if let Some(tg) = s.target {
                if r.dist(tg) < pos.dist(tg) {
                    v -= 200 * (pos.dist(tg) - r.dist(tg)) as i64;
                }
                if s.is_last {
                    v += 1000 - 10 * pos.dist(tg) as i64;
                }
            }
            return v - self.lacks_room(g, player, s, pos);
        }
        match t {
            b::WATERWORKS => {
                let river_cell = (0..256).find_map(|k| {
                    let c = Pos::new(sx * SQ + k % 16, sy * SQ + k / 16);
                    (g.world.inside(c) && g.world.ground[g.world.idx(c)] >> 4 == 6).then_some(c)
                });
                let d_river = river_cell.map_or(25, |c| c.dist(pos)) as i64;
                let base = if g.ai.res.get(sx, sy).is_some_and(|q| q.ground[6] > 0) {
                    2000
                } else {
                    1500
                };
                base - pos.dist(s.reference) as i64 - 25 * d_river
            }
            b::BARRACKS | 40 | b::RES_MEDIUM | b::RES_BIG | b::BIGTEMPLE => (1000 - 80 * level - self.lacks_room(g, player, s, pos)).max(1),
            b::SMALLTOWER if s.anywhere => {
                // whatever brings new land, also next to another tower
                let part = Spiral::get().entries.iter().take(g.numbers().territory_entries(t)).step_by(NEW_LAND_STEP);
                let new = part.map(|e| pos.offset(e.dx as i32, e.dy as i32)).filter(|&p| g.world.inside(p) && {
                    let i = g.world.idx(p);
                    g.world.owner[i] == 0 && !crate::world::ground::is_water(g.world.ground[i])
                });
                let new = new.count() * NEW_LAND_STEP;
                if new < NEW_LAND { 0 } else { 10 * new as i64 - 3 * level }
            }
            b::SMALLTOWER | 47 => {
                let own_near = g
                    .mil
                    .towers
                    .keys()
                    .filter_map(|&id| g.entities.get(id))
                    .filter(|e| {
                        e.alive
                            && e.owner == player
                            && e.pos.dist(pos) < 20
                            && matches!(&e.kind, Kind::Building(x) if x.btype == t)
                    })
                    .count() as i64;
                if own_near > 0 {
                    return 0;
                }
                if !s.sturdy {
                    return 1000 - 3 * level - 5 * i64::from(s.target.map_or(0, |to| pos.dist(to)));
                }
                // however far the target is: what counts is whether the place is nearer to it
                // than the border is
                let tg = s.target.unwrap_or(pos);
                100_000 - 3 * level - 5 * (pos.dist(tg) - s.reference.dist(tg)) as i64
            }
            t if super::steer::is_extra(t) || t == b::AMMOMAKER => 1000 - 10 * level - 2 * pos.dist(s.reference) as i64,
            _ => 0,
        }
    }

    /// What speaks against a place that costs trees: for a forester that there is little room to
    /// plant in, for anything else that it takes the room of a forester.
    fn lacks_room(&self, g: &Game, player: u8, s: &Search, pos: Pos) -> i64 {
        /// Enough places for trees around a forester, and what each one that is missing counts.
        const ROOM: i64 = 60;
        const EACH: i64 = 20;
        /// So near to a forester others only build when there is hardly any other place.
        const NEAR: usize = 9;
        const IN_THE_WAY: i64 = 350;
        if !s.sturdy {
            return 0;
        }
        if s.btype == b::FORESTER {
            return EACH * (ROOM - Self::room_for_trees(g, player, pos)).max(0);
        }
        // (every other cell is enough to find a house)
        let cells = Spiral::get().up_to(NEAR).iter().step_by(2).map(|e| pos.offset(e.dx.into(), e.dy.into())).filter(|c| g.world.inside(*c));
        let mut things = cells.map(|c| g.world.map_obj[g.world.idx(c)]).filter(|id| *id != 0);
        let forester = |id: Id| g.entities.building(id).is_some_and(|x| x.btype == b::FORESTER);
        if things.any(forester) { IN_THE_WAY } else { 0 }
    }

    /// About how many places a forester finds for trees around a place.
    fn room_for_trees(g: &Game, player: u8, at: Pos) -> i64 {
        /// (one cell of so many is looked at)
        const PART: usize = 5;
        let tribe = g.tribe_of(player);
        let seed = if matches!(tribe, 2 | 4) { crate::nature::Search::TreeSeedPosDesert } else { crate::nature::Search::TreeSeedPos };
        let radius = super::info(g, tribe, b::FORESTER).map_or(10, |i| i.working_area_radius.clamp(4, 30));
        let eco = g.eco_of(at);
        let cells = Spiral::get().up_to(radius as usize).iter().step_by(PART).map(|e| at.offset(e.dx.into(), e.dy.into()));
        (cells.filter(|c| g.world.inside(*c) && g.search_target_ok(seed, *c, eco)).count() * PART) as i64
    }

    /// ResourceAmount.
    fn resource_amount(&self, g: &Game, s: &Search, pos: Pos) -> i64 {
        let t = s.btype;
        let Some(pr) = prod(t) else { return 0 };
        let code = pr.res;
        let idx = RES_CODES[..N_RES].iter().position(|&c| c == code);
        match t {
            b::STONECUTTER if s.sturdy => {
                // stones the stonecutter can actually work
                let tribe = g.tribe_of(g.world.owner_at(pos));
                let Some(info) = super::info(g, tribe, t) else {
                    return 0;
                };
                let (x, y) = g.first_work_center(g.world.owner_at(pos), t).unwrap_or_default();
                let c = pos.offset(x, y);
                let r = info.working_area_radius.clamp(4, 30);
                let eco = self.eco;
                20 * count_cells(g, c, r, |g, i| {
                    let p = g.world.pos(i);
                    g.search_target_ok(crate::nature::Search::Stone, p, eco)
                }) as i64
            }
            b::WOODCUTTER | b::STONECUTTER | b::FISHER | b::HUNTER => {
                let mut s = 0i64;
                if let Some(i) = idx {
                    for &((sx, sy), a) in &self.lists[i] {
                        let d = sq_center(sx, sy).dist(pos) as i64;
                        if d < 20 {
                            s += (20 * a as i64 - d).max(0);
                        }
                    }
                }
                if s == 0 {
                    let (sx, sy) = sq_of(pos);
                    s = sq_amount(g, sx, sy, code) as i64;
                }
                s
            }
            t if is_mine(t) && s.sturdy => {
                // (the first of a chain has nothing it is to be near to)
                let far = if s.reference == Pos::new(0, 0) { 0 } else { i64::from(pos.dist(s.reference) - MINE_NEAR).max(0) };
                (self.digs_up(g, t, (code >> 4) as u8, pos) - far).max(0)
            }
            t if is_mine(t) => {
                let kind = (code >> 4) as u8;
                Spiral::get()
                    .up_to(3)
                    .iter()
                    .map(|e| pos.offset(e.dx as i32, e.dy as i32))
                    .filter(|p| g.world.inside(*p))
                    .map(|p| g.world.resource[g.world.idx(p)])
                    .filter(|r| r >> 4 == kind)
                    .map(|r| (r & 15) as i64)
                    .sum()
            }
            // the original's computer players find no place good enough for sunflowers, and so
            // never have oil or a temple's mana (seen in its own matches as well)
            b::SUNFLOWERFARM if !s.sturdy => 0,
            _ => {
                // land types: best over the list
                let mut best = 0i64;
                if let Some(i) = idx {
                    for &((sx, sy), a) in &self.lists[i] {
                        let d = sq_center(sx, sy).dist(pos) as i64;
                        let v = 10 * a as i64 - if d > pr.max_dist as i64 { d } else { 0 };
                        // (the original means to take the best one, too, but takes the last)
                        best = if s.sturdy { best.max(v) } else { v };
                    }
                }
                if best == 0 {
                    let (sx, sy) = sq_of(pos);
                    best = sq_amount(g, sx, sy, code) as i64;
                }
                best
            }
        }
    }

    /// What speaks against a square: other things are found there or further on (to the lower
    /// right, as far as the original's test goes).
    fn penalty(&self, g: &Game, t: u16, sx: i32, sy: i32) -> i64 {
        let mut p = 0i64;
        let res = &g.ai.res;
        if !matches!(t, b::WATERWORKS | b::FISHER | b::SMALLTOWER) {
            let water = (-1..=1).any(|dy| {
                (-1..=1).any(|dx| {
                    res.get(sx + dx, sy + dy)
                        .is_some_and(|q| q.ground[0] > 0 || q.ground[6] > 0)
                })
            });
            if water {
                p += 2;
            }
            if self.border.contains(&(sx, sy)) {
                p += 10;
            }
        }
        // desert
        if res.get(sx, sy).is_some_and(|q| q.ground[4] > 0) {
            p += 30;
        }
        for (i, list) in self.lists.iter().enumerate() {
            if !list.iter().any(|x| sx <= x.0.0 && sy <= x.0.1) {
                continue;
            }
            p += 1;
            p += match RES_CODES[i] {
                0 if !matches!(t, b::WATERWORKS | b::FISHER) => 1,
                16 | 32
                    if !matches!(
                        t,
                        b::IRONMINE | b::COALMINE | b::SMELTIRON | b::TOOLSMITH | b::WEAPONSMITH
                    ) =>
                {
                    2
                }
                48 | 64 if matches!(t, b::IRONMINE | b::COALMINE) => 1,
                96 if t != b::STONECUTTER => 1,
                112 if matches!(t, b::FORESTER | b::SAWMILL | b::STONECUTTER | b::FISHER) => 1,
                _ => 0,
            };
        }
        p
    }
}

impl PlanJob {
    /// How many of `chosen` are not places of the search that goes on.
    fn kept(&self) -> usize {
        let n = if self.kind == JOB_WEAKEST { usize::from(self.widened) } else { self.step };
        n.min(self.chosen.len())
    }
}

/// How many squares around its reference a building is looked for, how many if there are too few
/// squares with a place, and how many would be enough.
fn reach(kind: u8, btype: u16) -> (i32, i32, u32) {
    let related = prod(btype).map_or(1, |p| p.max_dist / 16 + 1);
    match kind {
        JOB_CHAIN => (related, 3, 2),
        JOB_WEAKEST => (related, 2, 1),
        _ => (4, 8, 5),
    }
}

/// Those of the squares that are at most `r` away from that of `at`, column by column.
fn near_squares(squares: &[(i32, i32)], at: Pos, r: i32) -> Vec<(i32, i32)> {
    let (cx, cy) = sq_of(at);
    let mut v: Vec<(i32, i32)> = squares.iter().copied().filter(|&(sx, sy)| (sx - cx).abs() <= r && (sy - cy).abs() <= r).collect();
    v.sort_unstable();
    v
}

/// Number of cells within `r` of `p` satisfying `f`.
fn count_cells(g: &Game, p: Pos, r: i32, f: impl Fn(&Game, usize) -> bool) -> usize {
    Spiral::get()
        .up_to(r as usize)
        .iter()
        .map(|e| p.offset(e.dx as i32, e.dy as i32))
        .filter(|&c| g.world.inside(c) && f(g, g.world.idx(c)))
        .count()
}

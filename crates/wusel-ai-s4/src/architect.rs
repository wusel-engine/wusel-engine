// SPDX-License-Identifier: GPL-3.0-or-later

//! Which building comes next, when and where. It begins only what there is material for, and
//! sees to land and beds in time.

use serde::{Deserialize, Serialize};
use crate::groups::Groups;
use crate::grove;
use crate::SECOND;
use crate::board::{Board, News};
use crate::order::{Aim, OPENING, STAGES, b};
use crate::place::{Gather, self, Land, Shore, Wish, is_tower};
use crate::quarry::Quarry;
use crate::view::View;
use crate::watch::Plenty;
use std::collections::BTreeMap;
use wusel_game::entity::Id;
use wusel_game::game::{Command, Game};
use wusel_game::grid::{Pos, Spiral};
use wusel_game::ids::good;

/// Until it looks again for a place that there was none for.
const AGAIN: u32 = 60 * SECOND;

/// How long the opening insists on all houses that use up the tools of the start.
const PATIENCE: u32 = 10 * 60 * SECOND;
/// The squares of the land are counted again after this time.
const COUNTED: u32 = 20 * SECOND;

/// Why a woodcutter without a forester comes.
const CLEARING: &str = "clearing";

/// Why there is a tower: for rocks outside that are worth it.
const ROCKS_BEYOND: &str = "rocks outside";

#[derive(Default, Serialize, Deserialize)]
pub struct Architect {
    land: Option<Land>,
    /// As it was at the start: the wood does not stay.
    shore: Option<Shore>,
    /// No place for these until this tick.
    no_place: BTreeMap<u16, u32>,
    stage: usize,
    #[serde(skip)]
    last: Option<(u16, &'static str)>,
    #[serde(skip)]
    waits: &'static str,
    /// Where its towers stood, those that are gone again as well.
    stood: Vec<Pos>,
    /// The aim of the tower that comes next.
    aim: Option<Aim>,
    /// The opening is through.
    opened: bool,
    /// Homes that are gone again.
    torn: usize,
    /// Where they stood: the ground is level there already, just right for the next one (RobS4, 31 December).
    torn_at: Vec<Pos>,
    /// The towers of the start, which stay, and how many others have been torn down.
    kept: Option<Vec<u32>>,
    towers_torn: usize,
    /// Towers without a soldier: each has one of the free ones.
    empty: usize,
    /// Towers begun for the sake of wood, and the best wood in reach at the start.
    wood_towers: usize,
    best_wood: Option<i32>,
    /// What each field is kept for.
    pub plan: crate::plan::Plan,
    /// The tower that goes to the gold.
    gold_tower: Option<Pos>,
    /// The stonecutter who goes to better rocks, and when the last one went.
    goes: Option<Id>,
    moved: u32,
    /// Nothing is in the way of houses until then.
    cleared: u32,
    /// How many more woodcutters find a place, and when that was counted.
    room: (usize, u32),
    /// What the stonecutters are going to bring.
    quarry: Quarry,
    /// Who shares which piece of the wood.
    pub groups: Groups,
    /// Where pioneers are to take land, for no tower gets there.
    pub dig: Option<Pos>,
    /// Ore that no tower at the border gets nearer to, and until when that is believed.
    walled: BTreeMap<usize, u32>,
    /// Pieces of mountain no tower gets nearer to, until when.
    blocked: Vec<(Pos, u32)>,
    /// When a place for the barracks was looked for last.
    yard_seen: u32,
    /// And the best places for waterworks.
    wells_seen: u32,
    /// No stones at all, and nobody who brings them.
    dry: bool,
    /// Rocks outside of its land that are worth one or two towers, when that was looked at, and where towers went for some.
    beyond: Option<crate::quarry::Beyond>,
    looked: u32,
    rock_towers: Vec<Pos>,
    now: u32,
    /// For each kind of ore: how far away it was, and since when it has come no nearer.
    ways: std::collections::BTreeMap<usize, (i32, u32)>,
}

impl Architect {
    pub fn says(&self) -> String {
        let name = STAGES.get(self.stage).map_or("done", |s| s.name);
        format!("stage {} ({name}), last {:?}, waits for {}", self.stage + 1, self.last, if self.waits.is_empty() { "nothing" } else { self.waits })
    }

    pub fn waiting_for(&self) -> &'static str {
        self.waits
    }

    pub fn next(&mut self, g: &Game, v: &View, board: &mut Board, orders: &mut Vec<Command>) {
        self.waits = "";
        self.now = g.tick;
        self.no_place.retain(|_, until| *until > g.tick);
        self.walled.retain(|_, until| *until > g.tick);
        self.blocked.retain(|x| x.1 > g.tick);
        // (what is ordered now is not to be seen before the next look, and may be in the way)
        if v.houses.is_empty() {
            return;
        }
        for h in v.houses.iter().filter(|h| is_tower(h.btype)) {
            if !self.stood.contains(&h.pos) {
                self.stood.push(h.pos);
            }
        }
        self.empty = v.houses.iter().filter(|h| is_tower(h.btype) && !g.mil.towers.get(&h.id).is_some_and(|t| t.occupied)).count();
        self.leave_towers(g, v, orders);
        if self.land.as_ref().is_none_or(|l| l.made + COUNTED < g.tick) {
            let mut land = Land::of(g, v.player);
            land.claim(g, v);
            land.blocked = self.blocked.iter().map(|x| x.0).collect();
            land.stood = self.stood.clone();
            self.land = Some(land);
        }
        if self.quarry.made + 5 * SECOND < g.tick || g.tick < 5 * SECOND {
            self.quarry = Quarry::of(g, v);
        }
        // (RobS4 plays for gold: without any of it the whole town is worth nothing)
        let poor = self.land.as_ref().is_some_and(|l| l.own_ore[2] < 600);
        if poor && let Some(p) = self.gold_tower && v.sites().any(|h| h.pos == p && (h.to_level == 0 && h.lacks != [0, 0])) {
            board.say(News::Hurry(p), g.tick + 5 * SECOND);
        }
        self.tear_down(g, v, orders);
        self.groups.fields = crate::ground::fields(g, v);
        self.groups.look(v);
        self.keep_yard(g, v);
        if self.wells_seen == 0 || self.wells_seen + 30 * SECOND <= g.tick {
            self.wells_seen = g.tick.max(1);
            self.groups.wells = crate::ground::wells(g, v, 3);
        }
        if let Some(land) = &self.land {
            self.groups.felled(g, land);
        }
        if let Some(shore) = &self.shore {
            self.groups.settle(g, v, self.land.as_ref().expect("counted above"), shore);
        }
        if self.rescue(v, orders) {
            return;
        }
        // One that finds no place says so, and the next one has its turn.
        for _ in 0..4 {
            let next = self.choose(g, v, board);
            if let Some(id) = self.goes.take() {
                orders.push(Command::Demolish { id });
                return;
            }
            let Some((mut btype, mut why)) = next else { return };
            // (RobS4, 2 January: until the first 12 woodcutters have their boards and stones a tower is for the wood, the rocks or
            // the way there, or for the first coal mine and the first iron mine. Nothing else gets one.)
            let early = v.houses.iter().filter(|h| h.btype == b::WOODCUTTER && (h.built || h.lacks == [0, 0])).count() < 12 && (v.count(b::TOOLSMITH) == 0 || !self.no_place.contains_key(&b::WOODCUTTER) && g.tick < 23 * 60 * SECOND);
            if early && is_tower(btype) && !matches!(self.aim, Some(Aim::Wood | Aim::Rocks)) {
                let land = self.land.as_ref().expect("counted above");
                let ore = [(1, b::IRONMINE, 400), (0, b::COALMINE, 800)].into_iter().find(|(k, mine, least)| v.count(*mine) == 0 && land.own_ore[*k] < *least && land.goal(*k, v.base).is_some());
                let Some((kind, ..)) = ore else {
                    self.no_place.insert(btype, g.tick + AGAIN / 4);
                    continue;
                };
                self.aim = Some(Aim::Ore(kind));
                why = "ore";
            }
            if !self.affordable(g, v, btype) {
                // (nobody is left to carry or to work there: more beds, or it would wait for ever)
                if self.waits != "carriers" || v.sites().count() > 1 || self.no_place.contains_key(&b::HOME) || !self.affordable(g, v, b::HOME) {
                    return;
                }
                (btype, why) = (b::HOME, "carriers");
            }
            let mut wish = self.wish(v);
            wish.good_wood = self.good_wood(v);
            wish.strict = early;
            let land = self.land.as_ref().expect("counted above");
            let again = self.level_again(g, v, btype);
            let shore = self.shore.get_or_insert_with(|| Shore::of(g, v.base));
            self.groups.main = shore.main;
            // (the wood is divided among groups, unless there is none anywhere)
            let grouped = matches!(btype, b::WOODCUTTER | b::FORESTER) && !grove::bare(g, v);
            let below = if btype == b::STORE { crate::ground::without_store(v) } else { None };
            let found = if why == CLEARING {
                self.groups.to_clear(g, v, land, shore, None).and_then(|p| self.groups.wander(g, v, p))
            } else if let Some(p) = below {
                crate::ground::below(g, v, &self.groups, p)
            } else if again.is_some() {
                again
            } else if let Some(p) = self.groups.wells.iter().copied().filter(|p| btype == b::WATERWORKS && g.check_build(v.player, btype, *p).is_some()).min_by_key(|p| (v.middle(&[b::BAKERY, b::RANCH]).unwrap_or(v.base).dist(*p) / 10, p.y, p.x)) {
                Some(p)
            } else if let Some(p) = self.groups.yard_spots.iter().copied().find(|p| btype == b::BARRACKS && g.check_build(v.player, btype, *p).is_some()) {
                Some(p)
            } else if grouped { self.groups.place(g, v, land, shore, btype) } else {
                self.plan.draw(g, shore, &self.groups);
                place::find(g, v, land, shore, &self.groups, &self.plan, btype, &wish, &self.quarry)
            };
            if let Some(at) = found {
                if is_tower(btype) && self.aim == Some(Aim::Ore(2)) {
                    self.gold_tower = Some(at);
                }
                if is_tower(btype) {
                    self.land = None;
                }
                if why == ROCKS_BEYOND && let Some(field) = self.beyond {
                    self.rock_towers.push(field.at);
                }
                self.last = Some((btype, why));
                self.wood_towers += usize::from(is_tower(btype) && wish.gather == Some(Gather::Trees));
                orders.push(Command::Build { player: v.player, btype, at });
                return;
            }
            if why == CLEARING {
                self.cleared = g.tick + 2 * AGAIN;
                continue;
            }
            // (no tower leads there: another field, or the stone mines)
            if why == ROCKS_BEYOND {
                self.rock_towers.extend(self.beyond.take().into_iter().flat_map(|f| [f.at; 3]));
                self.looked = 0;
                continue;
            }
            // (no tower there wins anything: that is for the pioneers, and the other towers go on)
            if why == "ore" && let Some(Aim::Ore(kind)) = self.aim {
                // (another piece of the mountain may be easier)
                match (wish.goal, &mut self.land) {
                    (Some(p), Some(land)) if land.blocked.len() < 6 => {
                        land.blocked.push(p);
                        self.blocked.push((p, g.tick + 300 * SECOND));
                    }
                    _ => _ = self.walled.insert(kind, g.tick + 60 * SECOND),
                }
                continue;
            }
            let again = g.tick + if self.opened { AGAIN } else { AGAIN / 4 };
            self.no_place.insert(btype, again);
            board.say(News::NoPlace(btype), again);
        }
    }

    /// When the barracks are due, houses stand all over the ground at the smelters (and they need a lot of it, with
    /// their store). So the best place for both is kept free as soon as the mines show where the industry will be.
    fn keep_yard(&mut self, g: &Game, v: &View) {
        if v.count(b::BARRACKS) >= self.groups.yard_spots.len().max(1) && without_yard(v) {
            (self.groups.yard, self.groups.yard_at, self.groups.yard_spots) = (Vec::new(), None, Vec::new());
            return;
        }
        if self.groups.yard_at.is_some() || v.count(b::BARRACKS) > 0 || self.yard_seen + 20 * SECOND > g.tick || v.built(b::TOOLSMITH) == 0 || v.count(b::COALMINE) < 2 {
            return;
        }
        self.yard_seen = g.tick;
        let (Some(land), Some(shore)) = (&self.land, &self.shore) else { return };
        self.plan.draw(g, shore, &self.groups);
        let Some(at) = place::find(g, v, land, shore, &self.groups, &self.plan, b::BARRACKS, &Wish::default(), &self.quarry) else { return };
        let Some(store) = crate::ground::below(g, v, &self.groups, at) else { return };
        let cells = |t: u16, p: Pos| g.building_info(v.tribe, t).map(|i| i.footprint.cells(i.hotspot).map(|c| p.offset(c.0, c.1)).collect::<Vec<_>>()).unwrap_or_default();
        self.groups.yard = [cells(b::BARRACKS, at), cells(b::STORE, store)].concat();
        self.groups.yard_at = Some(at);
        self.groups.yard_spots = vec![at];
        // (RobS4, 31 December: the barracks stand together, each with its store below it, for the ways between them)
        for _ in 1..3 {
            let taken = self.groups.yard.clone();
            let clear = |of: &[Pos]| of.iter().all(|c| !taken.contains(c));
            let second = Spiral::get().up_to(34).iter().map(|e| at.offset(e.dx.into(), e.dy.into())).filter(|p| g.world.inside(*p) && g.world.owner_at(*p) == v.player).find_map(|p| {
                let house = cells(b::BARRACKS, p);
                if !clear(&house) || house.iter().any(|c| self.plan.is(*c, crate::plan::GRAIN | crate::plan::TREES)) || g.check_build(v.player, b::BARRACKS, p).is_none() {
                    return None;
                }
                let store = cells(b::STORE, crate::ground::below(g, v, &self.groups, p)?);
                clear(&store).then(|| (p, [house, store].concat()))
            });
            if let Some((p, more)) = second {
                self.groups.yard_spots.push(p);
                self.groups.yard.extend(more);
            }
        }
    }

    /// What new land should have.
    fn wish(&self, v: &View) -> Wish {
        let all = Wish { ore: [true, true, true, false, false], ..Wish::default() };
        match self.aim {
            Some(Aim::Wood) => return Wish { gather: Some(Gather::Trees), ..Wish::default() },
            Some(Aim::Rocks) if !self.opened => return Wish { gather: Some(Gather::Rocks), ..Wish::default() },
            // (stones are short and its own rocks have no good place left: straight to the next ones)
            Some(Aim::Rocks) if let Some(field) = self.beyond => return Wish { goal: Some(field.at), nearer: true, rocks: true, ..Wish::default() },
            Some(Aim::Rocks) => {
                let goal = self.land.as_ref().and_then(|l| l.goal(5, v.base).or_else(|| l.goal(4, v.base)));
                return if goal.is_some() { Wish { goal, ..Wish::default() } } else { all };
            }
            Some(Aim::Mountain) => return all,
            Some(Aim::Ore(kind)) => return Wish { goal: self.land.as_ref().and_then(|l| l.goal(kind, v.base)), nearer: true, ..Wish::default() },
            _ => {}
        }
        let none = |t: u16| self.no_place.contains_key(&t);
        // (the first mines need mountains before anybody asks for a place for them)
        let want = |t: u16| none(t) || v.count(t) == 0;
        Wish {
            nearer: false,
            strict: false,
            ore: [want(b::COALMINE), want(b::IRONMINE), want(b::GOLDMINE), false, want(b::STONEMINE)],
            rocks: none(b::STONECUTTER) || v.has(good::STONE) < 30,
            no_rocks: v.count(b::STONECUTTER) + v.count(b::STONEMINE) == 0,
            trees: none(b::WOODCUTTER),
            gather: None,
            good_wood: 0,
            in_wood: 40,
            river: none(b::WATERWORKS),
            goal: None,
        }
    }

    pub fn land(&self) -> Option<&Land> {
        self.land.as_ref()
    }

    pub fn shore(&self) -> Option<&Shore> {
        self.shore.as_ref()
    }

    /// Whether the opening is done.
    pub fn opened(&self) -> bool {
        self.opened
    }

    fn choose(&mut self, g: &Game, v: &View, board: &mut Board) -> Option<(u16, &'static str)> {
        self.aim = None;
        // (barracks are nothing without the gold and the weapons at their door)
        if crate::ground::without_store(v).is_some() && !self.no_place.contains_key(&b::STORE) {
            return Some((b::STORE, "below the barracks"));
        }
        if v.built(b::GOLDMINE) > 0 && crate::ground::gold_stores(v) == 0 && !self.no_place.contains_key(&b::STORE) {
            return Some((b::STORE, "gold ore"));
        }
        // (weapons and gold lie about together: only the barracks are too slow)
        let both = 4;
        let armed = v.has(good::BOW) + v.has(good::SWORD);
        if armed >= both && v.has(good::GOLDBAR) >= 2 * both && v.count(b::BARRACKS) < 4 && v.built(b::BARRACKS) == v.count(b::BARRACKS) && !self.no_place.contains_key(&b::BARRACKS) {
            return Some((b::BARRACKS, "weapons and gold"));
        }
        // (the iron mines stand empty, and without their iron there will never be another pickaxe: somebody gives his)
        let dead = || v.has(good::PICKAXE) + v.has(good::IRONORE) + v.has(good::IRONBAR) == 0 && v.built(b::TOOLSMITH) > 0;
        if dead() && self.moved + 60 * SECOND < g.tick {
            let empty = v.houses.iter().any(|h| h.btype == b::IRONMINE && h.built && !h.manned);
            let works = v.houses.iter().any(|h| h.btype == b::IRONMINE && h.manned);
            if empty && !works {
                let gives = |t: u16| v.houses.iter().filter(|h| h.btype == t && h.built && h.manned).min_by_key(|h| (g.expected_of(h.id).map_or(0, |e| e.percent()), h.id)).map(|h| h.id);
                let id = if v.built(b::GOLDMINE) > 1 { gives(b::GOLDMINE) } else { gives(b::STONECUTTER).filter(|_| v.built(b::STONECUTTER) > 3) };
                if id.is_some() {
                    self.moved = g.tick;
                    self.goes = id;
                    return None;
                }
            }
        }
        // (the next stonecutter before the stones run short: everything else hangs on them)
        let most = 18;
        let begun = v.sites().filter(|h| h.btype == b::STONECUTTER).count();
        let ready = v.count(b::WOODCUTTER) >= 11 && v.count(b::SAWMILL) >= 2;
        // (whoever has no stones left only holds a pickaxe: he does not count, and gives it to a new hut at better rocks)
        let weak: Vec<Id> = if ready && self.opened {
            let idle = self.quarry.idle();
            v.houses.iter().filter(|h| h.btype == b::STONECUTTER && h.manned && idle.contains(&h.pos)).map(|h| h.id).collect()
        } else {
            Vec::new()
        };
        let short = ready && begun < 2 && v.count(b::STONECUTTER) < most + weak.len() && self.quarry.short(v);
        if short && begun == 0 && !weak.is_empty() && !self.no_place.contains_key(&b::STONECUTTER) && lacking(g, v, b::STONECUTTER, 0).is_some() && self.moved + 30 * SECOND < g.tick {
            self.moved = g.tick;
            self.goes = weak.into_iter().min_by_key(|id| (g.expected_of(*id).map_or(0, |e| e.percent()), *id));
        }
        if short && self.opened && self.no_place.contains_key(&b::STONECUTTER) {
            if let Some(next) = self.more_rocks(g, v, board) {
                return Some(next);
            }
        } else if short && lacking(g, v, b::STONECUTTER, 0).is_none() {
            if !self.no_place.contains_key(&b::STONECUTTER) {
                return Some((b::STONECUTTER, "stones"));
            }
            // (at the rocks of its own land there is no good place left: new ones)
            if let Some(tower) = self.more_land(v, 2) {
                self.aim = Some(Aim::Rocks);
                return Some(tower);
            }
        }
        // (the wood grows while the mines are built: land for the next woodcutters before their axes are ready)
        let cutters = v.count(b::WOODCUTTER) - self.groups.wanderers.len();
        if (8..16).contains(&cutters) && self.stands_first(v) {
            let ahead = 3.min(16 - cutters);
            if self.room.1 + 5 * SECOND < g.tick && let (Some(land), Some(shore)) = (&self.land, &self.shore) {
                self.room = (self.groups.room(g, v, land, shore, ahead), g.tick);
            }
            if self.room.0 < ahead && self.wood_towers < 12 && let Some(tower) = self.more_land(v, 2) {
                self.aim = Some(Aim::Wood);
                return Some(tower);
            }
        }
        if !self.opened {
            return self.open(g, v, board);
        }
        // (without any stones nothing else is begun)
        if self.dry {
            for btype in [b::STONECUTTER, b::STONEMINE] {
                let begun = v.sites().any(|h| h.btype == btype);
                if !begun && !self.no_place.contains_key(&btype) && lacking(g, v, btype, 0).is_none() && (btype == b::STONEMINE || self.quarry.rate(3, 7) < 4.) {
                    return Some((btype, "no stones"));
                }
            }
            if v.sites().any(|h| matches!(h.btype, b::STONECUTTER | b::STONEMINE)) {
                return None;
            }
            let goal = self.land.as_ref().and_then(|l| [5, 4].into_iter().filter_map(|k| l.goal(k, v.base).map(|p| (l.near_goal(p), k, p))).min_by_key(|x| (x.0, x.1)));
            self.aim = goal.map(|x| Aim::Ore(x.1));
            // (pioneers need no stones at all)
            self.dig = goal.map(|x| x.2);
            return self.more_land(v, 1).filter(|_| self.aim.is_some());
        }

        let open = |t: &dyn Fn(u16) -> bool| v.sites().filter(|h| t(h.btype)).count();
        let minute = g.tick / (60 * SECOND);
        let can = |t: u16| !self.no_place.contains_key(&t);

        // (RobS4, 31 December: 14 woodcutters before anything else. An axe that lies about waits for nobody but boards,
        // and those went into homes and towers.)
        let cutting = v.count(b::WOODCUTTER) - self.groups.wanderers.len().min(v.count(b::WOODCUTTER));
        if v.built(b::TOOLSMITH) > 0 && minute < 25 && v.spare() >= 0 {
            if v.count(b::SAWMILL) < (cutting + 1) / 3 && v.count(b::SAWMILL) < 5 && can(b::SAWMILL) && lacking(g, v, b::SAWMILL, 0).is_none() {
                return Some((b::SAWMILL, "wood"));
            }
            if cutting < 14 && can(b::WOODCUTTER) && lacking(g, v, b::WOODCUTTER, 0).is_none() {
                return Some((b::WOODCUTTER, "wood"));
            }
        }

        // beds: carriers come out of a new home
        let homes = open(&|t| b::HOMES.contains(&t));
        let inside: u32 = v.homes().map(|h| h.inside).sum();
        if v.count(b::WOODCUTTER) > 1 && v.count(b::SAWMILL) > 0 && can(b::HOME) && self.more_people(v, homes, inside) {
            return Some((b::HOME, "carriers"));
        }

        // land: when something has no place, and else now and then
        let towers = self.towers(v);
        let begun = open(&is_tower);
        let cramped = self.no_place.keys().filter(|t| !is_tower(**t)).count();
        let usual = 6 + minute as usize / 2;
        let most = usual + 4;
        // (RobS4, 2 January: from minute 23 on towers as usual again. What the rule of the start held back is made up for: one more at a time)
        let catch = usize::from(minute as i32 >= 23 && (minute as i32) < 35);
        let at_once = if cramped > 0 { 2 } else { 1 } + catch;
        // (a tower takes the stones of two huts: with few of them only if it brings some)
        let digs = v.houses.iter().any(|h| h.built && h.manned && matches!(h.btype, b::STONECUTTER | b::STONEMINE));
        let cramped = if digs && v.has(good::STONE) < 20 && !self.far_from_ore() { 0 } else { cramped };
        // (no stones and nobody who brings any: the last ones are for a tower at some rocks)
        let dry = !digs && v.has(good::STONE) < 25 && can(b::SMALL_TOWER);
        if dry && begun == 0 && v.count(b::STONECUTTER) == 0 && v.free_soldiers > 0 && !can(b::STONECUTTER) {
            return Some((b::SMALL_TOWER, "rocks"));
        }
        // (the pioneers do not wait for the towers: gold eight fields behind the border lay there for twenty minutes)
        // (while they are the only way to some ore the towers do not go for it; on their own errand they stop nobody)
        let mut beside = false;
        // (only where gold is what is missing: elsewhere they took people and boards from the weapons)
        let low = 800;
        let gold_short = Plenty::of(v) != Plenty::Gold && (!can(b::GOLDMINE) || self.land.as_ref().is_some_and(|l| l.own_ore[2] < low));
        if let Some(land) = &self.land {
            let least = [800, 400, 2000];
            let mines = [b::COALMINE, b::IRONMINE, b::GOLDMINE];
            for kind in 0..3 {
                let goal = land.any_goal(kind, v.base).filter(|_| if kind == 2 { gold_short } else { land.own_ore[kind] < least[kind] || !can(mines[kind]) });
                match (goal.map(|p| land.near_goal(p)), self.ways.get(&kind)) {
                    (Some(d), Some((had, _))) if d >= had - 2 && d <= had + 2 => {}
                    (Some(d), _) => _ = self.ways.insert(kind, (d, g.tick)),
                    (None, _) => _ = self.ways.remove(&kind),
                }
            }
            let stuck = |kind: usize| self.ways.get(&kind).is_some_and(|w| w.0 <= 24 && w.1 + 180 * SECOND < g.tick || w.0 <= 45 && self.walled.contains_key(&kind));
            let first = if v.count(b::IRONMINE) == 0 { [1, 0, 2] } else { [2, 1, 0] };
            self.dig = first.into_iter().find(|k| stuck(*k)).and_then(|k| land.any_goal(k, v.base));
            // (RobS4, 31 December: from minute 25 at the latest at least two pioneers work for gold mines, all the time)
            if self.dig.is_none() && minute >= 25 {
                self.dig = land.any_goal(2, v.base).filter(|p| land.near_goal(*p) <= 80);
                beside = true;
            }
        }
        // (gold has a place of its own, or two other towers are always under way)
        let slots = 2 + usize::from(gold_short && v.built(b::TOOLSMITH) > 0) + catch;
        // (RobS4: what lies about goes into towers for the next mines, instead of diggers standing about)
        let lies = |k: usize, t: u8| v.has(t) as i32 - v.sites().map(|h| h.lacks[k] as i32).sum::<i32>() >= 30;
        let rich = v.idle_diggers >= 6 && lies(0, good::BOARD) && lies(1, good::STONE);
        if begun < slots && can(b::SMALL_TOWER) && v.free_soldiers as usize > self.empty && let Some(land) = &self.land {
            let wants = [(1, b::IRONMINE, 400), (0, b::COALMINE, 800), (2, b::GOLDMINE, 2000)];
            let few = 100 > land.own_rocks && v.built(b::STONEMINE) < 2;
            let rocks = [(5usize, b::STONECUTTER, 0), (4, b::STONEMINE, 0)].into_iter().filter(|x| few && (x.0 == 5 || !can(b::STONEMINE)));
            let wants = wants.into_iter().filter(|x| !self.walled.contains_key(&x.0));
            let wants = rocks.filter(|_| begun < 2).chain(wants.filter(|x| begun < 2 || x.0 == 2 || rich).filter(|(kind, mine, least)| land.own_ore[*kind] < *least || !can(*mine)));
            let goal = wants.filter_map(|(kind, ..)| land.goal(kind, v.base).map(|p| (kind, p))).find(|_| self.dig.is_none() || beside);
            if let Some((kind, p)) = goal && !v.sites().any(|h| is_tower(h.btype) && h.pos.dist(p) < land.near_goal(p) + 24) {
                self.aim = Some(Aim::Ore(kind));
                return Some((b::SMALL_TOWER, "ore"));
            }
        }

        if v.free_soldiers as usize > self.empty && begun < at_once && (towers < usual || cramped > 0 && towers < most) && can(b::SMALL_TOWER) {
            return Some((b::SMALL_TOWER, "land"));
        }

        let smith = v.built(b::TOOLSMITH) > 0;
        // (RobS4, 2 January: what the stones a minute ask for decides about the stone mines, see `more_rocks`)
        let mines = if self.dry { 1 + v.built(b::STONEMINE) } else { 0 };
        // (RobS4, 2 January: from minute 55 on the stones of the next quarter of an hour are looked at, and where they will not do
        // there is one stone mine after the other, with the bread for it)
        let check = 55;
        let mines = if minute as i32 >= check && v.has(good::STONE) < 30 && !v.sites().any(|h| h.btype == b::STONEMINE) && self.quarry.lacking(v, 5, 15) > 2.0 { mines.max((v.count(b::STONEMINE) + 1).min(5)) } else { mines };
        if v.count(b::STONECUTTER) > 0 && v.count(b::WOODCUTTER) >= 4 && v.count(b::STONEMINE) < mines.min(9) && can(b::STONEMINE) {
            if lacking(g, v, b::STONEMINE, 0).is_none() {
                return Some((b::STONEMINE, "stones"));
            }
        }
        // (a planted tree takes four and a half minutes: the new wood has to be there when the old one is gone)
        let early = 8;
        if v.count(b::FORESTER) < early.min(self.foresters(v)) && !self.no_place.contains_key(&b::FORESTER) {
            return Some((b::FORESTER, "young wood"));
        }
        // (wood first: it carries all the rest)
        let mines = v.count(b::COALMINE) > 0 && v.count(b::IRONMINE) > 0;
        if mines && let Some(next) = self.only_wood(g, v, board) {
            return Some(next);
        }
        // (land for houses where a few trees stand)
        let wanderers = self.groups.wanderers.len() + usize::from(self.groups.wanderer_at.is_some());
        if v.count(b::WOODCUTTER) - self.groups.wanderers.len() >= 15 && wanderers < 2 && self.cleared <= g.tick && lacking(g, v, b::WOODCUTTER, 0).is_none() {
            return Some((b::WOODCUTTER, CLEARING));
        }
        let plenty = Plenty::of(v);
        // (RobS4, 31 December: whoever has two stone mines builds two farms, a mill and two bakeries for them)
        let fed = v.count(b::STONEMINE) >= 2 && v.count(b::BAKERY) >= 2;
        // (two iron smelters to three weaponsmiths, one more smelter for the tools)
        let smiths = (v.count(b::SMELTIRON).max(1) - 1) * 3 / 2 + 1;
        if let Some(next) = self.bows_for_gold(g, v) {
            return Some(next);
        }
        let few_mines = v.count(b::FARM) < 5 && minute < 27 && !self.no_place.contains_key(&b::FARM);
        if let Some(btype) = self.food(g, v, fed) {
            match lacking(g, v, btype, if smith { 2 } else { 0 }) {
                None => return Some((btype, "food for the mines")),
                Some(tool) => board.say(News::NoTool(btype, tool), g.tick + 10 * SECOND),
            }
        }
        // (all of the wood before the first farm, as long as no boards lie about)
        let wood_only = v.count(b::SAWMILL) < 6 && minute < 20 && v.has(good::BOARD) < 15;
        // (RobS4, 2 January: from minute 30 on it goes for the gold even harder: two mines at a time wherever one finds a place)
        let hard = 30;
        if minute as i32 >= hard && !few_mines && v.built(b::SMELTGOLD) > 0 && v.has(good::GOLDORE) < 10 && v.count(b::GOLDMINE) < v.count(b::FISHER) * 3 && v.sites().filter(|h| h.btype == b::GOLDMINE).count() < 2 && !self.no_place.contains_key(&b::GOLDMINE) && lacking(g, v, b::GOLDMINE, 1).is_none() {
            return Some((b::GOLDMINE, "gold before all else"));
        }
        if let Some(next) = self.push_heavy(g, v, minute as i32, board) {
            return Some(next);
        }
        if let Some(next) = self.clear_store(g, v, minute as i32, board) {
            return Some(next);
        }
        for (i, stage) in STAGES.iter().enumerate() {
            for &(btype, n) in stage.wants {
                let n = match btype {
                    b::STONECUTTER => 1,
                    b::FORESTER => self.foresters(v),
                    // (a sawmill takes in three logs before it gives the first board: not before its woodcutters are there)
                    b::SAWMILL if v.count(b::WOODCUTTER) < 14 => n.min((v.count(b::WOODCUTTER) + 1) / 3),
                    b::FARM | b::BAKERY if six_farms(v) => n + 1,
                    _ => n,
                };
                let has = if b::HOMES.contains(&btype) { v.homes().count() } else if btype == b::WOODCUTTER { v.count(btype) - self.groups.wanderers.len() } else { v.count(btype) };
                // (nothing else before the first boards are sure to come)
                let first = [b::WOODCUTTER, b::STONECUTTER, b::FORESTER].contains(&btype) || btype == b::SAWMILL && v.count(b::SAWMILL) == 0 || btype == b::HOME;
                if v.count(b::WOODCUTTER) < 3 && !first {
                    continue;
                }
                // (nor more than the least as long as nobody brings stones)
                if v.count(b::STONECUTTER) + v.count(b::STONEMINE) == 0 {
                    continue;
                }
                // (who works up what a mine brings waits for the mine)
                let n = match btype {
                    b::SMELTGOLD => n.min(v.count(b::GOLDMINE)).min(gold_smelters(g, v)),
                    b::SMELTIRON => n.min(v.count(b::IRONMINE) + 1),
                    b::WEAPONSMITH => n.min(smiths),
                    b::BARRACKS => n.min(1 + v.built(b::WEAPONSMITH) / 2),
                    _ => n,
                };
                // (RobS4, 31 December: fishers after the fifth sawmill, and only one mine for coal and one for iron before the five farms)
                let n = match btype {
                    b::FISHER if v.count(b::SAWMILL) < 5 => 0,
                    // (RobS4: the farms after the fifth sawmill, too, and the woodcutters for them before the fourth)
                    _ if wood_only && !matches!(btype, b::WOODCUTTER | b::FORESTER | b::SAWMILL | b::STONECUTTER | b::STONEMINE | b::TOOLSMITH) && !(matches!(btype, b::SMELTIRON | b::COALMINE | b::IRONMINE) && v.count(btype) == 0) && !b::HOMES.contains(&btype) => 0,
                    b::SAWMILL if v.count(b::WOODCUTTER) < 14 && !self.no_place.contains_key(&b::WOODCUTTER) && minute < 18 => n.min(3),
                    b::COALMINE | b::IRONMINE | b::GOLDMINE if few_mines => n.min(usize::from(btype != b::GOLDMINE)),
                    _ => n,
                };
                if has >= n || self.no_place.contains_key(&btype) {
                    continue;
                }
                // (more gold is no use without weapons, nor more weapons without gold)
                let spare = match btype {
                    b::SMELTGOLD | b::GOLDMINE => plenty == Plenty::Gold,
                    b::WEAPONSMITH | b::SMELTIRON | b::IRONMINE => plenty == Plenty::Weapons,
                    _ => false,
                };
                if spare {
                    continue;
                }
                if let Some(tool) = lacking(g, v, btype, if smith { 2 } else { 0 }) {
                    board.say(News::NoTool(btype, tool), g.tick + 10 * SECOND);
                    continue;
                }
                self.stage = i;
                return Some((btype, stage.name));
            }
        }
        self.stage = STAGES.len();
        self.grow(g, v, board)
    }

    /// RobS4, 1 January: the weaponsmiths have to grow with the gold. Where bars of gold lie about and the barracks wait
    /// for bows, the weakest link of the iron begins next, whatever the plan says.
    fn bows_for_gold(&self, g: &Game, v: &View) -> Option<(u16, &'static str)> {
        let much = 8;
        if g.tick < 40 * 60 * SECOND || v.count(b::SMELTIRON) < 1 || v.has(good::GOLDBAR) < much || v.has(good::BOW) + v.has(good::SWORD) >= 5 {
            return None;
        }
        let n = |t: u16| v.count(t) as f32;
        let begun = |t: u16| v.count(t) - v.built(t);
        // (two bars a soldier; the smelters stand still a part of the time, and what lies there is to be gone in ten minutes)
        let wanted = (v.built(b::SMELTGOLD) as f32 * 2.8 * 0.75 + v.has(good::GOLDBAR) as f32 / 10.0) / 2.0;
        let ore: f32 = v.houses.iter().filter(|h| h.btype == b::IRONMINE).filter_map(|h| g.expected_at(v.player, b::IRONMINE, h.pos, (0, 0))).map(|e| e.percent() as f32 / 100.0 * 840.0 / 123.0 * 0.85).sum::<f32>() + v.has(good::IRONORE) as f32 / 10.0;
        // (the toolsmith takes half a bar a minute)
        let links = [(ore - 0.5, b::IRONMINE), (n(b::SMELTIRON) * 2.6 - 0.5, b::SMELTIRON), (n(b::WEAPONSMITH) * 1.9, b::WEAPONSMITH)];
        let mut short: Vec<(f32, u16)> = links.into_iter().filter(|(makes, t)| *makes < wanted && begun(*t) < 2 && !self.no_place.contains_key(t) && lacking(g, v, *t, 2).is_none()).collect();
        short.sort_by(|a, b| a.0.total_cmp(&b.0));
        let next = short.first()?.1;
        if next != b::IRONMINE && v.has(good::COAL) < 4 {
            return (begun(b::COALMINE) < 2 && !self.no_place.contains_key(&b::COALMINE) && lacking(g, v, b::COALMINE, 2).is_none()).then_some((b::COALMINE, "coal for the bows"));
        }
        Some((next, "bows for the gold that lies there"))
    }

    /// Whatever is held up, there is always something to build: the house whose work limits the number of the best
    /// soldiers. A weaponsmith needs 390 ticks, an iron smelter 283, a gold smelter 301 (and there are two bars
    /// to a weapon), a mine 123 for each attempt. That makes 8 iron smelters to 11 weaponsmiths and 17 gold
    /// smelters, just as RobS4 plays it, and one iron smelter more for the tools.
    fn grow(&mut self, g: &Game, v: &View, board: &mut Board) -> Option<(u16, &'static str)> {
        if v.count(b::BARRACKS) == 0 {
            return None;
        }
        // (only with what the plan leaves over, or it is late for everything)
        let over = 25;
        if v.has(good::BOARD) < over || v.has(good::STONE) < over || v.idle_diggers < 6 {
            return None;
        }
        // (first what the lying goods ask for, and what is left over goes into the next block)
        let after = self.after_gold(g, v);
        let much = 35;
        let left = v.has(good::BOARD) >= much && v.has(good::STONE) >= much;
        after.or_else(|| left.then(|| self.flow(g, v, board)).flatten())
    }

    /// RobS4, 31 December: it decides by itself what has to begin now, so that everything starts to work just in time.
    /// All rates are goods a minute with everything counted that is there or being built, for whatever is begun now works
    /// about five minutes later; what lies about is used up within that time.
    fn flow(&self, g: &Game, v: &View, board: &mut Board) -> Option<(u16, &'static str)> {
        let n = |t: u16| v.count(t) as f32;
        let lies = |t: u8| v.has(t) as f32 / 8.0;
        // (what a mine finds, a house works up)
        let finds = |t: u16, usual: f32| n(t) * usual;
        let gold_ore = finds(b::GOLDMINE, 1.7) + lies(good::GOLDORE);
        let iron_ore = finds(b::IRONMINE, 2.3) + lies(good::IRONORE);
        let (melts_gold, melts_iron, forges) = (2.8, 3.0, 2.15);
        let iron = iron_ore.min(n(b::SMELTIRON) * melts_iron) + lies(good::IRONBAR) - 0.5;
        let gold = gold_ore.min(n(b::SMELTGOLD) * melts_gold) + lies(good::GOLDBAR);
        let arms = iron.min(n(b::WEAPONSMITH) * forges) + lies(good::BOW);
        let burns = gold_ore.min(n(b::SMELTGOLD) * melts_gold) + iron_ore.min(n(b::SMELTIRON) * melts_iron) + iron.min(n(b::WEAPONSMITH) * forges);
        let coal = finds(b::COALMINE, 3.9) + lies(good::COAL);
        // (one more finds work for most of its time)
        let part = 0.6;
        let works = |flow: f32, t: u16, each: f32| flow >= (n(t) + part) * each;
        let mut all: Vec<u16> = Vec::new();
        if works(iron, b::WEAPONSMITH, forges) && arms <= gold / 2.0 + 2.0 {
            all.push(b::WEAPONSMITH);
        }
        if works(iron_ore, b::SMELTIRON, melts_iron) {
            all.push(b::SMELTIRON);
        }
        if v.count(b::SMELTGOLD) < gold_smelters(g, v) {
            all.push(b::SMELTGOLD);
        }
        if n(b::BARRACKS) < 1.0 + (v.built(b::WEAPONSMITH) / 2) as f32 && n(b::WEAPONSMITH) > 0.0 {
            all.push(b::BARRACKS);
        }
        if coal < burns * 1.15 {
            all.push(b::COALMINE);
        }
        // (food for the mines there will be: bread for coal and stone, fish for gold, meat for iron)
        let bakers = (n(b::COALMINE) + n(b::STONEMINE)) * 0.48 - lies(good::BREAD);
        let ranches = n(b::IRONMINE) * 0.6 - lies(good::MEAT);
        let fishers = n(b::GOLDMINE) - lies(good::FISH);
        let farms = n(b::BAKERY).max(bakers) + n(b::RANCH).max(ranches);
        let short = |t: u16, wants: f32| n(t) + 0.4 < wants;
        for (t, wants) in [(b::FARM, farms), (b::WATERWORKS, waterworks_by_ticks(g, v) as f32), (b::MILL, mills_for(v.count(b::BAKERY).max(1)) as f32), (b::SLAUGHTER, (n(b::RANCH) / 3.0).ceil()), (b::RANCH, ranches), (b::BAKERY, bakers.min(n(b::FARM))), (b::FISHER, fishers)] {
            if short(t, wants) {
                all.push(t);
            }
        }
        // (hungry miners bring nothing: no more mines than there is food for, and food only as far as the water goes)
        let (brings, drinks) = water_a_minute(g, v);
        let wet = (brings / drinks.max(0.1)).min(1.0);
        if self.no_place.contains_key(&b::WATERWORKS) && wet < 1.0 {
            all.retain(|t| !matches!(*t, b::FARM | b::BAKERY | b::RANCH | b::MILL));
        }
        let bread = n(b::BAKERY) * wet / 0.48 + 9.0;
        let meat = (n(b::RANCH) * wet).min(n(b::SLAUGHTER) * 3.0) / 0.6 + 1.5;
        if n(b::COALMINE) + n(b::STONEMINE) >= bread {
            all.retain(|t| *t != b::COALMINE);
        }
        // (then more ore, whatever there is less of for a soldier)
        if gold / 2.0 <= arms.max(iron) || self.no_place.contains_key(&b::IRONMINE) {
            all.push(b::GOLDMINE);
        }
        if iron <= gold / 2.0 * 1.2 + 1.0 && n(b::IRONMINE) < meat {
            all.push(b::IRONMINE);
        }
        all.push(b::GOLDMINE);
        let at_once = 2;
        all.into_iter().filter(|t| !self.no_place.contains_key(t) && v.sites().filter(|h| h.btype == *t).count() < at_once).find(|t| {
            let tool = lacking(g, v, *t, if v.built(b::TOOLSMITH) > 0 { 2 } else { 0 });
            if let Some(tool) = tool {
                board.say(News::NoTool(*t, tool), g.tick + 10 * SECOND);
            }
            tool.is_none()
        }).map(|t| (t, "just in time"))
    }

    /// RobS4, 2 January: from minute 38 on the heavy industry goes ahead, also where its mines do not stand yet: up to thirteen
    /// gold smelters, seven iron smelters and nine weaponsmiths, always what is farthest behind, a few at a time. The rest of
    /// the material goes into the mines beside them.
    fn push_heavy(&self, g: &Game, v: &View, minute: i32, board: &mut Board) -> Option<(u16, &'static str)> {
        let from = 38;
        if minute < from || v.built(b::TOOLSMITH) == 0 || v.count(b::GOLDMINE) < 2 || v.count(b::IRONMINE) < 2 {
            return None;
        }
        let mut wants = vec![(b::SMELTGOLD, 13), (b::WEAPONSMITH, 9), (b::SMELTIRON, 7)];
        if v.sites().filter(|h| wants.iter().any(|x| x.0 == h.btype)).count() >= 3 {
            return None;
        }
        wants.retain(|x| v.count(x.0) < x.1 && !self.no_place.contains_key(&x.0));
        wants.sort_by_key(|x| v.count(x.0) * 1000 / x.1);
        wants.into_iter().find(|x| {
            let tool = lacking(g, v, x.0, 2);
            if let Some(tool) = tool {
                board.say(News::NoTool(x.0, tool), g.tick + 10 * SECOND);
            }
            tool.is_none()
        }).map(|x| (x.0, "heavy industry first"))
    }

    /// RobS4, 2 January: from about minute 37 on the gold ore in the store is to be worked off as well. So there are some
    /// more gold smelters and coal mines than the mines alone would ask for, and the weapons that belong to them.
    fn clear_store(&self, g: &Game, v: &View, minute: i32, board: &mut Board) -> Option<(u16, &'static str)> {
        let (from, heap) = (37, 12);
        // (ore lies at the smelters as well, up to eight each; two or three of them are just what one works with)
        let stored = crate::pioneers::all_gold_ore(g, v).saturating_sub(v.count(b::SMELTGOLD) as u32 * 3);
        let ore = stored + v.has(good::GOLDBAR);
        if minute < from || v.built(b::SMELTGOLD) == 0 || ore < heap {
            return None;
        }
        let n = |t: u16| v.count(t) as f32;
        let more = (stored / heap).min(4) as usize;
        let steady = gold_smelters(g, v).saturating_sub((v.has(good::GOLDORE) as usize / 15).min(2));
        let melts = if stored >= heap { steady + more } else { v.count(b::SMELTGOLD) };
        // (two bars of gold for each weapon, and what lies there within ten minutes)
        let smiths = ((v.count(b::SMELTGOLD).max(melts.min(v.count(b::SMELTGOLD) + 1)) as f32 * 2.8 + v.has(good::GOLDBAR) as f32 / 10.0) / 2.0 / 2.15).ceil() as usize;
        let iron = (smiths as f32 * 2.15 / 3.0).ceil() as usize;
        let burns = n(b::SMELTGOLD) * 2.8 + n(b::SMELTIRON) * 3.0 + n(b::WEAPONSMITH) * 2.15;
        let fed = n(b::BAKERY) / 0.48 + 6.0;
        let coal = n(b::COALMINE) * 3.9 < burns * 1.1 && v.has(good::COAL) < 25 && n(b::COALMINE) + n(b::STONEMINE) < fed;
        // (gold lies about for want of weapons, and smelters and smiths wait for iron ore: then it is the iron mines that are too few)
        let dug: f32 = v.houses.iter().filter(|h| h.btype == b::IRONMINE).filter_map(|h| g.expected_at(v.player, b::IRONMINE, h.pos, (0, 0))).filter(|e| e.ticks > 0).map(|e| 840.0 / e.ticks as f32).sum();
        let asked = (n(b::SMELTGOLD) * 2.8 + v.has(good::GOLDBAR) as f32 / 10.0) / 2.0;
        let starved = v.has(good::IRONORE) + v.has(good::IRONBAR) < 8 && v.has(good::BOW) < 6;
        let iron_mine = starved && dug * 0.9 < asked;
        let wants = [
            (b::IRONMINE, iron_mine),
            (b::COALMINE, coal),
            (b::SMELTGOLD, v.count(b::SMELTGOLD) < melts),
            (b::WEAPONSMITH, v.count(b::WEAPONSMITH) < smiths && v.has(good::BOW) < 6),
            (b::SMELTIRON, v.count(b::SMELTIRON) < iron && v.has(good::IRONBAR) < 6),
        ];
        wants.into_iter().filter(|x| x.1 && !self.no_place.contains_key(&x.0) && v.sites().filter(|h| h.btype == x.0).count() < 2).find(|x| {
            let tool = lacking(g, v, x.0, 2);
            if let Some(tool) = tool {
                board.say(News::NoTool(x.0, tool), g.tick + 10 * SECOND);
            }
            tool.is_none()
        }).map(|x| (x.0, "works off the store"))
    }

    /// The plan is done: from now on everything follows the gold. New gold mines wherever there is a place (the towers
    /// go on looking for one), and of all the rest one house at a time, where something is short.
    fn after_gold(&self, g: &Game, v: &View) -> Option<(u16, &'static str)> {
        let has = |t: u8| v.has(t) as i32;
        let n = |t: u16| v.count(t) as i32;
        let plenty = Plenty::of(v);
        let mut all: Vec<u16> = vec![b::GOLDMINE];
        if has(good::GOLDORE) > 10 && plenty != Plenty::Gold {
            all.push(b::SMELTGOLD);
        }
        if plenty == Plenty::Gold {
            all.push(if has(good::IRONBAR) > 6 { b::WEAPONSMITH } else if has(good::IRONORE) > 8 { b::SMELTIRON } else { b::IRONMINE });
        }
        if has(good::COAL) < 6 {
            // (hungry miners bring nothing: one bakery feeds two and a half mines, one mill six, one farm two and a half)
            let eat = n(b::COALMINE) + n(b::STONEMINE);
            if has(good::BREAD) < 3 && n(b::BAKERY) * 5 < eat * 2 {
                all.push(if n(b::FARM) < n(b::BAKERY) + 2 { b::FARM } else if n(b::MILL) * 5 < n(b::BAKERY) * 2 { b::MILL } else { b::BAKERY });
            }
            all.push(b::COALMINE);
        }
        if has(good::FISH) < 3 && n(b::FISHER) < n(b::GOLDMINE) {
            all.push(b::FISHER);
        }
        let at_once = |t: u16| if t == b::GOLDMINE { 3 } else { 1 };
        let free = |t: &u16| !self.no_place.contains_key(t) && v.sites().filter(|h| h.btype == *t).count() < at_once(*t) && lacking(g, v, *t, 0).is_none();
        all.into_iter().find(free).map(|t| (t, "after the gold"))
    }

    /// RobS4, 31 December: after the first block of heavy industry the food grows beside it, step by step: always a farm
    /// with a bakery and the mills and waterworks that belong to them, up to eight bakeries, and a few fishers.
    fn food(&self, g: &Game, v: &View, fed: bool) -> Option<u16> {
        let n = |t: u16| v.count(t);
        // (RobS4, 2 January: the third ranch by minute 60, and from minute 55 on when there are boards and stones for it)
        let third = 55;
        let minute = self.now / (60 * SECOND);
        let much = v.has(good::BOARD) >= 12 && v.has(good::STONE) >= 12;
        if (minute >= third + 5 || minute >= third && much) && n(b::RANCH) == 2 && !self.no_place.contains_key(&b::RANCH) {
            return Some(b::RANCH);
        }
        // (RobS4, 2 January: six farms for four bakeries at the start, then the heavy industry, and the last two bakeries only
        // when there are ten gold smelters)
        let six = usize::from(six_farms(v));
        if n(b::BAKERY) < 3 + six || n(b::FARM) < 5 + six {
            return None;
        }
        let heavy = n(b::SMELTIRON) + gold_stage(v) + n(b::WEAPONSMITH);
        let more = heavy.saturating_sub(10) / 2 + if fed { 2 } else { 0 };
        // (the bakeries for the stone mines come on top)
        let stone = n(b::STONEMINE) / 2;
        // (RobS4, 2 January: from the minute on in which the heavy industry goes ahead, the bread grows to eight bakeries beside it,
        // out of what that leaves)
        let beside = minute >= 38;
        // (or only out of real surplus, when no site of the heavy industry waits for anything)
        let heavy_site = |t: u16| matches!(t, b::SMELTGOLD | b::SMELTIRON | b::WEAPONSMITH | b::GOLDMINE | b::IRONMINE | b::COALMINE);
        let lies = 12;
        let surplus = v.has(good::BOARD) >= lies && v.has(good::STONE) >= lies * 3 / 5 && !v.sites().any(|h| heavy_site(h.btype) && h.lacks != [0, 0]);
        let beside = beside && surplus;
        let left = surplus || much || v.sites().filter(|h| matches!(h.btype, b::SMELTGOLD | b::SMELTIRON | b::WEAPONSMITH)).count() >= 3;
        let more = if beside { if left { 5 } else { more.min((n(b::BAKERY) - 3).max(six)) } } else { more.max(six).min(if n(b::SMELTGOLD) >= 10 { 5 } else { 3 }) };
        let more = more.min(5) + stone;
        // (when all bakeries stand, a third ranch, which the one slaughterhouse still manages, and a farm for it)
        let sheep = usize::from(v.built(b::BAKERY) >= 8 || n(b::RANCH) >= 3);
        // (RobS4, 2 January: nor may the fish be forgotten later on, so the fishers go with the gold mines)
        let shoals = if v.built(b::GOLDMINE) >= 8 { n(b::GOLDMINE) * 50 / 100 } else { 0 };
        let wants = [(b::WATERWORKS, waterworks_by_ticks(g, v)), (b::MILL, mills_for(n(b::BAKERY))), (b::FARM, 5 + more + sheep), (b::BAKERY, 3 + more), (b::RANCH, 2 + sheep), (b::SLAUGHTER, n(b::RANCH).div_ceil(3)), (b::FISHER, (4 + more / 2).max(shoals))];
        let begun = |t: u16| v.sites().any(|h| h.btype == t);
        // (grain comes eight and a half minutes after a farm is begun, bread less than six after a bakery is)
        let grown = v.built(b::FARM) >= n(b::BAKERY) + 3 + sheep;
        // (one farm with one bakery, and then the next)
        wants.into_iter().find(|(t, most)| n(*t) < *most && !begun(*t) && !self.no_place.contains_key(t) && (*t != b::FARM || n(b::FARM) < n(b::BAKERY) + 3 + sheep) && (*t != b::BAKERY || grown)).map(|x| x.0)
    }

    /// No stones are left and hardly any come: then those that lie at other sites are for whoever brings new ones.
    fn rescue(&mut self, v: &View, orders: &mut Vec<Command>) -> bool {
        let brings = |t: u16| matches!(t, b::STONECUTTER | b::STONEMINE);
        self.dry = v.has(good::STONE) == 0 && self.opened && self.quarry.rate(0, 5) + 2. * v.houses.iter().filter(|h| h.btype == b::STONEMINE && h.manned).count() as f64 <= 2.;
        if !self.dry {
            return false;
        }
        // (one site after the other gives back what it has, the one with the most stones first; the towers bring new land)
        let waits = v.sites().any(|h| brings(h.btype) && h.lacks[1] > 0) || !v.sites().any(|h| brings(h.btype));
        if !waits || self.moved + 20 * SECOND >= self.now {
            return false;
        }
        let tower = v.sites().filter(|h| is_tower(h.btype)).min_by_key(|h| (h.lacks[1], h.uid)).map(|h| h.uid);
        let others = v.sites().filter(|h| !brings(h.btype) && Some(h.uid) != tower && h.lacks[1] > 0);
        // (then a house nobody misses: a sawmill while the boards lie about, or an empty home)
        let spare = || v.houses.iter().filter(|h| h.built && self.moved + 90 * SECOND < self.now && (h.btype == b::SAWMILL && v.has(good::BOARD) > 25 && v.built(b::SAWMILL) > 2 || b::HOMES.contains(&h.btype) && h.inside == 0 && v.spare() > 20)).max_by_key(|h| h.uid);
        if let Some(h) = others.min_by_key(|h| (h.lacks[1], h.uid)).or_else(spare) {
            self.moved = self.now;
            orders.push(Command::Demolish { id: h.id });
            return true;
        }
        false
    }

    /// The first 8 woodcutters and 3 sawmills are there, and the smelter and the toolsmith have begun.
    fn stands_first(&self, v: &View) -> bool {
        v.count(b::TOOLSMITH) > 0 && v.count(b::SMELTIRON) > 0
    }

    /// The place of a home that is gone, for the next one.
    fn level_again(&self, g: &Game, v: &View, btype: u16) -> Option<Pos> {
        if btype != b::HOME {
            return None;
        }
        self.torn_at.iter().copied().find(|p| g.check_build(v.player, btype, *p).is_some())
    }

    /// Whether the next home is due. RobS4, 31 December: the third comes while the wood is being built up and the
    /// fourth right after it, those that are gone again included. The farms begin with about 90 carriers, with the
    /// other houses for the food there are 120, and just before the heavy industry more than 200. Later on there
    /// is always somebody free, and the more the farther all the ways become.
    fn more_people(&self, v: &View, begun: usize, inside: u32) -> bool {
        // (so many come out of a medium home)
        let coming = inside as i32 + begun as i32 * 20;
        let (all, spare) = (v.carriers as i32 + coming, v.spare() + coming);
        let (goal, least, most) = if v.count(b::FARM) == 0 || v.count(b::WOODCUTTER) < 14 && !self.no_place.contains_key(&b::WOODCUTTER) {
            let homes = 3 + usize::from(v.count(b::WOODCUTTER) >= 14);
            if self.homes(v) >= homes && v.spare() + coming > 0 {
                return false;
            }
            (0, 10, 1)
        } else if v.count(b::BAKERY) == 0 {
            (90, 15, 2)
        } else if v.count(b::GOLDMINE) < 4 {
            (130, 35, 2)
        } else if gold_stage(v) < 5 {
            (200, 100, 4)
        } else {
            // (RobS4, 2 January: and those who are free grow in number with the town, or there are none left later on)
            // (not before minute 40 to 45, the homes would be missed elsewhere)
            let per = if self.now >= 45 * 60 * SECOND { 150 } else { 0 };
            let large = v.houses.len() as i32 * per / 100;
            (200, 170.max(large), 4 + usize::from(per > 0) * 2)
        };
        (all < goal || spare < least) && begun < most
    }

    fn homes(&self, v: &View) -> usize {
        v.homes().count() + self.torn
    }

    /// All towers it has built, also those that are gone again.
    fn towers(&self, v: &View) -> usize {
        v.houses.iter().filter(|h| is_tower(h.btype)).count() + self.towers_torn
    }

    /// A tower has done its work once a soldier was in it: the land stays, and half of its material and
    /// the soldier come back. Only the tower of the start stays, and those with enemies near by.
    fn leave_towers(&mut self, g: &Game, v: &View, orders: &mut Vec<Command>) {
        let towers = || v.houses.iter().filter(|h| h.built && is_tower(h.btype));
        let kept = self.kept.get_or_insert_with(|| towers().map(|h| h.uid).collect());
        let done = |h: &&crate::view::House| !kept.contains(&h.uid) && g.mil.towers.get(&h.id).is_some_and(|t| t.occupied);
        for h in towers().filter(done).filter(|h| crate::watch::far_from_enemies(g, v.player, h.pos)) {
            self.towers_torn += 1;
            // (new land: whatever had no good place is looked for again at once)
            self.no_place.clear();
            self.land = None;
            orders.push(Command::Demolish { id: h.id });
        }
    }

    /// The opening: strictly one after the other. Only what has no place is left out for a while.
    fn open(&mut self, g: &Game, v: &View, board: &mut Board) -> Option<(u16, &'static str)> {
        let mut left_out = false;
        let smith_begun = v.count(b::TOOLSMITH) > 0 && v.count(b::SMELTIRON) > 0;
        // (on to the mountain early, or the toolsmith stands still once the ore of the start is gone)
        if self.towers(v) >= 3 && self.far_from_ore() && g.tick > 420 * SECOND && v.count(b::WOODCUTTER) >= 8 && v.count(b::SAWMILL) >= 3 && let Some(tower) = self.more_land(v, 2) {
            self.aim = Some(Aim::Mountain);
            return Some(tower);
        }
        // (from then on the stones are for the cheap huts of the woodcutters, before homes and more towers)
        let toolsmith_done = smith_begun && !v.sites().any(|h| h.btype == b::TOOLSMITH && (h.to_level > 0 || h.lacks != [0, 0]));
        if toolsmith_done && v.count(b::STONECUTTER) >= 2 && let Some(next) = self.only_wood(g, v, board) {
            return Some(next);
        }
        for &(btype, n, aim) in OPENING {
            let n = match btype {
                // (the first boards are for the sawmills and woodcutters; most of the foresters come right after them)
                b::FORESTER if v.count(b::SAWMILL) < 3 || v.count(b::WOODCUTTER) < 8 => self.foresters(v).min(2),
                b::FORESTER => self.foresters(v),
                b::SAWMILL => n.min(sawmills(v)),
                _ => n,
            };
            let has = match btype {
                b::HOME => self.homes(v),
                t if is_tower(t) => self.towers(v),
                t => v.count(t),
            };
            if has >= n {
                continue;
            }
            // (a home costs as many stones as three woodcutters: what waits for land keeps them)
            let hut = (v.count(b::WOODCUTTER) as i32) < 8;
            if btype == b::HOME && hut && has >= 1 {
                continue;
            }
            // (beds for people nobody needs yet would take the stones of three huts)
            let coming = |h: &crate::view::House| if h.built { h.inside as i32 } else { 20 };
            if btype == b::HOME && has > 0 && v.count(b::WOODCUTTER) < 14 && v.spare() + v.homes().map(coming).sum::<i32>() >= 20 {
                continue;
            }
            if self.no_place.contains_key(&btype) {
                // (the row of woodcutters has come to the border: a tower takes in more of the wood)
                if btype == b::WOODCUTTER && self.wood_towers < if v.count(btype) < 3 { 2 } else { 9 } {
                    if let Some(tower) = self.more_land(v, 3) {
                        self.aim = Some(Aim::Wood);
                        return Some(tower);
                    }
                }
                // (stonecutters stand right at the rocks: a tower takes them in)
                if btype == b::STONECUTTER {
                    if let Some(tower) = self.more_land(v, 2) {
                        self.aim = Some(Aim::Rocks);
                        return Some(tower);
                    }
                }
                // (a tower that is being built brings the wood or the rocks for it: meanwhile the next ones)
                // (and without any place at all it goes on after a while)
                let hope = v.sites().any(|h| is_tower(h.btype)) || g.tick < PATIENCE;
                left_out |= !is_tower(btype) && !matches!(btype, b::SMELTIRON | b::TOOLSMITH | b::STONECUTTER) && hope;
                continue;
            }
            // (RobS4, 30 December: first the 8 woodcutters and 3 sawmills stand, and only then come the smelter and
            // the toolsmith. Where the land has no room for so many it goes on after a while all the same.)
            if matches!(btype, b::SMELTIRON | b::TOOLSMITH) && g.tick < 16 * 60 * SECOND {
                // (2 January: not until they stand, only until all boards and stones have come to them)
                let has = |t: u16| v.houses.iter().filter(|h| h.btype == t && (h.built || h.lacks == [0, 0])).count();
                if has(b::WOODCUTTER) < 8 || has(b::SAWMILL) < 3 {
                    self.waits = "wood first";
                    return if v.count(b::WOODCUTTER) < 8 { self.more_land(v, 1) } else { None };
                }
            }
            // (the tools of the start are used up before anybody makes new ones)
            // (one or two woodcutters without a good place are made up for later)
            let enough = v.count(b::WOODCUTTER) >= 6;
            if left_out && !enough && matches!(btype, b::SMELTIRON | b::TOOLSMITH) {
                self.waits = "land";
                return self.more_land(v, 1);
            }
            if let Some(tool) = lacking(g, v, btype, 0) {
                board.say(News::NoTool(btype, tool), g.tick + 10 * SECOND);
                continue;
            }
            // (what comes after the toolsmith does not take its diggers and boards away)
            if smith_begun && v.sites().any(|h| h.btype == b::TOOLSMITH && (h.to_level > 0 || h.lacks != [0, 0])) {
                self.waits = "toolsmith";
                return None;
            }
            self.aim = Some(aim);
            return Some((btype, "opening"));
        }
        // (without a toolsmith there is no going on)
        self.opened = v.count(b::TOOLSMITH) > 0;
        // (something had no place: new land)
        if self.opened { None } else { self.more_land(v, 1) }
    }

    /// The wood as far as it goes: up to 14 woodcutters and 5 sawmills.
    fn only_wood(&mut self, g: &Game, v: &View, board: &mut Board) -> Option<(u16, &'static str)> {
        let wants = [(b::FORESTER, self.foresters(v)), (b::WOODCUTTER, 11), (b::SAWMILL, 4), (b::WOODCUTTER, 14), (b::SAWMILL, 5)];
        for (btype, n) in wants {
            if v.count(btype) >= n {
                continue;
            }
            if self.no_place.contains_key(&btype) {
                if btype == b::WOODCUTTER && self.wood_towers < 9 && let Some(tower) = self.more_land(v, 4) {
                    self.aim = Some(Aim::Wood);
                    return Some(tower);
                }
                continue;
            }
            if let Some(tool) = lacking(g, v, btype, 0) {
                board.say(News::NoTool(btype, tool), g.tick + 10 * SECOND);
                continue;
            }
            return Some((btype, "wood"));
        }
        None
    }

    /// Foresters come together with the woodcutters: one for each group that has begun.
    fn foresters(&self, v: &View) -> usize {
        self.groups.all.iter().filter(|x| !x.wild && x.cutters.len() >= crate::groups::before_forester(v)).count()
    }

    /// What a good place for a woodcutter is depends on the map: a part of the best there is in reach.
    /// Two towers may be built to get there; after that he takes what there is.
    fn good_wood(&mut self, v: &View) -> i32 {
        let Some(land) = &self.land else { return 0 };
        let best = *self.best_wood.get_or_insert_with(|| land.best_wood(v.base));
        let good = (best * 60 / 100).clamp(6, 25);
        let tried = self.wood_towers >= 2 && !v.sites().any(|h| is_tower(h.btype));
        if tried { good / 2 } else { good }
    }

    /// No place for a coal mine and an iron mine on its land yet.
    fn far_from_ore(&self) -> bool {
        self.land.as_ref().is_some_and(|l| l.own_ore.iter().any(|n| *n < 400))
    }

    /// One more tower, if fewer than so many are being built.
    /// RobS4, 2 January: the rocks of its own land give no more stones a minute. Then it is a field outside that one or two
    /// towers lead to, if by the same reckoning that adds a lot, and else a stone mine, with the bread for it.
    fn more_rocks(&mut self, g: &Game, v: &View, board: &mut Board) -> Option<(u16, &'static str)> {
        if self.looked == 0 || self.looked + 20 * SECOND < g.tick {
            self.looked = g.tick;
            let reach = g.numbers().territory_reach(b::SMALL_TOWER);
            // (where three towers went without getting there nobody goes again)
            let but: Vec<Pos> = self.rock_towers.iter().copied().filter(|p| self.rock_towers.iter().filter(|q| q.dist(*p) < 20).count() >= 3).collect();
            self.beyond = self.land.as_ref().and_then(|l| self.quarry.beyond(|p| l.near_goal(p), reach, &but)).filter(|x| x.rate * 10. >= 25. * f64::from(x.towers + 1));
        }
        if let Some(field) = self.beyond {
            let on_its_way = v.sites().any(|h| is_tower(h.btype) && h.pos.dist(field.at) < 45);
            if on_its_way {
                return None;
            }
            if let Some(tower) = self.more_land(v, 2) {
                self.aim = Some(Aim::Rocks);
                return Some((tower.0, ROCKS_BEYOND));
            }
        }
        let fed = v.count(b::BAKERY) >= 1;
        let few = v.count(b::STONEMINE) < 5 && !v.sites().any(|h| h.btype == b::STONEMINE);
        if few && fed && !self.no_place.contains_key(&b::STONEMINE) && self.quarry.lacking(v, 5, 15) > if v.has(good::STONE) < 30 { 5. } else { 11. } && !v.houses.iter().any(|h| h.built && !h.manned && matches!(h.btype, b::IRONMINE | b::COALMINE)) {
            match lacking(g, v, b::STONEMINE, 1) {
                None => return Some((b::STONEMINE, "stones")),
                Some(tool) => board.say(News::NoTool(b::STONEMINE, tool), g.tick + 10 * SECOND),
            }
        }
        None
    }

    fn more_land(&self, v: &View, most: usize) -> Option<(u16, &'static str)> {
        let begun = v.sites().filter(|h| is_tower(h.btype)).count();
        (begun < most && v.free_soldiers as usize > self.empty && !self.no_place.contains_key(&b::SMALL_TOWER)).then_some((b::SMALL_TOWER, "land"))
    }

    /// An empty home gives half of its material back, and nobody misses it as long as there are beds.
    fn tear_down(&mut self, g: &Game, v: &View, orders: &mut Vec<Command>) {
        if g.tick > 90 * 60 * SECOND {
            return;
        }
        let beds = g.players[usize::from(v.player) - 1].beds;
        let coming: u32 = v.homes().filter(|h| h.built).map(|h| h.inside).sum();
        let empty = v.homes().filter(|h| h.built && h.inside == 0);
        let spare = |h: &&crate::view::House| {
            let gone = g.building_info(v.tribe, h.btype).map_or(0, |i| u32::from(g.residents(v.player, &i)));
            // (whoever is still to come out of the others needs a bed, too, and so does somebody whose house goes)
            beds >= v.carriers + gone + coming + 3
        };
        if let Some(h) = empty.into_iter().find(spare) {
            self.torn += 1;
            self.torn_at.push(h.pos);
            orders.push(Command::Demolish { id: h.id });
        }
    }

    /// Whether there is material for it beside all that is begun already, and somebody to build it.
    fn affordable(&mut self, g: &Game, v: &View, btype: u16) -> bool {
        let Some(info) = g.building_info(v.tribe, btype) else { return false };
        let sites = v.sites().count();
        let most = if self.opened { (5 + v.houses.len() / 6).min(16) } else if v.idle_diggers > 0 { 99 } else { 13 + v.houses.len() / 6 };
        if sites >= most {
            self.waits = "builders";
            return false;
        }
        // (whoever works there is one carrier less, and somebody has to bring the material)
        if !is_tower(btype) && !b::HOMES.contains(&btype) && v.spare() < if self.opened { 12 } else { -20 } && !v.homes().any(|h| !h.built || h.inside > 0) {
            self.waits = "carriers";
            return false;
        }
        // (what brings wood and stone may wait for them itself)
        let ahead = if matches!(btype, b::WOODCUTTER | b::SAWMILL | b::STONECUTTER | b::FORESTER) { 10 } else { 2 };
        for (k, (good, cost)) in [(good::BOARD, info.boards), (good::STONE, info.stone)].into_iter().enumerate() {
            let saves = |t: u16| self.dry && matches!(t, b::STONECUTTER | b::STONEMINE);
            let promised: u32 = if saves(btype) { v.sites().filter(|h| saves(h.btype)).map(|h| h.lacks[k]).sum() } else { v.sites().map(|h| h.lacks[k]).sum() };
            let goal = !self.opened && matches!(btype, b::SMELTIRON | b::TOOLSMITH) || matches!(btype, b::COALMINE | b::IRONMINE) && v.count(btype) == 0;
            let ahead = if goal { ahead.max(6) } else if self.opened { ahead.max(10) } else { ahead };
            if promised + cost.max(0) as u32 > v.has(good) + ahead {
                self.waits = if k == 0 { "boards" } else { "stones" };
                return false;
            }
        }
        true
    }
}

/// The barracks have their store.
fn without_yard(v: &View) -> bool {
    crate::ground::without_store(v).is_none()
}

/// RobS4: one mill for up to three bakeries, two for five, three for eight, four for ten.
fn mills_for(bakeries: usize) -> usize {
    match bakeries {
        0..=3 => 1,
        4..=5 => 2,
        6..=8 => 3,
        n => n.div_ceil(3).max(4),
    }
}

/// RobS4, 1 January: out of the ticks of a round. What all waterworks bring in a minute, each from where it stands,
/// and what bakeries and ranches use when they always have everything (measured by the project).
pub fn water_a_minute(g: &Game, v: &View) -> (f32, f32) {
    let brings = v.houses.iter().filter(|h| h.btype == b::WATERWORKS).map(|h| {
        let now = g.expected_of(h.id).filter(|e| h.built && e.left > 0 && e.ticks > 0).map(|e| e.ticks);
        // (a round is 8 ticks shorter than expected, as measured)
        now.or_else(|| crate::ground::water(g, v, h.pos).map(|x| x.0)).map_or(0.0, |ticks| 840.0 / ticks.saturating_sub(8).max(1) as f32)
    });
    (brings.sum(), v.count(b::BAKERY) as f32 * 1.7 + v.count(b::RANCH) as f32 * 2.0)
}

/// RobS4, 1 January: as many gold smelters as the mines are expected to bring ore for, each out of what lies in the
/// ground around it, and one or two more when much ore is in store. A smelter takes 2.8 a minute.
fn gold_smelters(g: &Game, v: &View) -> usize {
    let ore: f32 = v.houses.iter().filter(|h| h.btype == b::GOLDMINE).filter_map(|h| g.expected_at(v.player, b::GOLDMINE, h.pos, (0, 0))).filter(|e| e.ticks > 0).map(|e| 840.0 / e.ticks as f32).sum();
    let stored = v.has(good::GOLDORE) as usize / 15;
    (ore / 2.8 - 0.15).ceil().max(1.0) as usize + stored.min(2)
}

/// RobS4, 2 January 2027: it begins with six farms and four bakeries where there is a stone mine to be fed as well (also
/// one that is only being built, or comes later), and with five and three where there is none.
fn six_farms(v: &View) -> bool {
    v.count(b::STONEMINE) > 0
}

/// How far the gold has come, for all that waits for it: with fewer smelters the mines count.
pub fn gold_stage(v: &View) -> usize {
    let melts = v.count(b::SMELTGOLD);
    melts.max(v.count(b::GOLDMINE).min(10))
}

/// One more than there are, as long as they bring less than what is used.
fn waterworks_by_ticks(g: &Game, v: &View) -> usize {
    let (brings, drinks) = water_a_minute(g, v);
    v.count(b::WATERWORKS) + usize::from(brings < drinks)
}

/// One sawmill comes with the first woodcutter, and the next ones for three more each.
fn sawmills(v: &View) -> usize {
    let cutters = v.count(b::WOODCUTTER);
    if cutters == 0 { 0 } else { ((cutters + 1) / 3).max(1) }
}

fn lacking(g: &Game, v: &View, btype: u16, may_wait: i32) -> Option<u8> {
    let tool = tool_of(g, v, btype)?;
    let learned = g.building_info(v.tribe, btype)?.inhabitant as usize;
    let same = v.houses.iter().filter(|h| !h.manned && inhabitant(g, v, h.btype) == learned).count();
    let jobless = v.jobless.get(learned).is_some_and(|n| *n as usize > same);
    (!jobless && v.has(tool) as i32 - waiting(g, v, tool) + may_wait <= 0).then_some(tool)
}

pub fn tool_of(g: &Game, v: &View, btype: u16) -> Option<u8> {
    let tool = g.building_info(v.tribe, btype)?.tool;
    // (soldiers bring their own)
    (tool > 0 && !is_tower(btype)).then_some(tool as u8)
}

fn inhabitant(g: &Game, v: &View, btype: u16) -> usize {
    g.building_info(v.tribe, btype).map_or(0, |i| i.inhabitant.max(0) as usize)
}

/// Houses and sites whose worker still has to take one of these tools: those for whom nobody is
/// there who has learned it already.
pub fn waiting(g: &Game, v: &View, tool: u8) -> i32 {
    let mut by = BTreeMap::<usize, i32>::new();
    for h in v.houses.iter().filter(|h| !h.manned && tool_of(g, v, h.btype) == Some(tool)) {
        *by.entry(inhabitant(g, v, h.btype)).or_default() += 1;
    }
    by.into_iter().map(|(who, n)| (n - v.jobless.get(who).map_or(0, |j| *j as i32)).max(0)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mills_as_rob_wants_them() {
        assert_eq!([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(mills_for), [1, 1, 1, 2, 2, 3, 3, 3, 4, 4]);
    }
}

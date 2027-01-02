//! Buildings: placement, construction sites, finished buildings and their
//! piles.

use crate::entity::{Activity, Building, Id, Kind, PileRole, RoleState, Site};
use crate::game::Game;
use crate::happened::Happened;
use crate::grid::{DIRS, Pos};
use crate::ids::{building, good, house, settler};
use crate::notices::Notice;
use crate::world::{Edge, cost, flag, ground};
use wusel_formats::gamedata::{BuildingInfo, PileSlot};

/// Levelling slots per player.
/// Site update interval.
const SITE_TICKS: u32 = 15;

/// Result of a placement check.
pub struct BuildCheck {
    /// What will stand there: a port or shipyard turns to the water ([`crate::shore`]).
    pub btype: u16,
    /// 1 (flat) .. 8 (much levelling).
    pub level: u8,
    pub cost: u32,
    /// Cells whose height must change and their targets.
    pub dig: Vec<(Pos, u8)>,
}

pub(crate) fn is_mine(info: &BuildingInfo) -> bool {
    info.house_kind == house::MINE
}

/// Map object type of a construction-site stake (`OBJECT_PEG01`).
pub(crate) const STAKE: u16 = 123;

/// Does the tribe put houses on that ground? (Grass and beach: everybody.)
pub(crate) fn builds_on(tribe: u8, ground: u8) -> bool {
    crate::folk::builds_on(tribe, ground >> 4)
}

pub(crate) fn cells(info: &BuildingInfo, m: &wusel_formats::gamedata::Mask, at: Pos) -> Vec<Pos> {
    m.cells(info.hotspot)
        .map(|(dx, dy)| at.offset(dx, dy))
        .collect()
}

/// Ticks until a finished building does something for the first time. All
/// buildings of a map share a slot of the schedule, so the last one of them
/// finds its worker first.
fn first_update(btype: u16, house_kind: i32) -> u32 {
    match house_kind {
        _ if btype == crate::military::bt::BARRACKS => 31,
        house::RESIDENCE | house::BIGTEMPLE => 31,
        house::MILITARY | house::CASTLE => 16,
        house::STORAGE | house::TRADE => 14,
        _ => 2,
    }
}

/// What a house uses one of its piles for, and the good it is for (0: any; in a storage, a market
/// or a port a pile starts free).
fn slot_use(slot: &PileSlot) -> (PileRole, u8) {
    match slot.kind {
        0 => (PileRole::Production, slot.good.max(0) as u8),
        1 => (PileRole::Deliver, slot.good.max(0) as u8),
        _ => (PileRole::Trade, 0),
    }
}

fn level_of(c: u32) -> u8 {
    match c {
        0..40 => 1,
        40..90 => 2,
        90..150 => 3,
        150..220 => 4,
        220..300 => 5,
        300..390 => 6,
        390..490 => 7,
        _ => 8,
    }
}

impl Game {
    pub fn building_info(&self, tribe: u8, btype: u16) -> Option<BuildingInfo> {
        self.rules()
            .data
            .buildings
            .get(tribe as usize)?
            .get(&(btype as i32))
            .cloned()
    }

    /// Where the middle of a new building's working area is, seen from the building: at its
    /// flag. Only who makes vehicles or trades has a place of his own for it.
    pub fn first_work_center(&self, player: u8, btype: u16) -> Option<(i32, i32)> {
        let info = self.building_info(self.tribe_of(player), btype)?;
        let own = !crate::workshop::products(btype).is_empty() || crate::trade::is_trade_building(btype);
        let at = |(x, y): (i8, i8)| (i32::from(x), i32::from(y));
        let first = if own { at(info.working_pos) } else { info.flag };
        // (the farms people play with have their mushrooms all around them)
        let around = btype == crate::dark::set::FARM && self.dark_playable(player);
        Some(if around { (0, 0) } else { first })
    }

    /// The house that stands on `p` with any part of it.
    pub(crate) fn house_at(&self, p: Pos) -> Option<Id> {
        if !self.world.inside(p) || self.world.flags[self.world.idx(p)] & flag::BUILDING == 0 {
            return None;
        }
        // (no house reaches farther)
        let near = crate::grid::Spiral::get().up_to(8).iter().map(|e| p.offset(e.dx.into(), e.dy.into())).filter(|&c| self.world.inside(c));
        near.map(|c| self.world.map_obj[self.world.idx(c)]).find(|&o| {
            let Some((e, b)) = self.entities.get(o).zip(self.entities.building(o)) else { return false };
            self.building_info(e.tribe, b.btype).is_some_and(|i| i.footprint.cells(i.hotspot).any(|(x, y)| e.pos.offset(x, y) == p))
        })
    }

    /// The nearest house around `p` that `fits`, its own place not farther than `reach`.
    pub fn nearest_house(&self, p: Pos, reach: i32, fits: impl Fn(Id) -> bool) -> Option<Id> {
        let near = self.entities.iter().filter(|e| e.alive && matches!(e.kind, Kind::Building(_)) && e.pos.dist(p) <= reach);
        near.filter(|e| fits(e.id)).min_by_key(|e| (e.pos.dist(p), e.id)).map(|e| e.id)
    }

    /// Whether `btype` can be built at `at` for `player`. "A port" (32) and "a shipyard" (31)
    /// get the direction the shore asks for; one of the eight kinds of each is taken as it is.
    pub fn check_build(&self, player: u8, btype: u16, at: Pos) -> Option<BuildCheck> {
        let tribe = self.tribe_of(player);
        let dark = self.dark_playable(player);
        if tribe == crate::military::DARK_TRIBE && !dark {
            return self.check_build_dark(player, btype, at);
        }
        if dark && crate::dark::set::house(btype).is_none() {
            return None;
        }
        if self.is_forbidden_house(player, btype) || self.world.near_edge(at, 16) {
            return None;
        }
        if matches!(btype, 31 | 32) {
            let btype = self.shore_direction(player, btype, at)?;
            let info = self.building_info(tribe, btype)?;
            return self.levelled(player, &info, at);
        }
        let info = self.building_info(tribe, btype)?;
        if self.beyond_axis(player, at) || !self.may_stand(player, player, &info, at) {
            return None;
        }
        if is_mine(&info) {
            return Some(BuildCheck {
                btype,
                level: 1,
                cost: 1,
                dig: Vec::new(),
            });
        }
        self.levelled(player, &info, at)
    }

    /// Whether nothing is in the way of the house on land of `owner`, and the ground is one it can
    /// stand on, however steep.
    pub(crate) fn may_stand(&self, player: u8, owner: u8, info: &BuildingInfo, at: Pos) -> bool {
        let (w, btype) = (&self.world, info.id as u16);
        let (tribe, dark) = (self.tribe_of(player), self.dark_playable(player));
        // (dark land is no obstacle to those who live on it, nor are trees, which their
        // buildings swallow)
        let taken = if dark { flag::PLACEMENT & !flag::DARK } else { flag::PLACEMENT };
        let free = |i: usize| w.flags[i] & taken == 0 || dark && self.dark_swallows(i);
        let hot = w.idx(at);
        if !free(hot) || w.owner[hot] != owner {
            return false;
        }
        info.footprint.cells(info.hotspot).map(|(dx, dy)| at.offset(dx, dy)).all(|c| {
            if !w.inside(c) {
                return false;
            }
            let i = w.idx(c);
            if !free(i) || w.owner[i] != owner {
                return false;
            }
            let g = w.ground[i];
            let mut round = DIRS.iter().map(|&(dx, dy)| c.offset(dx, dy));
            if is_mine(info) {
                return g == 0x20 || (g == 0x11 || (0x20..=0x2F).contains(&g)) && !round.any(|q| w.blocked(q));
            }
            let is_shore = g >> 4 == 3;
            g != 0x15
                && !(is_shore && round.any(|q| w.inside(q) && !free(w.idx(q))))
                && if dark { self.dark_ground(btype, i) } else { builds_on(tribe, g) }
        })
    }

    /// What there is to level, if the match wants that at all. (Where it could be levelled it can
    /// be built without as well.)
    fn levelled(&self, player: u8, info: &BuildingInfo, at: Pos) -> Option<BuildCheck> {
        let check = self.levelling(player, player, info, at)?;
        let as_it_is = self.tweaks.agreed.ground > 0;
        Some(if as_it_is { BuildCheck { level: 1, cost: 1, dig: Vec::new(), ..check } } else { check })
    }

    /// The levelling simulation in a 31×31 window; only land of `owner` can be moved.
    pub(crate) fn levelling(&self, player: u8, owner: u8, info: &BuildingInfo, at: Pos) -> Option<BuildCheck> {
        let w = &self.world;
        let dark = self.dark_playable(player);
        const N: i32 = 31;
        let dig = cells(info, &info.dig, at);
        let btype = info.id as u16;
        if dig.is_empty() {
            return Some(BuildCheck {
                btype,
                level: 1,
                cost: 1,
                dig: Vec::new(),
            });
        }
        let sum: u32 = dig.iter().map(|&c| w.height[w.idx(c)] as u32).sum();
        let h0 = ((sum + dig.len() as u32 / 2) / dig.len() as u32) as i32;
        let win = |p: Pos| -> Option<usize> {
            let (i, j) = (p.x - at.x + 15, p.y - at.y + 15);
            (0..N).contains(&i).then_some(())?;
            (0..N).contains(&j).then_some((j * N + i) as usize)
        };
        let (less, more) = self.slopes();
        let mut h = [0i32; (N * N) as usize];
        let mut orig = [0i32; (N * N) as usize];
        let mut st = [0u8; (N * N) as usize];
        // the rows in which something has moved, and those in which something ever has
        let (mut moved, mut touched) = (0u32, 0u32);
        const FIXED: u8 = 100;
        const UNKNOWN: u8 = 255;
        st.fill(UNKNOWN);
        let edge = |i: i32, j: i32| i == 0 || j == 0 || i == N - 1 || j == N - 1;
        let is_dug = |i: i32, j: i32| {
            let p = Pos::new(at.x - 15 + i, at.y - 15 + j);
            !edge(i, j) && w.inside(p) && w.flags[w.idx(p)] & flag::DIG != 0
        };
        // Whether a cell can be moved, and how high it is. (Most of the window is never asked for.)
        let look = |k: usize| -> (u8, i32) {
            let (i, j) = (k as i32 % N, k as i32 / N);
            let p = Pos::new(at.x - 15 + i, at.y - 15 + j);
            if !w.inside(p) {
                return (FIXED, 0);
            }
            let c = w.idx(p);
            let fixed = edge(i, j)
                || w.flags[c] & flag::DIG != 0
                || w.flags[c] & 0x49 != 0 && !(dark && self.dark_swallows(c))
                || w.owner[c] != owner
                || w.ground[c] >> 4 == 3
                // (beside what is dug already, but only on these sides)
                || [(1, 0), (1, 1), (0, 1)].iter().any(|(dx, dy)| is_dug(i + dx, j + dy));
            (if fixed { FIXED } else { 0 }, w.height[c].into())
        };
        for &c in &dig {
            let k = win(c)?;
            if st[k] == UNKNOWN {
                orig[k] = look(k).1;
            }
            h[k] = h0;
            st[k] = 1;
            moved |= 1 << (k as i32 / N);
        }
        while moved != 0 {
            for j in 1..N - 1 {
                if moved & 1 << j == 0 {
                    continue;
                }
                moved &= !(1 << j);
                touched |= 1 << j;
                for i in 1..N - 1 {
                    let k = (j * N + i) as usize;
                    if st[k] != 1 {
                        continue;
                    }
                    st[k] = FIXED;
                    let hk = h[k];
                    // (neighbour offset, low bound, high bound)
                    let checks = [
                        ((-1, -1), hk - less, hk + more),
                        ((0, -1), hk - less, hk + more),
                        ((1, 1), hk - more, hk + less),
                        ((0, 1), hk - more, hk + less),
                    ];
                    for ((dx, dy), lo, hi) in checks {
                        let nk = ((j + dy) * N + (i + dx)) as usize;
                        if st[nk] == UNKNOWN {
                            (st[nk], orig[nk]) = look(nk);
                            h[nk] = orig[nk];
                        }
                        for bound in [lo, hi] {
                            let violated = if bound == lo { h[nk] < lo } else { h[nk] > hi };
                            if violated {
                                if st[nk] == 0 {
                                    h[nk] = bound;
                                    st[nk] = 1;
                                    moved |= 1 << (j + dy);
                                } else {
                                    return None;
                                }
                            }
                        }
                    }
                }
            }
        }
        let mut cost = 0u32;
        let mut dig_map = Vec::new();
        for j in (1..N - 1).filter(|j| touched & 1 << j != 0) {
            for i in 1..N - 1 {
                let k = (j * N + i) as usize;
                let d = (h[k] - orig[k]).unsigned_abs();
                if d > 0 {
                    cost += d;
                    dig_map.push((
                        Pos::new(at.x - 15 + i, at.y - 15 + j),
                        h[k].clamp(0, 255) as u8,
                    ));
                }
            }
        }
        let cost = cost.max(1);
        Some(BuildCheck {
            btype,
            level: level_of(cost),
            cost,
            dig: dig_map,
        })
    }

    pub(crate) fn new_building(&mut self, player: u8, btype: u16, at: Pos, site: Option<Site>) -> Option<Id> {
        let tribe = self.tribe_of(player);
        let info = self.building_info(tribe, btype)?;
        let work_center = self.first_work_center(player, btype).unwrap_or_default();
        let b = Building {
            btype,
            site,
            working: true,
            priority: false,
            worker: 0,
            worker_inside: false,
            role: RoleState::NeedWorker,
            piles: Vec::new(),
            work_center,
            search: [(0, 0); 2],
            warned: false,
            to_release: 0,
            // (a pen is never quite empty at first)
            counter: u32::from(matches!(btype, building::ANIMALRANCH | building::DONKEYRANCH)),
            accept: 0,
            product: 0,
            last_product: 0,
            credits: 0,
            history: 0,
            history_len: 0,
            enough: Vec::new(),
            catches: Vec::new(),
        };
        let id = self.entities.create(player, tribe, at, Kind::Building(b))?;
        // (a site that can be attacked has yet to grow)
        let site = self.numbers().sites_attacked != 0 && self.entities.building(id)?.site.is_some();
        self.entities.get_mut(id)?.health = if site { 1 } else { info.hitpoints };
        Some(id)
    }

    /// Nothing grows or stands on a cell any more.
    fn clear_cell(&mut self, i: usize) {
        if self.world.deco[i] != 0 {
            self.world.deco[i] = 0;
            self.world.deco_version += 1;
            self.world.note_ground(i); // an object on water blocks ships
        }
    }

    /// Footprint flags for a site or building.
    pub(crate) fn mark_footprint(&mut self, info: &BuildingInfo, at: Pos, id: Id) {
        for c in cells(info, &info.footprint, at) {
            let i = self.world.idx(c);
            self.world.flags[i] |= flag::BUILDING;
            self.clear_cell(i);
        }
        let hot = self.world.idx(at);
        self.world.map_obj[hot] = id;
    }

    /// Nobody is to stay on these cells of a site any more. Whether that was known before.
    fn keep_clear(&mut self, block: &[Pos]) -> bool {
        let mut known = true;
        for &c in block {
            let i = self.world.idx(c);
            if self.world.flags[i] & flag::REPELLING == 0 && !ground::is_water(self.world.ground[i]) {
                self.world.flags[i] |= flag::REPELLING;
                self.world.set_move_class(c, cost::REPELLED);
                known = false;
            }
        }
        known
    }

    /// Block and repel masks (finished buildings, stage 4 of sites).
    fn set_blocking(&mut self, info: &BuildingInfo, at: Pos) -> Vec<Pos> {
        let mut changed = Vec::new();
        for c in cells(info, &info.block, at) {
            let i = self.world.idx(c);
            self.world.flags[i] |= flag::BLOCKED;
            changed.push(c);
        }
        for c in cells(info, &info.repelling, at) {
            let i = self.world.idx(c);
            self.world.flags[i] |= flag::REPELLING;
            self.world.set_move_class(c, cost::REPELLED);
        }
        changed
    }

    /// A finished building placed by the map.
    pub fn place_finished_building(&mut self, player: u8, btype: u16, at: Pos) -> Option<Id> {
        let info = self.building_info(self.tribe_of(player), btype)?;
        // (a damaged map may want one beyond its end)
        let there = |c: Pos| self.world.edge != Edge::End || (0..self.world.cells() as i64).contains(&(i64::from(c.y) * i64::from(self.world.w) + i64::from(c.x)));
        if !self.world.inside(at) || [&info.footprint, &info.block, &info.repelling].into_iter().any(|l| cells(&info, l, at).iter().any(|c| !there(*c))) {
            return None;
        }
        if self.dark_playable(player) {
            self.dark_swallow(&info, at);
        }
        let id = self.new_building(player, btype, at, None)?;
        self.mark_footprint(&info, at, id);
        self.take_shore(&info, at, true);
        let mut changed = self.set_blocking(&info, at);
        changed.extend(cells(&info, &info.footprint, at));
        if let Some(t) = self.tiling.as_mut() {
            t.update(&self.world, &changed);
        }
        self.finish_building(id);
        Some(id)
    }

    /// Player places a construction site.
    pub fn place_site(&mut self, player: u8, btype: u16, at: Pos) -> Option<Id> {
        let tribe = self.tribe_of(player);
        if self.dark_playable(player) {
            return self.place_dark_site(player, btype, at);
        }
        if tribe == crate::military::DARK_TRIBE {
            // Dark Tribe buildings are placed finished
            return self.place_dark_building(player, btype, at);
        }
        // (a player asks for a port, never for its direction)
        let check = self.check_build(player, crate::ids::building::plain(btype), at)?;
        let btype = check.btype;
        let info = self.building_info(tribe, btype)?;
        let levels = check.cost > 1 && !is_mine(&info);
        if levels {
            let max_sites = self.widened(self.numbers().levelling_sites as usize);
            let p = self.player_mut(player)?;
            if usize::from(p.levelling_sites) >= max_sites.min(u16::MAX.into()) {
                return None;
            }
            p.levelling_sites += 1;
        }
        let cost = [
            info.boards.clamp(0, 255) as u8,
            info.stone.clamp(0, 255) as u8,
            info.gold.clamp(0, 255) as u8,
        ];
        let level_total: u32 = if levels {
            check
                .dig
                .iter()
                .map(|&(c, t)| {
                    (self.world.height[self.world.idx(c)] as i32 - t as i32).unsigned_abs()
                })
                .sum()
        } else {
            0
        };
        let site = Site {
            stage: if is_mine(&info) { 4 } else { 2 },
            dig: if levels {
                check.dig.clone()
            } else {
                Vec::new()
            },
            level_total,
            level_left: level_total,
            max_diggers: ((level_total + 16) / 32 + 1).min(8) as u8,
            diggers: Vec::new(),
            builders: Vec::new(),
            work_total: self.numbers().work_per_unit as u32 * cost.iter().map(|&c| c as u32).sum::<u32>(),
            work_done: 0,
            consumed: [0; 3],
            cost,
            piles: [0; 3],
            digger_came: false,
            only_level: false,
        };
        let id = self.new_building(player, btype, at, Some(site))?;
        self.mark_footprint(&info, at, id);
        self.take_shore(&info, at, false);
        // (a single step is not worth a digger: nobody would take these marks away again)
        for &(c, _) in check.dig.iter().filter(|_| levels) {
            let i = self.world.idx(c);
            self.world.flags[i] |= flag::DIG;
        }
        for c in cells(&info, &info.footprint, at) {
            self.world.bare_earth(c);
        }
        self.plant_stakes(&info, at);
        // material piles next to the flag: boards F+(1,0), stone F+(−1,0), gold F
        let f = at.offset(info.flag.0, info.flag.1);
        let spots = [f.offset(1, 0), f.offset(-1, 0), f];
        let goods = [good::BOARD, good::STONE, good::GOLDBAR];
        let mut piles = [0; 3];
        for k in 0..3 {
            if cost[k] > 0 {
                // (a pile takes the place of a stake)
                if self.world.inside(spots[k]) {
                    let i = self.world.idx(spots[k]);
                    if self.world.deco[i] == STAKE {
                        self.world.deco[i] = 0;
                        self.world.deco_version += 1;
                    }
                }
                piles[k] = self
                    .create_pile(spots[k], goods[k], 0, PileRole::Site, id)
                    .unwrap_or(0);
            }
        }
        if let Some(Site { piles: p, .. }) =
            self.entities.building_mut(id).and_then(|b| b.site.as_mut())
        {
            *p = piles;
        }
        let blocked: Vec<Pos> = cells(&info, &info.footprint, at);
        if let Some(t) = self.tiling.as_mut() {
            t.update(&self.world, &blocked);
        }
        self.sched.register(id, 16);
        self.happens_to(id, |player, building, at| Happened::Placed { player, building, at });
        Some(id)
    }

    pub fn update_building(&mut self, id: Id) {
        let Some(b) = self.entities.building(id) else {
            return;
        };
        if b.site.is_some() {
            self.update_site(id);
        } else if self.update_dark_building(id) {
        } else if !self.update_military_building(id) {
            self.update_role(id);
        }
    }

    fn update_site(&mut self, id: Id) {
        let (owner, at, btype, working) = {
            let e = self.entities.get(id).unwrap();
            let b = self.entities.building(id).unwrap();
            (e.owner, e.pos, b.btype, b.working)
        };
        self.sched.register(id, SITE_TICKS);
        if !working {
            return;
        }
        let info = self.building_info(self.tribe_of(owner), btype).unwrap();
        let site = self.entities.building(id).unwrap().site.clone().unwrap();
        let waits = self.stays_level(id, &site);
        match site.stage {
            2 | 3 => {
                self.call_digger(id, &site);
                let site = self.entities.building(id).unwrap().site.clone().unwrap();
                let diggers = site.diggers.len() as u32;
                if site.level_left == 0 {
                    self.levelling_done(id);
                } else if site.stage == 2 && diggers > 0 && site.level_left / diggers < 25 {
                    self.site_mut(id).stage = 3;
                }
                // (while there is still much to dig nothing is brought: it would only lie about)
                if !waits && self.entities.building(id).and_then(|b| b.site.as_ref()).is_some_and(|s| s.stage == 3) {
                    self.order_material(id);
                }
            }
            // (level, and that is all its owner wants for now)
            4 if waits => {}
            4 => {
                self.order_material(id);
                // whoever stands about there leaves, and those on their way go round it
                let mut block = cells(&info, &info.block, at);
                let known = self.keep_clear(&block);
                // block the building's cells once nobody stands there
                if info.house_kind == house::MILITARY {
                    block.push(at.offset(info.door.0, info.door.1));
                }
                // (a geologist who was at work here puts up his sign all the same, and then
                // nobody builds until it is gone, half an hour later)
                if self.tweaks.small_repairs {
                    for &c in &block {
                        self.clear_cell(self.world.idx(c));
                    }
                }
                for &c in &block {
                    let o = self.world.map_obj[self.world.idx(c)];
                    if o != 0 && o != id && (known || self.world.move_class(c) != cost::REPELLED) {
                        self.push_aside(o, at);
                    }
                }
                let free = block.iter().all(|&c| {
                    let i = self.world.idx(c);
                    (self.world.map_obj[i] == 0 || self.world.map_obj[i] == id)
                        && self.world.deco[i] == 0
                });
                if free && !self.ship_in_basin(&info, at) {
                    let changed = self.set_blocking(&info, at);
                    self.take_shore(&info, at, true);
                    if let Some(t) = self.tiling.as_mut() {
                        t.update(&self.world, &changed);
                    }
                    self.site_mut(id).stage = 5;
                    if self.dark_playable(owner) {
                        self.dark_call_slaves(id);
                    }
                }
            }
            5 => {
                self.order_material(id);
                if site.work_done >= site.work_total {
                    self.complete_site(id);
                } else if self.dark_playable(owner) {
                    self.dark_rise(id, SITE_TICKS);
                } else {
                    self.call_builder(id, &info);
                }
            }
            _ => {}
        }
    }

    pub fn site_mut(&mut self, id: Id) -> &mut Site {
        self.entities
            .building_mut(id)
            .unwrap()
            .site
            .as_mut()
            .unwrap()
    }

    fn levelling_done(&mut self, id: Id) {
        let owner = self.entities.get(id).map_or(0, |e| e.owner);
        let site = self.site_mut(id);
        let had_dig = !site.dig.is_empty();
        let dig = std::mem::take(&mut site.dig);
        site.level_left = 0;
        site.stage = 4;
        for (c, target) in dig {
            let i = self.world.idx(c);
            // (somebody else had something to do here when the last digger looked)
            if self.tweaks.small_repairs && self.world.height[i] != target {
                self.world.height[i] = target;
                self.world.bare_earth(c);
                self.world.relight(c);
                self.world.ground_changed(i);
            }
            self.world.flags[i] &= !(flag::DIG | flag::WORK);
        }
        if had_dig {
            if let Some(p) = self.player_mut(owner) {
                p.levelling_sites = p.levelling_sites.saturating_sub(1);
            }
        }
    }

    /// Whether the ground of a site is still to be levelled, so that it may stay at that for now.
    pub fn can_only_level(&self, id: Id) -> bool {
        let site = self.entities.building(id).and_then(|b| b.site.as_ref());
        self.tweaks.level_first && site.is_some_and(|s| s.stage < 4 && s.level_left > 0)
    }

    /// The ground of a site is levelled and nothing else happens there, or the house is built after
    /// all ([`crate::game::Command::LevelOnly`]). What lies there or is on its way stays there.
    pub(crate) fn level_only(&mut self, id: Id, on: bool) {
        if on && !self.can_only_level(id) {
            return;
        }
        let Some(site) = self.entities.building_mut(id).and_then(|b| b.site.as_mut()) else { return };
        site.only_level = on;
        if on {
            for r in &mut self.requests {
                r.retain(|&b| b != id);
            }
        }
    }

    /// Nothing is brought to the site for now. (A computer player who goes on for somebody builds
    /// what was begun.)
    fn stays_level(&self, id: Id, site: &Site) -> bool {
        site.only_level && self.entities.get(id).is_some_and(|e| self.ai_level(e.owner) == 0)
    }

    /// Priority sites of a player's eco-sector.
    fn priority_sites(&self, owner: u8, eco: u32) -> Vec<(Id, Site)> {
        self.entities
            .of(owner)
            .filter(|e| e.alive && e.owner == owner)
            .filter_map(|e| match &e.kind {
                Kind::Building(b) if b.priority => b.site.clone().map(|s| (e.id, s)),
                _ => None,
            })
            .filter(|(id, _)| self.entity_eco(*id) == eco)
            .collect()
    }

    /// Toggle a site's priority; the original allows 10 of them per eco-sector.
    pub fn toggle_site_priority(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else { return };
        let owner = e.owner;
        let Some(b) = self.entities.building(id) else { return };
        if b.site.is_none() {
            return;
        }
        let on = !b.priority;
        if on && self.priority_sites(owner, self.entity_eco(id)).len() >= self.widened(10) {
            return;
        }
        let goes_on = on && self.tweaks.small_repairs && !b.working;
        if let Some(b) = self.entities.building_mut(id) {
            b.priority = on;
        }
        if goes_on {
            self.set_working(id, true);
        }
    }

    /// Whether an ordinary site may take another digger (builder): only
    /// beyond those reserved by the eco-sector's priority sites.
    fn worker_allowed(&self, id: Id, stype: u16) -> bool {
        let Some(e) = self.entities.get(id) else { return false };
        if self.entities.building(id).is_some_and(|b| b.priority) {
            return true;
        }
        let (owner, eco) = (e.owner, self.entity_eco(id));
        let prio = self.priority_sites(owner, eco);
        if prio.is_empty() {
            return true;
        }
        let tribe = self.tribe_of(owner);
        let reserved: u32 = prio
            .iter()
            .map(|(pid, s)| {
                if stype == settler::DIGGER {
                    if s.level_left > 0 { s.max_diggers as u32 } else { 0 }
                } else if s.stage <= 5 && !self.stays_level(*pid, s) {
                    let bt = self.entities.building(*pid).map_or(0, |b| b.btype);
                    self.building_info(tribe, bt).map_or(1, |i| i.builders.len().max(1) as u32)
                } else {
                    0
                }
            })
            .sum();
        if reserved == 0 {
            return true;
        }
        let idle = self
            .entities
            .of(owner)
            .filter(|x| x.owner == owner)
            .filter(|x| matches!(&x.kind, Kind::Settler(s) if s.stype == stype && s.is_idle() && s.home == 0))
            .filter(|x| self.eco_of(x.pos) == eco)
            .count() as u32;
        idle > reserved
    }

    /// Material requests of a site.
    fn order_material(&mut self, id: Id) {
        let site = self.entities.building(id).unwrap().site.clone().unwrap();
        // while a priority site needs boards (stone), only priority sites
        // request them; gold is never restricted
        let prio_needs: [bool; 2] = if self.entities.building(id).is_some_and(|b| b.priority) {
            [false; 2]
        } else {
            let (owner, eco) = (self.entities.get(id).map_or(0, |e| e.owner), self.entity_eco(id));
            let prio = self.priority_sites(owner, eco);
            let needs = |k: usize| prio.iter().any(|(id, s)| s.cost[k] > s.consumed[k] && !self.stays_level(*id, s));
            [needs(0), needs(1)]
        };
        let goods = [good::BOARD, good::STONE, good::GOLDBAR];
        let limit = self.numbers().pile as u8;
        for k in 0..3 {
            if site.cost[k] == 0 || site.piles[k] == 0 {
                continue;
            }
            let Some(p) = self.entities.pile(site.piles[k]) else {
                continue;
            };
            if k < 2 && prio_needs[k] {
                continue;
            }
            let need = site.cost[k].saturating_sub(site.consumed[k]);
            if p.amount + p.coming < need.min(limit) {
                self.requests[goods[k] as usize].push(id);
            }
        }
    }

    fn idle_nearest(&self, owner: u8, stype: u16, near: Pos, eco: u32) -> Option<Id> {
        let mut best: Option<(i32, std::cmp::Reverse<(u32, u32)>, Id)> = None;
        for e in self.entities.of(owner) {
            let Kind::Settler(s) = &e.kind else { continue };
            if e.owner != owner
                || s.stype != stype
                || !s.is_idle()
                || s.home != 0
                || self.eco_of(e.pos) != eco
            {
                continue;
            }
            // ties: the one nearest the head of the offer list
            let key = (
                e.pos.dist(near),
                std::cmp::Reverse(crate::eco::offer_rank(e, s)),
                e.id,
            );
            if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                best = Some(key);
            }
        }
        best.map(|b| b.2)
    }

    fn call_digger(&mut self, id: Id, site: &Site) {
        if site.level_left == 0 || site.diggers.len() >= site.max_diggers as usize {
            return;
        }
        if !site.diggers.is_empty() && site.level_left / (site.diggers.len() as u32) < 10 {
            return;
        }
        if !self.worker_allowed(id, settler::DIGGER) {
            return;
        }
        let (owner, at) = self.entities.get(id).map(|e| (e.owner, e.pos)).unwrap();
        let eco = self.entity_eco(id);
        let Some(d) = self.idle_nearest(owner, settler::DIGGER, at, eco) else {
            return;
        };
        let s = self.site_mut(id);
        s.diggers.push(d);
        s.digger_came = true;
        self.start_activity(
            d,
            Activity::Dig {
                site: id,
                cell: Some(at),
                until: 0,
            },
        );
    }

    fn call_builder(&mut self, id: Id, info: &BuildingInfo) {
        let site = self.entities.building(id).unwrap().site.clone().unwrap();
        let slots = info.builders.len().max(1);
        if site.builders.len() >= slots {
            return;
        }
        let on_site: u8 = site
            .piles
            .iter()
            .filter_map(|&p| self.entities.pile(p))
            .map(|p| p.amount)
            .sum();
        // what was taken last may still have to be built in: somebody has to come for that
        let begun = self.tweaks.small_repairs && site.builders.is_empty() && self.work_begun(&site);
        if on_site == 0 && !begun || !self.worker_allowed(id, settler::BUILDER) {
            return;
        }
        let (owner, at) = self.entities.get(id).map(|e| (e.owner, e.pos)).unwrap();
        let eco = self.entity_eco(id);
        let Some(bld) = self.idle_nearest(owner, settler::BUILDER, at, eco) else {
            return;
        };
        let slot = (0..slots as u8)
            .find(|s| !site.builders.iter().any(|b| b.0 == *s))
            .unwrap_or(0);
        self.site_mut(id).builders.push((slot, bld));
        self.start_activity(
            bld,
            Activity::Build {
                site: id,
                slot,
                until: 0,
            },
        );
    }

    /// Material that was taken is not built in yet.
    fn work_begun(&self, site: &Site) -> bool {
        let units: u32 = site.consumed.iter().map(|&c| u32::from(c)).sum();
        site.work_done < self.numbers().work_per_unit as u32 * units
    }

    /// Is there anything to do for builder `id`, who is on his way to a site
    /// (`Tweaks::small_repairs`)? Something lies there or is being brought, or he has to build in
    /// what was taken last, if nobody else does.
    pub(crate) fn builder_needed(&self, id: Id, builder: Id) -> bool {
        let Some(site) = self.entities.building(id).and_then(|b| b.site.as_ref()) else {
            return true;
        };
        let material = site.piles.iter().filter_map(|&p| self.entities.pile(p)).any(|p| p.amount + p.coming > 0);
        let first = site.builders.iter().map(|b| b.1).find(|&b| {
            // (whoever works there already, or else the first of those on their way)
            matches!(self.entities.settler(b).map(|s| &s.activity), Some(Activity::Build { until, .. }) if *until != 0)
        });
        let first = first.or_else(|| site.builders.first().map(|b| b.1));
        material || self.work_begun(site) && first == Some(builder)
    }

    /// A builder worked `ticks` ticks: add work, consume material ahead of it.
    /// Returns false if the site has run out of material.
    pub fn site_work(&mut self, id: Id, ticks: u32) -> bool {
        let Some(b) = self.entities.building(id) else {
            return false;
        };
        let Some(site) = b.site.clone() else {
            return false;
        };
        let units: u32 = site.consumed.iter().map(|&c| c as u32).sum();
        if site.work_done >= self.numbers().work_per_unit as u32 * units {
            // take the next unit: boards, stone, gold
            let mut took = false;
            for k in 0..3 {
                if site.consumed[k] < site.cost[k] {
                    if let Some(p) = self.entities.pile_mut(site.piles[k]) {
                        if p.available() > 0 {
                            p.amount -= 1;
                            took = true;
                            self.site_mut(id).consumed[k] += 1;
                            break;
                        }
                    }
                }
            }
            if !took && units < site.cost.iter().map(|&c| c as u32).sum::<u32>() {
                return false;
            }
        }
        let s = self.site_mut(id);
        let before = s.work_done;
        s.work_done = (before + ticks).min(s.work_total);
        let (now, all) = (s.work_done, s.work_total.max(1));
        if self.numbers().sites_attacked != 0 {
            // half of its health grows with the work, the rest comes when it is ready
            let full = self.site_full_health(id);
            let part = |done: u32| full / 2 * done as i32 / all as i32;
            if let Some(e) = self.entities.get_mut(id) {
                e.health = (e.health + part(now) - part(before)).clamp(1, full.max(1));
            }
        }
        true
    }

    fn site_full_health(&self, id: Id) -> i32 {
        let b = self.entities.get(id).zip(self.entities.building(id));
        b.and_then(|(e, b)| self.building_info(e.tribe, b.btype)).map_or(1, |i| crate::military::full_health(&i).max(1))
    }

    /// Stakes (`OBJECT_PEG01`) at the footprint's farthest cell in each of
    /// the six spiral directions.
    fn plant_stakes(&mut self, info: &BuildingInfo, at: Pos) {
        let sp = crate::grid::Spiral::get();
        let mut best: [Option<(u8, Pos)>; 6] = [None; 6];
        for c in cells(info, &info.footprint, at) {
            let (dx, dy) = (c.x - at.x, c.y - at.y);
            let Some(e) = sp.entries.iter().find(|e| e.dx as i32 == dx && e.dy as i32 == dy) else {
                continue;
            };
            let d = e.dir as usize % 6;
            if best[d].is_none_or(|(r, _)| e.ring >= r) {
                best[d] = Some((e.ring, c));
            }
        }
        for (r, c) in best.into_iter().flatten() {
            if r >= 1 && self.world.inside(c) {
                let i = self.world.idx(c);
                if self.world.deco[i] == 0 {
                    self.world.deco[i] = STAKE;
                    self.world.deco_stage[i] = 3;
                    self.world.deco_version += 1;
                }
            }
        }
    }

    /// Remove a site's stakes (on completion or demolition).
    pub(crate) fn delete_stakes(&mut self, id: Id) {
        let Some(e) = self.entities.get(id) else { return };
        let (at, owner) = (e.pos, e.owner);
        let Some(b) = self.entities.building(id) else { return };
        let Some(info) = self.building_info(self.tribe_of(owner), b.btype) else {
            return;
        };
        for c in cells(&info, &info.footprint, at) {
            if self.world.inside(c) {
                let i = self.world.idx(c);
                if self.world.deco[i] == STAKE {
                    self.world.deco[i] = 0;
                    self.world.deco_version += 1;
                }
            }
        }
    }

    fn complete_site(&mut self, id: Id) {
        self.delete_stakes(id);
        let site = self.entities.building_mut(id).unwrap().site.take().unwrap();
        for p in site.piles {
            if p != 0 {
                self.remove_pile(p);
            }
        }
        for (_, b) in &site.builders {
            // builders who already worked (until set) walk to a resting place
            let worked = matches!(
                self.entities.settler(*b).map(|s| &s.activity),
                Some(Activity::Build { until, .. }) if *until != 0
            );
            self.release_settler(*b);
            if worked {
                self.builder_rest(*b);
            }
        }
        for d in &site.diggers {
            self.release_settler(*d);
        }
        if self.numbers().sites_attacked != 0 {
            let full = self.site_full_health(id);
            if let Some(e) = self.entities.get_mut(id) {
                e.health = (e.health + full / 2).min(full);
            }
        }
        self.finish_building(id);
    }

    /// The empty pile of a house at `at` for one of its goods. Several may lie on one cell (tools
    /// of the Vikings' and the Mayans' smith).
    fn create_slot(&mut self, id: Id, at: Pos, slot: &PileSlot) -> Option<Id> {
        let pos = at.offset(slot.offset.0, slot.offset.1);
        let (role, good) = slot_use(slot);
        self.world.inside(pos).then(|| self.create_pile(pos, good, 0, role, id))?
    }

    /// In matches of older releases a smith has no pile for a tool that shares its cell with another, and never
    /// makes it. He gets what he lacks; whether there was something.
    pub(crate) fn add_missing_piles(&mut self, id: Id, info: &BuildingInfo) -> bool {
        let Some(at) = self.entities.get(id).map(|e| e.pos) else {
            return false;
        };
        let mut added = false;
        for (k, slot) in info.piles.iter().enumerate() {
            let (role, good) = slot_use(slot);
            let has = |p: &Id| self.entities.pile(*p).is_some_and(|p| p.role == role && p.good == good);
            if self.entities.building(id).is_none_or(|b| b.piles.iter().any(has)) {
                continue;
            }
            let Some(p) = self.create_slot(id, at, slot) else { continue };
            let piles = &mut self.entities.building_mut(id).unwrap().piles;
            piles.insert(k.min(piles.len()), p);
            added = true;
        }
        added
    }

    /// The building becomes ready: piles, role.
    fn finish_building(&mut self, id: Id) {
        let (owner, at, btype) = {
            let e = self.entities.get(id).unwrap();
            (e.owner, e.pos, self.entities.building(id).unwrap().btype)
        };
        self.tally_building(owner, btype);
        self.happens_to(id, |player, building, at| Happened::Finished { player, building, at });
        if btype == crate::ids::building::STORAGEAREA {
            self.notice(owner, at, Notice::StorageReady);
        }
        let info = self.building_info(self.tribe_of(owner), btype).unwrap();
        let piles = info.piles.iter().filter_map(|slot| self.create_slot(id, at, slot)).collect();
        let strikers = self
            .entities
            .of(owner)
            .filter(|e| e.owner == owner && matches!(&e.kind, Kind::Settler(s) if s.strike))
            .count() as u16;
        let residents = self.residents(owner, &info);
        let rules = self.rules();
        let b = self.entities.building_mut(id).unwrap();
        b.piles = piles;
        b.role = if info.inhabitant > 0 {
            RoleState::NeedWorker
        } else {
            RoleState::Rest { counter: 0 }
        };
        if info.house_kind == house::MINE {
            b.credits = 10; // mines start with 10 work credits
        }
        let mut beds = 0;
        let mut mana = 0;
        match info.house_kind {
            house::RESIDENCE => {
                // strikers count as already released
                let cap = residents;
                b.to_release = cap.saturating_sub(strikers);
                beds = cap as u32;
            }
            house::BIGTEMPLE => {
                b.to_release = rules.numbers.priests as u16;
                b.role = RoleState::WorkCheck;
                mana = rules
                    .config
                    .int("MAGIC", "ManaPerBigTemple", 8)
                    .clamp(0, 999) as u32;
            }
            _ => {}
        }
        if let Some(p) = self.player_mut(owner) {
            p.beds += beds;
            p.mana += mana;
            p.mana_total += mana;
        }
        self.sched.register(id, first_update(btype, info.house_kind));
    }

    /// Settler goes back to idle (on the offer list).
    pub fn release_settler(&mut self, id: Id) {
        let tick = self.tick;
        if let Some(s) = self.entities.settler_mut(id) {
            s.activity = Activity::Idle;
            s.walker.stop();
            s.vpos = None;
            s.visible = true;
            s.idle_since = tick;
            s.home = 0;
            if !s.strike {
                // stands and walks in his own pose again (not the last job's)
                s.anim = 0;
            }
            self.sched.register(id, 1);
        }
        self.set_free(id);
    }

    /// A site that is stopped lets everybody go who works for it or brings it something;
    /// what has been levelled and built stays, and what was brought, too, or else ([`Game::is_cleared`]) others get it.
    /// Goods that are on their way are dropped there and then; not so for our own computer players
    /// ([`Game::brings_on`]).
    pub(crate) fn stop_site(&mut self, id: Id) {
        let Some(site) = self.entities.building_mut(id).and_then(|b| {
            b.priority &= b.site.is_none();
            b.site.as_mut()
        }) else {
            return;
        };
        let diggers = std::mem::take(&mut site.diggers);
        let builders = std::mem::take(&mut site.builders);
        let (dig, piles) = (site.dig.clone(), site.piles);
        for (c, _) in dig {
            let i = self.world.idx(c);
            self.world.flags[i] &= !flag::WORK;
        }
        for d in diggers {
            self.release_settler(d);
        }
        for (_, b) in builders {
            let worked = matches!(self.entities.settler(b).map(|s| &s.activity), Some(Activity::Build { until, .. }) if *until != 0);
            self.release_settler(b);
            if worked {
                self.builder_rest(b);
            }
        }
        let brings_on = self.brings_on(self.entities.get(id).map_or(0, |e| e.owner));
        self.carriers_let_go(&piles, brings_on);
    }

    pub fn demolish(&mut self, id: Id, by_player: bool) {
        let Some(e) = self.entities.get(id) else {
            return;
        };
        let (owner, at, tribe) = (e.owner, e.pos, e.tribe);
        let Some(b) = self.entities.building(id).cloned() else {
            return;
        };
        // the building's own tribe (a captured tower keeps its look and footprint)
        let Some(info) = self.building_info(tribe, b.btype) else {
            return;
        };
        let by = self.culprit;
        self.happens_to(id, |player, building, at| Happened::Gone { player, building, btype: b.btype, at, by });
        if b.site.is_some() {
            self.delete_stakes(id);
        } else if info.house_kind == house::BIGTEMPLE && self.numbers().temple_loss > 0 {
            let gave = self.rules().config.int("MAGIC", "ManaPerBigTemple", 8);
            let gone = gave * self.numbers().temple_loss / 100;
            if let Some(p) = self.player_mut(owner) {
                p.mana = p.mana.saturating_sub(gone.max(0) as _);
            }
        }
        self.falls.push(crate::game::Fall { at, btype: b.btype, big: info.big, destroyed: !by_player });
        // whoever brings something here or was to fetch something is free where he is
        let own: Vec<Id> = b.site.iter().flat_map(|s| s.piles).chain(b.piles.iter().copied()).filter(|&p| p != 0).collect();
        self.carriers_let_go(&own, false);
        // (builders who have worked step aside, once the place is clear)
        let hammered = |b: &Id| matches!(self.entities.settler(*b).map(|s| &s.activity), Some(Activity::Build { until, .. }) if *until != 0);
        let tired: Vec<Id> = b.site.iter().flat_map(|s| s.builders.iter().map(|b| b.1)).filter(hammered).collect();
        // material refund: half of what is built in (site) or of the cost
        let refund: [u8; 3] = if !by_player {
            [0; 3]
        } else if let Some(site) = &b.site {
            [
                site.consumed[0] / 2,
                site.consumed[1] / 2,
                site.consumed[2] / 2,
            ]
        } else {
            [
                (info.boards.max(0) / 2) as u8,
                (info.stone.max(0) / 2) as u8,
                (info.gold.max(0) / 2) as u8,
            ]
        };
        if b.site.is_none() && info.house_kind == house::RESIDENCE {
            let residents = self.residents(owner, &info);
            if let Some(p) = self.player_mut(owner) {
                p.beds = p.beds.saturating_sub(residents.into());
            }
        }
        if let Some(site) = &b.site {
            if !site.dig.is_empty() {
                if let Some(p) = self.player_mut(owner) {
                    p.levelling_sites = p.levelling_sites.saturating_sub(1);
                }
            }
            for &(c, _) in &site.dig {
                let i = self.world.idx(c);
                self.world.flags[i] &= !(flag::DIG | flag::WORK);
            }
            for s in site
                .diggers
                .iter()
                .chain(site.builders.iter().map(|b| &b.1))
            {
                self.release_settler(*s);
            }
            for p in site.piles {
                if let Some(pl) = self.entities.pile_mut(p) {
                    pl.role = PileRole::Anywhere;
                    pl.building = 0;
                }
            }
        }
        for p in &b.piles {
            if let Some(pl) = self.entities.pile_mut(*p) {
                pl.role = PileRole::Anywhere;
                pl.building = 0;
            }
        }
        // what lies there and nobody comes for goes beside the place, so that something can be
        // built there again
        let place = if self.tweaks.small_repairs { cells(&info, &info.footprint, at) } else { Vec::new() };
        let mut beside: Vec<(u8, u8)> = Vec::new();
        for p in own.into_iter().filter(|_| !place.is_empty()) {
            let Some((good, n)) = self.entities.pile(p).filter(|p| p.leaving == 0 && p.coming == 0).map(|p| (p.good, p.amount)) else {
                continue;
            };
            if place.contains(&self.entity_pos(p)) {
                self.remove_pile(p);
                beside.push((good, n));
            }
        }
        if b.worker != 0 {
            self.release_worker(id, b.worker, at.offset(info.door.0, info.door.1));
        }
        if by_player && self.dark_playable(owner) {
            self.dark_refund(owner, b.btype);
        }
        for r in &mut self.requests {
            r.retain(|&x| x != id);
        }
        let mut changed = Vec::new();
        for c in cells(&info, &info.footprint, at) {
            let i = self.world.idx(c);
            self.world.flags[i] &= !(flag::BUILDING | flag::BLOCKED | flag::REPELLING);
            if self.world.pile[i] == 0 {
                self.world.set_move_class(c, self.world.class_when_free(c));
            }
            changed.push(c);
        }
        let hot = self.world.idx(at);
        if self.world.map_obj[hot] == id {
            self.world.map_obj[hot] = 0;
        }
        if let Some(t) = self.tiling.as_mut() {
            t.update(&self.world, &changed);
        }
        if let Some(e) = self.entities.get_mut(id) {
            e.alive = false;
        }
        self.leave_shore(&info, at);
        self.sched.bury(id);
        for (k, g) in [good::BOARD, good::STONE, good::GOLDBAR]
            .into_iter()
            .enumerate()
        {
            if refund[k] > 0 {
                self.drop_goods_beside(at, g, refund[k], &place);
            }
        }
        for (good, n) in beside.into_iter().filter(|x| x.1 > 0) {
            self.drop_goods_beside(at, good, n, &place);
        }
        for b in tired {
            self.builder_rest(b);
        }
    }

    /// The inhabitant of a removed building becomes a free (jobless) settler
    /// of his profession again. Who was still to fetch the tool for it leaves it and stays a
    /// carrier.
    fn release_worker(&mut self, building: Id, w: Id, door: Pos) {
        let Some(s) = self.entities.settler(w).cloned() else {
            return;
        };
        if s.home != building
            && !matches!(s.activity, Activity::Convert { then, .. } if then == building)
        {
            return;
        }
        if let Activity::Job(run) = &s.activity {
            if let (Some(t), true) = (run.target, run.reserved) {
                self.release_work_cell(t);
            }
            if s.carrying != 0 {
                let pos = self.entities.get(w).unwrap().pos;
                self.drop_goods(pos, s.carrying, 1);
                self.entities.settler_mut(w).unwrap().carrying = 0;
            }
        }
        if !s.visible {
            // he was inside: step out next to the door
            if let Some(p) = self.free_cell_near(door) {
                let old = self.entities.get(w).unwrap().pos;
                let oi = self.world.idx(old);
                if self.world.map_obj[oi] == w {
                    self.world.map_obj[oi] = 0;
                }
                let i = self.world.idx(p);
                self.world.map_obj[i] = w;
                let e = self.entities.get_mut(w).unwrap();
                e.pos = p;
            }
        }
        if let Activity::Convert { tool_pile, .. } = s.activity {
            if let Some(p) = self.entities.pile_mut(tool_pile) {
                p.leaving = p.leaving.saturating_sub(1);
            }
            self.release_slot_if_empty(tool_pile);
            self.lays_tool_down(w);
        }
        self.release_settler(w);
        if self.tweaks.tools_left > 0 {
            self.to_carrier(w, self.entity_pos(w));
        }
    }
}

//! Production per building kind: job choice, smiths' products,
//! mines, ranches, temples.

use crate::entity::{Building, Id, Kind, PileRole, RoleState};
use crate::game::Game;
use crate::grid::{Pos, Spiral};
use crate::ids::{HERD, building, good, house, plant, settler};
use crate::nature::Search;
use crate::rules::Rules;
use wusel_formats::gamedata::BuildingInfo;

/// What a building in WORK_CHECK does next.
pub enum Next {
    /// Start job list `.0` (with an optional target cell).
    Job(i32, Option<Pos>),
    /// Nothing to do: check again after n ticks.
    Wait(u32),
    /// Skip the job and rest (failed mining attempt).
    Rest,
}

/// House kinds whose role employs a worker (others are idle for now).
pub fn has_worker_role(kind: i32) -> bool {
    matches!(
        kind,
        house::SIMPLE
            | house::WORKUP
            | house::ANIMALRANCH
            | house::PRODUCTION
            | house::GATHER
            | house::MINE
            | house::FARM
            | house::SMALLTEMPLE
            | house::WORKSHOP
    )
}

/// Default automatic weapon shares: sword 50 %, bow 50 %.
pub fn default_weapon_pct(_tribe: u8) -> Vec<u8> {
    let mut v = vec![0; good::COUNT];
    v[good::SWORD as usize] = 50;
    v[good::BOW as usize] = 50;
    v
}

/// The tribe's special weapon, if it does not use swords.
pub fn special_weapon(tribe: u8) -> Option<u8> {
    match tribe {
        1 => Some(good::BATTLEAXE),
        2 => Some(good::BLOWGUN),
        4 => Some(good::BACKPACKCATAPULT),
        _ => crate::folk::get(tribe).map(|f| f.weapon).filter(|&w| w != good::SWORD),
    }
}

/// Mine type → resource kind (high nibble) and food preference.
pub fn mine_kind(btype: u16) -> Option<(u8, [u8; 3])> {
    use good::{BREAD, FISH, MEAT};
    Some(match btype {
        building::STONEMINE => (0x5, [BREAD, MEAT, FISH]),
        building::IRONMINE => (0x2, [MEAT, BREAD, FISH]),
        building::GOLDMINE => (0x3, [FISH, BREAD, MEAT]),
        building::COALMINE => (0x1, [BREAD, MEAT, FISH]),
        building::SULFURMINE => (0x4, [MEAT, BREAD, FISH]),
        _ => return None,
    })
}

/// Round robin over `goods` starting after `last`: the first with an
/// order > 0 (100 = continuous). What there is `enough` of is made only if
/// somebody ordered a number of it.
fn find_order(goods: &[u8], last: u8, orders: &[u8], enough: &[u8]) -> Option<u8> {
    let n = goods.len();
    let start = goods.iter().position(|&g| g == last).map_or(0, |i| i + 1);
    for k in 0..n {
        let g = goods[(start + k) % n];
        let o = *orders.get(g as usize)?;
        if o > 0 && !(o == 100 && enough.contains(&g)) {
            return Some(g);
        }
    }
    None
}

/// Takes the next order (see `find_order`): a number that was ordered goes down.
fn select_order(goods: &[u8], last: u8, orders: &mut [u8], enough: &[u8]) -> Option<u8> {
    let g = find_order(goods, last, orders, enough)?;
    let o = &mut orders[g as usize];
    if *o != 100 {
        *o -= 1;
    }
    Some(g)
}

/// Rounds of 14 ticks somebody rests after his work, besides one at its beginning and one at its
/// end.
pub(crate) fn rest_rounds(info: &BuildingInfo) -> u16 {
    let least = if info.house_kind == house::MINE { 4 } else { 0 };
    info.production_delay.max(least) as u16
}

/// Ticks from one piece of work to the next in a house whose people stay at home (a workshop, a
/// mine that finds something, a ranch, a small temple), if nothing is ever missing. None: they go
/// out for it.
pub fn round_ticks(rules: &Rules, tribe: u8, btype: u16) -> Option<u32> {
    let info = rules.data.buildings.get(usize::from(tribe))?.get(&btype.into())?;
    let rest = 14 * (u32::from(rest_rounds(info)) + 2);
    // (one tick to see that there is work, one to begin it)
    let round = |list: &i32| Some(crate::job::list_ticks(rules, tribe, *list, info.door)? + rest + 2);
    match info.house_kind {
        // five times "fetch a log", then "burn" (which takes the sixth)
        house::WORKUP if btype == building::CHARCOALMAKER && info.anim_lists.len() >= 2 => {
            let logs = rules.numbers.charcoal_input.max(1) as u32;
            Some((logs - 1) * round(&info.anim_lists[1])? + round(&info.anim_lists[0])?)
        }
        house::WORKUP | house::PRODUCTION | house::SMALLTEMPLE | house::ANIMALRANCH | house::MINE => {
            let person = rules.data.settlers.get(usize::from(tribe))?.get(&info.inhabitant);
            round(info.anim_lists.first().or(person.and_then(|s| s.anim_lists.get(1)))?)
        }
        _ => None,
    }
}

impl Game {
    /// Kind-specific start condition and job choice.
    pub(crate) fn choose_job(&mut self, id: Id, b: &Building, info: &BuildingInfo) -> Next {
        let piles: Vec<(Id, crate::entity::Pile)> = b
            .piles
            .iter()
            .filter_map(|&p| self.entities.pile(p).map(|x| (p, x.clone())))
            .collect();
        let outs: Vec<&crate::entity::Pile> = piles
            .iter()
            .map(|p| &p.1)
            .filter(|p| p.role == PileRole::Production)
            .collect();
        let limit = self.numbers().pile as u32;
        let out_full = outs.iter().any(|p| !p.has_space(limit as u8));
        let ins_ok = piles
            .iter()
            .filter(|p| p.1.role == PileRole::Deliver)
            .all(|p| p.1.available() >= 1);
        let Some((tribe, at, owner)) = self.entities.get(id).map(|e| (e.tribe, e.pos, e.owner))
        else {
            return Next::Wait(31);
        };
        let rules = self.rules();
        // (a smith chooses among his products below)
        let one = |k| matches!(k, house::WORKUP | house::ANIMALRANCH | house::GATHER | house::FARM | house::MINE);
        let out_full = match outs[..] {
            [out] if one(info.house_kind) => self.has_enough(id, out.good) || out_full,
            _ => out_full,
        };
        let sinfo = rules.data.settlers[tribe as usize].get(&info.inhabitant);
        let slists: Vec<i32> = sinfo.map(|s| s.anim_lists.clone()).unwrap_or_default();
        let searches: Vec<i32> = sinfo.map(|s| s.searches.clone()).unwrap_or_default();
        let plant_type = sinfo.map_or(-1, |s| s.plant);
        let blists = &info.anim_lists;
        let main = blists.first().or(slists.get(1)).copied().unwrap_or(-1);
        let outdoor = slists.get(1).or(blists.first()).copied().unwrap_or(-1);
        match info.house_kind {
            house::WORKUP => {
                if out_full || !ins_ok {
                    return Next::Wait(31);
                }
                if b.btype == building::CHARCOALMAKER && blists.len() >= 2 {
                    // five times "fetch log", then once "burn"
                    let (c, last) = (b.counter, self.numbers().charcoal_input.max(1) - 1);
                    let burns = i64::from(c) >= i64::from(last);
                    self.entities.building_mut(id).unwrap().counter = if burns { 0 } else { c + 1 };
                    let list = if burns { blists[0] } else { blists[1] };
                    return Next::Job(list, None);
                }
                Next::Job(main, None)
            }
            house::PRODUCTION => {
                if piles.len() < info.piles.len() && self.add_missing_piles(id, info) {
                    return Next::Wait(1);
                }
                let sum: u32 = outs.iter().map(|p| (p.amount + p.coming) as u32).sum();
                // A lesson asks for a weapon after its smith had all the time to fill the house with
                // others, and nothing in it takes those away: what was ordered finds room there.
                let ordered_only = sum >= limit && b.btype == building::WEAPONSMITH && self.script.setup.tutorial;
                if sum >= limit && !ordered_only || !ins_ok {
                    return Next::Wait(31);
                }
                let room = |p: &&&crate::entity::Pile| !ordered_only || p.has_space(limit as u8);
                let goods: Vec<u8> = outs.iter().filter(room).map(|p| p.good).collect();
                let enough: Vec<u8> = goods.iter().copied().filter(|&g| self.has_enough(id, g)).collect();
                let line = self.tweaks.tool_line;
                let product = if b.btype == building::TOOLSMITH {
                    let p = self.player_mut(owner).unwrap();
                    let next = Some(p.tool_line()).filter(|_| line).and_then(|l| l.into_iter().find(|g| goods.contains(g)));
                    // (alone it is the first in any case)
                    let goods = next.map_or(goods, |g| vec![g]);
                    select_order(&goods, b.last_product, &mut p.tool_orders, &enough)
                } else if ordered_only {
                    let p = self.player_mut(owner).unwrap();
                    select_order(&goods, b.last_product, &mut p.weapon_orders, &enough)
                } else {
                    self.select_weapon(owner, tribe, &goods, b.last_product, &enough)
                };
                let Some(product) = product else {
                    return Next::Wait(31);
                };
                let bm = self.entities.building_mut(id).unwrap();
                bm.product = product;
                bm.last_product = product;
                Next::Job(main, None)
            }
            house::SMALLTEMPLE => {
                if ins_ok && !piles.is_empty() {
                    Next::Job(main, None)
                } else {
                    Next::Wait(31)
                }
            }
            house::ANIMALRANCH => {
                if b.btype == building::ANIMALRANCH {
                    if out_full {
                        return Next::Wait(31);
                    }
                    if b.counter >= 6 {
                        // the pen is full: one animal goes to the output pile
                        self.entities.building_mut(id).unwrap().counter -= 1;
                        if let Some(&(p, ref pl)) =
                            piles.iter().find(|p| p.1.role == PileRole::Production)
                        {
                            let g = pl.good;
                            let n = self.numbers().output(b.btype);
                            if let Some(pm) = self.entities.pile_mut(p) {
                                pm.add(n, limit as u8);
                            }
                            self.count_produced(owner, g, n);
                        }
                        return Next::Wait(31);
                    }
                }
                if !ins_ok {
                    return Next::Wait(31);
                }
                self.breed(id, b.btype, at.offset(info.flag.0, info.flag.1), owner);
                Next::Job(main, None)
            }
            house::GATHER => {
                if out_full {
                    return Next::Wait(31);
                }
                let sid = searches
                    .iter()
                    .copied()
                    .find(|&x| x > 0)
                    .unwrap_or(info.search_type);
                if sid == crate::animals::SEARCH_VENISON {
                    return self.hunter_next(id, &slists); // animals.rs
                }
                let s = Search::from_id(sid);
                let Some(t) = self.search_area(id, 0, s) else {
                    return Next::Wait(31);
                };
                if s == Search::Fish {
                    // 33 % no catch; otherwise one fish is taken at once
                    let miss = self.rng.percent(self.numbers().fisher_miss as u32);
                    if let Some(b) = self.entities.building_mut(id) {
                        b.catches.insert(0, !miss);
                        b.catches.truncate(crate::idle::RUNS);
                    }
                    if miss {
                        return Next::Job(slists.get(2).copied().unwrap_or(outdoor), Some(t));
                    }
                    if let Some(c) = self.fish_cell(t).filter(|_| !self.tweaks.agreed.endless_fish) {
                        let i = self.world.idx(c);
                        self.world.resource[i] -= 1;
                    }
                }
                Next::Job(outdoor, Some(t))
            }
            house::FARM => {
                let (Some(&harvest), Some(&seed)) = (searches.first(), searches.get(1)) else {
                    return Next::Wait(31);
                };
                if !out_full {
                    if let Some(t) = self.search_area(id, 0, Search::from_id(harvest)) {
                        return Next::Job(outdoor, Some(t));
                    }
                }
                if let Some(t) = self.search_area(id, 1, Search::from_id(seed)) {
                    return Next::Job(slists.get(2).copied().unwrap_or(outdoor), Some(t));
                }
                Next::Wait(31)
            }
            house::SIMPLE => {
                if plant_type != plant::TREE {
                    return match self.healer_update(id) {
                        (true, _) => Next::Job(main, None),
                        (false, wait) => Next::Wait(wait),
                    };
                }
                let sid = *searches.get(1).unwrap_or(&6);
                match self.search_area(id, 1, Search::from_id(sid)) {
                    Some(t) => Next::Job(outdoor, Some(t)),
                    None => Next::Wait(14),
                }
            }
            house::MINE => {
                if out_full {
                    return Next::Wait(31);
                }
                let Some((kind, foods)) = mine_kind(b.btype) else {
                    return Next::Wait(31);
                };
                // AI bonuses; level 0 = human
                let owner = self.entities.get(id).map_or(0, |e| e.owner);
                let lvl = self.ai_bonus_level(owner, crate::ai::steer::dial::FAIR_MINES) as u32;
                let out_amount: u32 = outs.iter().map(|p| p.amount as u32).sum();
                let mut credits = b.credits;
                if credits == 0 {
                    // eat: favourite food 10 credits, the others 2
                    for (k, f) in foods.iter().enumerate() {
                        let pile = piles.iter().find(|p| {
                            p.1.role == PileRole::Deliver && p.1.good == *f && p.1.available() > 0
                        });
                        if let Some(&(pid, _)) = pile {
                            if let Some(pm) = self.entities.pile_mut(pid) {
                                pm.amount -= 1;
                            }
                            let n = self.numbers();
                            credits = if k == 0 { n.meal_favourite } else { n.meal_other } as u16;
                            if lvl >= 2 {
                                credits += if out_amount < 4 { lvl + 3 } else { lvl } as u16;
                            }
                            break;
                        }
                    }
                    if credits == 0 && lvl >= 2 && out_amount < 2 {
                        let (chance, n) = if lvl == 2 { (5, lvl + 3) } else { (25, 10) };
                        if self.rng.percent(chance) {
                            credits = n as u16;
                        }
                    }
                    if credits == 0 {
                        return Next::Wait(31);
                    }
                }
                credits -= 1;
                let mut ok = false;
                let (surely, endless) = (self.tweaks.agreed.mines & 1 != 0, self.tweaks.agreed.mines & 2 != 0);
                if surely {
                    if let Some(i) = self.ore_left(at, kind) {
                        if !endless && (lvl == 0 || self.world.resource[i] & 15 > 1) {
                            self.world.resource[i] -= 1;
                        }
                        ok = true;
                    }
                }
                for _ in 0..if surely { 0 } else { lvl.max(1) } {
                    let e = Spiral::get().entries[self.rng.modulo(64) as usize];
                    let cell = at.offset(e.dx as i32, e.dy as i32);
                    if !self.world.inside(cell) || self.world.walled_off(at, cell) {
                        continue;
                    }
                    let i = self.world.idx(cell);
                    let r = self.world.resource[i];
                    if r >> 4 != kind {
                        continue;
                    }
                    let mut draw = self.rng.modulo(4) as u8;
                    if lvl >= 2 {
                        draw = draw.min(3u8.saturating_sub(lvl as u8));
                    }
                    if draw < (r & 15) {
                        // AI deposits never drop below 1
                        if !endless && (lvl == 0 || r & 15 > 1) {
                            self.world.resource[i] = r - 1;
                        }
                        ok = true;
                    }
                    break;
                }
                let bm = self.entities.building_mut(id).unwrap();
                bm.credits = credits;
                bm.history = ((bm.history << 1) | ok as u16) & 0x7FFF;
                bm.history_len = (bm.history_len + 1).min(15);
                if ok {
                    Next::Job(main, None)
                } else {
                    Next::Rest
                }
            }
            house::WORKSHOP => self.workshop_next(id, b, info), // workshop.rs
            _ => Next::Wait(31),
        }
    }

    /// A cell of the mine at `at` that still has some of its ore, from a random one on.
    fn ore_left(&mut self, at: Pos, kind: u8) -> Option<usize> {
        let from = self.rng.modulo(64) as usize;
        let entries = &Spiral::get().entries[..64];
        entries.iter().cycle().skip(from).take(64).find_map(|e| {
            let c = at.offset(e.dx as i32, e.dy as i32);
            let i = (self.world.inside(c) && !self.world.walled_off(at, c)).then(|| self.world.idx(c))?;
            let r = self.world.resource[i];
            (r >> 4 == kind && r & 15 > 0).then_some(i)
        })
    }

    /// Weaponsmith product: explicit orders first, else automatic shares of
    /// what there is not `enough` of.
    fn select_weapon(&mut self, owner: u8, tribe: u8, goods: &[u8], last: u8, enough: &[u8]) -> Option<u8> {
        if self.ai_has_its_weapons(owner) {
            return None;
        }
        let useless = goods.iter().filter(|&&g| !self.weapon_is_of_use(owner, g));
        let enough = &enough.iter().chain(useless).copied().collect::<Vec<u8>>()[..];
        let p = self.player_mut(owner)?;
        if let Some(g) = select_order(goods, last, &mut p.weapon_orders, enough) {
            return Some(g);
        }
        self.weapon_by_share(owner, tribe, goods, last, enough)
    }

    /// The weapon that is made without an order.
    fn weapon_by_share(&self, owner: u8, tribe: u8, goods: &[u8], last: u8, enough: &[u8]) -> Option<u8> {
        let p = self.players.get(usize::from(owner).checked_sub(1)?)?;
        if !p.auto_weapons {
            return None;
        }
        let special = special_weapon(tribe);
        let kinds: Vec<u8> = [good::SWORD, good::BOW, good::ARMOR]
            .into_iter()
            .chain(special)
            .collect();
        let made = |g: u8| p.weapons_made[g as usize] as u64;
        let total: u64 = kinds.iter().map(|&g| made(g)).sum();
        let makes = |g: u8| p.weapon_pct[g as usize] > 0 && goods.contains(&g) && !enough.contains(&g);
        for &g in &kinds[..3] {
            let pct = p.weapon_pct[g as usize] as u64;
            if makes(g) && made(g) <= total * pct / 100 {
                return Some(g);
            }
        }
        if let Some(s) = special.filter(|&s| makes(s)) {
            return Some(s);
        }
        if enough.is_empty() {
            return (last != 0).then_some(last);
        }
        // (the shares wait for a weapon of which there is enough: another one is made meanwhile)
        kinds.into_iter().find(|&g| makes(g))
    }

    /// Whether a smith has something to make, so that he begins as soon as he looks.
    pub(crate) fn smith_has_work(&self, id: Id, b: &Building) -> bool {
        let Some((owner, tribe)) = self.entities.get(id).map(|e| (e.owner, e.tribe)) else { return false };
        let Some(p) = self.players.get(usize::from(owner).wrapping_sub(1)) else { return false };
        let piles = b.piles.iter().filter_map(|&p| self.entities.pile(p));
        let goods: Vec<u8> = piles.filter(|p| p.role == PileRole::Production).map(|p| p.good).collect();
        if b.btype == building::TOOLSMITH {
            return find_order(&goods, b.last_product, &p.tool_orders, &b.enough).is_some();
        }
        if self.ai_has_its_weapons(owner) {
            return false;
        }
        let useless = goods.iter().filter(|&&g| !self.weapon_is_of_use(owner, g));
        let enough: Vec<u8> = b.enough.iter().chain(useless).copied().collect();
        find_order(&goods, b.last_product, &p.weapon_orders, &enough).is_some()
            || self.weapon_by_share(owner, tribe, &goods, b.last_product, &enough).is_some()
    }

    /// Productivity of a mine in percent: successes of the last 15 attempts.
    pub fn mine_productivity(&self, id: Id) -> u32 {
        self.entities
            .building(id)
            .map_or(0, |b| b.history.count_ones() * 100 / 15)
    }

    /// Pieces the worker of `building` puts down at once.
    pub(crate) fn output_of(&self, building: Id) -> u8 {
        self.entities.building(building).map_or(1, |b| self.numbers().output(b.btype))
    }

    /// Statistics: `n` pieces of a good were produced into a production pile.
    pub fn count_produced(&mut self, owner: u8, g: u8, n: u8) {
        if let Some(p) = self.player_mut(owner) {
            if let Some(c) = p.produced.get_mut(g as usize) {
                *c += n as u32;
            }
        }
    }

    /// The worker of `building` checked in after a job (end of every job list).
    pub(crate) fn job_finished(&mut self, building: Id) {
        let Some(owner) = self.entities.get(building).map(|e| e.owner) else {
            return;
        };
        let Some((role, btype)) = self.entities.building(building).map(|b| (b.role, b.btype)) else {
            return;
        };
        if role != RoleState::Working {
            return;
        }
        let kind = self.building_info(self.tribe_of(owner), btype).map(|i| i.house_kind);
        if kind == Some(house::SMALLTEMPLE) {
            let m = self.rules().config.int("MAGIC", "ManaPerDonation", 1).clamp(1, 99) as u32;
            if let Some(p) = self.player_mut(owner) {
                p.mana += m;
                p.mana_total += m;
            }
        }
    }

    /// Where somebody new comes out of the door of a house: on its cell, if nobody stands there.
    /// In the original he waits until it is free, so that a crowd at the temple or somebody frozen
    /// keeps the priests in; with `Tweaks::small_repairs` he steps out beside it.
    fn way_out(&self, door: Pos) -> Option<Pos> {
        let free = |c: &Pos| self.world.inside(*c) && self.world.free(*c);
        if free(&door) || !self.tweaks.small_repairs || !self.world.inside(door) {
            return Some(door).filter(free);
        }
        let sector = self.tiling().sector(&self.world, door);
        let near = crate::grid::Spiral::get().up_to(4).iter().map(|e| door.offset(e.dx as i32, e.dy as i32));
        near.into_iter().find(|c| free(c) && self.tiling().sector(&self.world, *c) == sector)
    }

    /// A ranch: whether the herd grows is known when its people begin to feed it.
    fn breed(&mut self, id: Id, btype: u16, flag: Pos, owner: u8) {
        let herd = self.entities.building(id).map_or(0, |b| b.counter);
        let donkeys = btype == building::DONKEYRANCH;
        let room = if donkeys { self.numbers().young_donkeys.max(0) as u32 } else { 6 };
        // (sheep and pigs: 77 %, a draw above 23 %)
        let grows = if donkeys {
            self.rng.percent(self.numbers().donkey_chance as u32)
        } else {
            self.rng.next() > 23 * 65536 / 100
        };
        if !grows {
            return;
        }
        if donkeys && herd >= room {
            // the pen is full: one of them goes to work
            let free = self.world.inside(flag) && self.world.free(flag);
            if free && self.spawn_settler(owner, settler::DONKEY, flag).is_some() {
                self.entities.building_mut(id).unwrap().counter -= 1;
            }
            return;
        }
        self.entities.building_mut(id).unwrap().counter = (herd + 1).min(room);
        self.stirs.push((id, HERD));
    }

    /// Big temple: releases up to 10 priests, one per rest period.
    pub(crate) fn update_big_temple(&mut self, id: Id, b: &Building, info: &BuildingInfo) {
        let pd = info.production_delay as u16;
        match b.role {
            RoleState::Rest { counter } if counter <= pd => {
                self.entities.building_mut(id).unwrap().role = RoleState::Rest {
                    counter: counter + 1,
                };
                self.sched.register(id, 14);
            }
            RoleState::Rest { .. } => {
                let Some((owner, at)) = self.entities.get(id).map(|e| (e.owner, e.pos)) else {
                    return;
                };
                let out = self.way_out(at.offset(info.door.0, info.door.1));
                let out = out.filter(|_| b.working && b.to_release > 0);
                if let Some((priest, c)) = out.and_then(|c| Some((self.spawn_settler(owner, settler::PRIEST, c)?, c))) {
                    // (he obeys from his first step on, like a soldier)
                    self.make_unit(priest);
                    self.entities.building_mut(id).unwrap().to_release -= 1;
                    let place = self.first_work_center(owner, b.btype).filter(|&first| first != b.work_center);
                    if self.tweaks.priests_place && place.is_some() {
                        self.gather_at(priest, c, at.offset(b.work_center.0, b.work_center.1));
                    }
                }
                let bm = self.entities.building_mut(id).unwrap();
                bm.role = RoleState::Rest { counter: 0 };
                if bm.to_release > 0 {
                    self.sched.register(id, 14);
                }
            }
            _ => {
                self.entities.building_mut(id).unwrap().role = RoleState::Rest { counter: pd + 1 };
                self.sched.register(id, 31);
            }
        }
    }

    /// Number of goods in a building's output piles (smiths: all of them).
    pub fn output_total(&self, id: Id) -> u32 {
        self.entities.building(id).map_or(0, |b| {
            b.piles
                .iter()
                .filter_map(|&p| self.entities.pile(p))
                .filter(|p| p.role == PileRole::Production)
                .map(|p| p.amount as u32)
                .sum()
        })
    }

    /// Units of `good` a player's settlers are carrying right now.
    pub fn count_carrying(&self, player: u8, good: u8) -> u32 {
        self.entities
            .of(player)
            .filter(|e| {
                e.owner == player
                    && e.alive
                    && matches!(&e.kind, Kind::Settler(s) if s.carrying == good)
            })
            .count() as u32
    }

    /// All goods of a player in piles, per good (statistics).
    pub fn stock(&self, player: u8) -> Vec<u32> {
        let mut v = vec![0u32; good::COUNT];
        for e in self.entities.of(player) {
            if let Kind::Pile(p) = &e.kind {
                if e.owner == player && e.alive && (p.good as usize) < good::COUNT {
                    v[p.good as usize] += p.amount as u32;
                }
            }
        }
        v
    }
}

//! The Dark Tribe as one of the tribes people and computers play (chosen in
//! the lobby; that of the campaigns has rules of its own in the rest of this
//! module and is not touched by any of this).
//!
//! It knows one currency, mana, grown in mushroom farms on dark land. Its
//! buildings ([`set`]) rise by themselves, faster with slaves; dark land
//! spreads around them and by dark gardeners, and the more there is of it,
//! the stronger the tribe's soldiers fight away from home. Slaves come from a
//! camp, from shamans and with conquered land; three of them more than double
//! a farm, those without work end in the temple. Temple and fortress throw
//! fire at attackers.

use super::{
    BOWMAN, DARK_GARDENER, DarkEvent, ENDLESS, ORDER_SLOTS, SHAMAN, SLAVE, SWORDSMAN, Task, set,
};
use crate::entity::{Entity, Id, Kind, Site};
use crate::game::{Command, Game};
use crate::grid::{DIRS, Pos, Spiral};
use crate::magic::{Future, FutureKind};
use crate::military::{DARK_TRIBE, DOOR_TYPE, warrior_type};
use crate::rules::Rules;
use crate::start_goods::Least;
use crate::world::flag;
use wusel_formats::gamedata::BuildingInfo;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::Arc;

/// Slaves a camp brings in, one after the other.
pub const CAMP_SLAVES: i32 = 8;
/// Mana in a full sphere (eight mushrooms) from a farm without slaves, and
/// what each slave at the farm adds.
pub const SPHERE_MANA: u32 = 10;
pub const SLAVE_MANA: u32 = 4;
/// Slaves a farm (a site) has work for.
pub const FARM_SLAVES: usize = 3;
pub const SITE_SLAVES: usize = 4;
/// Slaves without work that are kept; the temple takes the others, for this
/// much mana.
const SPARE_SLAVES: usize = 6;
const SACRIFICE: u32 = 3;
/// Cells of own dark land that count as much as one board or stone in a
/// building of the other tribes for the fighting strength.
pub const LAND_PER_UNIT: u32 = 40;
/// Of the enemy's people who stand on conquered land, so many percent do not
/// get away.
const CAUGHT: u32 = 33;

/// Ticks between two rounds of spreading, producing and fire.
const STEP: u32 = 14;
/// A round heals one cell in so many of other tribes' dark land.
const HEAL_EVERY: i32 = 64;
/// Cells a gardener's work turns: this far around him.
const PATCH: usize = 2;

/// Fire of the temple (fortress): how far, damage per bolt, bolts per round
/// (at most one per farm), rounds between them, mana per bolt.
const FIRE_TEMPLE: i32 = 15;
const FIRE_FORTRESS: i32 = 12;
const FIRE_DAMAGE: i32 = 24;
const FIRE_BOLTS: usize = 3;
const FIRE_ROUNDS: u32 = 2;
const FIRE_MANA: u32 = 1;

/// What the start gives at few / medium / many resources, like the script of
/// the other tribes: mana, slaves, gardeners, swordsmen, bowmen.
const START: [(u32, u32, u32, u32, u32); 3] = [(70, 6, 1, 6, 2), (130, 9, 2, 10, 4), (260, 15, 3, 15, 8)];
/// And at the two smallest starts, for people; computer players have few then.
fn least_start(least: Least) -> (u32, u32, u32, u32, u32) {
    match least {
        Least::Minimal => (35, 3, 1, 2, 0),
        Least::MinimalPlus => (50, 4, 1, 5, 2),
    }
}
/// Dark land around the first building; more where it leaves no room for a
/// farm.
const START_DARK: [usize; 4] = [15, 22, 30, 40];
/// Dark land around the first farm, and free cells enough for its mushrooms.
const START_FARM: usize = 10;
const START_ROOM: usize = 150;
/// Trees go down this far around a farm, for the mushrooms, and around any
/// other building.
const CLEARING_FARM: usize = 7;
const CLEARING: usize = 1;
/// Rounds in which a tribe without a farm gets one mana, until it can pay one.
const POOR_ROUNDS: u32 = 4;

/// Mana a hall pays for a manakopter.
pub const KOPTER_MANA: u32 = 60;

/// Mana and ticks until the building can make the next one, `None`: nothing
/// a temple or fortress makes.
pub fn unit_price(stype: u16) -> Option<(u32, u32)> {
    Some(match stype {
        SWORDSMAN | BOWMAN => (30, 14 * 9),
        SHAMAN => (45, 14 * 30),
        DARK_GARDENER => (10, 14 * 12),
        _ => return None,
    })
}

/// Shamans come from a fortress, gardeners from the temple, soldiers from
/// both. (Farmers cost nothing: a farm calls for them.)
pub fn made_in(stype: u16, btype: u16) -> bool {
    match stype {
        SWORDSMAN | BOWMAN => matches!(btype, set::TEMPLE | set::FORTRESS),
        SHAMAN => btype == set::FORTRESS,
        DARK_GARDENER => btype == set::TEMPLE,
        _ => false,
    }
}

/// What a building of the tribe does next.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Work {
    pub uid: u32,
    /// Tick from which it can make another unit.
    pub ready: u32,
    /// Tick from which it looks for land to turn dark again.
    pub spread: u32,
    /// Temple and fortress of `full.rs`: when it is done with what it trains, by order slot. 0: it
    /// trains none of them.
    pub busy: [u32; 5],
}

impl Game {
    /// Somebody plays the Dark Tribe here with the rules of this file.
    pub fn dark_playable(&self, player: u8) -> bool {
        self.dark_player_ref(player).is_some_and(|p| p.playable)
    }

    pub fn any_dark_playable(&self) -> bool {
        self.dark.players.iter().any(|p| p.playable)
    }

    /// The rules this game needs: with the tribe's buildings if it is played.
    pub(crate) fn dark_rules(&self, rules: Arc<Rules>) -> Arc<Rules> {
        if self.any_dark_playable() { set::extend(rules, self.dark.players.iter().any(|p| p.full)) } else { rules }
    }

    /// A building of the Dark Tribe of the campaigns or of `full.rs`: it falls
    /// when its land turns green and to nothing else.
    pub(crate) fn dark_untouchable(&self, e: &Entity) -> bool {
        e.tribe == DARK_TRIBE
            && (!self.dark_playable(e.owner) || self.dark_full(e.owner))
            && !matches!(&e.kind, Kind::Building(b) if crate::military::bt::is_tower(b.btype))
    }

    // ------------------------------------------------------------ start

    /// Free cells around a place for a farm where its mushrooms can grow, of
    /// those that are dark or of all that can be.
    pub(crate) fn mushroom_room(&self, player: u8, at: Pos, dark: bool) -> usize {
        const TAKEN: u8 = flag::BLOCKED | flag::REPELLING | flag::BUILDING | flag::DECO;
        let w = &self.world;
        let grows = |c: &Pos| {
            w.inside(*c) && {
                let i = w.idx(*c);
                w.owner[i] == player
                    && if dark { w.flags[i] & flag::DARK != 0 } else { self.may_darken(*c) }
                    && (w.flags[i] & TAKEN == 0 && w.deco[i] == 0 || self.dark_swallows(i))
            }
        };
        Spiral::get().up_to(8).iter().map(|e| at.offset(e.dx.into(), e.dy.into())).filter(grows).count()
    }

    /// People of a map file for a player who has chosen the tribe: soldiers
    /// stay, nobody else is of any use.
    pub(crate) fn dark_people_of_map(kind: u16) -> Option<u16> {
        match kind {
            29..=31 => Some(SWORDSMAN),
            32..=34 => Some(BOWMAN),
            _ => None,
        }
    }

    /// Start resources of a player of the tribe.
    pub(crate) fn dark_start(&mut self, player: u8, ai: u8) {
        if self.dark_full(player) {
            return self.dark_full_start(player, ai);
        }
        let Some(start) = self.players.get(usize::from(player) - 1).map(|p| p.start) else {
            return;
        };
        let amount = self.script.setup.start_resources;
        let least = Least::of(amount).filter(|_| ai < 2);
        let (mana, slaves, gardeners, mut swords, bows) = least.map_or(START[if amount > 3 { 0 } else { usize::from(amount.max(1)) - 1 }], least_start);
        if ai >= 2 {
            swords += 5; // as the other tribes' computers
        }
        let own = |g: &Game| {
            g.entities.of(player).find_map(|e| match &e.kind {
                Kind::Building(b) if e.owner == player && crate::military::bt::is_tower(b.btype) => Some(e.id),
                _ => None,
            })
        };
        let mut home = own(self);
        if home.is_none() {
            // the temple wants room: something smaller if there is none
            for (btype, ring) in [(set::TEMPLE, 40), (set::FORTRESS, 40), (set::TOWER, 60)] {
                home = self.dark_first_house(player, start, btype, ring, true);
                if let Some(id) = home {
                    self.add_soldier_to_start_tower(id, BOWMAN);
                    break;
                }
            }
        }
        let at = home.and_then(|id| self.entities.get(id)).map_or(start, |e| e.pos);
        let mut farm = None;
        for r in START_DARK {
            for e in Spiral::get().up_to(r) {
                let c = at.offset(e.dx.into(), e.dy.into());
                if self.world.inside(c) && self.world.owner[self.world.idx(c)] == player {
                    self.set_land_dark(c, true);
                }
            }
            farm = self.dark_first_farm(player, at, r);
            if farm.is_some() {
                break;
            }
        }
        self.rebuild_tiling();
        if let Some(c) = farm {
            self.darken_own(player, c, START_FARM);
            self.place_finished_building(player, set::FARM, c);
        }
        let door = home.and_then(|id| self.door_of(id)).unwrap_or(start);
        let soldiers = self
            .entities
            .of(player)
            .any(|e| e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == SWORDSMAN && s.visible));
        let people = [
            (SLAVE, slaves),
            (DARK_GARDENER, gardeners),
            (SWORDSMAN, if soldiers { 0 } else { swords }),
            (BOWMAN, if soldiers { 0 } else { bows }),
        ];
        self.dark_people(player, door, &people);
        let p = &mut self.players[usize::from(player) - 1];
        p.mana += mana;
        p.mana_total += mana;
        self.count_dark_land();
    }

    /// People somebody begins with, in front of a door.
    pub(super) fn dark_people(&mut self, player: u8, door: Pos, people: &[(u16, u32)]) {
        for &(stype, n) in people {
            for _ in 0..n {
                // (the door stays free)
                let apart = if crate::military::is_unit(stype) { self.dark_muster(door) } else { None };
                let cell = apart.or_else(|| self.free_cell_near(door));
                let Some(id) = cell.and_then(|c| self.spawn_settler(player, stype, c)) else {
                    break;
                };
                if crate::military::is_unit(stype) {
                    self.make_unit(id);
                }
            }
        }
    }

    /// Where the first farm goes: the nearest place with much room, else the one with the most.
    pub(super) fn dark_first_farm(&self, player: u8, at: Pos, r: usize) -> Option<Pos> {
        let places = Spiral::get().up_to(r).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
        places
            .filter(|&c| self.check_build(player, set::FARM, c).is_some())
            .max_by_key(|&c| (self.mushroom_room(player, c, false).min(START_ROOM), -c.dist(at)))
    }

    /// Builds the nearest one to the start, `same_land`: that can be walked to from there, not on the
    /// island next to it.
    pub(super) fn dark_first_house(&mut self, player: u8, start: Pos, btype: u16, ring: usize, same_land: bool) -> Option<Id> {
        let land = |g: &Game, c: Pos| if g.world.inside(c) { g.tiling().sector(&g.world, c) } else { 0 };
        let own = land(self, start);
        let military = self.is_military_type(self.tribe_of(player), btype);
        for e in Spiral::get().up_to(ring) {
            let c = start.offset(e.dx.into(), e.dy.into());
            // (the start itself can lie in a wood or in the water)
            if same_land && own != 0 && land(self, c) != own {
                continue;
            }
            let id = self.script_building_at(player, btype, c, military);
            if id != 0 {
                return Some(id);
            }
        }
        None
    }

    // ------------------------------------------------------------ building

    /// Ground the tribe's buildings can stand on: any firm one, dark for all
    /// but towers.
    pub(crate) fn dark_ground(&self, btype: u16, i: usize) -> bool {
        matches!(self.world.ground[i] >> 4, 1 | 3 | 4 | 9)
            && (self.world.flags[i] & flag::DARK != 0 || set::house(btype).is_some_and(|h| !h.on_dark))
    }

    /// The cell with this index has a tree in it or next to it and is else
    /// free. That is no obstacle to the tribe's buildings: they swallow it.
    pub(crate) fn dark_swallows(&self, i: usize) -> bool {
        const TREE: u8 = flag::BLOCKED | flag::DECO;
        /// Nothing else takes ground further away than this.
        const NEAR: usize = 4;
        let w = &self.world;
        let taken = w.flags[i] & flag::PLACEMENT & !flag::DARK;
        if taken & !TREE != 0 {
            return false;
        }
        if crate::nature::is_tree(w.deco[i]) {
            return true;
        }
        // (flowers and grass next to a tree are in nobody's way)
        if w.deco[i] != 0 && self.object_reach(w.deco[i]) > 0 {
            return false;
        }
        let at = w.pos(i);
        let mut tree = false;
        taken == flag::DECO
            && Spiral::get().up_to(NEAR)[1..].iter().all(|e| {
                let c = at.offset(e.dx.into(), e.dy.into());
                let obj = if w.inside(c) { w.deco[w.idx(c)] } else { 0 };
                if obj == 0 || self.object_reach(obj) <= usize::from(e.ring) {
                    return true;
                }
                tree = true;
                crate::nature::is_tree(obj)
            })
            && tree
    }

    /// The trees under and around a new building of the tribe go down.
    pub(crate) fn dark_swallow(&mut self, info: &BuildingInfo, at: Pos) {
        let r = if info.id == i32::from(set::FARM) { CLEARING_FARM } else { CLEARING };
        let foot = info.footprint.cells(info.hotspot).map(|(x, y)| at.offset(x, y));
        let ring = Spiral::get().up_to(r);
        let mut felled = BTreeSet::new();
        for c in foot.flat_map(|c| ring.iter().map(move |e| c.offset(e.dx.into(), e.dy.into()))) {
            if self.world.inside(c) && crate::nature::is_tree(self.world.deco[self.world.idx(c)]) {
                felled.insert((c.y, c.x));
            }
        }
        for (y, x) in felled {
            let c = Pos::new(x, y);
            let i = self.world.idx(c);
            self.world.resource[i] = 0;
            self.remove_plant(c);
        }
    }

    /// A building is paid and starts to rise. The ground gives way at once.
    pub(crate) fn place_dark_site(&mut self, player: u8, btype: u16, at: Pos) -> Option<Id> {
        if !self.dark_menu(player).contains(&btype) {
            return None;
        }
        let house = set::house(btype)?;
        let price = self.dark_price(player, btype);
        let info = self.building_info(DARK_TRIBE, btype)?;
        let check = self.check_build(player, btype, at)?;
        if self.player_mut(player)?.mana < price {
            return None;
        }
        self.dark_swallow(&info, at);
        for (c, height) in check.dig {
            let i = self.world.idx(c);
            self.world.height[i] = height;
            self.world.relight(c);
            self.world.ground_changed(i);
        }
        let site = Site { stage: 4, work_total: house.rise, ..Site::default() };
        let id = self.new_building(player, btype, at, Some(site))?;
        self.mark_footprint(&info, at, id);
        let cells: Vec<Pos> = info.footprint.cells(info.hotspot).map(|(x, y)| at.offset(x, y)).collect();
        if let Some(t) = self.tiling.as_mut() {
            t.update(&self.world, &cells);
        }
        self.player_mut(player)?.mana -= price;
        self.sched.register(id, 16);
        self.happens_to(id, |player, building, at| crate::happened::Happened::Placed { player, building, at });
        Some(id)
    }

    /// A site rises for `ticks`, half as fast again with every slave at it.
    pub(crate) fn dark_rise(&mut self, id: Id, ticks: u32) {
        let hands = self
            .dark
            .workers
            .iter()
            .filter(|(w, r)| r.building == id && r.task == Task::Polish && self.is_slave(**w))
            .count()
            .min(SITE_SLAVES) as u32;
        let site = self.site_mut(id);
        site.work_done = (site.work_done + ticks * (2 + hands) / 2).min(site.work_total);
    }

    /// Half the price comes back when somebody pulls down his own building.
    pub(crate) fn dark_refund(&mut self, owner: u8, btype: u16) {
        let back = self.dark_price(owner, btype) / 2;
        if let Some(p) = self.player_mut(owner) {
            p.mana += back;
        }
    }

    // ------------------------------------------------------------ the tick

    pub(crate) fn dark_play_tick(&mut self) {
        if !self.any_dark_playable() {
            return;
        }
        match self.tick % STEP {
            2 => {
                self.dark_spread();
                self.dark_heal();
                self.dark_ends();
                if self.tick / STEP % 10 == 0 {
                    self.count_dark_land();
                }
            }
            6 => {
                let ents = &self.entities;
                self.dark.works.retain(|&id, w| ents.get(id).is_some_and(|e| e.alive && e.uid == w.uid));
                for p in 1..=self.players.len() as u8 {
                    if self.dark_playable(p) {
                        if self.tick / STEP % POOR_ROUNDS == 0 {
                            self.dark_poor(p);
                        }
                        if self.dark_full(p) {
                            self.dark_train(p);
                        } else {
                            self.dark_make(p);
                        }
                    }
                }
            }
            10 if self.tick / STEP % FIRE_ROUNDS == 0 => {
                for p in 1..=self.players.len() as u8 {
                    // (that of `full.rs`: `update_temple`)
                    if self.dark_playable(p) && !self.dark_full(p) {
                        self.dark_fire(p);
                    }
                }
            }
            _ => {}
        }
    }

    /// Without a farm there is no mana and without mana no farm: the towers (or
    /// temple and fortress) draw as much as the first one costs.
    fn dark_poor(&mut self, player: u8) {
        let price = self.dark_price(player, set::FARM);
        if self.players[usize::from(player) - 1].mana >= price
            || self.entities.of(player).any(|e| {
                e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if b.btype == set::FARM)
            })
            || !self.dark_houses(player).iter().any(|h| if self.dark_full(player) { super::is_dark_temple(DARK_TRIBE, h.1) } else { crate::military::bt::is_tower(h.1) })
        {
            return;
        }
        let p = &mut self.players[usize::from(player) - 1];
        p.mana += 1;
        p.mana_total += 1;
    }

    /// Finished buildings of `player` that the tribe itself has built, towers
    /// only with somebody in them; id order.
    pub fn dark_houses(&self, player: u8) -> Vec<(Id, u16, Pos)> {
        self.entities
            .of(player)
            .filter(|e| e.alive && e.owner == player && e.tribe == DARK_TRIBE)
            .filter_map(|e| match &e.kind {
                Kind::Building(b) if b.site.is_none() => Some((e.id, b.btype, e.pos)),
                _ => None,
            })
            .filter(|&(id, btype, _)| {
                !crate::military::bt::is_tower(btype) || self.mil.towers.get(&id).is_some_and(|t| t.occupied)
            })
            .collect()
    }

    /// Temples and fortresses (`dark_houses`). Who has neither has a tower,
    /// the oldest one, that does the temple's work until there is one: not
    /// every start has room for something so big.
    pub fn dark_seats(&self, player: u8) -> Vec<(Id, u16, Pos)> {
        let mut v = self.dark_houses(player);
        if self.dark_full(player) {
            v.retain(|h| super::is_dark_temple(DARK_TRIBE, h.1));
            return v;
        }
        let age = |h: &(Id, u16, Pos)| self.entities.get(h.0).map_or(u32::MAX, |e| e.uid);
        let oldest = v.iter().filter(|h| h.1 == set::TOWER).min_by_key(|h| age(h)).map(|h| (h.0, set::TEMPLE, h.2));
        v.retain(|h| matches!(h.1, set::TEMPLE | set::FORTRESS));
        if v.is_empty() {
            v.extend(oldest);
        }
        v
    }

    /// The building makes people and takes mana and slaves: like a temple or
    /// like a fortress.
    pub fn dark_seat(&self, id: Id) -> Option<u16> {
        let owner = self.entities.get(id)?.owner;
        self.dark_seats(owner).into_iter().find(|s| s.0 == id).map(|s| s.1)
    }

    /// Where farmers bring their mana.
    pub(crate) fn dark_seat_near(&self, player: u8, from: Pos) -> Option<Id> {
        self.dark_seats(player).into_iter().min_by_key(|&(id, _, at)| (at.dist(from), id)).map(|h| h.0)
    }

    pub(super) fn work_of(&mut self, id: Id) -> &mut Work {
        let uid = self.entities.get(id).map_or(0, |e| e.uid);
        let w = self.dark.works.entry(id).or_default();
        if w.uid != uid {
            *w = Work { uid, ..Work::default() };
        }
        w
    }

    // ------------------------------------------------------------ land

    /// Green land of `player` that can turn dark.
    pub(crate) fn dark_could(&self, player: u8, c: Pos) -> bool {
        if self.dark_full(player) {
            return self.dark_free(player, c);
        }
        self.may_darken(c) && {
            let i = self.world.idx(c);
            self.world.owner[i] == player && self.world.flags[i] & flag::DARK == 0
        }
    }

    /// The land of `player` within `r` of `at` turns dark.
    pub(crate) fn darken_own(&mut self, player: u8, at: Pos, r: usize) -> usize {
        if self.dark_full(player) {
            return self.dark_take(player, at, r);
        }
        let cells: Vec<Pos> = Spiral::get()
            .up_to(r)
            .iter()
            .map(|e| at.offset(e.dx.into(), e.dy.into()))
            .filter(|&c| self.dark_could(player, c))
            .collect();
        cells.into_iter().filter(|&c| self.set_land_dark(c, true)).count()
    }

    /// Every building turns the nearest green patch around it dark.
    fn dark_spread(&mut self) {
        let tick = self.tick;
        for player in 1..=self.players.len() as u8 {
            // (in `full.rs` only gardeners win land)
            if !self.dark_playable(player) || self.dark_full(player) {
                continue;
            }
            for (id, btype, at) in self.dark_houses(player) {
                let reach = set::house(btype).map_or(0, |h| h.spreads);
                if reach == 0 || self.work_of(id).spread > tick {
                    continue;
                }
                let next = Spiral::get()
                    .up_to(reach)
                    .iter()
                    .map(|e| at.offset(e.dx.into(), e.dy.into()))
                    .find(|&c| self.dark_could(player, c));
                match next {
                    Some(c) => {
                        self.darken_own(player, c, 1);
                    }
                    None => self.work_of(id).spread = tick + 10 * STEP,
                }
            }
        }
    }

    /// Land for a gardener: near him, further away, anywhere around; or only in this circle.
    pub(crate) fn dark_garden(&self, player: u8, from: Pos, circle: Option<(Pos, i32)>) -> Option<Pos> {
        let t = self.tiling();
        let sector = t.sector(&self.world, from);
        // (who has lost has no land any more, and gets none)
        if sector == 0 || self.dark_full(player) && self.defeated(player) {
            return None;
        }
        let good = |c: Pos| {
            circle.is_none_or(|(at, r)| c.dist(at) <= r)
                && (self.dark_could(player, c) || circle.is_some() && self.dark_of_enemy(player, c))
                && self.world.flags[self.world.idx(c)] & flag::WORK == 0
                && (t.sector(&self.world, c) == sector
                    || DIRS.iter().any(|&(dx, dy)| t.sector(&self.world, c.offset(dx, dy)) == sector))
        };
        // along the edge of what is dark, a little apart from the next patch
        let edge = |c: Pos| {
            DIRS.iter().any(|&(dx, dy)| {
                let q = c.offset(dx * PATCH as i32, dy * PATCH as i32);
                self.world.inside(q) && self.is_dark(q)
            })
        };
        let mut other = None;
        // (from the edge of his circle to the other one)
        let far = circle.map_or(45, |(at, r)| from.dist(at) + r).clamp(1, crate::grid::SPIRAL_MAX_RING) as usize;
        for e in Spiral::get().up_to(far) {
            let c = from.offset(e.dx.into(), e.dy.into());
            if !self.world.inside(c) || !good(c) {
                continue;
            }
            if edge(c) {
                return Some(c);
            }
            other = other.or(Some(c));
        }
        other
    }

    /// A gardener's work.
    pub(crate) fn dark_garden_done(&mut self, player: u8, at: Pos, sent: bool) {
        if self.dark_full(player) && self.defeated(player) {
            return;
        }
        if sent {
            self.dark_win_over(player, at, PATCH);
        }
        self.darken_own(player, at, PATCH);
    }

    /// Dark land in the hands of other tribes turns green again, or nobody
    /// could build on what he has conquered.
    fn dark_heal(&mut self) {
        let round = (self.tick / STEP) as i32 % HEAL_EVERY * 37 % HEAL_EVERY;
        let mut sick = Vec::new();
        for y in 0..self.world.h {
            // the cells with 7x + 13y = round (mod 64): 55 is the inverse of 7
            let mut x = ((round - 13 * y).rem_euclid(HEAL_EVERY) * 55).rem_euclid(HEAL_EVERY);
            while x < self.world.w {
                let c = Pos::new(x, y);
                x += HEAL_EVERY;
                let i = self.world.idx(c);
                let o = self.world.owner[i];
                if self.world.flags[i] & flag::DARK != 0 && o != 0 && self.tribe_of(o) != DARK_TRIBE {
                    sick.push((c, o));
                }
            }
        }
        for (at, owner) in sick {
            for e in Spiral::get().up_to(2) {
                let c = at.offset(e.dx.into(), e.dy.into());
                if self.world.inside(c) && self.world.owner[self.world.idx(c)] == owner {
                    self.set_land_dark(c, false);
                }
            }
        }
    }

    pub(super) fn count_dark_land(&mut self) {
        let mut n = vec![0u32; self.players.len() + 1];
        for (&f, &o) in self.world.flags.iter().zip(&self.world.owner) {
            if f & flag::DARK != 0
                && let Some(n) = n.get_mut(usize::from(o))
            {
                *n += 1;
            }
        }
        for (p, n) in self.dark.players.iter_mut().zip(&n[1..]) {
            p.land = *n;
        }
    }

    // ------------------------------------------------------------ units

    /// Temples and fortresses make what is ordered, one after the other.
    fn dark_make(&mut self, player: u8) {
        let tick = self.tick;
        let full = self.settler_total(player) >= self.settler_limit();
        if full {
            return;
        }
        for (id, btype, _) in self.dark_seats(player) {
            if self.work_of(id).ready > tick {
                continue;
            }
            let mana = self.players[usize::from(player) - 1].mana;
            let Some(p) = self.dark_player_ref(player) else { return };
            let next = (0..6).map(|k| (usize::from(p.next_slot) + k) % 6).find(|&s| {
                let stype = ORDER_SLOTS[s];
                p.orders[s] > 0 && made_in(stype, btype) && !self.is_forbidden_unit(player, stype) && unit_price(stype).is_some_and(|c| c.0 <= mana)
            });
            let Some(slot) = next else { continue };
            let stype = ORDER_SLOTS[slot];
            let Some((price, time)) = unit_price(stype) else { continue };
            let Some(at) = self.exit_cell(id) else { continue };
            let Some(u) = self.spawn_settler(player, stype, at) else { return };
            if crate::military::is_unit(stype) {
                self.make_unit(u);
                if let Some(mp) = self.mil_player(player) {
                    mp.soldiers_produced += 1;
                }
                // the door stays free
                if let Some(to) = self.dark_muster(at) {
                    self.apply_military(&Command::MoveUnits { player, ids: vec![u], to, flags: 0 });
                }
            }
            self.tally_settler(player, stype);
            self.unit_made(u);
            self.players[usize::from(player) - 1].mana -= price;
            self.work_of(id).ready = tick + time;
            if let Some(p) = self.dark_player(player) {
                if p.orders[slot] > 0 && p.orders[slot] != ENDLESS {
                    p.orders[slot] -= 1;
                }
                p.next_slot = ((slot + 1) % 6) as u8;
                p.produced += 1;
            }
            self.dark.events.push(DarkEvent::Produced { player, stype, at });
        }
    }

    /// Where new soldiers wait: a free cell some way off the door.
    pub(super) fn dark_muster(&mut self, door: Pos) -> Option<Pos> {
        let sp = Spiral::get();
        let (a, b) = (sp.first(9), sp.last(16));
        let n = b - a + 1;
        let start = self.rng.modulo(n as u32) as usize;
        let t = self.tiling();
        let sector = t.sector(&self.world, door);
        (0..n).map(|k| sp.entries[a + (start + k) % n]).map(|e| door.offset(e.dx.into(), e.dy.into())).find(|&c| {
            self.world.inside(c)
                && self.world.free(c)
                && t.sector(&self.world, c) == sector
                && self.world.owner[self.world.idx(c)] == self.world.owner[self.world.idx(door)]
        })
    }

    /// Temples and fortresses throw fire at the nearest attackers while a
    /// farm feeds them.
    fn dark_fire(&mut self, player: u8) {
        let bolts = self.mushroom_farms(player).min(FIRE_BOLTS);
        if bolts == 0 {
            return;
        }
        for (id, btype, at) in self.dark_houses(player) {
            let reach = match btype {
                set::TEMPLE => FIRE_TEMPLE,
                set::FORTRESS => FIRE_FORTRESS,
                _ => continue,
            };
            if !self.enemy_fighter_within(at, player, reach) {
                continue;
            }
            let mut targets: Vec<(Id, u32, Pos, u8)> = Vec::new();
            for e in Spiral::get().up_to(reach as usize) {
                let c = at.offset(e.dx.into(), e.dy.into());
                if targets.len() >= bolts {
                    break;
                }
                if !self.world.inside(c) {
                    continue;
                }
                let o = self.world.map_obj[self.world.idx(c)];
                let Some(t) = self.entities.get(o).filter(|t| o >= 7 && t.alive) else { continue };
                let hostile = match &t.kind {
                    Kind::Settler(s) => s.stype != DOOR_TYPE && warrior_type(s.stype) != 0 && !self.is_disguised(o),
                    Kind::Vehicle(_) => true,
                    _ => false,
                };
                if hostile && self.at_war(player, t.owner) && self.on_map(o) {
                    targets.push((o, t.uid, c, t.owner));
                }
            }
            let from = self.door_of(id).unwrap_or(at);
            for (target, uid, to, owner) in targets {
                let p = &mut self.players[usize::from(player) - 1];
                if p.mana < FIRE_MANA {
                    return;
                }
                p.mana -= FIRE_MANA;
                let when = self.tick + 6 + (self.rng.next() & 15);
                let kind = FutureKind::Damage { id: target, uid, amount: FIRE_DAMAGE, by: player };
                self.mil.future.push(Future { at: when, kind });
                self.dark.events.push(DarkEvent::Strike { from, to });
                self.show_temple(owner, at);
            }
        }
    }

    // ------------------------------------------------------------ slaves

    pub(crate) fn is_slave(&self, id: Id) -> bool {
        self.entities.settler(id).is_some_and(|s| s.stype == SLAVE)
    }

    /// Slaves that belong to a building (on their way or at work).
    pub fn slaves_at(&self, building: Id) -> usize {
        self.dark.workers.iter().filter(|(w, r)| r.building == building && self.is_slave(**w)).count()
    }

    /// Mana in the sphere the farmer of `farm` takes to the temple.
    pub fn sphere_mana(&self, farm: Id) -> u32 {
        SPHERE_MANA + SLAVE_MANA * self.slaves_at(farm).min(FARM_SLAVES) as u32
    }

    /// Where a slave works next: at a site that rises, at a farm, else he
    /// waits at the temple.
    pub(crate) fn dark_slave_place(&self, id: Id) -> Option<Id> {
        let (owner, pos) = self.entities.get(id).map(|e| (e.owner, e.pos))?;
        let mut load = std::collections::BTreeMap::<Id, usize>::new();
        for (w, r) in &self.dark.workers {
            if *w != id && r.building != 0 && self.is_slave(*w) {
                *load.entry(r.building).or_default() += 1;
            }
        }
        let seats: BTreeSet<Id> = self.dark_seats(owner).into_iter().map(|h| h.0).collect();
        let mut best: Option<(u8, i32, Id)> = None;
        for e in self.entities.of(owner).filter(|e| e.alive && e.owner == owner && e.tribe == DARK_TRIBE) {
            let Kind::Building(b) = &e.kind else { continue };
            let n = load.get(&e.id).copied().unwrap_or(0);
            let d = e.pos.dist(pos);
            let rank = match (&b.site, b.btype) {
                (Some(_), _) if n < SITE_SLAVES && d < 60 && b.working => 0,
                (None, set::FARM) if n < FARM_SLAVES => 1,
                (None, _) if seats.contains(&e.id) => 2,
                _ => continue,
            };
            let key = (rank, d, e.id);
            best = Some(best.map_or(key, |b| b.min(key)));
        }
        best.map(|b| b.2)
    }

    /// A site of the tribe can rise: slaves who wait at a temple come at once.
    pub(crate) fn dark_call_slaves(&mut self, site: Id) {
        let Some((owner, at)) = self.entities.get(site).map(|e| (e.owner, e.pos)) else { return };
        let seats: BTreeSet<Id> = self.dark_seats(owner).into_iter().map(|h| h.0).collect();
        let mut near: Vec<(i32, Id)> = self
            .dark
            .workers
            .iter()
            .filter(|(w, r)| {
                seats.contains(&r.building) && matches!(r.task, Task::GoFarm | Task::Polish) && self.is_slave(**w)
            })
            .filter_map(|(&w, _)| Some((self.entities.get(w)?.pos.dist(at), w)))
            .collect();
        near.sort_unstable();
        for (_, id) in near.into_iter().take(SITE_SLAVES) {
            if let Some(w) = self.dark.workers.get_mut(&id) {
                w.task = Task::Search;
                self.sched.register(id, 1);
            }
        }
    }

    /// A free cell at the walls of `building` (at `at`) where a slave can go,
    /// not in front of its door.
    pub(crate) fn dark_slave_spot(&mut self, id: Id, building: Id, at: Pos) -> Option<Pos> {
        const DOOR: i32 = 3;
        let pos = self.entities.get(id)?.pos;
        let door = self.door_of(building);
        let sp = Spiral::get();
        let (a, b) = (sp.first(2), sp.last(16));
        let n = b - a + 1;
        let start = self.rng.modulo(n as u32) as usize;
        let t = self.tiling();
        let sector = t.sector(&self.world, pos);
        (0..n).map(|k| sp.entries[a + (start + k) % n]).map(|e| at.offset(e.dx.into(), e.dy.into())).find(|&c| {
            self.world.inside(c)
                && self.world.free(c)
                && door.is_none_or(|d| d.dist(c) > DOOR)
                && t.sector(&self.world, c) == sector
                && DIRS.iter().any(|&(dx, dy)| self.world.flag(c.offset(2 * dx, 2 * dy), flag::BUILDING))
        })
    }

    /// The slave's building is one he still belongs at.
    pub(crate) fn dark_slave_stays(&self, building: Id) -> bool {
        self.entities
            .building(building)
            .is_some_and(|b| b.site.is_some() || b.btype == set::FARM)
    }

    /// A slave without work at the temple: when there are too many of them he
    /// goes in and does not come out. Returns whether he is gone.
    pub(crate) fn dark_sacrifice(&mut self, id: Id, temple: Id) -> bool {
        let Some(owner) = self.entities.get(id).map(|e| e.owner) else { return false };
        let seats: BTreeSet<Id> = self.dark_seats(owner).into_iter().map(|h| h.0).collect();
        if !seats.contains(&temple) {
            return false;
        }
        let spare = self.dark.workers.iter().filter(|(w, r)| seats.contains(&r.building) && self.is_slave(**w)).count();
        if spare <= SPARE_SLAVES {
            return false;
        }
        self.dark.workers.remove(&id);
        self.remove_from_map(id);
        if let Some(p) = self.player_mut(owner) {
            p.mana += SACRIFICE;
            p.mana_total += SACRIFICE;
        }
        let at = self.door_of(temple).unwrap_or_default();
        self.dark.events.push(DarkEvent::Mana { player: owner, at });
        true
    }

    /// Somebody of another tribe stands on land that has become the Dark
    /// Tribe's: one in three does not get away.
    pub(crate) fn dark_catch(&mut self, id: Id, land: u8, owner: u8) -> bool {
        if !self.dark_playable(land) || self.dark_full(land) || !self.at_war(land, owner) || self.tribe_of(owner) == DARK_TRIBE {
            return false;
        }
        if !self.rng.percent(CAUGHT) {
            return false;
        }
        self.enslave(id, land);
        true
    }
}

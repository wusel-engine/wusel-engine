// SPDX-License-Identifier: GPL-3.0-or-later

//! Players, buildings and people for scripts: one way to ask and to tell them, whatever game they
//! belong to. Players count from 1. In a match of several games everybody is asked in the game
//! they play; the echo of a building or of somebody in the other games is never seen here.

use super::events::{at3, at4};
use super::{in_s2, in_wl};
use super::state::{Area, At, Handle, Measure, Shared};
use super::words::{Thing, What};
use crate::{GameId, Match, Part};
use std::borrow::Cow;
use wusel_game::entity::{Id, Kind};
use wusel_game::game::Game;
use wusel_game::grid::Pos as Pos4;
use wusel_game::military::bt;
use wusel_s2::State as S2;
use wusel_s2::arena::ObjId;
use wusel_s3::arena::{BuildingId, MovableId};
use wusel_s3::geo::Pos as Pos3;
use wusel_s3::ground::Ground as _;
use wusel_s3::kinds::{Good, HEALTH_UNIT, Landscape, MovableKind, Priority};
use wusel_s3::land::NatureKind;
use wusel_s3::state::State as S3;
use wusel_wl::State as Wl;

/// The classes of objects in Lua. They are in savegames: never change a number.
pub(super) mod class {
    pub const MATCH: u32 = 1;
    /// By player number.
    pub const PLAYER: u32 = 2;
    /// By place in [`super::Shared::teams`].
    pub const TEAM: u32 = 3;
    /// What lists answer with if they do not have it themselves; 1 is `players`.
    pub const LIST: u32 = 4;
    pub const PLACE: u32 = 5;
    pub const AREA: u32 = 6;
    pub const HOUSE4: u32 = 7;
    pub const HOUSE3: u32 = 8;
    pub const UNIT4: u32 = 9;
    pub const UNIT3: u32 = 10;
    /// A tower that stands in two games, by its number in [`super::Shared::towers`].
    pub const TOWER: u32 = 11;
    pub const CLOCK: u32 = 12;
    pub const GOAL: u32 = 13;
    pub const SCORE: u32 = 14;
    /// Everything that can be stopped.
    pub const JOB: u32 = 15;
    pub const HOUSE2: u32 = 16;
    /// Only ships.
    pub const UNIT2: u32 = 17;
    pub const HOUSE_WL: u32 = 18;
    /// Only ships.
    pub const UNIT_WL: u32 = 19;
}

/// A building in the game that knows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum House {
    /// Its number, and the one that is never used again.
    S4(Id, u32),
    S3(BuildingId),
    S2(ObjId),
    Wl(wusel_wl::Id),
}

/// Somebody, a ship or a machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Unit {
    S4(Id, u32),
    S3(MovableId),
    S2(ObjId),
    Wl(wusel_wl::Id),
}

fn pack(id: Id, uid: u32) -> u64 {
    u64::from(uid) << 32 | u64::from(id)
}

fn unpack(n: u64) -> (Id, u32) {
    (n as u32, (n >> 32) as u32)
}

impl House {
    pub fn handle(self) -> Handle {
        match self {
            House::S4(id, uid) => (class::HOUSE4, pack(id, uid)),
            House::S3(id) => (class::HOUSE3, id.0.into()),
            House::S2(id) => (class::HOUSE2, id.to_bits()),
            House::Wl(id) => (class::HOUSE_WL, id.packed()),
        }
    }

    pub fn tower(n: u32) -> Handle {
        (class::TOWER, n.into())
    }
}

impl Unit {
    pub fn handle(self) -> Handle {
        match self {
            Unit::S4(id, uid) => (class::UNIT4, pack(id, uid)),
            Unit::S3(id) => (class::UNIT3, id.0.into()),
            Unit::S2(id) => (class::UNIT2, id.to_bits()),
            Unit::Wl(id) => (class::UNIT_WL, id.packed()),
        }
    }

    pub fn of(h: Handle) -> Option<Unit> {
        match h.0 {
            class::UNIT4 => Some(Unit::S4(unpack(h.1).0, unpack(h.1).1)),
            class::UNIT3 => Some(Unit::S3(MovableId(h.1 as u32))),
            class::UNIT2 => Some(Unit::S2(ObjId::from_bits(h.1))),
            class::UNIT_WL => Some(Unit::Wl(wusel_wl::Id::unpacked(h.1))),
            _ => None,
        }
    }
}

pub(super) struct HouseInfo {
    pub player: u8,
    pub thing: Thing,
    pub at: At,
    pub finished: bool,
}

pub(super) struct UnitInfo {
    pub player: u8,
    pub thing: Thing,
    pub at: At,
    /// Of soldiers, from 1.
    pub level: u8,
    /// Percent.
    pub health: u8,
}

/// The first of the soldiers that only one tribe of Settlers IV has.
const SPECIAL_4: [u16; 5] = [35, 38, 41, 0, 61];

fn level4(stype: u16) -> u8 {
    match stype {
        29..=43 => ((stype - 29) % 3 + 1) as u8,
        61..=63 => (stype - 60) as u8,
        _ => 1,
    }
}

fn is_special4(stype: u16) -> bool {
    matches!(stype, 35..=43 | 61..=63)
}

pub(super) fn pos4(p: At) -> Pos4 {
    Pos4::new(p[0].into(), p[1].into())
}

pub(super) fn pos3(p: At) -> Pos3 {
    Pos3::new(p[0].into(), p[1].into())
}

/// Why something cannot be done here. It is no mistake of the script.
pub(super) type Why = Cow<'static, str>;

/// New people. Not everywhere can one be told from the others.
#[derive(Default)]
pub(super) struct Made {
    pub units: Vec<Unit>,
    pub count: usize,
}

impl From<Vec<Unit>> for Made {
    fn from(units: Vec<Unit>) -> Made {
        Made { count: units.len(), units }
    }
}

/// What a point of the map is.
pub(super) struct Spot {
    /// 0: nobody.
    pub owner: u8,
    pub ground: &'static str,
    pub tree: bool,
    pub rock: bool,
}

pub(super) fn not_here<T>() -> Result<T, Why> {
    Err("this game does not have it".into())
}

impl Shared {
    /// The building behind an object: where its owner plays, if it stands in two games.
    pub fn house_of(&self, m: &Match, h: Handle) -> Option<House> {
        match h.0 {
            class::HOUSE4 => Some(House::S4(unpack(h.1).0, unpack(h.1).1)),
            class::HOUSE3 => Some(House::S3(BuildingId(h.1 as u32))),
            class::HOUSE2 => Some(House::S2(ObjId::from_bits(h.1))),
            class::HOUSE_WL => Some(House::Wl(wusel_wl::Id::unpacked(h.1))),
            class::TOWER => {
                let both = self.towers.get(&u32::try_from(h.1).ok()?)?;
                let in4 = both.s4.map(|(id, uid)| House::S4(id, uid)).filter(|&t| m.is_there(t));
                let in3 = both.s3.map(House::S3).filter(|&t| m.is_there(t));
                match (in4, in3) {
                    (Some(a), Some(b)) => {
                        let owner = m.house(a).map_or(0, |i| i.player);
                        Some(if m.game_of(owner) == GameId::S3 { b } else { a })
                    }
                    (a, b) => a.or(b),
                }
            }
            _ => None,
        }
    }
}

impl Match {
    /// Settlers IV, if this player plays it.
    fn plays4(&self, player: u8) -> Option<&Game> {
        self.s4().filter(|_| player > 0 && self.game_of(player) == GameId::S4)
    }

    fn plays3(&self, player: u8) -> Option<&S3> {
        self.s3().filter(|_| player > 0 && self.game_of(player) == GameId::S3)
    }

    /// The Settlers II, or the first game by the same rules.
    fn plays2(&self, player: u8) -> Option<&S2> {
        self.s2().filter(|_| player > 0 && matches!(self.game_of(player), GameId::S2 | GameId::S1))
    }

    fn s2_mut(&mut self) -> Option<&mut S2> {
        if let Part::S2(g) = &mut self.part { Some(g) } else { None }
    }

    /// Widelands, which is played alone.
    fn plays_wl(&self, player: u8) -> Option<&Wl> {
        self.wl().filter(|g| player > 0 && usize::from(player) < g.players.len())
    }

    fn wl_mut(&mut self) -> Option<&mut Wl> {
        if let Part::Wl(g) = &mut self.part { Some(g) } else { None }
    }

    /// How far places are from each other.
    pub(super) fn measure(&self) -> Measure {
        match &self.part {
            Part::S2(g) => Measure::Steps(g.world.size()),
            Part::Wl(g) => Measure::Steps(g.ground.size),
            _ => Measure::Slanted,
        }
    }

    fn is_near(&self, area: Option<Area>, at: Option<At>) -> bool {
        area.is_none_or(|a| at.is_some_and(|p| self.measure().has(a, p)))
    }

    fn s3_mut(&mut self) -> Option<&mut S3> {
        match &mut self.part {
            Part::S3(g) => Some(g),
            Part::Mixed(m) => m.s3.as_mut().map(|(g, _)| g),
            _ => None,
        }
    }

    // ------------------------------------------------------------ asking

    /// `None`: it is gone.
    pub(super) fn house(&self, house: House) -> Option<HouseInfo> {
        match house {
            House::S4(id, uid) => {
                let e = self.s4()?.entities.get(id).filter(|e| e.alive && e.uid == uid)?;
                let Kind::Building(b) = &e.kind else { return None };
                Some(HouseInfo { player: e.owner, thing: Thing::House4(b.btype), at: at4(e.pos)?, finished: b.site.is_none() })
            }
            House::S3(id) => {
                let b = self.s3()?.buildings.get(id)?;
                Some(HouseInfo { player: b.player + 1, thing: Thing::House3(b.kind), at: at3(b.pos)?, finished: b.is_finished() })
            }
            House::S2(id) => in_s2::house(self.s2()?, id),
            House::Wl(id) => in_wl::house(self.wl()?, id),
        }
    }

    pub(super) fn is_there(&self, house: House) -> bool {
        self.house(house).is_some()
    }

    pub(super) fn is_tower(&self, house: House) -> bool {
        self.house(house).is_some_and(|i| match i.thing {
            Thing::House4(t) => bt::is_tower(t) && i.finished,
            Thing::House3(k) => k.is_military() && i.finished,
            Thing::House2(b) => b.is_military() && i.finished,
            Thing::HouseWl(_) => matches!((house, self.wl()), (House::Wl(id), Some(g)) if in_wl::is_tower(g, id)),
            _ => false,
        })
    }

    /// Where people and orders go: in front of the door.
    pub(super) fn door(&self, house: House) -> Option<At> {
        match house {
            House::S4(id, _) => {
                let (g, i) = (self.s4()?, self.house(house)?);
                let Thing::House4(btype) = i.thing else { return None };
                let info = g.building_info(g.entities.get(id)?.tribe, btype)?;
                at4(pos4(i.at).offset(info.door.0, info.door.1))
            }
            House::S3(id) => at3(self.s3()?.buildings.get(id)?.door()),
            // (its flag)
            House::S2(id) => {
                self.house(house)?;
                Some(in_s2::at2(self.s2()?.flag_place(id)))
            }
            House::Wl(id) => in_wl::door(self.wl()?, id),
        }
    }

    /// The same for whoever goes there: a tower that stands in two games has a door in each.
    pub(super) fn door_for(&self, walker: u8, house: House) -> Option<At> {
        let pairs = self.mixed().map_or(&[][..], |m| m.s3_pairs());
        let theirs = match (house, self.game_of(walker)) {
            (House::S4(id, _), GameId::S3) => pairs.iter().find(|p| p.s4 == id).map(|p| House::S3(p.s3)),
            (House::S3(id), GameId::S4) => pairs.iter().find(|p| p.s3 == id).and_then(|p| self.s4()?.named(p.s4)).map(|n| House::S4(n.id, n.uid)),
            _ => None,
        };
        self.door(theirs.unwrap_or(house))
    }

    pub(super) fn unit(&self, unit: Unit) -> Option<UnitInfo> {
        match unit {
            Unit::S4(id, uid) => {
                let g = self.s4()?;
                let e = g.entities.get(id).filter(|e| e.alive && e.uid == uid)?;
                let percent = |full: i32| (i64::from(e.health.max(0)) * 100 / i64::from(full.max(1))).clamp(0, 100) as u8;
                let (thing, level, health) = match &e.kind {
                    Kind::Settler(s) => {
                        let health = if g.unit(id).is_some() { percent(g.max_hp(e.tribe, s.stype)) } else { 100 };
                        (Thing::Unit4(s.stype), level4(s.stype), health)
                    }
                    Kind::Vehicle(v) => (Thing::Vehicle4(v.vtype), 1, percent(g.vehicle_max_hp(e.tribe, v.vtype))),
                    _ => return None,
                };
                Some(UnitInfo { player: e.owner, thing, at: at4(e.pos)?, level, health })
            }
            Unit::S3(id) => {
                let g = self.s3()?;
                let m = g.movables.get(id)?;
                let full = g.full_health(m.player, m.kind).max(HEALTH_UNIT);
                let health = (i64::from(m.health.max(0)) * 100 / i64::from(full)).clamp(0, 100) as u8;
                Some(UnitInfo { player: m.player + 1, thing: Thing::Unit3(m.kind), at: at3(m.pos)?, level: m.kind.level() + 1, health })
            }
            Unit::S2(id) => in_s2::ship(self.s2()?, id),
            Unit::Wl(id) => in_wl::ship(self.wl()?, id),
        }
    }

    /// Buildings of a player, the oldest first. `finished`: no building sites.
    pub(super) fn houses(&self, player: u8, what: &What, area: Option<Area>, finished: bool) -> Vec<House> {
        let near = |at: Option<At>| self.is_near(area, at);
        if let Some(g) = self.plays4(player).filter(|_| !what.s4.houses.is_empty()) {
            let mut all: Vec<(u32, Id)> = Vec::new();
            for e in g.entities.of(player).filter(|e| e.alive) {
                if let Kind::Building(b) = &e.kind
                    && what.s4.houses.contains(&b.btype)
                    && (b.site.is_none() || !finished)
                    && near(at4(e.pos))
                {
                    all.push((e.uid, e.id));
                }
            }
            all.sort_unstable();
            return all.into_iter().map(|(uid, id)| House::S4(id, uid)).collect();
        }
        if let Some(g) = self.plays3(player).filter(|_| !what.s3.houses.is_empty()) {
            let own = g.buildings.iter().filter(|b| b.player + 1 == player && what.s3.houses.contains(&b.kind));
            return own.filter(|b| (b.is_finished() || !finished) && near(at3(b.pos))).map(|b| House::S3(b.id)).collect();
        }
        if let Some(g) = self.plays2(player).filter(|_| !what.s2.houses.is_empty()) {
            return in_s2::houses(g, player, &what.s2, finished, |p| near(Some(p))).into_iter().map(House::S2).collect();
        }
        if let Some(g) = self.plays_wl(player).filter(|_| !what.wl.houses.is_empty()) {
            return in_wl::houses(g, player, &what.wl, finished, |p| near(Some(p))).into_iter().map(House::Wl).collect();
        }
        Vec::new()
    }

    /// The same for people, ships and machines.
    pub(super) fn units(&self, player: u8, what: &What, area: Option<Area>) -> Vec<Unit> {
        let near = |at: Option<At>| self.is_near(area, at);
        if let Some(g) = self.plays4(player).filter(|_| !what.s4.people.is_empty() || !what.s4.vehicles.is_empty()) {
            let mut all: Vec<(u32, Id)> = Vec::new();
            for e in g.entities.of(player).filter(|e| e.alive) {
                let fits = match &e.kind {
                    Kind::Settler(s) => what.s4.people.contains(&s.stype),
                    Kind::Vehicle(v) => v.ready() && what.s4.vehicles.contains(&v.vtype),
                    _ => false,
                };
                if fits && near(at4(e.pos)) {
                    all.push((e.uid, e.id));
                }
            }
            all.sort_unstable();
            return all.into_iter().map(|(uid, id)| Unit::S4(id, uid)).collect();
        }
        if let Some(g) = self.plays3(player).filter(|_| !what.s3.people.is_empty()) {
            let own = g.movables.iter().filter(|m| m.player + 1 == player && what.s3.people.contains(&m.kind));
            return own.filter(|m| near(at3(m.pos))).map(|m| Unit::S3(m.id)).collect();
        }
        if let Some(g) = self.plays2(player).filter(|_| what.s2.ships) {
            return in_s2::ships(g, player, |p| near(Some(p))).into_iter().map(Unit::S2).collect();
        }
        if let Some(g) = self.plays_wl(player).filter(|_| what.wl.ships) {
            return in_wl::ships(g, player, |p| near(Some(p))).into_iter().map(Unit::Wl).collect();
        }
        Vec::new()
    }

    /// Goods of a player that lie on the map.
    fn stock(&self, player: u8, what: &What, area: Option<Area>) -> i64 {
        let near = |at: Option<At>| self.is_near(area, at);
        if let Some(g) = self.plays4(player).filter(|_| !what.s4.goods.is_empty()) {
            let of = |e: &wusel_game::entity::Entity| match &e.kind {
                Kind::Pile(p) if e.alive && what.s4.goods.contains(&p.good) && near(at4(e.pos)) => i64::from(p.amount),
                _ => 0,
            };
            return g.entities.of(player).map(of).sum();
        }
        if let Some(g) = self.plays3(player).filter(|_| !what.s3.goods.is_empty())
            && let Some(r) = g.read()
        {
            let offers = g.economy.offers.iter().map(|(_, o)| o);
            let own = offers.filter(|o| what.s3.goods.contains(&o.good) && r.g.owner(o.at) == Some(player - 1) && near(at3(o.at)));
            return own.map(|o| i64::from(o.amount)).sum();
        }
        let in_wl = self.plays_wl(player).map_or(0, |g| in_wl::stock(g, player, &what.wl, area));
        in_wl + self.plays2(player).map_or(0, |g| in_s2::stock(g, player, &what.s2, area))
    }

    /// Points of the map that are not water: how many there are, and whose they are.
    pub(super) fn land(&self, area: Option<Area>) -> (i64, Vec<i64>) {
        let mut owned = vec![0i64; usize::from(self.players())];
        let mut land = 0;
        let mut count = |owner: u8| {
            land += 1;
            if let Some(n) = owned.get_mut(usize::from(owner).wrapping_sub(1)) {
                *n += 1;
            }
        };
        match &self.part {
            Part::S2(g) => {
                in_s2::land(g, area, count);
                return (land, owned);
            }
            Part::Wl(g) => {
                in_wl::land(g, area, count);
                return (land, owned);
            }
            _ => {}
        }
        let Some(area) = area else {
            let (land, all) = self.dry_land();
            return (land.into(), all.into_iter().map(i64::from).collect());
        };
        let circle = wusel_s3::geo::Circle::new(pos3(area.at), area.radius.into());
        // (the land of Settlers IV belongs to the players of all games)
        if let Some(g) = self.s4() {
            for p in circle.places().map(|p| Pos4::new(p.x.into(), p.y.into())).filter(|&p| g.world.inside(p)) {
                let i = g.world.idx(p);
                if !wusel_game::world::ground::is_water(g.world.ground[i]) {
                    count(g.world.owner[i]);
                }
            }
        } else if let Some(r) = self.s3().and_then(|g| g.read()) {
            for p in circle.places().filter(|&p| r.tile(p).is_some() && !r.g.landscape(p).is_water()) {
                count(r.g.owner(p).map_or(0, |o| o + 1));
            }
        }
        (land, owned)
    }

    /// `None`: it is not on the map.
    pub(super) fn ground_at(&self, at: At) -> Option<Spot> {
        match &self.part {
            Part::S2(g) => return in_s2::spot(g, at),
            Part::Wl(g) => return in_wl::spot(g, at),
            _ => {}
        }
        let named = |water: bool, mountain: bool| if water { "water" } else if mountain { "mountain" } else { "land" };
        // (the land of Settlers IV belongs to the players of all games)
        if let Some(g) = self.s4() {
            let w = &g.world;
            let i = Some(pos4(at)).filter(|p| w.inside(*p)).map(|p| w.idx(p))?;
            let ground = named(wusel_game::world::ground::is_water(w.ground[i]), matches!(w.ground[i], 0x20..=0x2f));
            let (tree, rock) = (wusel_game::nature::is_tree(w.deco[i]), wusel_game::nature::stone_size(w.deco[i]).is_some());
            return Some(Spot { owner: w.owner[i], ground, tree, rock });
        }
        let (land, p) = (self.s3()?.land()?, pos3(at));
        self.s3()?.read()?.tile(p)?;
        let ground = named(land.landscape(p).is_water(), land.landscape(p) == Landscape::Mountain);
        let there = |kind| land.nature(p).any(|n| n.kind == kind);
        Some(Spot { owner: land.owner(p).map_or(0, |o| o + 1), ground, tree: there(NatureKind::Tree), rock: there(NatureKind::Stone) })
    }

    /// Trees and rocks in an area or everywhere; with a player only those on their land.
    pub(super) fn nature(&self, what: &What, area: Option<Area>, owner: Option<u8>) -> i64 {
        let fits = |at: At| self.ground_at(at).is_some_and(|s| (what.trees && s.tree || what.rocks && s.rock) && owner.is_none_or(|o| s.owner == o));
        let [w, h] = self.extent();
        let count = |all: &mut dyn Iterator<Item = At>| all.filter(|p| fits(*p)).count() as i64;
        match (area, &self.part) {
            (None, _) => count(&mut (0..h).flat_map(|y| (0..w).map(move |x| [x, y]))),
            (Some(a), Part::S2(g)) => count(&mut g.circle(in_s2::pos2(a.at), a.radius.into()).into_iter().map(in_s2::at2)),
            (Some(a), Part::Wl(g)) => count(&mut g.circle(in_wl::pos_wl(a.at), a.radius.into()).into_iter().map(in_wl::at_wl)),
            (Some(a), _) => count(&mut wusel_s3::geo::Circle::new(pos3(a.at), a.radius.into()).places().filter_map(at3)),
        }
    }

    /// Goods in stock, finished buildings, people and land, whatever the word means.
    pub(super) fn count(&self, player: u8, what: &What, area: Option<Area>) -> i64 {
        let land = if what.land { self.land(area).1.get(usize::from(player) - 1).copied().unwrap_or(0) } else { 0 };
        let houses = if what.has_houses() { self.houses(player, what, area, true).len() } else { 0 };
        let units = if what.has_units() { self.units(player, what, area).len() } else { 0 };
        // (who is no unit)
        let people = self.plays2(player).map_or(0, |g| in_s2::people(g, player, &what.s2, area));
        let people = people + self.plays_wl(player).map_or(0, |g| in_wl::people(g, player, &what.wl, area));
        let nature = if what.has_nature() { self.nature(what, area, Some(player)) } else { 0 };
        land + nature + houses as i64 + units as i64 + people + self.stock(player, what, area)
    }

    /// Whether the player's people can have any of this at all.
    pub(super) fn can_have(&self, player: u8, what: &What) -> bool {
        if what.land || what.has_nature() {
            return true;
        }
        if let Some(g) = self.plays4(player) {
            let tribe = g.tribe_of(player);
            return what.s4.houses.iter().any(|&b| g.building_info(tribe, b).is_some())
                || what.s4.people.iter().any(|&t| has4(tribe, t))
                || !what.s4.vehicles.is_empty()
                || what.s4.goods.iter().any(|&x| wusel_game::script_api::convert_good(tribe, x) == x)
                || !what.s4.spells.is_empty();
        }
        if let Some(g) = self.plays3(player)
            && let Some(p) = g.players.get(usize::from(player) - 1)
        {
            let people = p.people;
            let has_good = |x: Good| {
                let drinks = [Good::Wine, Good::Mead, Good::Keg, Good::Liquor, Good::AgaveSpirit, Good::SunflowerOil];
                (!Good::ALL_WEAPONS.contains(&x) || people.weapons().contains(&x)) && (!drinks.contains(&x) || people.drink() == x)
            };
            return what.s3.houses.iter().any(|&b| wusel_s3::data::building(people, b).is_some())
                || what.s3.people.iter().any(|&k| has3(people, k))
                || what.s3.goods.iter().any(|&x| has_good(x))
                || !what.s3.spells.is_empty();
        }
        if let Some(g) = self.plays_wl(player) {
            return in_wl::can_have(g, player, &what.wl);
        }
        self.plays2(player).is_some_and(|g| in_s2::can_have(g, player, &what.s2))
    }

    pub(super) fn has_ability(&self, player: u8, word: &str) -> bool {
        match self.game_of(player) {
            GameId::S4 => matches!(word, "ships" | "magic" | "vehicles" | "free_soldiers" | "levels" | "fog"),
            GameId::S3 => matches!(word, "ships" | "magic" | "vehicles" | "free_soldiers" | "levels" | "fog" | "treaties"),
            GameId::Wl => self.plays_wl(player).is_some_and(|g| in_wl::has_ability(g, player, word)),
            _ => self.plays2(player).is_some_and(|g| in_s2::has_ability(g, player, word)),
        }
    }

    /// Nothing of this is forbidden, and the player's people have it.
    pub(super) fn is_allowed(&self, player: u8, what: &What) -> bool {
        if !self.can_have(player, what) {
            return false;
        }
        if let Some(g) = self.plays4(player) {
            return !what.s4.houses.iter().any(|&b| g.is_forbidden_house(player, b))
                && !what.s4.people.iter().any(|&t| g.is_forbidden_unit(player, t))
                && !what.s4.vehicles.iter().any(|&v| g.is_forbidden_vehicle(player, v));
        }
        if let Some(g) = self.plays2(player) {
            return in_s2::is_allowed(g, player, &what.s2);
        }
        if let Some(g) = self.plays_wl(player) {
            return in_wl::is_allowed(g, player, &what.wl);
        }
        self.plays3(player).and_then(|g| g.players.get(usize::from(player) - 1)).is_some_and(|p| {
            what.s3.houses.iter().all(|&b| p.may_build(b)) && what.s3.people.iter().all(|&k| p.may_have(k))
        })
    }

    pub(super) fn has_tower(&self, player: u8) -> bool {
        if let Some(g) = self.plays_wl(player) {
            return !g.defeated(player);
        }
        match (self.plays4(player), self.plays3(player)) {
            (Some(g), _) => !g.loss_rule(player.into()),
            (_, Some(g)) => g.has_tower(player - 1),
            _ => self.plays2(player).is_none_or(|g| g.holds_on(player - 1)),
        }
    }

    /// Where the player began.
    pub(super) fn start_of(&self, player: u8) -> Option<At> {
        if let Some(g) = self.plays_wl(player) {
            return g.players.get(usize::from(player))?.home.map(in_wl::at_wl);
        }
        let at = usize::from(player).checked_sub(1)?;
        match (self.plays4(player), self.plays3(player)) {
            (Some(g), _) => at4(g.players.get(at)?.start),
            (_, Some(g)) => at3(g.players.get(at)?.start),
            _ => self.plays2(player)?.players.get(at)?.hq.map(in_s2::at2),
        }
    }

    /// What people and goods can stand on, as near to this as possible.
    pub(super) fn ground_near(&self, at: At) -> Option<At> {
        match &self.part {
            Part::S2(g) => return in_s2::ground_near(g, at),
            Part::Wl(g) => return in_wl::ground_near(g, at),
            _ => {}
        }
        let walks = |p: At| self.can_walk(p, p);
        let around = wusel_s3::geo::rings(pos3(at), 0, 15).filter_map(at3);
        around.into_iter().find(|&p| self.is_inside(p) && walks(p))
    }

    pub(super) fn is_inside(&self, p: At) -> bool {
        if let Some(g) = self.wl() {
            return g.ground.size.contains(in_wl::pos_wl(p));
        }
        match (self.s4(), self.s3()) {
            (Some(g), _) => g.world.inside(pos4(p)),
            (_, Some(g)) => g.read().is_some_and(|r| r.tile(pos3(p)).is_some()),
            _ => self.s2().is_some_and(|g| g.world.size().contains(in_s2::pos2(p))),
        }
    }

    /// Whether a player's people could walk there.
    pub(super) fn can_go(&self, walker: u8, from: At, to: At) -> bool {
        match self.s3().filter(|_| self.game_of(walker) == GameId::S3) {
            Some(g) => g.connects(pos3(from), pos3(to)),
            None => self.can_walk(from, to),
        }
    }

    /// Whether anybody could walk from one place to the other.
    pub(super) fn can_walk(&self, from: At, to: At) -> bool {
        if let Some(g) = self.wl() {
            return g.connects(in_wl::pos_wl(from), in_wl::pos_wl(to));
        }
        match (self.s4(), self.s3()) {
            (Some(g), _) => g.connects(pos4(from), pos4(to)),
            (_, Some(g)) => g.connects(pos3(from), pos3(to)),
            _ => self.s2().is_some_and(|g| g.connects(in_s2::pos2(from), in_s2::pos2(to))),
        }
    }

    /// Width and height.
    pub(super) fn extent(&self) -> [u16; 2] {
        if let Some(g) = self.wl() {
            return [g.ground.size.w, g.ground.size.h];
        }
        match (self.s4(), self.s3()) {
            (Some(g), _) => [g.world.w as u16, g.world.h as u16],
            (_, Some(g)) => [g.size().0 as u16, g.size().1 as u16],
            _ => self.s2().map_or([0, 0], |g| [g.world.size().w, g.world.size().h]),
        }
    }

    /// About how many steps it is to go through everything a player has.
    pub(super) fn steps_through(&self, player: u8) -> u64 {
        if let Some(g) = self.plays2(player) {
            return 100 + in_s2::steps_through(g, player);
        }
        if let Some(g) = self.wl() {
            return 100 + in_wl::steps_through(g);
        }
        let all = match (self.plays4(player), self.plays3(player)) {
            (Some(g), _) => g.entities.of(player).count(),
            (_, Some(g)) => g.movables.len() + g.buildings.len(),
            _ => 0,
        };
        100 + all as u64 / 4
    }

    /// The building nearest to a place, or somebody there.
    pub(super) fn thing_at(&self, at: At) -> Option<Result<House, Unit>> {
        const NEAR: u16 = 6;
        let distance = |a, b| self.measure().distance(a, b);
        let area = Some(Area { at, radius: NEAR });
        let players = || (1..=self.players()).filter(|&p| self.plays(p));
        let (buildings, units) = (super::words::find("buildings")?, super::words::find("units")?);
        let houses = players().flat_map(|p| self.houses(p, &buildings.what, area, false));
        let house = houses.min_by_key(|&h| (self.house(h).map_or(u32::MAX, |i| distance(i.at, at)), h));
        let unit = || {
            let all = players().flat_map(|p| self.units(p, &units.what, area));
            all.min_by_key(|&u| (self.unit(u).map_or(u32::MAX, |i| distance(i.at, at)), u))
        };
        house.map(Ok).or_else(|| unit().map(Err))
    }

    /// The place whose farthest player has the shortest way to it, as the crow flies. All can walk
    /// there, unless they live on islands.
    pub(super) fn middle(&self) -> Option<At> {
        const ACROSS: u16 = 64;
        let distance = |a, b| self.measure().distance(a, b);
        let starts: Vec<At> = (1..=self.players()).filter(|&p| self.plays(p)).filter_map(|p| self.ground_near(self.start_of(p)?)).collect();
        let [w, h] = self.extent();
        let (dx, dy) = ((w / ACROSS).max(1), (h / ACROSS).max(1));
        let all = (dy..h).step_by(dy.into()).flat_map(|y| (dx..w).step_by(dx.into()).map(move |x| [x, y]));
        let far = |p: At| starts.iter().map(|&s| distance(s, p)).max().unwrap_or(0);
        let sum = |p: At| starts.iter().map(|&s| i64::from(distance(s, p))).sum::<i64>();
        let mut places: Vec<At> = all.filter(|&p| self.can_walk(p, p)).collect();
        places.sort_by_cached_key(|&p| (far(p), sum(p), p));
        let for_all = |p: &At| starts.iter().all(|&s| self.can_walk(s, *p));
        places.iter().find(|p| for_all(p)).or(places.first()).copied()
    }

    /// The nearest point at the edge of the map from which one can walk there.
    pub(super) fn edge_near(&self, at: At) -> Option<At> {
        let to = self.ground_near(at)?;
        let distance = |a, b| self.measure().distance(a, b);
        let [w, h] = self.extent();
        // (the edge itself is closed, and often there is water before it)
        for inset in [2, 4, 8, 16, 32, 64] {
            let (right, bottom) = (w.checked_sub(inset + 1)?, h.checked_sub(inset + 1)?);
            if right <= inset || bottom <= inset {
                break;
            }
            let rows = (inset..=right).flat_map(|x| [[x, inset], [x, bottom]]);
            let columns = (inset..=bottom).flat_map(|y| [[inset, y], [right, y]]);
            let best = rows.chain(columns).filter(|&p| self.can_walk(p, to)).min_by_key(|&p| (distance(p, to), p));
            if best.is_some() {
                return best;
            }
        }
        None
    }

    // ------------------------------------------------------------ doing

    /// `level` from 1.
    pub(super) fn create_units(&mut self, player: u8, what: &What, level: u8, count: usize, at: At) -> Result<Made, Why> {
        if let Some(g) = self.s2_mut() {
            return in_s2::create(g, player, &what.s2, level, count, at).map(|count| Made { units: Vec::new(), count });
        }
        if let Some(g) = self.wl_mut() {
            return in_wl::create(g, player, &what.wl, level, count, at).map(|count| Made { units: Vec::new(), count });
        }
        let level = level.clamp(1, 3);
        match self.game_of(player) {
            GameId::S4 => {
                let Some(g) = self.s4_mut() else { return not_here() };
                let tribe = g.tribe_of(player);
                let made = if let Some(&first) = what.s4.people.iter().find(|&&t| has4(tribe, t)) {
                    let soldier = matches!(first, 29..=43 | 61..=63);
                    let stype = if soldier { first + u16::from(level) - 1 } else { first };
                    g.script_people(player, stype, count, pos4(at))
                } else if let Some(&vtype) = what.s4.vehicles.first() {
                    g.script_vehicles(player, vtype, count, pos4(at))
                } else {
                    return not_here();
                };
                Ok(made.into_iter().filter_map(|id| g.named(id)).map(|n| Unit::S4(n.id, n.uid)).collect::<Vec<_>>().into())
            }
            GameId::S3 => {
                let Some(g) = self.s3_mut() else { return not_here() };
                let Some(people) = g.players.get(usize::from(player) - 1).map(|p| p.people) else { return not_here() };
                let Some(&kind) = what.s3.people.iter().find(|&&k| has3(people, k)) else { return not_here() };
                let made = g.script_people(player - 1, kind.with_level(level - 1), count, pos3(at));
                Ok(made.into_iter().map(Unit::S3).collect::<Vec<_>>().into())
            }
            _ => not_here(),
        }
    }

    pub(super) fn create_house(&mut self, player: u8, what: &What, at: At, ring: u16, finished: bool) -> Result<House, Why> {
        const NO_ROOM: &str = "there is no room for it";
        match self.game_of(player) {
            GameId::S4 => {
                let Some(g) = self.s4_mut() else { return not_here() };
                let tribe = g.tribe_of(player);
                let Some(&btype) = what.s4.houses.iter().find(|&&b| g.building_info(tribe, b).is_some()) else { return not_here() };
                let id = g.script_building(player, btype, pos4(at), usize::from(ring.min(70)), finished).ok_or(NO_ROOM)?;
                g.named(id).map(|n| House::S4(n.id, n.uid)).ok_or(NO_ROOM.into())
            }
            GameId::S3 => {
                let Some(g) = self.s3_mut() else { return not_here() };
                let Some(people) = g.players.get(usize::from(player) - 1).map(|p| p.people) else { return not_here() };
                let Some(&kind) = what.s3.houses.iter().find(|&&b| wusel_s3::data::building(people, b).is_some()) else { return not_here() };
                g.script_building(player - 1, kind, pos3(at), ring.min(70).into(), finished).map(House::S3).ok_or(NO_ROOM.into())
            }
            GameId::S2 | GameId::S1 => {
                let Some(g) = self.s2_mut() else { return not_here() };
                in_s2::build(g, player, &what.s2, at, ring, finished)?.map(House::S2).ok_or(NO_ROOM.into())
            }
            GameId::Wl => {
                let Some(g) = self.wl_mut() else { return not_here() };
                in_wl::build(g, player, &what.wl, at, ring, finished)?.map(House::Wl).ok_or(NO_ROOM.into())
            }
        }
    }

    /// Answers how many went in.
    pub(super) fn man(&mut self, house: House, what: &What, level: u8, count: u32) -> u32 {
        let level4 = level.clamp(1, 3);
        let Some(player) = self.house(house).map(|i| i.player) else { return 0 };
        let mut inside = 0;
        for _ in 0..count.min(100) {
            let went = match house {
                House::S4(id, _) => {
                    let Some(g) = self.s4_mut() else { break };
                    let tribe = g.tribe_of(player);
                    let Some(&first) = what.s4.people.iter().find(|&&t| has4(tribe, t)) else { break };
                    g.script_man(id, first + u16::from(level4) - 1).is_some()
                }
                House::S3(id) => {
                    let Some(g) = self.s3_mut() else { break };
                    let Some(people) = g.players.get(usize::from(player) - 1).map(|p| p.people) else { break };
                    let Some(&kind) = what.s3.people.iter().find(|&&k| has3(people, k)) else { break };
                    g.script_man(id, kind.with_level(level4 - 1)).is_some()
                }
                House::S2(id) => self.s2_mut().is_some_and(|g| in_s2::man(g, id, &what.s2, level)),
                House::Wl(id) => self.wl_mut().is_some_and(|g| in_wl::man(g, id, &what.wl, level)),
            };
            if !went {
                break;
            }
            inside += 1;
        }
        inside
    }

    pub(super) fn give_house(&mut self, house: House, heir: u8) -> Result<(), Why> {
        let done = match house {
            House::S4(id, _) if self.game_of(heir) == GameId::S4 => self.s4_mut().is_some_and(|g| g.script_give_tower(id, heir)),
            House::S3(id) if self.game_of(heir) == GameId::S3 => self.s3_mut().is_some_and(|g| g.script_give_tower(id, heir - 1)),
            House::S2(id) => self.s2_mut().is_some_and(|g| g.script_give_tower(id, heir - 1)),
            House::Wl(id) => self.wl_mut().is_some_and(|g| g.script_give_tower(g.by_first_name(id), heir)),
            _ => return Err("only somebody who plays the same game can have it".into()),
        };
        if done { Ok(()) } else { Err("only finished towers can be given away".into()) }
    }

    pub(super) fn remove_house(&mut self, house: House) {
        // (a tower that stands in both games goes in both at once)
        let is_it = |p: &&crate::mixed::TowerPair| match house {
            House::S4(id, _) => p.s4 == id,
            House::S3(id) => p.s3 == id,
            House::S2(_) | House::Wl(_) => false,
        };
        let both = self.mixed().and_then(|m| m.s3_pairs().iter().find(is_it)).map(|p| (p.s4, p.s3));
        match house {
            House::S4(id, _) => self.s4_mut().into_iter().for_each(|g| g.script_remove_building(id)),
            House::S3(id) => self.s3_mut().into_iter().for_each(|g| g.script_remove_building(id)),
            House::S2(id) => self.s2_mut().into_iter().for_each(|g| g.script_remove_building(id)),
            House::Wl(id) => self.wl_mut().into_iter().for_each(|g| g.script_remove_building(g.by_first_name(id))),
        }
        match (house, both) {
            (House::S4(..), Some((_, there))) => self.s3_mut().into_iter().for_each(|g| g.remove_guest_tower(there)),
            (House::S3(_), Some((there, _))) => self.s4_mut().into_iter().for_each(|g| g.remove_guest_tower(there)),
            _ => {}
        }
    }

    pub(super) fn remove_unit(&mut self, unit: Unit) {
        match unit {
            Unit::S4(id, _) => self.s4_mut().into_iter().for_each(|g| _ = g.script_remove_unit(id)),
            Unit::S3(id) => self.s3_mut().into_iter().for_each(|g| g.script_remove_unit(id)),
            // (a ship belongs to those who sail with it)
            Unit::S2(_) | Unit::Wl(_) => {}
        }
    }

    /// Its health goes up or down by so many percent; without any it dies.
    pub(super) fn change_health(&mut self, unit: Unit, by: i32) {
        let Some(now) = self.unit(unit).map(|i| i32::from(i.health)) else { return };
        let percent = (now + by).clamp(0, 100) as u8;
        match unit {
            Unit::S4(id, _) => self.s4_mut().into_iter().for_each(|g| g.script_health(id, percent)),
            Unit::S3(id) => self.s3_mut().into_iter().for_each(|g| g.script_health(id, percent)),
            Unit::S2(_) | Unit::Wl(_) => {}
        }
    }

    pub(super) fn stop_house(&mut self, house: House, on: bool) {
        match house {
            House::S4(id, _) => self.s4_mut().into_iter().for_each(|g| g.script_stop(id, on)),
            House::S3(id) => self.s3_mut().into_iter().for_each(|g| g.script_stop(id, on)),
            House::S2(id) => self.s2_mut().into_iter().for_each(|g| g.script_stop(id, on)),
            House::Wl(id) => self.wl_mut().into_iter().for_each(|g| g.script_stop(g.by_first_name(id), on)),
        }
    }

    pub(super) fn is_stopped(&self, house: House) -> bool {
        match house {
            House::S4(id, _) => self.s4().and_then(|g| g.entities.building(id)).is_some_and(|b| !b.working),
            House::S3(id) => self.s3().and_then(|g| g.buildings.get(id)).is_some_and(|b| b.priority == Priority::Stopped),
            House::S2(id) => self.s2().and_then(|g| g.is_stopped(id)).unwrap_or(false),
            House::Wl(id) => self.wl().is_some_and(|g| g.is_stopped(g.by_first_name(id))),
        }
    }

    /// Sends units of one player.
    pub(super) fn send(&mut self, player: u8, units: &[Unit], to: At) {
        let of4: Vec<Id> = units.iter().filter_map(|u| if let Unit::S4(id, _) = u { Some(*id) } else { None }).collect();
        let of3: Vec<MovableId> = units.iter().filter_map(|u| if let Unit::S3(id) = u { Some(*id) } else { None }).collect();
        if let Some(g) = self.s4_mut().filter(|_| !of4.is_empty()) {
            g.script_send(player, &of4, pos4(to));
        }
        if let Some(g) = self.s3_mut().filter(|_| !of3.is_empty()) {
            g.script_send(player - 1, &of3, pos3(to));
        }
    }

    /// Stands around: it has nobody to fight and no way to go.
    pub(super) fn is_idle(&self, unit: Unit) -> bool {
        match unit {
            Unit::S4(id, _) => {
                let Some(g) = self.s4() else { return false };
                if let Some(v) = g.entities.vehicle(id) {
                    return matches!(v.order, wusel_game::vehicle::Order::None) && v.target == 0;
                }
                g.unit(id).is_some_and(|u| u.dest.is_none() && u.target == 0 && u.attack_until == 0 && u.building == 0 && !u.inside)
            }
            Unit::S3(id) => self.s3().and_then(|g| g.read()).is_some_and(|r| r.is_idle(id)),
            Unit::S2(_) | Unit::Wl(_) => false,
        }
    }

    /// Goods for a player, near a place or at home. Answers how many found room.
    pub(super) fn give_to(&mut self, player: u8, what: &What, amount: u32, at: Option<At>) -> Result<u32, Why> {
        let home = self.home(player);
        match self.game_of(player) {
            GameId::S4 => {
                let (Some(g), Some(&good)) = (self.s4_mut(), what.s4.goods.first()) else { return not_here() };
                let Some(at) = at.or(home) else { return Ok(0) };
                Ok(g.script_give(player, good, amount, pos4(at)))
            }
            GameId::S3 => {
                let Some(g) = self.s3_mut() else { return not_here() };
                let Some(drink) = g.players.get(usize::from(player) - 1).map(|p| p.people.drink()) else { return not_here() };
                let good = if what.s3.goods.contains(&drink) { Some(&drink) } else { what.s3.goods.first() };
                let Some(&good) = good else { return not_here() };
                Ok(g.script_give(player - 1, good, amount, at.map(pos3)))
            }
            GameId::Wl => self.wl_mut().map_or_else(not_here, |g| in_wl::give(g, player, &what.wl, amount, at)),
            _ => self.s2_mut().map_or_else(not_here, |g| in_s2::give(g, player, &what.s2, amount, at)),
        }
    }

    /// Answers how many it were.
    pub(super) fn take(&mut self, player: u8, what: &What, most: u32) -> Result<u32, Why> {
        let mut left = most;
        match self.game_of(player) {
            GameId::S4 if !what.s4.goods.is_empty() => {
                for &good in &what.s4.goods {
                    let Some(g) = self.s4_mut().filter(|g| wusel_game::script_api::convert_good(g.tribe_of(player), good) == good) else { continue };
                    left -= g.script_take(player, good, left);
                }
            }
            GameId::S3 if !what.s3.goods.is_empty() => {
                for &good in &what.s3.goods {
                    left -= self.s3_mut().map_or(0, |g| g.script_take(player - 1, good, left));
                }
            }
            GameId::Wl => return self.wl_mut().map_or_else(not_here, |g| in_wl::take(g, player, &what.wl, most)),
            _ => return self.s2_mut().map_or_else(not_here, |g| in_s2::take(g, player, &what.s2, most)),
        }
        Ok(most - left)
    }

    /// The player's first tower, or any building, or where they began.
    pub(super) fn home(&self, player: u8) -> Option<At> {
        let castle = self.plays2(player).and_then(|g| g.players[usize::from(player) - 1].hq);
        if castle.is_some() {
            return castle.map(in_s2::at2);
        }
        if let Some(g) = self.plays_wl(player) {
            let oldest = g.warehouses(player).first().and_then(|&id| in_wl::house(g, id));
            return oldest.map(|h| h.at).or_else(|| self.start_of(player));
        }
        let towers = super::words::find("towers").map(|w| self.houses(player, &w.what, None, true)).unwrap_or_default();
        let first = towers.first().copied().or_else(|| {
            let any = super::words::find("buildings")?;
            self.houses(player, &any.what, None, true).first().copied()
        });
        first.and_then(|h| self.door(h)).or_else(|| self.start_of(player))
    }

    pub(super) fn forbid(&mut self, player: u8, what: &What, on: bool) {
        match self.game_of(player) {
            GameId::S4 => {
                if let Some(g) = self.s4_mut() {
                    g.forbid(player, &what.s4.houses, &what.s4.people, &what.s4.vehicles, on);
                }
            }
            GameId::S3 => {
                if let Some(g) = self.s3_mut() {
                    g.forbid(player - 1, &what.s3.houses, &what.s3.people, on);
                }
            }
            GameId::Wl => self.wl_mut().into_iter().for_each(|g| in_wl::forbid(g, player, &what.wl, on)),
            _ => self.s2_mut().into_iter().for_each(|g| in_s2::forbid(g, player, &what.s2, on)),
        }
    }

    pub(super) fn script_peace(&mut self, on: bool) {
        self.s4_mut().into_iter().for_each(|g| g.script_peace(on));
        self.s3_mut().into_iter().for_each(|g| g.script_peace(on));
        self.s2_mut().into_iter().for_each(|g| g.script_peace(on));
        self.wl_mut().into_iter().for_each(|g| g.script_peace(on));
    }

    pub(super) fn treaty(&mut self, a: u8, b: u8, on: bool) -> Result<(), Why> {
        if let Some(g) = self.s2_mut() {
            g.script_treaty(a - 1, b - 1, on);
            return Ok(());
        }
        if let Some(g) = self.wl_mut() {
            g.script_treaty(a, b, on);
            return Ok(());
        }
        if self.game_of(a) != GameId::S3 || self.game_of(b) != GameId::S3 || self.mixed().is_some() {
            return Err("there are no treaties between them in this game".into());
        }
        self.s3_mut().into_iter().for_each(|g| _ = g.script_allies(a - 1, b - 1, on));
        Ok(())
    }

    pub(super) fn reveal(&mut self, player: u8, area: Area, time: Option<u32>) {
        self.s4_mut().into_iter().for_each(|g| g.script_reveal(player, pos4(area.at), area.radius.into(), time));
        self.s3_mut().into_iter().for_each(|g| g.script_reveal(player - 1, pos3(area.at), area.radius.into(), time));
        let frames = time.map(|t| t.div_ceil(self.tick_ms()));
        self.s2_mut().into_iter().for_each(|g| g.script_reveal(player - 1, in_s2::pos2(area.at), area.radius, frames));
        self.wl_mut().into_iter().for_each(|g| g.script_reveal(player, in_wl::pos_wl(area.at), area.radius.into(), time));
    }

    /// The rules of the games decide nothing any more, or as usual again.
    pub(super) fn set_usual_end(&mut self, on: bool) {
        if let Some(g) = self.s4_mut() {
            g.tweaks.script_decides = !on;
        }
        if let Some(g) = self.s3_mut() {
            (g.options.players_lose, g.options.last_team_wins) = (on, on);
        }
        self.s2_mut().into_iter().for_each(|g| g.set_usual_end(on));
        self.wl_mut().into_iter().for_each(|g| g.set_usual_end(on));
        if !on {
            // (a goal from the lobby is one of the usual ends, too)
            self.race = None;
        }
    }

    pub(super) fn script_lose(&mut self, player: u8) {
        if let Some(g) = self.s2_mut() {
            g.script_lose(player - 1);
            return;
        }
        if let Some(g) = self.wl_mut() {
            g.script_lose(player);
            return;
        }
        let guest = self.game_of(player) == GameId::S3;
        match self.s3_mut().filter(|_| guest) {
            // (Settlers IV hears of it from the link)
            Some(g) => g.declare_lost(player - 1),
            None => self.s4_mut().into_iter().for_each(|g| g.mark_player_lost(player.into())),
        }
    }

    /// These win together, with everybody who is with one of them.
    pub(super) fn script_win(&mut self, players: &[u8]) {
        let Some(&first) = players.first().filter(|_| !self.is_decided()) else { return };
        for &p in &players[1..] {
            if !self.wins_with(first, p) {
                if let Some(g) = self.s4_mut() {
                    let alliance = g.alliance(first);
                    g.apply_military(&wusel_game::game::Command::SetAlliance { player: p, alliance });
                }
                self.s3_mut().into_iter().for_each(|g| _ = g.script_allies(first - 1, p - 1, true));
                self.s2_mut().into_iter().for_each(|g| g.script_allies(first - 1, p - 1));
                self.wl_mut().into_iter().for_each(|g| g.script_allies(first, p));
            }
        }
        // (the first of them is enough for the rules of the others: they know the teams)
        let with_them = |p: &u8| players.contains(p) || self.plays(*p) && self.wins_with(first, *p);
        let mut all = vec![first];
        all.extend((1..=self.players()).filter(|p| *p != first && with_them(p)));
        self.decide(&all);
    }

    /// Who has won, if somebody has.
    pub(super) fn winners(&self) -> Vec<u8> {
        let has_won = |p: u8| match self.s4() {
            Some(g) => g.winner().is_some_and(|w| w == g.alliance(p)),
            None => self.won(p),
        };
        (1..=self.players()).filter(|&p| self.plays(p) && has_won(p)).collect()
    }

    /// The word for a tribe, the same in all games that have it.
    pub(super) fn tribe_word(&self, player: u8) -> String {
        let tribe = self.tribe(player);
        match tribe.game {
            GameId::S4 => ["roman", "viking", "mayan", "dark", "trojan"].get(usize::from(tribe.number)).copied().unwrap_or("").into(),
            GameId::S3 => wusel_s3::kinds::People::from_index(tribe.number.into()).map_or(String::new(), |p| p.name().to_lowercase()),
            GameId::S2 => ["roman", "viking", "nubian", "japanese"].get(usize::from(tribe.number)).copied().unwrap_or("").into(),
            // (there is only one)
            GameId::S1 => "settler".into(),
            GameId::Wl => self.plays_wl(player).map_or(String::new(), |g| g.tribe(player).name.clone()),
        }
    }
}

/// Whether a tribe of Settlers IV has such people.
fn has4(tribe: u8, stype: u16) -> bool {
    match stype {
        _ if is_special4(stype) => SPECIAL_4.get(usize::from(tribe)).is_some_and(|&first| first != 0 && (first..first + 3).contains(&stype)),
        // the Dark Tribe has people of its own
        51..=59 | 66 => tribe == wusel_game::military::DARK_TRIBE,
        24 => tribe == 0,
        25 | 26 => tribe == 1,
        27 | 28 => tribe == 2,
        64 | 65 => tribe == 4,
        _ => true,
    }
}

fn has3(people: wusel_s3::kinds::People, kind: MovableKind) -> bool {
    use wusel_s3::kinds::Arm;
    match kind.arm() {
        Some(Arm::Pikeman) => people.soldier(Arm::Pikeman, kind.level()) == kind,
        Some(_) => true,
        None if kind.is_machine() => MovableKind::machine_of(people) == kind,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::words::find;
    use wusel_s3::kinds::BuildingKind;

    #[test]
    fn distances_and_circles_agree() {
        for (a, b) in [([50, 50], [53, 54]), ([50, 50], [47, 54]), ([9, 9], [9, 9]), ([0, 0], [500, 1])] {
            let d = Measure::Slanted.distance(a, b);
            let has = |radius| Measure::Slanted.has(Area { at: a, radius }, b);
            assert!(has(d as u16) && (d == 0 || !has(d as u16 - 1)), "{a:?} {b:?} {d}");
        }
    }

    #[test]
    fn handles_come_back() {
        for u in [Unit::S4(7, 90_000), Unit::S3(MovableId(5)), Unit::S2(ObjId::from_bits(9 << 32 | 70_000)), Unit::Wl(wusel_wl::Id::unpacked(9 << 32 | 70_000))] {
            assert_eq!(Unit::of(u.handle()), Some(u));
        }
        assert_eq!(unpack(pack(65_000, u32::MAX)), (65_000, u32::MAX));
    }

    #[test]
    fn every_people_has_one_kind_of_special_soldiers() {
        let special = &find("special_soldier").unwrap().what;
        for tribe in [0, 1, 2, 4] {
            let own: Vec<u16> = special.s4.people.iter().copied().filter(|&t| has4(tribe, t)).collect();
            assert_eq!((own.len(), level4(own[0]), level4(own[2])), (3, 1, 3));
        }
        for &people in wusel_s3::kinds::People::ALL {
            let own = special.s3.people.iter().filter(|&&k| has3(people, k)).count();
            assert_eq!(own, 3, "{people:?}");
        }
        assert!(BuildingKind::Tower.is_military());
    }
}

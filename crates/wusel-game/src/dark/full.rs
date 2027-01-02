//! The Dark Tribe as a tribe of its own, as people and computer players have
//! it now (`Tweaks::dark_full`; [`super::play`] has the rules with towers and
//! a slave camp from before, which old matches keep).
//!
//! It knows one currency, mana. Everybody begins with one temple, and whoever
//! loses it has lost. Temple and fortress train all five of its units, each of
//! them at the same time as the others; slaves carry the mana there from the
//! mushroom farms. Only its gardeners win land: free land they turn dark is the
//! tribe's own. Its fighters pull down the towers of others and take nothing.
//! It falls to gardeners: a house stands as long as there is dark land at its
//! walls, and without a farm temple and fortress have no fire to defend
//! themselves with.
//!
//! What it costs and what it begins with is in [`crate::numbers::DarkNumbers`].

use super::buildings::{strike_radius, struck_around};
use super::{BOWMAN, DARK_GARDENER, DarkEvent, ENDLESS, Farm, ORDER_SLOTS, SHAMAN, SLAVE, SPHERE, SWORDSMAN, Task, bt, play, set};
use crate::entity::{Id, Kind};
use crate::game::{Command, Game};
use crate::grid::{Pos, SPIRAL_MAX_RING, Spiral};
use crate::military::DARK_TRIBE;
use crate::rules::Rules;
use crate::script::{GameSetup, Slot};
use crate::start_goods::Least;
use crate::world::flag;
use std::sync::Arc;
use wusel_formats::map::MapFile;

/// What temple and fortress train, by order slot.
pub const UNITS: [u16; 5] = [SWORDSMAN, BOWMAN, SHAMAN, DARK_GARDENER, SLAVE];

/// Its fighters, in the order of `DarkPlayer::levels`, and how many levels there are.
pub const FIGHTERS: [u16; 2] = [SWORDSMAN, BOWMAN];
pub const LEVELS: u8 = 3;

/// Temple and fortress throw fire while a farm stands this near to them, the more the more there are.
pub const FIRE_FARMS: i32 = 40;
/// A farm counts its mana in parts this small: what one of its slaves makes in a tick, for a farm
/// that makes one point in a minute.
pub const PART: u32 = play::FARM_SLAVES as u32 * 14 * 60;
/// So much fills the sphere; then a slave takes along what there is. Without one it fills up
/// to this much.
pub const LOAD: u32 = 5;
const FULL_FARM: u32 = 60;
/// Ticks between two looks at a farm.
const FARM_UPDATE: u32 = 14;
/// A gardener of another tribe who is sent onto a house this near to where it stands, or to open ground this near to its
/// walls, is sent to the house.
const IN_HOUSE: i32 = 12;
const AT_WALLS: i32 = 3;
/// How far around the start the temple looks for its place, and how far where there is none.
const START_RING: usize = 40;
const FAR_RING: usize = SPIRAL_MAX_RING as usize;

/// What the two smallest starts give people: mana, slaves, gardeners, swordsmen, bowmen.
fn least_start(least: Least) -> (i32, i32, i32, i32, i32) {
    match least {
        Least::Minimal => (35, 3, 2, 2, 0),
        Least::MinimalPlus => (50, 4, 2, 5, 2),
    }
}

fn mana(n: i32) -> u32 {
    n.max(0) as u32
}

/// The players of a map for whose first temple it has no place, however far one looks: for whoever arranges a match and wants
/// to know it before. Two looks at most: everybody has the Dark Tribe, and then each for whom that did not do alone among
/// Romans.
pub fn without_temple(map: &MapFile, rules: &Arc<Rules>) -> wusel_formats::Result<Vec<u8>> {
    let mut setup = GameSetup::from_map(map);
    (setup.script, setup.start_resources, setup.dark_full) = (None, 2, true);
    setup.slots.iter_mut().zip(1..).for_each(|(s, team)| *s = Slot { team, kind: 1 });
    let count = setup.slots.len();
    let begun = |tribes: Vec<u8>| Game::from_map_with(map, rules.clone(), GameSetup { tribes, ..setup.clone() });
    let none = |g: &Game, n: u8| g.dark_full(n) && g.dark_seats(n).is_empty();
    let all = begun(vec![DARK_TRIBE; count])?;
    let mut without = Vec::new();
    for n in (1..=count as u8).filter(|&n| none(&all, n)) {
        let mut tribes = vec![0; count];
        tribes[usize::from(n) - 1] = DARK_TRIBE;
        if none(&begun(tribes)?, n) {
            without.push(n);
        }
    }
    Ok(without)
}

impl Game {
    /// Somebody plays the Dark Tribe here with the rules of this file.
    pub fn dark_full(&self, player: u8) -> bool {
        self.dark_player_ref(player).is_some_and(|p| p.full)
    }

    pub fn any_dark_full(&self) -> bool {
        self.dark.players.iter().any(|p| p.full)
    }

    /// What the order slots of a player of the tribe stand for.
    pub fn dark_slots(&self, player: u8) -> [u16; 6] {
        if self.dark_full(player) { [UNITS[0], UNITS[1], UNITS[2], UNITS[3], UNITS[4], 0] } else { ORDER_SLOTS }
    }

    /// Mana, and the ticks until a building that makes `stype` is done with it.
    pub fn dark_unit_price(&self, player: u8, stype: u16) -> Option<(u32, u32)> {
        if !self.dark_full(player) {
            return play::unit_price(stype);
        }
        let k = UNITS.iter().position(|&u| u == stype)?;
        let n = &self.numbers().dark;
        Some((mana(n.mana[k]), mana(n.time[k]).max(1)))
    }

    /// The tribe's building `btype` makes `stype`.
    pub fn dark_makes(&self, player: u8, stype: u16, btype: u16) -> bool {
        if !self.dark_full(player) {
            return play::made_in(stype, btype);
        }
        UNITS.contains(&stype) && matches!(btype, bt::DARK_TEMPLE | bt::FORTRESS)
    }

    /// Mana a player of the tribe pays for a building.
    pub fn dark_price(&self, player: u8, btype: u16) -> u32 {
        let n = &self.numbers().dark;
        match btype {
            _ if !self.dark_full(player) => set::HOUSES.iter().find(|h| h.id == btype).map_or(0, |h| h.mana),
            bt::MUSHROOM_FARM => mana(n.farm),
            bt::KOPTER_HALL => mana(n.hall),
            bt::FORTRESS => mana(n.fortress),
            _ => 0,
        }
    }

    /// What a player of the tribe can build, in the order of the menu.
    pub fn dark_menu(&self, player: u8) -> Vec<u16> {
        if self.dark_full(player) { set::FULL_MENU.to_vec() } else { set::HOUSES.iter().map(|h| h.id).collect() }
    }

    /// He can have one of these, or one more: a second fortress only once the first has fallen,
    /// never a second temple. (Nobody can order a temple at all: `dark_menu`.)
    pub fn dark_may_build(&self, player: u8, btype: u16) -> bool {
        let full = self.dark_full(player);
        set::is_theirs(btype, full) && !(full && matches!(btype, bt::DARK_TEMPLE | bt::FORTRESS) && self.dark_has(player, btype))
    }

    /// He has such a building, finished or not.
    pub fn dark_has(&self, player: u8, btype: u16) -> bool {
        self.entities.of(player).any(|e| e.alive && e.owner == player && matches!(&e.kind, Kind::Building(b) if b.btype == btype))
    }

    // ------------------------------------------------------------ start

    /// The temple wants more room than the towers of the others. Where there is none near the start the next place on the same
    /// land will do, and in the end one on another land: all he has is there with it, and there he begins.
    fn dark_first_temple(&mut self, player: u8, start: Pos) -> Option<Id> {
        let ways = [(START_RING, true), (FAR_RING, true), (FAR_RING, false)];
        let id = ways.into_iter().find_map(|(ring, same_land)| self.dark_first_house(player, start, bt::DARK_TEMPLE, ring, same_land))?;
        let at = self.entities.get(id)?.pos;
        if at.dist(start) > START_RING as i32 {
            self.players[usize::from(player) - 1].start = at;
        }
        Some(id)
    }

    /// What `player` begins with: the temple on free land, all of it around dark and his own, a farm,
    /// people and mana.
    pub(super) fn dark_full_start(&mut self, player: u8, ai: u8) {
        let Some(start) = self.players.get(usize::from(player) - 1).map(|p| p.start) else {
            return;
        };
        let n = self.numbers().dark.clone();
        let amount = self.script.setup.start_resources;
        let k = if amount > 3 { 0 } else { usize::from(amount.max(1)) - 1 };
        let usual = (n.start_mana[k], n.start[4][k], n.start[3][k], n.start[0][k], n.start[1][k]);
        let least = Least::of(amount).filter(|_| ai < 2);
        let (points, slaves, gardeners, mut swords, bows) = least.map_or(usual, least_start);
        if ai >= 2 {
            swords += 5; // as the other tribes' computers
        }
        let has = self.entities.of(player).find(|e| e.owner == player && matches!(&e.kind, Kind::Building(b) if b.btype == bt::DARK_TEMPLE));
        let temple = has.map(|e| e.id).or_else(|| self.dark_first_temple(player, start));
        let at = temple.and_then(|id| self.entities.get(id)).map_or(start, |e| e.pos);
        // what the map gives him he has only where it is dark
        let given: Vec<usize> = (0..self.world.cells()).filter(|&i| self.world.owner[i] == player && self.world.flags[i] & flag::DARK == 0).collect();
        for i in given {
            self.world.owner[i] = 0;
            self.world.flags[i] &= !flag::MILITARY;
        }
        let reach = self.numbers().territory[0].clamp(8, 60) as usize;
        self.dark_take(player, at, reach);
        self.rebuild_tiling();
        self.rebuild_border();
        if let Some(id) = temple {
            self.register_dark_building(id);
        }
        if let Some(c) = self.dark_first_farm(player, at, reach)
            && let Some(id) = self.place_finished_building(player, bt::MUSHROOM_FARM, c)
        {
            self.register_dark_building(id);
        }
        let door = temple.and_then(|id| self.door_of(id)).unwrap_or(start);
        // (who has soldiers from the map gets no others)
        let soldiers = self.entities.of(player).any(|e| e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == SWORDSMAN && s.visible));
        let fighters = |n: i32| if soldiers { 0 } else { mana(n) };
        let people = [(SLAVE, mana(slaves)), (DARK_GARDENER, mana(gardeners)), (SWORDSMAN, fighters(swords)), (BOWMAN, fighters(bows))];
        self.dark_people(player, door, &people);
        let p = &mut self.players[usize::from(player) - 1];
        p.mana += mana(points);
        p.mana_total += mana(points);
        self.count_dark_land();
    }

    // ------------------------------------------------------------ land

    /// Land that `player`'s gardeners can turn dark and his: nobody's, and what is his and green.
    pub(super) fn dark_free(&self, player: u8, c: Pos) -> bool {
        self.may_darken(c) && !self.beyond_axis(player, c) && !self.walled(player, c) && {
            let i = self.world.idx(c);
            let (owner, dark) = (self.world.owner[i], self.world.flags[i] & flag::DARK != 0);
            owner == 0 || owner == player && !dark
        }
    }

    /// All the free land within `r` of `at` turns dark and is `player`'s: how many cells.
    pub(super) fn dark_take(&mut self, player: u8, at: Pos, r: usize) -> usize {
        let cells: Vec<Pos> = Spiral::get().up_to(r).iter().map(|e| at.offset(e.dx.into(), e.dy.into())).filter(|&c| self.dark_free(player, c)).collect();
        for &c in &cells {
            self.set_land_dark(c, true);
            let i = self.world.idx(c);
            self.world.owner[i] = player;
            // (nobody takes it by walking there)
            self.world.flags[i] |= flag::MILITARY;
        }
        self.apply_owner_changes(&cells, &[]);
        cells.len()
    }

    /// Dark land of an enemy who is a Dark Tribe, too. (No gardener can make it dark, but one who is sent
    /// there wins it over: nothing else beats another Dark Tribe.)
    pub(super) fn dark_of_enemy(&self, player: u8, c: Pos) -> bool {
        self.may_darken(c) && self.is_dark(c) && {
            let owner = self.world.owner_at(c);
            self.dark_full(owner) && self.at_war(player, owner)
        }
    }

    pub(super) fn dark_win_over(&mut self, player: u8, at: Pos, r: usize) {
        let around = Spiral::get().up_to(r).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
        let won: Vec<Pos> = around.filter(|&c| self.dark_of_enemy(player, c)).collect();
        for &c in &won {
            let i = self.world.idx(c);
            self.world.owner[i] = player;
        }
        self.apply_owner_changes(&won, &[]);
        self.check_collapse(&won, player);
    }

    /// The enemy's house a gardener of `player` is to bring down who is sent to `sent`. Whoever is sent to open ground
    /// farther from it makes that green, be it the way there.
    pub(crate) fn dark_house_at(&self, player: u8, sent: Pos) -> Option<Id> {
        if !self.any_dark_full() {
            return None;
        }
        let theirs = |&h: &Id| self.entities.get(h).is_some_and(|e| self.dark_full(e.owner) && self.enemies(player, e.owner));
        let onto = self.world.inside(sent) && self.world.blocked(sent);
        let at = |&h: &Id| onto || self.ground_around(h).iter().any(|c| c.dist(sent) <= AT_WALLS);
        let reach = if onto { IN_HOUSE } else { IN_HOUSE + AT_WALLS };
        let houses = self.dark_buildings_near(sent, reach).into_iter().filter(theirs).filter(at);
        houses.min_by_key(|&h| (self.entity_pos(h).dist(sent), h))
    }

    /// The next cell right at the walls of an enemy's house for a gardener of another tribe who was sent to it:
    /// when the last of them is green, the house falls. Where somebody stands he goes last: people who only stand
    /// about step aside for whoever comes to them, but nobody would come, and the house would stand for ever.
    pub(crate) fn dark_wall_cell(&self, gardener: Id, pos: Pos, sent: Pos) -> Option<Pos> {
        let house = self.dark_house_at(self.entities.get(gardener)?.owner, sent)?;
        let land = self.tiling().sector(&self.world, pos);
        let cells = self.ground_around(house).into_iter().filter(|&c| self.tiling().sector(&self.world, c) == land);
        let free = |c: Pos| self.gardener_cell_ok(gardener, c).then_some((false, c)).or_else(|| self.gardener_cell_taken(gardener, c).then_some((true, c)));
        cells.filter_map(free).min_by_key(|(taken, c)| (*taken, c.dist(pos), c.y, c.x)).map(|x| x.1)
    }

    /// Dark land that holds the houses of `owner`: of one who plays the tribe only his own.
    pub(super) fn dark_holds(&self, owner: u8, c: Pos) -> bool {
        self.is_dark(c) && (!self.dark_full(owner) || self.world.owner_at(c) == owner)
    }

    /// These cells have turned green, and whoever held them as dark land has lost them: they go to whose
    /// towers reach there, or to nobody.
    pub(crate) fn dark_gives_up(&mut self, cells: &[Pos]) {
        if !self.any_dark_full() {
            return;
        }
        let lost: Vec<Pos> = cells.iter().copied().filter(|&c| !self.is_dark(c) && self.dark_full(self.world.owner_at(c))).collect();
        self.dark_land_to_others(&lost);
    }

    fn dark_land_to_others(&mut self, cells: &[Pos]) {
        for (&c, owner) in cells.iter().zip(self.towers_over(cells)) {
            let i = self.world.idx(c);
            self.world.owner[i] = owner;
            if owner == 0 {
                self.world.flags[i] &= !flag::MILITARY;
            }
        }
        self.apply_owner_changes(cells, &[]);
    }

    /// Whose towers have the most influence on each of these cells (as `claims_around` adds it up), 0 if none reaches it.
    fn towers_over(&self, cells: &[Pos]) -> Vec<u8> {
        // (it can be the land of a whole player on a large map: for each square of it only the towers near it count)
        const SQUARE: i32 = 32;
        let holds = |(&id, t): (&Id, &crate::military::Tower)| {
            let (e, b) = self.entities.get(id).filter(|e| e.alive && e.uid == t.uid).zip(self.entities.building(id))?;
            (!self.is_guest(e.owner) && usize::from(e.owner) <= self.players.len()).then(|| (e.pos, self.numbers().territory_reach(b.btype), usize::from(e.owner)))
        };
        let towers: Vec<(Pos, i32, usize)> = self.mil.towers.iter().filter(|(_, t)| t.occupied).filter_map(holds).collect();
        let mut near: std::collections::BTreeMap<(i32, i32), Vec<(Pos, i32, usize)>> = Default::default();
        let mut all = vec![0i32; self.players.len() + 1];
        let over = |&c: &Pos| {
            let (x, y) = (c.x.div_euclid(SQUARE), c.y.div_euclid(SQUARE));
            let corner = Pos::new(x * SQUARE, y * SQUARE);
            let near = near.entry((x, y)).or_insert_with(|| towers.iter().copied().filter(|t| t.0.dist(corner) <= t.1 + 2 * SQUARE).collect());
            all.fill(0);
            for &(at, reach, owner) in near.iter() {
                let d = at.dist(c);
                // (nor over the wall of peace)
                if d <= reach && !self.beyond_wall(owner as u8, c) {
                    all[owner] += (50 - d).max(1);
                }
            }
            let best = (1..all.len()).filter(|&p| all[p] > 0).max_by_key(|&p| (all[p], std::cmp::Reverse(p)));
            best.map_or(0, |p| p as u8)
        };
        cells.iter().map(over).collect()
    }

    /// A house that is not finished falls as the others do, when the ground around its walls is green.
    pub(super) fn dark_sites_fall(&mut self, turned: &[Pos], reach: i32) {
        if turned.is_empty() || !self.any_dark_full() {
            return;
        }
        let near = |p: Pos| turned.iter().any(|c| c.dist(p) <= reach);
        let sites: Vec<(Id, u8, Pos)> = self
            .entities
            .iter()
            .filter(|e| e.alive && matches!(&e.kind, Kind::Building(b) if b.site.is_some()) && self.dark_full(e.owner) && near(e.pos))
            .map(|e| (e.id, e.owner, e.pos))
            .collect();
        for (id, owner, at) in sites {
            let around = self.ground_around(id);
            if around.iter().any(|c| turned.contains(c)) && !around.iter().any(|&c| self.dark_holds(owner, c)) {
                self.notice(owner, at, crate::notices::Notice::Destroyed);
                self.demolish(id, false);
            }
        }
    }

    /// Whoever has lost: what he has built falls after his temple, and his land is free.
    pub(super) fn dark_ends(&mut self) {
        for player in 1..=self.players.len() as u8 {
            if !self.dark_full(player) || !self.defeated(player) {
                continue;
            }
            let own = self.entities.of(player).filter(|e| e.alive && e.owner == player && e.tribe == crate::military::DARK_TRIBE);
            let house = |e: &crate::entity::Entity| matches!(&e.kind, Kind::Building(b) if !crate::military::bt::is_tower(b.btype));
            let houses: Vec<Id> = own.filter(|e| house(e)).map(|e| e.id).collect();
            for id in houses {
                self.collapse_dark_building(id, 0);
            }
            if self.dark_player_ref(player).is_some_and(|p| p.land != 0) {
                let land: Vec<Pos> = (0..self.world.cells()).filter(|&i| self.world.owner[i] == player).map(|i| self.world.pos(i)).collect();
                self.dark_land_to_others(&land);
                if let Some(p) = self.dark_player(player) {
                    p.land = 0;
                }
            }
        }
    }

    // ------------------------------------------------------------ temple and fortress

    /// Farms of `player` that feed the fire of a house at `at`.
    pub fn dark_farms_near(&self, player: u8, at: Pos) -> usize {
        let farms = self.dark_buildings_of(player, &[bt::MUSHROOM_FARM]);
        farms.into_iter().filter(|&f| self.entities.get(f).is_some_and(|e| e.pos.dist(at) <= FIRE_FARMS)).count()
    }

    /// A temple or fortress of a player with these rules.
    pub fn dark_trains(&self, seat: Id) -> bool {
        let Some((e, b)) = self.entities.get(seat).zip(self.entities.building(seat)) else { return false };
        e.alive && b.site.is_none() && super::is_dark_temple(e.tribe, b.btype) && self.dark_full(e.owner)
    }

    /// All temples and fortresses of players with these rules, by number: what there is to go for besides towers.
    pub(crate) fn dark_strongholds(&self) -> Vec<(Id, u32)> {
        if !self.any_dark_full() {
            return Vec::new();
        }
        let all = self.dark.buildings.iter().map(|(&id, &uid)| (id, uid));
        all.filter(|&(id, uid)| self.dark_trains(id) && self.entities.get(id).is_some_and(|e| e.uid == uid)).collect()
    }

    /// The fire of `player`'s enemies: around which cells soldiers on dark land are struck, and how far.
    pub(crate) fn dark_fires(&self, player: u8) -> Vec<(Pos, i32)> {
        let seats = self.dark_strongholds().into_iter().filter_map(|s| self.entities.get(s.0)).filter(|e| self.enemies(player, e.owner));
        let farms = |e: &crate::entity::Entity| self.dark_farms_near(e.owner, e.pos) as i32;
        seats.map(|e| (e.pos, farms(e))).filter(|s| s.1 > 0).map(|(at, farms)| (struck_around(at), strike_radius(farms))).collect()
    }

    /// A finished temple, fortress or farm of a player with these rules: what his soldiers have to guard.
    pub(crate) fn dark_stands(&self, id: Id) -> bool {
        let farm = || self.entities.building(id).is_some_and(|b| b.btype == bt::MUSHROOM_FARM && b.site.is_none());
        self.entities.get(id).is_some_and(|e| e.alive && self.dark_full(e.owner)) && (self.dark_trains(id) || farm())
    }

    /// Where those go who are done here, if somebody has said it (the order that moves a working area).
    pub fn dark_rally(&self, seat: Id) -> Option<Pos> {
        let e = self.entities.get(seat)?;
        let b = self.entities.building(seat)?;
        let to = (self.dark_trains(seat) && Some(b.work_center) != self.first_work_center(e.owner, b.btype)).then(|| e.pos.offset(b.work_center.0, b.work_center.1));
        to.filter(|&c| self.world.inside(c))
    }

    /// Ticks until `seat` is done with the one it trains in this order slot, and how many it takes.
    pub fn dark_training(&self, seat: Id, slot: usize) -> Option<(u32, u32)> {
        let e = self.entities.get(seat)?;
        let until = *self.dark.works.get(&seat).filter(|w| w.uid == e.uid)?.busy.get(slot)?;
        let time = self.dark_unit_price(e.owner, *UNITS.get(slot)?)?.1;
        (until != 0).then(|| (until.saturating_sub(self.tick), time))
    }

    /// Temple and fortress train what is ordered: each of them one of every kind at a time. Somebody is
    /// paid for when his training begins; whose turn it is and who costs more than there is, is saved for.
    pub(super) fn dark_train(&mut self, player: u8) {
        let tick = self.tick;
        let seats: Vec<Id> = self.dark_seats(player).into_iter().map(|h| h.0).collect();
        let mut training = 0;
        for &id in &seats {
            for (slot, stype) in UNITS.into_iter().enumerate() {
                let until = self.work_of(id).busy[slot];
                if until == 0 {
                    continue;
                }
                if until <= tick && self.dark_done(player, id, stype) {
                    self.work_of(id).busy[slot] = 0;
                } else {
                    training += 1;
                }
            }
        }
        let first = self.dark_player_ref(player).map_or(0, |p| usize::from(p.next_slot));
        let ordered = |g: &Game, slot: usize| g.dark_player_ref(player).map_or(0, |p| p.orders[slot]);
        if (0..UNITS.len()).all(|slot| ordered(self, slot) == 0) {
            return;
        }
        let mut room = self.settler_limit().saturating_sub(self.settler_total(player) + training);
        for slot in (0..UNITS.len()).map(|k| (first + k) % UNITS.len()) {
            let stype = UNITS[slot];
            let Some((price, time)) = self.dark_unit_price(player, stype).filter(|_| !self.is_forbidden_unit(player, stype)) else {
                continue;
            };
            for &id in &seats {
                if room == 0 || ordered(self, slot) == 0 {
                    break;
                }
                if self.work_of(id).busy[slot] != 0 {
                    continue;
                }
                let paid = self.players[usize::from(player) - 1].mana.checked_sub(price);
                if let Some(left) = paid {
                    self.players[usize::from(player) - 1].mana = left;
                    self.work_of(id).busy[slot] = tick + time;
                    room -= 1;
                }
                let Some(p) = self.dark_player(player) else { return };
                let next = if paid.is_some() { slot + 1 } else { slot };
                p.next_slot = (next % UNITS.len()) as u8;
                if paid.is_none() {
                    return;
                }
                if p.orders[slot] != ENDLESS {
                    p.orders[slot] -= 1;
                }
            }
        }
    }

    /// Somebody trained in `seat` comes out; not if the door is shut in.
    fn dark_done(&mut self, player: u8, seat: Id, stype: u16) -> bool {
        let Some(at) = self.exit_cell(seat) else { return false };
        let Some(id) = self.spawn_settler(player, stype, at) else { return false };
        let to = self.dark_rally(seat);
        if crate::military::is_unit(stype) {
            self.make_unit(id);
            if let Some(mp) = self.mil_player(player) {
                mp.soldiers_produced += 1;
            }
            if let Some(to) = to {
                self.gather_at(id, at, to);
            } else if let Some(to) = self.dark_muster(at) {
                // the door stays free
                self.apply_military(&Command::MoveUnits { player, ids: vec![id], to, flags: 0 });
            }
        } else if stype == DARK_GARDENER
            && let Some(to) = to
        {
            self.dark_send_to_work(player, id, to);
        }
        self.tally_settler(player, stype);
        self.unit_made(id);
        if let Some(p) = self.dark_player(player) {
            p.produced += 1;
        }
        self.dark.events.push(DarkEvent::Produced { player, stype, at });
        true
    }

    // ------------------------------------------------------------ fighters

    /// What all fighters of this kind of a player have learned: level 1 to [`LEVELS`].
    pub fn dark_level(&self, player: u8, stype: u16) -> u8 {
        let kind = FIGHTERS.iter().position(|&f| f == stype);
        let full = self.dark_player_ref(player).filter(|p| p.full);
        kind.zip(full).map_or(1, |(k, p)| (1 + p.levels[k]).min(LEVELS))
    }

    /// A value of a fighter at the level his player has reached: it grows with the level as that of the other
    /// tribes' soldiers does.
    pub(crate) fn dark_grown(&self, player: u8, stype: u16, value: i32, of: fn(&wusel_formats::gamedata::SettlerInfo) -> i32) -> i32 {
        let more = u16::from(self.dark_level(player, stype) - 1);
        if more == 0 {
            return value;
        }
        let like = |stype: u16| self.settler_values(0, stype).map_or(0, of).clamp(0, 2000);
        let (from, to) = (like(stype), like(stype + more));
        if from == 0 || to <= from { value } else { (value * to + from / 2) / from }
    }

    /// Mana until all fighters of this kind get to the next level; `None`: there is no higher one.
    pub fn dark_upgrade_price(&self, player: u8, kind: usize) -> Option<u32> {
        let level = self.dark_level(player, *FIGHTERS.get(kind)?);
        let price = self.numbers().dark.level[kind].get(usize::from(level) - 1);
        price.filter(|_| self.dark_full(player)).map(|&p| mana(p))
    }

    /// A temple or fortress teaches all of them, also those who come later. Who is hurt stays hurt.
    pub(super) fn dark_upgrade(&mut self, player: u8, kind: usize) {
        let Some(price) = self.dark_upgrade_price(player, kind) else { return };
        if self.dark_seats(player).is_empty() || self.players[usize::from(player) - 1].mana < price {
            return;
        }
        let stype = FIGHTERS[kind];
        let all: Vec<(Id, u8)> = (self.entities.of(player))
            .filter(|e| e.alive && e.owner == player && matches!(&e.kind, Kind::Settler(s) if s.stype == stype))
            .map(|e| (e.id, e.tribe))
            .collect();
        let before: Vec<i32> = all.iter().map(|&(_, tribe)| self.full_hp(player, tribe, stype)).collect();
        self.players[usize::from(player) - 1].mana -= price;
        if let Some(p) = self.dark_player(player) {
            p.levels[kind] += 1;
        }
        for (&(id, tribe), before) in all.iter().zip(before) {
            let more = self.full_hp(player, tribe, stype) - before;
            if let Some(e) = self.entities.get_mut(id).filter(|e| e.health > 0) {
                e.health += more;
            }
        }
    }

    /// Nobody is left in the tower a fighter has got into: he pulls it down and is free again. The land
    /// that no other tower holds is nobody's then.
    pub(crate) fn dark_razes(&mut self, unit: Id, tower: Id) {
        let Some((owner, at, info)) = self.tower_info(tower) else { return };
        let by = self.entities.get(unit).map_or(0, |e| e.owner);
        if let Some(p) = self.mil_player(owner) {
            p.towers_lost += 1;
        }
        self.free_unit(unit);
        self.culprit = by;
        self.destroy_military(tower, true);
        self.culprit = 0;
        let reach = self.numbers().territory_reach(info.id as u16).clamp(0, crate::grid::SPIRAL_MAX_RING);
        let around = Spiral::get().up_to(reach as usize).iter().map(|e| at.offset(e.dx.into(), e.dy.into()));
        let his: Vec<Pos> = around.filter(|&c| self.world.inside(c) && self.world.owner_at(c) == owner).collect();
        let free: Vec<Pos> = his.iter().copied().zip(self.towers_over(&his)).filter(|n| n.1 == 0).map(|n| n.0).collect();
        let burn: Vec<Pos> = free.iter().copied().filter(|&c| self.world.flag(c, flag::BUILDING)).collect();
        for &c in &free {
            let i = self.world.idx(c);
            self.world.owner[i] = 0;
            self.world.flags[i] &= !flag::MILITARY;
        }
        self.apply_owner_changes(&free, &burn);
    }

    // ------------------------------------------------------------ mushroom farm

    /// Mana a farm makes in a minute with the slaves it has.
    pub fn dark_farm_minute(&self, farm: Id) -> u32 {
        let hands = self.slaves_at(farm).min(play::FARM_SLAVES) as u32;
        mana(self.numbers().dark.farm_minute) * hands / play::FARM_SLAVES as u32
    }

    /// A farm needs no farmer: its slaves make the mana, and when the sphere is full one of them carries it to
    /// the nearest temple or fortress and comes back.
    pub(super) fn dark_farm(&mut self, id: Id) {
        self.sched.register(id, FARM_UPDATE);
        let Some((owner, uid, at)) = self.entities.get(id).map(|e| (e.owner, e.uid, e.pos)) else { return };
        let tick = self.tick;
        let working = self.entities.building(id).is_some_and(|b| b.working);
        let hands = if working { self.slaves_at(id).min(play::FARM_SLAVES) as u32 } else { 0 };
        let new = Farm { uid, last: tick, ..Farm::default() };
        let mut f = self.dark.farms.remove(&id).filter(|f| f.uid == uid).unwrap_or(new);
        let made = tick.wrapping_sub(f.last).min(14 * 60) * mana(self.numbers().dark.farm_minute) * hands;
        f.mana = (f.mana + made).min(FULL_FARM * PART);
        f.last = tick;
        let points = f.mana / PART;
        if points >= LOAD && self.dark_send_mana(id, owner, at, points) {
            f.mana -= points * PART;
            self.dark_mushrooms(id, &mut f);
        }
        f.sphere = (f.mana * u32::from(SPHERE) / (LOAD * PART)).min(SPHERE.into()) as u8;
        self.dark.farms.insert(id, f);
    }

    /// A slave of the farm sets out with so much mana; whether there is one, and somebody to bring it to.
    fn dark_send_mana(&mut self, farm: Id, owner: u8, at: Pos, points: u32) -> bool {
        let bearer = self.dark.workers.iter().find(|(w, r)| r.building == farm && r.task == Task::Polish && self.is_slave(**w)).map(|(&w, _)| w);
        let Some((bearer, seat)) = bearer.zip(self.nearest_temple(owner, at)) else { return false };
        let way = self.entities.get(seat).map_or(0, |e| e.pos.dist(at));
        let until = self.dark_patience(owner, way).unwrap_or(0);
        let Some(w) = self.dark.workers.get_mut(&bearer) else { return false };
        (w.task, w.building2, w.mana, w.until, w.fails) = (Task::GoTemple, seat, points, until, 0);
        self.sched.register(bearer, 1);
        true
    }

    /// Mushrooms grow around a farm, and ripe ones dissolve into spores that fly to it. (For the eye:
    /// how much mana there is does not hang on them.)
    fn dark_mushrooms(&mut self, farm: Id, f: &mut Farm) {
        const CELLS: usize = 40;
        let Some(((center, radius), from)) = self.work_area(farm).zip(self.exit_cell(farm)) else { return };
        let area = (center, radius, from);
        if let Some(c) = self.farm_look(area, true, &mut f.ripe, CELLS) {
            self.remove_plant(c);
            self.spores(c, farm);
        }
        if let Some(c) = self.farm_look(area, false, &mut f.seed, CELLS) {
            self.plant(c, crate::ids::plant::MUSHROOM, crate::military::DARK_TRIBE);
        }
    }
}

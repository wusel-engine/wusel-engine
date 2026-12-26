// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The players: whose land it is, what they see, what they may build, and
//! what they are told.

use crate::arena::Id;
use crate::building::Former;
use crate::ground::{Dir, Kind, Pt, caps};
use crate::pieces::Pieces;
use crate::ship::Goal;
use crate::state::{Class, Note, State, Thing, What};
use serde::{Deserialize, Serialize};
use wusel_formats_wl::model::{BuildingId, BuildingSize, ImmovableId, ResourceId, WareId, WorkerId};

/// So many messages are kept.
const KEPT: usize = 400;

/// What a message is about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum News {
    WorkerLost(WorkerId),
    /// A geologist put up this sign.
    Resource(ResourceId, ImmovableId),
    NewWarehouse(BuildingId),
    NewMarket(BuildingId),
    /// The site finds nothing any more.
    OutOfResource(BuildingId),
    /// The first soldier is there.
    Occupied(BuildingId),
    EnemySeen(BuildingId),
    Attacked(BuildingId),
    SiteLost(BuildingId),
    SiteTaken(BuildingId),
    /// Something of the start had no room.
    NoRoom,
    /// Of a script, with marks for [`crate::script::words`].
    Text {
        title: String,
        text: String,
        /// To be seen at once.
        popup: bool,
    },
    Sea(Sea),
    /// Of a shipyard far from the water.
    NoShore(BuildingId),
    /// The other player, and one's own market.
    Trade { told: crate::market::Told, other: u8, market: String },
}

/// What happens to ships and ports.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sea {
    NewShip,
    /// Everything is on board; it waits for orders.
    Expedition,
    /// Land lies ahead.
    Coast,
    /// It is where it began to sail around an island.
    Around,
    /// A port can stand here; the second one: that was known before.
    SpaceFound,
    SpaceSeen,
    /// Somebody else was faster.
    SpaceLost,
    /// The new port is gone before everything was unloaded.
    SiteLost,
    /// Where the player sent it.
    Arrived,
    GoalGone,
    NoWay,
    /// Something is in the way between the ports.
    FleetSplit,
    /// For a new port's dock.
    WaterwayGone,
}

impl News {
    /// Would only repeat it.
    fn like(&self, other: &News) -> bool {
        match (self, other) {
            (News::Resource(a, _), News::Resource(b, _)) => a == b,
            _ => self == other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub news: News,
    pub at: Option<Pt>,
    pub time: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    /// Soldiers.
    pub killed: u32,
    pub lost: u32,
    /// Military ones lost and beaten, then others lost and beaten.
    pub houses: [u32; 4],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Player {
    /// Nobody plays the empty ones.
    pub plays: bool,
    pub tribe: u16,
    /// The starting condition of the tribe.
    pub start: u16,
    /// What a scenario calls it, otherwise empty.
    pub name: String,
    /// The map's place for this player.
    pub home: Option<Pt>,
    /// 0: alone.
    pub team: u8,
    /// Whom it does not attack although they are no friends.
    pub peace: Vec<u8>,
    /// Which workers it may make, which buildings it may build.
    pub workers: Vec<bool>,
    pub buildings: Vec<bool>,
    /// The three below as plain lists, in savegames of older versions. Else empty.
    influence: Vec<u32>,
    seers: Vec<u16>,
    seen: Vec<u32>,
    /// By node: how strong its soldiers' houses are there.
    strength: Pieces<u32>,
    /// By node: how many see it, and when it was last seen (0: never).
    eyes: Pieces<u16>,
    known: Pieces<u32>,
    pub messages: Vec<Message>,
    /// Names for warehouses that are not in use yet, as positions.
    names: Vec<u16>,
    pub counts: Counts,
    /// By ware, since the beginning.
    pub produced: Vec<u32>,
    pub consumed: Vec<u32>,
    pub gave_up: bool,
    /// The whole map lies open.
    pub sees_all: bool,
    /// Nobody finds it in the statistics.
    pub hidden: bool,
    /// Nodes that a script shows it, sorted.
    revealed: Vec<u32>,
    /// Where its ships found room for a port.
    pub spaces: Vec<Pt>,
    /// Names for ships that are not in use yet, as positions, and how many
    /// ships there were.
    ship_names: Vec<u16>,
    ships: u32,
}

impl Player {
    /// After an old savegame was read.
    pub(crate) fn into_pieces(&mut self) {
        self.strength = Pieces::of(&std::mem::take(&mut self.influence));
        self.eyes = Pieces::of(&std::mem::take(&mut self.seers));
        self.known = Pieces::of(&std::mem::take(&mut self.seen));
    }

    /// As older versions had it.
    #[cfg(test)]
    pub(crate) fn as_lists(&mut self, nodes: usize) {
        self.influence = (0..nodes).map(|i| self.strength.get(i)).collect();
        self.seers = (0..nodes).map(|i| self.eyes.get(i)).collect();
        self.seen = (0..nodes).map(|i| self.known.get(i)).collect();
    }
}

impl State {
    pub(crate) fn new_player(&mut self, tribe: u16, start: u16, team: u8) -> Player {
        let nodes = self.ground.size.count();
        Player {
            plays: true,
            tribe,
            start,
            team,
            workers: vec![true; self.data.workers.len()],
            buildings: vec![true; self.data.buildings.len()],
            strength: Pieces::new(nodes),
            eyes: Pieces::new(nodes),
            known: Pieces::new(nodes),
            produced: vec![0; self.data.wares.len()],
            consumed: vec![0; self.data.wares.len()],
            names: (0..self.data.tribes[usize::from(tribe)].warehouse_names.len() as u16).collect(),
            ship_names: (0..self.data.ships[self.data.tribes[usize::from(tribe)].ship.index()].names.len() as u16).collect(),
            ..Default::default()
        }
    }

    pub fn hostile(&self, a: u8, b: u8) -> bool {
        let (Some(p), Some(q)) = (self.players.get(usize::from(a)), self.players.get(usize::from(b))) else { return false };
        a != b && !self.peaceful && !self.truce && p.plays && q.plays && (p.team == 0 || p.team != q.team) && !p.peace.contains(&b)
    }

    /// Nobody attacks anybody in this match, and nobody can change that.
    pub fn forbid_war(&mut self) {
        self.peaceful = true;
    }

    /// Without any warehouse.
    pub fn defeated(&self, player: u8) -> bool {
        self.economies(player).all(|(_, e)| e.warehouses.is_empty())
    }

    /// Everybody by player, also those who wait in a warehouse: workers and
    /// carriers, then soldiers.
    pub fn people(&self) -> Vec<[u32; 2]> {
        let mut all = vec![[0; 2]; self.players.len()];
        for (id, t) in self.things() {
            let here = &mut all[usize::from(t.owner)];
            if let Some(w) = self.as_worker(id) {
                here[usize::from(w.soldier.is_some())] += 1;
            } else if let Some(h) = self.as_building(id).and_then(|b| b.warehouse()) {
                // (who is somebody is counted on their own)
                let own = |w: usize| h.inside.iter().filter(|i| self.as_worker(**i).is_some_and(|x| x.kind.index() == w)).count() as u32;
                for (kind, n) in h.stocks(Class::Workers) {
                    let soldier = self.data.workers[kind].soldier.is_some();
                    let known = if soldier { h.soldiers.len() as u32 } else { own(kind) };
                    here[usize::from(soldier)] += n.saturating_sub(known);
                }
            }
        }
        all
    }

    pub(crate) fn pick_house_name(&mut self, owner: u8) -> (u16, u16) {
        let all = self.tribe(owner).warehouse_names.len() as u16;
        if all == 0 {
            return (0, 0);
        }
        let left = self.players[usize::from(owner)].names.len() as u32;
        if left == 0 {
            // (used up: they come again with a number)
            let n = self.rand(u32::from(all)) as u16;
            return (n, 2 + self.rand(98) as u16);
        }
        let i = self.rand(left) as usize;
        (self.players[usize::from(owner)].names.swap_remove(i), 0)
    }

    pub(crate) fn pick_ship_name(&mut self, owner: u8) -> String {
        let kind = self.tribe(owner).ship;
        let me = &mut self.players[usize::from(owner)];
        me.ships += 1;
        let (left, n) = (me.ship_names.len() as u32, me.ships);
        if left == 0 {
            return format!("Ship {n}");
        }
        let i = self.rand(left) as usize;
        let name = self.players[usize::from(owner)].ship_names.swap_remove(i);
        self.data.ships[kind.index()].names.get(usize::from(name)).cloned().unwrap_or_default()
    }

    /// A port stands there now: whoever wanted to go there goes to its dock.
    pub(crate) fn forget_space(&mut self, owner: u8, at: Pt, dock: Id) {
        self.players[usize::from(owner)].spaces.retain(|p| *p != at);
        let there = Some(Goal::Space(at));
        let ships: Vec<Id> = self.things.iter().filter(|(id, t)| t.owner == owner && self.as_ship(*id).is_some_and(|s| s.goal == there)).map(|t| t.0).collect();
        for s in ships {
            self.set_goal(s, Some(Goal::Dock(dock)));
        }
    }

    pub(crate) fn produced(&mut self, owner: u8, ware: WareId) {
        if let Some(n) = self.players[usize::from(owner)].produced.get_mut(ware.index()) {
            *n += 1;
        }
    }

    pub(crate) fn consumed(&mut self, owner: u8, ware: WareId) {
        if let Some(n) = self.players[usize::from(owner)].consumed.get_mut(ware.index()) {
            *n += 1;
        }
    }

    pub(crate) fn every_step(&mut self) {
        if self.time.is_multiple_of(crate::diary::PAUSE) && self.script.is_some() {
            self.count_points();
        }
    }

    // ------------------------------------------------------------ messages

    pub(crate) fn tell(&mut self, owner: u8, news: News, at: Option<Pt>) {
        if owner == 0 {
            return;
        }
        let message = Message { news, at, time: self.time };
        let all = &mut self.players[usize::from(owner)].messages;
        if all.len() >= KEPT {
            all.drain(..KEPT / 4);
        }
        all.push(message.clone());
        self.note(Note::Message { player: owner, message });
    }

    /// Not again so soon and so near. `true`: it was told.
    pub(crate) fn tell_once(&mut self, owner: u8, news: News, at: Pt, timeout: u32, radius: u32) -> bool {
        let old = self.players[usize::from(owner)].messages.iter().rev().take_while(|m| self.time < m.time + timeout);
        let known = old.into_iter().any(|m| m.news.like(&news) && m.at.is_some_and(|p| self.ground.distance(p, at) <= radius));
        if !known {
            self.tell(owner, news, Some(at));
        }
        !known
    }

    // ------------------------------------------------------------ sight

    pub(crate) fn see(&mut self, owner: u8, p: Pt, radius: u32) {
        if owner == 0 {
            return;
        }
        for q in self.ground.region(p, radius) {
            let i = self.ground.size.index(q);
            *self.players[usize::from(owner)].eyes.at(i) += 1;
        }
    }

    pub(crate) fn unsee(&mut self, owner: u8, p: Pt, radius: u32) {
        if owner == 0 {
            return;
        }
        // (0 stands for never)
        let now = self.time.max(1);
        for q in self.ground.region(p, radius) {
            let i = self.ground.size.index(q);
            let player = &mut self.players[usize::from(owner)];
            *player.eyes.at(i) -= 1;
            if player.eyes.get(i) == 0 {
                player.known.set(i, now);
            }
        }
    }

    /// A script shows a node or hides it again; `forget`: as if it had never
    /// been seen.
    pub(crate) fn reveal_field(&mut self, player: u8, p: Pt, on: bool, forget: bool) {
        let i = self.ground.size.index(p);
        let now = self.time.max(1);
        let q = &mut self.players[usize::from(player)];
        match (q.revealed.binary_search(&(i as u32)), on) {
            (Err(at), true) => {
                q.revealed.insert(at, i as u32);
                *q.eyes.at(i) += 1;
            }
            (Ok(at), false) => {
                q.revealed.remove(at);
                *q.eyes.at(i) -= 1;
                if q.eyes.get(i) == 0 {
                    q.known.set(i, now);
                }
            }
            _ => {}
        }
        if forget && !on && q.eyes.get(i) == 0 {
            q.known.set(i, 0);
        }
    }

    /// Itself and its team.
    fn friends(&self, player: u8) -> impl Iterator<Item = &Player> {
        let me = &self.players[usize::from(player)];
        // (this is asked for every node: whoever has no team does not look at all the others)
        let others = if me.team == 0 { &[][..] } else { &self.players[..] };
        let team = others.iter().filter(move |p| p.plays && p.team == me.team && !std::ptr::eq(*p, me));
        std::iter::once(me).filter(|p| p.plays).chain(team)
    }

    /// Somebody looks there now.
    pub fn sees(&self, player: u8, p: Pt) -> bool {
        let i = self.ground.size.index(p);
        self.players[usize::from(player)].sees_all || self.friends(player).any(|q| q.eyes.get(i) > 0)
    }

    pub fn explored(&self, player: u8, p: Pt) -> bool {
        let i = self.ground.size.index(p);
        self.players[usize::from(player)].sees_all || self.friends(player).any(|q| q.eyes.get(i) > 0 || q.known.get(i) > 0)
    }

    pub fn last_seen(&self, player: u8, p: Pt) -> u32 {
        let i = self.ground.size.index(p);
        self.friends(player).map(|q| q.known.get(i)).max().unwrap_or(0)
    }

    // ------------------------------------------------------------ land

    pub fn influence_of(&self, player: u8, p: Pt) -> u32 {
        self.players[usize::from(player)].strength.get(self.ground.size.index(p))
    }

    /// The player's own nodes where a house of soldiers is or was near, in order. Only land that
    /// somebody got without one (at the start, from a script) can be missing.
    pub fn land_of(&self, player: u8) -> impl Iterator<Item = Pt> + '_ {
        let all = self.players[usize::from(player)].strength.places().map(|i| self.ground.size.point(i));
        all.filter(move |p| self.ground[*p].owner == player)
    }

    /// All flags and buildings of the player, in the order of [`State::things`], without a look
    /// at what belongs to others: every flag is in an economy, and every building is at a flag.
    pub fn flags_and_buildings(&self, player: u8) -> Vec<(Id, &Thing)> {
        let mut all = Vec::new();
        for (_, e) in self.economies(player).filter(|(_, e)| e.class == Class::Wares) {
            for &id in &e.flags {
                let Some(flag) = self.as_flag(id) else { continue };
                all.push(id);
                let house = self.ground[self.ground.next(flag.at, Dir::NW)].standing;
                all.extend(house.filter(|s| s.kind == Kind::Building && self.as_building(s.id).is_some_and(|b| self.ground.next(b.at, Dir::SE) == flag.at)).map(|s| s.id));
            }
        }
        all.sort_unstable_by_key(|id| id.slot());
        all.into_iter().filter_map(|id| Some((id, self.thing(id)?))).filter(|(_, t)| t.owner == player).collect()
    }

    /// New land for the owner of a house: what belongs to nobody, or to
    /// somebody without any soldiers near.
    pub(crate) fn conquer(&mut self, owner: u8, at: Pt, radius: u32) {
        for p in self.ground.region(at, radius) {
            let i = self.ground.size.index(p);
            *self.players[usize::from(owner)].strength.at(i) += self.ground.influence(p, at, radius);
            let old = self.ground[p].owner;
            if old == 0 || self.players[usize::from(old)].strength.get(i) == 0 {
                self.ground[p].owner = owner;
            }
        }
        self.land_changed(owner, at, radius);
    }

    /// The house is gone. `winner` gets the land before all others.
    pub(crate) fn unconquer(&mut self, owner: u8, at: Pt, radius: u32, winner: Option<u8>) {
        for p in self.ground.region(at, radius) {
            let i = self.ground.size.index(p);
            let by = self.ground.influence(p, at, radius);
            let mine = self.players[usize::from(owner)].strength.at(i);
            *mine = mine.saturating_sub(by);
            if *mine > 0 || self.ground[p].owner != owner {
                continue;
            }
            let there = |q: u8| self.players[usize::from(q)].strength.get(i);
            let new = match winner.filter(|w| there(*w) > 0) {
                Some(w) => w,
                None => {
                    let (mut best, mut most) = (owner, 0);
                    for q in 1..self.players.len() as u8 {
                        let n = there(q);
                        if n > most {
                            (best, most) = (q, n);
                        } else if n > 0 && n == most {
                            // (they do not agree: it stays as it is)
                            best = owner;
                        }
                    }
                    best
                }
            };
            self.ground[p].owner = new;
        }
        self.land_changed(owner, at, radius);
    }

    /// Without any house.
    pub(crate) fn conquer_alone(&mut self, owner: u8, at: Pt, radius: u32) {
        for p in self.ground.region(at, radius) {
            self.ground[p].owner = owner;
        }
        self.ground.recalc(at, radius + 2);
        self.note(Note::Land { at, radius: radius + 2 });
    }

    pub(crate) fn land_changed(&mut self, by: u8, at: Pt, radius: u32) {
        let radius = radius + 2;
        self.ground.recalc(at, radius);
        self.note(Note::Land { at, radius });
        // what stands on the land of others burns
        let mut burn: Vec<Id> = Vec::new();
        for p in self.ground.region(at, radius) {
            let Some((id, kind)) = self.standing(p) else { continue };
            if matches!(kind, Kind::Nature | Kind::Dock) || self.ground.inside(p, self.owner(id)) || burn.contains(&id) {
                continue;
            }
            burn.push(id);
        }
        for id in burn {
            let building = match self.thing(id).map(|t| &t.what) {
                Some(What::Building(_)) => Some(id),
                Some(What::Flag(f)) => f.building,
                _ => None,
            };
            if let Some(b) = building {
                self.building_mut(b).defeated_by = Some(by);
            }
            self.destroy_soon(id);
        }
    }

    // ------------------------------------------------------------ building

    pub fn can_build(&self, player: u8, kind: BuildingId, p: Pt) -> bool {
        let d = &self.data.buildings[kind.index()];
        let me = &self.players[usize::from(player)];
        let tribe = self.tribe(player);
        if d.buildcost.is_none() || !me.buildings[kind.index()] || !tribe.buildings.iter().any(|b| b.0 == kind) {
            return false;
        }
        let useful = (!d.needs_seafaring && !d.needs_waterways) || (d.needs_seafaring && self.seafaring) || (d.needs_waterways && self.longest_waterway >= 2);
        useful && self.has_room(player, kind, p)
    }

    /// Whether the player's land is right for it, whoever may build what.
    pub(crate) fn has_room(&self, player: u8, kind: BuildingId, p: Pt) -> bool {
        let d = &self.data.buildings[kind.index()];
        let door = self.ground.next(p, Dir::SE);
        let inside = |p: Pt| self.ground.inside(p, player);
        if !inside(p) || !inside(door) {
            return false;
        }
        if self.building_size(kind) >= 3 && ![Dir::W, Dir::NW, Dir::NE].iter().all(|d| inside(self.ground.next(p, *d))) {
            return false;
        }
        let mut c = self.ground.caps_for(player, p);
        if let Some(a) = d.built_over {
            if !self.ground[p].standing.is_some_and(|s| self.has_attribute(s.id, a)) {
                return false;
            }
            c = self.ground[p].max_caps;
        }
        let fits = match d.size {
            Some(BuildingSize::Mine) => c & caps::MINE != 0,
            Some(BuildingSize::Port) => c & caps::SIZE == caps::BIG && c & caps::PORT != 0,
            _ => c & caps::SIZE >= self.building_size(kind),
        };
        fits && (self.ground.caps_for(player, door) & caps::FLAG != 0 || self.ground.flag(door).is_some())
    }

    /// From the first one to this one, as they are enhanced.
    pub(crate) fn chain_of(&self, kind: BuildingId) -> Vec<Former> {
        let mut out = vec![Former::Building(kind)];
        let mut at = kind;
        while let Some(before) = self.data.buildings[at.index()].enhanced_from {
            if out.contains(&Former::Building(before)) {
                break;
            }
            out.insert(0, Former::Building(before));
            at = before;
        }
        out
    }

    pub(crate) fn force_flag(&mut self, owner: u8, p: Pt) -> Id {
        if let Some((id, kind)) = self.standing(p) {
            match kind {
                Kind::Flag if self.owner(id) == owner => return id,
                // (a road is split by the new flag)
                Kind::Road | Kind::Waterway if self.owner(id) == owner => {}
                _ => self.remove(id),
            }
        }
        for q in self.ground.region(p, 1) {
            if let Some(f) = self.ground.flag(q) {
                self.destroy_flag_now(f);
            }
        }
        self.conquer_alone(owner, p, 1);
        self.create_flag(owner, p)
    }

    fn destroy_flag_now(&mut self, flag: Id) {
        if let Some(b) = self.flag(flag).building {
            self.remove(b);
        }
        self.remove(flag);
    }

    /// Whatever is in the way: here it is. The last of `former` is the
    /// building itself.
    pub(crate) fn force_building(&mut self, owner: u8, p: Pt, former: Vec<Former>) -> Id {
        self.force(owner, p, former, false)
    }

    /// As a building site, for an expedition.
    pub(crate) fn force_site(&mut self, owner: u8, p: Pt, former: Vec<Former>) -> Id {
        self.force(owner, p, former, true)
    }

    fn force(&mut self, owner: u8, p: Pt, mut former: Vec<Former>, construct: bool) -> Id {
        let kind = former.iter().rev().find_map(|f| if let Former::Building(b) = f { Some(*b) } else { None }).expect("a building");
        let over = self.data.buildings[kind.index()].built_over;
        for (i, q) in self.nodes_of(p, kind).into_iter().enumerate() {
            self.conquer_alone(owner, q, 1);
            let Some((id, _)) = self.standing(q) else { continue };
            if i > 0 || over.is_none_or(|a| !self.has_attribute(id, a)) {
                self.remove(id);
            }
        }
        if let Some(a) = over
            && self.standing(p).is_none()
            && let Some(i) = self.data.immovables.iter().position(|i| i.object.attributes.binary_search(&a).is_ok())
        {
            self.create_immovable(p, ImmovableId(i as u16), 0);
        }
        let door = self.ground.next(p, Dir::SE);
        self.force_flag(owner, door);
        if construct {
            former.pop();
        }
        self.create_building(owner, p, kind, construct, former)
    }

    /// A scout goes to the flag, if one is at home.
    pub(crate) fn send_scout(&mut self, player: u8, at: Pt, flag: Id) -> bool {
        let kind = self.tribe(player).scouts_house;
        let mut best: Option<(u32, Id)> = None;
        for (id, t) in self.things.iter() {
            let What::Building(b) = &t.what else { continue };
            if t.owner != player || b.kind != kind || b.site().is_some() {
                continue;
            }
            let ready = b.production().is_some_and(|p| p.complete()) && b.queues.iter().all(|q| q.filled() > 0);
            let far = self.ground.distance(at, b.at);
            if ready && best.is_none_or(|b| far < b.0) {
                best = Some((far, id));
            }
        }
        let Some((_, house)) = best else { return false };
        let Some(scout) = self.production(house).main_worker() else { return false };
        if !self.present(house, scout) || self.production(house).ordered() {
            return false;
        }
        self.order_program(house, "targeted_scouting", flag)
    }
}

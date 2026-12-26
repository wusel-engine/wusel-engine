// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script in the engine's own language can do to a match, beside the scripts of Widelands
//! itself ([`crate::script`]). Players count from 1, as everywhere in these rules. People are no
//! single persons here: whoever is new waits in a warehouse until somebody needs them.

use crate::arena::Id;
use crate::building::{Former, Use};
use crate::ground::{Dir, Pt, caps};
use crate::order::Order;
use crate::script::Ending;
use crate::state::{Class, Event, Note, State};
use std::sync::OnceLock;
use wusel_formats_wl::model::{BuildingId, BuildingSize, Item, ResourceId, WareId, WorkerId};

/// What scripts hear of and nobody else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A building site was set up.
    Placed { player: u8, at: Pt, kind: BuildingId },
    Finished { player: u8, at: Pt, kind: BuildingId },
    /// Burnt or taken down. `by`: 0 if nobody else did it.
    Gone { player: u8, at: Pt, kind: BuildingId, by: u8 },
    /// Soldiers of `player` are in the house that was `from`'s.
    Taken { player: u8, from: u8, at: Pt, kind: BuildingId },
    /// Somebody was made out of a carrier and tools or weapons.
    Made { player: u8, at: Pt, kind: WorkerId },
    /// A soldier fell.
    Died { player: u8, at: Pt, kind: WorkerId, by: u8 },
    /// An enemy stands at the door.
    Attacked { player: u8, at: Pt, by: u8 },
    Found { player: u8, at: Pt, what: ResourceId },
    ShipBuilt { player: u8, ship: Id },
}

/// The nodes by the part of the land one can walk around in, 0: nobody can stand there. Whatever
/// stands in the way may be gone one day: only the terrain counts.
#[derive(Clone, Default)]
pub(crate) struct Parts(OnceLock<Vec<u32>>);

impl State {
    pub(crate) fn note_deed(&mut self, deed: Deed) {
        self.note(Note::Deed(deed));
    }

    /// Still in the match.
    fn takes_part(&self, player: u8) -> bool {
        player > 0 && self.players.get(usize::from(player)).is_some_and(|p| p.plays && !p.gave_up) && !self.is_out(player)
    }

    /// The player has lost, by a script or because nothing is left.
    pub fn is_out(&self, player: u8) -> bool {
        match self.script.as_ref().and_then(|s| s.ending(player)) {
            Some(e) => !e.won,
            None => !self.script_decides && self.defeated(player),
        }
    }

    /// Somebody has won, or it has ended for everybody.
    pub fn is_decided(&self) -> bool {
        let Some(script) = &self.script else { return false };
        let playing = (1u8..).zip(self.players.iter().skip(1)).filter(|p| p.1.plays);
        script.endings.iter().any(|e| e.won) || playing.into_iter().all(|(n, _)| script.ending(n).is_some())
    }

    /// All warehouses, headquarters and ports of a player, the oldest first.
    pub fn warehouses(&self, player: u8) -> Vec<Id> {
        let mut all: Vec<Id> = self.economies(player).filter(|(_, e)| e.class == Class::Wares).flat_map(|(_, e)| e.warehouses.iter().copied()).collect();
        all.sort_unstable();
        all
    }

    /// The warehouse next to a place, or the oldest one.
    fn script_store(&self, player: u8, near: Option<Pt>) -> Option<Id> {
        let all = self.takes_part(player).then(|| self.warehouses(player))?;
        match near {
            Some(p) => all.into_iter().min_by_key(|&id| (self.ground.distance(self.building(id).at, p), id)),
            None => all.first().copied(),
        }
    }

    // ------------------------------------------------------------ wares and people

    /// Answers how many found room.
    pub fn script_give(&mut self, player: u8, ware: WareId, amount: u32, near: Option<Pt>) -> u32 {
        let Some(house) = self.script_store(player, near) else { return 0 };
        self.stock_add(house, Item::Ware(ware), amount);
        amount
    }

    /// Out of the warehouses. Answers how many it were.
    pub fn script_take(&mut self, player: u8, ware: WareId, most: u32) -> u32 {
        if !self.takes_part(player) {
            return 0;
        }
        let mut left = most;
        for id in self.warehouses(player) {
            let some = self.warehouse(id).stock(Item::Ware(ware)).min(left);
            self.stock_take(id, Item::Ware(ware), some);
            left -= some;
        }
        most - left
    }

    /// Soldiers have a level from 1 (nothing learned) to 5 (everything).
    pub fn script_people(&mut self, player: u8, kind: WorkerId, level: u8, count: u32, near: Option<Pt>) -> u32 {
        let Some(house) = self.script_store(player, near) else { return 0 };
        (0..count).for_each(|_| self.moves_in(house, kind, level));
        count
    }

    fn moves_in(&mut self, warehouse: Id, kind: WorkerId, level: u8) {
        if self.costs_nothing(kind) {
            return self.stock_add(warehouse, Item::Worker(kind), 1);
        }
        let (owner, at) = (self.owner(warehouse), self.building(warehouse).at);
        let somebody = self.create_worker(owner, kind, at, Some(warehouse));
        if self.as_soldier(somebody).is_some() {
            self.train_to(somebody, self.skills_at(kind, level));
        }
        self.warehouse_takes(warehouse, somebody);
    }

    /// The same share of the most in all four skills.
    fn skills_at(&self, kind: WorkerId, level: u8) -> [u32; 4] {
        let steps = u32::from(level.clamp(1, 5) - 1);
        let most = self.data.workers[kind.index()].soldier.as_deref().map_or([0; 4], |d| [d.health.max_level, d.attack.max_level, d.defense.max_level, d.evade.max_level]);
        most.map(|n| (n * steps + 2) / 4)
    }

    /// One more soldier in a house for them: at once, not on the way. `false`: it is full.
    pub fn script_man(&mut self, house: Id, level: u8) -> bool {
        let owner = self.owner(house);
        let Some(b) = self.as_building(house).filter(|_| self.takes_part(owner)) else { return false };
        let (at, kind) = (b.at, self.tribe(owner).soldier);
        match &b.part {
            Use::Warehouse(_) => {
                self.moves_in(house, kind, level);
                return true;
            }
            Use::Military(m) if (self.stationed_soldiers(house).len() as u32) < m.most => {}
            Use::Training(_, t) if (t.soldiers.len() as u32) < t.most => {}
            _ => return false,
        }
        let soldier = self.create_worker(owner, kind, at, Some(house));
        self.train_to(soldier, self.skills_at(kind, level));
        self.soldier_came(house, soldier);
        true
    }

    /// Everybody of some trades, wherever they are, or only those within some steps of a place.
    pub fn count_people(&self, player: u8, kinds: &[WorkerId], near: Option<(Pt, u32)>) -> u32 {
        if player == 0 || usize::from(player) >= self.players.len() {
            return 0;
        }
        let here = |p: Pt| near.is_none_or(|(at, radius)| self.ground.distance(p, at) <= radius);
        let mut n = 0;
        for id in self.warehouses(player) {
            // (who is somebody is counted on their own, but they are not on the map)
            if here(self.building(id).at) {
                n += kinds.iter().map(|&k| self.warehouse(id).stock(Item::Worker(k))).sum::<u32>();
            }
        }
        let mut wanted = vec![false; self.data.workers.len()];
        kinds.iter().for_each(|k| wanted[k.index()] = true);
        let outside = |id: Id| self.as_worker(id).is_some_and(|w| wanted[w.kind.index()] && w.location.is_some());
        n + self.things().filter(|(id, t)| t.owner == player && outside(*id) && here(self.bob(*id).at)).count() as u32
    }

    /// Wares in the warehouses, all or those within some steps of a place.
    pub fn count_wares(&self, player: u8, wares: &[WareId], near: Option<(Pt, u32)>) -> u32 {
        if player == 0 || usize::from(player) >= self.players.len() {
            return 0;
        }
        let here = |id: &Id| near.is_none_or(|(at, radius)| self.ground.distance(self.building(*id).at, at) <= radius);
        let all = self.warehouses(player).into_iter().filter(here);
        all.flat_map(|id| wares.iter().map(move |&w| self.warehouse(id).stock(Item::Ware(w)))).sum()
    }

    /// Everything on the map and in houses.
    pub fn count_things(&self) -> usize {
        self.things.len()
    }

    // ------------------------------------------------------------ buildings

    fn holds_land(&self, kind: BuildingId) -> bool {
        self.data.buildings[kind.index()].conquers() > 0
    }

    /// Room on land that belongs to nobody.
    fn has_room_on_free_land(&self, kind: BuildingId, p: Pt) -> bool {
        let door = self.ground.next(p, Dir::SE);
        let size = self.data.buildings[kind.index()].size;
        !matches!(size, Some(BuildingSize::Mine | BuildingSize::Port))
            && self.ground.region(p, 2).all(|q| self.ground[q].owner == 0)
            && self.ground[p].caps & caps::SIZE >= self.building_size(kind).max(1)
            && self.ground[door].caps & caps::FLAG != 0
    }

    /// Puts a building up at the nearest place, at most `ring` steps away: on the player's own
    /// land; one that holds land also where there is no owner. `finished`: it stands there at once,
    /// and one that holds land has a soldier inside.
    pub fn script_building(&mut self, player: u8, kind: BuildingId, at: Pt, ring: u32, finished: bool) -> Option<Id> {
        if !self.takes_part(player) || !self.tribe(player).buildings.iter().any(|b| b.0 == kind) {
            return None;
        }
        // (some are only made out of others)
        let chain = self.chain_of(kind);
        let first = chain.iter().find_map(|f| if let Former::Building(b) = f { Some(*b) } else { None }).unwrap_or(kind);
        let begins_as = if finished { kind } else { first };
        if !finished && self.data.buildings[first.index()].buildcost.is_none() {
            return None;
        }
        let free = finished && self.holds_land(kind);
        let p = self.ground.region(at, ring).find(|&p| self.has_room(player, begins_as, p) || free && self.has_room_on_free_land(kind, p))?;
        let id = if finished {
            self.force_building(player, p, chain)
        } else {
            let id = self.create_building(player, p, first, true, Vec::new());
            for _ in 1..chain.iter().filter(|f| matches!(f, Former::Building(_))).count() {
                self.enhance_site(id);
            }
            id
        };
        if finished {
            self.note_deed(Deed::Finished { player, at: p, kind });
            if self.building(id).military().is_some() {
                self.script_man(id, 1);
            }
        } else {
            self.note_deed(Deed::Placed { player, at: p, kind });
        }
        Some(id)
    }

    /// What a script knows a house by, from its site to its end: finished, made larger or with a
    /// new owner it is another thing for the rules.
    pub fn first_name(&self, id: Id) -> Id {
        self.as_building(id).and_then(|b| b.first).unwrap_or(id)
    }

    /// What a script knows by this name now, if it still stands.
    pub fn by_first_name(&self, name: Id) -> Id {
        self.now.get(&name).copied().unwrap_or(name)
    }

    pub(crate) fn goes_on_as(&mut self, name: Id, new: Id) {
        self.building_mut(new).first = Some(name);
        self.now.insert(name, new);
    }

    /// As older versions saved it.
    #[cfg(test)]
    pub(crate) fn forget_names(&mut self) {
        let houses: Vec<Id> = self.things().map(|t| t.0).filter(|id| self.as_building(*id).is_some()).collect();
        houses.into_iter().for_each(|id| self.building_mut(id).first = None);
        self.now.clear();
    }

    /// A workshop or a building site stands still, or goes on.
    pub fn script_stop(&mut self, id: Id, on: bool) {
        self.obey(self.owner(id), &Order::Stop { building: id, on });
    }

    pub fn is_stopped(&self, id: Id) -> bool {
        self.as_building(id).is_some_and(|b| b.production().map_or_else(|| b.construction().is_some_and(|s| s.settings.stopped), |p| p.stopped))
    }

    /// It burns down.
    pub fn script_remove_building(&mut self, id: Id) {
        if self.as_building(id).is_some() {
            self.destroy(id);
        }
    }

    /// A house of soldiers and all in it belong to somebody else.
    pub fn script_give_tower(&mut self, id: Id, heir: u8) -> bool {
        let holds = self.as_building(id).and_then(|b| b.military()).is_some_and(|m| m.conquered);
        if !holds || !self.takes_part(heir) {
            return false;
        }
        let owner = self.owner(id);
        if owner == heir {
            return true;
        }
        let soldiers = self.stationed_soldiers(id);
        // (somebody of them fights)
        if soldiers.iter().any(|s| self.soldier(*s).battle.is_some()) {
            return false;
        }
        let of = |s: &Id| (self.worker(*s).kind, self.soldier(*s).levels.map(u32::from));
        let learned: Vec<(WorkerId, [u32; 4])> = soldiers.iter().map(of).collect();
        soldiers.into_iter().for_each(|s| self.remove(s));
        let b = self.building(id);
        let (at, kind, former) = (b.at, b.kind, b.former.clone());
        let name = self.first_name(id);
        // (the land goes to the heir, but nobody was beaten)
        let counts = [owner, heir].map(|p| self.players[usize::from(p)].counts.clone());
        self.building_mut(id).defeated_by = Some(heir);
        self.remove(id);
        for (p, counts) in [owner, heir].into_iter().zip(counts) {
            self.players[usize::from(p)].counts = counts;
        }
        let new = self.force_building(heir, at, former);
        self.goes_on_as(name, new);
        if learned.is_empty() {
            self.script_man(new, 1);
        }
        let own = self.tribe(heir).soldier;
        let most = self.skills_at(own, 5);
        for (kind, levels) in learned {
            // (another tribe's soldiers learn as much as there is to learn)
            let old = self.skills_at(kind, 5);
            let levels = std::array::from_fn(|i| if old[i] == 0 { 0 } else { levels[i] * most[i] / old[i] });
            let s = self.create_worker(heir, own, at, Some(new));
            self.train_to(s, levels);
            self.soldier_came(new, s);
        }
        self.note_deed(Deed::Taken { player: heir, from: owner, at, kind });
        true
    }

    // ------------------------------------------------------------ rules

    /// Nobody can attack anybody from now on, or as usual again.
    pub fn script_peace(&mut self, on: bool) {
        self.truce = on;
    }

    /// Two players cannot attack each other from now on, or can again.
    pub fn script_treaty(&mut self, a: u8, b: u8, on: bool) {
        if a == b || !self.takes_part(a) || !self.takes_part(b) {
            return;
        }
        for (p, q) in [(a, b), (b, a)] {
            let peace = &mut self.players[usize::from(p)].peace;
            peace.retain(|x| *x != q);
            if on {
                peace.push(q);
                peace.sort_unstable();
            }
        }
    }

    /// These players win and lose together: `b` and all friends come to `a`.
    pub fn script_allies(&mut self, a: u8, b: u8) {
        let last = self.players.len();
        if a == b || a == 0 || b == 0 || usize::from(a.max(b)) >= last {
            return;
        }
        if self.players[usize::from(a)].team == 0 {
            let free = (1..=u8::MAX).find(|t| self.players.iter().all(|p| p.team != *t));
            self.players[usize::from(a)].team = free.unwrap_or(u8::MAX);
        }
        let (new, old) = (self.players[usize::from(a)].team, self.players[usize::from(b)].team);
        self.players[usize::from(b)].team = new;
        if old != 0 {
            self.players.iter_mut().filter(|p| p.team == old).for_each(|p| p.team = new);
        }
    }

    /// The same team.
    pub fn is_friend(&self, a: u8, b: u8) -> bool {
        let team = |p: u8| self.players.get(usize::from(p)).map_or(0, |p| p.team);
        a == b || team(a) != 0 && team(a) == team(b)
    }

    /// Shows a part of the map for so many milliseconds.
    pub fn script_reveal(&mut self, player: u8, at: Pt, radius: u32, time: Option<u32>) {
        if player == 0 || usize::from(player) >= self.players.len() {
            return;
        }
        for p in self.circle(at, radius) {
            self.see(player, p, 0);
        }
        if let Some(time) = time {
            self.schedule(time, Event::Unsee { player, at, radius });
        }
        self.note(Note::Land { at, radius: 0 });
    }

    pub(crate) fn no_longer_shown(&mut self, player: u8, at: Pt, radius: u32) {
        for p in self.circle(at, radius) {
            self.unsee(player, p, 0);
        }
        self.note(Note::Land { at, radius: 0 });
    }

    /// Every place that is so near, once: a large circle would meet itself on the other side.
    pub fn circle(&self, at: Pt, radius: u32) -> Vec<Pt> {
        let size = self.ground.size;
        if radius * 2 < u32::from(size.w.min(size.h)) {
            self.ground.region(at, radius).collect()
        } else {
            size.points().filter(|&p| size.distance(p, at) <= radius).collect()
        }
    }

    /// The win condition decides nothing any more, or as usual again.
    pub fn set_usual_end(&mut self, on: bool) {
        self.script_decides = !on;
    }

    /// The first time counts, as with the win conditions.
    fn ends(&mut self, player: u8, won: bool) {
        let time = self.time;
        let script = self.script_mut();
        if script.ending(player).is_none() {
            script.endings.push(Ending { player, won, time, about: String::new() });
        }
    }

    /// The player is out, whatever they have.
    pub fn script_lose(&mut self, player: u8) {
        if self.takes_part(player) {
            self.ends(player, false);
        }
    }

    /// These players have won and all others lost.
    pub fn decide(&mut self, winners: &[u8]) {
        for p in 1..self.players.len() as u8 {
            if self.players[usize::from(p)].plays {
                self.ends(p, winners.contains(&p));
            }
        }
    }

    /// Nobody forbids these from now on, or everybody does.
    pub fn script_forbid(&mut self, player: u8, buildings: &[BuildingId], on: bool) {
        let Some(own) = self.players.get_mut(usize::from(player)) else { return };
        for b in buildings {
            if let Some(may) = own.buildings.get_mut(b.index()) {
                *may = !on;
            }
        }
    }

    /// Nobody becomes a soldier from now on, or as usual again. Those who are there stay.
    pub fn script_forbid_soldiers(&mut self, player: u8, on: bool) {
        if !self.takes_part(player) {
            return;
        }
        let kind = self.tribe(player).soldier;
        self.players[usize::from(player)].workers[kind.index()] = !on;
        // (what was ordered before)
        for id in self.warehouses(player) {
            if on && self.planned(id, kind) > 0 {
                self.plan_workers(id, kind, 0);
            }
        }
    }

    // ------------------------------------------------------------ the land

    /// Whether people could walk from one place to the other if nothing stood between them.
    pub fn connects(&self, from: Pt, to: Pt) -> bool {
        let parts = self.parts.0.get_or_init(|| self.parts_of_the_land());
        let part = |p: Pt| if self.ground.size.contains(p) { parts[self.ground.size.index(p)] } else { 0 };
        part(from) != 0 && part(from) == part(to)
    }

    /// The terrain has changed.
    pub(crate) fn forget_parts(&mut self) {
        self.parts = Parts::default();
    }

    fn parts_of_the_land(&self) -> Vec<u32> {
        let size = self.ground.size;
        let walks = |p: Pt| self.ground[p].max_caps & caps::WALK != 0;
        let mut parts = vec![0; size.count()];
        let (mut last, mut open) = (0, Vec::new());
        for start in size.points() {
            if parts[size.index(start)] != 0 || !walks(start) {
                continue;
            }
            last += 1;
            parts[size.index(start)] = last;
            open.push(start);
            while let Some(p) = open.pop() {
                for q in size.neighbours(p) {
                    if parts[size.index(q)] == 0 && walks(q) {
                        parts[size.index(q)] = last;
                        open.push(q);
                    }
                }
            }
        }
        parts
    }
}

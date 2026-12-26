// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What stands and walks on the map: buildings with their stores and people,
//! flags, roads, workers, trees.

use super::{Function, Result, class, int, list, names, object, one, table, wrong};
use crate::arena::Id;
use crate::bob::Job;
use crate::building::Use;
use crate::economy::{Policy, Priority};
use crate::ground::Dir;
use crate::soldier::Preference;
use crate::state::{Class, State, What};
use wusel_formats_wl::model::{BuildingKind, Item, WorkerId, WorkerKind};
use wusel_formats_wl::program::Skill;
use wusel_lua::{Args, Lua, Object, Value};

pub(super) const METHODS: &[(&str, Function)] = &[
    ("MapObject.remove", |s, _, a| {
        let id = s.thing_of(a.get(0))?;
        s.remove(id);
        Ok(Vec::new())
    }),
    ("MapObject.destroy", |s, _, a| {
        let id = s.thing_of(a.get(0))?;
        s.destroy(id);
        Ok(Vec::new())
    }),
    ("MapObject.has_attribute", |s, _, a| {
        let id = s.thing_of(a.get(0))?;
        let attribute = s.data.attribute(&a.text(1)?.to_string());
        one(attribute.is_some_and(|x| s.has_attribute(id, x)))
    }),
    ("MapObject.has_caps", |s, _, a| {
        let id = s.thing_of(a.get(0))?;
        let swims = s.as_bob(id).is_some() && s.moves_on(id) & crate::ground::caps::SWIM != 0;
        one(match &*a.text(1)?.to_string() {
            "swims" => swims,
            "walks" => !swims,
            other => return wrong(format!("Unknown caps queried: {other}!")),
        })
    }),
    ("MapObject.evict", |s, _, a| {
        let id = s.worker_of(a.get(0))?;
        s.evict(id);
        Ok(Vec::new())
    }),
    ("MapObject.get_distance", |s, _, a| {
        let (from, to) = (s.thing_of(a.get(0))?, s.thing_of(a.get(1))?);
        if s.as_flag(from).is_none() || s.as_flag(to).is_none() {
            return wrong("two flags were expected");
        }
        if s.economy_of(from, Class::Workers) != s.economy_of(to, Class::Workers) {
            return Ok(Vec::new());
        }
        match s.find_route(from, to, Class::Workers) {
            Some(r) => one(int(r.cost)),
            None => wrong("no way between two flags of one economy"),
        }
    }),
    ("MapObject.send_geologist", |s, _, a| {
        let id = s.thing_of(a.get(0))?;
        if s.as_flag(id).is_some() {
            s.call_geologist(id);
        }
        Ok(Vec::new())
    }),
    ("MapObject.dismantle", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        if s.may_dismantle(id) {
            s.replace(s.owner(id), id, None, a.get(1).truthy());
        }
        Ok(Vec::new())
    }),
    ("MapObject.enhance", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        if let Some(e) = &s.data.buildings[s.building(id).kind.index()].enhancement {
            let into = e.building;
            s.enhance(s.owner(id), id, into, a.get(1).truthy());
        }
        Ok(Vec::new())
    }),
    ("MapObject.toggle_start_stop", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        if let Some(on) = s.building(id).production().map(|p| !p.stopped) {
            s.stop_site(id, on);
        }
        Ok(Vec::new())
    }),
    ("MapObject.set_inputs", |s, lua, a| {
        let id = s.house_of(a.get(0))?;
        for (item, n) in s.counted_items(lua, a)? {
            let Some(q) = s.building(id).queue(item) else { return wrong(format!("<{}> can't be stored in this building: {}!", s.data.item_name(item), s.name_of(id))) };
            let size = s.building(id).queues[q].size;
            if n > size {
                return wrong(format!("Not enough space for {n} inputs, only for {size}"));
            }
            s.fill_queue(id, q, n);
        }
        Ok(Vec::new())
    }),
    ("MapObject.get_inputs", |s, lua, a| {
        let id = s.house_of(a.get(0))?;
        let count = |s: &State, item: Item| s.building(id).queue(item).map_or(0, |q| s.building(id).queues[q].filled());
        let all: Vec<Item> = s.building(id).queues.iter().map(|q| q.item).collect();
        s.asked(lua, a, all, count)
    }),
    ("MapObject.set_wares", |s, lua, a| {
        let id = s.thing_of(a.get(0))?;
        let wanted = s.counted_items(lua, a)?;
        if s.as_flag(id).is_some() {
            return s.set_flag_wares(id, wanted);
        }
        s.stock_of(id)?;
        for (item, n) in wanted {
            s.set_stock(id, item, n);
        }
        Ok(Vec::new())
    }),
    ("MapObject.get_wares", |s, lua, a| {
        let id = s.thing_of(a.get(0))?;
        if s.as_flag(id).is_some() {
            let kinds: Vec<Item> = s.flag(id).wares.iter().map(|w| Item::Ware(s.ware(w.ware).kind)).collect();
            let mut all = kinds.clone();
            all.sort();
            all.dedup();
            return s.asked(lua, a, all, |_, item| kinds.iter().filter(|k| **k == item).count() as u32);
        }
        if let Some(ship) = s.as_ship(id) {
            return s.loads_asked(lua, a, &ship.loads, Class::Wares);
        }
        if let Some(d) = s.as_dock(id) {
            return s.loads_asked(lua, a, &d.waiting, Class::Wares);
        }
        s.stock_of(id)?;
        let all = s.tribe(s.owner(id)).wares.iter().flatten().map(|w| Item::Ware(w.ware)).collect();
        s.asked(lua, a, all, |s, item| s.warehouse(id).stock(item))
    }),
    ("MapObject.set_workers", |s, lua, a| s.set_people(lua, a)),
    ("MapObject.get_workers", |s, lua, a| {
        let id = s.thing_of(a.get(0))?;
        if s.is_warehouse(id) {
            let all = s.tribe(s.owner(id)).workers.iter().flatten().map(|w| Item::Worker(w.worker)).collect();
            return s.asked(lua, a, all, |s, item| s.warehouse(id).stock(item));
        }
        if let Some(ship) = s.as_ship(id) {
            return s.loads_asked(lua, a, &ship.loads, Class::Workers);
        }
        if let Some(d) = s.as_dock(id) {
            return s.loads_asked(lua, a, &d.waiting, Class::Workers);
        }
        let all: Vec<Item> = s.places_for(id).into_iter().map(|w| Item::Worker(w.0)).collect();
        let here: Vec<Item> = s.base(id).into_iter().flat_map(|b| &b.workers).map(|w| Item::Worker(s.worker(*w).kind)).collect();
        s.asked(lua, a, all, |_, item| here.iter().filter(|k| **k == item).count() as u32)
    }),
    ("MapObject.get_soldiers", |s, lua, a| s.count_soldiers(lua, a)),
    ("MapObject.set_soldiers", |s, lua, a| s.set_soldiers(lua, a)),
    ("MapObject.get_priority", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        let item = s.item(&a.text(1)?.to_string())?;
        one(PRIORITIES.iter().find(|p| p.1 == s.building(id).priority(item)).map_or("normal", |p| p.0))
    }),
    ("MapObject.set_priority", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        let how = a.text(2)?;
        let Some(p) = PRIORITIES.iter().find(|p| how.is(p.0)) else { return wrong(format!("Invalid ware priority '{how}'")) };
        if let Item::Ware(w) = s.item(&a.text(1)?.to_string())? {
            s.set_priority(id, w, p.1);
        }
        Ok(Vec::new())
    }),
    ("MapObject.get_desired_fill", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        let item = s.item(&a.text(1)?.to_string())?;
        one(int(s.building(id).queue(item).map_or(0, |q| s.building(id).queues[q].wanted)))
    }),
    ("MapObject.set_desired_fill", |s, _, a| {
        let id = s.house_of(a.get(0))?;
        let item = s.item(&a.text(1)?.to_string())?;
        if let Some(q) = s.building(id).queue(item) {
            s.want_in_queue(id, q, a.integer(2)?.clamp(0, 1000) as u32);
        }
        Ok(Vec::new())
    }),
    ("MapObject.set_warehouse_policies", |s, lua, a| {
        let id = s.house_of(a.get(0))?;
        s.stock_of(id)?;
        let how = a.text(2)?;
        let Some(policy) = POLICIES.iter().find(|p| how.is(p.0)).map(|p| p.1) else { return wrong(format!("<{how}> is no valid warehouse policy!")) };
        for item in s.some_items(lua, id, a.get(1))? {
            let free = matches!(item, Item::Worker(w) if s.data.workers[w.index()].buildcost.as_ref().is_some_and(|c| c.is_empty()));
            if !free {
                s.set_policy(id, item, policy);
            }
        }
        Ok(Vec::new())
    }),
    ("MapObject.get_warehouse_policies", |s, lua, a| {
        let id = s.house_of(a.get(0))?;
        s.stock_of(id)?;
        let name = |s: &State, item| -> Value { POLICIES.iter().find(|p| p.1 == s.warehouse(id).policy(item)).map_or("normal", |p| p.0).into() };
        if a.get(1).text().is_some_and(|t| !t.is("all")) {
            return one(name(s, s.item(&a.text(1)?.to_string())?));
        }
        let all: Vec<(Value, Value)> = s.some_items(lua, id, a.get(1))?.into_iter().map(|i| (s.item_value(i), name(s, i))).collect();
        one(table(lua, all))
    }),
    ("Economy.target_quantity", |s, _, a| {
        let (id, n) = s.economy_item(a)?;
        one(int(s.economy(id).map_or(0, |e| e.targets[n].amount)))
    }),
    ("Economy.set_target_quantity", |s, _, a| {
        let (id, n) = s.economy_item(a)?;
        let amount = a.integer(2)?;
        if amount < 0 {
            return wrong(format!("Target ware quantity needs to be >= 0 but was '{amount}'."));
        }
        s.set_target(id, n, amount.min(i64::from(u32::MAX)) as u32);
        Ok(Vec::new())
    }),
    ("Economy.needs", |s, _, a| {
        let (id, _) = s.economy_item(a)?;
        let item = s.item(&a.text(1)?.to_string())?;
        let flag = if a.get(2).is_nil() { None } else { Some(s.thing_of(a.get(2))?) };
        one(s.needs(id, item, flag))
    }),
];

const PRIORITIES: [(&str, Priority); 5] = [("very_low", Priority::VeryLow), ("low", Priority::Low), ("normal", Priority::Normal), ("high", Priority::High), ("very_high", Priority::VeryHigh)];
const POLICIES: [(&str, Policy); 4] = [("normal", Policy::Normal), ("prefer", Policy::Prefer), ("dontstock", Policy::DontStock), ("remove", Policy::Remove)];
const PREFERENCES: [(&str, Preference); 3] = [("heroes", Preference::Heroes), ("rookies", Preference::Rookies), ("any", Preference::Any)];

impl State {
    pub(super) fn thing_of(&self, v: &Value) -> Result<Id> {
        let Value::Object(o) = v else { return wrong(format!("a thing on the map was expected, not {}", v.kind())) };
        let id = Id::unpacked(o.id);
        if o.class != class::THING || self.things.get(id).is_none() {
            return wrong("Object no longer exists");
        }
        Ok(id)
    }

    pub(super) fn house_of(&self, v: &Value) -> Result<Id> {
        let id = self.thing_of(v)?;
        if self.as_building(id).is_some() { Ok(id) } else { wrong("a building was expected") }
    }

    fn worker_of(&self, v: &Value) -> Result<Id> {
        let id = self.thing_of(v)?;
        if self.as_worker(id).is_some() { Ok(id) } else { wrong("a worker was expected") }
    }

    fn stock_of(&self, id: Id) -> Result<()> {
        if self.is_warehouse(id) { Ok(()) } else { wrong("a warehouse was expected") }
    }

    /// `(name, number)` or a table of them.
    pub(super) fn counted_items(&self, lua: &Lua, a: &Args) -> Result<Vec<(Item, u32)>> {
        let number = |v: &Value| v.integer().filter(|n| *n >= 0).map(|n| n.min(1_000_000) as u32).ok_or_else(|| wusel_lua::Error::new("a number was expected"));
        if a.get(1).text().is_some() {
            return Ok(vec![(self.item(&a.text(1)?.to_string())?, number(a.get(2))?)]);
        }
        let mut all = Vec::new();
        for (k, v) in lua.table(a.table(1)?).iter() {
            all.push((self.item(&wusel_lua::written(&k))?, number(v)?));
        }
        // (the original goes by their numbers)
        all.sort();
        Ok(all)
    }

    /// A number for one name, a table for a list of them or for `all`.
    pub(super) fn asked(&self, lua: &mut Lua, a: &Args, all: Vec<Item>, count: impl Fn(&State, Item) -> u32) -> Result<Vec<Value>> {
        let items = match a.get(1).text() {
            Some(t) if t.is("all") => all,
            Some(t) => return one(int(count(self, self.item(&t.to_string())?))),
            None => names(lua, a.get(1))?.iter().map(|n| self.item(n)).collect::<Result<Vec<_>>>()?,
        };
        let out: Vec<(Value, Value)> = items.into_iter().map(|i| (self.item_value(i), int(count(self, i)))).collect();
        one(table(lua, out))
    }

    fn some_items(&self, lua: &Lua, id: Id, v: &Value) -> Result<Vec<Item>> {
        match v.text() {
            Some(t) if t.is("all") => {
                let t = self.tribe(self.owner(id));
                Ok(t.wares.iter().flatten().map(|w| Item::Ware(w.ware)).chain(t.workers.iter().flatten().map(|w| Item::Worker(w.worker))).collect())
            }
            Some(t) => Ok(vec![self.item(&t.to_string())?]),
            None => names(lua, v)?.iter().map(|n| self.item(n)).collect(),
        }
    }

    fn economy_item(&self, a: &Args) -> Result<(Id, usize)> {
        let id = match a.get(0) {
            Value::Object(o) if o.class == class::ECONOMY => Id::unpacked(o.id),
            _ => return wrong("an economy was expected"),
        };
        let Some(e) = self.economy(id) else { return wrong("this economy is gone") };
        let name = a.text(1)?.to_string();
        let n = match e.class {
            Class::Wares => self.data.ware(&name).map(|w| w.index()),
            Class::Workers => self.data.worker(&name).map(|w| w.index()),
        };
        n.map(|n| (id, n)).ok_or_else(|| wusel_lua::Error::new(format!("There is no ware or worker '{name}'.")))
    }

    fn set_flag_wares(&mut self, flag: Id, wanted: Vec<(Item, u32)>) -> Result<Vec<Value>> {
        let here: Vec<(Id, Item)> = self.flag(flag).wares.iter().map(|w| (w.ware, Item::Ware(self.ware(w.ware).kind))).collect();
        let mut keep: Vec<(Item, u32)> = wanted;
        for (ware, item) in here {
            match keep.iter_mut().find(|k| k.0 == item && k.1 > 0) {
                Some(k) => k.1 -= 1,
                None => self.remove(ware),
            }
        }
        for (item, n) in keep {
            let Item::Ware(kind) = item else { continue };
            for _ in 0..n {
                if !self.flag(flag).free() {
                    return wrong("Flag has no capacity left!");
                }
                let ware = self.create_ware(kind);
                self.flag_add_ware(flag, ware);
            }
        }
        Ok(Vec::new())
    }

    fn set_stock(&mut self, id: Id, item: Item, n: u32) {
        let now = self.warehouse(id).stock(item);
        if n > now {
            self.stock_add(id, item, n - now);
        } else {
            self.stock_take(id, item, now - n);
        }
    }

    /// Who can work there, and how many.
    fn places_for(&self, id: Id) -> Vec<(WorkerId, u32)> {
        if let Some(r) = self.as_road(id) {
            let all = &self.tribe(self.owner(id)).carriers;
            return all.iter().take(if r.busy { 2 } else { 1 }).map(|w| (*w, 1)).collect();
        }
        match self.as_building(id).map(|b| &self.data.buildings[b.kind.index()].kind) {
            Some(BuildingKind::ProductionSite(p) | BuildingKind::TrainingSite(p, _)) => p.working_positions.clone(),
            _ => Vec::new(),
        }
    }

    fn set_people(&mut self, lua: &mut Lua, a: &Args) -> Result<Vec<Value>> {
        let id = self.thing_of(a.get(0))?;
        let wanted = self.counted_items(lua, a)?;
        if self.is_warehouse(id) {
            let owner = self.owner(id);
            let soldier = self.tribe(owner).soldier;
            for (item, n) in wanted {
                if item != Item::Worker(soldier) {
                    self.set_stock(id, item, n);
                    continue;
                }
                // Soldiers are somebody each: new ones know nothing yet.
                let here = self.soldiers_at(id, false);
                for s in here.iter().skip(n as usize) {
                    self.warehouse_forgets(id, *s);
                    self.remove(*s);
                }
                for _ in here.len()..n as usize {
                    let s = self.create_worker(owner, soldier, self.building(id).at, None);
                    self.warehouse_takes(id, s);
                }
            }
            return Ok(Vec::new());
        }
        let places = self.places_for(id);
        let (at, owner) = match (self.as_road(id), self.as_building(id)) {
            (Some(r), _) => (r.points[r.idle], self.owner(id)),
            (_, Some(b)) => (b.at, self.owner(id)),
            _ => return wrong("nobody works here"),
        };
        for (item, n) in wanted {
            let Item::Worker(kind) = item else { return wrong("a worker was expected") };
            if n > 0 && !places.iter().any(|p| p.0 == kind) {
                return wrong(format!("<{}> can't be employed at '{}'!", self.data.item_name(item), self.name_of(id)));
            }
            let here: Vec<Id> = self.base(id).into_iter().flat_map(|b| b.workers.clone()).filter(|w| self.worker(*w).kind == kind).collect();
            for w in here.iter().skip(n as usize) {
                self.remove(*w);
            }
            for _ in here.len()..n as usize {
                if self.as_road(id).is_some() {
                    let Some(slot) = self.tribe(owner).carriers.iter().position(|c| *c == kind) else { continue };
                    if let Some(r) = self.road_mut(id).carriers[slot].request.take() {
                        self.drop_request(r);
                    }
                    let w = self.create_worker(owner, kind, at, Some(id));
                    self.carrier_came(id, slot, w);
                    continue;
                }
                let Some(slot) = self.production(id).positions.iter().position(|p| p.worker.is_none() && p.kind == kind) else {
                    return wrong(format!("No space left for worker '{}' at '{}'", self.data.item_name(item), self.name_of(id)));
                };
                let w = self.create_worker(owner, kind, at, Some(id));
                self.position_filled(id, slot, w);
            }
        }
        Ok(Vec::new())
    }

    // ------------------------------------------------------------ soldiers

    /// Those who belong there, in a warehouse those who are in it.
    pub(crate) fn soldiers_at(&self, id: Id, present: bool) -> Vec<Id> {
        match &self.building(id).part {
            Use::Warehouse(w) => w.soldiers.clone(),
            Use::Training(_, t) if !present => t.soldiers.clone(),
            _ if present => self.present_soldiers(id),
            _ => self.stationed_soldiers(id),
        }
    }

    fn levels(&self, id: Id) -> [u32; 4] {
        let s = self.soldier(id);
        [Skill::Health, Skill::Attack, Skill::Defense, Skill::Evade].map(|k| s.level(k))
    }

    /// `{health, attack, defense, evade}`
    fn levels_from(&self, owner: u8, lua: &Lua, v: &Value) -> Result<[u32; 4]> {
        let Value::Table(t) = v else { return wrong("four levels were expected") };
        let l = lua.table(*t).list();
        if l.len() != 4 {
            return wrong("four levels were expected: health, attack, defense, evade");
        }
        let d = self.data.workers[self.tribe(owner).soldier.index()].soldier.as_deref();
        let most = d.map_or([0; 4], |d| [d.health.max_level, d.attack.max_level, d.defense.max_level, d.evade.max_level]);
        let mut out = [0; 4];
        for (i, v) in l.iter().enumerate() {
            let n = v.integer().unwrap_or(-1);
            if !(0..=i64::from(most[i])).contains(&n) {
                return wrong(format!("level {n} is not possible (at most {})", most[i]));
            }
            out[i] = n as u32;
        }
        Ok(out)
    }

    fn count_soldiers(&mut self, lua: &mut Lua, a: &Args) -> Result<Vec<Value>> {
        let id = self.house_of(a.get(0))?;
        if self.soldier_capacity(id).is_none() {
            return wrong("a building for soldiers was expected");
        }
        if let Value::Table(_) = a.get(1) {
            let wanted = self.levels_from(self.owner(id), lua, a.get(1))?;
            return one(int(self.soldiers_at(id, false).into_iter().filter(|s| self.levels(*s) == wanted).count() as i64));
        }
        let mut all = self.soldiers_at(id, a.get(1).text().is_some_and(|t| t.is("present")));
        let mut counts: Vec<([u32; 4], i64)> = Vec::new();
        all.sort();
        for s in all {
            let l = self.levels(s);
            match counts.iter_mut().find(|c| c.0 == l) {
                Some(c) => c.1 += 1,
                None => counts.push((l, 1)),
            }
        }
        counts.sort();
        let out: Vec<(Value, Value)> = counts.into_iter().map(|(l, n)| (list(lua, l.map(int)), int(n))).collect();
        one(table(lua, out))
    }

    fn set_soldiers(&mut self, lua: &mut Lua, a: &Args) -> Result<Vec<Value>> {
        let id = self.house_of(a.get(0))?;
        let owner = self.owner(id);
        let Some((_, most)) = self.soldier_capacity(id) else { return wrong("a building for soldiers was expected") };
        let mut wanted: Vec<([u32; 4], u32)> = Vec::new();
        let number = |v: &Value| v.integer().unwrap_or(0).clamp(0, 32_767) as u32;
        if a.0.len() > 2 {
            wanted.push((self.levels_from(owner, lua, a.get(1))?, number(a.get(2))));
        } else {
            let all: Vec<(Value, Value)> = lua.table(a.table(1)?).iter().map(|(k, v)| (k, v.clone())).collect();
            for (k, v) in all {
                wanted.push((self.levels_from(owner, lua, &k)?, number(&v)));
            }
            wanted.sort();
        }
        let warehouse = self.is_warehouse(id);
        if !warehouse && wanted.iter().map(|w| w.1).sum::<u32>() > most {
            return wrong(format!("only {most} soldiers fit in there"));
        }
        for s in self.soldiers_at(id, false) {
            let l = self.levels(s);
            match wanted.iter_mut().find(|w| w.0 == l && w.1 > 0) {
                Some(w) => w.1 -= 1,
                None => {
                    if warehouse {
                        self.warehouse_forgets(id, s);
                    }
                    self.remove(s);
                }
            }
        }
        let (kind, at) = (self.tribe(owner).soldier, self.building(id).at);
        for (levels, n) in wanted {
            for _ in 0..n {
                let s = self.create_worker(owner, kind, at, if warehouse { None } else { Some(id) });
                self.train_to(s, levels);
                match warehouse {
                    true => self.warehouse_takes(id, s),
                    false => self.soldier_came(id, s),
                }
            }
        }
        Ok(Vec::new())
    }

    // ------------------------------------------------------------ properties

    /// What the original calls it.
    pub(super) fn type_of(&self, id: Id) -> &'static str {
        match self.things.get(id).map(|t| &t.what) {
            Some(What::Immovable(_)) => "immovable",
            Some(What::Flag(_)) => "flag",
            Some(What::Road(r)) if r.waterway => "waterway",
            Some(What::Road(_)) => "road",
            Some(What::Building(b)) => self.data.buildings[b.kind.index()].kind.type_name(),
            Some(What::Bob(b)) => match &b.job {
                Job::Critter(_) => "critter",
                Job::Ship(_) => "ship",
                Job::Worker(w) => match self.data.workers[w.kind.index()].kind {
                    WorkerKind::Soldier => "soldier",
                    WorkerKind::Carrier => "carrier",
                    WorkerKind::Ferry => "ferry",
                    WorkerKind::Worker => "worker",
                },
            },
            Some(What::Ware(_)) => "ware",
            Some(What::Battle(_)) => "battle",
            Some(What::Dock(_)) => "portdock",
            None => "",
        }
    }

    fn descr(&self, id: Id) -> Value {
        match self.things.get(id).map(|t| &t.what) {
            Some(What::Immovable(i)) => object(class::IMMOVABLE, i.kind.0.into()),
            Some(What::Building(b)) => object(class::BUILDING, b.kind.0.into()),
            Some(What::Bob(b)) => match &b.job {
                Job::Worker(w) => object(class::WORKER, w.kind.0.into()),
                Job::Critter(c) => object(class::CRITTER, c.kind.0.into()),
                Job::Ship(s) => object(class::SHIP, s.kind.0.into()),
            },
            _ => Value::Nil,
        }
    }

    pub(super) fn thing_get(&mut self, lua: &mut Lua, o: Object, name: &str) -> Result<Option<Value>> {
        let id = Id::unpacked(o.id);
        if name == "exists" {
            return Ok(Some(self.things.get(id).is_some().into()));
        }
        let id = self.thing_of(&Value::Object(o))?;
        let thing = |id: Option<Id>| id.map_or(Value::Nil, |id| object(class::THING, id.packed()));
        let economy = |c: Class| self.economy_of(id, c).map_or(Value::Nil, |e| object(class::ECONOMY, e.packed()));
        match name {
            "serial" => return Ok(Some(int(id.number))),
            "__hash" => return Ok(Some(int(o.id as i64))),
            "descr" => {
                // (flags and roads have none in the data; scripts ask for the type)
                let d = self.descr(id);
                if d.is_nil() {
                    let kind = self.type_of(id);
                    return Ok(Some(table(lua, [("type_name".into(), kind.into()), ("name".into(), kind.into())])));
                }
                return Ok(Some(d));
            }
            "owner" => return Ok(Some(if self.owner(id) > 0 { object(class::PLAYER, self.owner(id).into()) } else { Value::Nil })),
            _ => {}
        }
        Ok(Some(match &self.things.get(id).expect("it is there").what {
            What::Bob(b) => match name {
                "field" => self.field(b.at),
                "location" => thing(self.as_worker(id).and_then(|w| w.location)),
                _ if self.as_ship(id).is_some() => return Ok(self.ship_get(id, name)),
                _ => match (self.as_soldier(id), name) {
                    (Some(s), "health_level") => int(s.level(Skill::Health)),
                    (Some(s), "attack_level") => int(s.level(Skill::Attack)),
                    (Some(s), "defense_level") => int(s.level(Skill::Defense)),
                    (Some(s), "evade_level") => int(s.level(Skill::Evade)),
                    (Some(s), "current_health") => int(s.health),
                    _ => return Ok(None),
                },
            },
            What::Immovable(i) if name == "fields" => {
                let f = self.field(i.at);
                list(lua, [f])
            }
            What::Flag(f) => match name {
                "fields" => {
                    let f = self.field(f.at);
                    list(lua, [f])
                }
                "building" => thing(f.building),
                "ware_economy" => economy(Class::Wares),
                "worker_economy" | "debug_worker_economy" => economy(Class::Workers),
                "roads" => {
                    let names = [(Dir::NE, "tr"), (Dir::E, "r"), (Dir::SE, "br"), (Dir::SW, "bl"), (Dir::W, "l"), (Dir::NW, "tl")];
                    let all: Vec<(Value, Value)> = names.into_iter().filter_map(|(d, n)| f.roads[d as usize].map(|r| (n.into(), thing(Some(r))))).collect();
                    table(lua, all)
                }
                _ => return Ok(None),
            },
            What::Road(r) => match name {
                "fields" => {
                    let all: Vec<Value> = r.points.iter().map(|p| self.field(*p)).collect();
                    list(lua, all)
                }
                "length" => int(r.dirs.len() as i64),
                "start_flag" => thing(Some(r.flags[0])),
                "end_flag" => thing(Some(r.flags[1])),
                "road_type" => if r.waterway { "waterway" } else if r.busy { "busy" } else { "normal" }.into(),
                "valid_workers" => {
                    let all: Vec<(Value, Value)> = self.places_for(id).into_iter().map(|w| (self.item_value(Item::Worker(w.0)), int(w.1))).collect();
                    table(lua, all)
                }
                _ => return Ok(None),
            },
            What::Building(b) => return self.house_get(lua, id, name, b.flag),
            What::Dock(_) => return Ok(self.dock_get(id, name)),
            _ => return Ok(None),
        }))
    }

    fn house_get(&self, lua: &mut Lua, id: Id, name: &str, flag: Id) -> Result<Option<Value>> {
        let b = self.building(id);
        let preference = |p: Preference| -> Value { PREFERENCES.iter().find(|x| x.1 == p).map_or("any", |x| x.0).into() };
        Ok(Some(match (name, &b.part) {
            ("fields", _) => {
                let all: Vec<Value> = self.nodes_of(b.at, b.meant()).into_iter().map(|p| self.field(p)).collect();
                list(lua, all)
            }
            ("flag", _) => object(class::THING, flag.packed()),
            ("destruction_blocked", _) => b.blocked.into(),
            ("building", Use::Construction(s) | Use::Dismantling(s)) => self.data.buildings[s.becomes.index()].object.name.as_str().into(),
            ("has_builder", Use::Construction(s) | Use::Dismantling(s)) => s.builder.is_some().into(),
            ("valid_inputs", Use::Production(_) | Use::Training(..)) => {
                let all: Vec<(Value, Value)> = b.queues.iter().map(|q| (self.item_value(q.item), int(q.size))).collect();
                table(lua, all)
            }
            ("valid_workers", Use::Production(_) | Use::Training(..)) => {
                let all: Vec<(Value, Value)> = self.places_for(id).into_iter().map(|w| (self.item_value(Item::Worker(w.0)), int(w.1))).collect();
                table(lua, all)
            }
            ("is_stopped", Use::Production(p) | Use::Training(p, _)) => p.stopped.into(),
            ("productivity", Use::Production(p) | Use::Training(p, _)) => int(p.percent()),
            ("max_soldiers", Use::Military(m)) => int(m.most),
            ("max_soldiers", Use::Training(_, t)) => int(t.most),
            ("capacity", Use::Military(m)) => int(m.capacity),
            ("capacity", Use::Training(_, t)) => int(t.capacity),
            ("soldier_preference", Use::Military(m)) => preference(m.preference),
            ("soldier_preference", Use::Training(_, t)) => preference(t.preference),
            ("soldier_preference", Use::Warehouse(w)) => preference(w.preference),
            ("garrison", Use::Warehouse(w)) => int(w.garrison),
            ("max_garrison", Use::Warehouse(w)) => int(w.most),
            ("warehousename", Use::Warehouse(_)) | ("marketname", Use::Market(_)) => self.warehouse_name(id).into(),
            ("portdock", Use::Warehouse(w)) => w.dock.map_or(Value::Nil, |d| object(class::THING, d.packed())),
            ("expedition_in_progress", Use::Warehouse(w)) => w.dock.is_some_and(|d| self.dock(d).collecting).into(),
            _ => return Ok(None),
        }))
    }

    pub(super) fn thing_set(&mut self, _: &mut Lua, o: Object, name: &str, v: &Value) -> Result<bool> {
        let id = self.thing_of(&Value::Object(o))?;
        if name == "current_health" && self.as_soldier(id).is_some() {
            let n = v.integer().unwrap_or(0);
            if n < 1 || n > i64::from(self.max_health(id)) {
                return wrong(format!("a soldier cannot have {n} hit points"));
            }
            self.soldier_mut(id).health = n as u32;
            return Ok(true);
        }
        if self.as_ship(id).is_some() {
            return Ok(self.ship_set(id, name, v));
        }
        if self.as_building(id).is_none() {
            return Ok(false);
        }
        match name {
            "destruction_blocked" => self.building_mut(id).blocked = v.truthy(),
            "capacity" | "garrison" => self.set_soldier_capacity(id, v.integer().unwrap_or(0).clamp(0, 100_000) as u32),
            "soldier_preference" => {
                let name = wusel_lua::written(v);
                let Some(p) = PREFERENCES.iter().find(|p| p.0 == name) else { return wrong(format!("Invalid soldier preference '{name}'")) };
                self.prefer_soldiers(id, p.1);
            }
            "warehousename" if self.is_warehouse(id) => self.name_warehouse(id, wusel_lua::written(v)),
            "marketname" if self.as_market(id).is_some() => self.name_warehouse(id, wusel_lua::written(v)),
            "has_builder" => {
                let has = self.building(id).site().and_then(|s| s.builder);
                match (has, v.truthy()) {
                    (Some(w), false) => self.remove(w),
                    (None, true) if self.building(id).site().is_some() => {
                        let (owner, at) = (self.owner(id), self.building(id).at);
                        let kind = self.tribe(owner).builder;
                        if let Some(r) = self.site_mut(id).request.take() {
                            self.drop_request(r);
                        }
                        let w = self.create_worker(owner, kind, at, Some(id));
                        self.builder_came(id, w);
                    }
                    _ => {}
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

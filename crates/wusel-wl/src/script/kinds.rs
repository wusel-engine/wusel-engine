// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! What scripts can read about the kinds of things.

use super::{Function, Result, class, int, list, object, one, table, words, wrong};
use crate::state::State;
use wusel_formats_wl::model::{self, BuildingId, BuildingKind, BuildingSize, ImmovableId, ImmovableSize, Item, WareId, WorkerId};
use wusel_lua::{Args, Lua, Object, Value};

pub(super) const METHODS: &[(&str, Function)] = &[
    ("Game.get_building_description", |s, _, a| found(class::BUILDING, s.data.building(&name(a)?).map(|x| x.0), a)),
    ("Game.get_ware_description", |s, _, a| found(class::WARE, s.data.ware(&name(a)?).map(|x| x.0), a)),
    ("Game.get_worker_description", |s, _, a| found(class::WORKER, s.data.worker(&name(a)?).map(|x| x.0), a)),
    ("Game.get_immovable_description", |s, _, a| found(class::IMMOVABLE, s.data.immovable(&name(a)?).map(|x| x.0), a)),
    ("Game.get_terrain_description", |s, _, a| found(class::TERRAIN, s.data.terrain(&name(a)?).map(|x| x.0), a)),
    ("Game.get_resource_description", |s, _, a| found(class::RESOURCE, s.data.resource(&name(a)?).map(|x| x.0), a)),
    ("Game.get_ship_description", |s, _, a| found(class::SHIP, s.data.ship(&name(a)?).map(|x| x.0), a)),
    ("Game.get_tribe_description", |s, _, a| {
        let n = name(a)?;
        found(class::TRIBE, s.data.tribes.iter().position(|t| t.name == n).map(|x| x as u16), a)
    }),
    ("Game.immovable_exists", |s, _, a| one(s.data.immovable(&name(a)?).is_some())),
    ("Game.set_loading_message", |_, _, _| Ok(Vec::new())),
    ("Game.save_campaign_data", |_, _, _| Ok(Vec::new())),
    ("Game.read_campaign_data", |_, _, _| Ok(Vec::new())),
    ("Description.has_attribute", |s, _, a| {
        let o = a.object(0)?;
        let attribute = s.data.attribute(&name(a)?);
        one(s.kind_object(o).zip(attribute).is_some_and(|(k, a)| k.attributes.binary_search(&a).is_ok()))
    }),
    ("Description.has_building", |s, _, a| {
        let (t, n) = (s.tribe_kind(a)?, name(a)?);
        one(s.data.building(&n).is_some_and(|b| t.buildings.iter().any(|x| x.0 == b)))
    }),
    ("Description.has_ware", |s, _, a| {
        let (t, n) = (s.tribe_kind(a)?, name(a)?);
        one(s.data.ware(&n).is_some_and(|w| t.wares.iter().flatten().any(|x| x.ware == w)))
    }),
    ("Description.has_worker", |s, _, a| {
        let (t, n) = (s.tribe_kind(a)?, name(a)?);
        one(s.data.worker(&n).is_some_and(|w| t.workers.iter().flatten().any(|x| x.worker == w)))
    }),
    ("Description.probability_to_grow", |s, _, a| {
        let (k, t) = (a.object(0)?, a.object(1)?);
        let affinity = s.data.immovables.get(k.id as usize).filter(|_| k.class == class::IMMOVABLE).and_then(|i| i.terrain_affinity);
        let terrain = s.data.terrains.get(t.id as usize).filter(|_| t.class == class::TERRAIN);
        match affinity.zip(terrain) {
            Some((a, t)) => one(f64::from(wusel_formats_wl::growth::probability_to_grow(&a, [t; 6])) / f64::from(wusel_formats_wl::growth::PRECISION)),
            None => Ok(Vec::new()),
        }
    }),
];

fn name(a: &Args) -> Result<String> {
    Ok(a.text(1)?.to_string())
}

fn found(class: u32, n: Option<u16>, a: &Args) -> Result<Vec<Value>> {
    match n {
        Some(n) => one(object(class, n.into())),
        None => wrong(format!("'{}' does not exist", name(a)?)),
    }
}

/// What a kind of thing is called in the language of the data, see [`words::Words::thing`].
pub fn thing_name<'a>(data: &'a model::Data, class: &str, name: &str) -> Option<&'a str> {
    fn own<'a>(all: impl IntoIterator<Item = &'a model::Object>, name: &str) -> Option<&'a str> {
        all.into_iter().find(|o| o.name == name).map(|o| o.descname.as_str())
    }
    match class {
        "ware" => own(data.wares.iter().map(|x| &x.object), name),
        "worker" => own(data.workers.iter().map(|x| &x.object), name),
        "building" => own(data.buildings.iter().map(|x| &x.object), name),
        "immovable" => own(data.immovables.iter().map(|x| &x.object), name),
        "ship" => own(data.ships.iter().map(|x| &x.object), name),
        "critter" => own(data.critters.iter().map(|x| &x.object), name),
        "terrain" => data.terrains.iter().find(|t| t.name == name).map(|t| t.descname.as_str()),
        "resource" => data.resources.iter().find(|t| t.name == name).map(|t| t.descname.as_str()),
        "tribe" => data.tribe(name).map(|t| t.descname.as_str()),
        _ => None,
    }
}

impl State {
    fn tribe_kind(&self, a: &Args) -> Result<&model::Tribe> {
        let o = a.object(0)?;
        self.data.tribes.get(o.id as usize).filter(|_| o.class == class::TRIBE).ok_or_else(|| wusel_lua::Error::new("a tribe was expected"))
    }

    fn kind_object(&self, o: Object) -> Option<&model::Object> {
        let n = o.id as usize;
        let d = &self.data;
        match o.class {
            class::WARE => d.wares.get(n).map(|x| &x.object),
            class::WORKER => d.workers.get(n).map(|x| &x.object),
            class::BUILDING => d.buildings.get(n).map(|x| &x.object),
            class::IMMOVABLE => d.immovables.get(n).map(|x| &x.object),
            class::SHIP => d.ships.get(n).map(|x| &x.object),
            class::CRITTER => d.critters.get(n).map(|x| &x.object),
            _ => None,
        }
    }

    pub(super) fn kind_name(&self, o: Object) -> Option<String> {
        let n = o.id as usize;
        match o.class {
            class::TRIBE => self.data.tribes.get(n).map(|t| t.name.clone()),
            class::TERRAIN => self.data.terrains.get(n).map(|t| t.name.clone()),
            class::RESOURCE => self.data.resources.get(n).map(|t| t.name.clone()),
            _ => self.kind_object(o).map(|k| k.name.clone()),
        }
    }

    fn costs(&self, lua: &mut Lua, all: &model::Wares) -> Value {
        let all: Vec<(Value, Value)> = all.iter().map(|(w, n)| (self.item_value(Item::Ware(*w)), int(*n))).collect();
        table(lua, all)
    }

    pub(super) fn kind_get(&mut self, lua: &mut Lua, o: Object, name: &str) -> Result<Option<Value>> {
        if o.class == class::DESCRIPTIONS {
            let (class, many) = match name {
                "all_tribes_names" => {
                    let all: Vec<Value> = self.data.tribes.iter().map(|t| t.name.as_str().into()).collect();
                    return Ok(Some(list(lua, all)));
                }
                "tribes_descriptions" => (class::TRIBE, self.data.tribes.len()),
                "immovable_descriptions" => (class::IMMOVABLE, self.data.immovables.len()),
                "terrain_descriptions" => (class::TERRAIN, self.data.terrains.len()),
                "worker_descriptions" => (class::WORKER, self.data.workers.len()),
                "building_descriptions" => (class::BUILDING, self.data.buildings.len()),
                _ => return Ok(None),
            };
            return Ok(Some(list(lua, (0..many).map(|n| object(class, n as u64)))));
        }
        let Some(own) = self.kind_name(o) else { return wrong("there is no such description") };
        let data = self.data.clone();
        let n = o.id as usize;
        let group = match o.class {
            class::WARE => "ware",
            class::WORKER => "worker",
            class::BUILDING => "building",
            class::IMMOVABLE => "immovable",
            class::TERRAIN => "terrain",
            class::RESOURCE => "resource",
            class::SHIP => "ship",
            class::CRITTER => "critter",
            _ => "tribe",
        };
        match name {
            "name" => return Ok(Some(own.into())),
            "descname" => return Ok(Some(words::thing(group, &own).into())),
            "icon_name" => return Ok(Some(self.kind_object(o).and_then(|k| k.icon.clone()).unwrap_or_default().into())),
            "type_name" => {
                let kind = match o.class {
                    class::BUILDING => data.buildings[n].kind.type_name(),
                    class::WORKER => match data.workers[n].kind {
                        model::WorkerKind::Soldier => "soldier",
                        model::WorkerKind::Carrier => "carrier",
                        model::WorkerKind::Ferry => "ferry",
                        model::WorkerKind::Worker => "worker",
                    },
                    _ => group,
                };
                return Ok(Some(kind.into()));
            }
            _ => {}
        }
        let house = |b: Option<BuildingId>| b.map_or(Value::Nil, |b| object(class::BUILDING, b.0.into()));
        let person = |w: WorkerId| object(class::WORKER, w.0.into());
        match o.class {
            class::BUILDING => self.building_kind_get(lua, &data.buildings[n], name, house),
            class::WORKER => {
                let w = &data.workers[n];
                let s = w.soldier.as_deref();
                Ok(Some(match (name, s) {
                    ("buildable", _) => w.buildcost.is_some().into(),
                    ("buildcost", _) => {
                        let all: Vec<(Value, Value)> = w.buildcost.iter().flatten().map(|(i, n)| (self.item_value(*i), int(*n))).collect();
                        table(lua, all)
                    }
                    ("becomes", _) => w.becomes.map_or(Value::Nil, |b| data.workers[b.0.index()].object.name.as_str().into()),
                    ("promoted", _) => w.becomes.map_or(Value::Nil, |b| person(b.0)),
                    ("needed_experience", _) => w.becomes.map_or(Value::Nil, |b| int(b.1)),
                    ("max_health_level", Some(s)) => int(s.health.max_level),
                    ("max_attack_level", Some(s)) => int(s.attack.max_level),
                    ("max_defense_level", Some(s)) => int(s.defense.max_level),
                    ("max_evade_level", Some(s)) => int(s.evade.max_level),
                    ("base_health", Some(s)) => int(s.health.base),
                    ("base_min_attack", Some(s)) => int(s.attack.base),
                    ("base_max_attack", Some(s)) => int(s.attack.maximum),
                    ("base_defense", Some(s)) => int(s.defense.base),
                    ("base_evade", Some(s)) => int(s.evade.base),
                    ("health_incr_per_level", Some(s)) => int(s.health.increase),
                    ("attack_incr_per_level", Some(s)) => int(s.attack.increase),
                    ("defense_incr_per_level", Some(s)) => int(s.defense.increase),
                    ("evade_incr_per_level", Some(s)) => int(s.evade.increase),
                    _ => return Ok(None),
                }))
            }
            class::IMMOVABLE => {
                let i = &data.immovables[n];
                Ok(Some(match name {
                    "species" => i.species.clone().unwrap_or_default().into(),
                    "buildcost" => self.costs(lua, i.buildcost.as_ref().unwrap_or(&Vec::new())),
                    "size" => match i.size {
                        ImmovableSize::None => "none",
                        ImmovableSize::Small => "small",
                        ImmovableSize::Medium => "medium",
                        ImmovableSize::Big => "big",
                    }
                    .into(),
                    "terrain_affinity" => match i.terrain_affinity {
                        Some(a) => table(lua, [("pickiness".into(), int(a.pickiness)), ("preferred_fertility".into(), int(a.fertility)), ("preferred_humidity".into(), int(a.humidity)), ("preferred_temperature".into(), int(a.temperature))]),
                        None => Value::Nil,
                    },
                    _ => return Ok(None),
                }))
            }
            class::TERRAIN => {
                let t = &data.terrains[n];
                Ok(Some(match name {
                    "fertility" => int(t.fertility),
                    "humidity" => int(t.humidity),
                    "temperature" => int(t.temperature),
                    "default_resource" => t.default_resource.map_or(Value::Nil, |r| object(class::RESOURCE, r.0.0.into())),
                    "default_resource_amount" => int(t.default_resource.map_or(0, |r| r.1)),
                    "representative_image" => t.textures.first().cloned().unwrap_or_default().into(),
                    "valid_resources" => list(lua, t.valid_resources.iter().map(|r| object(class::RESOURCE, r.0.into()))),
                    _ => return Ok(None),
                }))
            }
            class::RESOURCE => {
                let r = &data.resources[n];
                Ok(Some(match name {
                    "is_detectable" => r.detectable.into(),
                    "max_amount" => int(r.max_amount),
                    "representative_image" => r.representative_image.as_str().into(),
                    _ => return Ok(None),
                }))
            }
            class::TRIBE => {
                let t = &data.tribes[n];
                Ok(Some(match name {
                    "builder" => data.workers[t.builder.index()].object.name.as_str().into(),
                    "geologist" => data.workers[t.geologist.index()].object.name.as_str().into(),
                    "soldier" => data.workers[t.soldier.index()].object.name.as_str().into(),
                    "ferry" => data.workers[t.ferry.index()].object.name.as_str().into(),
                    "carrier" => data.workers[t.carriers[0].index()].object.name.as_str().into(),
                    "carrier2" => t.carriers.get(1).map_or(Value::Nil, |c| data.workers[c.index()].object.name.as_str().into()),
                    "carriers" => list(lua, t.carriers.iter().map(|c| person(*c))),
                    "port" => data.buildings[t.port.index()].object.name.as_str().into(),
                    "ship" => data.ships[t.ship.index()].object.name.as_str().into(),
                    "buildings" => list(lua, t.buildings.iter().map(|b| house(Some(b.0)))),
                    "immovables" => list(lua, t.immovables.iter().map(|b: &(ImmovableId, _)| object(class::IMMOVABLE, b.0.0.into()))),
                    "wares" => columns(lua, t.wares.iter().map(|c| c.iter().map(|w| object(class::WARE, w.ware.0.into())).collect()).collect()),
                    "workers" => columns(lua, t.workers.iter().map(|c| c.iter().map(|w| person(w.worker)).collect()).collect()),
                    "collectors_points_table" => {
                        let all: Vec<Value> = t.collectors_points.iter().map(|(w, n): &(WareId, u32)| table(lua, [("ware".into(), data.wares[w.index()].object.name.as_str().into()), ("points".into(), int(*n))])).collect();
                        list(lua, all)
                    }
                    _ => return Ok(None),
                }))
            }
            _ => Ok(None),
        }
    }

    fn building_kind_get(&self, lua: &mut Lua, b: &model::Building, name: &str, house: impl Fn(Option<BuildingId>) -> Value) -> Result<Option<Value>> {
        let training = if let BuildingKind::TrainingSite(_, t) = &b.kind { Some(t) } else { None };
        Ok(Some(match name {
            "buildable" => b.buildcost.is_some().into(),
            "buildcost" => match &b.buildcost {
                Some(c) => self.costs(lua, c),
                None => Value::Nil,
            },
            "returns_on_dismantle" => self.costs(lua, b.return_on_dismantle.as_ref().unwrap_or(&Vec::new())),
            "conquers" => int(b.conquers()),
            "vision_range" => int(b.vision()),
            "destructible" => b.destructible.into(),
            "enhanced" => b.enhanced_from.is_some().into(),
            "enhanced_from" => house(b.enhanced_from),
            "enhancement" => house(b.enhancement.as_ref().map(|e| e.building)),
            "enhancement_cost" => {
                let id = self.data.building(&b.object.name);
                let cost = id.and_then(|i| self.enhancement_of(i)).unwrap_or_default().0;
                self.costs(lua, &cost)
            }
            "enhancement_returns_on_dismantle" => {
                let id = self.data.building(&b.object.name);
                let back = id.and_then(|i| self.enhancement_of(i)).unwrap_or_default().1;
                self.costs(lua, &back)
            }
            "is_mine" => (b.size == Some(BuildingSize::Mine)).into(),
            "is_port" => (b.size == Some(BuildingSize::Port)).into(),
            "size" => match b.size {
                None => "none",
                Some(BuildingSize::Small) => "small",
                Some(BuildingSize::Medium) => "medium",
                Some(BuildingSize::Big | BuildingSize::Port) => "big",
                Some(BuildingSize::Mine) => "mine",
            }
            .into(),
            "max_number_of_soldiers" => match (&b.kind, training) {
                (BuildingKind::MilitarySite(m), _) => int(m.max_soldiers),
                (_, Some(t)) => int(t.soldier_capacity),
                _ => return Ok(None),
            },
            "heal_per_second" => match &b.kind {
                BuildingKind::MilitarySite(m) => int(m.heal_per_second),
                BuildingKind::Warehouse(w) => int(w.heal_per_second),
                _ => return Ok(None),
            },
            "inputs" | "working_positions" => {
                let Some(p) = b.site() else { return Ok(None) };
                let all: Vec<Value> = match name {
                    "inputs" => p.inputs.iter().map(|(i, _)| if let Item::Ware(w) = i { object(class::WARE, w.0.into()) } else { Value::Nil }).filter(|v| !v.is_nil()).collect(),
                    _ => p.working_positions.iter().flat_map(|(w, n)| (0..*n).map(|_| object(class::WORKER, w.0.into()))).collect(),
                };
                list(lua, all)
            }
            "production_programs" => {
                let Some(p) = b.site() else { return Ok(None) };
                let all: Vec<Value> = p.programs.iter().map(|p| p.program.name.as_str().into()).collect();
                list(lua, all)
            }
            _ => return Ok(None),
        }))
    }
}

fn columns(lua: &mut Lua, all: Vec<Vec<Value>>) -> Value {
    let all: Vec<Value> = all.into_iter().map(|c| list(lua, c)).collect();
    list(lua, all)
}

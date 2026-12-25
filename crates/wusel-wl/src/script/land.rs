// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! The map and its nodes.

use super::{Function, Result, class, int, list, object, one, table, wrong};
use crate::ground::{Dir, Pt, Steps, Wish, caps};
use crate::state::State;
use std::collections::BTreeSet;
use wusel_lua::{Args, Lua, Object, Value};

pub(super) const METHODS: &[(&str, Function)] = &[
    ("Map.get_field", |s, _, a| {
        let (x, y) = (a.integer(1)?, a.integer(2)?);
        if !(0..i64::from(s.ground.size.w)).contains(&x) || !(0..i64::from(s.ground.size.h)).contains(&y) {
            return wrong(format!("the field {x}, {y} is not on the map"));
        }
        one(s.field(Pt::new(x as u16, y as u16)))
    }),
    ("Map.wrap_field", |s, _, a| {
        let small = |n: i64| i32::try_from(n).unwrap_or(0);
        one(s.field(s.ground.size.wrap(small(a.integer(1)?), small(a.integer(2)?))))
    }),
    ("Map.place_immovable", |s, _, a| {
        let name = a.text(1)?.to_string();
        let p = s.at(a.get(2))?;
        if s.ground[p].standing.is_some_and(|x| x.size > 0) {
            return wrong("Node is no longer free!");
        }
        let Some(kind) = s.data.immovable(&name) else { return wrong(format!("Unknown immovable <{name}>")) };
        let id = s.create_immovable(p, kind, 0);
        one(object(class::THING, id.packed()))
    }),
    ("Map.count_conquerable_fields", |s, _, _| {
        if s.script_mut().valuable.is_empty() {
            let all = s.conquerable();
            s.script_mut().valuable = all;
        }
        one(int(s.script_mut().valuable.len() as i64))
    }),
    ("Map.count_terrestrial_fields", |s, _, _| {
        if s.script_mut().valuable.is_empty() {
            let size = s.ground.size;
            let all = (0..size.count()).filter(|i| s.ground[size.point(*i)].caps & caps::SWIM == 0).map(|i| i as u32).collect();
            s.script_mut().valuable = all;
        }
        one(int(s.script_mut().valuable.len() as i64))
    }),
    ("Map.count_owned_valuable_fields", |s, lua, a| {
        let wanted = if a.get(1).is_nil() { String::new() } else { a.text(1)?.to_string() };
        let mut counts = vec![0i64; s.players.len()];
        let attribute = s.data.attribute(&wanted);
        for i in s.script.iter().flat_map(|x| &x.valuable) {
            let node = &s.ground[s.ground.size.point(*i as usize)];
            let fits = wanted.is_empty() || node.standing.is_some_and(|x| attribute.is_some_and(|a| s.has_attribute(x.id, a)));
            if fits {
                counts[usize::from(node.owner)] += 1;
            }
        }
        let all: Vec<(Value, Value)> = counts.iter().enumerate().filter(|c| c.0 > 0 && s.players[c.0].plays).map(|(p, n)| (int(p as i64), int(*n))).collect();
        one(table(lua, all))
    }),
    ("Map.recalculate", |s, _, _| {
        s.ground.recalc_all();
        Ok(Vec::new())
    }),
    ("Map.recalculate_seafaring", |s, _, _| {
        s.recalc_seafaring();
        Ok(Vec::new())
    }),
    ("Map.set_port_space", |s, _, a| {
        let p = Pt::new(a.integer(1)?.clamp(0, 65535) as u16, a.integer(2)?.clamp(0, 65535) as u16);
        if !s.ground.size.contains(p) {
            return wrong("this place is not on the map");
        }
        let there = s.ground.port_spaces.iter().position(|q| *q == p);
        match (there, a.get(3).truthy()) {
            (None, true) => s.ground.port_spaces.push(p),
            (Some(i), false) => {
                s.ground.port_spaces.remove(i);
            }
            _ => {}
        }
        s.ground.recalc(p, 2);
        one(true)
    }),
    ("Map.sea_route_exists", |s, _, a| {
        let (from, port) = (s.at(a.get(1))?, s.at(a.get(2))?);
        let docks = s.ground.docks(port, false);
        one(docks.into_iter().any(|d| s.ground.path(from, d, Steps::Usual(caps::SWIM), Wish::default()).is_some()))
    }),
    ("Map.find_ocean_fields", |s, lua, a| {
        let mut out = Vec::new();
        // (the original looks for ever)
        for _ in 0..100_000 {
            if out.len() as i64 >= a.integer(1)? {
                break;
            }
            let (x, y) = (s.rand(u32::from(s.ground.size.w)), s.rand(u32::from(s.ground.size.h)));
            let p = Pt::new(x as u16, y as u16);
            if s.ground[p].max_caps & caps::SWIM == 0 {
                continue;
            }
            let docks: Vec<Pt> = s.ground.port_spaces.iter().flat_map(|q| s.ground.docks(*q, false)).collect();
            if docks.into_iter().any(|d| s.ground.path(p, d, Steps::Usual(caps::SWIM), Wish::default()).is_some()) {
                out.push(s.field(p));
            }
        }
        one(list(lua, out))
    }),
    ("Field.region", |s, lua, a| {
        let p = s.at(a.get(0))?;
        let radius = |i: usize| a.integer(i).map(|n| n.clamp(0, 1000) as u32);
        let (outer, inner) = (radius(1)?, if a.get(2).is_nil() { None } else { Some(radius(2)?) });
        // (rings from the inner radius on)
        let all: Vec<Value> = s.ground.region(p, outer).filter(|q| inner.is_none_or(|i| s.ground.distance(p, *q) >= i)).map(|q| s.field(q)).collect();
        one(list(lua, all))
    }),
    ("Field.has_caps", |s, _, a| s.has_caps(a, false)),
    ("Field.has_max_caps", |s, _, a| s.has_caps(a, true)),
];

impl State {
    fn has_caps(&self, a: &Args, most: bool) -> Result<Vec<Value>> {
        let p = self.at(a.get(0))?;
        let node = &self.ground[p];
        let c = if most { node.max_caps } else { node.caps };
        let size = c & caps::SIZE;
        one(match &*a.text(1)?.to_string() {
            "walkable" => c & caps::WALK != 0,
            "swimmable" => c & caps::SWIM != 0,
            "small" => size >= caps::SMALL,
            "medium" => size >= caps::MEDIUM,
            "big" => size == caps::BIG,
            "port" => c & caps::PORT != 0 && self.ground.port_spaces.contains(&p),
            "mine" => c & caps::MINE != 0,
            "flag" => c & caps::FLAG != 0,
            other => return wrong(format!("Unknown caps queried: {other}!")),
        })
    }

    /// The land that somebody could own who builds military sites from the
    /// starting places on, by position.
    fn conquerable(&self) -> Vec<u32> {
        let g = &self.ground;
        let mut found: BTreeSet<u32> = BTreeSet::new();
        let ring = |p: Pt, radius: u32, inner: u32| g.region(p, radius).filter(move |q| g.distance(p, *q) >= inner).collect::<Vec<_>>();
        let mut walk = |from: Pt, radius: u32| {
            if !found.insert(g.size.index(from) as u32) {
                return;
            }
            let mut look: BTreeSet<u32> = ring(from, radius, 2).into_iter().map(|q| g.size.index(q) as u32).collect();
            while let Some(i) = look.pop_first() {
                let p = g.size.point(i as usize);
                let (radius, inner) = match g[p].max_caps & caps::SIZE {
                    caps::BIG => (9, 7),
                    caps::MEDIUM => (7, 5),
                    caps::SMALL => (5, 2),
                    _ => continue,
                };
                for q in ring(p, radius, inner) {
                    let n = g.size.index(q) as u32;
                    if g[q].max_caps & caps::WALK != 0 && found.insert(n) {
                        look.insert(n);
                    }
                }
            }
        };
        for p in &self.starts {
            walk(*p, 9);
        }
        if self.seafaring {
            for p in &g.port_spaces {
                walk(*p, 5);
            }
        }
        found.into_iter().collect()
    }

    pub(super) fn map_get(&mut self, lua: &mut Lua, name: &str) -> Result<Option<Value>> {
        Ok(Some(match name {
            "width" => int(self.ground.size.w),
            "height" => int(self.ground.size.h),
            "waterway_max_length" => int(self.longest_waterway),
            "allows_seafaring" => self.seafaring.into(),
            "number_of_port_spaces" => int(self.ground.port_spaces.len() as i64),
            "port_spaces" => {
                let all: Vec<Value> = self.ground.port_spaces.clone().iter().map(|p| table(lua, [("x".into(), int(p.x)), ("y".into(), int(p.y))])).collect();
                list(lua, all)
            }
            "player_slots" => list(lua, (1..self.players.len()).map(|p| object(class::SLOT, p as u64))),
            _ => return Ok(None),
        }))
    }

    pub(super) fn map_set(&mut self, name: &str, v: &Value) -> Result<bool> {
        if name == "waterway_max_length" {
            self.longest_waterway = v.integer().unwrap_or(0).clamp(0, 1000) as u32;
        }
        Ok(name == "waterway_max_length")
    }

    pub(super) fn field_get(&mut self, lua: &mut Lua, o: Object, name: &str) -> Result<Option<Value>> {
        let p = self.at(&Value::Object(o))?;
        let node = &self.ground[p];
        let next = |d: Dir| self.field(self.ground.next(p, d));
        Ok(Some(match name {
            "__hash" => int((i64::from(p.x) << 16) | i64::from(p.y)),
            "x" => int(p.x),
            "y" => int(p.y),
            "rn" => next(Dir::E),
            "ln" => next(Dir::W),
            "trn" => next(Dir::NE),
            "tln" => next(Dir::NW),
            "brn" => next(Dir::SE),
            "bln" => next(Dir::SW),
            "height" | "raw_height" => int(node.height),
            "viewpoint_x" => (f64::from(p.x) * 64.0 + if p.y & 1 == 1 { 32.0 } else { 0.0 }).into(),
            "viewpoint_y" => (f64::from(p.y) * 32.0 - f64::from(node.height) * 10.0).into(),
            "resource" => node.resource.map_or("none".into(), |r| self.data.resources[r.index()].name.as_str().into()),
            "resource_amount" => int(node.amount),
            "initial_resource_amount" => int(node.at_first),
            "terr" => self.data.terrains[usize::from(node.terrains[0])].name.as_str().into(),
            "terd" => self.data.terrains[usize::from(node.terrains[1])].name.as_str().into(),
            "immovable" => node.standing.map_or(Value::Nil, |x| object(class::THING, x.id.packed())),
            "bobs" => list(lua, node.bobs.clone().into_iter().map(|b| object(class::THING, b.packed()))),
            "owner" => if node.owner > 0 { object(class::PLAYER, node.owner.into()) } else { Value::Nil },
            "buildable" => (node.caps & (caps::FLAG | caps::BUILDING) != 0).into(),
            "has_roads" => {
                let id = |q: Pt| self.ground[q].standing.map(|x| x.id);
                let road = id(p).is_some_and(|x| self.as_road(x).is_some() || self.as_flag(x).is_some_and(|f| f.roads.iter().any(|r| r.is_some())));
                road.into()
            }
            "claimers" => {
                let mut all: Vec<(u32, u8)> = (1..self.players.len() as u8).map(|q| (self.influence_of(q, p), q)).filter(|c| c.0 > 0).collect();
                all.sort_by_key(|c| std::cmp::Reverse(c.0));
                list(lua, all.into_iter().map(|c| object(class::PLAYER, c.1.into())))
            }
            _ => return Ok(None),
        }))
    }

    pub(super) fn field_set(&mut self, o: Object, name: &str, v: &Value) -> Result<bool> {
        let p = self.at(&Value::Object(o))?;
        let number = || v.integer().map(|n| n.clamp(0, 255) as u8).ok_or_else(|| wusel_lua::Error::new("a number was expected"));
        match name {
            "height" => {
                self.ground.set_height(p, number()?.min(crate::ground::MAX_HEIGHT));
                self.note(crate::state::Note::Land { at: p, radius: 3 });
            }
            "raw_height" => self.ground[p].height = number()?.min(crate::ground::MAX_HEIGHT),
            "resource" => {
                let kind = v.text().and_then(|t| self.data.resource(&t.to_string()));
                let none = v.text().is_some_and(|t| t.is("none"));
                if kind.is_none() && !none {
                    return wrong(format!("Illegal resource: '{}'", wusel_lua::written(v)));
                }
                let node = &mut self.ground[p];
                node.resource = kind;
                if none {
                    (node.amount, node.at_first) = (0, 0);
                }
            }
            "resource_amount" | "initial_resource_amount" => {
                let n = number()?;
                let most = self.ground[p].resource.map_or(0, |r| self.data.resources[r.index()].max_amount);
                if u32::from(n) > most {
                    return wrong(format!("Illegal amount: {n}, must be >= 0 and <= {most}"));
                }
                self.ground[p].amount = n;
                if name != "resource_amount" {
                    self.ground[p].at_first = n;
                }
            }
            "terr" | "terd" => {
                let kind = v.text().and_then(|t| self.data.terrain(&t.to_string()));
                let Some(kind) = kind else { return wrong(format!("there is no terrain '{}'", wusel_lua::written(v))) };
                self.ground[p].terrains[usize::from(name == "terd")] = kind.0;
                self.forget_parts();
                self.ground.recalc(p, 2);
                self.note(crate::state::Note::Land { at: p, radius: 2 });
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}

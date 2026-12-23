// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Ships and docks.

use super::{Function, Result, class, int, object, wrong};
use crate::arena::Id;
use crate::fleet::Load;
use crate::ground::Dir;
use crate::ship::{Goal, Phase};
use crate::state::{Class, State, class as class_of};
use wusel_formats_wl::model::Item;
use wusel_lua::{Args, Lua, Value};

const DIRECTIONS: [(&str, Dir); 6] = [("ne", Dir::NE), ("e", Dir::E), ("se", Dir::SE), ("sw", Dir::SW), ("w", Dir::W), ("nw", Dir::NW)];

pub(super) const METHODS: &[(&str, Function)] = &[
    ("MapObject.make_expedition", |s, lua, a| {
        let id = s.thing_of(a.get(0))?;
        if !s.as_ship(id).is_some_and(|x| x.phase == Phase::Transport && x.loads.is_empty()) {
            return wrong("Ship.make_expedition can be used only on empty transport ships!");
        }
        let more = if matches!(a.get(1), Value::Table(_)) { s.counted_items(lua, a)? } else { Vec::new() };
        s.make_expedition(id, &more);
        Ok(Vec::new())
    }),
    ("MapObject.build_colonization_port", |s, _, a| {
        let id = s.thing_of(a.get(0))?;
        Ok(vec![(s.as_ship(id).is_some() && s.land_here(id)).into()])
    }),
    ("MapObject.start_expedition", |s, _, a| s.collects(a, true)),
    ("MapObject.cancel_expedition", |s, _, a| s.collects(a, false)),
];

impl State {
    fn collects(&mut self, a: &Args, on: bool) -> Result<Vec<Value>> {
        let id = self.house_of(a.get(0))?;
        if self.dock_of(id).is_some_and(|d| self.dock(d).collecting != on) {
            self.toggle_expedition(id);
        }
        Ok(Vec::new())
    }

    pub(super) fn loads_asked(&self, lua: &mut Lua, a: &Args, loads: &[Load], class: Class) -> Result<Vec<Value>> {
        let mut all = self.count_loads(loads);
        all.retain(|l| class_of(l.0) == class);
        let kinds: Vec<Item> = all.iter().map(|l| l.0).collect();
        self.asked(lua, a, kinds, |_, item| all.iter().find(|l| l.0 == item).map_or(0, |l| l.1))
    }

    pub(super) fn ship_get(&self, id: Id, name: &str) -> Option<Value> {
        let s = self.ship(id);
        let thing = |id: Id| object(class::THING, id.packed());
        Some(match name {
            "shipname" => s.name.as_str().into(),
            "capacity" => int(s.capacity),
            "type" => "transport".into(),
            "hitpoints" => int(self.data.ships[s.kind.index()].hitpoints),
            "state" => match s.phase {
                Phase::Transport => "transport",
                Phase::Waiting => "exp_waiting",
                Phase::Scouting => "exp_scouting",
                Phase::SpaceFound => "exp_found_port_space",
                Phase::Landing => "exp_colonizing",
                Phase::Doomed => "sink_request",
                Phase::Sinking => "sink_animation",
            }
            .into(),
            "destination" => match s.goal {
                Some(Goal::Dock(d)) if self.as_dock(d).is_some() => thing(d),
                Some(Goal::Ship(x)) if self.as_ship(x).is_some() => thing(x),
                _ => Value::Nil,
            },
            "last_portdock" => s.last.filter(|d| self.as_dock(*d).is_some()).map_or(Value::Nil, thing),
            "scouting_direction" => {
                let course = s.voyage.as_ref().filter(|v| v.around.is_none()).and_then(|v| v.course);
                course.and_then(|c| DIRECTIONS.iter().find(|d| d.1 == c)).map_or(Value::Nil, |d| d.0.into())
            }
            "island_explore_direction" => match s.voyage.as_ref().and_then(|v| v.around) {
                Some(true) => "cw".into(),
                Some(false) => "ccw".into(),
                None => Value::Nil,
            },
            _ => return None,
        })
    }

    pub(super) fn ship_set(&mut self, id: Id, name: &str, v: &Value) -> bool {
        let text = wusel_lua::written(v);
        match name {
            "shipname" => self.ship_mut(id).name = text.to_string(),
            "capacity" => {
                let least = self.ship(id).loads.len() as i64;
                self.ship_mut(id).capacity = v.integer().unwrap_or(0).clamp(least, 100_000) as u32;
            }
            "scouting_direction" if self.may_command(id) => {
                if let Some(d) = DIRECTIONS.iter().find(|d| *d.0 == *text) {
                    self.set_course(id, Some(d.1));
                }
            }
            "island_explore_direction" if self.may_command(id) => self.sail_around(id, *text == *"cw"),
            "scouting_direction" | "island_explore_direction" => {}
            _ => return false,
        }
        true
    }

    pub(super) fn dock_get(&self, id: Id, name: &str) -> Option<Value> {
        let d = self.dock(id);
        let economy = |c: Class| self.economy_of(id, c).map_or(Value::Nil, |e| object(class::ECONOMY, e.packed()));
        Some(match name {
            "warehouse" => object(class::THING, d.port.packed()),
            "ware_economy" => economy(Class::Wares),
            "worker_economy" => economy(Class::Workers),
            _ => return None,
        })
    }
}

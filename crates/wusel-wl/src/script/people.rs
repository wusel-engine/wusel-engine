// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Players, what they are told, and what they shall do.

use super::{Function, Objective, Result, class, int, list, names, object, one, table, words, wrong};
use crate::building::Former;
use crate::ground::{Dir, caps};
use crate::player::News;
use crate::state::{Class, State, number};
use wusel_formats_wl::model::{BuildingId, BuildingKind, Item};
use wusel_lua::{Args, Lua, Object, Value};

/// A message is known by its player and its time and place in the list.
const NUMBER: u64 = 1 << 40;

pub(super) const METHODS: &[(&str, Function)] = &[
    ("Player.send_to_inbox", |s, lua, a| {
        let (p, title, text) = (s.who(a)?, a.text(1)?.to_string(), a.text(2)?.to_string());
        let (mut at, mut popup) = (None, false);
        if let Value::Table(t) = a.get(3) {
            let f = lua.table(*t).field("field");
            if !f.is_nil() {
                at = Some(s.at(&f)?);
            }
            popup = lua.table(*t).field("popup").truthy();
        }
        s.tell(p, News::Text { title, text, popup }, at);
        one(object(class::MESSAGE, u64::from(p) * NUMBER + s.players[usize::from(p)].messages.len() as u64 - 1))
    }),
    ("Player.sees_field", |s, _, a| one(s.sees(s.who(a)?, s.at(a.get(1))?))),
    ("Player.seen_field", |s, _, a| one(s.explored(s.who(a)?, s.at(a.get(1))?))),
    ("Player.allow_buildings", |s, lua, a| s.allow(lua, a, true)),
    ("Player.forbid_buildings", |s, lua, a| s.allow(lua, a, false)),
    ("Player.allow_workers", |s, _, a| {
        let p = usize::from(s.who(a)?);
        s.players[p].workers.iter_mut().for_each(|w| *w = true);
        Ok(Vec::new())
    }),
    ("Player.add_objective", |s, _, a| {
        let [name, title, text] = [a.text(1)?, a.text(2)?, a.text(3)?].map(|t| t.to_string());
        let all = &mut s.script_mut().objectives;
        if all.iter().any(|o| o.name == name) {
            return wrong(format!("An objective with the name '{name}' already exists!"));
        }
        all.push(Objective { name, title, text, visible: true, done: false });
        one(object(class::OBJECTIVE, s.script_mut().objectives.len() as u64 - 1))
    }),
    ("Objective.remove", |s, _, a| {
        // (the numbers of the others stay as they are)
        let i = a.object(0)?.id as usize;
        if let Some(o) = s.script_mut().objectives.get_mut(i) {
            (o.name, o.visible) = (String::new(), false);
        }
        Ok(Vec::new())
    }),
    ("InboxMessage.set_status", |_, _, _| Ok(Vec::new())),
    ("Player.reveal_fields", |s, lua, a| s.reveal(lua, a, true)),
    ("Player.hide_fields", |s, lua, a| s.reveal(lua, a, false)),
    ("Player.switchplayer", |s, _, a| {
        let to = a.integer(1)?;
        if (1..s.players.len() as i64).contains(&to) && s.who(a)? == s.script_mut().player {
            s.script_mut().player = to as u8;
        }
        Ok(Vec::new())
    }),
    ("Player.get_ships", |s, lua, a| {
        let p = s.who(a)?;
        let all: Vec<Value> = s.ships(p).map(|id| object(class::THING, id.packed())).collect();
        one(list(lua, all))
    }),
    ("Player.get_buildings", |s, lua, a| s.buildings_by_name(lua, a, false)),
    ("Player.get_constructionsites", |s, lua, a| s.buildings_by_name(lua, a, true)),
    ("Player.get_suitability", |s, _, a| {
        let kind = s.house(&a.text(1)?.to_string())?;
        let p = s.at(a.get(2))?;
        let size = s.building_size(kind);
        let c = s.ground[p].caps;
        let d = &s.data.buildings[kind.index()];
        let fits = if d.object.name.is_empty() {
            false
        } else if d.size == Some(wusel_formats_wl::model::BuildingSize::Mine) {
            c & caps::MINE != 0
        } else if s.port(kind) {
            c & caps::PORT != 0
        } else {
            c & caps::SIZE >= size
        };
        one(fits)
    }),
    ("Player.get_produced_wares_count", |s, lua, a| {
        let p = usize::from(s.who(a)?);
        let count = |s: &State, name: &str| match s.data.ware(name) {
            Some(w) => Ok(int(s.players[p].produced[w.index()])),
            None => wrong(format!("Unrecognized ware {name}")),
        };
        if let Some(name) = a.get(1).text().map(|t| t.to_string()).filter(|t| t != "all") {
            return one(count(s, &name)?);
        }
        let all = if a.get(1).text().is_some() { s.wares_of(p as u8) } else { names(lua, a.get(1))? };
        let all = all.into_iter().map(|n| Ok((n.as_str().into(), count(s, &n)?))).collect::<Result<Vec<_>>>()?;
        one(table(lua, all))
    }),
    ("Player.set_attack_forbidden", |s, _, a| {
        let (p, other) = (usize::from(s.who(a)?), a.integer(1)?.clamp(0, 255) as u8);
        let peace = &mut s.players[p].peace;
        peace.retain(|q| *q != other);
        if a.get(2).truthy() {
            peace.push(other);
            peace.sort();
        }
        Ok(Vec::new())
    }),
    ("Player.is_attack_forbidden", |s, _, a| {
        let other = a.integer(1)?.clamp(0, 255) as u8;
        one(s.players[usize::from(s.who(a)?)].peace.contains(&other))
    }),
    ("Player.conquer", |s, _, a| {
        let (p, at) = (s.who(a)?, s.at(a.get(1))?);
        let radius = a.integer_or(2, 1)?.clamp(0, 1000) as u32;
        s.conquer_alone(p, at, radius);
        Ok(Vec::new())
    }),
    ("Player.get_wares", |s, _, a| {
        let (p, name) = (s.who(a)?, a.text(1)?.to_string());
        one(int(s.data.ware(&name).map_or(0, |w| s.in_stock(p, Class::Wares, w.index()))))
    }),
    ("Player.get_workers", |s, _, a| {
        let (p, name) = (s.who(a)?, a.text(1)?.to_string());
        one(int(s.data.worker(&name).map_or(0, |w| s.in_stock(p, Class::Workers, w.index()))))
    }),
    ("Player.place_flag", |s, _, a| {
        let (p, at) = (s.who(a)?, s.at(a.get(1))?);
        let id = if a.get(2).truthy() {
            s.force_flag(p, at)
        } else if s.ground.caps_for(p, at) & caps::FLAG != 0 {
            s.create_flag(p, at)
        } else {
            return wrong("Couldn't build flag!");
        };
        one(object(class::THING, id.packed()))
    }),
    ("Player.place_building", |s, _, a| {
        let (p, name, at) = (s.who(a)?, a.text(1)?.to_string(), s.at(a.get(2))?);
        let (site, force) = (a.get(3).truthy(), a.get(4).truthy());
        let kind = s.house(&name)?;
        let d = &s.data.buildings[kind.index()];
        let mine = s.tribe(p).buildings.iter().any(|b| b.0 == kind);
        if !mine && !matches!(d.kind, BuildingKind::MilitarySite(_)) {
            return wrong(format!("Building: '{name}' is not available for player {p}"));
        }
        let buildable = d.buildcost.is_some();
        let chain = s.chain_of(kind);
        let (first, steps) = match chain.iter().find_map(|f| if let Former::Building(b) = f { Some(*b) } else { None }) {
            Some(b) if !buildable => (b, chain.iter().filter(|f| matches!(f, Former::Building(_))).count() - 1),
            _ => (kind, 0),
        };
        if !force && !s.fits_there(p, if site { first } else { kind }, at) {
            return wrong(format!("Couldn't place building '{name}' at ({}, {})!", at.x, at.y));
        }
        let id = match (site, force) {
            (false, _) => s.force_building(p, at, chain),
            (true, true) => {
                // (makes room like a finished one)
                let id = s.force_building(p, at, vec![Former::Building(first)]);
                s.remove(id);
                s.create_building(p, at, first, true, Vec::new())
            }
            (true, false) => s.create_building(p, at, first, true, Vec::new()),
        };
        for _ in 0..if site { steps } else { 0 } {
            s.enhance_site(id);
        }
        one(object(class::THING, id.packed()))
    }),
    ("Player.place_road", |s, _, a| {
        let (p, kind) = (s.who(a)?, a.text(1)?.to_string());
        let start = s.thing_of(a.get(2))?;
        if s.as_flag(start).is_none() {
            return wrong("a road begins at a flag");
        }
        let mut force = false;
        let mut dirs = Vec::new();
        for v in &a.0[3..] {
            match v {
                Value::Bool(b) => force = *b,
                _ => dirs.push(direction(&v.text().map(|t| t.to_string()).unwrap_or_default())?),
            }
        }
        if dirs.is_empty() {
            return wrong("a road needs a direction");
        }
        let from = s.flag(start).at;
        let waterway = kind == "waterway";
        let to = dirs.iter().fold(from, |p, d| s.ground.next(p, *d));
        let end = if force {
            s.force_flag(p, to)
        } else {
            let there = s.ground.flag(to);
            if there.is_none() && s.ground.caps_for(p, to) & caps::FLAG == 0 {
                return wrong("Could not place end flag!");
            }
            if there == Some(start) {
                return wrong("Cannot build a closed loop!");
            }
            if !s.road_fits(p, from, &dirs, waterway) {
                return wrong("Error while creating Road. May be: something is in the way or you do not own the territory where you want to build the road");
            }
            there.unwrap_or_else(|| s.create_flag(p, to))
        };
        if force {
            let mut q = from;
            for d in &dirs[..dirs.len() - 1] {
                q = s.ground.next(q, *d);
                s.conquer_alone(p, q, 1);
                if let Some((id, _)) = s.standing(q) {
                    s.remove(id);
                }
            }
        }
        // Flags can't stand side by side: making one may have cost the other.
        if s.as_flag(start).is_none() || s.as_flag(end).is_none() {
            return wrong("BaseImmovable no longer exists!");
        }
        let id = s.create_road(start, end, dirs, waterway);
        if kind == "busy" {
            s.road_mut(id).busy = true;
            s.busy_road_wants(id);
        }
        one(object(class::THING, id.packed()))
    }),
    ("Player.place_ship", |s, _, a| {
        let (p, at) = (s.who(a)?, s.at(a.get(1))?);
        let kind = s.tribe(p).ship;
        let id = s.create_ship(p, kind, at);
        one(object(class::THING, id.packed()))
    }),
    ("Player.place_pinned_note", |_, _, _| Ok(Vec::new())),
];

fn direction(name: &str) -> Result<Dir> {
    Ok(match name {
        "ne" | "tr" => Dir::NE,
        "e" | "r" => Dir::E,
        "se" | "br" => Dir::SE,
        "sw" | "bl" => Dir::SW,
        "w" | "l" => Dir::W,
        "nw" | "tl" => Dir::NW,
        _ => return wrong(format!("Illegal direction: {name}")),
    })
}

impl State {
    /// The first argument as a player who plays.
    pub(super) fn who(&self, a: &Args) -> Result<u8> {
        match a.get(0) {
            Value::Object(o) if o.class == class::PLAYER && self.players.get(o.id as usize).is_some_and(|p| p.plays) => Ok(o.id as u8),
            v => wrong(format!("a player was expected, not {}", v.kind())),
        }
    }

    pub(super) fn house(&self, name: &str) -> Result<BuildingId> {
        self.data.building(name).ok_or_else(|| wusel_lua::Error::new(format!("Unknown building <{name}>")))
    }

    fn wares_of(&self, p: u8) -> Vec<String> {
        self.tribe(p).wares.iter().flatten().map(|w| self.data.wares[w.ware.index()].object.name.clone()).collect()
    }

    /// In all warehouses.
    fn in_stock(&self, player: u8, c: Class, n: usize) -> u32 {
        self.economies(player).filter(|e| e.1.class == c).flat_map(|e| e.1.warehouses.iter()).map(|w| self.warehouse(*w).stocks(c).into_iter().find(|s| s.0 == n).map_or(0, |s| s.1)).sum()
    }

    /// As far as the land allows it, whoever may build what.
    pub(crate) fn fits_there(&mut self, p: u8, kind: BuildingId, at: crate::ground::Pt) -> bool {
        let old = std::mem::replace(&mut self.players[usize::from(p)].buildings[kind.index()], true);
        let fits = self.can_build(p, kind, at);
        self.players[usize::from(p)].buildings[kind.index()] = old;
        fits
    }

    fn some_houses(&self, lua: &Lua, p: u8, v: &Value) -> Result<Vec<BuildingId>> {
        if let Some(t) = v.text() {
            if !t.is("all") {
                return wrong(format!("'{t}' was not understood as argument!"));
            }
            let tribe = self.tribe(p);
            let mine = |b: &BuildingId| tribe.buildings.iter().any(|x| x.0 == *b) || matches!(self.data.buildings[b.index()].kind, BuildingKind::MilitarySite(_));
            return Ok((0..self.data.buildings.len() as u16).map(BuildingId).filter(mine).collect());
        }
        names(lua, v)?.iter().map(|n| self.house(n)).collect()
    }

    fn allow(&mut self, lua: &mut Lua, a: &Args, on: bool) -> Result<Vec<Value>> {
        let p = self.who(a)?;
        for b in self.some_houses(lua, p, a.get(1))? {
            self.players[usize::from(p)].buildings[b.index()] = on;
        }
        Ok(Vec::new())
    }

    fn reveal(&mut self, lua: &mut Lua, a: &Args, on: bool) -> Result<Vec<Value>> {
        let p = self.who(a)?;
        let how = if on || a.get(2).is_nil() { "seen".to_string() } else { a.text(2)?.to_string() };
        let all: Vec<Value> = lua.table(a.table(1)?).iter().map(|(_, v)| v.clone()).collect();
        for v in &all {
            let at = self.at(v)?;
            self.reveal_field(p, at, on, how == "explorable" || how == "permanent");
        }
        Ok(Vec::new())
    }

    fn buildings_by_name(&mut self, lua: &mut Lua, a: &Args, sites: bool) -> Result<Vec<Value>> {
        let p = self.who(a)?;
        let single = a.get(1).text().map(|t| t.to_string()).filter(|t| t != "all");
        let kinds = match &single {
            Some(name) => vec![self.house(name)?],
            None => self.some_houses(lua, p, a.get(1))?,
        };
        // the oldest first
        let mut all: Vec<(u32, u64, BuildingId)> = Vec::new();
        for (id, t) in self.things.iter().filter(|t| t.1.owner == p) {
            if let crate::state::What::Building(b) = &t.what
                && b.construction().is_some() == sites
                && (sites || b.site().is_none())
            {
                all.push((id.number, id.packed(), if sites { b.meant() } else { b.kind }));
            }
        }
        all.sort();
        let of = |k: BuildingId| all.iter().filter(move |x| x.2 == k).map(|x| object(class::THING, x.1)).collect::<Vec<_>>();
        if single.is_some() {
            return one(list(lua, of(kinds[0])));
        }
        let mut out = Vec::new();
        for k in kinds {
            let l = list(lua, of(k));
            out.push((self.data.buildings[k.index()].object.name.as_str().into(), l));
        }
        one(table(lua, out))
    }

    pub(super) fn player_get(&mut self, lua: &mut Lua, o: Object, name: &str) -> Result<Option<Value>> {
        let n = o.id as usize;
        let Some(p) = self.players.get(n) else { return wrong("this player does not exist") };
        if !p.plays {
            return Ok(match name {
                "name" | "tribe_name" => Some("".into()),
                "starting_field" => p.home.map(|p| self.field(p)),
                _ => None,
            });
        }
        let ending = self.script.as_ref().and_then(|s| s.ending(o.id as u8));
        Ok(Some(match name {
            "number" => int(n as i64),
            "starting_field" => p.home.map_or(Value::Nil, |p| self.field(p)),
            "name" => words::player(n as u8).into(),
            "tribe_name" => self.tribe(n as u8).name.as_str().into(),
            "tribe" => object(class::TRIBE, p.tribe.into()),
            "team" => int(p.team),
            "defeated" => self.defeated(n as u8).into(),
            "resigned" => p.gave_up.into(),
            "end_result" => int(match ending {
                _ if p.gave_up => 2,
                Some(e) => i64::from(e.won),
                None => 255,
            }),
            "color" => "ffffff".into(),
            "ai_type" => "".into(),
            "see_all" => p.sees_all.into(),
            "hidden_from_general_statistics" => p.hidden.into(),
            "allow_additional_expedition_items" => true.into(),
            "messages" | "inbox" => {
                let away = self.script.as_ref().filter(|s| name == "inbox" && u64::from(s.player) == o.id).map(|s| s.screen.archived.as_slice()).unwrap_or_default();
                let all = (0..p.messages.len() as u32).filter(|i| away.binary_search(i).is_err());
                list(lua, all.map(|i| object(class::MESSAGE, o.id * NUMBER + u64::from(i))))
            }
            "objectives" => {
                let all: Vec<(Value, Value)> = self.script.iter().flat_map(|s| s.objectives.iter().enumerate()).filter(|o| !o.1.name.is_empty()).map(|(i, o)| (o.name.as_str().into(), object(class::OBJECTIVE, i as u64))).collect();
                table(lua, all)
            }
            "allowed_buildings" => {
                let all: Vec<(Value, Value)> = self.data.buildings.iter().zip(&p.buildings).map(|(b, on)| (b.object.name.as_str().into(), (*on).into())).collect();
                table(lua, all)
            }
            _ => return Ok(None),
        }))
    }

    pub(super) fn player_set(&mut self, o: Object, name: &str, v: &Value) -> Result<bool> {
        let Some(p) = self.players.get_mut(o.id as usize) else { return Ok(false) };
        match name {
            "team" => p.team = v.integer().unwrap_or(0).clamp(0, 255) as u8,
            "see_all" => p.sees_all = v.truthy(),
            "hidden_from_general_statistics" => p.hidden = v.truthy(),
            "allow_additional_expedition_items" => {}
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(super) fn objective_get(&mut self, o: Object, name: &str) -> Result<Option<Value>> {
        let all = &self.script_mut().objectives;
        let Some(x) = all.get(o.id as usize).filter(|x| !x.name.is_empty()) else { return wrong("this objective is gone") };
        Ok(Some(match name {
            "name" => x.name.as_str().into(),
            "title" => x.title.as_str().into(),
            "body" => x.text.as_str().into(),
            "visible" => x.visible.into(),
            "done" => x.done.into(),
            _ => return Ok(None),
        }))
    }

    pub(super) fn objective_set(&mut self, o: Object, name: &str, v: &Value) -> Result<bool> {
        let Some(x) = self.script_mut().objectives.get_mut(o.id as usize) else { return wrong("this objective is gone") };
        match name {
            "title" => x.title = wusel_lua::written(v),
            "body" => x.text = wusel_lua::written(v),
            "visible" => x.visible = v.truthy(),
            "done" => x.done = v.truthy(),
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(super) fn message_get(&mut self, o: Object, name: &str) -> Result<Option<Value>> {
        let (p, i) = ((o.id / NUMBER) as usize, (o.id % NUMBER) as usize);
        let Some(m) = self.players.get(p).and_then(|p| p.messages.get(i)) else { return wrong("This message has been deleted!") };
        let (title, text) = match &m.news {
            News::Text { title, text, .. } => (title.clone(), text.clone()),
            _ => Default::default(),
        };
        Ok(Some(match name {
            "title" | "heading" => title.into(),
            "body" => text.into(),
            "sent" => int(m.time),
            "status" => "new".into(),
            "icon_name" => "".into(),
            "field" => m.at.map_or(Value::Nil, |p| self.field(p)),
            _ => return Ok(None),
        }))
    }

    pub(super) fn item(&self, name: &str) -> Result<Item> {
        self.data.item(name).ok_or_else(|| wusel_lua::Error::new(format!("Unrecognized ware/worker {name}")))
    }

    pub(super) fn item_value(&self, item: Item) -> Value {
        let _ = number(item);
        self.data.item_name(item).into()
    }
}

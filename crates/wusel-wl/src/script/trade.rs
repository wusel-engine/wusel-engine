// Copyright (C) 2002-2026 by the Widelands Development Team
//
// Ported from Widelands (https://github.com/widelands/widelands), commit 9746dcea8b5c
//
// SPDX-License-Identifier: GPL-3.0-or-later AND GPL-2.0-or-later

//! Trades. Without an end they have −1 batches here.

use super::{Function, Result, class, int, list, object, one, table, wrong};
use crate::arena::Id;
use crate::market::Trade;
use crate::state::State;
use wusel_formats_wl::model::{Item, WareId};
use wusel_lua::{Args, Lua, Value};

pub(super) const METHODS: &[(&str, Function)] = &[
    ("MapObject.propose_trade", |s, lua, a| {
        let id = s.market_of(a.get(0))?;
        let Value::Object(to) = a.get(1) else { return wrong("a player was expected") };
        let batches = batches(a.integer(2)?)?;
        let (gives, wants) = (s.wares_in(lua, a, 3)?, s.wares_in(lua, a, 4)?);
        match s.offer_trade(id, to.id as u8, &gives, &wants, batches) {
            Some(n) => one(int(n)),
            None => wrong("Malformed trade"),
        }
    }),
    ("MapObject.accept_trade", |s, _, a| {
        let id = s.market_of(a.get(0))?;
        s.accept_trade(number(a, 1)?, id);
        Ok(Vec::new())
    }),
    ("Player.cancel_trade", |s, _, a| {
        let p = s.who(a)?;
        s.cancel_trade(number(a, 1)?, false, p);
        Ok(Vec::new())
    }),
    ("Player.reject_trade", |s, _, a| {
        s.reject_trade(number(a, 1)?);
        Ok(Vec::new())
    }),
    ("Player.retract_trade", |s, _, a| {
        s.retract_trade(number(a, 1)?);
        Ok(Vec::new())
    }),
    ("Player.propose_trade_extension", |s, _, a| {
        let (p, more) = (s.who(a)?, batches(a.integer(2)?)?);
        s.ask_for_more(p, number(a, 1)?, more);
        Ok(Vec::new())
    }),
    ("Player.accept_trade_extension", |s, _, a| {
        let (p, more) = (s.who(a)?, batches(a.integer(2)?)?);
        s.answer_more(p, number(a, 1)?, more, true);
        Ok(Vec::new())
    }),
    ("Player.reject_trade_extension", |s, _, a| {
        let (p, more) = (s.who(a)?, batches(a.integer(2)?)?);
        s.answer_more(p, number(a, 1)?, more, false);
        Ok(Vec::new())
    }),
    ("Player.retract_trade_extension", |s, _, a| {
        let (p, more) = (s.who(a)?, batches(a.integer(2)?)?);
        s.retract_more(p, number(a, 1)?, more);
        Ok(Vec::new())
    }),
    ("Game.get_trade", |s, lua, a| {
        let known = s.trade(number(a, 1)?).cloned();
        one(known.map_or(Value::Nil, |t| s.trade_value(lua, &t)))
    }),
];

fn number(a: &Args, n: usize) -> Result<u32> {
    u32::try_from(a.integer(n)?).or_else(|_| wrong("this is no trade"))
}

fn batches(n: i64) -> Result<Option<u32>> {
    match n {
        -1 => Ok(None),
        1..=100 => Ok(Some(n as u32)),
        _ => wrong(format!("Malformed trade: Bad number of batches {n}")),
    }
}

fn count(n: Option<u32>) -> Value {
    n.map_or(int(-1), int)
}

impl State {
    fn market_of(&self, v: &Value) -> Result<Id> {
        let id = self.house_of(v)?;
        if self.as_market(id).is_some() { Ok(id) } else { wrong("a market was expected") }
    }

    fn wares_in(&self, lua: &Lua, a: &Args, n: usize) -> Result<Vec<(WareId, u32)>> {
        let mut out = Vec::new();
        for (k, v) in lua.table(a.table(n)?).iter() {
            let Item::Ware(w) = self.item(&wusel_lua::written(&k))? else { return wrong("only wares can be traded") };
            out.push((w, v.integer().and_then(|n| u32::try_from(n).ok()).unwrap_or(0)));
        }
        Ok(out)
    }

    fn trade_value(&self, lua: &mut Lua, t: &Trade) -> Value {
        let [gives, wants] = [0, 1].map(|side: usize| {
            let all: Vec<(Value, Value)> = t.gives[side].iter().map(|(w, n)| (self.item_value(Item::Ware(*w)), int(*n))).collect();
            table(lua, all)
        });
        let market = |m: Option<Id>| m.filter(|m| self.as_market(*m).is_some()).map_or(Value::Nil, |m| object(class::THING, m.packed()));
        let all: [(&str, Value); 9] = [
            ("trade_id", int(t.id)),
            ("state", if t.runs { "running" } else { "proposed" }.into()),
            ("initiator", market(t.markets[0])),
            ("receiver", market(t.markets[1])),
            ("sending_player", int(t.players[0])),
            ("receiving_player", int(t.players[1])),
            ("num_batches", count(t.batches)),
            ("items_to_send", gives),
            ("items_to_receive", wants),
        ];
        table(lua, all.into_iter().filter(|x| !x.1.is_nil()).map(|(k, v)| (k.into(), v)))
    }

    pub(super) fn trade_list(&self, lua: &mut Lua) -> Value {
        let all: Vec<Value> = self.trades().iter().map(|t| self.trade_value(lua, t)).collect();
        list(lua, all)
    }

    pub(super) fn extension_list(&self, lua: &mut Lua) -> Value {
        let mut all = Vec::new();
        for e in self.trade_extensions() {
            let fields = [("trade_id", int(e.trade)), ("proposer", int(e.player)), ("num_batches", count(e.batches))];
            all.push(table(lua, fields.map(|(k, v)| (k.into(), v))));
        }
        list(lua, all)
    }
}

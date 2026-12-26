// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets as text: what the menu writes into a code, and what it takes out of one. Several codes in
//! one text are a collection:
//!
//! ```text
//! # Friday
//! Long winter
//! WuselPreset4-…
//! Four friends
//! WuselPreset4-…
//! ```
//!
//! The line with `#` is the name of the group; it and the names may be missing. Versions that do not
//! know collections read the first preset.

use crate::world::*;
use serde_json::{Map, Value as Json, json};
use std::collections::BTreeMap;
use wusel_options::{BUILTIN, clean_name};
use wusel_share::{Error, Kind};
use wusel_stats::Changes;

/// More than anybody will ever change.
const MOST_NUMBERS: usize = 50_000;
/// Before the name of a group.
const GROUP: &str = "# ";

/// What came out of a text, and what could not be taken as it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Read {
    pub preset: Preset,
    /// Version of the engine that wrote it.
    pub engine: String,
    pub unknown: Vec<String>,
    pub limited: Vec<String>,
}

/// The menu's name for a game is that of the files, except for the add-on.
fn game_in_files(tag: &str) -> &str {
    if tag == "wl" { "widelands" } else { tag }
}

fn game_here(name: &str) -> &str {
    if name == "widelands" { "wl" } else { name }
}

/// What a preset shared as text says, by name.
pub(crate) fn to_json(p: &Preset, options: &[Opt]) -> Json {
    let mut all = Map::new();
    all.insert("name".into(), json!(p.name));
    all.insert("base".into(), json!(BUILTIN[p.base.min(2)]));
    for (key, text) in [("description", &p.description), ("author", &p.author)] {
        if !text.is_empty() {
            all.insert(key.into(), json!(text));
        }
    }
    let mut values = Map::new();
    for o in options.iter().filter(|o| o.presets.is_some()) {
        let v = p.value(o);
        // the usual values too: they may be others in a later version
        let v = match &o.kind {
            OptKind::Switch => json!(v != 0),
            OptKind::Choice(c) => json!(c.get(v.max(0) as usize).map_or("", |c| c.id.as_str())),
            OptKind::Amount { .. } => json!(v),
        };
        values.insert(o.key.clone(), v);
    }
    let mut unknown = p.unknown.clone();
    // (what is changed afterwards is not among them any more)
    if let Some(Json::Object(more)) = unknown.remove("values") {
        values.extend(more);
    }
    all.insert("values".into(), Json::Object(values));
    let mut numbers: Map<String, Json> = p.numbers.iter().map(|(game, c)| (game_in_files(game).into(), json!(c))).collect();
    if let Some(Json::Object(more)) = unknown.remove("numbers") {
        for (game, odd) in more {
            match (numbers.get_mut(&game), odd) {
                (Some(Json::Object(all)), Json::Object(odd)) => odd.into_iter().for_each(|(name, v)| _ = all.entry(name).or_insert(v)),
                (Some(_), _) => {}
                (None, odd) => _ = numbers.insert(game, odd),
            }
        }
    }
    all.insert("numbers".into(), Json::Object(numbers));
    all.extend(unknown);
    Json::Object(all)
}

pub(crate) fn from_json(data: Json, options: &[Opt], numbers: &[Numbers]) -> Option<Read> {
    let Json::Object(mut all) = data else { return None };
    let mut out = Read::default();
    let mut text = |key: &str| match all.remove(key) {
        Some(Json::String(s)) => s,
        _ => String::new(),
    };
    out.preset.name = clean_name(&text("name"));
    out.preset.author = clean_name(&text("author"));
    out.preset.description = wusel_options::preset::clean_description(&text("description"));
    let base = all.remove("base");
    let known = base.as_ref().and_then(|b| BUILTIN.iter().position(|x| Some(*x) == b.as_str()));
    out.preset.base = known.unwrap_or(2);
    if let (Some(base), None) = (&base, known) {
        out.unknown.push("base".into());
        all.insert("base".into(), base.clone());
    }
    let mut values = match all.remove("values") {
        Some(Json::Object(v)) => v,
        // no preset at all
        _ if base.is_none() => return None,
        _ => Map::new(),
    };
    wusel_options::text::renew(&mut values, out.preset.base);
    let mut strange = Map::new();
    let mut found: BTreeMap<String, i32> = BTreeMap::new();
    for (key, v) in values {
        let Some(o) = options.iter().find(|o| o.key == key && o.presets.is_some()) else {
            // (one that is only not offered on this machine is no news)
            if wusel_options::find(&key).is_none() {
                out.unknown.push(key.clone());
            }
            strange.insert(key, v);
            continue;
        };
        let read = match (&o.kind, &v) {
            (OptKind::Switch, Json::Bool(on)) => Some(*on as i32),
            (OptKind::Choice(all), Json::String(id)) => all.iter().position(|c| c.id == *id).map(|n| n as i32),
            (OptKind::Amount { .. }, Json::Number(n)) => n.as_i64().map(|n| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32),
            _ => None,
        };
        let taken = read.map(|v| o.kind.limit(v));
        if taken.is_none() || taken != read {
            out.limited.push(key.clone());
            strange.insert(key.clone(), v);
        }
        if let Some(v) = taken {
            found.insert(key, v);
        }
    }
    for o in options {
        let Some(usual) = o.presets else { continue };
        // a rule the text does not mention came later: as if it did not exist
        let missing = if o.rule { usual[0] } else { usual[out.preset.base] };
        let v = found.get(&o.key).copied().unwrap_or(missing);
        out.preset.set(o, v);
    }
    if !strange.is_empty() {
        all.insert("values".into(), Json::Object(strange));
    }
    if let Some(n) = all.remove("numbers") {
        let Json::Object(games) = n else { return None };
        let mut odd = Map::new();
        for (name, changes) in games {
            let game = game_here(&name).to_string();
            let Json::Object(changes) = changes else {
                out.unknown.push(name.clone());
                odd.insert(name, changes);
                continue;
            };
            let (mut good, mut bad) = (BTreeMap::new(), Map::new());
            for (key, v) in changes {
                match v.as_i64().and_then(|v| i32::try_from(v).ok()) {
                    Some(v) => _ = good.insert(key, v),
                    None => {
                        out.unknown.push(key.clone());
                        bad.insert(key, v);
                    }
                }
            }
            let good = Changes(good);
            // of a game that is not here nothing can be said
            if let Some(known) = numbers.iter().find(|n| n.tag == game) {
                let report = good.report(&known.stats);
                out.unknown.extend(report.unknown);
                out.limited.extend(report.limited.into_iter().map(|l| l.0));
            }
            if wusel_options::balances::unknown(&game, &good).is_some() {
                out.unknown.push(wusel_options::balances::KEY.into());
            }
            if !good.is_empty() {
                out.preset.numbers.insert(game, good);
            }
            if !bad.is_empty() {
                odd.insert(name, bad.into());
            }
        }
        if out.preset.numbers.values().map(|c| c.0.len()).sum::<usize>() > MOST_NUMBERS {
            return None;
        }
        if !odd.is_empty() {
            all.insert("numbers".into(), odd.into());
        }
    }
    out.preset.unknown = all;
    Some(out)
}

/// One code with everything in it.
pub fn code(p: &Preset, options: &[Opt], version: &str) -> String {
    wusel_share::encode(Kind::Preset, version, &to_json(p, options))
}

/// A collection. `group`: its name, or nothing.
pub fn collection<'a>(all: impl Iterator<Item = &'a Preset>, group: &str, options: &[Opt], version: &str) -> String {
    let mut text = if group.is_empty() { String::new() } else { format!("{GROUP}{group}\n") };
    for p in all {
        text.push_str(&format!("{}\n{}\n", p.name, code(p, options, version)));
    }
    text
}

/// The presets in a text.
#[derive(Default)]
pub struct Found {
    pub presets: Vec<Read>,
    /// Of the group; empty: it has none.
    pub group: String,
    /// Codes that could not be read, and the first reason.
    pub bad: usize,
    pub why: Option<Error>,
}

/// There is something in it for [`Menu::pasted`](crate::Menu::pasted), even if it is damaged.
pub fn has_codes(text: &str) -> bool {
    !matches!(wusel_share::find(text), Err(Error::None))
}

/// All presets in a text, whatever stands around them, for people who have these options and numbers.
/// What else can be shared is left to [`Menu::pasted`](crate::Menu::pasted).
pub fn presets(text: &str, options: &[Opt], numbers: &[Numbers]) -> Found {
    let (good, bad) = wusel_share::find_all(text);
    let mut found = Found { bad: bad.len(), why: bad.first().cloned(), ..Found::default() };
    for s in good.into_iter().filter(|s| s.kind == Kind::Preset) {
        match from_json(s.data, options, numbers) {
            Some(r) => found.presets.push(Read { engine: s.engine, ..r }),
            None => {
                found.bad += 1;
                found.why.get_or_insert(Error::Damaged);
            }
        }
    }
    // (a chat may have put something before it)
    let before = text.lines().map(|l| l.trim_start_matches(['\u{feff}', '>', ' '])).take_while(|l| !l.contains("WuselPreset"));
    found.group = before.filter_map(|l| l.strip_prefix(GROUP)).last().map(wusel_options::clean_group).unwrap_or_default();
    found
}

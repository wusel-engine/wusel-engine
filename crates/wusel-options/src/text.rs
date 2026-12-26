// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets as data: files in the player's folder, and a line of text for a chat
//! (`WuselPreset4-…`, see `wusel_share`). Both hold the same:
//!
//! ```json
//! {
//!   "name": "My rules", "description": "…", "author": "…", "base": "vanilla-plus",
//!   "values": { "endless_fish": true, "ship_speed": "fast", "fire_duration": 50 },
//!   "numbers": { "s4": { "2/woodcutter.cost.boards": 3 } },
//!   "pinned": { "s4": "carriers,board" }
//! }
//! ```
//!
//! Everything goes by name. All values are written, with words for choices and
//! `original` for amounts nobody changed; older versions wrote numbers of
//! choices, which stay readable. What this version does not understand it keeps
//! and writes again, until the player gives that option another value.

use crate::preset::{BUILTIN, Preset, RECOMMENDED, by_name, clean_description, clean_name};
use crate::table::{BECAME, OLD_WORDS};
use crate::{Changes, Game, Kind, OPTIONS, Opt, Scope, Stat, find_in};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The word for the value 0.
const ORIGINAL: &str = "original";
/// By game: the numbers that its interface shows all the time.
const PINNED: &str = "pinned";
/// No preset is as long as this; whatever lies in the folder is not read then.
pub(crate) const LONGEST: u64 = 4 << 20;

/// What could not be read, as it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    /// Beside `values` and `numbers`.
    pub other: Map<String, Value>,
    /// Unknown options, and values of known ones this version does not have.
    pub values: Map<String, Value>,
    /// By game: numbers that are not numbers.
    pub numbers: Map<String, Value>,
}

/// What reading a preset has to tell people. Empty lists: everything is as it
/// was meant.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The version of the engine that wrote it; empty for files.
    pub engine: String,
    /// Not known here: options (`key`, or `key = value` if only the value is
    /// unknown), games, changed numbers (`s4: name`). They do nothing.
    pub unknown: Vec<String>,
    /// Values beyond the limits of this version, with the one that is used.
    pub limited: Vec<(String, i32)>,
    /// Options the writer did not know yet.
    pub missing: Vec<&'static str>,
}

impl Report {
    /// Adds what a game's rules say about its changed numbers.
    pub fn check_numbers(&mut self, preset: &Preset, game: Game, stats: &[Stat]) {
        let found = preset.numbers(game).report(stats);
        self.unknown.extend(found.unknown.iter().map(|n| format!("{}: {n}", game.name())));
        self.limited.extend(found.limited.into_iter().map(|(n, v)| (format!("{}: {n}", game.name()), v)));
    }
}

/// Why a text gives no preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Code(wusel_share::Error),
    /// A code for something else.
    NoPreset,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Code(e) => e.fmt(f),
            Error::NoPreset => f.write_str("this code is not a preset"),
        }
    }
}

impl std::error::Error for Error {}

/// The value of an option nobody wrote down.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Missing {
    /// As in the preset it was made from: a player's own file follows the
    /// engine.
    AsBase,
    /// Rules as if the option did not exist, so that a code means the same game
    /// for ever; the rest as in the preset it was made from.
    AsBefore,
}

/// The values of a preset as data, for a reader with a table of its own (the pages of the menu):
/// the keys and words of today where others were written, and none of what `understand` forgives.
/// What nobody here knows stays as it is. `made_from`: the built-in preset it was made from.
pub fn renew(values: &mut Map<String, Value>, made_from: usize) {
    stock_view(values, made_from);
    join(values, None);
    for (key, v) in std::mem::take(values) {
        let Some(o) = find_in(OPTIONS, &key).filter(|o| o.in_presets()) else {
            values.insert(key, v);
            continue;
        };
        let new = match understand(o, &v) {
            // an amount beyond the limits is worth a word to people
            Some((_, false)) if matches!(o.kind, Kind::Amount(_)) => v,
            Some((value, _)) => match o.kind {
                Kind::Amount(a) if value == 0 => a.original.into(),
                _ => write(o, value),
            },
            None => v,
        };
        if o.key == key {
            values.insert(key, new);
        } else {
            values.entry(o.key).or_insert(new);
        }
    }
}

/// What was a switch of its own is a value of the choice it belongs to ([`BECAME`]). `base`: the preset
/// this was made from, if what is missing is as in that one.
fn join(values: &mut Map<String, Value>, base: Option<usize>) {
    for (switch, choice, value) in BECAME {
        let Some(on) = values.remove(*switch) else { continue };
        let on = on.as_bool().unwrap_or_else(|| on.as_i64().is_some_and(|n| n != 0));
        let Some(o) = find_in(OPTIONS, choice) else { continue };
        // (what it was in the presets while the switch was there: that of Classic has it now)
        let usual = |b: usize| Some(o.presets[b]).filter(|v| v != value).unwrap_or(0);
        let now = match values.get(*choice) {
            Some(v) => understand(o, v).map(|v| v.0),
            None => Some(base.map_or(0, usual)),
        };
        match now {
            Some(0) if on => _ = values.insert(choice.to_string(), write(o, *value)),
            Some(v) => _ = values.insert(choice.to_string(), write(o, v)),
            // (a word of a later version stays)
            None => {}
        }
    }
}

/// Where Settlers IV shows the stocks were two options once: `side_block`, what stands in the side panel,
/// and `counters`, the bar beside it, which is that of Settlers III now. Whoever had the bar has it in the
/// place of the overview, which said the same once more. And whoever has nothing there only because Modern
/// had nothing, `made_from` which all of it was written down, has what the original shows.
fn stock_view(values: &mut Map<String, Value>, made_from: usize) {
    const NOW: &str = "stock_view";
    let block = values.remove("side_block");
    if values.contains_key(NOW) {
        return;
    }
    let is_on = |v: &Value| v.as_bool().unwrap_or_else(|| v.as_i64().is_some_and(|n| n != 0));
    let bar = values.get("counters").is_some_and(is_on);
    // (a switch in very old files: on is the block of numbers and groups)
    let word = |v: Value| match v.as_str() {
        Some("numbers") => Some("numbers"),
        Some("nothing") => Some("nothing"),
        Some(ORIGINAL) => Some("panel"),
        Some(_) => None,
        None if v.as_i64() == Some(2) => Some("nothing"),
        None => Some(if is_on(&v) { "numbers" } else { "panel" }),
    };
    let modern = made_from >= RECOMMENDED;
    if modern && values.get("second_view").is_some_and(|v| v.as_str() == Some("off") || v.as_i64() == Some(1)) {
        values.remove("second_view");
    }
    let view = match block.and_then(word) {
        Some("numbers") => Some("numbers"),
        _ if bar => Some("corner"),
        Some("nothing") if modern => None,
        view => view,
    };
    if let Some(view) = view {
        values.insert(NOW.into(), view.into());
    }
}

impl Preset {
    /// What this version could not read, laid out like the whole.
    pub fn unknown(&self) -> Map<String, Value> {
        let mut all = self.kept.other.clone();
        for (key, part) in [("values", &self.kept.values), ("numbers", &self.kept.numbers)] {
            if !part.is_empty() {
                all.insert(key.into(), part.clone().into());
            }
        }
        all
    }

    /// Give it back what [`unknown`](Preset::unknown) told, after its values and numbers. A value that
    /// can be read after all becomes one of its values.
    pub fn set_unknown(&mut self, mut all: Map<String, Value>) {
        let mut part = |key| match all.remove(key) {
            Some(Value::Object(part)) => part,
            _ => Map::new(),
        };
        let mut values = part("values");
        // (not everything that the others do not know is unknown here)
        values.retain(|key, v| {
            let Some(o) = find_in(OPTIONS, key).filter(|o| o.in_presets()) else { return true };
            let known = understand(o, v).filter(|(_, exact)| *exact);
            if let Some((value, _)) = known {
                self.values.insert(o.key.into(), value);
            }
            known.is_none()
        });
        (self.kept.values, self.kept.numbers) = (values, part("numbers"));
        self.kept.other = all;
    }

    /// The numbers that the interface of a game (`s4`) shows all the time, by its own names for them
    /// with commas between; nothing if the preset has none.
    pub fn pinned(&self, game: &str) -> Option<&str> {
        self.kept.other.get(PINNED)?.get(game)?.as_str()
    }

    pub fn set_pinned(&mut self, game: &str, all: &str) {
        let pinned = self.kept.other.entry(PINNED).or_insert_with(|| json!({}));
        if !pinned.is_object() {
            *pinned = json!({});
        }
        pinned[game] = all.into();
    }

    /// The value of an option as texts and files have it.
    pub fn written(&self, o: &Opt) -> Value {
        write(o, self.value(o))
    }

    /// A line of text with everything in it. `engine`: the version of the
    /// engine, for the reader's report.
    pub fn to_text(&self, engine: &str) -> String {
        wusel_share::encode(wusel_share::Kind::Preset, engine, &self.to_data())
    }

    pub(crate) fn to_data(&self) -> Value {
        let mut values: Map<String, Value> =
            OPTIONS.iter().filter(|o| o.in_presets()).map(|o| (o.key.to_owned(), write(o, self.value(o)))).collect();
        values.extend(self.kept.values.clone());
        let mut numbers = Map::new();
        for (game, changes) in self.numbers.iter().filter(|(_, c)| !c.is_empty()) {
            numbers.insert(game.clone(), json!(changes));
        }
        for (game, odd) in &self.kept.numbers {
            match (numbers.get_mut(game), odd) {
                (Some(Value::Object(all)), Value::Object(odd)) => {
                    for (name, v) in odd {
                        // the player's own change is stronger
                        all.entry(name.clone()).or_insert_with(|| v.clone());
                    }
                }
                (Some(_), _) => {}
                (None, _) => {
                    numbers.insert(game.clone(), odd.clone());
                }
            }
        }
        let mut all = Map::new();
        all.insert("name".into(), self.name.clone().into());
        all.insert("base".into(), BUILTIN[self.base.min(RECOMMENDED)].into());
        for (key, text) in [("description", &self.description), ("author", &self.author)] {
            if !text.is_empty() {
                all.insert(key.into(), text.clone().into());
            }
        }
        all.insert("values".into(), values.into());
        if !numbers.is_empty() {
            all.insert("numbers".into(), numbers.into());
        }
        all.extend(self.kept.other.clone());
        all.into()
    }

    pub(crate) fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.to_data()).unwrap_or_default()
    }

    /// A file of the player's folder.
    pub(crate) fn from_json(id: &str, json: &str) -> Option<(Preset, Report)> {
        let data: Value = serde_json::from_str(json).ok()?;
        data.get("name")?.as_str()?;
        let (mut p, report) = read(OPTIONS, &data, Missing::AsBase)?;
        if p.name.is_empty() {
            p.name = id.into();
        }
        p.id = id.into();
        Some((p, report))
    }
}

/// The preset in a text, whatever stands around it. It has no file yet:
/// [`crate::Store::add`].
pub fn from_text(text: &str) -> Result<(Preset, Report), Error> {
    let shared = wusel_share::find(text).map_err(Error::Code)?;
    if shared.kind != wusel_share::Kind::Preset {
        return Err(Error::NoPreset);
    }
    let (preset, report) = read(OPTIONS, &shared.data, Missing::AsBefore).ok_or(Error::NoPreset)?;
    Ok((preset, Report { engine: shared.engine, ..report }))
}

/// `None` if that is no preset at all.
pub(crate) fn read(table: &'static [Opt], data: &Value, missing: Missing) -> Option<(Preset, Report)> {
    let data = data.as_object()?;
    let mut report = Report::default();
    let mut kept = Kept::default();
    let mut p = Preset::own("", RECOMMENDED);
    let mut values = None;
    let mut numbers = None;
    for (key, v) in data {
        match (key.as_str(), v) {
            ("name", Value::String(s)) => p.name = clean_name(s),
            ("author", Value::String(s)) => p.author = clean_name(s),
            ("description", Value::String(s)) => p.description = clean_description(s),
            ("base", Value::String(s)) if by_name(s).is_some() => {
                p.base = by_name(s).unwrap_or(RECOMMENDED);
            }
            ("values", Value::Object(all)) => values = Some(all),
            ("numbers", Value::Object(all)) => numbers = Some(all),
            // (what is in it only the interface of that game knows)
            (PINNED, Value::Object(_)) => _ = kept.other.insert(key.clone(), v.clone()),
            _ => {
                report.unknown.push(entry(key, v));
                kept.other.insert(key.clone(), v.clone());
            }
        }
    }

    let values = values.map(|all| {
        let mut all = all.clone();
        stock_view(&mut all, p.base);
        join(&mut all, (missing == Missing::AsBase).then_some(p.base));
        all
    });
    for (key, v) in values.iter().flatten() {
        let Some(o) = find_in(table, key).filter(|o| o.in_presets()) else {
            report.unknown.push(key.clone());
            kept.values.insert(key.clone(), v.clone());
            continue;
        };
        if o.key != key && values.as_ref().is_some_and(|all| all.contains_key(o.key)) {
            continue; // it is there with its present key too
        }
        let (value, exact) = match understand(o, v) {
            Some(found) => found,
            None => {
                report.unknown.push(entry(o.key, v));
                kept.values.insert(o.key.into(), v.clone());
                continue;
            }
        };
        if !exact {
            report.limited.push((o.key.into(), value));
            kept.values.insert(o.key.into(), v.clone());
        }
        p.values.insert(o.key.into(), value);
    }
    for o in table.iter().filter(|o| o.in_presets()) {
        if p.values.contains_key(o.key) {
            continue;
        }
        let unread = kept.values.contains_key(o.key);
        if !unread {
            report.missing.push(o.key);
        }
        // (a rule with a word nobody here knows is the original's in a file too:
        // what came with a code is the same after it was saved)
        let before = o.scope == Scope::Rule && (unread || missing == Missing::AsBefore);
        p.values.insert(o.key.into(), if before { 0 } else { o.presets[p.base] });
    }

    for (game, v) in numbers.into_iter().flatten() {
        let Some(all) = v.as_object() else {
            report.unknown.push(entry(game, v));
            kept.numbers.insert(game.clone(), v.clone());
            continue;
        };
        if Game::from_name(game).is_none() {
            report.unknown.push(game.clone());
        }
        let mut changes = BTreeMap::new();
        let mut odd = Map::new();
        for (name, v) in all {
            match v.as_i64().and_then(|v| i32::try_from(v).ok()) {
                Some(v) => {
                    changes.insert(name.clone(), v);
                }
                None => {
                    report.unknown.push(format!("{game}: {}", entry(name, v)));
                    odd.insert(name.clone(), v.clone());
                }
            }
        }
        if !changes.is_empty() {
            p.numbers.insert(game.clone(), Changes(changes));
        }
        if !odd.is_empty() || all.is_empty() {
            kept.numbers.insert(game.clone(), odd.into());
        }
    }
    p.kept = kept;
    Some((p, report))
}

/// `key = value` for a report, short enough to show.
fn entry(key: &str, v: &Value) -> String {
    let text = v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    let short: String = text.chars().take(40).collect();
    format!("{key} = {short}{}", if short.len() < text.len() { "…" } else { "" })
}

fn write(o: &Opt, v: i32) -> Value {
    let v = o.clean(v);
    match o.kind {
        Kind::Switch => (v != 0).into(),
        Kind::Choice(words) => words[v as usize].0.into(),
        Kind::Amount(a) if v == 0 && a.original != 0 => ORIGINAL.into(),
        Kind::Amount(_) | Kind::Volume | Kind::Language => v.into(),
    }
}

/// The value, and whether it is just what was written. `None`: not a value this
/// version has.
fn understand(o: &Opt, v: &Value) -> Option<(i32, bool)> {
    if let Some(word) = v.as_str() {
        if word == ORIGINAL {
            return Some((0, true));
        }
        let Kind::Choice(words) = o.kind else { return None };
        let now = OLD_WORDS.iter().find(|(key, old, _)| *key == o.key && *old == word).map_or(word, |w| w.2);
        return words.iter().position(|w| w.0 == now).map(|i| (i as i32, true));
    }
    let n = v.as_bool().map(i64::from).or_else(|| v.as_i64())?;
    let n = n.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
    let value = o.clean(n);
    let exact = value == n || matches!(o.kind, Kind::Amount(a) if n == a.original);
    Some((value, exact))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the packing of codes knows beforehand, see `wusel_share`. Only written before the first
    /// release with a new version of the packing.
    #[test]
    fn usual_words() {
        let presets: String = (0..BUILTIN.len()).map(|i| json!({ "data": Preset::builtin(i).to_data() }).to_string()).collect();
        if std::env::var_os("WUSEL_WRITE_WORDS").is_some() {
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../wusel-share/words/preset-4.json"), &presets).unwrap();
        }
        assert!(presets.is_ascii() && presets.len() < 30_000, "{}", presets.len());
    }
}

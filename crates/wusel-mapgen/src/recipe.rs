// SPDX-License-Identifier: GPL-3.0-or-later

//! What a map is made from: game, seed and settings.
//!
//! Recipes are shared, as files and as codes to paste into a chat, and have
//! to survive changes of the engine. So everything goes by name; all settings
//! are written, not only those that differ from today's defaults; and reading
//! goes on when it meets a name it does not know, keeps it and says so.

use crate::settings::{Kind, Setting, Value, WORLD, about};
use crate::sketch::Sketch;
use crate::{Error, GENERATOR, Note, Result, num};
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet};
use wusel_map::doc::{Document, Game};
use wusel_map::repeat::Repeat;

/// Settings that got another id: (old, new).
pub const RENAMES: &[(&str, &str)] = &[];
/// Choices that got another word: (setting, old, new).
pub const WORDS: &[(&str, &str, &str)] = &[];

#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    game: Game,
    /// Any words or a number.
    pub seed: String,
    /// Name of the map; empty = made from style and seed.
    pub title: String,
    /// Which version of the generator the map is made with. A recipe that was
    /// read keeps its own, so that it gives the same map as before.
    pub generator: u32,
    /// A rough drawing the map follows; without one chance decides alone.
    pub sketch: Option<Sketch>,
    values: BTreeMap<String, Value>,
    /// Settings "surprise me" does not touch.
    locked: BTreeSet<String>,
    /// What this version does not know, by id. It is written again.
    unknown: BTreeMap<String, Json>,
    /// The same outside of the settings.
    extra: BTreeMap<String, Json>,
}

impl Recipe {
    /// All settings at their defaults.
    pub fn new(game: Game, seed: &str) -> Self {
        let table = about(game);
        Recipe {
            game,
            seed: seed.to_owned(),
            title: String::new(),
            generator: GENERATOR,
            sketch: None,
            locked: table.iter().filter(|s| s.locked).map(|s| s.id.to_owned()).collect(),
            values: table.into_iter().map(|s| (s.id.to_owned(), s.default)).collect(),
            unknown: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }

    pub fn game(&self) -> Game {
        self.game
    }

    /// Goes over to another game. What was chosen stays as far as the other
    /// game has it; the rest gets its default.
    pub fn set_game(&mut self, game: Game) {
        let old = about(self.game);
        self.game = game;
        for s in about(game) {
            let was_default = |v: &Value| old.iter().find(|o| o.id == s.id).is_some_and(|o| o.default == *v);
            let kept = self.values.get(s.id).filter(|v| !was_default(v)).and_then(|v| s.fit(v));
            self.values.insert(s.id.to_owned(), kept.unwrap_or(s.default));
        }
        self.generator = GENERATOR;
    }

    pub fn get(&self, id: &str) -> Option<&Value> {
        self.values.get(id)
    }

    /// Sets one setting; numbers outside of the limits become the nearest one.
    pub fn set(&mut self, id: &str, value: impl Into<Value>) -> Result<()> {
        let value = value.into();
        let setting = about(self.game).into_iter().find(|s| s.id == id).ok_or_else(|| Error::Setting(id.into()))?;
        let fit = setting.fit(&value).ok_or_else(|| Error::Value(id.into(), value.to_string()))?;
        self.values.insert(id.to_owned(), fit);
        self.unknown.remove(id);
        Ok(())
    }

    /// The same with a text a person typed.
    pub fn set_text(&mut self, id: &str, text: &str) -> Result<()> {
        let setting = about(self.game).into_iter().find(|s| s.id == id).ok_or_else(|| Error::Setting(id.into()))?;
        let value = setting.parse(text).ok_or_else(|| Error::Value(id.into(), text.into()))?;
        self.set(id, value)
    }

    pub fn is_locked(&self, id: &str) -> bool {
        self.locked.contains(id)
    }

    pub fn lock(&mut self, id: &str, on: bool) {
        if on {
            self.locked.insert(id.to_owned());
        } else {
            self.locked.remove(id);
        }
    }

    /// "Surprise me": other values for everything that is not locked, and
    /// another seed. The same `chance` gives the same result.
    pub fn surprise(&mut self, chance: u64) {
        for s in about(self.game) {
            if self.is_locked(s.id) {
                continue;
            }
            // by the id, so that a new setting changes nothing about the others
            let mut random = num::Random::new(num::hash(chance, s.id));
            let value = match s.kind {
                Kind::Choice { usual, .. } => Value::from(usual[random.below(usual.len())]),
                Kind::Amount { usual: (low, high), step, .. } => {
                    // the middle more often than the ends
                    let steps = (high - low) / step;
                    let n = random.between(0, steps) + random.between(0, steps);
                    Value::Number(low + (n + 1) / 2 * step)
                }
                Kind::Switch => Value::Switch(random.below(2) == 0),
            };
            self.values.insert(s.id.to_owned(), value);
            self.unknown.remove(s.id);
        }
        self.seed = words(chance);
        self.generator = GENERATOR;
    }

    /// Uses the newest version of the generator from now on.
    pub fn renew(&mut self) {
        self.generator = GENERATOR;
    }

    /// The seed as a number.
    pub fn number(&self) -> u64 {
        num::hash(0, self.seed.trim().to_ascii_lowercase().as_str())
    }

    pub fn to_json(&self) -> Json {
        // (whoever reads it knows that land is there once)
        let once = |id: &str, v: &Value| id.starts_with("tiles_") && matches!(v, Value::Number(1) | Value::Switch(false));
        let mut settings: Map<String, Json> = self
            .values
            .iter()
            .filter(|(id, v)| !once(id, v))
            .map(|(id, v)| {
                let v = match v {
                    Value::Word(w) => json!(w),
                    Value::Number(n) => json!(n),
                    Value::Switch(on) => json!(on),
                };
                (id.clone(), v)
            })
            .collect();
        settings.extend(self.unknown.clone());
        let mut out: Map<String, Json> = self.extra.clone().into_iter().collect();
        out.insert("generator".into(), json!(self.generator));
        out.insert("game".into(), json!(self.game.prefix()));
        out.insert("seed".into(), json!(self.seed));
        if !self.title.is_empty() {
            out.insert("title".into(), json!(self.title));
        }
        out.insert("settings".into(), Json::Object(settings));
        if let Some(sketch) = &self.sketch {
            out.insert("sketch".into(), sketch.to_json());
        }
        let usual: BTreeSet<String> = about(self.game).iter().filter(|s| s.locked).map(|s| s.id.into()).collect();
        if self.locked != usual {
            out.insert("locked".into(), json!(self.locked));
        }
        Json::Object(out)
    }

    /// Never fails because of a name it does not know; the notes say what was
    /// left out or changed.
    pub fn from_json(json: &Json) -> Result<(Recipe, Vec<Note>)> {
        Self::read(json, RENAMES, WORDS)
    }

    fn read(json: &Json, renames: &[(&str, &str)], words: &[(&str, &str, &str)]) -> Result<(Recipe, Vec<Note>)> {
        let all = json.as_object().ok_or(Error::NoRecipe)?;
        let name = all.get("game").and_then(Json::as_str).ok_or(Error::NoRecipe)?;
        let game = Game::from_prefix(name).ok_or_else(|| Error::Game(name.chars().take(40).collect()))?;
        let mut notes = Vec::new();
        let mut out = Recipe::new(game, "");
        out.seed = match all.get("seed") {
            Some(Json::String(s)) => s.chars().take(200).collect(),
            Some(Json::Number(n)) => n.to_string(),
            _ => String::new(),
        };
        out.title = all.get("title").and_then(Json::as_str).unwrap_or_default().chars().take(60).collect();
        out.generator = all.get("generator").and_then(Json::as_u64).unwrap_or(1).clamp(1, u64::from(u32::MAX)) as u32;
        if out.generator > GENERATOR {
            notes.push(Note::Newer { generator: out.generator });
        }

        let table = about(game);
        for s in &table {
            out.values.insert(s.id.to_owned(), s.before.clone());
        }
        let empty = Map::new();
        let settings = all.get("settings").and_then(Json::as_object).unwrap_or(&empty);
        for (id, json) in settings {
            let id = renames.iter().find(|r| r.0 == id).map_or(id.as_str(), |r| r.1);
            let value = match json {
                Json::String(w) => {
                    let new = words.iter().find(|r| r.0 == id && r.1 == w).map_or(w.as_str(), |r| r.2);
                    Some(Value::from(new))
                }
                Json::Bool(on) => Some(Value::Switch(*on)),
                // numbers beyond all limits count as the limit
                Json::Number(n) => {
                    let limit = |n: i64| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
                    let n = n.as_i64().or_else(|| n.as_f64().map(|f| f as i64));
                    n.map(|n| Value::Number(limit(n)))
                }
                _ => None,
            };
            let Some(setting) = table.iter().find(|s| s.id == id) else {
                match (value, crate::settings::GAMES.iter().any(|g| about(*g).iter().any(|s| s.id == id))) {
                    // of another game: kept in case the player goes back
                    (Some(v), true) => drop(out.values.insert(id.to_owned(), v)),
                    _ => {
                        notes.push(Note::UnknownSetting(id.chars().take(60).collect()));
                        out.unknown.insert(id.to_owned(), json.clone());
                    }
                }
                continue;
            };
            match value.as_ref().and_then(|v| Some((v, setting.fit(v)?))) {
                Some((v, fit)) => {
                    if fit != *v {
                        notes.push(Note::Limited { id: setting.id, was: v.to_string(), now: fit.to_string() });
                    }
                    out.values.insert(id.to_owned(), fit);
                }
                None => {
                    let text = json.as_str().map_or_else(|| json.to_string(), str::to_owned);
                    notes.push(Note::UnknownChoice { id: setting.id, value: text.chars().take(60).collect() });
                    out.unknown.insert(id.to_owned(), json.clone());
                }
            }
        }
        if let Some(locked) = all.get("locked").and_then(Json::as_array) {
            out.locked = locked.iter().filter_map(Json::as_str).map(str::to_owned).collect();
        }
        out.sketch = all.get("sketch").and_then(|s| Sketch::from_json(s, &mut notes));
        for (key, value) in all {
            let is_known = key == "sketch" && out.sketch.is_some();
            if !is_known && !["game", "seed", "title", "generator", "settings", "locked"].contains(&key.as_str()) {
                notes.push(Note::UnknownSetting(key.chars().take(60).collect()));
                out.extra.insert(key.clone(), value.clone());
            }
        }
        Ok((out, notes))
    }

    /// For a file: easy to read and to change by hand.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(&self.to_json()).unwrap_or_default() + "\n"
    }

    /// Reads a file made by [`Recipe::to_text`], or any text with a code in it.
    pub fn from_text(text: &str) -> Result<(Recipe, Vec<Note>)> {
        if text.trim_start().starts_with('{') {
            let json: Json = serde_json::from_str(text).map_err(|_| Error::NoRecipe)?;
            return Self::from_json(&json);
        }
        let shared = wusel_share::find(text)?;
        if shared.kind != wusel_share::Kind::Map {
            return Err(Error::NoRecipe);
        }
        Self::from_json(&shared.data)
    }

    /// Whether it means a world that Settlers I makes itself, see [`Recipe::world`], and nothing
    /// for this crate to make.
    pub fn is_world(&self) -> bool {
        self.game == Game::S1 && self.get("style") == Some(&Value::from(WORLD))
    }

    /// The number, 16 digits from 1 to 8, and the size of the world of Settlers I that is
    /// meant. A seed that is such a number is taken as it is, anything else gives one.
    pub fn world(&self) -> (String, u8) {
        let typed: String = self.seed.chars().filter(|c| !c.is_whitespace()).collect();
        let digit = |c: char| ('1'..='8').contains(&c);
        let number = if typed.len() == 16 && typed.chars().all(digit) {
            typed
        } else {
            let n = self.number();
            (0..16).map(|i| char::from(b'1' + (n >> (3 * i) & 7) as u8)).collect()
        };
        let size = match self.get("world_size") {
            Some(Value::Number(n)) => (*n).clamp(1, 8) as u8,
            _ => 3,
        };
        (number, size)
    }

    /// That world as a map that can be changed, if the recipe means one ([`Recipe::is_world`]).
    pub fn world_map(&self) -> Option<Result<Document>> {
        let ((number, size), repeat) = (self.world(), self.repeat());
        self.is_world().then(|| Ok(wusel_map::s1::numbered_by(&number, size, (repeat.across, repeat.down))?))
    }

    /// How often the land that is made lies on the map.
    pub fn repeat(&self) -> Repeat {
        let times = |id| match self.get(id) {
            Some(Value::Number(n)) => u16::try_from(*n).unwrap_or(1).max(1),
            _ => 1,
        };
        let mirrored = Repeat::can_mirror(self.game) && self.get("tiles_mirrored") == Some(&Value::Switch(true));
        Repeat { across: times("tiles_across"), down: times("tiles_down"), mirrored }
    }

    /// The code to paste into a chat: `WuselMap2-…`. `engine` is the version
    /// of the program, only to show it.
    pub fn code(&self, engine: &str) -> String {
        wusel_share::encode(wusel_share::Kind::Map, engine, &self.to_json())
    }

    /// The name of the map.
    pub fn name(&self) -> String {
        if !self.title.is_empty() {
            return self.title.clone();
        }
        let style = match self.get("style") {
            Some(Value::Word(w)) => w.replace('_', " "),
            _ => "map".into(),
        };
        let mut letters = style.chars();
        let style: String = letters.next().into_iter().flat_map(char::to_uppercase).chain(letters).collect();
        format!("{style} {}", self.seed.trim()).trim().to_owned()
    }

    /// The values by id for the steps of the generator.
    pub(crate) fn values(&self) -> Values {
        Values(self.values.clone())
    }
}

/// Settings as the steps use them. Asking for one the game does not have
/// gives 0, false or an empty word.
#[derive(Debug, Clone)]
pub struct Values(BTreeMap<String, Value>);

impl Values {
    pub fn n(&self, id: &str) -> i32 {
        match self.0.get(id) {
            Some(Value::Number(n)) => *n,
            _ => 0,
        }
    }

    pub fn is(&self, id: &str) -> bool {
        self.0.get(id) == Some(&Value::Switch(true))
    }

    pub fn word(&self, id: &str) -> &str {
        match self.0.get(id) {
            Some(Value::Word(w)) => w,
            _ => "",
        }
    }

    pub(crate) fn put(&mut self, id: &str, value: impl Into<Value>) {
        self.0.insert(id.to_owned(), value.into());
    }
}

/// A seed that is easy to say, from any number.
pub fn words(chance: u64) -> String {
    #[rustfmt::skip]
    const FIRST: [&str; 32] = [
        "quiet", "green", "old", "windy", "golden", "misty", "small", "wild", "sunny", "deep", "lost", "merry",
        "stony", "silver", "warm", "early", "brave", "hidden", "long", "bright", "lazy", "foggy", "round", "high",
        "calm", "red", "rainy", "proud", "blue", "secret", "busy", "far",
    ];
    #[rustfmt::skip]
    const SECOND: [&str; 48] = [
        "otter", "harbour", "valley", "mill", "forest", "donkey", "bay", "island", "bridge", "beaver", "meadow",
        "tower", "river", "badger", "cliff", "baker", "heron", "lake", "miner", "coast", "fox", "garden", "anchor",
        "hill", "fisher", "oak", "castle", "goose", "shore", "well", "birch", "falcon", "stone", "farmer", "delta",
        "hamlet", "raven", "fjord", "barley", "lantern", "moor", "ferry", "hedgehog", "summit", "brook", "piper",
        "market", "salmon",
    ];
    let mut random = num::Random::new(num::hash(chance, "seed"));
    let (a, b) = (FIRST[random.below(32)], SECOND[random.below(48)]);
    format!("{a} {b} {}", random.between(1, 999))
}

/// Everything about one setting by its id.
pub fn setting(game: Game, id: &str) -> Option<Setting> {
    about(game).into_iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the packing of codes knows beforehand, see `wusel_share`. Only written before the first
    /// release with a new version of the packing.
    #[test]
    fn usual_words() {
        let recipes: String = crate::settings::GAMES.map(|g| json!({ "data": Recipe::new(g, "").to_json() }).to_string()).concat();
        if std::env::var_os("WUSEL_WRITE_WORDS").is_some() {
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../wusel-share/words/map-2.json"), &recipes).unwrap();
        }
        assert!(recipes.is_ascii() && recipes.len() < 30_000, "{}", recipes.len());
    }

    #[test]
    fn numbers_of_worlds() {
        assert!(!Recipe::new(Game::S1, "a").is_world());
        // a code from before Settlers I had other maps
        let old = r#"{"game": "s1", "generator": 1, "seed": "8667 7158 8743 6237", "settings": {"world_size": 3}}"#;
        let (mut r, notes) = Recipe::from_text(old).unwrap();
        assert!(notes.is_empty() && r.is_world() && r.name() == "World 8667 7158 8743 6237", "{notes:?}");
        assert_eq!(r.world(), ("8667715887436237".into(), 3));
        r.set("world_size", 5).unwrap();
        r.seed = "wusel".into();
        let (number, size) = r.world();
        assert!(size == 5 && number.len() == 16 && number.bytes().all(|b| (b'1'..=b'8').contains(&b)));
        assert_eq!(Recipe::from_text(&r.code("test")).unwrap().0.world(), (number, size));
    }

    #[test]
    fn there_and_back() {
        for game in crate::settings::GAMES {
            for n in 0..30 {
                let mut r = Recipe::new(game, "a");
                r.surprise(n);
                r.lock("water", n % 2 == 0);
                let (back, notes) = Recipe::from_text(&r.to_text()).unwrap();
                assert!(back == r && notes.is_empty(), "{notes:?}");
                let (back, notes) = Recipe::from_text(&r.code("1.2.3")).unwrap();
                assert!(back == r && notes.is_empty(), "{notes:?}");
            }
        }
    }

    #[test]
    fn all_settings_are_written() {
        let json = Recipe::new(Game::S4, "x").to_json();
        // (but not that the land is there once)
        let count = about(Game::S4).iter().filter(|s| !s.id.starts_with("tiles_")).count();
        assert_eq!(json["settings"].as_object().unwrap().len(), count);
    }

    #[test]
    fn unknown_things_are_kept_and_reported() {
        let json = json!({ "game": "s2", "seed": 77, "weather": [1, 2], "settings": {
            "size": 9000, "style": "volcano", "clouds": "many", "water": 10, "mud": 7, "coast": {"a": 1},
            "forest": 1e300,
        }});
        let (r, notes) = Recipe::from_json(&json).unwrap();
        assert_eq!(r.seed, "77");
        assert_eq!(r.get("size"), Some(&Value::Number(crate::settings::largest(Game::S2))));
        assert_eq!(r.get("forest"), Some(&Value::Number(100)));
        assert_eq!(r.get("style"), Some(&setting(Game::S2, "style").unwrap().before));
        assert_eq!(notes.len(), 6, "{notes:?}");
        let again = r.to_json();
        assert_eq!(again["settings"]["style"], "volcano");
        assert_eq!(again["settings"]["clouds"], "many");
        assert_eq!(again["settings"]["mud"], 7);
        assert_eq!(again["weather"], json!([1, 2]));
        // until somebody chooses something else
        let mut r = r;
        r.set("style", "lakes").unwrap();
        assert_eq!(r.to_json()["settings"]["style"], "lakes");
    }

    #[test]
    fn old_names_still_work() {
        let json = json!({ "game": "s4", "settings": { "sea": 80, "style": "isles" } });
        let (r, notes) = Recipe::read(&json, &[("sea", "water")], &[("style", "isles", "islands")]).unwrap();
        assert!(notes.is_empty());
        assert_eq!((r.get("water"), r.get("style")), (Some(&80.into()), Some(&"islands".into())));
    }

    #[test]
    fn what_is_no_recipe() {
        assert!(matches!(Recipe::from_text("{"), Err(Error::NoRecipe)));
        assert!(matches!(Recipe::from_text("hello"), Err(Error::Share(_))));
        assert!(matches!(Recipe::from_json(&json!({ "game": "s9" })), Err(Error::Game(_))));
        assert!(matches!(Recipe::from_json(&json!([])), Err(Error::NoRecipe)));
        let preset = wusel_share::encode(wusel_share::Kind::Preset, "1", &json!({}));
        assert!(matches!(Recipe::from_text(&preset), Err(Error::NoRecipe)));
    }

    #[test]
    fn surprise_leaves_locked_ones_alone() {
        let mut r = Recipe::new(Game::S4, "a");
        r.set("style", "islands").unwrap();
        r.lock("style", true);
        let mut styles = BTreeSet::new();
        for n in 0..40 {
            r.surprise(n);
            assert_eq!(r.get("style"), Some(&"islands".into()));
            assert_eq!(r.get("players"), Some(&4.into()));
            styles.insert(r.get("water").unwrap().to_string());
        }
        assert!(styles.len() > 10);
        assert!(r.set("style", "moon").is_err() && r.set("moon", 1).is_err());
    }

    #[test]
    fn to_another_game() {
        let mut r = Recipe::new(Game::S4, "a");
        r.set("water", 80).unwrap();
        r.set("players", 20).unwrap();
        r.set_game(Game::S2);
        assert_eq!(r.get("size"), Some(&128.into()));
        assert_eq!(r.get("water"), Some(&80.into()));
        assert_eq!(r.get("players"), Some(&20.into()));
        assert_eq!(r.get("theme"), Some(&"greenland".into()));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! What a script says about itself with `mode{…}` or `map{…}`: a lobby shows it before there is a
//! match. The script is run up to there and no further.

use super::api::{self, Of};
use super::desk::{fields, forms, shown};
use super::state::{Kind, Metas, Setting};
use super::{One, Source, words};
use crate::GameId;
use serde::{Deserialize, Serialize};
use wusel_lua::{Args, Error, Host, Lua, Result, Value};

/// A text by language; one for everybody has none.
pub type Words = Vec<(String, String)>;

/// Releases that differ send this to each other: whatever is new needs `#[serde(default)]`, here
/// that of the whole.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Head {
    pub name: Words,
    pub about: Words,
    pub author: String,
    /// The games it is made for; none: all.
    pub games: Vec<GameId>,
    /// Areas the map has to have.
    pub areas: Vec<String>,
    /// A player of its own that the lobby keeps a place for; empty: none.
    pub seat: String,
    /// What people read for it.
    pub seat_name: Words,
    pub settings: Vec<Choice>,
    /// Options of the match that are not for people to choose.
    pub options: Vec<(String, i32)>,
}

/// Something people can choose before the match.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    /// `setting.key` has what was chosen.
    pub key: String,
    pub text: Words,
    pub about: Words,
    pub usual: Setting,
    /// Of numbers.
    pub from: i64,
    pub to: i64,
    /// Of texts: the word for the script, and what people read.
    pub choices: Vec<(String, Words)>,
}

/// For a reader of this language.
pub fn said(words: &Words, language: &str) -> String {
    super::texts::pick(words, language).map_or(String::new(), |w| w.1.clone())
}

/// More steps than any head needs.
const STEPS: u64 = 200_000;

/// What the script says about itself. `Ok(None)`: nothing, as maps may.
pub fn read(kind: Kind, text: &str) -> std::result::Result<Option<Head>, String> {
    let source = Source { kind, name: "script".into(), text: text.into(), settings: Default::default() };
    let mut one = One::new(source, 0, &[])?;
    let Some(thread) = one.own.lines.values().next().map(|l| l.thread) else { return Ok(None) };
    let mut reader = Reader { kind, metas: one.own.metas, head: None };
    one.lua.patience = STEPS;
    let went = one.lua.go_on(&mut reader, thread, Vec::new(), STEPS);
    match (reader.head, went) {
        (Some(head), _) => Ok(Some(head)),
        (None, _) if kind == Kind::Map && !has_head(text) => Ok(None),
        (None, Err(e)) => Err(super::lines::explain(&e)),
        (None, Ok(_)) => Err("a mode begins with mode{ name = … }".into()),
    }
}

/// A map's script may do without.
fn has_head(text: &str) -> bool {
    let words = wusel_lua::words(text.as_bytes()).unwrap_or_default();
    words.windows(2).any(|w| w[0].0.name() == Some("map") && (w[1].0.is("{") || w[1].0.is("(")))
}

/// Answers a script only until its head is there.
struct Reader {
    kind: Kind,
    metas: Metas,
    head: Option<Head>,
}

impl Reader {
    fn words(&self, lua: &Lua, v: &Value) -> Result<Words> {
        match v {
            Value::Text(t) => Ok(vec![(String::new(), t.to_string())]),
            Value::Table(t) => Ok(forms(lua, *t)?.into_iter().filter_map(|(l, forms)| Some((l, forms.into_iter().next_back()?.1))).collect()),
            _ => Err(Error::new(format!("a text is wanted, not {}", shown(v)))),
        }
    }

    fn head(&self, lua: &Lua, v: &Value) -> Result<Head> {
        let mut head = Head::default();
        for (key, v) in fields(lua, v, known(self.kind))? {
            match key.as_str() {
                "name" => head.name = self.words(lua, &v)?,
                "about" => head.about = self.words(lua, &v)?,
                "author" => head.author = api::a_text(&v)?,
                "games" => head.games = games(lua, &v)?,
                "areas" if self.kind == Kind::Mode => head.areas = needed(lua, &v)?.into_iter().filter(|a| a.1.is_none()).map(|a| a.0).collect(),
                "seat" => {
                    let (seat, name) = seat(lua, &v)?;
                    head.seat_name = name.map(|n| self.words(lua, &n)).transpose()?.unwrap_or_else(|| vec![(String::new(), seat.clone())]);
                    head.seat = seat;
                }
                "settings" => head.settings = self.settings(lua, &v)?,
                "options" => head.options = options(lua, &v)?,
                _ => {}
            }
        }
        if self.kind == Kind::Mode && head.name.is_empty() {
            return Err(Error::new("a mode needs a `name`"));
        }
        Ok(head)
    }

    fn settings(&self, lua: &Lua, v: &Value) -> Result<Vec<Choice>> {
        let Value::Table(t) = v else { return Err(Error::new(SETTINGS)) };
        lua.table(*t).iter().map(|(key, v)| setting(lua, api::a_text(&key)?, v, &|v| self.words(lua, v))).collect()
    }
}

/// What may stand in the braces of a setting.
pub(super) const IN_SETTING: &[&str] = &["default", "text", "about", "from", "to", "choices"];

/// What may stand in a head.
pub(super) fn known(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Mode => &["name", "about", "author", "games", "areas", "settings", "seat", "options"],
        Kind::Map => &["name", "about", "author", "areas", "settings", "seat", "options", "names"],
    }
}

const SETTINGS: &str = "settings are written like this: { minutes = { default = 20, from = 5, to = 60, text = … } }";

/// One of the settings, `words`: how texts are read.
pub(super) fn setting(lua: &Lua, key: String, v: &Value, words: &dyn Fn(&Value) -> Result<Words>) -> Result<Choice> {
    let mut c = Choice { key, from: i64::MIN, to: i64::MAX, ..Choice::default() };
    let mut usual = Value::Nil;
    for (key, v) in fields(lua, v, IN_SETTING)? {
        match key.as_str() {
            "default" => usual = v,
            "from" => c.from = v.integer().ok_or_else(|| Error::new(SETTINGS))?,
            "to" => c.to = v.integer().ok_or_else(|| Error::new(SETTINGS))?,
            "choices" => {
                const HOW: &str = "choices are written like this: { \"few\", \"many\" }, or with texts: { few = \"Only a few\" }";
                let Value::Table(t) = v else { return Err(Error::new(HOW)) };
                for (word, text) in lua.table(t).iter() {
                    c.choices.push(match word.text() {
                        Some(word) => (word.to_string(), words(text)?),
                        None => (api::a_text(text)?, vec![(String::new(), api::a_text(text)?)]),
                    });
                }
            }
            "about" => c.about = words(&v)?,
            _ => c.text = words(&v)?,
        }
    }
    c.usual = match usual {
        Value::Bool(b) => Setting::Switch(b),
        Value::Int(n) if c.from <= c.to => Setting::Number(n.clamp(c.from, c.to)),
        Value::Text(t) if c.choices.is_empty() || c.choices.iter().any(|w| w.0 == t.to_string()) => Setting::Text(t.to_string()),
        _ => return Err(Error::new(format!("the setting \"{}\" needs a `default`: a whole number, one of its choices, true or false", c.key))),
    };
    Ok(c)
}

impl Choice {
    /// What comes nearest to it here.
    pub fn fit(&self, chosen: &Setting) -> Setting {
        match (&self.usual, chosen) {
            (Setting::Switch(_), Setting::Switch(b)) => Setting::Switch(*b),
            (Setting::Number(_), Setting::Number(n)) => Setting::Number(*n.max(&self.from).min(&self.to)),
            (Setting::Text(_), Setting::Text(t)) if self.choices.is_empty() || self.choices.iter().any(|c| c.0 == *t) => chosen.clone(),
            _ => self.usual.clone(),
        }
    }
}

/// The games by their short names.
pub(super) fn games(lua: &Lua, v: &Value) -> Result<Vec<GameId>> {
    let all = match v {
        Value::Table(t) => lua.table(*t).list().iter().map(api::a_text).collect::<Result<Vec<_>>>()?,
        v => vec![api::a_text(v)?],
    };
    let one = |w: String| GameId::ALL.into_iter().find(|g| api::game_word(*g) == w).ok_or_else(|| Error::new(format!("there is no game \"{w}\": there are s1, s2, s3, s4 and wl")));
    all.into_iter().map(one).collect()
}

/// Areas a mode needs, and how large a circle in the middle of the map does it if there is none:
/// `{ "hill" }` or `{ hill = 8 }`.
pub(super) fn needed(lua: &Lua, v: &Value) -> Result<Vec<(String, Option<u16>)>> {
    const HOW: &str = "areas are written like this: { \"hill\" }, or with the radius they have on maps without them: { hill = 8 }";
    let Value::Table(t) = v else { return Err(Error::new(HOW)) };
    let one = |(key, v): (Value, &Value)| match (key.text(), v.integer()) {
        (Some(name), Some(r)) if (1..=1000).contains(&r) => Ok((name.to_string(), Some(r as u16))),
        (None, None) => Ok((api::a_text(v)?, None)),
        _ => Err(Error::new(HOW)),
    };
    lua.table(*t).iter().map(one).collect()
}

/// `"raiders"`, or with what people read: `{ raiders = "The raiders" }`.
pub(super) fn seat(lua: &Lua, v: &Value) -> Result<(String, Option<Value>)> {
    const HOW: &str = "a seat is written like this: \"raiders\", or { raiders = text{ en = \"The raiders\" } }";
    let (name, text) = match v {
        Value::Text(t) => (t.to_string(), None),
        Value::Table(t) if lua.table(*t).iter().count() == 1 => {
            let (key, text) = lua.table(*t).iter().next().ok_or_else(|| Error::new(HOW))?;
            (api::a_text(&key).map_err(|_| Error::new(HOW))?, Some(text.clone()))
        }
        _ => return Err(Error::new(HOW)),
    };
    if name.is_empty() || name.len() > 40 { Err(Error::new(HOW)) } else { Ok((name, text)) }
}

/// Options of the match by name, with a number, a word or yes and no.
pub(super) fn options(lua: &Lua, v: &Value) -> Result<Vec<(String, i32)>> {
    use wusel_options::{Kind, OPTIONS, Scope, find, tribes};
    let Value::Table(t) = v else { return Err(Error::new("options are written like this: { cheats = false, goal = \"usual\" }")) };
    let one = |(key, v): (Value, &Value)| {
        let key = api::a_text(&key)?;
        if let (true, Value::Bool(on)) = (wusel_options::BECAME.iter().any(|b| b.0 == key), v) {
            return Ok((key, i32::from(*on)));
        }
        match v {
            Value::Bool(on) if tribes::was_option(&key) => return Ok((key, i32::from(*on))),
            Value::Int(n) if tribes::was_option(&key) => return Ok((key, i32::from(*n != 0))),
            _ => {}
        }
        let there = OPTIONS.iter().filter(|o| o.scope == Scope::Rule);
        let o = find(&key).filter(|o| o.scope == Scope::Rule).ok_or_else(|| Error::new(format!("there is no option \"{key}\"{}", words::did_you_mean(&key, there.map(|o| o.key)))))?;
        let value = match (v, o.kind) {
            (Value::Bool(b), _) => i32::from(*b),
            (Value::Int(n), _) => i32::try_from(*n).unwrap_or(i32::MAX),
            (v, Kind::Choice(all)) => {
                let word = api::a_text(v)?;
                let at = all.iter().position(|w| w.0 == word);
                at.ok_or_else(|| Error::new(format!("the option \"{key}\" cannot be \"{word}\"{}", words::did_you_mean(&word, all.iter().map(|w| w.0)))))? as i32
            }
            _ => return Err(Error::new(format!("the option \"{key}\" cannot be {}", shown(v)))),
        };
        Ok((o.key.to_owned(), o.clean(value)))
    };
    let mut all = lua.table(*t).iter().map(one).collect::<Result<Vec<_>>>()?;
    wusel_options::renew_rules(&mut all);
    // (until 0.5 this was the option for the tribes of Settlers III in Settlers IV as well)
    if all.iter().any(|o| o.0 == "more_tribes" && o.1 != 0) && !all.iter().any(|o| o.0 == tribes::KEY) {
        all.push((tribes::KEY.into(), tribes::OWN | tribes::OF_THREE));
    }
    Ok(all)
}

impl Host for Reader {
    fn call(&mut self, lua: &mut Lua, n: u32, args: Args) -> Result<Vec<Value>> {
        let row = api::natives().get(n as usize).and_then(|n| n.rows.first()).filter(|r| r.of == Of::Global);
        match (row.map(|r| r.name), self.kind) {
            (Some("text"), _) => {
                let t = args.table(0)?;
                forms(lua, t)?;
                lua.table_mut(t).meta = Some(self.metas.text);
                Ok(vec![Value::Table(t)])
            }
            (Some("mode"), Kind::Mode) | (Some("map"), Kind::Map) => {
                self.head = Some(self.head(lua, args.get(0))?);
                Err(Error::new("that is enough"))
            }
            (Some("mode"), Kind::Map) => Err(Error::new("the script of a map begins with map{ … }, `mode` is for modes")),
            _ => Err(Error::new(format!("{} has to stand before everything else", if self.kind == Kind::Mode { "mode{ … }" } else { "map{ … }" }))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_head_is_read_without_a_match() {
        let head = read(
            Kind::Mode,
            r#"
            local minutes = 4 * 5
            mode{
              name = text{ en = "Waves", de = "Wellen" }, about = "More and more.", author = "Somebody",
              games = { "s3", "s4" }, areas = { "gate", hill = 8 }, seat = { raiders = "Raiders" },
              options = { cheats = false, goal = "usual" },
              settings = {
                minutes = { default = minutes, from = 5, to = 60, text = "Minutes" },
                guards = { default = true },
                size = { default = "few", choices = { few = text{ en = "A few", de = "Wenige" }, many = "Many" } },
              },
            }
            players:give("board", 5)"#,
        );
        let head = head.unwrap().unwrap();
        assert_eq!(head.name[1], ("de".to_owned(), "Wellen".to_owned()));
        assert_eq!((head.games, head.areas, head.seat.as_str()), (vec![GameId::S3, GameId::S4], vec!["gate".to_owned()], "raiders"));
        assert_eq!(head.seat_name, [(String::new(), "Raiders".to_owned())]);
        assert_eq!(head.options, [("cheats".to_owned(), 0), ("goal".to_owned(), 0)]);
        let [minutes, guards, size] = &head.settings[..] else { panic!("{:?}", head.settings) };
        assert_eq!([minutes.fit(&Setting::Number(3)), minutes.fit(&Setting::Switch(true))], [Setting::Number(5), Setting::Number(20)]);
        assert_eq!(guards.usual, Setting::Switch(true));
        assert_eq!(size.fit(&Setting::Text("many".into())), Setting::Text("many".into()));
        assert_eq!(size.fit(&Setting::Text("lots".into())), Setting::Text("few".into()));
    }

    /// Scripts of earlier releases allow the tribes with the options there were then.
    #[test]
    fn tribes_as_older_scripts_say_it() {
        use wusel_options::tribes::{DARK, OF_THREE, OWN, allowed};
        let head = |options: &str| read(Kind::Mode, &format!("mode{{ name = \"Old\", options = {{ {options} }} }}")).unwrap().unwrap().options;
        for (options, tribes) in [
            ("dark_tribe = true", OWN | DARK),
            ("dark_tribe = 1", OWN | DARK),
            ("dark_tribe = false", OWN),
            ("more_tribes = true", OWN | OF_THREE),
            ("more_tribes = false", OWN),
            ("dark_tribe = true, more_tribes = true", OWN | DARK | OF_THREE),
            ("more_tribes = true, tribes = 2", 2),
        ] {
            let all = head(options);
            assert!(all.iter().all(|o| o.0 != "dark_tribe"), "{options}: {all:?}");
            assert_eq!(allowed(&all), tribes, "{options}");
        }
    }

    #[test]
    fn what_is_wrong_with_a_head_is_said() {
        let wrong = |kind, text: &str| read(kind, text).unwrap_err();
        assert!(wrong(Kind::Mode, "print(1)").contains("mode{"));
        assert_eq!(wrong(Kind::Mode, "\nwait(3)"), "line 2: mode{ … } has to stand before everything else");
        assert_eq!(wrong(Kind::Mode, "mode{ nam = 1 }"), "line 1: there is no `nam` here. Did you mean \"name\"?");
        assert!(wrong(Kind::Mode, "mode{ name = 'a', games = { 's5' } }").contains("there is no game \"s5\""));
        assert!(wrong(Kind::Mode, "mode{ name = 'a', options = { cheat = 1 } }").contains("Did you mean \"cheats\"?"));
        assert!(wrong(Kind::Mode, "mode{ name = 'a', settings = { n = { from = 1 } } }").contains("needs a `default`"));
        assert!(wrong(Kind::Mode, "while true do end").contains("does not come to an end"));
        assert_eq!(read(Kind::Map, "players:say('Hello!')"), Ok(None));
        assert!(wrong(Kind::Map, "wait(1) map{ about = 'x' }").contains("map{ … } has to stand"));
        assert_eq!(read(Kind::Map, "map{ about = 'x' }").unwrap().unwrap().about, [(String::new(), "x".to_owned())]);
    }
}

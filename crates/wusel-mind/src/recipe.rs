// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player-made computer player is made of, as JSON.
//!
//! Recipes come from strangers and from other versions of the engine:
//!
//! - whatever is in there, reading ends with a recipe inside the limits or with a [`Bad`];
//! - names this version does not know stay in the recipe and are written again ([`Problem`]s
//!   tell the player); a rule with an unknown question sleeps, an unknown action is left out;
//! - what a recipe does not mention means "as if nobody had thought of it": 50 for a trait.
//!
//! ```
//! use wusel_mind::recipe::Recipe;
//!
//! let (recipe, problems) = Recipe::read(r#"{
//!     "id": "mind-otter", "name": "Otter", "author": "Anna", "games": ["s4"],
//!     "character": { "attack": 80, "humour": 99 },
//!     "plan": [{ "key": 1, "name": "Start", "want": [{ "what": "woodcutter", "count": 4 }] }],
//!     "rules": [{ "when": [{ "ask": "soldiers", "is": "min", "than": 60 }],
//!                 "then": [{ "do": "attack", "of": "weakest", "n": 80 }], "pause": 5 }],
//!     "cheats": { "goods": { "amount": 10, "every": 120 } }
//! }"#).unwrap();
//! assert_eq!(problems.len(), 1, "nobody knows humour yet");
//! assert!(recipe.to_text().contains("humour"), "but it is not lost");
//! ```

use crate::script;
use crate::words::{self, Act, Ask, GOALS, Kind, NEUTRAL, Of, Text, Trait, Unit, Whom, say};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use wusel_match::GameId;
use wusel_match::ai::{Cheat, Gift, MOST_RECIPE};

pub const MOST_STAGES: usize = 12;
pub const MOST_WANTS: usize = 24;
pub const MOST_RULES: usize = 40;
/// Conditions, and actions, of one rule.
pub const MOST_PARTS: usize = 5;
/// Letters of a name, and of the text about it.
pub const MOST_NAME: usize = 40;
pub const MOST_ABOUT: usize = 300;
/// Minutes.
pub const MOST_PAUSE: i64 = 60;
pub const MOST_STAGE_MINUTES: i64 = 120;
/// Names nobody knows, at each place. More is no recipe of a later version.
const MOST_UNKNOWN: usize = 50;

/// Every id begins with it. Those of the engine's own styles do not, so nobody can send a
/// recipe that passes for one of them.
pub const ID: &str = "mind-";

type Extra = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recipe {
    /// [`ID`] and small letters and digits. Copies get a new one.
    pub id: String,
    pub name: String,
    pub author: String,
    pub about: String,
    /// `s4`, `s2`: those it was made for.
    pub games: Vec<String>,
    /// 0 to 100 for each trait.
    pub character: BTreeMap<String, i64>,
    pub plan: Vec<Stage>,
    pub rules: Vec<Rule>,
    /// By [`Cheat::name`]: `true`, or amount and seconds of a gift.
    pub cheats: BTreeMap<String, Value>,
    /// A program that runs beside plan and rules ([`crate::script`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub script: String,
    /// What this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

fn yes() -> bool {
    true
}
fn is_true(b: &bool) -> bool {
    *b
}
fn is_zero(n: &i64) -> bool {
    *n == 0
}

/// A part of the plan. It ends when it has everything it wants or its time is up; the last one
/// never ends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// Its number for rules that lead here. It stays when stages are moved.
    #[serde(default)]
    pub key: u16,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub on: bool,
    /// At most; 0: until it has everything.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub minutes: i64,
    /// Traits that are different in this stage.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub character: BTreeMap<String, i64>,
    /// The most important first. Buildings that earlier stages wanted stay wanted, after these;
    /// goals that say when it is enough (soldiers, land) end with their stage.
    #[serde(default)]
    pub want: Vec<Want>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for Stage {
    fn default() -> Stage {
        Stage { key: 0, name: String::new(), on: true, minutes: 0, character: BTreeMap::new(), want: Vec::new(), extra: Extra::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Want {
    /// A building, `soldiers` or `land`.
    pub what: String,
    #[serde(default)]
    pub count: i64,
    #[serde(flatten)]
    pub extra: Extra,
}

/// When all conditions hold, everything in `then` is done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub on: bool,
    #[serde(default)]
    pub when: Vec<Condition>,
    #[serde(default)]
    pub then: Vec<Deed>,
    /// Minutes until it can happen again.
    #[serde(default)]
    pub pause: i64,
    /// How often at all; 0: no limit.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub times: i64,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for Rule {
    fn default() -> Rule {
        Rule { name: String::new(), on: true, when: Vec::new(), then: Vec::new(), pause: 1, times: 0, extra: Extra::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Condition {
    pub ask: String,
    /// The building, good or stage it is about.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub of: String,
    /// `min` (at least), `below`, `yes` or `no`.
    #[serde(default)]
    pub is: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub than: i64,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Deed {
    #[serde(rename = "do")]
    pub act: String,
    /// The building, good, enemy, trait or stage it is about.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub of: String,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub n: i64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub minutes: i64,
    #[serde(flatten)]
    pub extra: Extra,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    Min,
    Below,
    Yes,
    No,
}

pub const IS: [(Is, &str, Text); 4] = [
    (Is::Min, "min", ["at least", "mindestens", "al menos", "au moins", "не меньше", "至少", "co najmniej"]),
    (Is::Below, "below", ["less than", "weniger als", "menos de", "moins de", "меньше", "少于", "mniej niż"]),
    (Is::Yes, "yes", ["yes", "ja", "sí", "oui", "да", "是", "tak"]),
    (Is::No, "no", ["no", "nein", "no", "non", "нет", "否", "nie"]),
];

impl Is {
    pub fn named(name: &str) -> Option<Is> {
        IS.iter().find(|i| i.1 == name).map(|i| i.0)
    }
    pub fn name(self) -> &'static str {
        IS[self as usize].1
    }
    /// Those that fit a question.
    pub fn of(unit: Unit) -> &'static [Is] {
        if unit == Unit::YesNo { &[Is::Yes, Is::No] } else { &[Is::Min, Is::Below] }
    }
}

// ------------------------------------------------------------------ what can be wrong

/// No recipe at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bad {
    TooBig,
    /// No JSON, or something else in its places.
    Damaged(String),
    /// The text to paste has no code, or one for something else.
    Code(wusel_share::Error),
}

impl std::fmt::Display for Bad {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.text("en"))
    }
}

impl std::error::Error for Bad {}

impl Bad {
    pub fn text(&self, language: &str) -> String {
        let text = match self {
            Bad::TooBig => ["It is too big.", "Er ist zu groß.", "Es demasiado grande.", "Elle est trop grosse.", "Он слишком большой.", "内容过大。", "Jest za duży."],
            Bad::Damaged(_) | Bad::Code(wusel_share::Error::Damaged) => {
                ["It is damaged.", "Er ist beschädigt.", "Está dañado.", "Elle est endommagée.", "Он повреждён.", "内容已损坏。", "Jest uszkodzony."]
            }
            Bad::Code(wusel_share::Error::None) => [
                "There is no computer player in this text.",
                "In diesem Text ist kein Computerspieler.",
                "En este texto no hay ningún jugador del ordenador.",
                "Ce texte ne contient aucun joueur de l'ordinateur.",
                "В этом тексте нет компьютерного игрока.",
                "此文本中没有电脑玩家。",
                "W tym tekście nie ma gracza komputerowego.",
            ],
            Bad::Code(wusel_share::Error::Cut) => [
                "The end of the text is missing.",
                "Das Ende des Textes fehlt.",
                "Falta el final del texto.",
                "La fin du texte manque.",
                "Не хватает конца текста.",
                "文本末尾缺失。",
                "Brakuje końca tekstu.",
            ],
            Bad::Code(wusel_share::Error::Newer) => [
                "It needs a newer version of the engine.",
                "Er braucht eine neuere Version der Engine.",
                "Necesita una versión más nueva del motor.",
                "Il faut une version plus récente du moteur.",
                "Нужна более новая версия движка.",
                "需要更新版本的引擎。",
                "Potrzebuje nowszej wersji silnika.",
            ],
        };
        say(&text, language).into()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Whole,
    /// Position in [`Recipe::plan`].
    Stage(usize),
    /// Position in [`Recipe::rules`].
    Rule(usize),
    /// A line of [`Recipe::script`]; 0: nobody knows which.
    Script(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// Nobody here knows the name.
    Unknown,
    /// Known, but none of its games has it.
    NotInGames,
    /// The list was too long; the rest is gone.
    TooMany,
    /// In a program; the name is all there is to say, in English.
    Mistake,
}

/// Something in a recipe that does not work here. The rest does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub place: Place,
    pub what: What,
    /// The name as it stands in the recipe.
    pub name: String,
}

const SCRIPT: Text = ["Script", "Skript", "Script", "Script", "Скрипт", "脚本", "Skrypt"];

impl Problem {
    pub fn text(&self, language: &str) -> String {
        let what: Text = match self.what {
            What::Mistake => [""; 7],
            What::Unknown => ["this version does not know", "kennt diese Version nicht", "esta versión no conoce", "inconnu de cette version", "эта версия не знает", "此版本不识别", "ta wersja nie zna"],
            What::NotInGames => [
                "not in the chosen games",
                "gibt es in den gewählten Spielen nicht",
                "no existe en los juegos elegidos",
                "n'existe pas dans les jeux choisis",
                "нет в выбранных играх",
                "所选游戏中没有",
                "nie ma w wybranych grach",
            ],
            What::TooMany => ["too many, the rest was left out", "zu viele, der Rest wurde weggelassen", "demasiados, se omitió el resto", "trop, le reste a été omis", "слишком много, остальное пропущено", "过多，其余已省略", "za dużo, resztę pominięto"],
        };
        let place = match self.place {
            Place::Whole => String::new(),
            Place::Stage(i) => format!("{} {}: ", say(&["Stage", "Phase", "Fase", "Phase", "Этап", "阶段", "Etap"], language), i + 1),
            Place::Rule(i) => format!("{} {}: ", say(&["Rule", "Regel", "Regla", "Règle", "Правило", "规则", "Zasada"], language), i + 1),
            Place::Script(0) => format!("{}: ", say(&SCRIPT, language)),
            Place::Script(n) => format!("{}, {} {n}: ", say(&SCRIPT, language), say(&["line", "Zeile", "línea", "ligne", "строка", "行", "wiersz"], language)),
        };
        if self.what == What::Mistake {
            return format!("{place}{}", self.name);
        }
        format!("{place}{} – {}", self.name, say(&what, language))
    }
}

// ------------------------------------------------------------------ reading and writing

/// Letters to show, no more than so many: nothing that breaks lines or turns the direction of
/// what stands around it.
fn clean(text: &str, most: usize) -> String {
    let odd = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let text: String = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !odd(*c)).take(most).collect();
    text.trim().to_owned()
}

/// The same for a text of many lines, whole.
fn clean_lines(text: &str) -> String {
    let odd = |c: char| c.is_control() && !matches!(c, '\n' | '\t') || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}');
    if text.contains(odd) { text.replace("\r\n", "\n").chars().filter(|c| !odd(*c)).collect() } else { text.to_owned() }
}

pub fn game_name(game: GameId) -> &'static str {
    match game {
        GameId::S1 => "s1",
        GameId::S2 => "s2",
        GameId::S3 => "s3",
        GameId::S4 => "s4",
        GameId::Wl => "wl",
    }
}

pub fn game_named(name: &str) -> Option<GameId> {
    GameId::ALL.into_iter().find(|g| game_name(*g) == name)
}

struct Tidy {
    games: Vec<GameId>,
    problems: Vec<Problem>,
}

impl Tidy {
    fn add(&mut self, place: Place, what: What, name: &str) {
        let problem = Problem { place, what, name: clean(name, MOST_NAME) };
        if self.problems.len() < 100 && !self.problems.contains(&problem) {
            self.problems.push(problem);
        }
    }

    fn cut<T>(&mut self, place: Place, name: &str, list: &mut Vec<T>, most: usize) {
        if list.len() > most {
            list.truncate(most);
            self.add(place, What::TooMany, name);
        }
    }

    fn extra(&mut self, place: Place, extra: &mut Extra) {
        let names: Vec<String> = extra.keys().skip(MOST_UNKNOWN).cloned().collect();
        for n in names {
            extra.remove(&n);
        }
        for n in extra.keys() {
            self.add(place, What::Unknown, n);
        }
    }

    /// Is one of them in the games of the recipe?
    fn here(&mut self, place: Place, name: &str, games: &[GameId]) {
        if !self.games.is_empty() && !self.games.iter().any(|g| games.contains(g)) {
            self.add(place, What::NotInGames, name);
        }
    }

    fn character(&mut self, place: Place, character: &mut BTreeMap<String, i64>) {
        while character.len() > MOST_UNKNOWN {
            character.pop_last();
        }
        for (name, v) in std::mem::take(character) {
            let today = words::today(Kind::Trait, &name).to_owned();
            match Trait::named(&today) {
                Some(t) => self.here(place, &name, t.words().games),
                None => self.add(place, What::Unknown, &name),
            }
            character.insert(today, v.clamp(0, 100));
        }
    }

    /// What a question or an action is about.
    fn of(&mut self, place: Place, of: Of, name: &mut String, keys: &[u16]) {
        let known = match of {
            Of::Nothing => {
                name.clear();
                return;
            }
            Of::Building | Of::Good | Of::Ground => {
                *name = words::today(Kind::Thing, name).to_owned();
                let thing = if of == Of::Building { words::building_named(name) } else { words::good_named(name) };
                if let Some(t) = thing {
                    let games: Vec<GameId> = GameId::ALL.into_iter().filter(|g| t.is_in(*g)).collect();
                    self.here(place, name, &games);
                }
                thing.is_some() && (of != Of::Ground || words::GROUND.iter().any(|g| g.0 == *name))
            }
            Of::Enemy => {
                if name.is_empty() {
                    *name = Whom::default().name().into();
                }
                Whom::named(name).is_some()
            }
            Of::Trait => {
                *name = words::today(Kind::Trait, name).to_owned();
                Trait::named(name).is_some()
            }
            // empty: the next one
            Of::Stage => name.is_empty() || name.parse().is_ok_and(|k: u16| keys.contains(&k)),
        };
        if !known {
            self.add(place, What::Unknown, name);
        }
    }
}

impl Recipe {
    /// Read a file's or a seat's text.
    pub fn read(text: &str) -> Result<(Recipe, Vec<Problem>), Bad> {
        if text.len() > MOST_RECIPE {
            return Err(Bad::TooBig);
        }
        Recipe::from_value(serde_json::from_str(text).map_err(|e| Bad::Damaged(e.to_string()))?)
    }

    pub fn from_value(value: Value) -> Result<(Recipe, Vec<Problem>), Bad> {
        if value.to_string().len() > MOST_RECIPE {
            return Err(Bad::TooBig);
        }
        let mut recipe: Recipe = serde_json::from_value(value).map_err(|e| Bad::Damaged(e.to_string()))?;
        let problems = recipe.tidy();
        if recipe.to_text().len() > MOST_RECIPE {
            return Err(Bad::TooBig);
        }
        Ok((recipe, problems))
    }

    /// The first computer player in a text somebody has pasted.
    pub fn from_code(text: &str) -> Result<(Recipe, Vec<Problem>), Bad> {
        let shared = wusel_share::find(text).map_err(Bad::Code)?;
        if shared.kind != wusel_share::Kind::Ai {
            return Err(Bad::Code(wusel_share::Error::None));
        }
        Recipe::from_value(shared.data)
    }

    /// `engine`: the version of the engine, for whoever reads it.
    pub fn to_code(&self, engine: &str) -> String {
        wusel_share::encode(wusel_share::Kind::Ai, engine, self)
    }

    /// As short as it can be: it travels with the seat.
    pub fn to_text(&self) -> String {
        // plain data: this cannot fail
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Whether there is room for more.
    pub fn fits(&self) -> bool {
        self.to_text().len() <= MOST_RECIPE
    }

    /// Names of today, numbers and lists inside the limits, and what this version cannot use.
    pub fn tidy(&mut self) -> Vec<Problem> {
        let mut t = Tidy { games: Vec::new(), problems: Vec::new() };
        self.name = clean(&self.name, MOST_NAME);
        self.author = clean(&self.author, MOST_NAME);
        self.about = clean(&self.about, MOST_ABOUT);
        self.id = clean(&self.id, 64);
        t.cut(Place::Whole, "games", &mut self.games, 8);
        for name in &self.games {
            match game_named(name) {
                Some(g) => t.games.push(g),
                None => t.add(Place::Whole, What::Unknown, name),
            }
        }
        t.character(Place::Whole, &mut self.character);
        t.extra(Place::Whole, &mut self.extra);
        self.tidy_cheats(&mut t);
        self.script = clean_lines(&self.script);
        if self.script.trim().is_empty() {
            self.script.clear();
        } else {
            let found = script::mistakes(&self.script).into_iter().take(20);
            t.problems.extend(found.map(|f| Problem { place: Place::Script(f.line), what: What::Mistake, name: clean(&f.text, 300) }));
        }

        t.cut(Place::Whole, "plan", &mut self.plan, MOST_STAGES);
        self.number_stages();
        let keys: Vec<u16> = self.plan.iter().map(|s| s.key).collect();
        for (i, s) in self.plan.iter_mut().enumerate() {
            let place = Place::Stage(i);
            s.name = clean(&s.name, MOST_NAME);
            s.minutes = s.minutes.clamp(0, MOST_STAGE_MINUTES);
            t.character(place, &mut s.character);
            t.extra(place, &mut s.extra);
            t.cut(place, "want", &mut s.want, MOST_WANTS);
            for w in &mut s.want {
                w.what = words::today(Kind::Thing, &w.what).to_owned();
                t.extra(place, &mut w.extra);
                if let Some(goal) = GOALS.iter().find(|g| g.0 == w.what) {
                    w.count = w.count.clamp(0, goal.2);
                } else {
                    t.of(place, Of::Building, &mut w.what, &keys);
                    w.count = w.count.clamp(0, 100);
                }
            }
        }
        t.cut(Place::Whole, "rules", &mut self.rules, MOST_RULES);
        for (i, r) in self.rules.iter_mut().enumerate() {
            let place = Place::Rule(i);
            r.name = clean(&r.name, MOST_NAME);
            r.pause = r.pause.clamp(0, MOST_PAUSE);
            r.times = r.times.clamp(0, 1000);
            t.extra(place, &mut r.extra);
            t.cut(place, "when", &mut r.when, MOST_PARTS);
            t.cut(place, "then", &mut r.then, MOST_PARTS);
            for c in &mut r.when {
                c.ask = words::today(Kind::Ask, &c.ask).to_owned();
                t.extra(place, &mut c.extra);
                let Some(ask) = Ask::named(&c.ask) else {
                    t.add(place, What::Unknown, &c.ask);
                    continue;
                };
                let w = ask.words();
                t.here(place, &c.ask, w.games);
                t.of(place, w.of, &mut c.of, &keys);
                match Is::named(&c.is) {
                    None if c.is.is_empty() => c.is = Is::of(w.unit)[0].name().into(),
                    None => t.add(place, What::Unknown, &c.is),
                    Some(is) if !Is::of(w.unit).contains(&is) => c.is = Is::of(w.unit)[0].name().into(),
                    Some(_) => {}
                }
                c.than = if w.unit == Unit::YesNo { 0 } else { c.than.clamp(w.from, w.to) };
            }
            for d in &mut r.then {
                d.act = words::today(Kind::Deed, &d.act).to_owned();
                t.extra(place, &mut d.extra);
                let Some(act) = Act::named(&d.act) else {
                    t.add(place, What::Unknown, &d.act);
                    continue;
                };
                let w = act.words();
                t.here(place, &d.act, w.games);
                t.of(place, w.of, &mut d.of, &keys);
                let number = |n: &Option<words::Number>, v: i64| n.as_ref().map_or(0, |n| v.clamp(n.from, n.to));
                d.n = number(&w.n, d.n);
                d.minutes = number(&w.minutes, d.minutes);
            }
        }
        t.problems
    }

    fn tidy_cheats(&mut self, t: &mut Tidy) {
        while self.cheats.len() > MOST_UNKNOWN {
            self.cheats.pop_last();
        }
        let named: Vec<(String, Option<Cheat>)> = self.cheats.keys().map(|n| (n.clone(), Cheat::from_name(n))).collect();
        for (name, cheat) in named {
            match cheat {
                None => t.add(Place::Whole, What::Unknown, &name),
                Some(c) if self.cheats[&name] != Value::Bool(false) => {
                    let gift = self.gift(c);
                    self.set_cheat(c, true, gift);
                }
                Some(_) => _ = self.cheats.remove(&name),
            }
        }
    }

    /// Every stage gets a number of its own.
    pub fn number_stages(&mut self) {
        let mut used = Vec::new();
        for i in 0..self.plan.len() {
            let key = self.plan[i].key;
            let free = |used: &[u16], plan: &[Stage]| (1..=u16::MAX).find(|k| !used.contains(k) && plan.iter().all(|s| s.key != *k));
            if key == 0 || used.contains(&key) {
                self.plan[i].key = free(&used, &self.plan).unwrap_or_default();
            }
            used.push(self.plan[i].key);
        }
    }

    pub fn has_cheat(&self, cheat: Cheat) -> bool {
        self.cheats.contains_key(cheat.name())
    }

    /// All it may, in the order of [`Cheat`].
    pub fn cheats(&self) -> Vec<Cheat> {
        Cheat::ALL.into_iter().filter(|c| self.has_cheat(*c)).collect()
    }

    /// How much a cheat gives; `None`: it is none that gives.
    pub fn gift(&self, cheat: Cheat) -> Option<Gift> {
        let usual = Gift::usual(cheat)?;
        let of = |name: &str, usual: u16| {
            let v = self.cheats.get(cheat.name()).and_then(|v| v.get(name)).and_then(Value::as_i64);
            v.map_or(usual, |v| v.clamp(0, u16::MAX.into()) as u16)
        };
        Some(Gift { cheat, amount: of("amount", usual.amount), seconds: of("every", usual.seconds) }.limited())
    }

    pub fn set_cheat(&mut self, cheat: Cheat, on: bool, gift: Option<Gift>) {
        if !on {
            self.cheats.remove(cheat.name());
            return;
        }
        let value = match gift.or_else(|| self.gift(cheat)) {
            Some(g) => {
                let g = Gift { cheat, ..g }.limited();
                serde_json::json!({ "amount": g.amount, "every": g.seconds })
            }
            None => Value::Bool(true),
        };
        self.cheats.insert(cheat.name().into(), value);
    }

    /// The games it is for that this version knows.
    pub fn game_ids(&self) -> Vec<GameId> {
        let mut games: Vec<GameId> = self.games.iter().filter_map(|g| game_named(g)).collect();
        games.sort();
        games.dedup();
        games
    }

    /// 0 to 100.
    pub fn character(&self, t: Trait) -> i32 {
        self.character.get(t.words().name).map_or(NEUTRAL, |v| *v as i32)
    }

    pub fn has_own_id(&self) -> bool {
        let rest = self.id.strip_prefix(ID).unwrap_or("");
        (1..=24).contains(&rest.len()) && rest.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }

    /// The same under a new id, as somebody's own.
    pub fn copy(&self, name: &str, author: &str) -> Recipe {
        Recipe { id: fresh_id(), name: clean(name, MOST_NAME), author: clean(author, MOST_NAME), ..self.clone() }
    }
}

/// An id that nobody has yet.
pub fn fresh_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // the hash maps of the standard library begin with chance
    let mut n = std::collections::hash_map::RandomState::new().build_hasher().finish();
    let letters = b"abcdefghijkmnpqrstuvwxyz23456789";
    let rest: String = (0..12)
        .map(|_| {
            let c = letters[(n % 32) as usize];
            n /= 32;
            char::from(c)
        })
        .collect();
    format!("{ID}{rest}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// What the packing of codes knows beforehand, see `wusel_share`. Only written before the first
    /// release with a new version of the packing.
    #[test]
    fn usual_words() {
        let all: String = crate::styles::all().iter().map(|r| json!({ "data": r }).to_string()).filter(|t| t.is_ascii()).collect();
        let words = &all[all.len().saturating_sub(30_000)..];
        if std::env::var_os("WUSEL_WRITE_WORDS").is_some() {
            std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../wusel-share/words/ai-2.json"), words).unwrap();
        }
        assert!(words.len() > 1000);
    }

    fn full() -> Value {
        json!({
            "id": "mind-abc", "name": "A", "author": "B", "about": "C", "games": ["s4", "s9"],
            "character": { "attack": 700, "humour": 3 },
            "plan": [
                { "key": 4, "name": "One", "want": [{ "what": "woodcutter", "count": 9999 }, { "what": "moon-base", "count": 1 }], "colour": "red" },
                { "key": 4, "minutes": -5, "want": [{ "what": "soldiers", "count": 30 }] }
            ],
            "rules": [
                { "when": [{ "ask": "soldiers", "is": "min", "than": 10 }, { "ask": "weather" }], "then": [{ "do": "attack", "of": "", "n": 5 }] },
                { "when": [{ "ask": "attacking", "is": "min", "than": 9 }], "then": [{ "do": "stage", "of": "4" }, { "do": "dance" }, { "do": "stage", "of": "77" }], "pause": 1000 },
                { "when": [{ "ask": "buildings", "of": "brewery", "is": "below", "than": 2 }], "then": [] }
            ],
            "cheats": { "sight": true, "goods": { "amount": 5000 }, "time-travel": true, "mines": false }
        })
    }

    #[test]
    fn unknown_names_stay_and_are_told() {
        let (r, problems) = Recipe::from_value(full()).unwrap();
        let names: Vec<_> = problems.iter().map(|p| (p.place, p.what, p.name.as_str())).collect();
        let unknown = |place, name| (place, What::Unknown, name);
        for wanted in [
            unknown(Place::Whole, "s9"),
            unknown(Place::Whole, "humour"),
            unknown(Place::Whole, "time-travel"),
            unknown(Place::Stage(0), "colour"),
            unknown(Place::Stage(0), "moon-base"),
            unknown(Place::Rule(0), "weather"),
            unknown(Place::Rule(1), "dance"),
            unknown(Place::Rule(1), "77"),
            (Place::Rule(2), What::NotInGames, "brewery"),
        ] {
            assert!(names.contains(&wanted), "{wanted:?} is not in {names:?}");
        }
        assert_eq!(names.len(), 9);
        for p in &problems {
            assert!(words::LANGUAGES.iter().all(|l| p.text(l).contains(&p.name)));
        }
        let text = r.to_text();
        for kept in ["humour", "moon-base", "colour", "weather", "dance", "time-travel", "s9"] {
            assert!(text.contains(kept), "{kept} is lost");
        }
        assert_eq!(Recipe::read(&text).unwrap(), (r.clone(), problems), "nothing changes any more");
        // the limits
        assert_eq!((r.character["attack"], r.plan[0].want[0].count, r.plan[1].minutes, r.rules[1].pause), (100, 100, 0, MOST_PAUSE));
        assert_eq!((r.plan[0].key, r.plan[1].key), (4, 1), "every stage has its own number");
        assert_eq!((r.rules[0].then[0].of.as_str(), r.rules[0].then[0].n), ("easiest", 10));
        assert_eq!((r.rules[1].when[0].is.as_str(), r.rules[1].when[0].than), ("yes", 0));
        assert_eq!(r.cheats(), [Cheat::Sight, Cheat::Goods]);
        assert_eq!(r.gift(Cheat::Goods), Some(Gift { cheat: Cheat::Goods, amount: 100, seconds: 120 }));
    }

    #[test]
    fn codes_and_copies() {
        let (r, _) = Recipe::from_value(full()).unwrap();
        let code = r.to_code("0.3.1");
        assert!(code.starts_with("WuselAi2-"));
        assert_eq!(Recipe::from_code(&format!("look:\n> {code} !")).unwrap().0, r);
        assert_eq!(Recipe::from_code("nothing"), Err(Bad::Code(wusel_share::Error::None)));
        assert_eq!(Recipe::from_code(&code[..code.len() - 9]), Err(Bad::Code(wusel_share::Error::Cut)));
        let map = wusel_share::encode(wusel_share::Kind::Map, "1", &json!({}));
        assert_eq!(Recipe::from_code(&map), Err(Bad::Code(wusel_share::Error::None)));
        let copy = r.copy("New", "Me");
        assert!(copy.has_own_id() && copy.id != r.id && copy.rules == r.rules && copy.author == "Me");
        assert_ne!(fresh_id(), fresh_id());
    }

    /// From strangers: anything can be in there.
    #[test]
    fn nothing_breaks_it() {
        let text = full().to_string();
        for cut in 0..text.len() {
            if text.is_char_boundary(cut) {
                assert!(Recipe::read(&text[..cut]).is_err());
            }
        }
        for bad in [json!(5), json!([]), json!({ "plan": 5 }), json!({ "rules": [{ "when": [{}] }] }), json!({ "character": { "attack": "x" } })] {
            assert!(matches!(Recipe::from_value(bad), Err(Bad::Damaged(_))));
        }
        assert!(Recipe::from_value(json!({})).is_ok());
        assert_eq!(Recipe::read(&" ".repeat(MOST_RECIPE + 1)), Err(Bad::TooBig));
        assert!(Recipe::read(&format!("{}1{}", "[".repeat(8000), "]".repeat(8000))).is_err());
        let many = json!({ "rules": vec![json!({ "then": vec![json!({ "do": "expand" }); 9] }); 60], "name": "\u{202e}x\ny\u{0}".repeat(100) });
        let (r, problems) = Recipe::from_value(many).unwrap();
        assert_eq!((r.rules.len(), r.rules[0].then.len()), (MOST_RULES, MOST_PARTS));
        assert!(problems.iter().any(|p| p.what == What::TooMany && p.place == Place::Whole));
        assert!(r.name.chars().count() <= MOST_NAME && !r.name.contains(['\n', '\0', '\u{202e}']));
        let odd: serde_json::Map<String, Value> = (0..900).map(|i| (format!("k{i}"), json!(1))).collect();
        assert_eq!(Recipe::from_value(Value::Object(odd)).unwrap().0.extra.len(), MOST_UNKNOWN);
    }
}

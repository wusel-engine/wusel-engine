// SPDX-License-Identifier: GPL-3.0-or-later

//! For whoever writes a script: what may stand at the cursor, and what the word under it means.
//! It looks at the text as it is, which is unfinished most of the time.

use super::api::{self, Of, Row};
use super::events::EventKind;
use super::words::{self, Word};
use super::{check, head, help};
use crate::GameId;
use std::collections::BTreeSet;
use std::ops::Range;
use wusel_lua::{Paint, paints};

/// What a word can be about.
#[derive(Clone, Copy)]
pub enum About {
    Row(&'static Row),
    Event(EventKind),
    /// Goods, buildings, people.
    Thing(&'static Word),
    /// Something `has` can ask for.
    Ability,
    /// An area of the map.
    Area,
    /// Something on the map with a name.
    Named,
    Setting,
    /// A part of what stands in braces, with the row they belong to.
    Field(&'static Row),
    /// A part of an event.
    Part(EventKind),
    /// A name of the script itself.
    Own,
    /// Lua has it, or it is a keyword.
    Lua,
}

impl About {
    /// Its kind and name.
    fn parts(&self) -> (&'static str, &'static str) {
        match self {
            About::Row(r) => (r.of.word(), r.name),
            About::Event(e) => ("event", e.name()),
            About::Thing(w) => ("thing", w.name.as_str()),
            About::Ability => ("ability", ""),
            About::Area => ("area of the map", ""),
            About::Named => ("name in the map", ""),
            About::Setting => ("setting", ""),
            About::Field(r) => ("part of", r.name),
            About::Part(e) => ("part of an event", e.name()),
            About::Own => ("own", ""),
            About::Lua => ("Lua", ""),
        }
    }
}

impl PartialEq for About {
    fn eq(&self, other: &About) -> bool {
        self.parts() == other.parts()
    }
}

impl std::fmt::Debug for About {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (kind, name) = self.parts();
        write!(f, "{kind} {name}")
    }
}

impl About {
    /// One sentence, if there is something to say.
    pub fn says(&self) -> &'static str {
        match self {
            About::Row(r) | About::Field(r) => r.says,
            About::Event(e) | About::Part(e) => e.says(),
            _ => "",
        }
    }

    /// The same for a reader of this language.
    pub fn says_in(&self, language: &str) -> &'static str {
        match self {
            About::Row(r) | About::Field(r) => help::of_row(r, language),
            About::Event(e) | About::Part(e) => help::of_event(*e, language),
            _ => "",
        }
    }
}

/// Whether a word is one of those that are there for every script.
pub fn knows(word: &str) -> bool {
    api::rows().iter().any(|r| r.name == word)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hint {
    /// It takes the place of what is there already.
    pub text: String,
    pub about: About,
}

/// What may stand at the cursor.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hints {
    /// The bytes of the word that is being written, up to its end.
    pub at: Range<usize>,
    /// The best first.
    pub all: Vec<Hint>,
}

/// What a script can use of its map.
#[derive(Clone, Copy, Debug, Default)]
pub struct Map<'a> {
    pub areas: &'a [String],
    pub names: &'a [String],
    /// Without them every word is offered.
    pub games: &'a [GameId],
}

/// So many pieces back for an open bracket: a long table shall not make writing slow.
const FAR: usize = 5000;
/// More than that nobody reads.
const MOST: usize = 40;

/// What the text is made of, without remarks.
struct Look<'a> {
    source: &'a str,
    all: Vec<(Range<usize>, Paint)>,
}

/// The function whose brackets are open at some place: its name, whether a colon stands before
/// it, how many commas ago they began, and the key if it is in braces inside of them.
#[derive(Clone, Debug, Default, PartialEq)]
struct Inside<'a> {
    name: &'a str,
    is_method: bool,
    commas: usize,
    /// In braces: right behind them or a comma, where a new key begins.
    is_key: bool,
    /// The keys on the way in, the innermost last.
    keys: Vec<&'a str>,
}

impl<'a> Look<'a> {
    fn new(source: &'a str) -> Look<'a> {
        let all = paints(source).into_iter().filter(|p| p.1 != Paint::Remark).collect();
        Look { source, all }
    }

    fn text(&self, i: usize) -> &'a str {
        self.all.get(i).map_or("", |p| &self.source[p.0.clone()])
    }

    fn before(&self, i: usize, back: usize) -> &'a str {
        i.checked_sub(back).map_or("", |i| self.text(i))
    }

    fn name(&self, i: usize) -> Option<&'a str> {
        self.all.get(i).filter(|p| p.1 == Paint::Name).map(|_| self.text(i))
    }

    /// Where piece `i` stands: what is open there, from the innermost outwards to a function.
    fn inside(&self, i: usize) -> Inside<'a> {
        let mut out = Inside::default();
        let (mut depth, mut commas, mut is_first) = (0, 0, true);
        for at in (0..i).rev().take(FAR) {
            match self.text(at) {
                ")" | "}" | "]" => depth += 1,
                "end" => return Inside::default(),
                "(" | "{" | "[" if depth > 0 => depth -= 1,
                "," if depth == 0 => {
                    out.is_key |= is_first && at + 1 == i;
                    commas += 1;
                }
                // (a function in between: what is open outside of it does not matter in there)
                "do" | "then" | "function" | ";" if depth == 0 => return Inside::default(),
                "{" => {
                    // `name{`, `key = {`, or braces as one of the arguments
                    out.is_key |= is_first && at + 1 == i;
                    if let Some(name) = at.checked_sub(1).and_then(|n| self.name(n)) {
                        (out.name, out.is_method) = (name, self.before(at, 2) == ":");
                        return out;
                    }
                    if self.before(at, 1) == "=" && let Some(key) = at.checked_sub(2).and_then(|n| self.name(n)) {
                        out.keys.insert(0, key);
                    }
                    (commas, is_first) = (0, false);
                }
                "(" => {
                    if let Some(name) = at.checked_sub(1).and_then(|n| self.name(n)) {
                        (out.name, out.is_method, out.commas) = (name, self.before(at, 2) == ":", commas);
                        out.is_key &= !is_first;
                        return out;
                    }
                    return Inside::default();
                }
                "=" if depth == 0 && commas == 0 && at + 1 == i => {
                    out.keys.extend(at.checked_sub(1).and_then(|n| self.name(n)));
                }
                _ => {}
            }
        }
        out
    }

    /// The event of the `on` that begins here or whose braces are open.
    fn event(&self, i: usize) -> Option<EventKind> {
        let open = (0..i).rev().find(|&n| self.text(n) == "(" && n.checked_sub(1).and_then(|n| self.name(n)).is_some_and(listens))?;
        EventKind::named(inner(self.text(open + 1)))
    }

    /// What the thing before a point or a colon is, as far as it can be read there.
    fn kind_of(&self, i: usize, steps: u8) -> Option<Of> {
        let mut at = i;
        if matches!(self.text(at), ")" | "}") {
            // back to the name before the brackets
            let mut depth = 0;
            loop {
                match self.text(at) {
                    ")" | "}" | "]" => depth += 1,
                    "(" | "{" | "[" => depth -= 1,
                    _ => {}
                }
                if at == 0 {
                    return None;
                }
                at -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        let name = self.name(at)?;
        if matches!(self.before(at, 1), "." | ":") {
            return answer(name, at != i);
        }
        if at != i {
            return made_by(name);
        }
        match name {
            "match" => return Some(Of::Match),
            "players" | "teams" => return Some(Of::List),
            _ => {}
        }
        // the last time somebody gave it something
        let set = (0..at).rev().find(|&n| self.text(n + 1) == "=" && self.name(n) == Some(name))?;
        // (from there to the end of what it was given)
        let mut end = set + 2;
        let mut depth = 0;
        while end < self.all.len() {
            match self.text(end) {
                "(" | "{" | "[" => depth += 1,
                ")" | "}" | "]" => depth -= 1,
                _ => {}
            }
            let goes_on = depth > 0 || matches!(self.text(end + 1), "(" | "{" | "[" | "." | ":") || matches!(self.text(end), "." | ":");
            if !goes_on {
                break;
            }
            end += 1;
        }
        (steps > 0).then(|| self.kind_of(end.min(self.all.len().saturating_sub(1)), steps - 1))?
    }

    /// The names the script gives itself, before this place.
    fn own(&self, i: usize) -> BTreeSet<&'a str> {
        let mut own = BTreeSet::new();
        let mut depth = 0;
        for at in 0..self.all.len().min(i) {
            match self.text(at) {
                "(" | "{" | "[" => depth += 1,
                ")" | "}" | "]" => depth -= 1,
                _ => {}
            }
            let is_new = match self.before(at, 1) {
                "local" | "for" => true,
                "function" => !matches!(self.text(at + 1), "." | ":"),
                "," => (0..at).rev().step_by(2).take_while(|&n| self.text(n) == ",").last().is_some_and(|n| matches!(self.before(n, 2), "local" | "for")),
                before => depth == 0 && self.text(at + 1) == "=" && !matches!(before, "." | ":"),
            };
            if is_new {
                own.extend(self.name(at));
            }
        }
        own
    }

    /// The settings in the head of the script.
    fn settings(&self) -> Vec<&'a str> {
        let is_head = |&i: &usize| matches!(self.text(i), "map" | "mode") && matches!(self.text(i + 1), "{" | "(");
        let Some(head) = (0..self.all.len()).find(is_head) else { return Vec::new() };
        let mut depth = 0;
        let ends = |&i: &usize| {
            match self.text(i) {
                "(" | "{" | "[" => depth += 1,
                ")" | "}" | "]" => depth -= 1,
                _ => {}
            }
            depth == 0
        };
        let end = (head + 1..self.all.len()).find(ends).unwrap_or(self.all.len());
        let is_setting = |i: &usize| {
            let inside = self.inside(*i);
            self.text(*i + 1) == "=" && inside.is_key && inside.keys == ["settings"]
        };
        (head..end).filter(is_setting).filter_map(|i| self.name(i)).collect()
    }
}

fn listens(name: &str) -> bool {
    matches!(name, "on" | "once" | "wait_for")
}

/// What a function for everybody answers with.
fn made_by(name: &str) -> Option<Of> {
    Some(match name {
        "player" | "seat" => Of::Player,
        "area" => Of::Area,
        "place" => Of::Place,
        "goal" => Of::Goal,
        "clock" => Of::Clock,
        "score" => Of::Score,
        "on" | "once" | "every" | "after" | "start" => Of::Job,
        "named" => Of::Building,
        _ => return None,
    })
}

/// What a value or a function of something answers with.
fn answer(name: &str, is_called: bool) -> Option<Of> {
    Some(match (name, is_called) {
        ("units" | "buildings" | "create", true) | ("people" | "computers" | "players", false) => Of::List,
        ("player" | "by" | "from", false) => Of::Player,
        ("team", false) => Of::Team,
        ("place" | "start" | "center", false) | ("middle" | "edge", true) => Of::Place,
        ("area", false) => Of::Area,
        ("building", false) => Of::Building,
        ("unit", false) => Of::Unit,
        ("clock", false) => Of::Clock,
        ("goal", false) => Of::Goal,
        _ => return None,
    })
}

/// A text without its quotes.
fn inner(text: &str) -> &str {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''));
    quote.map_or(text, |q| text[1..].strip_suffix(q).unwrap_or(&text[1..]))
}

/// How well something fits what was written so far; the least is best.
fn fit(written: &str, text: &str, said: &str) -> Option<u8> {
    let (written, text, said) = (words::plain(written), text.to_lowercase(), said.to_lowercase());
    let bare = text.split_once(':').map_or(text.as_str(), |x| x.1);
    if text == written {
        return Some(0);
    }
    if text.starts_with(&written) {
        return Some(1);
    }
    let spaced = written.replace('_', " ");
    if bare.starts_with(&written) || said.starts_with(&spaced) {
        return Some(2);
    }
    if text.contains(&written) || said.contains(&spaced) {
        return Some(3);
    }
    // the letters in this order, the first one first: `bfin` for `building_finished`
    let mut rest = bare.chars();
    let is_short = written.len() > 1 && bare.starts_with(&written[..written.chars().next().map_or(0, char::len_utf8)]);
    (is_short && written.chars().all(|c| rest.any(|r| r == c))).then_some(4)
}

/// What may stand at byte `cursor` of a script, for a reader of this language.
pub fn hints(source: &str, cursor: usize, map: Map, language: &str) -> Hints {
    let mut cursor = cursor.min(source.len());
    while !source.is_char_boundary(cursor) {
        cursor -= 1;
    }
    if paints(source).iter().any(|(r, p)| *p == Paint::Remark && r.start < cursor && cursor <= r.end) {
        return Hints::default();
    }
    let look = Look::new(source);
    // (the piece that ends at the cursor, or in which it is)
    let here = look.all.iter().position(|(r, p)| r.start < cursor && cursor <= r.end && !matches!(p, Paint::Sign | Paint::Number));
    let i = here.unwrap_or_else(|| look.all.partition_point(|(r, _)| r.end <= cursor));
    let is_text = here.is_some_and(|i| look.all[i].1 == Paint::Text);
    let mut at = here.map_or(cursor..cursor, |i| look.all[i].0.clone());
    if is_text {
        let text = &source[at.clone()];
        // (behind the closing quote nothing is written any more)
        if !text.starts_with(['"', '\'']) || cursor == at.end && text.len() > 1 && text.ends_with(&text[..1]) {
            return Hints::default();
        }
        at = at.start + 1..at.start + 1 + inner(text).len();
    } else if here.is_none() && look.all.get(i.wrapping_sub(1)).is_some_and(|p| p.1 == Paint::Number && p.0.end == cursor) {
        return Hints::default();
    }
    let written = &source[at.start..cursor.max(at.start)];
    let mut all: Vec<(u8, Hint)> = Vec::new();
    let mut offer = |text: &str, about: About, said: &str| {
        if let Some(n) = fit(written, text, said).filter(|_| !all.iter().any(|h| h.1.text == text)) {
            all.push((n, Hint { text: text.to_owned(), about }));
        }
    };
    let inside = look.inside(i);
    if is_text {
        let what = inside.keys.last() == Some(&"what");
        if listens(inside.name) && !what {
            if inside.commas == 0 && inside.keys.is_empty() {
                EventKind::ALL.iter().for_each(|&e| offer(e.name(), About::Event(e), ""));
            }
        } else if inside.name == "area" && !inside.is_method {
            map.areas.iter().for_each(|a| offer(a, About::Area, ""));
        } else if inside.name == "named" && !inside.is_method {
            map.names.iter().for_each(|a| offer(a, About::Named, ""));
        } else if what || inside.is_method && inside.commas == 0 && check::WITH_WORDS.contains(&inside.name) {
            let is_here = |w: &Word| map.games.is_empty() || map.games.iter().any(|g| w.what.is_in(*g));
            words::all().iter().filter(|w| is_here(w)).for_each(|w| offer(&w.name, About::Thing(w), &words::say(&w.name, language)));
            if inside.name == "has" {
                words::ABILITIES.iter().for_each(|a| offer(a, About::Ability, ""));
            }
        }
        return best(at, all);
    }
    match look.before(i, 1) {
        sign @ ("." | ":") => {
            let is_called = sign == ":";
            let before = i.checked_sub(2);
            if before.and_then(|n| look.name(n)) == Some("setting") {
                look.settings().into_iter().for_each(|s| offer(s, About::Setting, ""));
                return best(at, all);
            }
            let kind = before.and_then(|n| look.kind_of(n, 4));
            // (a list can do what everything in it can)
            let fits = |r: &&Row| match kind {
                Some(Of::Match) => r.of == Of::Match,
                Some(Of::Team) => matches!(r.of, Of::Team | Of::Player) && r.is_called() == is_called,
                Some(Of::List) => r.of != Of::Global && r.of != Of::Match && r.is_called() == is_called,
                Some(of) => r.of == of && r.is_called() == is_called,
                None => r.of != Of::Global && r.is_called() == is_called,
            };
            api::rows().iter().filter(fits).for_each(|r| offer(r.name, About::Row(r), ""));
            if kind.is_none() && !is_called {
                for &e in EventKind::ALL {
                    e.fields().iter().for_each(|f| offer(f, About::Part(e), ""));
                }
            }
            if kind.is_none() && is_called {
                check::methods().for_each(|m| offer(m, About::Lua, ""));
            }
        }
        // (a new name)
        "local" | "function" | "for" | "goto" => {}
        _ => {
            if inside.is_key {
                if listens(inside.name) {
                    if let Some(e) = look.event(i) {
                        e.fields().iter().for_each(|f| offer(f, About::Part(e), ""));
                        offer("area", About::Part(e), "");
                    }
                } else if matches!(inside.name, "map" | "mode") && inside.keys.len() == 2 && inside.keys[0] == "settings" {
                    let head = api::row(Of::Global, inside.name);
                    head.into_iter().flat_map(|r| head::IN_SETTING.iter().map(move |f| (f, r))).for_each(|(f, r)| offer(f, About::Field(r), ""));
                } else if inside.keys.is_empty() {
                    let rows = api::rows().iter().filter(|r| r.name == inside.name && (r.of != Of::Global) == inside.is_method);
                    rows.for_each(|r| r.fields().iter().for_each(|f| offer(f, About::Field(r), "")));
                }
            }
            look.own(i).into_iter().for_each(|n| offer(n, About::Own, ""));
            api::rows().iter().filter(|r| r.of == Of::Global).for_each(|r| offer(r.name, About::Row(r), ""));
            // (with nothing written yet, only what belongs to the games)
            if !written.is_empty() {
                check::globals().for_each(|g| offer(g, About::Lua, ""));
                wusel_lua::KEYWORDS.iter().for_each(|k| offer(k, About::Lua, ""));
            }
        }
    }
    best(at, all)
}

fn best(at: Range<usize>, mut all: Vec<(u8, Hint)>) -> Hints {
    // (those that fit equally well stay in their order, which has a sense)
    all.sort_by_key(|h| h.0);
    all.truncate(MOST);
    Hints { at, all: all.into_iter().map(|h| h.1).collect() }
}

/// What the word at byte `cursor` means, with its bytes.
pub fn about(source: &str, cursor: usize, map: Map) -> Option<(Range<usize>, About)> {
    let look = Look::new(source);
    let i = look.all.iter().position(|(r, p)| r.start <= cursor && cursor <= r.end && matches!(p, Paint::Name | Paint::Keyword | Paint::Text))?;
    let (at, paint) = look.all[i].clone();
    let word = inner(&source[at.clone()]);
    // (it is among what could be written there if it was just being written)
    let end = at.end - usize::from(paint == Paint::Text && at.len() > 1 && word.len() + 2 == at.len());
    let plain = if paint == Paint::Text { words::plain(word) } else { word.to_owned() };
    let there = hints(source, end, map, "en").all.into_iter().find(|h| h.text == plain || h.text == word)?;
    Some((at, there.about))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The hints at `|`.
    fn see(source: &str) -> Vec<String> {
        let at = source.find('|').unwrap();
        let (areas, names) = (["hill".to_owned(), "bridge".to_owned()], ["old castle".to_owned()]);
        let map = Map { areas: &areas, names: &names, games: &[GameId::S4] };
        hints(&source.replacen('|', "", 1), at, map, "de").all.into_iter().map(|h| h.text).collect()
    }

    fn first(source: &str) -> String {
        see(source).into_iter().next().unwrap_or_default()
    }

    #[test]
    fn words_are_completed() {
        assert_eq!(first("pl|"), "players");
        assert_eq!(first("local me = player(1)\nme:gi|"), "give");
        assert_eq!(first("player(1):give(\"boa|\", 3)"), "board");
        // in the reader's language, and with some of the letters
        assert_eq!(first("player(1):give(\"Brett|\", 3)"), "board");
        assert_eq!(first("on(\"bfin|"), "building_finished");
        assert_eq!(first("on('building_finished', { wh|"), "what");
        assert_eq!(first("on(\"building_finished\", { player = me, what = { \"tower\", \"castl|\" } }, print)"), "castle");
        assert_eq!(first("wh|"), "while");
        // the whole word is replaced
        assert_eq!(hints("me:conut(1)", 5, Map::default(), "en").at, 3..8);
    }

    #[test]
    fn only_what_fits_is_offered() {
        assert_eq!(see("print(area(\"|\"))"), ["hill", "bridge"]);
        assert_eq!(see("named(\"|\")"), ["old castle"]);
        let all = see("local c = clock{ text = \"a\", seconds = 3 }\nc:|");
        assert!(all.contains(&"pause".into()) && !all.contains(&"give".into()), "{all:?}");
        let all = see("print(match.|)");
        assert!(all.contains(&"time".into()) && !all.contains(&"radius".into()), "{all:?}");
        let all = see("on(\"attacked\", function(e) e.|");
        assert!(all.contains(&"by".into()), "{all:?}");
        let all = see("mode{ name = \"x\", settings = { minutes = { default = 3, from = 1, to = 5 }, hard = false } }\nwait(setting.|");
        assert_eq!(all, ["minutes", "hard"]);
        assert_eq!(see("goal{ |")[..3], ["text", "count", "of"]);
        assert!(see("goal{ text = \"a\", hi|").contains(&"hidden".into()));
        assert_eq!(see("mode{ settings = { minutes = { |")[..2], ["default", "text"]);
        // (Settlers III has it, this map is one of Settlers IV)
        assert!(!see("player(1):count(\"cann|\")").contains(&"s3:cannon".into()));
        assert!(see("local bag = 3\nlocal function put() end\nfor p, q in pairs(x) do ba|").contains(&"bag".into()));
        for nothing in ["-- pla|", "print(\"pla|\")", "local pla|", "wait(5|", "print(\"a\"|)", "area(\"hill\"|)"] {
            assert_eq!(see(nothing), Vec::<String>::new(), "{nothing}");
        }
    }

    #[test]
    fn it_never_fails() {
        for text in ["on(\"ü|", "{{{|", ")))|", "a.b.c:|", "x = x = |", "local x = x\nx:|", "é|", "[[ a|", "a:b(|", "end end|", "\"\\|"] {
            let at = text.find('|').unwrap();
            let text = text.replacen('|', "", 1);
            for map in [Map::default(), Map { games: &[GameId::S3], ..Map::default() }] {
                let h = hints(&text, at, map, "zh-Hans");
                assert!(text.get(h.at.clone()).is_some(), "{text}: {:?}", h.at);
                about(&text, at, map);
            }
        }
    }

    #[test]
    fn a_word_is_explained() {
        let source = "on(\"building_finished\", { what = \"tower\" }, function(e) e.player:say(\"A tower!\") end)";
        let see = |word: &str| about(source, source.find(word).unwrap() + 1, Map::default()).map(|a| a.1);
        assert_eq!(see("on("), api::row(Of::Global, "on").map(About::Row));
        assert_eq!(see("building_finished"), Some(About::Event(EventKind::BuildingFinished)));
        assert_eq!(see("tower"), words::find("tower").map(About::Thing));
        assert_eq!(see("say"), api::row(Of::Player, "say").map(About::Row));
        assert_eq!(see("what"), Some(About::Part(EventKind::BuildingFinished)));
        assert_eq!(see("A tower"), None);
    }

    /// What the braces of a function take is the same here and there.
    #[test]
    fn examples_are_explained() {
        for r in api::rows() {
            let at = r.example.match_indices(r.name).map(|(n, _)| n).find_map(|n| about(r.example, n + 1, Map::default()));
            assert!(at.is_some(), "{}: {}", r.name, r.example);
        }
    }
}

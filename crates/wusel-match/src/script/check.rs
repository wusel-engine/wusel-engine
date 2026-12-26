// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks for mistakes in a script without running it: words that no game knows, functions that do
//! not exist, names that nobody ever sets. It looks at the text only, so it finds what is written
//! there, not what comes out of a calculation; the running script says the same about that.

use super::api::{self, Of};
use super::events::EventKind;
use super::words;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::LazyLock;
use wusel_lua::{Lua, Value, Word};

/// A mistake, or something that may be one.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub line: u32,
    pub text: String,
    /// It cannot run like that.
    pub is_error: bool,
}

/// Functions whose first argument is a word for something in the games.
pub(super) const WITH_WORDS: [&str; 13] = ["count", "buildings", "units", "has", "allowed", "give", "take", "create", "build", "forbid", "allow", "is", "man"];

/// What Lua itself has.
struct Own {
    globals: BTreeSet<String>,
    methods: BTreeSet<String>,
}

static OWN: LazyLock<Own> = LazyLock::new(|| {
    let lua = Lua::new();
    let names = |t| lua.table(t).iter().map(|(k, _)| wusel_lua::written(&k)).collect::<BTreeSet<_>>();
    let methods = if let Value::Table(t) = lua.global("string") { names(t) } else { BTreeSet::new() };
    let mut globals = names(lua.globals);
    globals.retain(|n| !GONE.iter().any(|g| g.0 == n));
    Own { globals, methods }
});

/// What everybody has in Lua, and what texts can do.
pub fn globals() -> impl Iterator<Item = &'static str> {
    OWN.globals.iter().map(String::as_str)
}

pub(super) fn methods() -> impl Iterator<Item = &'static str> {
    OWN.methods.iter().map(String::as_str)
}

/// Not there, and what is instead.
const GONE: [(&str, &str); 6] = [
    ("coroutine", "use `start`"),
    ("load", "a script cannot make new ones"),
    ("collectgarbage", "it is done by itself"),
    ("os", "use `match.time`"),
    ("io", "a script knows no files"),
    ("require", "a script is one text"),
];

/// What to use instead of something other programs in Lua have.
pub fn instead(name: &str) -> Option<&'static str> {
    GONE.iter().find(|g| g.0 == name).map(|g| g.1)
}

/// The names outside of all functions that a script reads and sets. `Err`: it cannot be read at all.
pub fn read(source: &str) -> Result<wusel_lua::Globals, Found> {
    wusel_lua::globals("script", source.as_bytes()).map_err(|e| {
        let mut parts = e.splitn(3, ':');
        let (_, line, text) = (parts.next(), parts.next().and_then(|n| n.trim().parse().ok()), parts.next());
        let text = text.unwrap_or(&e).trim().to_owned();
        Found { line: line.unwrap_or(0), text, is_error: true }
    })
}

/// What stands in the braces that begin at the word `i`, each with its first word and the one after
/// its last, and the brace that closes them. `is`: whether a word is this sign; `count`: of all words.
pub(super) fn parts(is: impl Fn(usize, &str) -> bool, count: usize, i: usize) -> (Vec<Range<usize>>, usize) {
    let (mut depth, mut from, mut parts) = (0, i + 1, Vec::new());
    for at in i..count {
        let ends = if ["{", "(", "[", "function", "do", "then"].iter().any(|s| is(at, s)) {
            depth += 1;
            false
        } else if ["}", ")", "]", "end", "elseif"].iter().any(|s| is(at, s)) {
            depth -= 1;
            depth == 0
        } else {
            depth == 1 && (is(at, ",") || is(at, ";"))
        };
        if ends {
            parts.extend((from < at).then_some(from..at));
            from = at + 1;
        }
        if depth == 0 {
            return (parts, at);
        }
    }
    (parts, count)
}

struct Look<'a> {
    all: &'a [(Word, u32)],
    found: Vec<Found>,
}

impl Look<'_> {
    fn sign(&self, i: usize, sign: &str) -> bool {
        self.all.get(i).is_some_and(|w| w.0.is(sign))
    }

    fn name(&self, i: usize) -> Option<&str> {
        self.all.get(i).and_then(|w| w.0.name())
    }

    /// A text that is all of a value: what `"bo" .. "at"` will be is not looked at.
    fn text(&self, i: usize) -> Option<&str> {
        if let Some((Word::Text(t), _)) = self.all.get(i).filter(|_| !self.sign(i + 1, "..")) { Some(t) } else { None }
    }

    fn error(&mut self, i: usize, text: String) {
        let line = self.all.get(i).map_or(0, |w| w.1);
        self.found.push(Found { line, text, is_error: true });
    }

    fn word(&mut self, i: usize, abilities: bool) {
        let Some(t) = self.text(i).map(str::to_owned) else { return };
        let is_ability = abilities && words::ABILITIES.contains(&words::plain(&t).as_str());
        if !is_ability && words::find(&t).is_none() {
            self.error(i, words::unknown(&t));
        }
    }

    /// What stands in the braces that begin at `i`.
    fn parts(&self, i: usize) -> Vec<Range<usize>> {
        parts(|n, sign| self.sign(n, sign), self.all.len(), i).0
    }

    /// The names before `=` in the braces that begin at `i`, with where they stand and what follows.
    fn keys(&self, i: usize) -> Vec<(String, usize)> {
        let parts = self.parts(i).into_iter().map(|p| p.start);
        let key = |at: usize| match self.sign(at, "[") && self.sign(at + 2, "]") {
            // `["old mill"] = `: the word before the sign stands for all of it
            true => (self.text(at + 1), at + 2),
            false => (self.name(at), at),
        };
        parts.map(key).filter(|k| self.sign(k.1 + 1, "=")).filter_map(|(name, at)| Some((name?.to_owned(), at))).collect()
    }

    /// The name of an event at `i`, and at `braces` what it must have.
    fn event(&mut self, i: usize, braces: usize, waits: bool) {
        let Some(name) = self.text(i).map(str::to_owned) else { return };
        let Some(kind) = EventKind::named(&name) else {
            let like = words::did_you_mean(&words::plain(&name), EventKind::ALL.iter().map(|k| k.name()));
            return self.error(i, format!("there is no event \"{name}\"{like}"));
        };
        if !self.sign(braces, "{") {
            return;
        }
        for (key, at) in self.keys(braces) {
            let fits = kind.fields().contains(&key.as_str()) || key == "area" || key == "seconds" && waits;
            if !fits {
                let like = words::did_you_mean(&key, kind.fields().iter().copied());
                self.error(at, format!("\"{name}\" has no `{key}`{like}"));
            } else if key == "what" {
                self.word(at + 2, false);
                let mut at = at + 3;
                while self.sign(at - 1, "{") || self.sign(at - 1, ",") {
                    if self.text(at).is_none() {
                        break;
                    }
                    self.word(at, false);
                    at += 2;
                }
            }
        }
    }

    /// The braces of `rule` at `i`. `own`: functions the script has made.
    fn rule(&mut self, i: usize, own: &BTreeSet<String>) {
        let known = api::row(Of::Global, "rule").map(|r| r.fields()).unwrap_or_default();
        let keys = self.keys(i);
        let on = keys.iter().find(|k| k.0 == "on").map(|k| k.1 + 2);
        let kind = on.and_then(|at| self.text(if self.sign(at, "{") { at + 1 } else { at })).and_then(EventKind::named);
        for (key, at) in &keys {
            let value = at + 2;
            match key.as_str() {
                "on" if self.sign(value, "{") => self.event(value + 1, value, false),
                "on" => self.event(value, value, false),
                "when" | "does" if self.sign(value, "{") => {
                    // (one of them needs no braces around it)
                    let all = if self.text(value + 1).is_some() { vec![value] } else { self.parts(value).into_iter().map(|p| p.start).collect() };
                    for at in all {
                        self.sentence(at, key == "does", kind, own);
                    }
                }
                _ if !known.contains(&key.as_str()) => {
                    let like = words::did_you_mean(key, known.iter().copied());
                    self.error(*at, format!("a rule has no `{key}`{like}"));
                }
                _ => {}
            }
        }
        if !keys.iter().any(|k| k.0 == "does") {
            self.error(i, "a rule needs `does`: what happens then".into());
        }
    }

    /// One condition of a rule, or one of the things it does.
    fn sentence(&mut self, i: usize, does: bool, on: Option<EventKind>, own: &BTreeSet<String>) {
        let mut parts = self.parts(i);
        let Some(name) = Some(i + 1).filter(|_| self.sign(i, "{") && !parts.is_empty()).and_then(|n| self.text(n)).map(str::to_owned) else { return };
        if !does && ["any", "all", "not"].contains(&name.as_str()) {
            return parts[1..].iter().for_each(|p| self.sentence(p.start, does, on, own));
        }
        if does && name == "wait" || !does && name == "chance" {
            return;
        }
        let callable = |n: &str| api::method(n).is_some() || api::native(Of::Match, n).is_some();
        let asked = |n: &str| api::rows().iter().any(|r| r.name == n && !matches!(r.of, Of::Global | Of::Job)) || words::find(n).is_some();
        if !own.contains(&name) && !(if does { callable(&name) } else { asked(&name) }) {
            let rows = api::rows().iter().filter(|r| if does { r.is_called() && r.of != Of::Global } else { !matches!(r.of, Of::Global | Of::Job) }).map(|r| r.name);
            let things = words::all().iter().filter(|_| !does).map(|w| w.name.as_str());
            let like = words::did_you_mean(&name, rows.chain(things));
            let what = if does { "nothing has a function" } else { "nobody can be asked for" };
            return self.error(i + 1, format!("{what} `{name}`{like}"));
        }
        // the sign, and what it is compared with
        if !does && parts.len() > 2
            && let Some(sign) = self.text(parts[parts.len() - 2].start).filter(|t| !t.is_empty() && t.chars().all(|c| "<>=~!".contains(c)))
        {
            if !super::blocks::SIGNS.contains(&sign) {
                let text = format!("there is no sign \"{sign}\", only < > <= >= == ~=");
                return self.error(parts[parts.len() - 2].start, text);
            }
            parts.truncate(parts.len() - 2);
        }
        // (without anybody it is about the match)
        if !does && parts.len() == 1 && !own.contains(&name) && api::row(Of::Match, &name).is_none() {
            return self.error(i + 1, format!("whose `{name}`? {{ \"{name}\", player(1) }}"));
        }
        // whose part it is, if it is a part of the event
        if let Some(who) = parts.get(1).filter(|p| p.len() == 1).map(|p| p.start)
            && let Some(part) = self.text(who).map(str::to_owned)
        {
            let there = on.map(|k| k.fields()).unwrap_or_default();
            if !there.contains(&part.as_str()) {
                let why = match on {
                    Some(k) => format!("\"{}\" has no `{part}`{}", k.name(), words::did_you_mean(&part, there.iter().copied())),
                    None => format!("\"{part}\" would be a part of an event, but this rule has no `on`"),
                };
                self.error(who, why);
            }
        }
        if let Some(what) = parts.get(2).filter(|p| p.len() == 1 && WITH_WORDS.contains(&name.as_str())) {
            self.word(what.start, name == "has");
        }
    }
}

/// All mistakes, in the order of the lines. `areas`: those of the map.
pub fn check(source: &str, areas: &[String]) -> Vec<Found> {
    // (without this nothing else can be found)
    let globals = match read(source) {
        Ok(g) => g,
        Err(f) => return vec![f],
    };
    let Ok(all) = wusel_lua::words(source.as_bytes()) else { return Vec::new() };
    let mut l = Look { all: &all, found: Vec::new() };

    // what the script has made itself
    let mut own: BTreeSet<String> = BTreeSet::new();
    let mut locals: BTreeSet<String> = BTreeSet::new();
    let (mut named, mut settings, mut has_head) = (areas.to_vec(), Vec::new(), false);
    for i in 0..all.len() {
        // `function thing:name`, `thing.name = `, `{ name = function`
        if (l.sign(i, ":") || l.sign(i, ".")) && l.name(i + 1).is_some() && (l.sign(i + 2, "=") || i > 1 && l.sign(i - 2, "function")) {
            own.extend(l.name(i + 1).map(str::to_owned));
        }
        if l.sign(i + 1, "=") && l.sign(i + 2, "function") && l.name(i).is_some_and(|n| n != "count") {
            own.extend(l.name(i).map(str::to_owned));
        }
        if l.sign(i, "local") {
            let from = i + 1 + usize::from(l.sign(i + 1, "function"));
            let mut at = from;
            while let Some(n) = l.name(at) {
                locals.insert(n.to_owned());
                if !l.sign(at + 1, ",") {
                    break;
                }
                at += 2;
            }
        }
        let is_head = matches!(l.name(i), Some("map" | "mode"));
        let braces = if l.sign(i + 1, "(") { i + 2 } else { i + 1 };
        if is_head && l.sign(braces, "{") {
            has_head |= l.name(i) == Some("mode");
            for (key, at) in l.keys(braces) {
                match key.as_str() {
                    "areas" => {
                        named.extend(l.keys(at + 2).into_iter().map(|k| k.0));
                        let texts = (at + 3..all.len()).step_by(2).map_while(|i| l.text(i));
                        named.extend(texts.map(str::to_owned));
                    }
                    "settings" => settings = l.keys(at + 2).into_iter().map(|k| k.0).collect(),
                    _ => {}
                }
            }
        }
    }

    let known = |n: &str| api::row(Of::Global, n).is_some() || OWN.globals.contains(n) || globals.set.iter().any(|s| s == n);
    let mut told = BTreeSet::new();
    for (name, line) in globals.read.iter().filter(|(n, _)| !known(n)) {
        if !told.insert(name) {
            continue;
        }
        let instead = instead(name).map(|i| format!(": {i}")).unwrap_or_else(|| {
            let there = api::rows().iter().filter(|r| r.of == Of::Global).map(|r| r.name).chain(OWN.globals.iter().map(String::as_str));
            words::did_you_mean(name, there.chain(locals.iter().map(String::as_str)))
        });
        l.found.push(Found { line: *line, text: format!("there is no `{name}`{instead}"), is_error: true });
    }

    for i in 0..all.len() {
        let is_engine = |l: &Look, i: usize, name: &str| l.name(i) == Some(name) && !locals.contains(name) && !globals.set.iter().any(|s| s == name);
        // thing:method(…
        if l.sign(i, ":")
            && let Some(name) = l.name(i + 1).map(str::to_owned)
        {
            let first = if l.sign(i + 2, "(") { i + 3 } else { i + 2 };
            if own.contains(&name) {
                continue;
            }
            if api::method(&name).is_none() && !OWN.methods.contains(&name) && api::native(Of::Match, &name).is_none() {
                let there = api::rows().iter().filter(|r| r.is_called() && r.of != Of::Global).map(|r| r.name);
                let like = words::did_you_mean(&name, there);
                l.error(i + 1, format!("nothing has a function `{name}`{like}"));
            } else if WITH_WORDS.contains(&name.as_str()) {
                l.word(first, name == "has");
            }
        }
        // match.name
        if is_engine(&l, i, "match") && l.sign(i + 1, ".")
            && let Some(name) = l.name(i + 2).map(str::to_owned)
        {
            if api::row(Of::Match, &name).is_none() {
                let like = words::did_you_mean(&name, api::rows().iter().filter(|r| r.of == Of::Match).map(|r| r.name));
                l.error(i + 2, format!("`match` has no `{name}`{like}"));
            } else if name == "has" && l.sign(i + 3, "(") {
                l.word(i + 4, true);
            }
        }
        // setting.name
        if has_head && is_engine(&l, i, "setting") && l.sign(i + 1, ".")
            && let Some(name) = l.name(i + 2).filter(|n| !settings.iter().any(|s| s == n)).map(str::to_owned)
        {
            let like = words::did_you_mean(&name, settings.iter().map(String::as_str));
            l.error(i + 2, format!("there is no setting `{name}`{like}"));
        }
        // area("name")
        if is_engine(&l, i, "area") && l.sign(i + 1, "(")
            && let Some(name) = l.text(i + 2).filter(|n| !named.iter().any(|s| s == n)).map(str::to_owned)
        {
            let like = words::did_you_mean(&name, named.iter().map(String::as_str));
            l.error(i + 2, format!("this map has no area \"{name}\"{like}"));
        }
        // on("event", { … }
        let listens = ["on", "once", "wait_for"].iter().any(|n| is_engine(&l, i, n)) && l.sign(i + 1, "(") && !(i > 0 && (l.sign(i - 1, ".") || l.sign(i - 1, ":")));
        if listens {
            // (the braces, if there are some)
            let braces = if l.sign(i + 3, ",") { i + 4 } else { i };
            l.event(i + 2, braces, l.name(i) == Some("wait_for"));
        }
        // rule{ … }
        let braces = if l.sign(i + 1, "(") { i + 2 } else { i + 1 };
        if is_engine(&l, i, "rule") && l.sign(braces, "{") {
            l.rule(braces, &own);
        }
    }
    l.found.sort_by_key(|f| f.line);
    l.found.dedup();
    l.found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mistakes(source: &str) -> Vec<String> {
        check(source, &["hill".into()]).into_iter().map(|f| format!("{}: {}", f.line, f.text)).collect()
    }

    #[test]
    fn good_scripts_have_none() {
        for r in api::rows() {
            assert_eq!(mistakes(r.example), Vec::<String>::new(), "{}", r.example);
        }
        let own = "local bag = { count = 0 }\nfunction bag:add(n) self.count = self.count + n end\nbag:add(3)\nlocal s = (\"x\"):rep(3)\nprint(s, area(\"hill\").radius)";
        assert_eq!(mistakes(own), Vec::<String>::new());
        // (what comes out is seen when it runs)
        assert_eq!(mistakes("print(player(1):count(\"iron\" .. \"_mine\"))"), Vec::<String>::new());
    }

    #[test]
    fn wrong_words_are_found() {
        let m = mistakes("local me = player(1)\nme:give(\"borad\", 3)\nme:has(\"ships\")\nme:cuont(\"board\")\nplayesr:say(\"Hello\")");
        assert_eq!(m.len(), 3, "{m:?}");
        assert!(m[0].starts_with("2: ") && m[0].contains("\"board\""), "{m:?}");
        assert!(m[1].starts_with("4: ") && m[1].contains("count"), "{m:?}");
        assert!(m[2].starts_with("5: ") && m[2].contains("players"), "{m:?}");
    }

    #[test]
    fn events_are_known_with_their_parts() {
        let m = mistakes("on(\"bilding_finished\", print)\non(\"building_finished\", { waht = \"tower\", what = { \"tower\", \"twoer\" } }, print)\nlocal e = wait_for(\"attacked\", { seconds = 3 })\non(\"attacked\", { seconds = 3 }, print)");
        assert_eq!(m.len(), 4, "{m:?}");
        assert!(m[0].contains("building_finished") && m[1].contains("waht") && m[2].contains("tower") && m[3].starts_with("4: "), "{m:?}");
    }

    #[test]
    fn names_of_the_map_and_settings() {
        let m = mistakes("mode{ name = \"x\", settings = { minutes = { default = 3, from = 1 } } }\nprint(setting.minutes, setting.minuets, area(\"hil\"))\nmatch.tmie = 3\ncoroutine.yield()");
        assert_eq!(m.len(), 4, "{m:?}");
        assert!(m[3].contains("start"), "{m:?}");
        assert_eq!(mistakes("map{ areas = { bridge = { 1, 2, 3 } } }\nprint(area(\"bridge\"))"), Vec::<String>::new());
        assert_eq!(mistakes("map{ areas = { [\"old mill\"] = { 1, 2, 3 } } }\nprint(area(\"old mill\"))"), Vec::<String>::new());
    }

    #[test]
    fn rules_are_looked_at() {
        let good = "local me = player(1)\nrule{\n  name = \"Help\", on = { \"building_lost\", what = \"towers\" },\n  when = { { \"soldiers\", me, \"<\", 10 }, { \"any\", { \"time\", \">\", 20 }, { \"count\", \"by\", \"gold\", \"==\", 0 } }, { \"chance\", 30 }, function(e) if e.by then return 1 elseif me.alive then return 2 end end },\n  does = { { \"give\", \"player\", \"board\", 5 }, { \"wait\", 3 }, { \"win\", me } },\n  pause = 3, times = 2,\n}\nrule{ when = { \"alive\", me }, does = { \"draw\", match } }";
        assert_eq!(mistakes(good), Vec::<String>::new());
        let m = mistakes("local me = player(1)\nrule{\n  whne = 3,\n  when = { { \"soldeirs\", me, \"<\", 10 },\n   { \"soldiers\", me, \"=\", 10 },\n   { \"soldiers\", \"player\" } },\n  does = { { \"giv\", me, \"board\", 5 },\n   { \"give\", me, \"baord\", 5 } },\n}\nrule{ on = \"attakced\" }\nrule{ on = \"attacked\", does = { \"say\", \"plyaer\", \"Hello\" } }\nrule{ when = { \"soldiers\", \">\", 5 }, does = { \"win\", me } }");
        let wanted = [("3: ", "\"when\""), ("4: ", "soldiers"), ("5: ", "no sign"), ("6: ", "no `on`"), ("7: ", "give"), ("8: ", "board"), ("10: ", "attacked"), ("10: ", "`does`"), ("11: ", "player"), ("12: ", "whose `soldiers`")];
        assert_eq!(m.len(), wanted.len(), "{m:#?}");
        for (line, part) in wanted {
            assert!(m.iter().any(|m| m.starts_with(line) && m.contains(part)), "{line}{part}: {m:#?}");
        }
    }

    #[test]
    fn it_must_be_lua() {
        let m = mistakes("local a = 1\nif a then\n");
        assert!(m.len() == 1 && m[0].starts_with("3: "), "{m:?}");
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later

//! Looks for mistakes in a script without running it: words that no game knows, functions that do
//! not exist, names that nobody ever sets. It looks at the text only, so it finds what is written
//! there, not what comes out of a calculation; the running script says the same about that.

use super::api::{self, Of};
use super::events::EventKind;
use super::words;
use std::collections::BTreeSet;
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
pub(super) fn globals() -> impl Iterator<Item = &'static str> {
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

    /// The names before `=` in the braces that begin at `i`, with where they stand and what follows.
    fn keys(&self, i: usize) -> Vec<(String, usize)> {
        let (mut depth, mut keys) = (0, Vec::new());
        for at in i..self.all.len() {
            let w = &self.all[at].0;
            if ["{", "(", "[", "function", "do", "then"].iter().any(|s| w.is(s)) {
                depth += 1;
            } else if ["}", ")", "]", "end"].iter().any(|s| w.is(s)) {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else if depth == 1 && self.sign(at + 1, "=") && (at == i + 1 || self.sign(at - 1, ",") || self.sign(at - 1, ";"))
                && let Some(n) = w.name()
            {
                keys.push((n.to_owned(), at));
            }
        }
        keys
    }
}

/// All mistakes, in the order of the lines. `areas`: those of the map.
pub fn check(source: &str, areas: &[String]) -> Vec<Found> {
    // (without this nothing else can be found)
    let globals = match wusel_lua::globals("script", source.as_bytes()) {
        Ok(g) => g,
        Err(e) => {
            let mut parts = e.splitn(3, ':');
            let (_, line, text) = (parts.next(), parts.next().and_then(|n| n.trim().parse().ok()), parts.next());
            let text = text.unwrap_or(&e).trim().to_owned();
            return vec![Found { line: line.unwrap_or(0), text, is_error: true }];
        }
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
        let instead = GONE.iter().find(|g| g.0 == name).map(|g| format!(": {}", g.1)).unwrap_or_else(|| {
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
        if listens && let Some(name) = l.text(i + 2).map(str::to_owned) {
            let Some(kind) = EventKind::named(&name) else {
                let like = words::did_you_mean(&words::plain(&name), EventKind::ALL.iter().map(|k| k.name()));
                l.error(i + 2, format!("there is no event \"{name}\"{like}"));
                continue;
            };
            if !(l.sign(i + 3, ",") && l.sign(i + 4, "{")) {
                continue;
            }
            for (key, at) in l.keys(i + 4) {
                let fits = kind.fields().contains(&key.as_str()) || key == "area" || key == "seconds" && l.name(i) == Some("wait_for");
                if !fits {
                    let like = words::did_you_mean(&key, kind.fields().iter().copied());
                    l.error(at, format!("\"{name}\" has no `{key}`{like}"));
                } else if key == "what" {
                    l.word(at + 2, false);
                    let mut at = at + 3;
                    while l.sign(at - 1, "{") || l.sign(at - 1, ",") {
                        if l.text(at).is_none() {
                            break;
                        }
                        l.word(at, false);
                        at += 2;
                    }
                }
            }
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
    }

    #[test]
    fn it_must_be_lua() {
        let m = mistakes("local a = 1\nif a then\n");
        assert!(m.len() == 1 && m[0].starts_with("3: "), "{m:?}");
    }
}

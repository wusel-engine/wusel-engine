// SPDX-License-Identifier: GPL-3.0-or-later

//! The reference of the script language, made out of the same rows as the functions: a page for
//! the wiki, and a file with types for editors that know Lua (`---@class` and so on).

use super::api::{self, Gives, Of, Row};
use super::events::EventKind;
use super::state::Kind;
use super::{head, words};
use crate::GameId;
use std::fmt::Write;

/// In this order, with the name of the type and what one should know first.
const KINDS: [(Of, &str, &str); 13] = [
    (Of::Global, "", "There for every script."),
    (Of::Match, "Match", "`match`: written with a dot, as in `match.draw()`."),
    (Of::Player, "Player", "`player(1)`, `e.player` of an event. Teams and lists have all of it too: `players:give(\"board\", 5)` gives to everybody."),
    (Of::Team, "Team", "`player(1).team`, `teams[1]`. A team also has everything a player has."),
    (Of::List, "Players", "`players`, `team.players`. A list goes from 1 to `#list` and also has everything a player has."),
    (Of::Place, "Place", "`place(100, 120)`, `player(1).start`."),
    (Of::Area, "Area", "`area(\"hill\")` for one that is drawn in the map, `area(player(1).start, 12)` for a circle."),
    (Of::Building, "Building", "`player(1):buildings(\"towers\")[1]`, `named(\"old castle\")`. A list of buildings has all of it, too."),
    (Of::Unit, "Unit", "People, ships and machines: `player(1):units(\"soldiers\")[1]`. A list of them has all of it, too."),
    (Of::Clock, "Clock", "What `clock{…}` answers with."),
    (Of::Goal, "Goal", "What `goal{…}` answers with."),
    (Of::Score, "Score", "What `score{…}` answers with."),
    (Of::Job, "Handler", "What `on`, `once`, `every`, `after`, `start` and `rule` answer with."),
];

fn rows(of: Of) -> impl Iterator<Item = &'static Row> {
    api::rows().iter().filter(move |r| r.of == of)
}

/// Its name as one writes it: `player:count(what, area?)`.
pub fn written(r: &Row) -> String {
    let before = match r.of {
        Of::Global => String::new(),
        Of::Match => "match.".into(),
        Of::List => "players.".into(),
        _ if r.is_called() => format!("{}:", r.of.word()),
        _ => format!("{}.", r.of.word()),
    };
    let takes = match r.takes {
        t if !r.is_called() => {
            debug_assert!(t.is_empty());
            String::new()
        }
        t if t.starts_with('{') && t.ends_with('}') => t.to_string(),
        t => format!("({t})"),
    };
    format!("{before}{}{takes}", r.name)
}

/// The type of what comes out; empty if nothing does.
pub fn answers(r: &Row) -> &'static str {
    match (r.of, r.name) {
        (Of::Global, "match") => "Match",
        (Of::Global, "players") => "Players",
        (Of::Global, "teams") => "Team[]",
        (Of::Global, "minute") => "integer",
        (Of::Global, "setting") => "table<string, any>",
        (Of::Global, "store") => "table",
        (Of::Global, "random") => "number",
        (Of::Global, "player" | "seat") => "Player",
        (Of::Global, "place") => "Place",
        (Of::Global, "area") => "Area",
        (Of::Global, "named") => "Building|Unit",
        (Of::Global, "on" | "once" | "every" | "after" | "start" | "rule") => "Handler",
        (Of::Global, "wait_for") => "Event?",
        (Of::Global, "wait_until") => "any",
        (Of::Global, "wait_for_goals") => "boolean",
        (Of::Global, "text") => "Text",
        (Of::Global, "goal") => "Goal",
        (Of::Global, "clock") => "Clock",
        (Of::Global, "score") => "Score",
        (Of::Match, "games") => "string[]",
        (Of::Match, "middle") => "Place",
        (Of::Player, "tribe" | "game") => "string",
        (Of::Player, "ask") => "string",
        (Of::Player, "team") => "Team",
        (Of::Player, "start") => "Place",
        (Of::Player, "build") => "Building?",
        (Of::Player | Of::Area, "buildings") => "Buildings",
        (Of::Player | Of::Area, "units") | (Of::Player, "create") => "Units",
        (Of::Team | Of::List, "players" | "people" | "computers") => "Players",
        (Of::Place, "edge") => "Place",
        (Of::Place, "player") => "Player?",
        (Of::Place, "ground") => "string?",
        (Of::Place, "distance") => "integer",
        (Of::Area, "center") => "Place",
        (Of::Area, "holder") => "Team?",
        (Of::Building | Of::Unit, "kind") => "string?",
        (Of::Building | Of::Unit, "player") => "Player?",
        (Of::Building | Of::Unit, "place") => "Place?",
        (Of::Goal, "state") => "string",
        (Of::Score, "best") => "Team?",
        (Of::Score, "of") => "integer",
        (_, _) => match r.gives {
            Gives::Number => "integer",
            Gives::Truth => "boolean",
            Gives::List => "table",
            Gives::Nothing | Gives::Other => "",
        },
    }
}

/// One of the things that go in: its name as a word of Lua, and whether it may be left out.
#[derive(Clone, Debug, PartialEq)]
pub struct Takes {
    pub name: String,
    pub is_optional: bool,
}

/// What goes in, in order. `...`: as many as one likes; `parts`: a table in braces.
pub fn takes(r: &Row) -> Vec<Takes> {
    let (mut all, mut depth, mut one) = (Vec::new(), 0, String::new());
    for c in r.takes.chars().chain([',']) {
        depth += i32::from(c == '{') - i32::from(c == '}');
        if c != ',' || depth > 0 {
            one.push(c);
            continue;
        }
        let word = std::mem::take(&mut one);
        let word = word.trim();
        let (word, is_optional) = word.strip_suffix('?').map_or((word, false), |w| (w, true));
        let name = match word {
            "" => continue,
            "…" => "...".to_string(),
            w if w.starts_with('{') => "parts".into(),
            // (a keyword cannot be a name)
            "function" => "action".into(),
            w => w.replace(' ', "_"),
        };
        all.push(Takes { name, is_optional });
    }
    all
}

fn type_of(r: &Row, name: &str) -> String {
    match name {
        "action" if matches!(r.name, "on" | "once") => "fun(e: Event)".into(),
        "action" => "function".into(),
        "parts" => {
            let fields: Vec<_> = r.fields().iter().map(|f| format!("{f}?: any")).collect();
            if fields.is_empty() { "table".into() } else { format!("{{ {} }}", fields.join(", ")) }
        }
        "event" => "EventName".into(),
        "which" => "Which".into(),
        "seconds" | "from" | "to" | "x" | "y" | "radius" | "number" | "how_many" => "number".into(),
        "whom" if r.of == Of::Unit => "Player|Team|Building|Unit|Place|Area|string".into(),
        "what" | "whom" => "Thing|Thing[]".into(),
        "text" => "Text".into(),
        "who" | "whose" | "with_whom" | "player" => "Player|Team|Players|Player[]".into(),
        "area" => "Area|string".into(),
        "name" | "word" => "string".into(),
        "on" => "boolean".into(),
        _ => "any".into(),
    }
}

/// For a line of its own in a page.
fn sentence(r: &Row) -> String {
    let answer = answers(r).trim_end_matches('?').replace('|', " or ").replace("[]", "s");
    let answer = match r.is_called() && !answer.is_empty() && answer != "any" {
        true => format!(" → *{answer}*"),
        false => String::new(),
    };
    // (`{` and `|` need nothing special outside of tables)
    format!("- **`{}`**{answer}: {}  \n  `{}`\n", written(r), r.says, r.example)
}

/// What stands in the braces of `rule`.
const RULES: &str = "
## Rules

`rule{ name = …, on = …, when = { … }, does = { … }, pause = …, times = … }` is \"when … then …\" without functions. Only `does` must be there.

What can stand in `when`:

- `{ \"soldiers\", player(1), \"<\", 10 }`: how many of something somebody has, compared with a number. An area may stand behind who it is: `{ \"soldiers\", player(1), area(\"hill\"), \">=\", 5 }`. The signs are `<` `>` `<=` `>=` `==` `~=`; without one it is enough that there is something.
- `{ \"alive\", player(2) }`, `{ \"level\", captain, \">\", 1 }`, `{ \"allowed\", player(1), \"castle\" }`: everything else that somebody is or can be asked.
- `{ \"time\", \">\", 20 }`: minutes of the match.
- `{ \"chance\", 30 }`: 30 percent. The dice are thrown when all the rest is true; if they say no, the rule rests as well.
- `{ \"any\", {…}, {…} }`: one of these; `{ \"not\", {…} }`: none of these; `{ \"all\", {…}, {…} }`: all of these.

What can stand in `does`: `{ \"give\", player(1), \"board\", 5 }` is `player(1):give(\"board\", 5)`, and so on with everything that can be called. `{ \"wait\", 10 }` waits 10 seconds before the rest.

A rule with `on = \"building_lost\"`, or `on = { \"building_lost\", what = \"towers\" }`, does not look once a second but when that happens. There a text can stand for who it is: `{ \"give\", \"player\", \"board\", 5 }` gives it to the `player` of the event. Everywhere a function can stand, too; it gets the event.
";

/// The page for the wiki.
pub fn wiki() -> String {
    let mut p = String::from(
        "# Script reference\n\n\
         Everything a script can ask and do. How to begin stands on the page [Scripts](Scripts). This page is made out of the engine itself \
         (`cargo run -p wusel-match --example script_reference wiki`); changes by hand are lost.\n\n\
         What has a `?` may be left out. Words in quotes are the names of goods, buildings and people; they stand at the end.\n",
    );
    for (of, name, about) in KINDS {
        let title = if name.is_empty() { "For every script" } else { name };
        let _ = write!(p, "\n## {title}\n\n{about}\n\n");
        rows(of).for_each(|r| p += &sentence(r));
    }
    p += "\n## Events\n\nFor `on`, `once` and `wait_for`. What an event has can also be asked for: `on(\"building_lost\", { player = player(1), what = \"castle\" }, function(e) … end)`.\n\n";
    p += "| Event | What it has | When |\n|---|---|---|\n";
    for &e in EventKind::ALL {
        let has: Vec<_> = e.fields().iter().map(|f| format!("`{f}`")).collect();
        let _ = writeln!(p, "| `{}` | {} | {} |", e.name(), has.join(" "), e.says());
    }
    p += RULES;
    let list = |of: &[&str]| of.iter().map(|w| format!("`{w}`")).collect::<Vec<_>>().join(", ");
    let _ = write!(
        p,
        "\n## The head\n\nWhat a mode says about itself stands in `mode{{…}}`: {}. For the script of a map it is `map{{…}}`: {}. One of the `settings` has {}.\n",
        list(head::known(Kind::Mode)),
        list(head::known(Kind::Map)),
        list(head::IN_SETTING),
    );
    p += "\n## Goods, buildings, people\n\nA tick says which games have it; a script can use every word in all of them. The first game has what The Settlers II has, but less of it. `iron-mine` and `Iron mine` are the same as `iron_mine`.\n";
    const GAMES: [(GameId, &str, &str); 4] =
        [(GameId::S2, "II", "The Settlers II"), (GameId::S3, "III", "The Settlers III"), (GameId::S4, "IV", "The Settlers IV"), (GameId::Wl, "Widelands", "Widelands")];
    let kinds: [(&str, fn(&words::What) -> bool); 4] =
        [("Goods", words::What::has_goods), ("Buildings", words::What::has_houses), ("People, ships, machines", words::What::has_units), ("Spells", words::What::has_spells)];
    let row = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
    for (title, fits) in kinds {
        let _ = write!(p, "\n### {title}\n\n| Word | |");
        GAMES.iter().for_each(|g| p += &format!(" {} |", g.1));
        p += "\n|---|---|---|---|---|---|\n";
        let (shared, own): (Vec<_>, Vec<_>) = words::all().iter().filter(|w| fits(&w.what)).partition(|w| !w.name.contains(':'));
        for w in shared {
            let several = if w.is_group { ", several" } else { "" };
            let about = format!("{}{several}", words::say(&w.name, "en"));
            let ticks = GAMES.iter().map(|g| if w.what.is_in(g.0) { "✓".to_string() } else { String::new() });
            p += &row([format!("`{}`", w.name), about].into_iter().chain(ticks).collect());
        }
        // what a single game calls its things is known to whoever looks for it
        for (game, _, name) in GAMES {
            let names: Vec<&str> = own.iter().filter(|w| w.what.is_in(game)).map(|w| w.name.as_str()).collect();
            if !names.is_empty() {
                let _ = write!(p, "\nOnly in {name}: {}.\n", list(&names));
            }
        }
    }
    let _ = write!(p, "\n`land` counts points of land, `trees` and `rocks` what grows and lies there, whoever owns that. `has` also knows {}.\n", list(&words::ABILITIES));
    p
}

/// The types for editors.
pub fn types() -> String {
    let mut p = String::from(
        "---@meta\n\
         -- The script language of the Wusel Engine, for editors that know Lua (the language server \"Lua\" by sumneko, for\n\
         -- VS Code and others): put this file beside your scripts. Made by `cargo run -p wusel-match --example script_reference types`.\n\n",
    );
    let _ = writeln!(p, "---@alias Thing string|{}", quoted(words::all().iter().map(|w| w.name.as_str())));
    let _ = writeln!(p, "---@alias EventName {}", quoted(EventKind::ALL.iter().map(|e| e.name())));
    p += "---@alias Text string|table<string, string>\n\n";
    let field = |name: &str| match name {
        "player" | "by" => "Player",
        "place" => "Place",
        "building" => "Building",
        "unit" => "Unit",
        "what" => "Thing",
        "area" => "Area",
        "team" => "Team",
        // (of a tower a player, of an area a team)
        "from" => "Player|Team",
        "teams" => "Team[]",
        "clock" => "Clock",
        "goal" => "Goal",
        _ => "any",
    };
    let mut parts: Vec<&str> = EventKind::ALL.iter().flat_map(|e| e.fields()).copied().collect();
    parts.sort_unstable();
    parts.dedup();
    p += "---What has happened.\n---@class Event\n";
    parts.iter().for_each(|f| p += &format!("---@field {f} {}?\n", field(f)));
    p += "\n---What an event must have, and for `wait_for` how long to wait at most.\n---@class Which\n";
    parts.iter().for_each(|f| p += &format!("---@field {f}? any\n"));
    p += "---@field seconds? number\n\n";
    for (of, name, about) in KINDS {
        let table = match of {
            Of::Global => String::new(),
            Of::Match => "match.".into(),
            _ => format!("{name}:"),
        };
        if of != Of::Global {
            let _ = write!(p, "---{about}\n---@class {name}");
            p += if matches!(of, Of::Team | Of::List) { ": Player\n" } else { "\n" };
            for r in rows(of).filter(|r| !r.is_called()) {
                let _ = writeln!(p, "---@field {} {} {}", r.name, or_any(answers(r)), r.says);
            }
            if of == Of::List {
                p += "---@field [integer] Player\n";
            }
            let _ = write!(p, "{} = {{}}\n\n", if of == Of::Match { "match" } else { name });
        }
        for r in rows(of).filter(|r| of == Of::Global || r.is_called()) {
            if !r.is_called() {
                // (`match` and `players` are said with their types)
                if r.name != "match" {
                    let _ = write!(p, "---{}\n---@type {}\n{} = nil\n\n", r.says, or_any(answers(r)), r.name);
                }
                continue;
            }
            let takes = takes(r);
            let _ = write!(p, "---{}\n---\n---    {}\n", r.says, r.example);
            for t in &takes {
                let _ = writeln!(p, "---@param {}{} {}", t.name, if t.is_optional { "?" } else { "" }, type_of(r, &t.name));
            }
            if !answers(r).is_empty() {
                let _ = writeln!(p, "---@return {}", answers(r));
            }
            let names: Vec<_> = takes.iter().map(|t| t.name.as_str()).collect();
            let _ = write!(p, "function {table}{}({}) end\n\n", r.name, names.join(", "));
        }
    }
    for (list, one) in [("Buildings", "Building"), ("Units", "Unit")] {
        let _ = write!(p, "---@class {list}: {one}\n---@field [integer] {one}\n{list} = {{}}\n\n");
    }
    p
}

fn quoted<'a>(all: impl Iterator<Item = &'a str>) -> String {
    all.map(|w| format!("\"{w}\"")).collect::<Vec<_>>().join("|")
}

fn or_any(t: &'static str) -> &'static str {
    if t.is_empty() { "any" } else { t }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wusel_lua::Lua;

    #[test]
    fn every_kind_has_a_heading() {
        for r in api::rows() {
            assert!(KINDS.iter().any(|k| k.0 == r.of), "{} has no heading", r.of.word());
        }
    }

    #[test]
    fn what_goes_in_has_names_lua_can_read() {
        let of = |name: &str| {
            let r = api::rows().iter().find(|r| r.of == Of::Player && r.name == name).unwrap();
            takes(r).into_iter().map(|t| format!("{}{}", t.name, if t.is_optional { "?" } else { "" })).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(of("create"), "whom how_many? where? parts?");
        assert_eq!(of("win"), "");
        for r in api::rows() {
            for t in takes(r) {
                let good = t.name == "..." || t.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !wusel_lua::KEYWORDS.contains(&t.name.as_str());
                assert!(good, "{}: {}", written(r), t.name);
            }
        }
    }

    #[test]
    fn whoever_answers_with_something_says_what() {
        for r in api::rows().iter().filter(|r| matches!(r.gives, Gives::Other | Gives::List)) {
            let known = !matches!(answers(r), "" | "table") || matches!((r.of, r.name), (Of::Global, "wait" | "map" | "mode" | "store"));
            assert!(known, "{}: what comes out?", written(r));
        }
    }

    #[test]
    fn the_types_are_lua() {
        let types = types();
        let compiled = Lua::new().compile("types", types.as_bytes());
        assert!(compiled.is_ok(), "{compiled:?}");
        assert!(types.contains("function Player:count(what, area) end"));
    }

    #[test]
    fn everything_is_on_the_page() {
        let page = wiki();
        for r in api::rows() {
            assert!(page.contains(&written(r)) && page.contains(r.example), "{}", written(r));
        }
        for e in EventKind::ALL {
            assert!(page.contains(&format!("| `{}` |", e.name())));
        }
        assert!(page.contains("- **`clock{ text = …, seconds = … }`** → *Clock*"));
        assert!(page.contains("- **`player:count(what, area?)`** → *integer*"));
        assert!(page.contains("| `headquarters` | Headquarters, several | ✓ |  |  | ✓ |"));
        assert!(words::all().iter().all(|w| page.contains(&format!("`{}`", w.name))));
    }
}

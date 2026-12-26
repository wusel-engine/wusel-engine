// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything a script can ask and do: one row each. Out of the same rows come the functions, the
//! check before a match and the help. Names are for ever: a script in a savegame knows its
//! functions by them.

use super::desk::{Answer, Desk, fields, object, player};
use super::head;
use super::objects::{Made, Unit, Why, class};
use super::state::{Area, Clock, Goal, GoalState, Handle, Handler, Kind, Purpose, Question, Raid, Score, Setting, Target, Timer, Wait};
use super::words::{self, What};
use std::collections::HashMap;
use std::sync::LazyLock;
use wusel_lua::{Args, Error, Lua, Result, Value};

/// What a row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Of {
    /// A function or a value for everybody.
    Global,
    Match,
    /// Teams and lists of players have what a player has.
    Player,
    Team,
    List,
    Place,
    Area,
    Building,
    Unit,
    Clock,
    Goal,
    Score,
    /// What `on`, `every`, `after`, `start` and `rule` answer with.
    Job,
}

impl Of {
    pub(super) fn class(class: u32) -> Option<Of> {
        Some(match class {
            class::MATCH => Of::Match,
            class::PLAYER => Of::Player,
            class::TEAM => Of::Team,
            class::LIST => Of::List,
            class::PLACE => Of::Place,
            class::AREA => Of::Area,
            class::HOUSE4 | class::HOUSE3 | class::HOUSE2 | class::HOUSE_WL | class::TOWER => Of::Building,
            class::UNIT4 | class::UNIT3 | class::UNIT2 | class::UNIT_WL => Of::Unit,
            class::CLOCK => Of::Clock,
            class::GOAL => Of::Goal,
            class::SCORE => Of::Score,
            class::JOB => Of::Job,
            _ => return None,
        })
    }

    /// As in "a player has no …".
    pub fn word(self) -> &'static str {
        match self {
            Of::Global => "script",
            Of::Match => "match",
            Of::Player => "player",
            Of::Team => "team",
            Of::List => "list",
            Of::Place => "place",
            Of::Area => "area",
            Of::Building => "building",
            Of::Unit => "unit",
            Of::Clock => "clock",
            Of::Goal => "goal",
            Of::Score => "score",
            Of::Job => "handler",
        }
    }
}

/// What a list answers when all in it are asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    /// All together.
    Number,
    /// One long list.
    List,
    /// Whether one of them says so.
    Truth,
    /// Itself, so one can go on with it.
    Nothing,
    /// A list cannot be asked.
    Other,
}

pub(super) enum Run {
    /// Who does it, and the rest.
    Do(fn(&mut Desk, &mut Lua, &[Value], &Args) -> Answer),
    /// The same for all of a list at once.
    Together(fn(&mut Desk, &mut Lua, &[Value], &Args) -> Answer),
    Read(fn(&mut Desk, &mut Lua, Handle) -> Result<Value>),
    Both(fn(&mut Desk, &mut Lua, Handle) -> Result<Value>, fn(&mut Desk, &mut Lua, Handle, &Value) -> Result<()>),
    /// It is simply there, or written in Lua: see [`super::desk`].
    There,
}

/// What may stand in the braces of some functions.
const IN_GOAL: &[&str] = &["text", "count", "of", "players", "hidden"];
const IN_CLOCK: &[&str] = &["text", "seconds", "paused", "players"];
const IN_SCORE: &[&str] = &["text", "count", "hidden"];
const IN_RULE: &[&str] = &["name", "on", "when", "does", "pause", "times"];
const IN_QUESTION: &[&str] = &["text", "who", "answers", "seconds", "otherwise"];

pub struct Row {
    pub of: Of,
    pub name: &'static str,
    /// What goes in; a question mark: it may be left out. Empty for values.
    pub takes: &'static str,
    pub gives: Gives,
    pub says: &'static str,
    pub example: &'static str,
    pub(super) run: Run,
}

impl Row {
    /// It is called, not read.
    pub fn is_called(&self) -> bool {
        matches!(self.run, Run::Do(_) | Run::Together(_)) || !self.takes.is_empty()
    }

    /// The names that can stand in its braces.
    pub fn fields(&self) -> &'static [&'static str] {
        match (self.of, self.name) {
            (Of::Global, "goal") => IN_GOAL,
            (Of::Global, "clock") => IN_CLOCK,
            (Of::Global, "score") => IN_SCORE,
            (Of::Global, "rule") => IN_RULE,
            (Of::Global, "map") => head::known(Kind::Map),
            (Of::Global, "mode") => head::known(Kind::Mode),
            (Of::Global, "text") => &["en", "de", "es", "fr", "ru", "pl"],
            (Of::Player, "ask") => IN_QUESTION,
            (Of::Player, "create") | (Of::Building, "man") => &["level"],
            (Of::Player, "build") => &["site"],
            _ => &[],
        }
    }
}

macro_rules! rows {
    ($($of:ident { $($name:literal ($takes:literal) $gives:ident $says:literal $example:literal $run:expr;)* })*) => {
        static ROWS: &[Row] = &[$($(Row {
            of: Of::$of, name: $name, takes: $takes, gives: Gives::$gives, says: $says, example: $example, run: { use Run::*; $run },
        },)*)*];
    };
}

rows! {
    Global {
        "match" ("") Other "The match itself." "print(match.time)" There;
        "players" ("") Other "All players of the match. `players.people` and `players.computers` are a part of them." "players:say(\"Hello!\")" There;
        "teams" ("") Other "The teams as they are at the beginning. Somebody without a team is one." "for _, t in ipairs(teams) do print(t:count(\"land\")) end" There;
        "minute" ("") Other "60: the seconds of a minute." "wait(5 * minute)" There;
        "setting" ("") Other "What was chosen for this script before the match." "if setting.guards then print(\"with guards\") end" There;
        "store" ("") Other "A table for what the next mission shall know." "store.gold = 12" There;
        "random" ("from?, to?") Other "A random number, the same on every machine: between two whole numbers, from 1 to one, or below 1." "random(1, 6)" There;
        "player" ("number") Other "A player by number, from 1." "player(1):say(\"Hello!\")" Do(|d, _, _, a| {
            let n = a.integer(0)?;
            let there = u8::try_from(n).ok().filter(|&n| n > 0 && n <= d.m.players());
            there.map(|n| vec![player(n)]).ok_or_else(|| Error::new(format!("there is no player {n} on this map")))
        });
        "place" ("x, y") Other "A point of the map." "player(1):look(place(100, 120))" Do(|d, _, _, a| {
            let at = [a.integer(0)?, a.integer(1)?];
            let there = match (u16::try_from(at[0]), u16::try_from(at[1])) {
                (Ok(x), Ok(y)) if d.m.is_inside([x, y]) => Some([x, y]),
                _ => None,
            };
            there.map(|p| vec![super::desk::place(p)]).ok_or_else(|| Error::new(format!("{}, {} is not on the map", at[0], at[1])))
        });
        "area" ("name or middle, radius?") Other "An area of the map by its name, or a circle." "area(player(1).start, 12)" Do(|d, lua, _, a| {
            let v = d.area_of(lua, a.get(0), a.get(1))?;
            Ok(vec![super::desk::area(v)])
        });
        "named" ("name") Other "A building or somebody with a name in the map." "local castle = named(\"old castle\")" Do(|d, _, _, a| {
            let name = a.text(0)?.to_string();
            let known = d.shared.names.get(&name).copied();
            known.map(|h| vec![object(h)]).ok_or_else(|| {
                let like = words::did_you_mean(&name, d.shared.names.keys().map(String::as_str));
                Error::new(format!("nothing on this map is called \"{name}\"{like}"))
            })
        });
        "seat" ("name") Other "The player whose seat the lobby keeps for this script." "local raiders = seat(\"raiders\")" Do(|d, _, _, a| {
            let name = a.text(0)?.to_string();
            let there = d.shared.seats.get(&name).copied();
            there.map(|p| vec![player(p)]).ok_or_else(|| Error::new(format!("nobody has the seat \"{name}\"")))
        });
        "on" ("event, which?, function") Other "Does something whenever something happens." "on(\"building_finished\", { what = \"towers\" }, function(e) e.player:say(\"A tower!\") end)" Do(|d, lua, _, a| listen(d, lua, a, false));
        "once" ("event, which?, function") Other "The same, for one time." "once(\"attacked\", function(e) e.player:say(\"To arms!\") end)" Do(|d, lua, _, a| listen(d, lua, a, true));
        "wait" ("seconds") Other "Waits. Everything else goes on meanwhile." "wait(10)" Do(|d, lua, _, a| {
            let time = d.time(a, 0)?;
            d.wait(lua, Wait::Until(d.now + time))
        });
        "wait_for" ("event, which?") Other "Waits until something happens and answers what it was. With `seconds` in the braces: nil if it takes longer." "local e = wait_for(\"building_taken\", { player = player(1), seconds = 60 })" Do(|d, lua, _, a| {
            let kind = d.event_kind(a)?;
            let (filter, time) = d.filter(lua, kind, a.get(1), true)?;
            d.wait(lua, Wait::Event { kind, filter, until: time.map(|t| d.now + t) })
        });
        "wait_until" ("function, seconds?") Other "Waits until a function says yes, and answers what it said. It is asked once a second, at most as long as the second number says." "wait_until(function() return player(1):count(\"gold\") > 5 end, 60)" There;
        "wait_for_goals" ("goal, …") Other "Waits until all these goals are reached; false if one has failed." "wait_for_goals(goal{ text = \"Store 20 boards\", count = function() return player(1):count(\"board\") end, of = 20 })" Do(|d, lua, _, a| {
            let mut all = Vec::new();
            for v in &a.0 {
                d.spread(lua, v, &mut all)?;
            }
            let goals: Option<Vec<u32>> = all.iter().map(|v| handle(v).filter(|h| h.0 == class::GOAL).map(|h| h.1 as u32)).collect();
            let goals = goals.ok_or_else(|| Error::new("wait_for_goals wants goals"))?;
            d.wait(lua, Wait::Goals(goals))
        });
        "every" ("seconds, function") Other "Does something again and again. A round is left out while the last one still waits." "every(30, function() players:give(\"fish\", 1) end)" Do(|d, lua, _, a| {
            let every = d.time(a, 0)?.max(1);
            let function = d.function(lua, a, 1)?;
            d.room(d.own.timers.len() + d.own.handlers.len(), 1000, "handlers")?;
            let n = d.own.number();
            let function = lua.keep(function);
            d.own.timers.insert(n, Timer { function, every, next: d.now + every, failed: 0 });
            Ok(vec![object((class::JOB, n.into()))])
        });
        "after" ("seconds, function") Other "Does something later." "after(5 * minute, function() players:say(\"Five minutes!\") end)" Do(|d, lua, _, a| {
            let time = d.time(a, 0)?;
            let function = d.function(lua, a, 1)?;
            let n = d.start(lua, function, Purpose::Free, Wait::Until(d.now + time))?;
            Ok(vec![object((class::JOB, n.into()))])
        });
        "start" ("function") Other "Lets something run beside the rest, which may wait." "start(function() wait(5) players:say(\"Hello!\") end)" Do(|d, lua, _, a| {
            let function = d.function(lua, a, 0)?;
            let n = d.start(lua, function, Purpose::Free, Wait::Ready(None))?;
            Ok(vec![object((class::JOB, n.into()))])
        });
        "rule" ("{ when = …, does = … }") Other "When all in `when` is true, all in `does` happens. It looks once a second, or with `on` when that event happens, rests for `pause` minutes (1 if nothing is said) and does it at most `times` times." "rule{ when = { { \"soldiers\", player(1), \"<\", 10 } }, does = { { \"give\", player(1), \"swordsman\", 5 } }, pause = 10, times = 3 }" There;
        "text" ("{ en = …, de = … }") Other "A text in several languages; everybody sees their own. Called with braces it fills the gaps." "local hello = text{ en = \"Welcome, {who}!\" }  player(1):say(hello{ who = player(1) })" Do(|d, lua, _, a| {
            let t = a.table(0)?;
            d.say_of(lua, a.get(0))?;
            lua.table_mut(t).meta = Some(d.own.metas.text);
            Ok(vec![Value::Table(t)])
        });
        "goal" ("{ text = …, count = …, of = … }") Other "A goal on the screen. With `count` it is reached by itself; `players`: who has it." "goal{ text = \"Build a tower\", count = function() return player(1):count(\"towers\") end, of = 1 }" Do(new_goal);
        "clock" ("{ text = …, seconds = … }") Other "A clock on the screen that runs down. `paused = true`: it waits; `players`: who sees it." "clock{ text = \"Peace\", seconds = 15 * minute }:wait()" Do(new_clock);
        "score" ("{ text = …, count = … }") Other "A table on the screen with a number for every team." "score{ text = \"Points\", count = function(team) return team:count(\"land\") end }" Do(new_score);
        "map" ("{ about = …, options = … }") Other "The head of a map's script. `areas = { hill = { x, y, radius } }` and `names = { [\"old castle\"] = { x, y } }` name parts of the map; `options` are those of the match that nobody can change." "map{ about = \"For four players\", options = { cheats = false } }" Do(|d, lua, _, a| head_of(d, lua, a, Kind::Map));
        "mode" ("{ name = …, about = …, games = …, settings = … }") Other "The head of a mode, which works on many maps. `areas = { hill = 8 }`: where the map has no such area, it is a circle in the middle; `options` are those of the match that nobody can change." "mode{ name = \"Only bows\", games = { \"s3\", \"s4\" } }" Do(|d, lua, _, a| head_of(d, lua, a, Kind::Mode));
    }
    Match {
        "time" ("") Number "Seconds since the beginning, at normal speed." "print(match.time)" Read(|d, _, _| Ok(((d.now / 1000) as i64).into()));
        "games" ("") List "The games that are played: \"s1\", \"s2\", \"s3\", \"s4\", \"wl\"." "print(match.games[1])" Read(|d, lua, _| {
            let games = d.m.games().into_iter().map(|g| game_word(g).into()).collect();
            Ok(d.list(lua, games))
        });
        "difficulty" ("") Number "How hard it shall be: 0 easy, 1 normal, 2 hard." "print(match.difficulty)" Read(|d, _, _| Ok(i64::from(d.shared.difficulty).into()));
        "usual_end" ("") Truth "False: nobody wins or is out by the rules of the game; the script says who. `player_lost` is still told." "match.usual_end = false" Both(
            |d, _, _| Ok((!d.shared.own_end).into()),
            |d, _, _, v| {
                d.shared.own_end = !v.truthy();
                d.m.set_usual_end(v.truthy());
                Ok(())
            },
        );
        "has" ("word") Truth "Whether somebody here has something, or can do it: \"ships\", \"magic\", \"free_soldiers\", \"levels\", \"treaties\", \"fog\"." "print(match.has(\"ships\"))" Do(|d, _, _, a| {
            let all: Vec<u8> = (1..=d.m.players()).filter(|&p| d.m.plays(p)).collect();
            let mut there = false;
            for p in all {
                there |= d.has(p, a)?;
            }
            Ok(vec![there.into()])
        });
        "middle" ("") Other "The place that is about as far for everybody, and that everybody can walk to." "player(1):look(match.middle)" Read(|d, lua, _| {
            lua.charge(20_000);
            Ok(d.m.middle().map_or(Value::Nil, super::desk::place))
        });
        "win" ("who") Nothing "A player, a team or a list of them has won, all together." "match.win(player(1))" Do(|d, lua, _, a| {
            let who = d.players_of(lua, a.get(0))?;
            d.m.script_win(&who);
            Ok(vec![])
        });
        "draw" ("") Nothing "The match is over, and all who are still in it have won." "match.draw()" Do(|d, _, _, _| {
            let all: Vec<u8> = (1..=d.m.players()).filter(|&p| d.m.plays(p) && !d.m.defeated(p)).collect();
            d.m.script_win(&all);
            Ok(vec![])
        });
        "peace" ("on?") Nothing "Nobody can attack anybody, or it is over with `false`." "match.peace(true)" Do(|d, _, _, a| {
            d.m.script_peace(a.0.is_empty() || a.get(0).truthy());
            Ok(vec![])
        });
    }
    Player {
        "number" ("") Number "From 1." "print(player(1).number)" Read(|_, _, h| Ok((h.1 as i64).into()));
        "tribe" ("") Other "\"roman\", \"viking\", \"mayan\", \"trojan\", \"dark\", \"egyptian\", \"asian\", \"amazon\", \"nubian\", \"japanese\", \"barbarians\" and so on." "print(player(1).tribe)" Read(|d, _, h| Ok(d.m.tribe_word(h.1 as u8).into()));
        "game" ("") Other "The game whose rules the player plays by, like \"s4\"." "print(player(1).game)" Read(|d, _, h| Ok(game_word(d.m.game_of(h.1 as u8)).into()));
        "team" ("") Other "The player's team at the beginning." "player(1).team:say(\"Hello!\")" Read(|d, _, h| {
            let n = d.shared.teams.iter().position(|t| t.contains(&(h.1 as u8)));
            Ok(n.map_or(Value::Nil, |n| object((class::TEAM, n as u64))))
        });
        "alive" ("") Truth "Whether the player is still in it." "print(player(1).alive)" Read(|d, _, h| Ok(d.is_in(h.1 as u8).into()));
        "start" ("") Other "The place where the player began. In The Settlers I there is none until the castle stands." "player(1):look(player(1).start)" Read(|d, _, h| Ok(d.m.start_of(h.1 as u8).map_or(Value::Nil, super::desk::place)));
        "count" ("what, area?") Number "How many the player has: goods in stock, finished buildings, people, or points of land with \"land\", \"trees\" and \"rocks\" on it." "print(player(1):count(\"board\"))" Do(|d, lua, me, a| {
            let (p, what) = (one(me), d.what(lua, a.get(0))?);
            let area = d.area_or_all(lua, a.get(1))?;
            Ok(vec![d.count(lua, p, &what, area).into()])
        });
        "buildings" ("what?, area?") List "The player's finished buildings, the oldest first." "print(#player(1):buildings(\"towers\"))" Do(|d, lua, me, a| {
            let what = d.what_or(lua, a.get(0), "buildings")?;
            let area = d.area_or_all(lua, a.get(1))?;
            let all = d.houses(lua, one(me), &what, area);
            Ok(vec![d.list(lua, all)])
        });
        "units" ("what?, area?") List "The player's people, ships and machines, the oldest first." "player(1):units(\"soldiers\"):go(player(1).start)" Do(|d, lua, me, a| {
            let what = d.what_or(lua, a.get(0), "units")?;
            let area = d.area_or_all(lua, a.get(1))?;
            let all = d.units(lua, one(me), &what, area);
            Ok(vec![d.list(lua, all)])
        });
        "has" ("word") Truth "Whether the player's people know something at all, or can do it: \"ships\", \"magic\", \"free_soldiers\" and so on." "print(player(1):has(\"vineyard\"))" Do(|d, _, me, a| Ok(vec![d.has(one(me), a)?.into()]));
        "allowed" ("what") Truth "Whether the player may build or have it." "print(player(1):allowed(\"castle\"))" Do(|d, lua, me, a| {
            let what = d.what(lua, a.get(0))?;
            Ok(vec![d.m.is_allowed(one(me), &what).into()])
        });
        "give" ("what, how many?, where?") Number "Goods or people out of nothing, at home if no place is given. Answers how many found room." "player(1):give(\"board\", 20)" Do(give);
        "take" ("what, how many?") Number "Takes goods away, all without a number. Answers how many it were." "player(1):take(\"goods\")" Do(|d, lua, me, a| {
            let (p, what) = (one(me), d.what(lua, a.get(0))?);
            let most = if a.get(1).is_nil() { u32::MAX } else { d.amount(a, 1, 1_000_000)? };
            if !what.has_goods() {
                return Err(Error::new("only goods can be taken away; people and buildings have `remove`"));
            }
            lua.charge(5_000);
            let took = d.m.take(p, &what, most);
            d.answer(p, "take", took.map(|n| i64::from(n).into()))
        });
        "create" ("whom, how many?, where?, { level = … }?") List "New people, ships or machines. Answers a list that takes orders. In The Settlers II nobody commands people: the list is empty, and they wait in a storehouse." "player(1):create(\"swordsman\", 10, player(1).start, { level = 2 })" Do(create);
        "build" ("what, where, { site = true }?") Other "A finished building, or a building site, as near as there is room. Answers it." "player(1):build(\"tower\", player(1).start)" Do(|d, lua, me, a| {
            let (p, what) = (one(me), d.single(lua, a.get(0))?);
            if !what.has_houses() {
                return Err(Error::new("only buildings can be built"));
            }
            let Some(at) = d.at(lua, a.get(1))? else { return Err(Error::new("build wants to know where")) };
            let more = fields(lua, a.get(2), &["site"])?;
            let finished = !more.iter().any(|(_, v)| v.truthy());
            lua.charge(10_000);
            let house = d.m.create_house(p, &what, at, 20, finished);
            let house = house.map(|h| object(d.shared.house(d.m, h)));
            d.answer(p, "build", house)
        });
        "forbid" ("what") Nothing "The player may not build or have it from now on. What is there stays." "players:forbid(\"soldiers\")" Do(|d, lua, me, a| forbid(d, lua, me, a, true));
        "allow" ("what") Nothing "Takes a `forbid` back." "players:allow(\"bowman\")" Do(|d, lua, me, a| forbid(d, lua, me, a, false));
        "peace" ("with whom, on?") Nothing "A treaty between players, where there are treaties (Settlers II and III)." "player(1):peace(player(2))" Do(|d, lua, me, a| {
            let (p, on) = (one(me), a.0.len() < 2 || a.get(1).truthy());
            for other in d.players_of(lua, a.get(0))? {
                if other != p
                    && let Err(why) = d.m.treaty(p, other, on)
                {
                    return d.answer(p, "peace", Err(why));
                }
            }
            Ok(vec![])
        });
        "reveal" ("area?, seconds?") Nothing "Shows the player a part of the map, or all of it." "player(1):reveal(area(player(2).start, 10), 60)" Do(|d, lua, me, a| {
            let area = match a.get(0) {
                Value::Nil => Area { at: d.m.extent().map(|n| n / 2), radius: d.m.extent().into_iter().max().unwrap_or(0) },
                v => d.around(lua, v, 10)?,
            };
            let time = if a.get(1).is_nil() { None } else { Some(d.time(a, 1)?.min(u32::MAX.into()) as u32) };
            d.m.reveal(one(me), area, time);
            Ok(vec![])
        });
        "say" ("text, where?") Nothing "A message for the player. With a place one can jump there." "player(1):say(\"Hello!\")" Do(|d, lua, me, a| {
            let text = d.say_of(lua, a.get(0))?;
            let at = d.at(lua, a.get(1))?;
            d.say(one(me), text, at);
            Ok(vec![])
        });
        "look" ("where") Nothing "Moves the player's view." "player(1):look(player(1).start)" Do(|d, lua, me, a| {
            if let Some(at) = d.at(lua, a.get(0))? {
                d.look(one(me), at);
            }
            Ok(vec![])
        });
        "point" ("where") Nothing "Shows the player a place with a sign, on the land and on the small map, for a few seconds." "player(1):point(player(1).start)" Do(|d, lua, me, a| {
            if let Some(at) = d.at(lua, a.get(0))? {
                d.point(one(me), at);
            }
            Ok(vec![])
        });
        "ask" ("{ text = …, who = …, answers = { … } }") Other "Asks the player and waits for the answer: the word of what was chosen. Without `answers` one can only go on. After `seconds`, or if nobody sits there, it answers `otherwise`, or nil without it." "local a = player(1):ask{ who = \"The elder\", text = \"Will you help us?\", answers = { yes = \"Of course.\", no = \"Never!\" }, seconds = 60, otherwise = \"no\" }" Do(ask);
        "win" ("") Nothing "The player has won. A list or a team wins together." "player(1):win()" Together(|d, lua, me, _| {
            let mut all = Vec::new();
            for v in me {
                all.extend(d.players_of(lua, v)?);
            }
            d.m.script_win(&all);
            Ok(vec![])
        });
        "lose" ("") Nothing "The player is out." "player(2):lose()" Do(|d, _, me, _| {
            let p = one(me);
            if d.is_in(p) {
                d.m.script_lose(p);
            }
            Ok(vec![])
        });
    }
    Team {
        "number" ("") Number "Its place in `teams`." "print(teams[1].number)" Read(|_, _, h| Ok((h.1 as i64 + 1).into()));
        "players" ("") List "Everybody in it." "print(#teams[1].players)" Read(|d, lua, h| Ok(d.players_list(lua, d.team(h.1), |_, _| true)));
        "people" ("") List "The people in it." "print(#teams[1].people)" Read(|d, lua, h| Ok(d.players_list(lua, d.team(h.1), |d, p| d.shared.people.contains(&p))));
        "computers" ("") List "The computer players in it." "print(#teams[1].computers)" Read(|d, lua, h| Ok(d.players_list(lua, d.team(h.1), |d, p| !d.shared.people.contains(&p))));
        "alive" ("") Truth "Whether somebody of it is still in it." "print(teams[1].alive)" Read(|d, _, h| Ok(d.team(h.1).into_iter().any(|p| d.is_in(p)).into()));
    }
    List {
        "people" ("") List "Of `players`: those who sit at a machine." "players.people:say(\"Hello!\")" Read(|d, lua, _| Ok(d.players_list(lua, d.everybody(), |d, p| d.shared.people.contains(&p))));
        "computers" ("") List "Of `players`: the computer players." "print(#players.computers)" Read(|d, lua, _| Ok(d.players_list(lua, d.everybody(), |d, p| !d.shared.people.contains(&p))));
    }
    Place {
        "x" ("") Number "From the left." "print(player(1).start.x)" Read(|_, _, h| Ok(i64::from(super::desk::place_at(h.1)[0]).into()));
        "y" ("") Number "From the top." "print(player(1).start.y)" Read(|_, _, h| Ok(i64::from(super::desk::place_at(h.1)[1]).into()));
        "player" ("") Other "Whose land it is; nil if it is nobody's." "print(place(100, 120).player == player(1))" Read(|d, _, h| {
            let owner = d.m.ground_at(super::desk::place_at(h.1)).map(|s| s.owner).filter(|o| *o > 0 && *o <= d.m.players());
            Ok(owner.map_or(Value::Nil, player))
        });
        "ground" ("") Other "\"water\", \"mountain\" (where mines can be) or \"land\"." "print(player(1).start.ground)" Read(|d, _, h| Ok(d.m.ground_at(super::desk::place_at(h.1)).map_or(Value::Nil, |s| s.ground.into())));
        "reaches" ("where") Truth "Whether somebody could walk from here to there." "print(player(1).start:reaches(player(2).start))" Do(|d, lua, me, a| {
            lua.charge(200);
            let from = handle(&me[0]).map(|h| super::desk::place_at(h.1)).and_then(|p| d.m.ground_near(p));
            let to = d.at(lua, a.get(0))?.and_then(|p| d.m.ground_near(p));
            Ok(vec![from.zip(to).is_some_and(|(a, b)| d.m.can_walk(a, b)).into()])
        });
        "edge" ("") Other "The nearest point at the edge of the map from which one can walk here." "local gate = player(1).start:edge()" Do(|d, lua, me, _| {
            lua.charge(1_000);
            let at = handle(&me[0]).map(|h| super::desk::place_at(h.1));
            Ok(vec![at.and_then(|at| d.m.edge_near(at)).map_or(Value::Nil, super::desk::place)])
        });
        "distance" ("to where") Other "How far it is, in points of the map." "print(player(1).start:distance(player(2).start))" Do(|d, lua, me, a| {
            let from = handle(&me[0]).map(|h| super::desk::place_at(h.1));
            let to = d.at(lua, a.get(0))?;
            Ok(vec![from.zip(to).map_or(Value::Nil, |(a, b)| i64::from(d.m.measure().distance(a, b)).into())])
        });
    }
    Area {
        "center" ("") Other "Its middle." "player(1):look(area(player(2).start, 9).center)" Read(|_, _, h| Ok(super::desk::place(super::desk::area_at(h.1).at)));
        "radius" ("") Number "From the middle to its edge." "print(area(player(1).start, 9).radius)" Read(|_, _, h| Ok(i64::from(super::desk::area_at(h.1).radius).into()));
        "has" ("thing") Truth "Whether a place, a building or somebody is in it." "print(area(player(1).start, 9):has(player(1).start))" Do(|d, lua, me, a| {
            let at = d.at(lua, a.get(0))?;
            Ok(vec![at.is_some_and(|p| d.m.measure().has(area_of(me), p)).into()])
        });
        "count" ("what, whose?") Number "How many there are in it, of everybody or of some players. \"trees\" and \"rocks\" also count on land of nobody." "print(area(player(1).start, 20):count(\"soldiers\", player(2)))" Do(|d, lua, me, a| {
            let what = d.what(lua, a.get(0))?;
            if a.get(1).is_nil() {
                return Ok(vec![d.count_all(lua, &what, area_of(me)).into()]);
            }
            let who = d.whose(lua, a.get(1))?;
            let n: i64 = who.into_iter().map(|p| d.count(lua, p, &what, Some(area_of(me)))).sum();
            Ok(vec![n.into()])
        });
        "units" ("what?, whose?") List "Who is in it." "area(player(1).start, 20):units(\"soldiers\", player(2)):remove()" Do(|d, lua, me, a| {
            let (what, who) = (d.what_or(lua, a.get(0), "units")?, d.whose(lua, a.get(1))?);
            let mut all = Vec::new();
            for p in who {
                all.extend(d.units(lua, p, &what, Some(area_of(me))));
            }
            Ok(vec![d.list(lua, all)])
        });
        "buildings" ("what?, whose?") List "The finished buildings in it." "print(#area(player(1).start, 20):buildings())" Do(|d, lua, me, a| {
            let (what, who) = (d.what_or(lua, a.get(0), "buildings")?, d.whose(lua, a.get(1))?);
            let mut all = Vec::new();
            for p in who {
                all.extend(d.houses(lua, p, &what, Some(area_of(me))));
            }
            Ok(vec![d.list(lua, all)])
        });
        "holder" ("") Other "The team that owns more than half of its land, or nil." "print(area(player(1).start, 9):holder() == player(1).team)" Do(|d, lua, me, _| {
            let area = area_of(me);
            lua.charge(u64::from(area.radius).pow(2) * 3);
            Ok(vec![d.shared.holder(d.m, area).map_or(Value::Nil, |t| object((class::TEAM, t.into())))])
        });
    }
    Building {
        "kind" ("") Other "What it is." "print(player(1):buildings()[1].kind)" Read(|d, _, h| Ok(d.house(h).map_or(Value::Nil, |i| words::name_of(i.thing).into())));
        "player" ("") Other "Whose it is." "print(player(1):buildings()[1].player == player(1))" Read(|d, _, h| Ok(d.house(h).map_or(Value::Nil, |i| player(i.player))));
        "place" ("") Other "Where it stands." "player(1):look(player(1):buildings()[1].place)" Read(|d, _, h| Ok(d.house(h).map_or(Value::Nil, |i| super::desk::place(i.at))));
        "finished" ("") Truth "False: it is a building site." "print(player(1):buildings()[1].finished)" Read(|d, _, h| Ok(d.house(h).is_some_and(|i| i.finished).into()));
        "alive" ("") Truth "Whether it still stands." "print(player(1):buildings()[1].alive)" Read(|d, _, h| Ok(d.house(h).is_some().into()));
        "working" ("") Truth "False after `stop`, or if its player has stopped it." "print(player(1):buildings()[1].working)" Read(|d, _, h| {
            let house = d.shared.house_of(d.m, h).filter(|&h| d.m.is_there(h));
            Ok(house.is_some_and(|h| !d.m.is_stopped(h)).into())
        });
        "stop" ("") Nothing "It stands still until `go_on`, or until its player starts it again. Houses of soldiers and stores do not care." "player(1):buildings(\"mines\"):stop()" Do(|d, lua, me, _| stop(d, lua, me, true));
        "go_on" ("") Nothing "It works again." "player(1):buildings(\"mines\"):go_on()" Do(|d, lua, me, _| stop(d, lua, me, false));
        "is" ("what") Truth "Whether it is one of these." "print(player(1):buildings()[1]:is(\"towers\"))" Do(|d, lua, me, a| {
            let thing = handle(&me[0]).and_then(|h| d.house(h)).map(|i| i.thing);
            is(d, lua, thing, a)
        });
        "man" ("whom, how many?, { level = … }?") Number "New soldiers inside. Answers how many there was room for." "player(1):buildings(\"towers\")[1]:man(\"swordsman\", 1)" Do(|d, lua, me, a| {
            let what = d.single(lua, a.get(0))?;
            let count = if matches!(a.get(1), Value::Nil | Value::Table(_)) { 1 } else { d.amount(a, 1, 100)? };
            let more = a.0.iter().find(|v| matches!(v, Value::Table(_))).cloned().unwrap_or_default();
            let level = d.level(lua, &more)?;
            let house = handle(&me[0]).and_then(|h| d.shared.house_of(d.m, h));
            lua.charge(500);
            let inside = house.map_or(0, |h| d.m.man(h, &what, level, count));
            Ok(vec![i64::from(inside).into()])
        });
        "give_to" ("player") Nothing "The tower belongs to somebody else, and the land it holds. What others have on that land burns, as after a fight." "player(1):buildings(\"towers\")[1]:give_to(player(2))" Do(|d, lua, me, a| {
            let heir = d.one_player(lua, a.get(0))?;
            let Some(house) = handle(&me[0]).and_then(|h| d.shared.house_of(d.m, h)) else { return Ok(vec![]) };
            lua.charge(5_000);
            let done = d.m.give_house(house, heir).map(|()| Value::Bool(true));
            d.answer(heir, "give_to", done)
        });
        "remove" ("") Nothing "It is gone." "player(1):buildings(\"towers\")[1]:remove()" Do(|d, lua, me, _| {
            lua.charge(2_000);
            if let Some(h) = handle(&me[0]).and_then(|h| d.shared.house_of(d.m, h)) {
                d.m.remove_house(h);
            }
            Ok(vec![])
        });
    }
    Unit {
        "kind" ("") Other "What it is." "print(player(1):units()[1].kind)" Read(|d, _, h| Ok(d.unit(h).map_or(Value::Nil, |i| words::name_of(i.thing).into())));
        "player" ("") Other "Whose it is." "print(player(1):units()[1].player == player(1))" Read(|d, _, h| Ok(d.unit(h).map_or(Value::Nil, |i| player(i.player))));
        "place" ("") Other "Where it is." "player(1):look(player(1):units()[1].place)" Read(|d, _, h| Ok(d.unit(h).map_or(Value::Nil, |i| super::desk::place(i.at))));
        "level" ("") Number "Of soldiers: 1 to 3, in The Settlers II to 5." "print(player(1):units(\"soldiers\")[1].level)" Read(|d, _, h| Ok(d.unit(h).map_or(Value::Nil, |i| i64::from(i.level).into())));
        "health" ("") Number "In percent." "print(player(1):units(\"soldiers\")[1].health)" Read(|d, _, h| Ok(d.unit(h).map_or(0, |i| i64::from(i.health)).into()));
        "alive" ("") Truth "Whether it still lives." "print(player(1):units()[1].alive)" Read(|d, _, h| Ok(d.unit(h).is_some().into()));
        "is" ("what") Truth "Whether it is one of these." "print(player(1):units()[1]:is(\"soldiers\"))" Do(|d, lua, me, a| {
            let thing = handle(&me[0]).and_then(|h| d.unit(h)).map(|i| i.thing);
            is(d, lua, thing, a)
        });
        "go" ("where") Nothing "Soldiers, specialists, ships and machines go there and fight whom they meet." "player(1):units(\"soldiers\"):go(player(1).start)" Together(|d, lua, me, a| {
            let Some(to) = d.at(lua, a.get(0))? else { return Ok(vec![]) };
            send(d, lua, me, Target::Place(to))
        });
        "attack" ("whom") Nothing "Attacks a player, a building, a place, \"nearest\" or \"weakest\" until nothing is left." "player(2):units(\"soldiers\"):attack(player(1))" Together(|d, lua, me, a| {
            let target = match a.get(0) {
                Value::Text(t) if t.is("nearest") => Target::Nearest,
                Value::Text(t) if t.is("weakest") => Target::Weakest,
                v => match handle(v) {
                    Some((class::PLAYER, p)) => Target::Player(p as u8),
                    Some((class::TEAM, _)) => Target::Players(d.players_of(lua, v)?),
                    Some((c, n)) if matches!(Of::class(c), Some(Of::Building | Of::Unit)) => Target::Thing(c, n),
                    Some((class::PLACE | class::AREA, _)) => match d.at(lua, v)? {
                        Some(at) => Target::Place(at),
                        None => return Ok(vec![]),
                    },
                    _ => return Err(Error::new("attack wants a player, a building, a place, \"nearest\" or \"weakest\"")),
                },
            };
            send(d, lua, me, target)
        });
        "heal" ("percent?") Nothing "It gets so many percent of its health back, or all of it." "player(1):units(\"soldiers\"):heal(20)" Do(|d, lua, me, a| {
            let percent = d.amount_or(a, 0, 100, 100)?;
            change_health(d, lua, me, percent as i32)
        });
        "hurt" ("percent") Nothing "It loses so many percent of its health, and dies without any." "player(1):units(\"soldiers\"):hurt(20)" Do(|d, lua, me, a| {
            let percent = d.amount(a, 0, 100)?;
            change_health(d, lua, me, -(percent as i32))
        });
        "remove" ("") Nothing "It is gone, without a trace." "player(2):units(\"soldiers\"):remove()" Do(|d, lua, me, _| {
            lua.charge(100);
            if let Some(u) = handle(&me[0]).and_then(Unit::of).filter(|&u| d.m.unit(u).is_some()) {
                d.m.remove_unit(u);
            }
            Ok(vec![])
        });
    }
    Clock {
        "left" ("") Number "Seconds until it is over. It can be set, too." "local c = clock{ text = \"Peace\", seconds = 60 }  c.left = c.left + 30" Both(
            |d, _, h| Ok((d.own.clocks.get(&(h.1 as u32)).map_or(0, |c| c.left_at(d.now).div_ceil(1000)) as i64).into()),
            |d, _, h, v| {
                let left = super::desk::time(v)?;
                let now = d.now;
                if let Some(c) = d.own.clocks.get_mut(&(h.1 as u32)) {
                    c.left = left;
                    c.ends = c.ends.map(|_| now + left);
                }
                Ok(())
            },
        );
        "running" ("") Truth "Whether it runs." "print(clock{ text = \"Peace\", seconds = 60 }.running)" Read(|d, _, h| Ok(d.own.clocks.get(&(h.1 as u32)).is_some_and(|c| c.ends.is_some()).into()));
        "pause" ("") Nothing "It stands still." "clock{ text = \"Peace\", seconds = 60 }:pause()" Do(|d, _, me, _| {
            let now = d.now;
            if let Some(c) = clock(d, me) {
                (c.left, c.ends) = (c.left_at(now), None);
            }
            Ok(vec![])
        });
        "go" ("") Nothing "It runs on." "clock{ text = \"Peace\", seconds = 60, paused = true }:go()" Do(|d, _, me, _| {
            let now = d.now;
            if let Some(c) = clock(d, me) {
                c.ends = Some(now + c.left_at(now));
            }
            Ok(vec![])
        });
        "wait" ("") Nothing "Waits until it is over." "clock{ text = \"Peace\", seconds = 60 }:wait()" Do(|d, lua, me, _| {
            let n = handle(&me[0]).map_or(0, |h| h.1 as u32);
            if d.own.clocks.contains_key(&n) { d.wait(lua, Wait::Clock(n)) } else { Ok(vec![]) }
        });
        "remove" ("") Nothing "It is gone; nothing is told." "clock{ text = \"Peace\", seconds = 60 }:remove()" Do(|d, _, me, _| {
            if let Some(h) = handle(&me[0]) {
                d.own.clocks.remove(&(h.1 as u32));
            }
            Ok(vec![])
        });
    }
    Goal {
        "now" ("") Number "How far it is. It can be set, too, if the goal does not count by itself." "local g = goal{ text = \"Three towers\", of = 3 }  g.now = g.now + 1" Both(
            |d, _, h| Ok(d.own.goals.get(&(h.1 as u32)).map_or(0, |g| g.now).into()),
            |d, _, h, v| {
                let now = v.integer().ok_or_else(|| Error::new("a goal counts in whole numbers"))?;
                d.own.reach(h.1 as u32, now);
                Ok(())
            },
        );
        "of" ("") Number "How many are needed; 0: the script says when." "print(goal{ text = \"Three towers\", of = 3 }.of)" Read(|d, _, h| Ok(d.own.goals.get(&(h.1 as u32)).map_or(0, |g| g.of).into()));
        "state" ("") Other "\"open\", \"done\" or \"failed\"." "print(goal{ text = \"Survive\" }.state)" Read(|d, _, h| {
            let state = d.own.goals.get(&(h.1 as u32)).map_or(GoalState::Done, |g| g.state);
            Ok(match state { GoalState::Open => "open", GoalState::Done => "done", GoalState::Failed => "failed" }.into())
        });
        "done" ("") Nothing "It is reached." "goal{ text = \"Survive\" }:done()" Do(|d, _, me, _| {
            if let Some(h) = handle(&me[0]) {
                d.own.end_goal(h.1 as u32, GoalState::Done);
            }
            Ok(vec![])
        });
        "fail" ("") Nothing "It cannot be reached any more." "goal{ text = \"Survive\" }:fail()" Do(|d, _, me, _| {
            if let Some(h) = handle(&me[0]) {
                d.own.end_goal(h.1 as u32, GoalState::Failed);
            }
            Ok(vec![])
        });
        "show" ("") Nothing "It stands on the screen again." "goal{ text = \"Survive\", hidden = true }:show()" Do(|d, _, me, _| {
            if let Some(g) = handle(&me[0]).and_then(|h| d.own.goals.get_mut(&(h.1 as u32))) {
                g.hidden = false;
            }
            Ok(vec![])
        });
        "hide" ("") Nothing "It is still a goal, but nobody sees it." "goal{ text = \"Survive\" }:hide()" Do(|d, _, me, _| {
            if let Some(g) = handle(&me[0]).and_then(|h| d.own.goals.get_mut(&(h.1 as u32))) {
                g.hidden = true;
            }
            Ok(vec![])
        });
    }
    Score {
        "best" ("") Other "The team with the most points, nil if several have as many." "local s = score{ text = \"Land\", count = function(t) return t:count(\"land\") end }  print(s:best())" Do(|d, _, me, _| {
            let points = handle(&me[0]).and_then(|h| d.own.scores.get(&(h.1 as u32))).map(|s| s.points.clone()).unwrap_or_default();
            let most = points.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max);
            let mut best = points.iter().enumerate().filter(|(_, p)| **p == Some(most));
            let first = best.next().filter(|_| best.next().is_none());
            Ok(vec![first.map_or(Value::Nil, |(t, _)| object((class::TEAM, t as u64)))])
        });
        "of" ("team") Other "What a team had when it was counted the last time, about a second ago." "local s = score{ text = \"Land\", count = function(t) return t:count(\"land\") end }  print(s:of(teams[1]))" Do(|d, lua, me, a| {
            let players = d.players_of(lua, a.get(0))?;
            let team = d.shared.teams.iter().position(|t| players.first().is_some_and(|p| t.contains(p)));
            let score = handle(&me[0]).and_then(|h| d.own.scores.get(&(h.1 as u32)));
            let points = score.zip(team).and_then(|(s, t)| s.points.get(t).copied().flatten());
            Ok(vec![points.map_or(Value::Nil, super::desk::number)])
        });
        "show" ("") Nothing "It stands on the screen again." "score{ text = \"Land\", count = function(t) return t:count(\"land\") end, hidden = true }:show()" Do(|d, _, me, _| {
            if let Some(s) = handle(&me[0]).and_then(|h| d.own.scores.get_mut(&(h.1 as u32))) {
                s.hidden = false;
            }
            Ok(vec![])
        });
        "hide" ("") Nothing "It counts on, but nobody sees it." "score{ text = \"Land\", count = function(t) return t:count(\"land\") end }:hide()" Do(|d, _, me, _| {
            if let Some(s) = handle(&me[0]).and_then(|h| d.own.scores.get_mut(&(h.1 as u32))) {
                s.hidden = true;
            }
            Ok(vec![])
        });
    }
    Job {
        "stop" ("") Nothing "It does nothing any more." "local h = every(30, function() print(match.time) end)  h:stop()" Do(|d, lua, me, _| {
            if let Some(h) = handle(&me[0]) {
                d.stop(lua, h.1 as u32);
            }
            Ok(vec![])
        });
    }
}

/// Everything there is, for the help and the check.
pub fn rows() -> &'static [Row] {
    ROWS
}

/// By what it belongs to and name.
pub fn row(of: Of, name: &str) -> Option<&'static Row> {
    static BY_NAME: LazyLock<HashMap<(Of, &'static str), &'static Row>> = LazyLock::new(|| ROWS.iter().map(|r| ((r.of, r.name), r)).collect());
    BY_NAME.get(&(of, name)).copied()
}

/// A function of the engine as Lua knows it. Several things can have one with the same name.
pub(super) struct Native {
    pub name: String,
    pub rows: Vec<&'static Row>,
}

/// What stands in the metatable of texts: it fills their gaps.
pub(super) const FILL: &str = "#fill";

/// Their numbers can differ between versions; the names never do.
pub(super) fn natives() -> &'static [Native] {
    static ALL: LazyLock<Vec<Native>> = LazyLock::new(|| {
        let mut all: Vec<Native> = vec![Native { name: FILL.into(), rows: Vec::new() }];
        for r in ROWS.iter().filter(|r| matches!(r.run, Run::Do(_) | Run::Together(_))) {
            let name = native_name(r.of, r.name);
            match all.iter_mut().find(|n| n.name == name) {
                Some(n) => n.rows.push(r),
                None => all.push(Native { name, rows: vec![r] }),
            }
        }
        all
    });
    &ALL
}

fn native_name(of: Of, name: &str) -> String {
    match of {
        Of::Global => name.to_owned(),
        Of::Match => format!("match.{name}"),
        _ => format!(".{name}"),
    }
}

/// The number of a function.
pub(super) fn native(of: Of, name: &str) -> Option<usize> {
    static BY_NAME: LazyLock<HashMap<(Of, &'static str), usize>> = LazyLock::new(|| {
        let of_all = natives().iter().enumerate().flat_map(|(i, n)| n.rows.iter().map(move |r| ((r.of, r.name), i)));
        of_all.collect()
    });
    BY_NAME.get(&(of, name)).copied()
}

/// That of a method that anything has.
pub(super) fn method(name: &str) -> Option<usize> {
    static BY_NAME: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| {
        let of_all = natives().iter().enumerate().flat_map(|(i, n)| n.rows.iter().filter(|r| !matches!(r.of, Of::Global | Of::Match)).map(move |r| (r.name, i)));
        of_all.collect()
    });
    BY_NAME.get(name).copied()
}

pub(super) fn handle(v: &Value) -> Option<Handle> {
    if let Value::Object(o) = v { Some((o.class, o.id)) } else { None }
}

pub(super) fn game_word(game: crate::GameId) -> &'static str {
    use crate::GameId;
    match game {
        GameId::S1 => "s1",
        GameId::S2 => "s2",
        GameId::S3 => "s3",
        GameId::S4 => "s4",
        GameId::Wl => "wl",
    }
}

/// The player who does it.
fn one(me: &[Value]) -> u8 {
    me.first().and_then(handle).map_or(0, |h| h.1 as u8)
}

fn area_of(me: &[Value]) -> Area {
    super::desk::area_at(me.first().and_then(handle).map_or(0, |h| h.1))
}

fn clock<'a>(d: &'a mut Desk, me: &[Value]) -> Option<&'a mut Clock> {
    let n = handle(me.first()?)?.1 as u32;
    d.own.clocks.get_mut(&n)
}

fn is(d: &Desk, lua: &Lua, thing: Option<words::Thing>, a: &Args) -> Answer {
    let all = d.words(lua, a.get(0))?;
    let own = thing.map(words::own_name);
    Ok(vec![own.is_some_and(|own| all.iter().any(|w| super::events::means(&w.name, own))).into()])
}

fn listen(d: &mut Desk, lua: &mut Lua, a: &Args, once: bool) -> Answer {
    let kind = d.event_kind(a)?;
    let last = if a.0.len() > 2 { 2 } else { 1 };
    let function = d.function(lua, a, last)?;
    let which = if last == 2 { a.get(1).clone() } else { Value::Nil };
    let (filter, _) = d.filter(lua, kind, &which, false)?;
    d.room(d.own.timers.len() + d.own.handlers.len(), 1000, "handlers")?;
    let n = d.own.number();
    let function = lua.keep(function);
    d.own.handlers.insert(n, Handler { kind, filter, function, once, failed: 0 });
    Ok(vec![object((class::JOB, n.into()))])
}

fn give(d: &mut Desk, lua: &mut Lua, me: &[Value], a: &Args) -> Answer {
    let (p, what) = (one(me), d.single(lua, a.get(0))?);
    if what.has_goods() {
        let count = d.amount_or(a, 1, 1, 10_000)?;
        let at = d.at(lua, a.get(2))?;
        lua.charge(1_000 + u64::from(count) * 5);
        let given = d.m.give_to(p, &what, count, at);
        return d.answer(p, "give", given.map(|n| i64::from(n).into()));
    }
    let made = make(d, lua, a, p, what)?.map(|made| (made.count as i64).into());
    d.answer(p, "give", made)
}

fn create(d: &mut Desk, lua: &mut Lua, me: &[Value], a: &Args) -> Answer {
    let (p, what) = (one(me), d.single(lua, a.get(0))?);
    let made = make(d, lua, a, p, what)?.map(|made| {
        let all = made.units.into_iter().map(Unit::handle).map(object).collect();
        d.list(lua, all)
    });
    d.answer(p, "create", made)
}

/// New people, ships or machines, or why there are none.
fn make(d: &mut Desk, lua: &mut Lua, a: &Args, p: u8, what: &What) -> Result<std::result::Result<Made, Why>> {
    if !what.has_units() {
        return Err(Error::new("only people, ships and machines can be created; there are `give` and `build`, too"));
    }
    let count = d.amount_or(a, 1, 1, 1_000_000)?;
    let at = d.at(lua, a.get(2))?;
    let level = d.level(lua, a.get(3))?;
    let count = d.room_for_people(count);
    lua.charge(500 + count as u64 * 100);
    let Some(at) = at.or_else(|| d.m.home(p)) else {
        return Ok(Err("there is no place for them".into()));
    };
    let made = d.m.create_units(p, what, level, count, at);
    if let Ok(made) = &made {
        d.shared.made.extend(made.units.iter().map(|u| u.handle()));
    }
    Ok(made)
}

fn forbid(d: &mut Desk, lua: &mut Lua, me: &[Value], a: &Args, on: bool) -> Answer {
    let (p, what) = (one(me), d.what(lua, a.get(0))?);
    if !what.has_houses() && !what.has_units() {
        return Err(Error::new("only buildings, people, ships and machines can be forbidden"));
    }
    d.m.forbid(p, &what, on);
    Ok(vec![])
}

/// Somebody goes somewhere and may come back to it.
fn stop(d: &mut Desk, lua: &mut Lua, me: &[Value], on: bool) -> Answer {
    lua.charge(200);
    if let Some(h) = handle(&me[0]).and_then(|h| d.shared.house_of(d.m, h)).filter(|&h| d.m.is_there(h)) {
        d.m.stop_house(h, on);
    }
    Ok(vec![])
}

fn change_health(d: &mut Desk, lua: &mut Lua, me: &[Value], by: i32) -> Answer {
    lua.charge(100);
    if let Some(u) = handle(&me[0]).and_then(Unit::of).filter(|_| by != 0) {
        d.m.change_health(u, by);
    }
    Ok(vec![])
}

fn send(d: &mut Desk, lua: &mut Lua, me: &[Value], target: Target) -> Answer {
    let units: Vec<Unit> = me.iter().filter_map(handle).filter_map(Unit::of).collect();
    lua.charge(500 + units.len() as u64 * 20);
    let mut of: std::collections::BTreeMap<u8, Vec<Handle>> = Default::default();
    for u in units {
        if let Some(i) = d.m.unit(u) {
            of.entry(i.player).or_default().push(u.handle());
        }
    }
    for (player, units) in of {
        for old in &mut d.shared.raids {
            old.units.retain(|u| !units.contains(u));
        }
        let mut raid = Raid { player, units, target: target.clone(), to: None };
        if d.shared.lead(d.m, &mut raid) {
            d.room(d.shared.raids.len(), 1000, "attacks")?;
            d.shared.raids.push(raid);
        }
    }
    Ok(vec![])
}

fn new_goal(d: &mut Desk, lua: &mut Lua, _: &[Value], a: &Args) -> Answer {
    let mut goal = Goal { text: Default::default(), state: GoalState::Open, now: 0, of: 0, players: d.shared.people.clone(), hidden: false, count: None, failed: 0 };
    let (mut has_text, mut has_of) = (false, false);
    for (key, v) in fields(lua, a.get(0), IN_GOAL)? {
        match key.as_str() {
            "text" => (goal.text, has_text) = (d.say_of(lua, &v)?, true),
            "count" => goal.count = Some(d.keep_function(lua, &v, "count")?),
            "of" => {
                goal.of = v.integer().filter(|n| *n > 0).ok_or_else(|| Error::new("`of` is a whole number from 1"))?;
                has_of = true;
            }
            "players" => goal.players = d.players_of(lua, &v)?,
            _ => goal.hidden = v.truthy(),
        }
    }
    if !has_text {
        return Err(Error::new("a goal needs a text"));
    }
    if goal.count.is_some() && !has_of {
        goal.of = 1;
    }
    d.room(d.own.goals.values().filter(|g| g.state == GoalState::Open || !g.hidden).count(), 50, "goals")?;
    d.room(d.own.goals.len(), 1000, "goals")?;
    let n = d.own.number();
    d.own.goals.insert(n, goal);
    Ok(vec![object((class::GOAL, n.into()))])
}

fn new_clock(d: &mut Desk, lua: &mut Lua, _: &[Value], a: &Args) -> Answer {
    let mut clock = Clock { text: Default::default(), ends: None, left: 0, players: d.everybody() };
    let (mut paused, mut seconds) = (false, None);
    for (key, v) in fields(lua, a.get(0), IN_CLOCK)? {
        match key.as_str() {
            "text" => clock.text = d.say_of(lua, &v)?,
            "seconds" => seconds = Some(super::desk::time(&v)?),
            "players" => clock.players = d.players_of(lua, &v)?,
            _ => paused = v.truthy(),
        }
    }
    clock.left = seconds.ok_or_else(|| Error::new("a clock needs to know how many `seconds` it runs"))?;
    clock.ends = (!paused).then_some(d.now + clock.left);
    d.room(d.own.clocks.len(), 20, "clocks")?;
    let n = d.own.number();
    d.own.clocks.insert(n, clock);
    Ok(vec![object((class::CLOCK, n.into()))])
}

fn ask(d: &mut Desk, lua: &mut Lua, me: &[Value], a: &Args) -> Answer {
    const MOST: usize = 6;
    let mut q = Question { player: one(me), who: None, text: Default::default(), answers: Vec::new(), ends: None, otherwise: None };
    for (key, v) in fields(lua, a.get(0), IN_QUESTION)? {
        match key.as_str() {
            "who" => q.who = Some(d.say_of(lua, &v)?),
            "text" => q.text = d.say_of(lua, &v)?,
            "seconds" => q.ends = Some(d.now + super::desk::time(&v)?),
            "otherwise" => q.otherwise = Some(a_text(&v)?),
            _ => {
                let Value::Table(t) = v else { return Err(Error::new("answers are written like this: { yes = \"Of course.\", no = \"Never!\" }")) };
                for (word, text) in lua.table(t).iter() {
                    q.answers.push((a_text(&word)?, Some(d.say_of(lua, text)?)));
                }
            }
        }
    }
    if q.answers.is_empty() {
        q.answers.push(("ok".into(), None));
    }
    if q.answers.len() > MOST {
        return Err(Error::new(format!("a question cannot have more than {MOST} answers")));
    }
    if let Some(word) = q.otherwise.as_ref().filter(|w| !q.answers.iter().any(|a| a.0 == **w)) {
        return Err(Error::new(format!("`otherwise` is none of the answers: \"{word}\"{}", words::did_you_mean(word, q.answers.iter().map(|a| a.0.as_str())))));
    }
    if !d.shared.people.contains(&q.player) || d.m.computer(q.player).is_some() {
        return Ok(vec![q.otherwise.map_or(Value::Nil, |w| w.as_str().into())]);
    }
    d.room(d.own.questions.len(), 50, "open questions")?;
    let n = d.own.number();
    d.own.questions.insert(n, q);
    d.wait(lua, Wait::Question(n))
}

fn new_score(d: &mut Desk, lua: &mut Lua, _: &[Value], a: &Args) -> Answer {
    let (mut text, mut count, mut hidden) = (Default::default(), None, false);
    for (key, v) in fields(lua, a.get(0), IN_SCORE)? {
        match key.as_str() {
            "text" => text = d.say_of(lua, &v)?,
            "count" => count = Some(d.keep_function(lua, &v, "count")?),
            _ => hidden = v.truthy(),
        }
    }
    let count = count.ok_or_else(|| Error::new("a score needs a function `count` that gets a team"))?;
    d.room(d.own.scores.len(), 10, "scores")?;
    let n = d.own.number();
    let points = vec![None; d.shared.teams.len()];
    d.own.scores.insert(n, Score { text, points, hidden, count, failed: 0 });
    Ok(vec![object((class::SCORE, n.into()))])
}

/// The lobby has read it before the match: see [`super::head`]. Here it is what counts.
fn head_of(d: &mut Desk, lua: &mut Lua, a: &Args, kind: Kind) -> Answer {
    if d.own.kind != kind {
        return Err(Error::new(if kind == Kind::Mode { "the script of a map begins with map{ … }, `mode` is for modes" } else { "a mode begins with mode{ … }, `map` is for maps" }));
    }
    for (key, v) in fields(lua, a.get(0), head::known(kind))? {
        match key.as_str() {
            "name" | "about" => _ = d.say_of(lua, &v)?,
            "author" => _ = a_text(&v)?,
            "options" => _ = head::options(lua, &v)?,
            "games" => {
                let games = head::games(lua, &v)?;
                if let Some(g) = d.m.games().into_iter().find(|g| !games.contains(g)) {
                    d.refuse(format!("this script is not made for {}", g.title()));
                }
            }
            "areas" if kind == Kind::Map => d.name_areas(lua, &v)?,
            "areas" => d.need_areas(lua, &v)?,
            "names" => d.name_things(lua, &v)?,
            "seat" => {
                let (name, _) = head::seat(lua, &v)?;
                if !d.shared.seats.contains_key(&name) {
                    d.refuse(format!("nobody has the seat \"{name}\""));
                }
            }
            _ => {
                let all = d.settings(lua, &v)?;
                let mut table = wusel_lua::Table::from(Vec::new());
                for (name, s) in &all {
                    let v = match s {
                        Setting::Switch(b) => Value::Bool(*b),
                        Setting::Number(n) => Value::Int(*n),
                        Setting::Text(t) => t.as_str().into(),
                    };
                    table.set(name.as_str().into(), v);
                }
                d.own.settings = all;
                let table = lua.add_table(table);
                lua.set_global("setting", table);
            }
        }
    }
    Ok(vec![])
}

pub(super) fn a_text(v: &Value) -> Result<String> {
    v.text().map(|t| t.to_string()).ok_or_else(|| Error::new(format!("a text is wanted, not a {}", v.kind())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_can_be_explained() {
        for r in rows() {
            assert!(!r.says.is_empty() && r.says.ends_with('.'), "{}", r.name);
            assert!(r.example.contains(r.name), "{}", r.name);
            assert!(rows().iter().filter(|o| (o.of, o.name) == (r.of, r.name)).count() == 1, "{} is there twice", r.name);
        }
    }

    #[test]
    fn a_name_means_the_same_everywhere() {
        // (a list can hold anything, so its answers must be of one kind)
        for n in natives().iter().filter(|n| n.name.starts_with('.')) {
            assert!(n.rows.iter().all(|r| r.gives == n.rows[0].gives), "{}", n.name);
        }
    }
}

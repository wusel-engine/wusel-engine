// SPDX-License-Identifier: GPL-3.0-or-later

//! The thinking: from a [`Recipe`] to wishes. It knows no game. One module per game answers its
//! questions ([`Eyes`]) and carries out what it wants ([`Hands`]).
//!
//! Every few seconds, by level:
//!
//! 1. the plan goes on to its next stage if the current one has all it wants or its time is up;
//! 2. the rules are looked at from the first to the last;
//! 3. what comes out, character and wishes, goes to the hands ([`Aims`]).
//!
//! The same recipe, the same answers and the same seed lead to the same wishes.

use crate::recipe::{Is, Recipe};
use crate::script::{Rival, Said, Script};
use crate::words::{self, Act, Ask, LAND, Of, SOLDIERS, TRAITS, Thing, Trait, Unit, Whom, Why};
use serde::{Deserialize, Serialize};
use wusel_match::ai::{Lasting, Temper};

/// Answers questions about a match for one player: only what that player could know.
pub trait Eyes {
    /// `None`: nobody can say, or the game has no such thing. A condition about it does not
    /// hold, whichever way it asks.
    fn answer(&mut self, ask: Ask, of: Option<&'static Thing>) -> Option<i64>;

    /// The players of other teams who are still in the match, for a program ([`crate::script`]).
    fn rivals(&mut self) -> Vec<Rival> {
        Vec::new()
    }
}

/// Carries out what a mind wants, by orders that a person could give.
pub trait Hands {
    /// What counts from now on. Called after every thought; mostly nothing has changed.
    fn aim(&mut self, aims: &Aims);

    /// Do something once: [`Act::Attack`], [`Act::Retreat`], [`Act::Expand`],
    /// [`Act::TearDown`] or [`Act::First`]. The mind sees to the others.
    fn act(&mut self, wish: &Wish) -> Result<(), Why>;

    /// There was no place for a building it wanted. A stage does not wait for it.
    fn has_no_place(&self, _building: &'static Thing) -> bool {
        false
    }
}

/// What a mind aims at all the time.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Aims {
    /// By [`Trait`], 0 to 100.
    pub character: [i32; words::COUNT],
    /// Buildings it shall have, the most important first.
    pub wants: Vec<(&'static Thing, u16)>,
    /// It has enough with so many.
    pub soldiers: Option<u16>,
    /// Percent of the land at the start.
    pub land: Option<u16>,
    /// It begins no attack by itself.
    pub peace: bool,
}

impl Aims {
    pub fn of(&self, t: Trait) -> i32 {
        self.character[t as usize]
    }
}

/// An action with everything found that it names.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wish {
    pub act: Act,
    pub of: Object,
    pub n: i64,
    pub minutes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Object {
    Nothing,
    Thing(&'static Thing),
    Enemy(Whom),
    Trait(Trait),
    /// By key; `None`: the next one.
    Stage(Option<u16>),
}

/// A condition of a rule.
#[derive(Debug, Clone, Copy)]
struct Test {
    ask: Ask,
    of: Object,
    is: Is,
    than: i64,
}

enum Goal {
    Building(&'static Thing, u16),
    Soldiers(u16),
    Land(u16),
}

struct Stage {
    /// Position in the recipe.
    at: usize,
    key: u16,
    minutes: i64,
    character: Vec<(Trait, i32)>,
    goals: Vec<Goal>,
}

struct Rule {
    at: usize,
    when: Vec<Test>,
    then: Vec<Wish>,
    pause: u32,
    times: i64,
}

/// A recipe ready to think with: names found, what is switched off or unknown left out.
struct Program {
    character: [i32; words::COUNT],
    stages: Vec<Stage>,
    rules: Vec<Rule>,
}

fn object(of: Of, name: &str) -> Option<Object> {
    Some(match of {
        Of::Nothing => Object::Nothing,
        Of::Building => Object::Thing(words::building_named(name)?),
        Of::Good | Of::Ground => Object::Thing(words::good_named(name)?),
        Of::Enemy => Object::Enemy(Whom::named(name)?),
        Of::Trait => Object::Trait(Trait::named(name)?),
        Of::Stage if name.is_empty() => Object::Stage(None),
        Of::Stage => Object::Stage(Some(name.parse().ok()?)),
    })
}

impl Program {
    fn of(recipe: &Recipe) -> Program {
        let mut character = [words::NEUTRAL; words::COUNT];
        for t in &TRAITS {
            character[t.it as usize] = recipe.character(t.it);
        }
        let goal = |w: &crate::recipe::Want| {
            let count = w.count.clamp(0, u16::MAX.into()) as u16;
            Some(match w.what.as_str() {
                SOLDIERS => Goal::Soldiers(count),
                LAND => Goal::Land(count),
                name => Goal::Building(words::building_named(name)?, count),
            })
        };
        let stage = |(at, s): (usize, &crate::recipe::Stage)| Stage {
            at,
            key: s.key,
            minutes: s.minutes,
            character: s.character.iter().filter_map(|(n, v)| Some((Trait::named(n)?, *v as i32))).collect(),
            goals: s.want.iter().filter_map(goal).collect(),
        };
        let test = |c: &crate::recipe::Condition| {
            let ask = Ask::named(&c.ask)?;
            Some(Test { ask, of: object(ask.words().of, &c.of)?, is: Is::named(&c.is)?, than: c.than })
        };
        let wish = |d: &crate::recipe::Deed| {
            let act = Act::named(&d.act)?;
            Some(Wish { act, of: object(act.words().of, &d.of)?, n: d.n, minutes: d.minutes })
        };
        let rule = |(at, r): (usize, &crate::recipe::Rule)| {
            // a rule sleeps if one of its conditions is unknown: without it, it would act too often
            let when = r.when.iter().map(test).collect::<Option<Vec<Test>>>()?;
            Some(Rule { at, when, then: r.then.iter().filter_map(wish).collect(), pause: r.pause.max(0) as u32 * 60, times: r.times })
        };
        Program {
            character,
            stages: recipe.plan.iter().enumerate().filter(|(_, s)| s.on).map(stage).collect(),
            rules: recipe.rules.iter().enumerate().filter(|(_, r)| r.on).filter_map(rule).filter(|r| !r.then.is_empty()).collect(),
        }
    }
}

/// What has happened in a mind, with the second of the match: for the preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    /// A stage began: position in the recipe's plan.
    Stage(usize),
    /// The conditions of a rule held: position in the recipe's rules.
    Rule(usize),
    /// An action of that rule did not work.
    Not(usize, Act, Why),
    /// A wish of the plan, or of a rule, found no place.
    NoPlace(&'static str),
}

/// What a mind remembers; part of savegames. It can do without.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Memory {
    chance: u64,
    /// Seconds of the match.
    begun: u32,
    stage: usize,
    stage_since: u32,
    /// By rule: when it can happen again, and how often it has.
    rules: Vec<(u32, u16)>,
    /// Trait, by how much, until when.
    moods: Vec<(u8, i32, u32)>,
    /// Buildings that rules asked for: position in [`words::BUILDINGS`], how many, until when.
    more: Vec<(u8, u16, u32)>,
    peace_until: u32,
}

/// Rules that ask for a building are forgotten after so long without a place for it.
const MORE_SECONDS: u32 = 15 * 60;
/// When nothing of a rule worked it is looked at again after so long.
const AGAIN_SECONDS: u32 = 30;
const MOST_LOG: usize = 2000;

pub struct Mind {
    program: Program,
    memory: Memory,
    /// Seconds between two thoughts.
    every: u32,
    /// What whoever arranged the match wants of it, whatever its recipe says.
    pub temper: Temper,
    next: u32,
    log: Vec<(u32, Event)>,
    aims: Aims,
    /// Buildings it has told about that they have no place.
    told: Vec<&'static str>,
    /// By rule: what did not work the last time.
    failed: Vec<Vec<(Act, Why)>>,
    /// The program of the recipe, or why there is none.
    script: Option<Script>,
    broken: Vec<Said>,
    /// Mistakes of the program that the people have not heard of yet.
    faults: Vec<String>,
}

/// Seconds between two thoughts, by level.
pub const REACTION: [u32; 3] = [20, 8, 3];

impl Mind {
    /// `seed`: all its chance; `now` in seconds of the match.
    pub fn new(recipe: &Recipe, level: u8, seed: u64, now: u32) -> Mind {
        let program = Program::of(recipe);
        let memory = Memory { chance: seed | 1, begun: now, stage_since: now, rules: vec![(0, 0); program.rules.len()], ..Memory::default() };
        let failed = vec![Vec::new(); program.rules.len()];
        let every = REACTION[usize::from(level).clamp(1, REACTION.len()) - 1];
        let begun = (!recipe.script.is_empty()).then(|| Script::new(&recipe.script, level.clamp(1, 3), seed));
        let (script, broken) = match begun {
            Some(Err(text)) => (None, vec![Said { second: now, is_error: true, text }]),
            script => (script.and_then(Result::ok), Vec::new()),
        };
        let faults = broken.iter().map(|s: &Said| s.text.clone()).collect();
        let (log, aims, told) = (Vec::new(), Aims::default(), Vec::new());
        let mut mind = Mind { program, memory, every, temper: Temper::Usual, next: now, log, aims, told, failed, script, broken, faults };
        mind.log_stage(now);
        mind
    }

    /// Go on where another one of the same recipe stopped.
    pub fn remember(&mut self, bytes: &[u8]) {
        let Ok(m) = bincode::deserialize::<Memory>(bytes) else { return };
        if m.rules.len() == self.program.rules.len() && m.stage < self.program.stages.len().max(1) {
            self.memory = m;
        }
    }

    pub fn memory(&self) -> Vec<u8> {
        bincode::serialize(&self.memory).unwrap_or_default()
    }

    /// What its program keeps, for a savegame of any version.
    pub fn lasting(&self) -> Option<Lasting> {
        self.script.as_ref().and_then(Script::lasting)
    }

    /// Before the first thought. A program that has been changed since then begins without.
    pub fn recall(&mut self, lasting: &Lasting) {
        if let Some(script) = &mut self.script {
            script.recall(lasting, self.next);
        }
    }

    /// What its program has printed, and its mistakes, since somebody asked last.
    pub fn take_said(&mut self) -> Vec<Said> {
        let mut all = std::mem::take(&mut self.broken);
        all.extend(self.script.iter_mut().flat_map(Script::take_said));
        all
    }

    /// Its first mistakes, each once: enough to know that something is wrong with it.
    pub fn take_faults(&mut self) -> Vec<String> {
        let mut all = std::mem::take(&mut self.faults);
        all.extend(self.script.iter_mut().flat_map(Script::take_faults));
        all
    }

    /// What has happened since somebody asked last.
    pub fn take_log(&mut self) -> Vec<(u32, Event)> {
        std::mem::take(&mut self.log)
    }

    fn note(&mut self, now: u32, e: Event) {
        if self.log.len() < MOST_LOG {
            self.log.push((now, e));
        }
    }

    fn log_stage(&mut self, now: u32) {
        if let Some(at) = self.program.stages.get(self.memory.stage).map(|s| s.at) {
            self.note(now, Event::Stage(at));
        }
    }

    /// Position in the recipe's plan of the stage it is at.
    pub fn stage(&self) -> Option<usize> {
        self.program.stages.get(self.memory.stage).map(|s| s.at)
    }

    /// The number of that stage, for rules and programs.
    pub fn stage_key(&self) -> Option<u16> {
        self.program.stages.get(self.memory.stage).map(|s| s.key)
    }

    pub fn aims(&self) -> &Aims {
        &self.aims
    }

    /// For the debug view, one line each ([`wusel_match::ai::Brain::plans`]).
    pub fn plans(&self, now: u32) -> Vec<String> {
        const MOST: usize = 12;
        let mut lines = Vec::new();
        if let Some(at) = self.stage() {
            let since = now.saturating_sub(self.memory.stage_since);
            lines.push(format!("stage {} of {}, for {since} s", at + 1, self.program.stages.len()));
        }
        if !self.aims.wants.is_empty() {
            let more = if self.aims.wants.len() > MOST { " …" } else { "" };
            let wants: Vec<String> = self.aims.wants.iter().take(MOST).map(|(thing, n)| format!("{} {n}", thing.name)).collect();
            lines.push(format!("shall have: {}{more}", wants.join(", ")));
        }
        if !self.told.is_empty() {
            lines.push(format!("no place for: {}", self.told.join(", ")));
        }
        if let Some(n) = self.aims.soldiers {
            lines.push(format!("soldiers: up to {n}"));
        }
        if let Some(n) = self.aims.land {
            lines.push(format!("land: up to {n} % of that at the start"));
        }
        if self.aims.peace {
            lines.push("begins no attack".into());
        }
        let done: Vec<String> = self.memory.rules.iter().enumerate().filter(|(_, r)| r.1 > 0).map(|(i, r)| format!("{} ({}×)", i + 1, r.1)).collect();
        if !done.is_empty() {
            lines.push(format!("rules that have worked: {}", done.join(", ")));
        }
        let said = self.broken.iter().chain(self.script.iter().flat_map(|s| s.said()));
        let said: Vec<&Said> = said.collect();
        lines.extend(said.iter().skip(said.len().saturating_sub(5)).map(|s| format!("script, {} s: {}", s.second, s.text)));
        lines
    }

    /// A number from 0 to below 100.
    fn draw(&mut self) -> i64 {
        // xorshift64*
        let x = &mut self.memory.chance;
        *x ^= *x >> 12;
        *x ^= *x << 25;
        *x ^= *x >> 27;
        ((x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) % 100) as i64
    }

    /// Call it as often as you like with the second of the match; it thinks when it is time.
    /// Says whether it did.
    pub fn think(&mut self, now: u32, eyes: &mut dyn Eyes, hands: &mut dyn Hands) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now + self.every;
        self.tell_no_place(now, hands);
        self.go_on(now, eyes, hands);
        for i in 0..self.program.rules.len() {
            self.look_at_rule(i, now, eyes, hands);
        }
        // (it is out while it runs: what it does is done by the rest of the mind)
        let script = self.script.take().map(|mut s| {
            s.think(now, self, eyes, hands);
            s
        });
        self.aims = self.aims_now(now, eyes);
        if let Some(s) = &script {
            s.add_to(&mut self.aims);
        }
        self.script = script;
        hands.aim(&self.aims);
        true
    }

    /// Once for each building: the hands try again and again.
    fn tell_no_place(&mut self, now: u32, hands: &dyn Hands) {
        let stuck = |w: &&(&'static Thing, u16)| hands.has_no_place(w.0) && !self.told.contains(&w.0.name);
        let new: Vec<&'static str> = self.aims.wants.iter().filter(stuck).map(|w| w.0.name).collect();
        for name in new {
            self.told.push(name);
            self.note(now, Event::NoPlace(name));
        }
    }

    fn go_to(&mut self, stage: usize, now: u32) {
        self.memory.stage = stage;
        self.memory.stage_since = now;
        self.log_stage(now);
    }

    /// Is the current stage over?
    fn go_on(&mut self, now: u32, eyes: &mut dyn Eyes, hands: &dyn Hands) {
        let at = self.memory.stage;
        let Some(stage) = self.program.stages.get(at).filter(|_| at + 1 < self.program.stages.len()) else { return };
        let late = stage.minutes > 0 && now.saturating_sub(self.memory.stage_since) >= stage.minutes as u32 * 60;
        // (a stage that wants nothing lasts as long as it says)
        let has = |g: &Goal, eyes: &mut dyn Eyes| match g {
            Goal::Building(b, n) => hands.has_no_place(b) || eyes.answer(Ask::Buildings, Some(b)).is_none_or(|c| c >= i64::from(*n)),
            Goal::Soldiers(n) => eyes.answer(Ask::Soldiers, None).is_some_and(|c| c >= i64::from(*n)),
            Goal::Land(n) => eyes.answer(Ask::Land, None).is_some_and(|c| c >= i64::from(*n)),
        };
        if late || (stage.minutes == 0 || !stage.goals.is_empty()) && stage.goals.iter().all(|g| has(g, eyes)) {
            self.go_to(at + 1, now);
        }
    }

    fn holds(&mut self, t: &Test, now: u32, eyes: &mut dyn Eyes) -> bool {
        let thing = if let Object::Thing(t) = t.of { Some(t) } else { None };
        let value = match t.ask {
            Ask::Time => Some(i64::from(now / 60)),
            Ask::StageTime => Some(i64::from(now.saturating_sub(self.memory.stage_since) / 60)),
            Ask::Stage => {
                let here = self.stage_key();
                Some(i64::from(matches!(t.of, Object::Stage(k) if k.is_some() && k == here)))
            }
            // "at least 30" is thirty times in a hundred, whatever word stands there
            Ask::Chance => return self.draw() < t.than,
            _ => eyes.answer(t.ask, thing),
        };
        let Some(v) = value else { return false };
        match t.is {
            Is::Min => v >= t.than,
            Is::Below => v < t.than,
            Is::Yes => v != 0,
            Is::No => v == 0,
        }
    }

    fn look_at_rule(&mut self, i: usize, now: u32, eyes: &mut dyn Eyes, hands: &mut dyn Hands) {
        let (from, times) = self.memory.rules[i];
        let rule = &self.program.rules[i];
        if now < from || rule.times > 0 && i64::from(times) >= rule.times {
            return;
        }
        let (at, pause, when, then) = (rule.at, rule.pause, rule.when.clone(), rule.then.clone());
        if !when.iter().all(|t| self.holds(t, now, eyes)) {
            return;
        }
        let mut done = false;
        let mut failed = Vec::new();
        for wish in &then {
            match self.carry_out(wish, now, eyes, hands) {
                Ok(()) => done = true,
                Err(why) => failed.push((wish.act, why)),
            }
        }
        // the same trouble as last time is no news
        if failed != self.failed[i] {
            failed.iter().for_each(|&(act, why)| self.note(now, Event::Not(at, act, why)));
            self.failed[i] = failed;
        }
        if done {
            self.note(now, Event::Rule(at));
            self.memory.rules[i] = (now + pause, times.saturating_add(1));
        } else {
            self.memory.rules[i].0 = now + AGAIN_SECONDS;
        }
    }

    pub(crate) fn carry_out(&mut self, wish: &Wish, now: u32, eyes: &mut dyn Eyes, hands: &mut dyn Hands) -> Result<(), Why> {
        let until = now + wish.minutes.max(0) as u32 * 60;
        match (wish.act, wish.of) {
            (Act::Peace, _) => self.memory.peace_until = until,
            (Act::Attack, _) if self.temper == Temper::Peaceful => return Err(Why::Peaceful),
            (Act::Mood, Object::Trait(t)) => {
                // the same again is no more, only longer
                self.memory.moods.retain(|m| m.2 > now && (m.0, m.1) != (t as u8, wish.n as i32));
                self.memory.moods.push((t as u8, wish.n as i32, until));
            }
            (Act::Stage, Object::Stage(key)) => {
                let to = match key {
                    Some(k) => self.program.stages.iter().position(|s| s.key == k),
                    None => Some(self.memory.stage + 1).filter(|s| *s < self.program.stages.len()),
                };
                match to {
                    Some(s) if s == self.memory.stage => return Err(Why::Already),
                    Some(s) => self.go_to(s, now),
                    None => return Err(Why::Nothing),
                }
            }
            (Act::Build, Object::Thing(b)) => {
                let has = eyes.answer(Ask::Buildings, Some(b)).ok_or(Why::NotHere)?;
                if hands.has_no_place(b) {
                    return Err(Why::NoPlace);
                }
                let number = words::BUILDINGS.iter().position(|x| x == b).unwrap_or_default() as u8;
                let count = (has + wish.n).clamp(0, 200) as u16;
                self.memory.more.retain(|m| m.0 != number);
                self.memory.more.push((number, count, now + MORE_SECONDS));
            }
            _ => return hands.act(wish),
        }
        Ok(())
    }

    fn aims_now(&mut self, now: u32, eyes: &mut dyn Eyes) -> Aims {
        let peace = self.temper == Temper::Peaceful || now < self.memory.peace_until;
        let mut aims = Aims { character: self.program.character, peace, ..Aims::default() };
        let stages = &self.program.stages[..(self.memory.stage + 1).min(self.program.stages.len())];
        for (t, v) in stages.last().iter().flat_map(|s| &s.character) {
            aims.character[*t as usize] = *v;
        }
        self.memory.moods.retain(|m| m.2 > now);
        for (t, by, _) in &self.memory.moods {
            if let Some(v) = aims.character.get_mut(usize::from(*t)) {
                *v += by;
            }
        }
        if self.temper == Temper::Aggressive {
            aims.character[Trait::Attack as usize] += 25;
            aims.character[Trait::Patience as usize] -= 25;
        }
        aims.character.iter_mut().for_each(|v| *v = (*v).clamp(0, 100));

        // what rules asked for, until it is there; then the stage and those before it
        self.memory.more.retain(|m| {
            let building = words::BUILDINGS.get(usize::from(m.0));
            m.2 > now && building.is_some_and(|b| eyes.answer(Ask::Buildings, Some(b)).is_some_and(|c| c < i64::from(m.1)))
        });
        let more = self.memory.more.iter().filter_map(|m| Some((words::BUILDINGS.get(usize::from(m.0))?, m.1)));
        let mut wants: Vec<(&'static Thing, u16)> = more.collect();
        for goal in stages.iter().rev().flat_map(|s| &s.goals) {
            match goal {
                Goal::Building(b, n) => match wants.iter_mut().find(|w| w.0 == *b) {
                    Some(w) => w.1 = w.1.max(*n),
                    None => wants.push((*b, *n)),
                },
                Goal::Soldiers(_) | Goal::Land(_) => {}
            }
        }
        aims.wants = wants;
        // these say when it is enough: later stages want more, or say so themselves
        for goal in stages.last().iter().flat_map(|s| &s.goals) {
            match goal {
                Goal::Building(..) => {}
                Goal::Soldiers(n) => aims.soldiers = Some(*n),
                Goal::Land(n) => aims.land = Some(*n),
            }
        }
        aims
    }
}

/// A condition as text: "Own soldiers: at least 40".
pub fn condition_text(c: &crate::recipe::Condition, recipe: &Recipe, language: &str) -> String {
    let Some(ask) = Ask::named(&c.ask) else { return c.ask.clone() };
    let w = ask.words();
    let of = object_text(w.of, &c.of, recipe, language);
    let head = if of.is_empty() { words::say(&w.text, language).to_owned() } else { format!("{} ({of})", words::say(&w.text, language)) };
    let is = Is::named(&c.is).map_or("", |i| words::say(&crate::recipe::IS[i as usize].2, language));
    match w.unit {
        Unit::YesNo => format!("{head}: {is}"),
        _ if ask == Ask::Chance => format!("{head}: {}", number_text(c.than, w.unit, language)),
        _ => format!("{head}: {is} {}", number_text(c.than, w.unit, language)),
    }
}

/// An action as text: "Attack (the weakest enemy): 60 %".
pub fn deed_text(d: &crate::recipe::Deed, recipe: &Recipe, language: &str) -> String {
    let Some(act) = Act::named(&d.act) else { return d.act.clone() };
    let w = act.words();
    let of = object_text(w.of, &d.of, recipe, language);
    let head = if of.is_empty() { words::say(&w.text, language).to_owned() } else { format!("{} ({of})", words::say(&w.text, language)) };
    let plus = if d.n > 0 && matches!(act, Act::Build | Act::Mood | Act::Expand) { "+" } else { "" };
    let n = w.n.as_ref().map(|n| format!("{plus}{}", number_text(d.n, n.unit, language)));
    let minutes = w.minutes.as_ref().map(|m| number_text(d.minutes, m.unit, language));
    let numbers: Vec<String> = n.into_iter().chain(minutes).collect();
    if numbers.is_empty() { head } else { format!("{head}: {}", numbers.join(", ")) }
}

pub fn number_text(n: i64, unit: Unit, language: &str) -> String {
    match unit.sign(language) {
        "" => n.to_string(),
        sign => format!("{n}\u{a0}{sign}"),
    }
}

/// What a question or action is about, in words.
pub fn object_text(of: Of, name: &str, recipe: &Recipe, language: &str) -> String {
    match of {
        Of::Nothing => String::new(),
        Of::Building => words::building_named(name).map_or(name, |t| words::say(&t.text, language)).into(),
        Of::Good | Of::Ground => words::good_named(name).map_or(name, |t| words::say(&t.text, language)).into(),
        Of::Enemy => Whom::named(name).map_or(name, |w| w.text(language)).into(),
        Of::Trait => Trait::named(name).map_or(name, |t| words::say(&t.words().text, language)).into(),
        Of::Stage if name.is_empty() => words::say(&["the next one", "die nächste", "la siguiente", "la suivante", "следующий", "下一个", "następny"], language).into(),
        Of::Stage => match recipe.plan.iter().position(|s| s.key.to_string() == name) {
            Some(i) => stage_text(recipe, i, language),
            None => name.into(),
        },
    }
}

/// The name of a stage, or its place in the plan.
pub fn stage_text(recipe: &Recipe, at: usize, language: &str) -> String {
    let name = recipe.plan.get(at).map_or("", |s| s.name.as_str());
    if name.is_empty() { format!("{} {}", words::say(&["Stage", "Phase", "Fase", "Phase", "Этап", "阶段", "Etap"], language), at + 1) } else { name.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    /// A match that is what a test says.
    #[derive(Default)]
    struct World {
        answers: BTreeMap<(&'static str, &'static str), i64>,
        no_place: Vec<&'static str>,
        aims: Aims,
        done: Vec<Wish>,
        fails: Option<Why>,
    }

    struct Look<'a>(&'a BTreeMap<(&'static str, &'static str), i64>);

    impl Eyes for Look<'_> {
        fn answer(&mut self, ask: Ask, of: Option<&'static Thing>) -> Option<i64> {
            self.0.get(&(ask.words().name, of.map_or("", |t| t.name))).copied()
        }
    }

    struct Do<'a>(&'a mut Aims, &'a mut Vec<Wish>, &'a [&'static str], Option<Why>);

    impl Hands for Do<'_> {
        fn aim(&mut self, aims: &Aims) {
            *self.0 = aims.clone();
        }
        fn act(&mut self, wish: &Wish) -> Result<(), Why> {
            self.1.push(*wish);
            self.3.map_or(Ok(()), Err)
        }
        fn has_no_place(&self, building: &'static Thing) -> bool {
            self.2.contains(&building.name)
        }
    }

    impl World {
        fn set(&mut self, ask: &'static str, of: &'static str, v: i64) {
            self.answers.insert((ask, of), v);
        }
        /// Every second from `from` to before `to`.
        fn run(&mut self, mind: &mut Mind, from: u32, to: u32) {
            for t in from..to {
                mind.think(t, &mut Look(&self.answers), &mut Do(&mut self.aims, &mut self.done, &self.no_place, self.fails));
            }
        }
        fn want(&self, name: &str) -> Option<u16> {
            self.aims.wants.iter().find(|w| w.0.name == name).map(|w| w.1)
        }
    }

    fn mind(recipe: serde_json::Value) -> Mind {
        Mind::new(&Recipe::from_value(recipe).unwrap().0, 3, 7, 0)
    }

    #[test]
    fn the_plan_goes_on() {
        let mut m = mind(json!({
            "character": { "attack": 80 },
            "plan": [
                { "key": 1, "want": [{ "what": "woodcutter", "count": 2 }, { "what": "gold-mine", "count": 1 }, { "what": "moon", "count": 1 }] },
                { "key": 9, "on": false, "want": [{ "what": "castle", "count": 9 }] },
                { "key": 2, "minutes": 2, "character": { "attack": 0 }, "want": [{ "what": "woodcutter", "count": 1 }, { "what": "sawmill", "count": 1 }, { "what": "soldiers", "count": 30 }] },
                { "key": 3, "minutes": 1, "want": [{ "what": "land", "count": 300 }] }
            ]
        }));
        let mut w = World::default();
        for b in ["woodcutter", "gold-mine", "sawmill", "castle"] {
            w.set("buildings", b, 0);
        }
        w.run(&mut m, 0, 100);
        assert_eq!((m.stage(), w.want("woodcutter"), w.aims.of(Trait::Attack), w.aims.of(Trait::Risk)), (Some(0), Some(2), 80, 50));
        w.set("buildings", "woodcutter", 2);
        w.run(&mut m, 100, 110);
        assert_eq!(m.stage(), Some(0), "there is no gold mine");
        w.no_place = vec!["gold-mine"];
        w.run(&mut m, 110, 120);
        assert_eq!(m.stage(), Some(2), "it does not wait for what has no place");
        assert_eq!((w.aims.of(Trait::Attack), w.aims.soldiers, w.aims.land), (0, Some(30), None));
        // the new wishes first, the old ones stay
        assert_eq!(w.aims.wants.iter().map(|x| (x.0.name, x.1)).collect::<Vec<_>>(), [("woodcutter", 2), ("sawmill", 1), ("gold-mine", 1)]);
        w.run(&mut m, 120, 225);
        assert_eq!(m.stage(), Some(2));
        w.run(&mut m, 225, 245);
        assert_eq!((m.stage(), w.aims.soldiers, w.aims.land), (Some(3), None, Some(300)), "its time is up");
        w.run(&mut m, 245, 900);
        assert_eq!(m.stage(), Some(3), "the last one never ends");
        let log: Vec<Event> = m.take_log().into_iter().map(|e| e.1).collect();
        assert_eq!(log, [Event::Stage(0), Event::NoPlace("gold-mine"), Event::Stage(2), Event::Stage(3)]);
    }

    #[test]
    fn rules_wait_and_count() {
        let mut m = mind(json!({ "rules": [
            { "when": [{ "ask": "soldiers", "is": "min", "than": 10 }, { "ask": "attacking", "is": "no" }], "then": [{ "do": "attack", "of": "weakest", "n": 50 }], "pause": 2 },
            { "when": [{ "ask": "stock", "of": "board", "is": "below", "than": 5 }], "then": [{ "do": "build", "of": "sawmill", "n": 2 }], "pause": 1, "times": 1 },
            { "when": [{ "ask": "mana", "is": "below", "than": 5 }], "then": [{ "do": "expand", "n": 1 }] },
            { "on": false, "when": [], "then": [{ "do": "expand", "n": 1 }] },
            { "when": [{ "ask": "weather", "is": "min" }], "then": [{ "do": "expand", "n": 1 }] }
        ] }));
        let mut w = World::default();
        w.set("soldiers", "", 9);
        w.set("attacking", "", 0);
        w.run(&mut m, 0, 60);
        assert!(w.done.is_empty(), "nobody knows its mana, one rule is off, one asks what nobody knows");
        w.set("soldiers", "", 10);
        w.run(&mut m, 60, 60 + 360);
        assert_eq!(w.done.len(), 3, "once, and again after two minutes and four");
        assert_eq!(w.done[0], Wish { act: Act::Attack, of: Object::Enemy(Whom::Weakest), n: 50, minutes: 0 });
        w.fails = Some(Why::NoSoldiers);
        w.done.clear();
        w.run(&mut m, 420, 520);
        assert!((3..=4).contains(&w.done.len()), "it tries again soon if nothing came of it: {}", w.done.len());
        assert!(m.take_log().contains(&(420, Event::Not(0, Act::Attack, Why::NoSoldiers))));

        w.set("soldiers", "", 0);
        w.set("stock", "board", 0);
        w.set("buildings", "sawmill", 1);
        w.run(&mut m, 520, 530);
        assert_eq!(w.want("sawmill"), Some(3), "two more than it has");
        w.set("buildings", "sawmill", 3);
        w.run(&mut m, 530, 700);
        assert_eq!(w.want("sawmill"), None, "it has them, and the rule had its one time");
    }

    #[test]
    fn moods_peace_and_stages_by_rule() {
        let mut m = mind(json!({
            "character": { "risk": 90 },
            "plan": [{ "key": 5, "minutes": 60 }, { "key": 6, "minutes": 60 }],
            "rules": [
                { "when": [{ "ask": "time", "is": "min", "than": 1 }], "then": [{ "do": "mood", "of": "risk", "n": 30, "minutes": 2 }, { "do": "mood", "of": "attack", "n": -20, "minutes": 1 }, { "do": "peace", "minutes": 3 }], "times": 1 },
                { "when": [{ "ask": "time", "is": "min", "than": 5 }, { "ask": "stage", "of": "5", "is": "yes" }], "then": [{ "do": "stage" }] },
                { "when": [{ "ask": "stage-time", "is": "min", "than": 2 }, { "ask": "stage", "of": "6", "is": "yes" }], "then": [{ "do": "stage", "of": "5" }], "times": 1 }
            ]
        }));
        let mut w = World::default();
        w.run(&mut m, 0, 64);
        assert_eq!((w.aims.of(Trait::Risk), w.aims.of(Trait::Attack), w.aims.peace), (100, 30, true));
        w.run(&mut m, 64, 130);
        assert_eq!((w.aims.of(Trait::Risk), w.aims.of(Trait::Attack), w.aims.peace), (100, 50, true));
        w.run(&mut m, 130, 250);
        assert_eq!((w.aims.of(Trait::Risk), w.aims.peace, m.stage()), (90, false, Some(0)));
        w.run(&mut m, 250, 310);
        assert_eq!(m.stage(), Some(1));
        w.run(&mut m, 310, 422);
        assert_eq!(m.stage(), Some(0));
    }

    /// The same seed, the same choices; a savegame goes on where it was.
    #[test]
    fn chance_repeats_itself() {
        let recipe = json!({ "rules": [{ "when": [{ "ask": "chance", "than": 30 }], "then": [{ "do": "expand", "n": 1 }], "pause": 0 }] });
        let play = |seed: u64| {
            let mut m = Mind::new(&Recipe::from_value(recipe.clone()).unwrap().0, 3, seed, 0);
            let mut w = World::default();
            let mut when = Vec::new();
            for t in 0..3000 {
                let before = w.done.len();
                w.run(&mut m, t, t + 1);
                if w.done.len() > before {
                    when.push(t);
                }
                if t == 1500 {
                    let memory = m.memory();
                    m = Mind::new(&Recipe::from_value(recipe.clone()).unwrap().0, 3, 99, t);
                    m.next = t + 3;
                    m.remember(&memory);
                }
            }
            when
        };
        let a = play(1);
        assert!(a == play(1) && a != play(2));
        assert!((220..380).contains(&a.len()), "about 30 of 100: {} of 1000", a.len());
        let mut m = mind(recipe);
        let before = m.memory();
        for bad in [&[][..], &[1, 2, 3], &before[..before.len() - 1]] {
            m.remember(bad);
            assert_eq!(m.memory(), before);
        }
    }

    #[test]
    fn everything_can_be_read() {
        let (r, _) = Recipe::from_value(json!({
            "plan": [{ "key": 3, "name": "War" }, { "key": 4 }],
            "rules": [{ "when": [{ "ask": "stock", "of": "board", "is": "below", "than": 20 }, { "ask": "attacking", "is": "no" }, { "ask": "chance", "than": 30 }],
                        "then": [{ "do": "attack", "of": "weakest", "n": 60 }, { "do": "mood", "of": "attack", "n": 20, "minutes": 5 }, { "do": "stage", "of": "4" }, { "do": "stage", "of": "3" }] }]
        }))
        .unwrap();
        let when: Vec<_> = r.rules[0].when.iter().map(|c| condition_text(c, &r, "en")).collect();
        assert_eq!(when, ["Goods in stock (Boards): less than 20", "Its own attack is under way: no", "By chance: 30\u{a0}%"]);
        let then: Vec<_> = r.rules[0].then.iter().map(|d| deed_text(d, &r, "de")).collect();
        assert_eq!(then, ["Angreifen (den schwächsten Gegner): 60\u{a0}%", "Charakter ändern (Angriff): +20, 5\u{a0}min", "Zu einer Phase gehen (Phase 2)", "Zu einer Phase gehen (War)"]);
    }
}

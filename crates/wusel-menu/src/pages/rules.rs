// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules of a match as one word: like which preset they are, what is different, and which others there are
//! to choose from. Only what is agreed for a match counts here. Menus, looks and handling belong to whoever sits
//! at the screen: no choice on the page of a match changes them, and they change nothing about its rules.

use super::{List, free::{Peace, is_of_peace}, options::is_trial};
use crate::{
    menu::Menu,
    words::plain,
    world::*,
};
use std::collections::{BTreeMap, BTreeSet};
use wusel_input::action::Action;
use wusel_match::{
    AllChanges, GameId,
    setup::{RulesName, Setup},
};
use wusel_options::{
    BESIDE, BUILTIN, RECOMMENDED,
    balances::{self, Balance},
    clean_name, is_built_in, tribes, working,
};
use wusel_stats::Changes;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::Ui,
};

/// Lines of a story: nobody reads more.
const LINES: usize = 150;

/// What a preset proposes for a match without being a rule of it.
const PROPOSED: [&str; 2] = ["usual_goods", "random_peace"];

/// The row for rules that are like no preset.
pub(super) const OWN: &str = "own-rules";

/// Whose rules the matches here have.
#[derive(Default)]
pub struct Profile {
    /// The preset that was chosen on the page of a match. `None`: the one that counts everywhere.
    pub like: Option<String>,
    /// What somebody has changed, while they look at others.
    own: Option<Own>,
    /// What the preset said when the match took it over.
    said: Said,
}

/// The rules of a preset: its options and changed numbers.
#[derive(Clone, Debug, Default, PartialEq)]
struct Said {
    options: Vec<(String, i32)>,
    numbers: BTreeMap<String, Changes>,
}

struct Own {
    like: Option<String>,
    options: Vec<(String, i32)>,
    changes: AllChanges,
    peace: Peace,
}

/// One of the few that arrows go through.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rules {
    /// The preset with this number.
    Like(usize),
    Own,
}

/// What people read about the rules of a match.
pub(crate) struct Told {
    /// The preset they are like, or were made from.
    pub like: String,
    /// Something is different.
    pub own: bool,
    /// What, line by line; empty if nobody here knows.
    pub lines: Vec<String>,
}

impl Profile {
    pub(super) fn renamed(&mut self, old: &str, new: &str) {
        self.like.iter_mut().filter(|id| *id == old).for_each(|id| *id = new.into());
    }
}

/// Some options are others, and the rest stays.
fn put(all: &mut Vec<(String, i32)>, new: Vec<(String, i32)>) {
    for (key, v) in new {
        match all.iter_mut().find(|x| x.0 == key) {
            Some(x) => x.1 = v,
            None => all.push((key, v)),
        }
    }
}

/// The numbers of all games that can be played on this map.
fn give_numbers(s: &mut Setup, numbers: &BTreeMap<String, Changes>, but: &[GameId]) {
    for g in playable(s).into_iter().filter(|g| !but.contains(g)) {
        s.set_changes(g, numbers.get(tag(g)).cloned().unwrap_or_default());
    }
}

pub(crate) fn playable(s: &Setup) -> Vec<GameId> {
    let all: BTreeSet<GameId> = s.map.game.rules().iter().flat_map(|g| g.guests()).copied().collect();
    all.into_iter().collect()
}

impl Menu {
    // ---- whose rules ----

    fn rules_index(&self) -> usize {
        self.at.free.rules.like.as_ref().and_then(|id| self.preset_at(id)).unwrap_or(self.world.preset)
    }

    /// The preset whose rules matches have here.
    pub(crate) fn rules_preset(&self) -> Option<&Preset> {
        self.world.presets.get(self.rules_index())
    }

    fn said_by(&self, p: &Preset) -> Said {
        let options = self.world.options.iter().filter(|o| o.rule && o.presets.is_some());
        let game = self.game_of_match();
        Said {
            options: options.map(|o| (o.key.clone(), self.usual_rule(p, o, game))).collect(),
            numbers: p.numbers.iter().filter(|n| !n.1.is_empty()).map(|(g, c)| (g.clone(), c.clone())).collect(),
        }
    }

    /// Whether both mean the same for a match, whatever else is in them.
    pub(crate) fn same_rules(&self, a: &Preset, b: &Preset) -> bool {
        let mut proposed = self.world.options.iter().filter(|o| PROPOSED.contains(&o.key.as_str()));
        proposed.all(|o| a.value(o) == b.value(o)) && self.said_by(a) == self.said_by(b)
    }

    /// Matches have the rules of this preset. (If those of the settings are the same, they count, and go on to.)
    pub(crate) fn rules_like_those_of(&mut self, id: &str) {
        let chosen = self.preset_at(id).map(|n| &self.world.presets[n]);
        let apart = chosen.zip(self.world.presets.get(self.world.preset)).is_some_and(|(p, usual)| !self.same_rules(p, usual));
        self.at.free.rules.like = apart.then(|| id.into());
        self.rules_are_taken_over();
    }

    /// The match that stands there has them, or has gone its own way since.
    pub(crate) fn rules_are_taken_over(&mut self) {
        self.at.free.rules.said = self.rules_preset().map(|p| self.said_by(p)).unwrap_or_default();
    }

    /// Everything anew, from the preset.
    pub(crate) fn forget_rules(&mut self) {
        (self.at.free.rules.like, self.at.free.rules.own) = (None, None);
    }

    /// The options everybody shares and the changed numbers, from the preset for matches.
    pub(crate) fn set_rules(&mut self) {
        self.set_rules_but(Vec::new());
    }

    /// `beside`: what somebody has chosen beside the rules stays with others.
    fn set_rules_but(&mut self, beside: Vec<(String, i32)>) {
        self.rules_are_taken_over();
        let mut said = self.at.free.rules.said.clone();
        if said.options.is_empty() {
            return;
        }
        let peace = beside.iter().any(|v| v.0 == "peace_time");
        self.at.free.peace = if peace { Peace::Chosen } else { Peace::Usual };
        put(&mut said.options, beside);
        self.change(|s| {
            // (a replay has the rules it was played with)
            if s.show.is_some() {
                return;
            }
            s.set_options(said.options);
            s.starts_as_optioned();
            s.repeat_as_optioned();
            if !s.campaign {
                give_numbers(s, &said.numbers, &[]);
            }
        });
    }

    /// The numbers of games that nobody could play before on another map.
    pub(crate) fn give_other_numbers(&mut self, before: &[GameId]) {
        let numbers = self.at.free.rules.said.numbers.clone();
        self.change(|s| {
            if !s.campaign && s.show.is_none() {
                give_numbers(s, &numbers, before);
            }
        });
    }

    /// The preset of the settings is another one (`whole`), or something in one has changed. A match takes over
    /// what that means for its rules, and a menu or a look means nothing for them.
    pub(crate) fn settings_moved(&mut self, whole: bool) {
        let gone = self.at.free.rules.like.as_ref().is_some_and(|id| self.preset_at(id).is_none());
        if whole || gone {
            self.at.free.rules.like = None;
        }
        let before = std::mem::take(&mut self.at.free.rules.said);
        self.rules_are_taken_over();
        let now = self.at.free.rules.said.clone();
        if before == now {
            // (what is proposed for a match is no rule, but may be another one now)
            return self.change(|_| {});
        }
        if whole || before.options.is_empty() {
            return self.set_rules();
        }
        // only what is new: what was chosen for the match stays
        let new: Vec<(String, i32)> = now.options.into_iter().filter(|v| !before.options.contains(v)).collect();
        let has = |word: &str| new.iter().any(|v| v.0.starts_with(word));
        let (starts, repeat) = (has("start_"), has("repeat_map"));
        if has("peace_time") {
            self.at.free.peace = Peace::Usual;
        }
        let numbers = (before.numbers != now.numbers).then_some(now.numbers);
        self.change(|s| {
            if s.show.is_some() {
                return;
            }
            let mut all = std::mem::take(&mut s.options);
            put(&mut all, new);
            s.set_options(all);
            if starts {
                s.starts_as_optioned();
            }
            if repeat {
                s.repeat_as_optioned();
            }
            if let Some(n) = numbers.filter(|_| !s.campaign) {
                give_numbers(s, &n, &[]);
            }
        });
    }

    // ---- what they are called ----

    /// Whether this says what the rules of a match are like. What is seen on its own beside them does not, nor
    /// what makes no difference there.
    fn is_judged(&self, s: &Setup, o: &Opt) -> bool {
        o.rule
            && o.presets.is_some()
            && !BESIDE.contains(&o.key.as_str())
            && self.fits_game(o, tag(s.rules()))
            && (o.key != "goal_time" || s.has_timed_goal())
            && (o.key != "mountain_stone" || s.map.game != s.rules())
    }

    /// The value of an option in a match, as far as it counts there.
    fn rule_in(s: &Setup, o: &Opt) -> Option<i32> {
        s.options.iter().find(|v| v.0 == o.key).map(|v| o.in_game(v.1, tag(s.rules())))
    }

    /// The options in which a match is not like this preset.
    fn other_rules(&self, s: &Setup, p: &Preset) -> Vec<&Opt> {
        let game = tag(s.rules());
        // (what is still being tried out is not there unless somebody asks for it)
        let differs = |o: &&Opt| Self::rule_in(s, o).is_some_and(|v| v != o.in_game(p.value(o), game) && !(v == 0 && is_trial(o)));
        self.world.options.iter().filter(|o| self.is_judged(s, o)).filter(differs).collect()
    }

    /// The same for numbers, in words; `back`: from the match to the preset.
    fn other_numbers(&self, s: &Setup, p: &Preset, back: bool) -> Vec<String> {
        let none = Changes::default();
        let of = |g: &GameId| {
            let (here, there) = (s.changes_for(*g).unwrap_or(&none), p.numbers.get(tag(*g)).unwrap_or(&none));
            let (here, there) = if back { (there, here) } else { (here, there) };
            self.number_differences(tag(*g), here, there, LINES)
        };
        s.games().iter().flat_map(of).collect()
    }

    /// Whether this value is not as in the preset that the rules of this match are compared with.
    pub(crate) fn is_other_rule(&self, s: &Setup, o: &Opt, value: i32) -> bool {
        if o.key == tribes::KEY {
            return tribes::allowed(&s.options) != tribes::OWN;
        }
        let usual = self.compared_with(&s.called).unwrap_or(Preset { base: RECOMMENDED, ..Preset::default() });
        let (game, usual) = (tag(s.rules()), if self.world.host() { self.usual_rule(&usual, o, Some(s.rules())) } else { usual.value(o) });
        let proposed = o.key == "peace_time" && self.proposes_peace();
        o.in_game(value, game) != o.in_game(usual, game) && !proposed && !(value == 0 && is_trial(o))
    }

    fn has_rules_of(&self, s: &Setup, p: &Preset) -> bool {
        self.other_rules(s, p).is_empty() && self.other_numbers(s, p, false).is_empty()
    }

    /// Line by line; `back`: what choosing this preset would change.
    fn differences_of_rules(&self, s: &Setup, p: &Preset, back: bool) -> Vec<String> {
        let line = |o: &Opt| {
            let (here, there) = (self.value_name(o, Self::rule_in(s, o).unwrap_or(0)), self.value_name(o, o.in_game(p.value(o), tag(s.rules()))));
            let (from, to) = if back { (here, there) } else { (there, here) };
            Menu::difference(&self.option_name(o), from.trim(), to.trim())
        };
        self.other_rules(s, p).into_iter().map(line).chain(self.other_numbers(s, p, back)).collect()
    }

    /// For whoever only reads the rules of a match: what is not as usual and has no line of its own on the page of all rules,
    /// with the numbers of buildings and soldiers.
    pub(super) fn rules_without_line(&self, s: &Setup, groups: &[(String, Vec<Entry>)]) -> Vec<Entry> {
        let Some(usual) = self.compared_with(&s.called).filter(|_| !s.campaign) else { return Vec::new() };
        // (these stand beside the players)
        let has = |o: &Opt| {
            let id = self.id(&format!("opt:{}", o.key));
            ["goal", "goal_time"].contains(&o.key.as_str()) || is_of_peace(&o.key) || groups.iter().flat_map(|g| &g.1).any(|e| e.id == id)
        };
        let line = |o: &Opt| {
            let value = Self::rule_in(s, o).unwrap_or(0);
            let says = Value::Press(self.value_name(o, value).trim().into());
            Entry { off: true, changed: true, ..Entry::new(self.id(&format!("opt:{}", o.key)), &self.option_name(o), &self.option_help(o, value), says) }
        };
        // ("Swordsman, strength: 10 → *12*")
        let number = |(n, says): (usize, String)| {
            let (name, value) = says.rsplit_once(": ").unwrap_or((says.as_str(), ""));
            Entry { off: true, changed: true, ..Entry::new(self.id(&format!("number:{n}")), name, "", Value::Press(value.replace('*', "").into())) }
        };
        let others = self.other_rules(s, &usual).into_iter().filter(|o| !has(o)).map(line);
        others.chain(self.other_numbers(s, &usual, false).into_iter().enumerate().map(number)).collect()
    }

    /// One of the player's own with a name, not only a changed version of a built-in one.
    fn is_named(p: &Preset) -> bool {
        !p.built_in && working(&p.id).is_none()
    }

    /// Whether it says anything about rules that the built-in one does not, from which it was made.
    fn has_own_rules(&self, p: &Preset) -> bool {
        // (somebody's own with a balance is their choice, too)
        let base = if Self::is_named(p) { Preset { base: p.base, ..Preset::default() } } else { Self::root_of(p) };
        let of = |g: &str, p: &Preset| p.numbers.get(g).cloned().unwrap_or_default();
        p.numbers.keys().any(|g| of(g, p) != of(g, &base)) || self.world.options.iter().any(|o| o.rule && o.presets.is_some() && p.value(o) != base.value(o))
    }

    /// For the others, who read it in their language.
    fn called(&self, s: &Setup) -> RulesName {
        let Some(p) = self.rules_preset().filter(|_| !s.campaign) else { return RulesName::default() };
        let named = Self::is_named(p) && self.has_own_rules(p);
        let own = |changed: bool| RulesName { name: p.name.clone(), changed, ..RulesName::default() };
        if named && self.has_rules_of(s, p) {
            return own(false);
        }
        let base = p.base.min(RECOMMENDED);
        // (it is about The Settlers IV, and with everything else as recommended)
        let balance = balances::chosen(&p.numbers).filter(|_| base == RECOMMENDED && playable(s).contains(&GameId::S4));
        // (of a balance it says the version: the newest one may be another where they are)
        let name = |id: &str| balances::of(id).map_or(String::new(), |(b, _)| self.balance_name(b, false));
        let root = balance.map_or_else(|| BUILTIN[base].to_string(), Balance::id);
        let others = BUILTIN.into_iter().rev().map(String::from);
        let like = |id: &String| Self::built_in(id).is_some_and(|p| self.has_rules_of(s, &p));
        match std::iter::once(root.clone()).chain(others).find(like) {
            Some(id) => RulesName { name: name(&id), id, changed: false },
            None if named => own(true),
            None => RulesName { name: name(&root), id: root, changed: true },
        }
    }

    pub(super) fn name_rules(&mut self) {
        let Some(called) = self.world.setup.as_ref().map(|s| self.called(s)) else { return };
        self.world.setup.iter_mut().for_each(|s| s.called = called.clone());
    }

    /// The rules of a built-in preset, as this release knows it.
    fn built_in(id: &str) -> Option<Preset> {
        if let Some(base) = BUILTIN.iter().position(|b| *b == id) {
            return Some(Preset { base, ..Preset::default() });
        }
        balances::preset(id).map(|p| Preset { base: RECOMMENDED, numbers: p.all_numbers().clone(), ..Preset::default() })
    }

    /// The name of the built-in preset they are like, or were made from.
    fn base_of(c: &RulesName) -> Option<&str> {
        Some(working(&c.id).unwrap_or(&c.id)).filter(|id| is_built_in(id))
    }

    /// Where it is in the list. A balance may be there twice: as the newest one, and as that version for ever.
    fn rules_at(&self, id: &str) -> Option<usize> {
        let Some((b, _)) = balances::of(id) else { return self.preset_at(id) };
        let same = |p: &Preset| p.built_in && balances::of(&p.id).is_some_and(|(x, _)| x.number == b.number);
        let used = self.rules_index();
        if self.world.presets.get(used).is_some_and(same) { Some(used) } else { self.world.presets.iter().position(same) }
    }

    /// The preset that the rules of a match are compared with: Wusel if nobody here has the one that
    /// they were made from.
    pub(crate) fn compared_with(&self, c: &RulesName) -> Option<Preset> {
        let own = || self.rules_preset().filter(|p| self.world.host() && !c.name.is_empty() && p.name == c.name).cloned();
        Self::base_of(c).and_then(Self::built_in).or_else(own)
    }

    /// What these rules are like; `None`: a release that does not say it.
    fn like_what(&self, c: &RulesName) -> Option<String> {
        let Some(id) = Self::base_of(c) else { return Some(self.own_name(&clean_name(&c.name))).filter(|n| !n.is_empty()) };
        Some(balances::of(id).map_or_else(|| self.built_in_name(id), |(b, _)| self.balance_name(b, !balances::is_newest(b))))
    }

    pub(crate) fn rules_told(&self, s: &Setup) -> Option<Told> {
        let c = &s.called;
        let like = self.like_what(c)?;
        let own = c.changed || working(&c.id).is_some();
        let with = self.compared_with(c).filter(|_| own);
        let lines = with.as_ref().map(|p| self.differences_of_rules(s, p, false)).unwrap_or_default();
        // (older releases also say so about a preset with another look)
        Some(Told { like, own: own && (with.is_none() || !lines.is_empty()), lines })
    }

    /// In one line, for a match that is not arranged now: "Wusel", "Own rules (based on Wusel)".
    pub(crate) fn rules_name(&self, c: &RulesName) -> Option<String> {
        let like = self.like_what(c)?;
        if !c.changed && working(&c.id).is_none() {
            return Some(like);
        }
        Some(format!("{} ({})", self.t("rules-own"), self.tw("rules-based", &[("name", &like)])))
    }

    fn told_name(&self, t: &Told) -> String {
        if t.own { self.t("rules-own") } else { t.like.clone() }
    }

    /// "Based on Wusel: 3 changes"; empty if nothing is different.
    pub(crate) fn told_note(&self, t: &Told) -> String {
        match t.lines.len() {
            _ if !t.own => String::new(),
            0 => {
                // (it stands alone here)
                let words = self.tw("rules-based", &[("name", &t.like)]);
                let mut rest = words.chars();
                rest.next().map(|c| c.to_uppercase().chain(rest).collect()).unwrap_or_default()
            }
            n => self.tw("rules-based-changes", &[("name", &t.like), ("n", &n.to_string())]),
        }
    }

    // ---- to choose from ----

    /// Whether somebody here can choose them.
    fn chooses_rules(&self) -> bool {
        self.world.host() && self.world.preset_fixed.is_none() && !self.world.presets.is_empty()
    }

    fn rules_now(&self, s: &Setup) -> Rules {
        let c = &s.called;
        if c.changed {
            return Rules::Own;
        }
        let at = Self::base_of(c).map_or(Some(self.rules_index()), |id| self.rules_at(id));
        at.map_or(Rules::Own, Rules::Like)
    }

    /// Original, Wusel, those of the player's own that say anything about rules, and what was changed. The
    /// number of the one that counts.
    fn rules_at_hand(&self, s: &Setup) -> (Vec<Rules>, usize) {
        let (all, now) = (&self.world.presets, self.rules_now(s));
        let mut few = self.presets_at_hand();
        // (a balance says nothing about the other games)
        let balanced = playable(s).contains(&GameId::S4);
        few.retain(|n| if all[*n].built_in { balanced || balances::of(&all[*n].id).is_none() } else { Self::is_named(&all[*n]) && self.has_own_rules(&all[*n]) });
        if let Rules::Like(n) = now
            && !few.contains(&n)
        {
            few.push(n);
        }
        few.sort_by_key(|n| BUILTIN.iter().position(|b| all[*n].id == *b).unwrap_or(BUILTIN.len() + usize::from(!all[*n].built_in)));
        let changed = |p: &Preset| !p.built_in && !Self::is_named(p) && self.has_own_rules(p);
        let own = now == Rules::Own || self.at.free.rules.own.is_some() || all.get(self.world.preset).is_some_and(changed);
        let few: Vec<Rules> = few.into_iter().map(Rules::Like).chain(own.then_some(Rules::Own)).collect();
        let at = few.iter().position(|r| *r == now).unwrap_or(0);
        (few, at)
    }

    fn name_of_rules(&self, r: Rules) -> String {
        match r {
            Rules::Like(n) => self.short_name(&self.world.presets[n]),
            Rules::Own => self.t("rules-own"),
        }
    }

    /// Only the rules of this match: nothing that belongs to the player. `anew`: what is chosen beside them
    /// is as the preset says, too.
    pub(crate) fn choose_rules(&mut self, to: Rules, anew: bool) {
        let Some(s) = self.world.setup.as_ref().filter(|s| self.chooses_rules() && !s.campaign && s.show.is_none()) else { return };
        let now = self.rules_now(s);
        let f = &self.at.free;
        match to {
            Rules::Like(n) => {
                let Some(id) = self.world.presets.get(n).map(|p| p.id.clone()) else { return };
                let chosen = |v: &&(String, i32)| BESIDE.contains(&v.0.as_str()) && !f.rules.said.options.contains(v) && (v.0 != "peace_time" || f.peace == Peace::Chosen);
                let beside: Vec<(String, i32)> = s.options.iter().filter(|_| !anew).filter(chosen).cloned().collect();
                if now == Rules::Own {
                    self.at.free.rules.own = Some(Own { like: f.rules.like.clone(), options: s.options.clone(), changes: s.changes.clone(), peace: f.peace });
                }
                self.rules_like_those_of(&id);
                self.set_rules_but(beside);
            }
            Rules::Own if now == Rules::Own => {}
            // as they were before somebody looked at others
            Rules::Own => match self.at.free.rules.own.take() {
                Some(o) => {
                    self.at.free.rules.like = o.like;
                    self.rules_are_taken_over();
                    self.at.free.peace = o.peace;
                    self.change(|s| {
                        s.set_options(o.options);
                        s.changes = o.changes;
                        s.starts_as_optioned();
                        s.repeat_as_optioned();
                    });
                }
                None => {
                    self.at.free.rules.like = None;
                    self.set_rules();
                }
            },
        }
    }

    pub(crate) fn step_rules(&mut self, n: usize) {
        let all = |s: &Setup| if self.is_ours() { self.ways_to_play(s).0 } else { self.rules_at_hand(s).0 };
        let to = self.world.setup.as_ref().and_then(|s| all(s).get(n).copied());
        if let Some(to) = to {
            self.choose_rules(to, false);
        }
    }

    fn is_balance(&self, r: &Rules) -> bool {
        matches!(r, Rules::Like(n) if balances::of(&self.world.presets[*n].id).is_some())
    }

    /// The same without the balances others made: those are a choice of their own in our menus for the games.
    fn ways_to_play(&self, s: &Setup) -> (Vec<Rules>, usize) {
        let (all, at) = self.rules_at_hand(s);
        let now = all.get(at).copied();
        let mut ways: Vec<Rules> = all.iter().filter(|r| !self.is_balance(r)).copied().collect();
        let usual = self.rules_at(BUILTIN[RECOMMENDED]).map(Rules::Like);
        // (a balance is played the recommended way)
        let now = if now.is_some_and(|r| self.is_balance(&r)) { usual } else { now };
        if let Some(r) = now
            && !ways.contains(&r)
        {
            ways.push(r);
        }
        let at = ways.iter().position(|r| Some(*r) == now).unwrap_or(0);
        (ways, at)
    }

    /// With which numbers that goes, and which of them count: last those of the original. Only the recommended way has others.
    /// The newest stands on top: that is the place of the next one.
    fn balances_to_play(&self, s: &Setup) -> (Vec<Rules>, usize) {
        let (all, at) = self.rules_at_hand(s);
        let (ways, way) = self.ways_to_play(s);
        let Some(first) = ways.get(way).copied() else { return (Vec::new(), 0) };
        let others = all.iter().filter(|r| self.is_balance(r)).copied();
        let others = others.filter(|_| self.rules_at(BUILTIN[RECOMMENDED]).map(Rules::Like) == Some(first));
        let out: Vec<Rules> = others.chain([first]).collect();
        let at = out.iter().position(|r| all.get(at) == Some(r)).unwrap_or(out.len() - 1);
        (out, at)
    }

    pub(crate) fn step_balance(&mut self, n: usize) {
        let to = self.world.setup.as_ref().and_then(|s| self.balances_to_play(s).0.get(n).copied());
        if let Some(to) = to {
            self.choose_rules(to, false);
        }
    }

    /// Both as fields of the page of a match, in our menus for the games.
    pub(crate) fn rules_entries(&self, s: &Setup) -> Vec<Entry> {
        if !self.chooses_rules() {
            // (a field like the others, that only the host opens)
            let Some(told) = self.rules_told(s) else { return Vec::new() };
            let help = self.world.preset_fixed.clone().filter(|_| self.world.host()).unwrap_or_else(|| self.t("host-decides"));
            let value = Value::Choice { names: vec![self.told_name(&told).into()], at: 0 };
            return vec![Entry { off: true, ..Entry::new(self.id("rules-preset"), &self.t("way-to-play"), &help, value) }];
        }
        let (ways, at) = self.ways_to_play(s);
        let names = ways.iter().map(|r| self.name_of_rules(*r).into()).collect();
        let note = self.rules_told(s).map_or(String::new(), |t| self.told_note(&t));
        // (in Settlers IV only the transport is another, and the balance)
        let usual = if s.rules() == GameId::S4 { "way-to-play-help-s4" } else { "way-to-play-help" };
        let help = if note.is_empty() { self.t(usual) } else { note };
        let mut out = vec![Entry::new(self.id("rules-preset"), &self.t("way-to-play"), &help, Value::Choice { names, at })];
        // (there are none for the other games)
        if playable(s).contains(&GameId::S4) {
            let (all, at) = self.balances_to_play(s);
            let name = |(n, r): (usize, &Rules)| {
                let own = match r {
                    _ if n + 1 < all.len() => Some(self.name_of_rules(*r)),
                    Rules::Like(n) => balances::chosen(&self.world.presets[*n].numbers).map(|b| self.balance_name(b, false)),
                    Rules::Own => Some(self.t("rules-own")),
                };
                own.unwrap_or_else(|| self.t("balance-original")).into()
            };
            let value = Value::Choice { names: all.iter().enumerate().map(name).collect(), at };
            let help = self.t("rules-balance-help");
            // (what it was called before)
            let help = match all.get(at) {
                Some(Rules::Like(n)) if self.is_balance(&all[at]) => Self::line(&[&help, &self.short_text(&self.world.presets[*n])]),
                _ => help,
            };
            out.push(Entry { off: all.len() < 2, ..Entry::new(self.id("rules-balance"), &self.t("numbers-balance"), &help, value) });
        }
        out
    }

    /// The first line about a match. Guests read what the host has chosen, and why.
    pub(crate) fn rules_entry(&self, s: &Setup) -> Option<Entry> {
        let told = self.rules_told(s);
        let note = told.as_ref().map_or(String::new(), |t| self.told_note(t));
        let (help, value) = if self.chooses_rules() {
            let (few, at) = self.rules_at_hand(s);
            (self.t("rules-word-help"), Value::Choice { names: few.into_iter().map(|r| self.name_of_rules(r).into()).collect(), at })
        } else {
            (self.world.preset_fixed.clone().filter(|_| self.world.host()).unwrap_or_else(|| self.t("host-decides")), Value::Press(self.told_name(&told?).into()))
        };
        Some(Entry { leads: true, note: note.into(), ..Entry::new(self.id("rules-preset"), &self.t("rules-word"), &help, value) })
    }

    // ---- the page with all about them ----

    pub(crate) fn open_rules(&mut self, ui: &mut Ui) {
        let Some(s) = &self.world.setup else { return };
        let chosen = match self.rules_now(s) {
            Rules::Like(n) if self.chooses_rules() => format!("preset:{}", self.world.presets[n].id),
            _ => OWN.into(),
        };
        let c = &mut self.at.preset;
        (c.compares, c.few, c.rules, c.list) = (false, true, true, List { chosen, ..List::default() });
        self.open(ui, "preset");
    }

    /// The preset that counts on a page that chooses one.
    pub(super) fn rules_in_use(&self) -> String {
        let now = self.world.setup.as_ref().map(|s| self.rules_now(s));
        if let Some(Rules::Like(n)) = now { self.world.presets[n].id.clone() } else { String::new() }
    }

    /// What choosing this one changes in the match, or what is different now.
    pub(super) fn story_of_rules(&self, name: &str) -> Option<Body> {
        let s = self.world.setup.as_ref()?;
        let (title, head, lines) = match self.preset_named(name) {
            Some(p) => {
                let lines = self.differences_of_rules(s, p, true);
                let head = if lines.is_empty() { "rules-as-now" } else { "rules-would" };
                (self.short_name(p), self.t(head), lines)
            }
            None if name == OWN && (!self.chooses_rules() || self.rules_now(s) == Rules::Own) => {
                let t = self.rules_told(s)?;
                (self.told_name(&t), self.told_note(&t), t.lines)
            }
            None => (self.t("rules-own"), self.t("rules-own-before"), Vec::new()),
        };
        let more = lines.len().saturating_sub(LINES);
        let mut text = vec![plain(&head), String::new()];
        text.extend(lines.into_iter().take(LINES));
        if more > 0 {
            text.push(format!("… (+{more})"));
        }
        text.extend([String::new(), plain(&self.t("rules-choose-text"))]);
        text.retain({
            let mut empty = true;
            // (never two empty lines, and none at the beginning)
            move |l: &String| !(std::mem::replace(&mut empty, l.is_empty()) && l.is_empty())
        });
        Some(Body::Story { title: title.into(), text: text.join("\n").into(), pic: None })
    }

    pub(crate) fn rules_page(&self, l: &List) -> Page {
        let page = Page::new("preset", "preset", &self.t("rules-word"));
        // (the room may be gone)
        let Some(s) = &self.world.setup else { return page.with("story", self.empty("no-hits", "no-hits-text")) };
        let told = self.rules_told(s);
        let items = self.kept("rules-few", l, || {
            let note = |used: bool, line: &str| {
                let used = if used { self.t("preset-in-use") } else { String::new() };
                Menu::line(&[&used, line]).into()
            };
            let line = |t: &Told| self.told_note(t);
            if !self.chooses_rules() {
                let Some(t) = &told else { return Vec::new() };
                return vec![Item { sign: Some(Sign::Check), note: line(t).into(), ..Item::new(self.id(OWN), &self.told_name(t)) }];
            }
            let (few, at) = self.rules_at_hand(s);
            let row = |(n, r): (usize, Rules)| {
                let used = n == at;
                let sign = used.then_some(Sign::Check);
                match r {
                    Rules::Like(n) => {
                        let p = &self.world.presets[n];
                        let says = if p.built_in { self.short_text(p) } else { self.preset_text(p) };
                        let sign = sign.or(p.mark.star.then_some(Sign::Star));
                        Item { sign, note: note(used, &says), ..Item::new(self.id(&format!("preset:{}", p.id)), &self.short_name(p)) }
                    }
                    Rules::Own => {
                        // (what it is based on stands beside the list)
                        Item { sign, note: note(used, ""), ..Item::new(self.id(OWN), &self.t("rules-own")) }
                    }
                }
            };
            few.into_iter().enumerate().map(row).collect()
        });
        let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
        let story = self.seen_row(&items, l).and_then(|n| self.story_of_rules(&n));
        let mut page = page.with("list", Body::Items(items)).first(first);
        if let Some(story) = story {
            page = page.with("story", story);
        }
        if self.chooses_rules() {
            let mut more = Vec::new();
            if let Some(t) = told.filter(|t| t.own) {
                more.push(Item { name: self.tw("reset-to", &[("name", &t.like)]).into(), ..self.small("rules-back", "reset", None) });
            }
            more.push(self.small("all-presets", "presets-every", None));
            page = page.with("more", self.small_items("preset-more", more));
        }
        page.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose"))
    }

    /// Something on that page was pressed. True: it was about rules, and the page can go.
    pub(super) fn on_rules(&mut self, name: &str) -> bool {
        let Some(s) = &self.world.setup else { return true };
        let to = match name {
            // (there is nothing to choose for a guest)
            OWN => Some(Rules::Own),
            "rules-back" => Self::base_of(&s.called).and_then(|id| self.rules_at(id)).or(Some(self.rules_index())).map(Rules::Like),
            _ => name.strip_prefix("preset:").and_then(|id| self.preset_at(id)).map(Rules::Like),
        };
        to.map(|to| self.choose_rules(to, true)).is_some()
    }
}

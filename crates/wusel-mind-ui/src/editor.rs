// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editor knows, and what every button does. What is on its pages: `pages`.

use crate::trial::{Against, Beside, Trial};
use crate::words as w;
use std::cell::RefCell;
use std::collections::HashMap;
use wusel_input::{action::Action, draw::Image};
use wusel_match::Rulebook;
use wusel_match::ai::{Cheat, Gift};
use wusel_mind::recipe::{Condition, Deed, Is, MOST_PARTS, MOST_RULES, MOST_STAGES, MOST_WANTS, Problem, Recipe, Rule, Stage, Want};
use wusel_mind::words::{Act, Ask, GOALS, Of, TRAITS, Text, Trait, Unit, Whom, say};
use wusel_mind::script;
use wusel_mind::{play, styles};
use wusel_ui::{
    draw::Pic,
    node::{Id, id},
    page::BACK,
    ui::{Event, Ui, What},
};

/// What the page needs from the program around it.
#[derive(Clone, Default)]
pub struct With {
    /// Of all texts: `de`, `zh-Hans`.
    pub language: String,
    /// Who makes it.
    pub author: String,
    /// The version of the engine, for texts to share.
    pub engine: String,
    /// The rules of the games, for trying it. Without them everything else works.
    pub book: Option<Rulebook>,
}

/// What the program around it has to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Write it down: something was changed and is finished.
    Keep(Box<Recipe>),
    /// To the clipboard.
    Copy(String),
    /// What is on the clipboard? Answer with [`Editor::paste`].
    Paste,
}

/// Where somebody is, above the tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum At {
    Stage(usize),
    Rule(usize),
    /// A condition of a rule: rule, which one.
    When(usize, usize),
    /// An action of a rule.
    Then(usize, usize),
    /// Choosing one of many.
    List(For),
    Result,
    /// The program.
    Script,
    /// What a program can say; the chosen one of [`script::ROWS`].
    Words(usize),
}

/// What a list is for. The second number is a place in its list; one behind the last: a new one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum For {
    Style,
    Want(usize),
    Ask(usize, usize),
    AskOf(usize, usize),
    Deed(usize, usize),
    DeedOf(usize, usize),
}

pub(crate) const START: usize = 0;
pub(crate) const CHARACTER: usize = 1;
pub(crate) const PLAN: usize = 2;
pub(crate) const RULES: usize = 3;
pub(crate) const CHEATS: usize = 4;
pub(crate) const TRY: usize = 5;

/// Steps that can be taken back.
const MOST_PAST: usize = 100;

pub struct Editor {
    pub(crate) recipe: Recipe,
    pub(crate) problems: Vec<Problem>,
    pub(crate) with: With,
    pub(crate) tab: usize,
    pub(crate) at: Vec<At>,
    /// Chosen card of the plan and of the rules.
    pub(crate) chosen: [usize; 2],
    pub(crate) past: Vec<Recipe>,
    pub(crate) future: Vec<Recipe>,
    /// What was changed last: moving one slider is one step.
    last: String,
    /// As it was given to the program.
    kept: Recipe,
    out: Vec<Out>,
    pub(crate) trial: Trial,
    changed: bool,
    names: RefCell<HashMap<Id, String>>,
}

impl Editor {
    /// For a recipe of the player's own. (Somebody else's: `recipe.copy(…)` first.)
    pub fn new(mut recipe: Recipe, with: With) -> Editor {
        if !recipe.has_own_id() {
            recipe = recipe.copy(&recipe.name.clone(), &with.author);
        }
        if recipe.name.is_empty() {
            recipe.name = say(&w::NEW, &with.language).into();
        }
        if recipe.games.is_empty() {
            // one is enough to begin with
            let here = play::GAMES.into_iter().find(|g| crate::trial::is_here(*g, with.book.as_ref()));
            recipe.games = vec![wusel_mind::recipe::game_name(here.unwrap_or(play::GAMES[0])).into()];
        }
        let problems = recipe.tidy();
        Editor {
            trial: Trial::new(recipe.clone()),
            kept: recipe.clone(),
            recipe,
            problems,
            with,
            tab: START,
            at: Vec::new(),
            chosen: [0; 2],
            past: Vec::new(),
            future: Vec::new(),
            last: String::new(),
            out: Vec::new(),
            changed: false,
            names: RefCell::default(),
        }
    }

    pub fn recipe(&self) -> &Recipe {
        &self.recipe
    }

    /// The rules of the games, if they were not there from the beginning.
    pub fn set_book(&mut self, book: Rulebook) {
        self.with.book = Some(book);
        self.changed = true;
    }

    /// What the program around it has to do now.
    pub fn take(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.out)
    }

    /// Pictures of a try that the renderer does not have yet.
    pub fn take_pictures(&mut self) -> Vec<(Pic, Image)> {
        self.trial.take_pictures()
    }

    /// The page is not as it was: show it again.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Every frame: news of a try that is under way.
    pub fn tick(&mut self) {
        self.changed |= self.trial.tick();
    }

    /// Something else is to be seen for a while, or the program ends: stop what runs and keep
    /// what was changed.
    pub fn pause(&mut self) {
        self.trial.stop();
        self.keep();
    }

    /// What was on the clipboard, after [`Out::Paste`].
    pub fn paste(&mut self, ui: &mut Ui, text: &str) {
        let language = self.with.language.clone();
        match Recipe::from_code(text) {
            Err(_) if self.at.last() == Some(&At::Script) => self.take_script(ui, text),
            Err(e) => ui.notify(&e.text(&language), 5.0),
            Ok((new, _)) => {
                // this stays the one of the list that it was
                self.change("paste", |r| *r = Recipe { id: r.id.clone(), ..new });
                self.at.clear();
                ui.notify(say(&w::PASTED, &language), 3.0);
            }
        }
        self.changed = true;
    }

    /// A program from the clipboard. If it has a head, its name and character count.
    fn take_script(&mut self, ui: &mut Ui, text: &str) {
        let wrong = match script::check(text) {
            Ok(()) if script::has_head(text) => match script::read(text, &self.recipe) {
                Ok(new) => {
                    if !self.add(ui, |r| *r = new) {
                        return;
                    }
                    None
                }
                Err(why) => Some(why),
            },
            Ok(()) => {
                if !self.add(ui, |r| r.script = text.to_owned()) {
                    return;
                }
                None
            }
            Err(why) => Some(why),
        };
        match wrong {
            None => ui.notify(self.say(&w::PASTED), 3.0),
            Some(why) => ui.notify(&format!("{} {why}", self.say(&w::NO_SCRIPT)), 8.0),
        }
    }

    // ---- names ----

    /// The id for a name; the name is known when the event comes back.
    pub(crate) fn id(&self, name: &str) -> Id {
        let i = id(name);
        self.names.borrow_mut().entry(i).or_insert_with(|| name.to_owned());
        i
    }

    pub(crate) fn say(&self, text: &Text) -> &'static str {
        say(text, &self.with.language)
    }

    // ---- changing ----

    /// Everything goes through here. `what`: the same again belongs to the same step back.
    fn change(&mut self, what: &str, f: impl FnOnce(&mut Recipe)) -> bool {
        let before = self.recipe.clone();
        f(&mut self.recipe);
        if self.recipe == before {
            return true;
        }
        self.problems = self.recipe.tidy();
        if !self.recipe.fits() {
            self.recipe = before;
            self.problems = self.recipe.tidy();
            return false;
        }
        if self.last != what || what.is_empty() {
            self.past.push(before);
            if self.past.len() > MOST_PAST {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.last = what.into();
        true
    }

    /// The same, and say so if there is no room.
    fn add(&mut self, ui: &mut Ui, f: impl FnOnce(&mut Recipe)) -> bool {
        let done = self.change("", f);
        if !done {
            ui.notify(self.say(&w::FULL), 5.0);
        }
        done
    }

    fn step_back(&mut self, back: bool) {
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        if let Some(r) = from.pop() {
            let old = std::mem::replace(&mut self.recipe, r);
            // a card that moves takes along whoever looks at it
            let new = [went(&old.plan, &self.recipe.plan, self.chosen[0]), went(&old.rules, &self.recipe.rules, self.chosen[1])];
            match self.at.last_mut() {
                Some(At::Stage(i)) if *i == self.chosen[0] => *i = new[0],
                Some(At::Rule(i)) if *i == self.chosen[1] => *i = new[1],
                _ => {}
            }
            self.chosen = new;
            to.push(old);
        }
        self.problems = self.recipe.tidy();
        self.last.clear();
        // whatever somebody was at may be gone
        while self.at.last().is_some_and(|a| !self.is_there(a)) {
            self.at.pop();
        }
    }

    fn is_there(&self, at: &At) -> bool {
        let part = |r: usize, i: usize, of: fn(&Rule) -> usize| self.recipe.rules.get(r).is_some_and(|rule| i < of(rule));
        let (when, then): (fn(&Rule) -> usize, fn(&Rule) -> usize) = (|r| r.when.len(), |r| r.then.len());
        match *at {
            At::Stage(i) | At::List(For::Want(i)) => i < self.recipe.plan.len(),
            At::Rule(i) => i < self.recipe.rules.len(),
            At::When(r, i) | At::List(For::AskOf(r, i)) => part(r, i, when),
            At::Then(r, i) | At::List(For::DeedOf(r, i)) => part(r, i, then),
            // (a new one is not there yet)
            At::List(For::Ask(r, i)) => self.recipe.rules.get(r).is_some_and(|rule| i <= rule.when.len()),
            At::List(For::Deed(r, i)) => self.recipe.rules.get(r).is_some_and(|rule| i <= rule.then.len()),
            At::List(For::Style) | At::Result | At::Script => true,
            At::Words(n) => n < script::ROWS.len(),
        }
    }

    fn keep(&mut self) {
        if self.recipe != self.kept {
            self.kept = self.recipe.clone();
            self.out.push(Out::Keep(Box::new(self.recipe.clone())));
        }
    }

    // ---- events ----

    /// What somebody did. `true`: they are done, leave the page.
    pub fn event(&mut self, ui: &mut Ui, e: &Event) -> bool {
        if e.what == What::Focus {
            self.look_at(e.id);
            return false;
        }
        if matches!(e.what, What::Seat(_)) {
            return false;
        }
        self.changed = true;
        if e.what == What::Back || (e.what == What::Press && e.id == BACK) {
            return self.back();
        }
        let Some(name) = self.names.borrow().get(&e.id).cloned() else { return false };
        let (key, rest) = name.split_once(':').unwrap_or((&name, ""));
        self.common(ui, key, &e.what);
        match self.at.last().copied() {
            None => self.on_tab(ui, key, rest, &e.what),
            Some(At::Stage(i)) => self.on_stage(ui, i, key, rest, &e.what),
            Some(At::Rule(i)) => self.on_rule(ui, i, key, rest, &e.what),
            Some(At::When(r, i)) => self.on_when(r, i, key, &e.what),
            Some(At::Then(r, i)) => self.on_then(r, i, key, &e.what),
            Some(At::List(f)) => {
                if let (What::Press, "one") = (&e.what, key) {
                    self.choose(ui, f, rest);
                }
            }
            Some(At::Result) => self.on_result(key, &e.what),
            Some(At::Script) => self.on_script(ui, key, &e.what),
            Some(At::Words(_)) => {
                if let (What::Press, "word", Some(r)) = (&e.what, key, rest.parse().ok().and_then(|n: usize| script::ROWS.get(n))) {
                    self.out.push(Out::Copy(r.example.into()));
                    ui.notify(self.say(&w::EXAMPLE_COPIED), 3.0);
                }
            }
        }
        if matches!(e.what, What::Done | What::Undone | What::Left) {
            self.last.clear();
            // typing that was taken back is no step
            if self.past.last() == Some(&self.recipe) {
                self.past.pop();
            }
        }
        false
    }

    /// The card somebody is at is the chosen one: all about it stands beside the cards.
    fn look_at(&mut self, id: Id) {
        if let Some(At::Words(n)) = self.at.last_mut() {
            let now = self.names.borrow().get(&id).and_then(|name| name.strip_prefix("word:")?.parse().ok());
            if let Some(now) = now.filter(|x| x != n) {
                (*n, self.changed) = (now, true);
            }
            return;
        }
        if !self.at.is_empty() || !matches!(self.tab, PLAN | RULES) {
            return;
        }
        let name = self.names.borrow().get(&id).cloned().unwrap_or_default();
        let Some((_, n)) = name.split_once(':').filter(|p| matches!(p.0, "stage" | "rule")) else { return };
        let chosen = &mut self.chosen[usize::from(self.tab == RULES)];
        if let Ok(n) = n.parse()
            && n != *chosen
        {
            *chosen = n;
            self.changed = true;
        }
    }

    /// One level up. `true`: there is none, the page is left.
    fn back(&mut self) -> bool {
        self.last.clear();
        if let Some(At::Stage(i)) = self.at.last().copied() {
            self.drop_zeros(i);
        }
        self.keep();
        if self.at.pop().is_none() {
            self.trial.stop();
            return true;
        }
        false
    }

    /// Buttons that are on several pages.
    fn common(&mut self, ui: &mut Ui, key: &str, what: &What) {
        match (what, key) {
            (What::Press, "undo") => self.step_back(true),
            (What::Press, "redo") => self.step_back(false),
            (What::Press, "done") => _ = self.back(),
            (What::Press, "begin") => {
                self.last.clear();
                match self.trial.begin(&self.recipe, self.with.book.as_ref()) {
                    true => {
                        self.at.retain(|a| *a != At::Result);
                        self.at.push(At::Result);
                    }
                    false => ui.notify(self.say(&w::NO_FILES), 5.0),
                }
            }
            (What::Press, "stop") => self.trial.stop(),
            _ => {}
        }
    }

    fn on_tab(&mut self, ui: &mut Ui, key: &str, rest: &str, what: &What) {
        match (what, key) {
            (What::Choose(n), "tabs") => {
                self.keep();
                self.last.clear();
                self.tab = *n;
            }
            (What::Text(t), "name") => _ = self.change("name", |r| r.name = t.clone()),
            (What::Press, "style") => self.at.push(At::List(For::Style)),
            (What::Press, "share") => {
                self.out.push(Out::Copy(self.recipe.to_code(&self.with.engine)));
                ui.notify(self.say(&w::COPIED), 3.0);
            }
            (What::Press, "paste") => self.out.push(Out::Paste),
            (What::Press, "script") => self.at.push(At::Script),
            (What::Switch(on), "game") => {
                _ = self.change("", |r| {
                    r.games.retain(|g| g != rest);
                    if *on {
                        r.games.push(rest.into());
                    }
                });
            }
            (What::Slide(v), "trait") => _ = self.change(&format!("trait:{rest}"), |r| set_trait(&mut r.character, rest, *v)),
            (What::Press | What::More, "stage" | "rule") => {
                let which = usize::from(key == "rule");
                let Ok(n) = rest.parse::<usize>() else { return };
                self.chosen[which] = n;
                if *what == What::Press {
                    self.open_card(n);
                }
            }
            (What::Press, "change") => self.open_card(self.chosen[usize::from(self.tab == RULES)]),
            (What::Press, "earlier") => self.shift(false),
            (What::Press, "later") => self.shift(true),
            (What::Press, "new") if self.tab == PLAN => {
                let n = self.recipe.plan.len();
                if n < MOST_STAGES && self.add(ui, |r| r.plan.push(Stage::default())) {
                    self.chosen[0] = n;
                    self.at.push(At::Stage(n));
                }
            }
            (What::Press, "new") if self.tab == RULES => {
                let n = self.recipe.rules.len();
                if n < MOST_RULES && self.add(ui, |r| r.rules.push(Rule::default())) {
                    self.chosen[1] = n;
                    self.at.push(At::Rule(n));
                }
            }
            (What::Switch(on), "cheat") => {
                if let Some(c) = Cheat::from_name(rest) {
                    _ = self.change("", |r| r.set_cheat(c, *on, None));
                }
            }
            (What::Slide(v), "amount" | "every") => {
                let Some((c, g)) = Cheat::from_name(rest).and_then(|c| Some((c, self.recipe.gift(c)?))) else { return };
                let v = v.round() as u16;
                let new = if key == "amount" { Gift { amount: v, ..g } } else { Gift { seconds: v, ..g } };
                _ = self.change(&format!("{key}:{rest}"), |r| r.set_cheat(c, true, Some(new)));
            }
            (What::Choose(n), "against") => self.trial.against = Against::of(*n),
            (What::Choose(n), "in") => {
                self.trial.game = crate::trial::games_here(&self.recipe, self.with.book.as_ref()).get(*n).copied();
                // the styles are others there
                if let Against::Style(_) = self.trial.against {
                    self.trial.against = Against::Own;
                }
            }
            (What::Choose(n), "level") => self.trial.level = *n as u8 + 1,
            (What::Choose(n), "beside") => self.trial.beside = Beside::ALL[(*n).min(2)],
            (What::Slide(v), "minutes") => self.trial.minutes = v.round() as u32,
            (What::Slide(v), "map") => self.trial.map = v.round() as u32,
            (What::Press, "result") => self.at.push(At::Result),
            _ => {}
        }
    }

    fn open_card(&mut self, n: usize) {
        let at = if self.tab == RULES { At::Rule(n) } else { At::Stage(n) };
        if self.is_there(&at) {
            self.last.clear();
            self.at.push(at);
        }
    }

    /// Move the chosen card.
    fn shift(&mut self, later: bool) {
        let which = usize::from(self.tab == RULES);
        let count = if which == 1 { self.recipe.rules.len() } else { self.recipe.plan.len() };
        let from = self.chosen[which];
        let to = if later { from + 1 } else { from.wrapping_sub(1) };
        if from < count && to < count {
            self.place(which, from, to);
        }
    }

    /// A stage (0) or rule (1) to another place in its list.
    fn place(&mut self, which: usize, from: usize, to: usize) {
        self.change("", |r| if which == 1 { shift_to(&mut r.rules, from, to) } else { shift_to(&mut r.plan, from, to) });
        self.chosen[which] = to;
        match self.at.last_mut() {
            Some(At::Stage(i) | At::Rule(i)) => *i = to,
            _ => {}
        }
    }

    fn on_stage(&mut self, ui: &mut Ui, i: usize, key: &str, rest: &str, what: &What) {
        let Some(s) = self.recipe.plan.get(i).cloned() else { return };
        let n: usize = rest.parse().unwrap_or(usize::MAX);
        match (what, key) {
            (What::Text(t), "name") => _ = self.change(&format!("stage-name:{i}"), |r| r.plan[i].name = t.clone()),
            (What::Switch(on), "on") => _ = self.change("", |r| r.plan[i].on = *on),
            (What::Slide(v), "minutes") => _ = self.change(&format!("stage-minutes:{i}"), |r| r.plan[i].minutes = v.round() as i64),
            (What::Switch(on), "own") => {
                let general = self.recipe.character.clone();
                // it begins as it is anyway
                let own = TRAITS.iter().map(|t| (t.name.to_owned(), general.get(t.name).copied().unwrap_or(50))).collect();
                _ = self.change("", |r| r.plan[i].character = if *on { own } else { Default::default() });
            }
            (What::Slide(v), "trait") => {
                _ = self.change(&format!("stage-trait:{i}:{rest}"), |r| {
                    r.plan[i].character.insert(rest.into(), v.round() as i64);
                });
            }
            // (0 stays on the page until it is left, so that a slider can go through it)
            (What::Slide(v), "want") if n < s.want.len() => {
                _ = self.change(&format!("want:{i}:{n}"), |r| r.plan[i].want[n].count = v.round() as i64);
            }
            (What::More, "want") if n > 0 && n < s.want.len() => _ = self.change("", |r| r.plan[i].want.swap(n, n - 1)),
            (What::Press, "want-new") if s.want.len() < MOST_WANTS => self.at.push(At::List(For::Want(i))),
            (What::Choose(to), "place") if *to < self.recipe.plan.len() => self.place(0, i, *to),
            (What::Press, "copy") if self.recipe.plan.len() < MOST_STAGES => {
                // a number of its own: rules lead to the first one
                if self.add(ui, |r| r.plan.insert(i + 1, Stage { key: 0, ..s })) {
                    (self.chosen[0], self.at) = (i + 1, vec![]);
                }
            }
            (What::Press, "delete") => {
                self.change("", |r| drop(r.plan.remove(i)));
                self.at.clear();
                self.chosen[0] = i.min(self.recipe.plan.len().saturating_sub(1));
            }
            _ => {}
        }
        // what it does not want any more is gone when somebody goes on to something else
        if !matches!(what, What::Slide(_)) || key != "want" {
            self.drop_zeros(i);
        }
    }

    fn drop_zeros(&mut self, stage: usize) {
        if let Some(s) = self.recipe.plan.get_mut(stage) {
            s.want.retain(|w| w.count > 0);
        }
    }

    fn on_rule(&mut self, ui: &mut Ui, i: usize, key: &str, rest: &str, what: &What) {
        let Some(rule) = self.recipe.rules.get(i).cloned() else { return };
        let n: usize = rest.parse().unwrap_or(usize::MAX);
        match (what, key) {
            (What::Text(t), "name") => _ = self.change(&format!("rule-name:{i}"), |r| r.rules[i].name = t.clone()),
            (What::Switch(on), "on") => _ = self.change("", |r| r.rules[i].on = *on),
            (What::Slide(v), "pause") => _ = self.change(&format!("pause:{i}"), |r| r.rules[i].pause = v.round() as i64),
            (What::Slide(v), "times") => _ = self.change(&format!("times:{i}"), |r| r.rules[i].times = v.round() as i64),
            (What::Press, "when") if n < rule.when.len() => self.at.push(At::When(i, n)),
            (What::Press, "then") if n < rule.then.len() => self.at.push(At::Then(i, n)),
            (What::Press, "when-new") if rule.when.len() < MOST_PARTS => self.at.push(At::List(For::Ask(i, rule.when.len()))),
            (What::Press, "then-new") if rule.then.len() < MOST_PARTS => self.at.push(At::List(For::Deed(i, rule.then.len()))),
            (What::Choose(to), "place") if *to < self.recipe.rules.len() => self.place(1, i, *to),
            (What::Press, "copy") if self.recipe.rules.len() < MOST_RULES => {
                if self.add(ui, |r| r.rules.insert(i + 1, rule)) {
                    (self.chosen[1], self.at) = (i + 1, vec![]);
                }
            }
            (What::Press, "delete") => {
                self.change("", |r| drop(r.rules.remove(i)));
                self.at.clear();
                self.chosen[1] = i.min(self.recipe.rules.len().saturating_sub(1));
            }
            _ => {}
        }
    }

    fn on_when(&mut self, r: usize, i: usize, key: &str, what: &What) {
        let Some(c) = self.recipe.rules.get(r).and_then(|x| x.when.get(i)).cloned() else { return };
        let ask = Ask::named(&c.ask).map(|a| a.words());
        match (what, key) {
            (What::Press, "ask") => self.at.push(At::List(For::Ask(r, i))),
            (What::Press, "of") => self.at.push(At::List(For::AskOf(r, i))),
            (What::Choose(n), "of") => {
                let Some(ask) = ask else { return };
                if let Some(o) = self.few(ask.of).into_iter().nth(*n) {
                    _ = self.change("", |x| x.rules[r].when[i].of = o);
                }
            }
            (What::Choose(n), "is") => {
                let Some(is) = ask.and_then(|a| Is::of(a.unit).get(*n).copied()) else { return };
                _ = self.change("", |x| x.rules[r].when[i].is = is.name().into());
            }
            (What::Slide(v), "than") => _ = self.change(&format!("than:{r}:{i}"), |x| x.rules[r].when[i].than = v.round() as i64),
            (What::Press, "delete") => {
                self.change("", |x| drop(x.rules[r].when.remove(i)));
                self.at.pop();
            }
            _ => {}
        }
    }

    fn on_then(&mut self, r: usize, i: usize, key: &str, what: &What) {
        let Some(d) = self.recipe.rules.get(r).and_then(|x| x.then.get(i)).cloned() else { return };
        match (what, key) {
            (What::Press, "ask") => self.at.push(At::List(For::Deed(r, i))),
            (What::Press, "of") => self.at.push(At::List(For::DeedOf(r, i))),
            (What::Choose(n), "of") => {
                let Some(of) = Act::named(&d.act).map(|a| a.words().of) else { return };
                if let Some(o) = self.few(of).into_iter().nth(*n) {
                    _ = self.change("", |x| x.rules[r].then[i].of = o);
                }
            }
            (What::Slide(v), "n") => _ = self.change(&format!("n:{r}:{i}"), |x| x.rules[r].then[i].n = v.round() as i64),
            (What::Slide(v), "minutes") => {
                _ = self.change(&format!("deed-minutes:{r}:{i}"), |x| x.rules[r].then[i].minutes = v.round() as i64);
            }
            (What::Press, "delete") => {
                self.change("", |x| drop(x.rules[r].then.remove(i)));
                self.at.pop();
            }
            _ => {}
        }
    }

    fn on_script(&mut self, ui: &mut Ui, key: &str, what: &What) {
        match (what, key) {
            (What::Press, "script-paste") => self.out.push(Out::Paste),
            (What::Press, "script-copy") => {
                self.out.push(Out::Copy(self.recipe.script.clone()));
                ui.notify(self.say(&w::COPIED), 3.0);
            }
            (What::Press, "script-words") => self.at.push(At::Words(0)),
            (What::Press, "script-delete") => _ = self.change("", |r| r.script.clear()),
            _ => {}
        }
    }

    fn on_result(&mut self, key: &str, what: &What) {
        if let (What::Slide(v), "minute") = (what, key) {
            self.trial.show_minute(*v);
        }
    }

    /// Objects of which there are only a few, as names in the recipe: a choice is enough. Empty:
    /// there are many, or none.
    pub(crate) fn few(&self, of: Of) -> Vec<String> {
        match of {
            Of::Enemy => wusel_mind::words::WHOM.iter().map(|w| w.1.to_owned()).collect(),
            Of::Trait => TRAITS.iter().map(|t| t.name.to_owned()).collect(),
            Of::Ground => wusel_mind::words::things(of, &self.recipe.game_ids()).iter().map(|t| t.name.to_owned()).collect(),
            // "" is the next one
            Of::Stage => std::iter::once(String::new()).chain(self.recipe.plan.iter().map(|s| s.key.to_string())).collect(),
            Of::Nothing | Of::Building | Of::Good => Vec::new(),
        }
    }

    /// One of a list was pressed.
    fn choose(&mut self, ui: &mut Ui, f: For, name: &str) {
        self.at.pop();
        match f {
            For::Style => {
                let Some(mut style) = styles::all().into_iter().find(|s| s.id == name) else { return };
                // the names in there are English; without one a card says what it does, in any
                // language
                if !self.with.language.starts_with("en") {
                    style.plan.iter_mut().for_each(|s| s.name.clear());
                    style.rules.iter_mut().for_each(|r| r.name.clear());
                }
                // only what makes it play: the name stays the player's
                self.change("", |r| {
                    (r.character, r.plan, r.rules) = (style.character, style.plan, style.rules);
                });
            }
            For::Want(i) => {
                let goal = GOALS.iter().find(|g| g.0 == name).map(|g| g.4);
                let had = self.recipe.plan.get(i).is_some_and(|s| s.want.iter().any(|w| w.what == name));
                if !had {
                    let want = Want { what: name.into(), count: goal.unwrap_or(1), ..Want::default() };
                    self.add(ui, |r| r.plan[i].want.push(want));
                }
            }
            For::Ask(r, i) => {
                let Some(a) = Ask::named(name).map(|a| a.words()) else { return };
                let of = self.usual(a.of);
                let c = Condition { ask: name.into(), of, is: Is::of(a.unit)[0].name().into(), than: a.usual, ..Condition::default() };
                self.set_part(ui, At::When(r, i), |x| match x.when.get_mut(i) {
                    Some(old) => *old = c,
                    None => x.when.push(c),
                });
            }
            For::Deed(r, i) => {
                let Some(a) = Act::named(name).map(|a| a.words()) else { return };
                let of = self.usual(a.of);
                let number = |n: &Option<wusel_mind::words::Number>| n.as_ref().map_or(0, |n| n.usual);
                let d = Deed { act: name.into(), of, n: number(&a.n), minutes: number(&a.minutes), ..Deed::default() };
                self.set_part(ui, At::Then(r, i), |x| match x.then.get_mut(i) {
                    Some(old) => *old = d,
                    None => x.then.push(d),
                });
            }
            For::AskOf(r, i) => _ = self.change("", |x| x.rules[r].when[i].of = name.into()),
            For::DeedOf(r, i) => _ = self.change("", |x| x.rules[r].then[i].of = name.into()),
        }
    }

    /// Change a part of a rule and go to it, so that its numbers can be set.
    fn set_part(&mut self, ui: &mut Ui, at: At, f: impl FnOnce(&mut Rule)) {
        let (At::When(r, _) | At::Then(r, _)) = at else { return };
        if self.add(ui, |x| f(&mut x.rules[r])) && self.at.last() != Some(&at) {
            self.at.push(at);
        }
    }

    /// What a new condition or action is about.
    fn usual(&self, of: Of) -> String {
        match of {
            Of::Enemy => Whom::default().name().into(),
            Of::Nothing | Of::Stage => String::new(),
            Of::Trait => Trait::Attack.words().name.into(),
            _ => wusel_mind::words::things(of, &self.recipe.game_ids()).first().map_or(String::new(), |t| t.name.into()),
        }
    }

    /// For tests and pictures: straight to one of [`crate::PAGES`].
    #[doc(hidden)]
    pub fn walk(&mut self, tab: usize, path: &[(&str, usize)]) {
        self.tab = tab;
        self.at.clear();
        for (what, n) in path {
            let rule = self.chosen[1];
            self.at.push(match *what {
                "stage" => At::Stage(*n),
                "rule" => At::Rule(*n),
                "when" => At::When(rule, *n),
                "then" => At::Then(rule, *n),
                "ask" => At::List(For::Ask(rule, *n)),
                "ask-of" => At::List(For::AskOf(rule, *n)),
                "deed" => At::List(For::Deed(rule, *n)),
                "want" => At::List(For::Want(*n)),
                "style" => At::List(For::Style),
                "script" => At::Script,
                "words" => At::Words(*n),
                _ => At::Result,
            });
        }
    }
}

fn set_trait(character: &mut std::collections::BTreeMap<String, i64>, name: &str, v: f32) {
    // the middle is what nobody has to write down
    match v.round() as i64 {
        50 => _ = character.remove(name),
        v => _ = character.insert(name.into(), v),
    }
}

/// How a number is written next to a slider: one without a unit too.
pub(crate) fn unit(u: Unit, language: &str) -> String {
    match u.sign(language) {
        "%" => " %".into(),
        "" => " ".into(),
        s => format!(" {s}"),
    }
}

/// The main button of a page, from everywhere on it.
pub(crate) const MAIN: Action = Action::Extra;

fn shift_to<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from < list.len() && to < list.len() {
        let it = list.remove(from);
        list.insert(to, it);
    }
}

/// Where the card at `n` is now, if cards only changed places.
fn went<T: PartialEq>(old: &[T], new: &[T], n: usize) -> usize {
    match old.get(n) {
        Some(card) if old.len() == new.len() && new.get(n) != Some(card) => new.iter().position(|c| c == card).unwrap_or(n),
        _ => n,
    }
}

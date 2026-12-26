// SPDX-License-Identifier: GPL-3.0-or-later

//! The options, and which key does what. One page has them all: the preset first, then a tab for what
//! all games share, one for each game, and one for what new matches begin with. Each of them shows the
//! few that most people look for, and all others behind one line.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    world::*,
};
use super::{TAGS, rest::{MANNERS, OLD_MENU}, shelf::is_strict};
use std::{collections::BTreeSet, rc::Rc};
use wusel_input::action::Action;
use wusel_match::{GameId, setup::{Setup, Tribe}};
use wusel_options::balances::own_changes;
use wusel_ui::{
    node::{Id, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Options {
    /// The name of one of [`World::groups`](crate::world::World::groups); empty, or not here: the first.
    pub group: String,
    /// All that the group has, not only the few.
    pub experts: bool,
    /// Instead of a group: what the preset makes different.
    pub changed: bool,
    pub text: String,
    /// Which of [`World::topics`](crate::world::World::topics) is open; empty: the first.
    pub topic: String,
}

/// The groups that are not about one game.
const GENERAL: &str = "general";
const MATCH: &str = "match";
/// What the list says if a search finds nothing, and what the strip at the lower edge does.
const NO_HITS: (&str, &str) = ("no-hits", "options-no-hits-text");
/// The topic that has its button beside the keys.
const STEERING: &str = "steering";

#[derive(Default)]
pub struct Controls {
    pub group: usize,
    pub text: String,
    /// Buttons of a controller instead of keys.
    pub pad: bool,
}

/// Where something is said to be, its number among such places, and the lines there.
type There = (usize, String, Vec<Entry>);

fn key(o: &Opt) -> String {
    format!("opt-{}", o.key.replace('_', "-"))
}

/// It works, but is still being tried out.
pub(super) fn is_trial(o: &Opt) -> bool {
    wusel_options::EXPERIMENTAL.contains(&&*o.key)
}

impl Menu {
    // ---- one option ----

    pub(crate) fn fits_game(&self, o: &Opt, game: &str) -> bool {
        game.is_empty() || o.games.is_empty() || o.games.iter().any(|g| tag(*g) == game)
    }

    /// Whether somebody wants to see what is still being tried out.
    pub(crate) fn experiments(&self) -> bool {
        self.switched("experimental").unwrap_or(true)
    }

    /// Something that is still being tried out, and nobody has asked for that.
    pub(crate) fn left_out(&self, o: &Opt) -> bool {
        is_trial(o) && !self.experiments()
    }

    /// People to play that nobody is offered now.
    pub(crate) fn hides_tribes(&self, s: &Setup) -> bool {
        let of = |o: &Opt| self.left_out(o) && self.fits_game(o, tag(s.rules()));
        self.world.host() && !s.campaign && self.world.options.iter().any(of)
    }

    /// Whether to show it: said in a few words, with what that means.
    pub(crate) fn ask_experiments(&mut self, ui: &mut Ui, page: Id) {
        if let Some(sheet) = self.sheets.iter().find(|s| s.id == page).map(|s| s.id) {
            self.close(ui, sheet);
        }
        let Some(o) = self.world.options.iter().find(|o| o.key == "experimental") else { return };
        let (title, text) = (self.option_name(o), self.option_help(o, 0));
        let q = Question { title, text, ..self.question("", "", &["back", "experimental-on"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Experiments));
    }

    /// Somebody wants to see it. Who asked for that beside a match has it there at once, whatever
    /// their preset says.
    pub(crate) fn show_experiments(&mut self, ui: &mut Ui) {
        self.set_option(ui, "experimental", 1);
        if self.plan_now().is_none() {
            return;
        }
        let game = self.world.setup.as_ref().map_or("", |s| tag(s.rules()));
        let keys: Vec<String> = self.world.options.iter().filter(|o| is_trial(o) && self.fits_game(o, game)).map(|o| o.key.clone()).collect();
        keys.iter().for_each(|k| self.option_of_match(k, &What::Switch(true)));
    }

    /// A switch that decides what these options mean: a match that is being arranged goes by it, too.
    fn match_follows(&mut self, which: impl Fn(&Opt) -> bool) {
        if self.plan_now().is_none() {
            return;
        }
        let Some(p) = self.rules_preset() else { return };
        let new: Vec<(String, bool)> = self.world.options.iter().filter(|o| which(o)).map(|o| (o.key.clone(), self.usual_rule(p, o) != 0)).collect();
        new.iter().for_each(|(k, on)| self.option_of_match(k, &What::Switch(*on)));
    }

    /// What counts now.
    pub(crate) fn option_value(&self, o: &Opt) -> i32 {
        let preset = self.world.presets.get(self.world.preset).filter(|_| o.presets.is_some());
        preset.map_or(o.value, |p| p.value(o))
    }

    /// A value in words.
    pub(crate) fn value_name(&self, o: &Opt, v: i32) -> String {
        match &o.kind {
            OptKind::Switch => match self.ways(o) {
                Some(two) => two[usize::from(v != 0)].clone(),
                None => self.t(if v != 0 { "on" } else { "off" }),
            },
            OptKind::Choice(all) => all.get(v.max(0) as usize).map_or(String::new(), |c| self.text(&c.text)),
            OptKind::Amount { unit, .. } => format!("{v}{unit}"),
        }
    }

    /// Off and on of a switch that has words of its own for them, because it is one way or the other.
    fn ways(&self, o: &Opt) -> Option<[String; 2]> {
        let word = |way: &str| self.maybe(&format!("{}-{way}", key(o)));
        Some([word("off")?, word("on")?]).filter(|_| o.kind == OptKind::Switch)
    }

    pub(crate) fn option_name(&self, o: &Opt) -> String {
        self.theirs(&key(o))
    }

    /// What a value of a choice does, if there is more to say about each of them.
    fn value_help(&self, o: &Opt, value: i32, more: bool) -> Option<String> {
        let OptKind::Choice(all) = &o.kind else { return None };
        let Text::Key(k) = &all.get(usize::try_from(value).ok()?)?.text else { return None };
        // (how a match is won may be a matter of time)
        let time = if o.key == "goal" { self.goal_time(&[]) } else { String::new() };
        let help = self.theirs_with(&format!("{k}-help"), &[("time", &time)])?;
        Some(match self.maybe(&format!("{k}-more")).filter(|_| more) {
            Some(more) => format!("{help} {more}"),
            None => help,
        })
    }

    /// The time until the goal, in words: that of these rules, or of the preset.
    pub(crate) fn goal_time(&self, rules: &[(String, i32)]) -> String {
        let Some(o) = self.world.options.iter().find(|o| o.key == "goal_time") else { return String::new() };
        self.value_name(o, rules.iter().find(|v| v.0 == o.key).map_or_else(|| self.option_value(o), |v| v.1))
    }

    /// What a goal means in a match with these rules.
    pub(crate) fn goal_help(&self, o: &Opt, value: i32, rules: &[(String, i32)]) -> String {
        let OptKind::Choice(all) = &o.kind else { return String::new() };
        let of = |c: &Named| if let Text::Key(k) = &c.text { self.theirs_with(&format!("{k}-help"), &[("time", &self.goal_time(rules))]) } else { None };
        all.get(usize::try_from(value).unwrap_or(0)).and_then(of).unwrap_or_default()
    }

    /// What it does with this value, in one or two sentences. Everything else is in
    /// [`option_details`](Self::option_details).
    pub(crate) fn option_help(&self, o: &Opt, value: i32) -> String {
        if let Some(why) = &o.off {
            return why.clone();
        }
        let does = self.value_help(o, value, false).unwrap_or_else(|| self.theirs(&format!("{}-desc", key(o))));
        if o.restart { format!("{does} {}", self.t("needs-restart")) } else { does }
    }

    /// All there is to say about it, line by line: also what each of its values does, which games have it,
    /// and what the three built-in presets say.
    fn option_details(&self, o: &Opt) -> String {
        let mut all: Vec<String> = o.off.iter().cloned().collect();
        all.push(self.theirs(&format!("{}-desc", key(o))));
        all.extend(self.maybe(&format!("{}-more", key(o))));
        if o.restart {
            all.push(self.t("needs-restart"));
        }
        if self.is_menu(o) {
            all.extend(self.menu_ways(o).iter().zip(MANNERS.iter().rev()).map(|(name, m)| format!("{name}: {}", self.t(&format!("{m}-note")))));
        }
        let game = self.game_for(o);
        all.extend(o.values(game).into_iter().filter_map(|v| Some(format!("{}: {}", self.value_name(o, v), self.value_help(o, v, true)?))));
        if !o.games.is_empty() && o.games.len() < TAGS.len() {
            let games: Vec<String> = o.games.iter().map(|g| self.t(&format!("game-{}", tag(*g)))).collect();
            all.push(format!("{}: {}", self.t("options-game"), games.join(", ")));
        }
        if let Some(p) = o.presets {
            let names = ["preset-vanilla", "preset-vanilla-plus", "preset-recommended"];
            let of: Vec<String> = names.iter().zip(p).map(|(n, v)| format!("{}: {}", self.t(n), self.value_name(o, o.in_game(v, game)))).collect();
            all.push(of.join(" · "));
        }
        all.join("\n\n")
    }

    pub(crate) fn option_entry(&self, o: &Opt, value: i32) -> Entry {
        self.option_entry_in(o, value, self.game_for(o))
    }

    /// The same for a match of this game.
    pub(crate) fn option_entry_in(&self, o: &Opt, value: i32, game: &str) -> Entry {
        let value = o.in_game(value, game);
        let control = match &o.kind {
            // (nothing to choose between yet)
            _ if o.lacks.is_some() => Value::Press(self.t("get-here").into()),
            // (a list with pictures opens)
            OptKind::Choice(_) if !o.peoples.is_empty() => Value::Press(self.value_name(o, value).into()),
            OptKind::Switch => match self.ways(o) {
                Some(two) => Value::Few { names: two.iter().map(|w| w.as_str().into()).collect(), at: usize::from(value != 0) },
                None => Value::Switch(value != 0),
            },
            OptKind::Choice(_) => {
                let all = o.values(game);
                Value::Choice { at: all.iter().position(|v| *v == value).unwrap_or(0), names: all.into_iter().map(|v| self.value_name(o, v).into()).collect() }
            }
            OptKind::Amount { from, to, step, unit } => {
                Value::Slider { v: value as f32, from: *from as f32, to: *to as f32, step: (*step).max(1) as f32, unit: unit.as_str().into() }
            }
        };
        let base = self.world.presets.get(self.world.preset).map_or(2, |p| p.base);
        let fixed = o.presets.is_some() && self.world.preset_fixed.is_some();
        Entry {
            changed: o.presets.is_some_and(|p| o.in_game(p[base.min(2)], game) != value),
            off: o.off.is_some() || fixed,
            mark: is_trial(o).then(|| (Sign::Trial, self.t("experimental").into())),
            ..Entry::new(self.id(&format!("opt:{}", o.key)), &self.option_name(o), &self.option_help(o, value), control)
        }
    }

    /// The source with what this option needs, if it is not here.
    fn lacking(&self, name: &str) -> Option<String> {
        let key = name.strip_prefix("opt:")?;
        self.world.options.iter().find(|o| o.key == key)?.lacks.clone()
    }

    /// The values of an option about peoples, with their pictures.
    pub(crate) fn people_items(&self, o: &Opt) -> Items {
        let make = |(value, people): (usize, &Option<Tribe>)| {
            let name = self.value_name(o, value as i32);
            let item = Item { rank: Rank::Small, ..Item::new(self.id(&format!("choice:{value}")), &name) };
            let Some(t) = people else { return item };
            let item = Item { badge: badge(tag(t.game)).into(), pic: self.pic(Picture::Tribe(*t)), ..item };
            if self.world.installed(tag(t.game)) { item } else { Menu::lock(Item { note: self.t("files-missing").into(), ..item }) }
        };
        let items = o.peoples.iter().enumerate().map(make).collect();
        Items { chosen: Some(self.option_value(o).max(0) as usize), ..Items::new("choice", items) }
    }

    /// The value an event asks for.
    pub(crate) fn new_value(&self, o: &Opt, what: &What) -> Option<i32> {
        self.new_value_in(o, what, self.game_for(o))
    }

    /// The same on a page about a match of this game.
    pub(crate) fn new_value_in(&self, o: &Opt, what: &What, game: &str) -> Option<i32> {
        let v = match what {
            What::Switch(on) => *on as i32,
            What::Choose(n) if !o.row.is_empty() => {
                let v = *o.values(game).get(*n)?;
                // (as in the original here: other games keep what the preset has for them)
                let base = self.world.presets.get(self.world.preset).map_or(2, |p| p.base.min(2));
                o.presets.map(|p| p[base]).filter(|usual| o.in_game(*usual, game) == v).unwrap_or(v)
            }
            What::Choose(n) => *n as i32,
            What::Slide(v) => v.round() as i32,
            _ => return None,
        };
        Some(o.kind.limit(v))
    }

    pub(crate) fn set_option(&mut self, ui: &mut Ui, key: &str, value: i32) {
        let Some(n) = self.world.options.iter().position(|o| o.key == key) else { return };
        let o = &self.world.options[n];
        if o.off.is_some() {
            return;
        }
        if o.presets.is_none() {
            self.world.options[n].value = value;
            // (a match that is being set up goes on, unless its map is not at home here any more; whoever
            // has a tribe that nobody is offered now keeps it)
            match key {
                "guests" => {
                    let setup = self.world.setup.as_ref();
                    let gone = |s: &Setup| value == 0 && self.world.only.is_some_and(|g| g != s.rules());
                    let adopted = |s: &Setup| s.places.iter().any(|p| p.tribe.is_some_and(|t| t.is_adopted()));
                    if setup.is_none_or(gone) {
                        self.guests_changed();
                    } else if value != 0 || !setup.is_some_and(adopted) {
                        self.match_follows(|o| o.key == "more_tribes");
                    }
                    // (the others in the room hear of it)
                    self.change(|_| {});
                }
                "experimental" => self.match_follows(is_trial),
                _ => {}
            }
            return self.out(Out::Set { key: key.into(), value });
        }
        let Some(p) = self.own_preset(ui) else { return };
        self.world.presets[p].set(&self.world.options[n], value);
        self.save_preset(p);
        // (whoever pulls a slider comes past the usual value)
        if !matches!(self.world.options[n].kind, OptKind::Amount { .. }) {
            self.tidy_preset();
        }
    }

    /// Somebody did something to the line of this option.
    pub(crate) fn turn_option(&mut self, ui: &mut Ui, key: &str, what: &What) {
        let value = self.world.options.iter().find(|o| o.key == key).and_then(|o| self.new_value(o, what));
        if let Some(v) = value {
            self.set_option(ui, key, v);
        }
    }

    /// Back to what the preset is based on; `*`: everything.
    pub(crate) fn reset_option(&mut self, key: &str) {
        let n = self.world.preset;
        let Some(p) = self.world.presets.get_mut(n).filter(|p| !p.built_in) else { return };
        for o in self.world.options.iter().filter(|o| key == "*" || o.key == key) {
            if let Some(all) = o.presets {
                p.set(o, all[p.base.min(2)]);
            }
        }
        self.save_preset(n);
        self.tidy_preset();
    }

    // ---- the groups ----

    /// The one game these pages are about: that of the match below them, or of this menu. Empty: all.
    fn only_game(&self) -> &'static str {
        self.world.over.or(self.world.alone()).map_or("", tag)
    }

    /// The game for which this option is to be seen: that one, or the one of the open group. Empty: any,
    /// also where it makes no difference.
    fn game_for(&self, o: &Opt) -> &'static str {
        let open = || self.open_tab().map_or("", |g| g.name.as_str());
        match self.only_game() {
            _ if o.row.is_empty() => "",
            "" if self.finding() || self.at.options.changed => "",
            "" => TAGS.into_iter().find(|t| *t == open()).unwrap_or(""),
            game => game,
        }
    }

    /// The options a line of a group sets, and whether they are several that one line sets alike.
    fn behind(&self, key: &str) -> (Vec<&Opt>, bool) {
        let named = |key: &str| self.world.options.iter().find(|o| o.key == key);
        match self.world.together.iter().find(|t| t.0 == key) {
            Some((_, all)) => (all.iter().filter_map(|k| named(k)).collect(), true),
            None => (named(key).into_iter().collect(), false),
        }
    }

    /// Whether a group names this option.
    fn names_it(&self, g: &OptTab, key: &str) -> bool {
        let several = |k: &String| self.world.together.iter().any(|t| t.0 == *k && t.1.iter().any(|x| x == key));
        g.more.iter().any(|k| k == key) || g.first.iter().flat_map(|part| &part.1).any(|k| k == key || several(k))
    }

    /// Whether this option stands in the group: an option of all games in the general one, others with
    /// each of their games, and what is a matter of a match only there.
    fn holds(&self, g: &OptTab, o: &Opt) -> bool {
        if self.world.groups.iter().any(|m| m.name == MATCH && self.names_it(m, &o.key)) {
            return g.name == MATCH;
        }
        let all = o.games.is_empty() || o.games.len() == TAGS.len();
        match g.name.as_str() {
            GENERAL => all,
            MATCH => false,
            game => !all && o.games.iter().any(|t| tag(*t) == game),
        }
    }

    /// Of use here: in the menu of one game and over a match what that game has, else what any game has
    /// that is here.
    fn is_of_use(&self, o: &Opt) -> bool {
        let have = self.world.have();
        let any = || o.games.is_empty() || have.is_empty() || o.games.iter().any(|g| have.contains(g));
        self.fits_game(o, self.only_game()) && any()
    }

    /// The groups that have anything here.
    fn option_tabs(&self) -> Vec<&OptTab> {
        let (w, only) = (&self.world, self.only_game());
        let here = |g: &&OptTab| match g.name.as_str() {
            GENERAL => true,
            MATCH => w.options.iter().any(|o| self.holds(g, o) && self.is_of_use(o)),
            game if only.is_empty() => w.installed(game) && w.options.iter().any(|o| self.holds(g, o)),
            game => game == only,
        };
        w.groups.iter().filter(here).collect()
    }

    /// The group that is open.
    fn open_tab(&self) -> Option<&OptTab> {
        let all = self.option_tabs();
        all.iter().find(|g| g.name == self.at.options.group).or(all.first()).copied()
    }

    /// Opens the options at the group of this game.
    pub(crate) fn open_options_of(&mut self, ui: &mut Ui, game: &str) {
        self.at.options = Options { group: game.into(), ..Options::default() };
        self.open(ui, "options");
    }

    /// Whoever comes back begins with the few again, not with what was looked for.
    pub(crate) fn left_options(&mut self) {
        let group = std::mem::take(&mut self.at.options.group);
        self.at.options = Options { group, ..Options::default() };
    }

    fn group_name(&self, g: &OptTab) -> String {
        self.t(&format!("options-tab-{}", g.name))
    }

    fn preset_changes(&self) -> bool {
        self.world.presets.get(self.world.preset).is_some_and(|p| !p.built_in && (!p.values.is_empty() || !p.numbers.is_empty()))
    }

    fn finding(&self) -> bool {
        !self.at.options.text.trim().is_empty()
    }

    pub(super) fn head(&self, name: &str, title: &str) -> Entry {
        Entry::new(self.id(&format!("head:{name}")), title, "", Value::Head)
    }

    /// A line that opens something.
    pub(super) fn opener(&self, name: &str, title: &str, help: &str) -> Entry {
        Entry::new(self.id(name), title, help, Value::Press(self.t("option-show").into()))
    }

    /// One line for several options that most people want alike.
    fn together_entry(&self, name: &str, all: &[&Opt]) -> Option<Entry> {
        let values: Vec<i32> = all.iter().map(|o| self.option_value(o)).collect();
        let alike = values.windows(2).all(|w| w[0] == w[1]);
        let first = self.option_entry(all.first()?, values[0]);
        let value = match first.value {
            Value::Switch(_) => Value::Switch(values.iter().all(|v| *v != 0)),
            // (nothing to choose, only how it is)
            Value::Choice { names, .. } if !alike => {
                let at = names.len();
                Value::Choice { names: names.into_iter().chain([self.t("options-mixed").into()]).collect(), at }
            }
            v => v,
        };
        let changed = all.iter().zip(&values).any(|(o, v)| self.option_entry(o, *v).changed);
        let text = |end: &str| self.theirs(&format!("opt-{name}{end}"));
        Some(Entry { id: self.id(&format!("all:{name}")), name: text("").into(), help: text("-desc").into(), value, changed, ..first })
    }

    /// Somebody did something to such a line.
    fn turn_together(&mut self, ui: &mut Ui, name: &str, what: &What) {
        let new = |o: &Opt| match (what, &o.kind) {
            // (what says that they are not alike)
            (What::Choose(n), OptKind::Choice(all)) if *n >= all.len() => None,
            _ => self.new_value(o, what).filter(|v| *v != self.option_value(o)),
        };
        let set: Vec<(String, i32)> = self.behind(name).0.into_iter().filter_map(|o| Some((o.key.clone(), new(o)?))).collect();
        for (key, v) in set {
            self.set_option(ui, &key, v);
        }
    }

    // ---- the preset, first of all ----

    /// The choices, by their numbers: Classic, Modern, and the way to all others, which has the name of
    /// the one that counts if that is neither of the two. `None`: one of them counts.
    fn preset_choices(&self) -> [Option<usize>; 3] {
        let all = &self.world.presets;
        let built_in = |n: usize| all.iter().position(|p| p.built_in && p.id == wusel_options::BUILTIN[n]);
        let (classic, usual) = (built_in(wusel_options::VANILLA_PLUS), built_in(wusel_options::RECOMMENDED));
        let other = Some(self.world.preset).filter(|n| *n < all.len() && ![classic, usual].contains(&Some(*n)));
        [classic, usual, other]
    }

    /// The first line of every group.
    fn preset_entry(&self) -> Option<Entry> {
        let now = self.world.presets.get(self.world.preset)?;
        let fixed = self.world.preset_fixed.clone();
        let choices = self.preset_choices();
        let name = |n: &Option<usize>| -> Rc<str> { n.map_or_else(|| self.t("presets-other"), |n| self.short_name(&self.world.presets[n])).into() };
        let (names, at) = match fixed {
            Some(_) => (vec![self.short_name(now).into()], 0),
            None => (choices.iter().map(name).collect(), choices.iter().position(|n| *n == Some(self.world.preset)).unwrap_or(0)),
        };
        let (off, help) = (fixed.is_some(), fixed.unwrap_or_else(|| self.t("options-preset-help")));
        Some(Entry { off, ..Entry::new(self.id("preset"), &self.t("preset-word"), &help, Value::Few { names, at }) })
    }

    fn preset_chosen(&mut self, ui: &mut Ui, n: usize) {
        match self.preset_choices().get(n) {
            Some(_) if n == 2 => self.choose_preset(ui, false),
            Some(Some(n)) if *n != self.world.preset => self.use_preset(*n),
            _ => {}
        }
    }

    // ---- lists ----

    /// Lines under headings.
    fn flat(&self, places: Vec<There>) -> Vec<Entry> {
        let with_head = |(_, title, of): There| (!of.is_empty()).then(|| std::iter::once(self.head(&title, &title)).chain(of));
        places.into_iter().filter_map(with_head).flatten().collect()
    }

    /// Options, each at its place, with the lines there are about it.
    fn at_places<'a>(&self, all: impl Iterator<Item = &'a Opt>, place: impl Fn(&Opt) -> (usize, String), lines: impl Fn(&Opt) -> Vec<Entry>) -> Vec<There> {
        let mut places: Vec<There> = Vec::new();
        for o in all {
            let (number, title) = place(o);
            let n = places.iter().position(|p| p.1 == title).unwrap_or_else(|| {
                places.push((number, title, Vec::new()));
                places.len() - 1
            });
            places[n].2.extend(lines(o));
        }
        places.sort_by_key(|p| p.0);
        places
    }

    // ---- the main menu ----

    /// Whether this is the choice of the main menu, which has more to say than its values.
    fn is_menu(&self, o: &Opt) -> bool {
        o.key == "menu" && matches!(o.kind, OptKind::Choice(_))
    }

    /// Whose menu it is, in the same words and the same order as at the first start: ours for all
    /// games, the game's own drawn by us, or the old one. That is for whoever looks for it, as the
    /// looks are.
    fn menu_ways(&self, o: &Opt) -> Vec<String> {
        let old = self.at.options.experts || !self.at.options.text.is_empty() || self.menu_way(o) == 2;
        MANNERS.iter().rev().filter(|m| old || **m != OLD_MENU).map(|m| self.t(&format!("{m}-short"))).collect()
    }

    fn menu_way(&self, o: &Opt) -> usize {
        match (self.option_value(o), self.switched("menus_drawn")) {
            (0, Some(false)) => 2,
            (0, _) => 1,
            _ => 0,
        }
    }

    /// The looks besides the usual one are for whoever looks for them: with all options, in a search,
    /// or while one of them is worn.
    fn shows_looks(&self, value: i32) -> bool {
        let usual = wusel_options::find("menu").map_or(1, |o| o.presets[wusel_options::RECOMMENDED]);
        self.at.options.experts || !self.at.options.text.is_empty() || value != usual
    }

    /// Its lines: whose it is, and for ours what it looks like.
    fn menu_lines(&self, o: &Opt) -> Vec<Entry> {
        let (value, at) = (self.option_value(o), self.menu_way(o));
        let names = self.menu_ways(o).iter().map(|n| n.as_str().into()).collect();
        let whose = Entry { value: Value::Choice { names, at }, ..self.option_entry(o, value) };
        let looks: Vec<Rc<str>> = if let OptKind::Choice(all) = &o.kind { all.iter().skip(1).map(|c| self.text(&c.text).into()).collect() } else { Vec::new() };
        let look = (value > 0 && looks.len() > 1 && self.shows_looks(value)).then(|| {
            let what = Value::Choice { names: looks, at: value as usize - 1 };
            Entry { off: whose.off, ..Entry::new(self.id("menu-look"), &self.t("options-look"), &self.t("options-look-help"), what) }
        });
        std::iter::once(whose).chain(look).collect()
    }

    /// All that can be chosen in a line.
    fn names_in(&self, e: &Entry) -> Vec<String> {
        if let Value::Choice { names, .. } = &e.value { names.iter().map(|n| n.to_string()).collect() } else { Vec::new() }
    }

    fn choose_menu(&mut self, ui: &mut Ui, way: usize) {
        let Some(o) = self.world.options.iter().find(|o| o.key == "menu") else { return };
        if o.off.is_some() || way == self.menu_way(o) {
            return;
        }
        let usual = wusel_options::find("menu").map_or(1, |o| o.presets[wusel_options::RECOMMENDED]);
        if way > 0 {
            let value = i32::from(way == 1);
            // (it is not among the others while the menu is ours)
            match self.world.options.iter().any(|o| o.key == "menus_drawn") {
                true => self.set_option(ui, "menus_drawn", value),
                false => self.out(Out::Set { key: "menus_drawn".into(), value }),
            }
        }
        self.set_option(ui, "menu", if way == 0 { usual } else { 0 });
    }

    /// The lines of an option in a list.
    fn lines_of(&self, o: &Opt) -> Vec<Entry> {
        if self.is_menu(o) { self.menu_lines(o) } else { vec![self.line_of(o)] }
    }

    /// What is chosen in the line of another option.
    fn is_elsewhere(&self, o: &Opt) -> bool {
        o.key == "menus_drawn" && self.world.options.iter().any(|m| self.is_menu(m))
    }

    /// The line of an option, as it is now.
    fn line_of(&self, o: &Opt) -> Entry {
        self.option_entry(o, self.option_value(o))
    }

    /// The tabs an option is in, by their names.
    fn place_of(&self, o: &Opt) -> (usize, String) {
        let mut of: Vec<(usize, &OptTab)> = self.world.groups.iter().enumerate().filter(|(_, g)| self.holds(g, o)).collect();
        // (only those that are there, if one of them is)
        let here: Vec<&str> = self.option_tabs().iter().map(|g| g.name.as_str()).collect();
        if of.iter().any(|g| here.contains(&g.1.name.as_str())) {
            of.retain(|g| here.contains(&g.1.name.as_str()));
        }
        (of.first().map_or(usize::MAX, |g| g.0), of.iter().map(|g| self.group_name(g.1)).collect::<Vec<_>>().join(", "))
    }

    /// The same for what belongs to no option: it is among the general ones.
    fn in_general(&self, places: &mut Vec<There>, more: Vec<Entry>) {
        let title = self.t("options-tab-general");
        match places.iter_mut().find(|p| p.1 == title) {
            Some(p) => p.2.extend(more),
            None => places.insert(0, (0, title, more)),
        }
    }

    /// The category of an option.
    pub(super) fn category_of(&self, o: &Opt) -> (usize, String) {
        let n = wusel_options::CATEGORIES.iter().position(|c| c.key() == o.category);
        (n.unwrap_or(usize::MAX), self.theirs(&o.category))
    }

    /// No options that a preset has a value for, but where people look for them: among the general
    /// ones, at the end.
    pub(super) fn where_it_lives(&self) -> Vec<Entry> {
        let install = || Entry::new(self.id("install"), &self.t("install"), &self.t("setup-install-desc"), Value::Press(self.t("install-do").into()));
        let k = &self.world.keeping;
        // (on a phone there is nothing beside the program)
        let beside = (k.is_beside || !k.beside.is_empty()).then(|| self.keep_beside());
        let edition = || Entry::new(self.id("edition"), &self.t("edition"), &self.t("own-all-desc"), Value::Press(self.t("edition-open").into()));
        k.can_install.then(install).into_iter().chain(beside).chain(self.world.edition.is_some().then(edition)).collect()
    }

    /// Exactly as the original, with its mistakes and limits. That is a preset, too, but for few: here is a
    /// switch for it.
    fn strict_entries(&self) -> Vec<Entry> {
        let w = &self.world;
        let line = |key: &str, on: bool| Entry::new(self.id(key), &self.t(key), &self.t(&format!("{key}-help")), Value::Switch(on));
        let all = w.presets.iter().any(is_strict).then(|| Entry { off: w.preset_fixed.is_some(), ..line("strict", w.presets.get(w.preset).is_some_and(is_strict)) });
        let campaigns = (!w.campaigns.is_empty()).then(|| line("strict-campaigns", w.campaign_preset == wusel_options::VANILLA));
        all.into_iter().chain(campaigns).collect()
    }

    fn be_strict(&mut self, on: bool) {
        let w = &self.world;
        if on == w.presets.get(w.preset).is_some_and(is_strict) {
            return;
        }
        // (back to the one that did last)
        let last = || (0..w.presets.len()).filter(|n| !is_strict(&w.presets[*n]) && w.presets[*n].mark.used > 0).max_by_key(|n| w.presets[*n].mark.used);
        let usual = || self.preset_at(wusel_options::DEFAULT);
        let Some(to) = (if on { w.presets.iter().position(is_strict) } else { last().or_else(usual) }) else { return };
        if on && w.preset_fixed.is_none() {
            // nobody may ever have chosen the one that counted until now
            let now = super::shelf::now();
            self.world.presets.get_mut(self.world.preset).into_iter().for_each(|p| p.mark.used = now);
        }
        self.use_preset(to);
    }

    /// Of Classic and Modern the one that the player has for everything else.
    fn usual_for_campaigns(&self) -> usize {
        let base = self.world.presets.get(self.world.preset).map_or(0, |p| p.base);
        if base == wusel_options::VANILLA_PLUS { base } else { wusel_options::RECOMMENDED }
    }

    fn keep_beside(&self) -> Entry {
        let k = &self.world.keeping;
        let folder = |key: &str, folder: &str| self.tw(key, &[("folder", folder)]);
        let help = match &k.off {
            _ if k.is_beside => folder("beside-is", &k.here),
            Some(why) => format!("{why} {}", folder("beside-here", &k.here)),
            None => format!("{} {}", self.t("beside-desc"), folder("beside-here", &k.here)),
        };
        let value = match k.progress {
            _ if k.is_beside => Value::Switch(true),
            Some(p) => Value::Press(format!("{:.0} %", p * 100.0).into()),
            None => Value::Press(self.t("beside-do").into()),
        };
        let off = k.is_beside || k.off.is_some() || k.progress.is_some();
        Entry { off, ..Entry::new(self.id("keep-beside"), &self.t("beside"), &help, value) }
    }

    /// Everything a search finds, whatever is open, and where it is.
    fn found_options(&self) -> Vec<Entry> {
        let text = &self.at.options.text;
        let hit = |x: &&Opt| {
            // the words people look for it with, where its name has none of them
            let words = self.maybe(&format!("{}-words", key(x))).unwrap_or_default();
            let own = if self.is_menu(x) { self.menu_lines(x).iter().flat_map(|e| self.names_in(e)).collect::<Vec<_>>().join(" ") } else { String::new() };
            Menu::fits(text, &[&self.option_name(x), &self.theirs(&format!("{}-desc", key(x))), &words, &own, &self.theirs(&x.category)])
        };
        // (over a match also those of other games: their heading says so)
        let only = self.world.alone().map_or("", tag);
        let mut hits: Vec<&Opt> = self.world.options.iter().filter(|x| self.fits_game(x, only) && !self.left_out(x)).filter(hit).collect();
        if let Some(n) = hits.iter().position(|o| self.is_elsewhere(o)) {
            hits.remove(n);
            if !hits.iter().any(|o| self.is_menu(o)) {
                hits.extend(self.world.options.iter().find(|o| self.is_menu(o)));
            }
        }
        // (those that are called like this come before those that only speak of it)
        hits.sort_by_key(|x| !Menu::fits(text, &[&self.option_name(x)]));
        let mut all = self.at_places(hits.into_iter(), |o| self.place_of(o), |o| self.lines_of(o));
        let mut more: Vec<Entry> = [self.keys_entry()].into_iter().chain(self.strict_entries()).chain(self.places_entry()).chain(self.where_it_lives()).chain(self.first_day_entry()).collect();
        more.retain(|e| Menu::fits(text, &[&e.name, &e.help]));
        self.in_general(&mut all, more);
        if let Some(e) = self.starts_entry().filter(|e| Menu::fits(text, &[&e.name, &e.help])) {
            all.push((usize::MAX, self.t("game-s4"), vec![e]));
        }
        self.flat(all)
    }

    /// What the preset makes different, each with its way back.
    fn changed_options(&self) -> Vec<Entry> {
        let Some(p) = self.world.presets.get(self.world.preset) else { return Vec::new() };
        let base = self.base_name(p);
        let usual = |o: &Opt| o.presets.map(|all| all[p.base.min(2)]);
        let fixed = self.world.preset_fixed.is_some();
        let back = |o: &Opt| {
            let before = self.value_name(o, usual(o).unwrap_or(0));
            let name = self.tw("option-before", &[("base", &base), ("value", &before)]);
            let back = Entry::new(self.id(&format!("undo:{}", o.key)), &name, &self.option_help(o, self.option_value(o)), Value::Press(self.t("option-back").into()));
            Entry { off: fixed || o.off.is_some(), ..back }
        };
        let changed = self.not_usual(p);
        let mut all = Vec::new();
        // the one thing to do about something that was only changed: it stands first
        let reset = match self.back_to(p) {
            Some(name) => Some((name, self.t("reset-to-help"))),
            None => (!fixed && !changed.is_empty()).then(|| (self.t("reset-options"), String::new())),
        };
        all.extend(reset.map(|(name, help)| Entry::new(self.id("reset"), &name, &help, Value::Press(self.t("reset").into()))));
        all.extend(self.flat(self.at_places(changed.into_iter(), |o| self.place_of(o), |o| vec![self.line_of(o), back(o)])));
        let numbers = self.count_numbers(p);
        if !numbers.is_empty() {
            all.push(self.head("numbers", &self.t("numbers")));
        }
        for (tag, count) in numbers {
            let name = self.tw("preset-numbers", &[("n", &count.to_string()), ("game", badge(tag))]);
            all.push(self.opener(&format!("numbers:{tag}"), &name, ""));
        }
        all
    }

    /// The options that are not as in what this preset was made from, as far as they matter here.
    fn not_usual(&self, p: &Preset) -> Vec<&Opt> {
        let game = self.only_game();
        let differs = |o: &&Opt| o.presets.is_some_and(|all| o.in_game(all[p.base.min(2)], game) != o.in_game(p.value(o), game));
        self.world.options.iter().filter(|o| self.fits_game(o, game)).filter(differs).collect()
    }

    /// The same for the numbers of buildings and units: how many in which game.
    fn count_numbers(&self, p: &Preset) -> Vec<(&str, usize)> {
        let of_this = |tag: &str| self.only_game().is_empty() || tag == self.only_game();
        self.world.numbers.iter().filter(|n| of_this(&n.tag)).filter_map(|n| Some((n.tag.as_str(), own_changes(p.numbers.get(&n.tag)?)))).filter(|n| n.1 > 0).collect()
    }

    /// The options of a page about one thing.
    fn topic_options(&self, name: &str) -> Vec<&Opt> {
        let Some((_, keys)) = self.world.topics.iter().find(|t| t.0 == name) else { return Vec::new() };
        let of = keys.iter().filter_map(|k| self.world.options.iter().find(|o| o.key == *k));
        of.filter(|o| self.is_of_use(o) && !self.left_out(o)).collect()
    }

    fn keys_entry(&self) -> Entry {
        self.opener("controls", &self.t("options-keys"), &self.t("controls-help"))
    }

    /// The preset, the few of this group under their headings, and all others behind one line.
    fn group_entries(&self, g: &OptTab) -> Vec<Entry> {
        let general = g.name == GENERAL;
        let mut all = if general { self.ways_out() } else { Vec::new() };
        all.extend(self.preset_entry());
        if general && let Some(p) = self.world.presets.get(self.world.preset).filter(|_| self.preset_changes()) {
            let n = self.not_usual(p).len() + self.count_numbers(p).iter().map(|n| n.1).sum::<usize>();
            all.push(self.opener("changes", &format!("{}: {n}", self.t("options-changed")), &self.t("options-changed-help")));
        }
        let mut shown = BTreeSet::new();
        let here = |o: &&Opt| self.is_of_use(o) && !self.left_out(o);
        for (part, keys) in &g.first {
            let mut of = Vec::new();
            for key in keys {
                let (mut options, several) = self.behind(key);
                options.retain(here);
                if several {
                    of.extend(self.together_entry(key, &options));
                } else if let Some(o) = options.first() {
                    shown.insert(o.key.as_str());
                    of.extend(self.lines_in(g, o));
                }
            }
            // (what opens a page comes after what is changed here)
            match part.as_str() {
                "controls" if general => of.push(self.keys_entry()),
                "program" if general => of.extend(self.news_entry().into_iter().chain(self.kept_reports())),
                _ => {}
            }
            if !part.is_empty() && !of.is_empty() {
                all.push(self.head(part, &self.t(&format!("options-{part}"))));
            }
            all.append(&mut of);
        }
        if g.name == tag(GameId::S4) {
            all.extend(self.starts_entry());
        }
        let more = self.expert_entries(g, &shown);
        let count = more.iter().filter(|e| !matches!(e.value, Value::Head)).count();
        if count > 0 {
            let open = self.at.options.experts;
            let word = self.t(if open { "options-experts-hide" } else { "option-show" });
            let title = self.tw("options-experts", &[("n", &count.to_string())]);
            all.push(Entry::new(self.id("experts"), &title, &self.t("options-experts-help"), Value::Press(word.into())));
            all.extend(more.into_iter().filter(|_| open));
        }
        all
    }

    /// Everything else a group has, under the names of the categories.
    fn expert_entries(&self, g: &OptTab, shown: &BTreeSet<&str>) -> Vec<Entry> {
        let of = |o: &&Opt| self.holds(g, o) && self.is_of_use(o) && !self.left_out(o) && !self.is_elsewhere(o) && !shown.contains(o.key.as_str());
        let mut places = self.at_places(self.world.options.iter().filter(of), |o| self.category_of(o), |o| self.lines_in(g, o));
        if g.name == GENERAL {
            let program = self.theirs(wusel_options::Category::General.key());
            let more: Vec<Entry> = self.strict_entries().into_iter().chain(self.places_entry()).chain(self.where_it_lives()).chain(self.first_day_entry()).collect();
            match places.iter_mut().find(|p| p.1 == program) {
                Some(p) => p.2.extend(more),
                None => places.insert(0, (0, program, more)),
            }
        } else if self.world.numbers.iter().any(|n| n.tag == g.name) {
            let values = self.opener(&format!("values:{}", g.name), &self.t("numbers"), &self.t("numbers-help"));
            places.push((usize::MAX, self.t("options-values"), vec![values]));
        }
        self.flat(places)
    }

    fn lines_in(&self, g: &OptTab, o: &Opt) -> Vec<Entry> {
        if self.is_menu(o) { self.menu_lines(o) } else { vec![self.with_games(g, o)] }
    }

    /// The line of an option in this group. In that of all matches it says for which games it is, if not
    /// for all that are here.
    fn with_games(&self, g: &OptTab, o: &Opt) -> Entry {
        let (e, have) = (self.line_of(o), self.world.have());
        let every = o.games.is_empty() || have.iter().all(|g| o.games.contains(g));
        if g.name != MATCH || !self.only_game().is_empty() || every {
            return e;
        }
        let of: Vec<GameId> = have.into_iter().filter(|g| o.games.contains(g)).collect();
        Entry { name: format!("{} ({})", e.name, Menu::badges(&of)).into(), ..e }
    }

    fn news_entry(&self) -> Option<Entry> {
        (!self.world.news.is_empty()).then(|| self.opener("news", &self.t("news-all"), ""))
    }

    /// "Back to Classic", if this preset is that one with changes.
    fn back_to(&self, p: &Preset) -> Option<String> {
        let base = wusel_options::working(&p.id).filter(|_| self.world.preset_fixed.is_none())?;
        Some(self.tw("reset-to", &[("name", &self.built_in_name(base))]))
    }

    /// Over a running match, before all options: the ways out of it, back to the replay from which it
    /// goes on, and giving up for each player at this screen, and the page of cheats. And what is set
    /// in the match can be kept for the next ones.
    /// (On small screens the buttons beside the list lie behind one with another name.)
    fn ways_out(&self) -> Vec<Entry> {
        let all = &self.world.may_give_up;
        let row = |(player, name): &(u8, String)| {
            let title = if all.len() > 1 { name.clone() } else { self.t("this-match") };
            Entry::new(self.id(&format!("give-up:{player}")), &title, &self.t("ask-give-up-text"), Value::Press(self.t("give-up").into()))
        };
        let to = |key: &str| Entry::new(self.id(key), &self.t(key), &self.t(&format!("ask-{key}")), Value::Press(self.t("back").into()));
        let cheats = (!self.world.players.is_empty())
            .then(|| Entry::new(self.id("players"), &self.t("players"), &self.t("players-help"), Value::Press(self.t("players-open").into())));
        let starts = self.starts_entry().filter(|_| self.world.over.is_some() && self.world.start_now.is_some());
        let report = self.world.over.map(|_| Entry::new(self.id("report"), &self.t("report"), &self.t("report-help"), Value::Press(self.t("report-open").into())));
        self.world.to_replay.then(|| to("to-replay")).into_iter().chain(all.iter().map(row)).chain(cheats).chain(starts).chain(report).collect()
    }

    /// Help has a strip of its own at the lower edge: what stands there at first, and what has more to tell.
    pub(crate) fn told(&self, idle: &str, more: Rc<[Id]>) -> Told {
        let word = |key: &str| self.t(key).into();
        Told { idle: word(idle), more, word: word("details"), mouse: word("details-mouse"), touch: word("details-touch") }
    }

    /// What these pages have: the options, the search, and the help below. Where there are none, the
    /// list says so (`none`), and why stands below: nothing on the page moves while somebody types.
    fn options_page(&self, kind: &'static str, title: &str, mut entries: Vec<Entry>, none: (&str, &str)) -> Page {
        let mut idle = "options-idle";
        if entries.is_empty() {
            entries.push(self.head("none", &self.t(none.0)));
            idle = none.1;
        }
        let more = entries.iter().map(|e| e.id).filter(|id| self.name_of(*id).starts_with("opt:")).collect();
        let first = entries.iter().find(|e| !matches!(e.value, Value::Head)).map(|e| e.id).unwrap_or_default();
        Page { told: Some(self.told(idle, more)), ..Page::new(kind, kind, &self.t(title)) }
            .with("main", Body::Options(entries.into()))
            .with("search", self.search("search", &self.at.options.text, "options-search"))
            .hint(Action::Search, &self.t("search"))
            .first(first)
    }

    /// Reports that are not sent yet: somebody may think better of it.
    fn kept_reports(&self) -> Option<Entry> {
        let n = self.world.report.waiting.len();
        let title = Menu::line(&[&self.t("report-waiting"), &n.to_string()]);
        (n > 0).then(|| Entry::new(self.id("report-waiting"), &title, &self.t("report-waiting-help"), Value::Press(self.t("players-open").into())))
    }

    pub(crate) fn options(&self) -> Page {
        let (groups, open) = (self.option_tabs(), self.open_tab());
        let (finding, changed) = (self.finding(), self.at.options.changed);
        let (entries, none) = match open {
            _ if finding => (self.found_options(), NO_HITS),
            Some(g) if !changed => (self.group_entries(g), NO_HITS),
            _ => (self.changed_options(), ("options-unchanged", "options-unchanged-text")),
        };
        let game = self.world.over.map_or(String::new(), |g| self.t(&format!("game-{}", tag(g))));
        let mut p = self.options_page("options", "options", entries, none).note(&game);
        // (one more while somebody types or looks at what is changed, so that it says what the list is)
        let mut names: Vec<String> = groups.iter().map(|g| self.group_name(g)).collect();
        let at = groups.iter().position(|g| open.is_some_and(|o| o.name == g.name)).unwrap_or(0);
        let at = if finding || changed { names.len() } else { at };
        if finding || changed {
            names.push(self.t(if finding { "options-found" } else { "options-changed" }));
        }
        if names.len() > 1 {
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("category", "options-category", names, at) })).opening("category");
        }
        let mut more = vec![self.small("sources", "sources", None)];
        if !self.world.presets.is_empty() {
            more.push(self.small("presets", "presets", None));
        }
        p.with("more", self.small_items("options-more", more))
    }

    /// A few options that belong together.
    pub(crate) fn topic(&self) -> Page {
        let of = |t: &&(String, Vec<String>)| t.0 == self.at.options.topic;
        let name = self.world.topics.iter().find(of).or(self.world.topics.first()).map_or("", |t| t.0.as_str());
        let entries = if self.finding() {
            self.found_options()
        } else {
            // whose they are, unless there is only one game
            let one = !self.only_game().is_empty() || self.world.have().len() == 1;
            let whose = |o: &Opt| if one || o.games.is_empty() || o.games.len() == TAGS.len() { (0, String::new()) } else { (1, Menu::badges(&o.games)) };
            let places = self.at_places(self.topic_options(name).into_iter(), whose, |o| vec![self.line_of(o)]);
            let (all, of): (Vec<There>, Vec<There>) = places.into_iter().partition(|p| p.1.is_empty());
            all.into_iter().flat_map(|p| p.2).chain(self.flat(of)).collect()
        };
        let title = if name.is_empty() { "options".into() } else { format!("topic-{name}") };
        self.options_page("topic", &title, entries, NO_HITS)
    }

    pub(crate) fn open_topic(&mut self, ui: &mut Ui, name: &str) {
        self.at.options.text.clear();
        self.at.options.topic = name.into();
        self.open(ui, "topic");
    }

    pub(crate) fn on_options(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "category") => {
                // (whoever is at what was found stays there)
                if let Some(group) = self.option_tabs().get(*n).map(|g| g.name.clone()) {
                    self.at.options = Options { group, ..Options::default() };
                }
            }
            (What::Press, "category") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "preset") => self.preset_chosen(ui, *n),
            (What::Switch(on), "strict") => self.be_strict(*on),
            (What::Switch(on), "strict-campaigns") => self.choose_campaign_preset(if *on { wusel_options::VANILLA } else { self.usual_for_campaigns() }),
            (What::Press, "experts") => self.at.options.experts ^= true,
            (What::Press, "changes") => (self.at.options.changed, self.at.options.text) = (true, String::new()),
            (What::Press, _) if name.starts_with("values:") => self.show_numbers_of(ui, &name[7..]),
            (w, _) if name.starts_with("all:") => self.turn_together(ui, &name[4..], w),
            (What::Press, _) if name.starts_with("topic:") => self.open_topic(ui, &name[6..]),
            (What::Text(t), "search") => self.at.options.text = t.clone(),
            (What::Press, "install") => self.out(Out::Install),
            (What::Press, "edition" | "places") => self.open(ui, if name == "places" { "places" } else { "edition" }),
            (What::Press, "report") => self.out(Out::AskReport),
            (What::Press, "report-waiting") => self.over(ui, None, Place::Center, Over::ReportWaiting),
            (What::Press, "keep-beside") => {
                let k = &self.world.keeping;
                let text = self.tw("ask-beside-text", &[("folder", &k.beside), ("old", &k.here)]);
                let q = Question { text, ..self.question("ask-beside", "", &["no", "beside-yes"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::KeepBeside])));
            }
            (What::Press, "to-replay") => {
                let q = self.question("to-replay", "ask-to-replay", &["no", "to-replay"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::ToReplay])));
            }
            (What::Press, "reset") if self.changes_built_in() => self.reset_to_built_in(ui),
            (What::Press, "reset") => {
                let q = self.question("reset-options", "ask-reset-options", &["no", "reset"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Option("*".into())));
            }
            (What::Press, _) if self.lacking(name).is_some() => {
                let id = self.lacking(name).unwrap_or_default();
                self.show_source(ui, &id);
            }
            (What::Press, _) if name.starts_with("give-up:") => {
                if let Ok(player) = name["give-up:".len()..].parse() {
                    self.ask_give_up(ui, player);
                }
            }
            (What::Choose(n), "opt:menu") if self.world.options.iter().any(|o| self.is_menu(o)) => self.choose_menu(ui, *n),
            (What::Choose(n), "menu-look") => self.set_option(ui, "menu", *n as i32 + 1),
            (What::More, _) if name.starts_with("opt:") => self.explain_option(ui, &name[4..]),
            (What::Press, _) if name.starts_with("undo:") => self.reset_option(&name[5..]),
            (What::Press, _) if name.starts_with("numbers:") => self.show_changed_numbers(ui, &name[8..]),
            (What::Press, _) if self.world.options.iter().any(|o| name.strip_prefix("opt:") == Some(&o.key) && !o.peoples.is_empty()) => {
                self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat));
            }
            (w, _) if name.starts_with("opt:") => {
                self.turn_option(ui, &name[4..], w);
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Is this player sure about giving up?
    pub fn ask_give_up(&mut self, ui: &mut Ui, player: u8) {
        let Some((_, name)) = self.world.may_give_up.iter().find(|p| p.0 == player) else { return };
        let mut q = self.question("ask-give-up", "ask-give-up-text", &["no", "give-up"]);
        if self.world.may_give_up.len() > 1 {
            q.title = format!("{name}: {}", q.title);
        }
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::GiveUp(player)])));
    }

    /// All about one option, and a way back to the usual value.
    fn explain_option(&mut self, ui: &mut Ui, key: &str) {
        let Some(o) = self.world.options.iter().find(|o| o.key == key) else { return };
        let preset = self.world.presets.get(self.world.preset);
        let resets = preset.is_some_and(|p| !p.built_in && o.presets.is_some_and(|all| all[p.base.min(2)] != p.value(o)));
        let answers: &[&str] = if resets { &["close", "reset"] } else { &["close"] };
        let q = Question { title: self.option_name(o), text: self.option_details(o), ..self.question("", "", answers) };
        let then = Then::Option(key.into());
        self.over(ui, None, Place::Center, Over::Ask(q, then));
    }

    // ---- keys ----

    pub(crate) fn control_groups(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for c in &self.world.controls {
            if !all.contains(&c.group.as_str()) {
                all.push(&c.group);
            }
        }
        all
    }

    pub(crate) fn controls(&self) -> Page {
        let (c, w) = (&self.at.controls, &self.world);
        let mut p = Page::new("controls", "controls", &self.t("controls"));
        if w.controls.is_empty() {
            return p.with("story", self.empty("controls-none", "controls-none-text"));
        }
        let groups = self.control_groups();
        let at = c.group.min(groups.len().saturating_sub(1));
        let finding = !c.text.trim().is_empty();
        let mut entries = Vec::new();
        for (n, g) in groups.iter().enumerate().filter(|(n, _)| finding || *n == at) {
            let title = self.theirs(g);
            // (whoever searches finds a key of all games once, unless it is another one here)
            let fits = |x: &&Control| {
                x.group == **g && (c.pad || !x.only_pad) && !(finding && x.common && !x.changed) && Menu::fits(&c.text, &[&x.name, &title])
            };
            let (common, own): (Vec<&Control>, Vec<&Control>) = w.controls.iter().filter(fits).partition(|x| x.common && !finding);
            if finding && !own.is_empty() {
                entries.push(Entry::new(self.id(&format!("head:{n}")), &title, "", Value::Head));
            }
            entries.extend(own.into_iter().map(|x| self.control_entry(x)));
            if !common.is_empty() {
                entries.push(Entry::new(self.id("head:common"), &self.t("key-common"), "", Value::Head));
                entries.extend(common.into_iter().map(|x| self.control_entry(x)));
            }
        }
        let keys: Rc<[Id]> = entries.iter().filter(|e| !matches!(e.value, Value::Head)).map(|e| e.id).collect();
        p.first = keys.first().copied().unwrap_or_default();
        p.told = Some(self.told(if entries.is_empty() { NO_HITS.1 } else { "key-help" }, keys));
        if entries.is_empty() {
            entries.push(self.head("none", &self.t(NO_HITS.0)));
        }
        p = p.with("main", Body::Options(entries.into()));
        if groups.len() > 1 {
            let mut names: Vec<String> = groups.iter().map(|g| self.theirs(g)).collect();
            if finding {
                names.push(self.t("options-found"));
            }
            let at = if finding { groups.len() } else { at };
            p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("group", "", names, at) })).opening("group");
        }
        let names = vec![self.t("keyboard"), self.t("controller")];
        let mut act = vec![self.small("reset", "reset-keys", None)];
        if w.other_keys && !finding {
            act.push(self.small("take-keys", "import-keys", None));
        }
        // everything else about steering: the edge of the screen, the controller, the finger
        if !self.topic_options(STEERING).is_empty() {
            act.push(self.small("topic:steering", "topic-steering", Some(Sign::Gear)));
        }
        p.with("device", Body::Pick(self.pick("device", "", names, c.pad as usize)))
            .with("search", self.search("search", &c.text, "search"))
            .with("act", Body::Items(Items::new("controls-act", act)))
            .hint(Action::Confirm, &self.t("hint-bind"))
    }

    fn control_entry(&self, c: &Control) -> Entry {
        let pad = self.at.controls.pad;
        let chords = if pad { &c.buttons } else { &c.keys };
        let waiting = (self.world.listening.as_deref() == Some(c.id.as_str())).then(|| self.t(if pad { "press-button" } else { "press-key" }).into());
        let help = match &c.clash {
            Some(with) => self.tw("key-clash", &[("with", with)]),
            None => self.t("key-help"),
        };
        let help = match &c.others {
            Some(games) => format!("{} {help}", self.tw("key-other", &[("games", games)])),
            None => help.to_string(),
        };
        let mut name = c.name.clone();
        if c.clash.is_some() {
            name = format!("{name} (!)");
        }
        let value = Value::Keys { chords: chords.clone(), pad: self.world.pad, waiting };
        Entry { changed: c.changed, ..Entry::new(self.id(&format!("key:{}", c.id)), &name, &help, value) }
    }

    pub(crate) fn on_controls(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "group") if *n < self.control_groups().len() => {
                self.at.controls.text.clear();
                self.at.controls.group = *n;
            }
            (What::Press, "group") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Choose(n), "device") => self.at.controls.pad = *n == 1,
            (What::Text(t), "search") => self.at.controls.text = t.clone(),
            (What::Press, "topic:steering") => self.open_topic(ui, STEERING),
            (What::Press, "reset") => {
                let group = self.control_groups().get(self.at.controls.group).map(|g| g.to_string());
                let title = group.as_deref().map_or(String::new(), |g| self.theirs(g));
                let q = Question { text: self.tw("ask-reset-keys", &[("name", &title)]), ..self.question("reset-keys", "", &["no", "reset"]) };
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::ResetKeys(group)])));
            }
            (What::Press, "take-keys") => {
                let q = self.question("take-keys", "ask-take-keys", &["no", "take-over"]);
                self.over(ui, None, Place::Center, Over::Ask(q, Then::Do(vec![Out::TakeKeys])));
            }
            (What::Press, _) if name.starts_with("key:") => {
                let id = name[4..].to_string();
                self.world.listening = Some(id.clone());
                self.out(Out::Listen { id, pad: self.at.controls.pad });
            }
            (What::More, _) if name.starts_with("key:") => {
                let Some(c) = self.world.controls.iter().find(|c| c.id == name[4..]) else { return };
                let text = c.clash.as_ref().map_or(String::new(), |with| self.tw("key-clash", &[("with", with)]));
                let q = Question { title: c.name.clone(), text, ..self.question("", "", &["close", "reset", "unbind"]) };
                let then = Then::Control(c.id.clone());
                self.over(ui, None, Place::Center, Over::Ask(q, then));
            }
            _ => {}
        }
    }
}

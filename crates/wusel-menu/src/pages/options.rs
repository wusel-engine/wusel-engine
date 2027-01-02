// SPDX-License-Identifier: GPL-3.0-or-later

//! The options, and which key does what. One page has them in the places where people look for them: what is about
//! the player in all games, and for each game what it looks like. Each place shows the few that most people look for.
//! The search finds all others, says where each of them belongs, and sets it there and then. What is agreed for a
//! match is chosen on the page of the match alone.

use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    world::*,
};
use super::{TAGS, rest::{MANNERS, OLD_MENU}, shelf::is_strict};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};
use wusel_input::action::Action;
use wusel_match::{GameId, setup::{Setup, Tribe}};
use wusel_options::{balances::own_changes, shared};
use wusel_ui::{
    node::{Id, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Options {
    /// The place that is open: the name of one of [`World::groups`](crate::world::World::groups), or [`NOW`]; empty, or
    /// not here: the first.
    pub group: String,
    /// Instead of a group: what the preset makes different.
    pub changed: bool,
    pub text: String,
    /// Which of [`World::topics`](crate::world::World::topics) is open; empty: the first.
    pub topic: String,
    /// How loud it was before it was turned off, by the key of the option.
    pub loud: BTreeMap<String, i32>,
    /// The line about what is changed was there: it does not go before the page does, for everything below
    /// it would move under the finger of whoever turns something on and off.
    pub told_changes: Cell<bool>,
}

/// The groups that are about the player in all games, and that of what is agreed for a match.
const GENERAL: &str = "general";
const STEERING: &str = "steering";
const MINE: [&str; 4] = [GENERAL, "screen", "sound", STEERING];
const MATCH: &str = "match";
/// Over a running match: what can be done with it.
const NOW: &str = "now";
/// What the rules of a match say in other words: chosen there, too.
const AGREED: [&str; 2] = ["usual_goods", "random_peace"];
/// What the list says if a search finds nothing, and what the strip at the lower edge does.
const NO_HITS: (&str, &str) = ("no-hits", "options-no-hits-text");

#[derive(Default)]
pub struct Controls {
    pub group: usize,
    pub text: String,
    /// Buttons of a controller instead of keys.
    pub pad: bool,
}

/// Where something is said to be, its number among such places, and the lines there.
type There = (usize, String, Vec<Entry>);

/// The key of its name. (The same option of several games has one name.)
fn key(o: &Opt) -> String {
    format!("opt-{}", shared(&o.key).replace('_', "-"))
}

/// The looks of a match in the order of its list: the usual one first, and that of the game last. More may come between.
fn looks(o: &Opt, game: &str) -> Vec<i32> {
    let (own, ours): (Vec<i32>, Vec<i32>) = o.values(game).into_iter().partition(|v| *v == 0);
    ours.into_iter().chain(own).collect()
}

fn is_volume(o: &Opt) -> bool {
    o.key.ends_with("_volume")
}

/// The same question about another game.
pub(super) fn twins(a: &Opt, b: &Opt) -> bool {
    a.key != b.key && shared(&a.key) == shared(&b.key)
}

/// It works, but is still being tried out.
pub(super) fn is_trial(o: &Opt) -> bool {
    wusel_options::EXPERIMENTAL.contains(&&*o.key)
}

/// Nobody has approved it for Settlers IV yet, and it is for that game alone.
fn is_waiting(o: &Opt) -> bool {
    o.games == [GameId::S4] && wusel_options::WAITING.contains(&&*o.key)
}

/// It belongs to a match and has no line among the settings: whoever wants it otherwise finds it by its name.
fn is_quiet(o: &Opt) -> bool {
    wusel_options::QUIET.contains(&&*o.key)
}

/// What the match in Settlers IV looks like: as in the original, or ours.
const LOOKS: &str = "overview";
/// Whose the main menu is.
const MENU: &str = "menu";
/// What the wheel of the mouse does: a line of its own only for Settlers IV. In all other games only the search finds it.
const WHEEL: &str = "zoom_to_pointer";
/// How loud something is again that was off when the program began.
const LOUD: i32 = 70;

impl Menu {
    // ---- one option ----

    pub(crate) fn fits_game(&self, o: &Opt, game: &str) -> bool {
        if game.is_empty() { self.world.offers_any(&o.games) } else { o.games.is_empty() || o.games.iter().any(|g| tag(*g) == game) }
    }

    /// Whether somebody wants to see what is still being tried out.
    pub(crate) fn experiments(&self) -> bool {
        self.switched("experimental").unwrap_or(true)
    }

    /// Something that is still being tried out, and nobody has asked for that.
    pub(crate) fn left_out(&self, o: &Opt) -> bool {
        // (where all is about Settlers IV, what it shares with others has nothing to say either)
        let waits = is_waiting(o) || self.is_page_of_four() && wusel_options::WAITING.contains(&&*o.key);
        // (what somebody has switched on in the match can be switched off here)
        let chosen = o.presets.is_none() && o.value != 0 && o.key != "test_versions";
        (is_trial(o) && !chosen || waits) && !self.experiments()
    }

    /// The button that shows what is still being tried out, or hides it: at the same place on every page that has such things.
    pub(crate) fn with_tries(&self, p: Page) -> Page {
        let Some(on) = self.switched("experimental") else { return p };
        let help = self.world.options.iter().find(|o| o.key == "experimental").map_or(String::new(), |o| self.option_help(o, 1));
        let [name, other] = if on { ["tries-on", "tries-off"] } else { ["tries-off", "tries-on"] }.map(|k| self.t(k));
        let one = Item { note: other.into(), rank: Rank::Small, sign: Some(Sign::Trial), help: help.into(), ..Item::new(self.id(TRIES), &name) };
        p.with(TRIES, Body::Items(Items { chosen: on.then_some(0), ..Items::new("tries-one", vec![one]) }))
    }

    /// Whoever asks for what is still being tried out has it below all others, under a band that says so.
    pub(crate) fn tried_last(&self, all: Vec<Entry>, band: &str) -> Vec<Entry> {
        let is_tried = |e: &Entry| matches!(e.mark, Some((Sign::Trial, _)));
        if self.switched("experimental") != Some(true) || !all.iter().any(is_tried) {
            return all;
        }
        let (tried, rest): (Vec<Entry>, Vec<Entry>) = all.into_iter().partition(is_tried);
        // (a heading with nothing below it goes)
        let empty: Vec<bool> = (0..rest.len()).map(|n| matches!(rest[n].value, Value::Head) && rest.get(n + 1).is_none_or(|e| matches!(e.value, Value::Head))).collect();
        let mut out: Vec<Entry> = rest.into_iter().zip(empty).filter(|e| !e.1).map(|e| e.0).collect();
        out.push(Entry { mark: Some((Sign::Trial, "".into())), ..self.head(TRIES, &self.t(band)) });
        out.extend(tried.into_iter().map(|e| Entry { mark: None, ..e }));
        out
    }

    /// People to play that nobody is offered now.
    pub(crate) fn hides_tribes(&self, s: &Setup) -> bool {
        let of = |o: &Opt| o.rule && is_trial(o) && self.left_out(o) && self.fits_game(o, tag(s.rules()));
        self.world.host() && !s.campaign && self.world.options.iter().any(of)
    }

    /// Whether to show it: said in a few words, with what that means. `wanted`: the option and its value that somebody has
    /// pressed; the question is about that then, and a yes chooses it.
    pub(crate) fn ask_experiments(&mut self, ui: &mut Ui, page: Id, wanted: Option<(&'static str, usize)>) {
        if let Some(sheet) = self.sheets.iter().find(|s| s.id == page).map(|s| s.id) {
            self.close(ui, sheet);
        }
        let Some(o) = self.world.options.iter().find(|o| o.key == "experimental") else { return };
        let q = match wanted {
            None => Question { title: self.option_name(o), text: self.option_help(o, 0), ..self.question("", "", &["back", "experimental-on"]) },
            Some((what, _)) => self.question(if what == MENU { "tries-menu" } else { "tries-look" }, if what == MENU { "tries-menu-text" } else { "tries-look-text" }, &["back", "tries-choose"]),
        };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Experiments(wanted)));
    }

    /// Somebody wants to see it. Who asked for that beside a match has it there at once, whatever
    /// their preset says.
    pub(crate) fn show_experiments(&mut self, ui: &mut Ui, wanted: Option<(&'static str, usize)>) {
        self.set_option(ui, "experimental", 1);
        match wanted {
            Some((MENU, way)) => return self.choose_menu(ui, way),
            Some((key, value)) => return self.set_option(ui, key, value as i32),
            None => {}
        }
        if self.plan_now().is_none() {
            return;
        }
        let game = self.world.setup.as_ref().map_or("", |s| tag(s.rules()));
        let keys: Vec<String> = self.world.options.iter().filter(|o| o.rule && is_trial(o) && self.fits_game(o, game)).map(|o| o.key.clone()).collect();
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
        // (what is locked has the value of the mission or of the host, not that of the player)
        let preset = self.world.presets.get(self.world.preset).filter(|_| o.presets.is_some() && o.off.is_none());
        preset.map_or(o.value, |p| p.value(o))
    }

    /// A value in words.
    pub(crate) fn value_name(&self, o: &Opt, v: i32) -> String {
        match &o.kind {
            // (in Settlers IV people speak of 60 and 90 minutes)
            _ if o.key == "peace_time" && v > 0 && self.is_page_of_four() => self.tw("minutes", &[("n", &wusel_match::options::peace_minutes(v).to_string())]),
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

    /// The same where no heading says which game it is about, for an option that each game has for itself:
    /// with the signs of `games`.
    pub(crate) fn option_name_in(&self, o: &Opt, games: &[GameId]) -> String {
        let signs = if self.world.options.iter().any(|x| twins(x, o)) { self.badges_of(games) } else { String::new() };
        let name = self.option_name(o);
        if signs.is_empty() { name } else { format!("{name} ({signs})") }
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
            let notes: &[&str] = if self.is_page_of_four() { &["manner-pictures", "manner-game"] } else { &MANNERS };
            all.extend(self.menu_ways(o).iter().zip(notes.iter().rev()).map(|(name, m)| format!("{name}: {}", self.t(&format!("{m}-note")))));
        }
        let game = self.game_for(o);
        all.extend(o.values(game).into_iter().filter_map(|v| Some(format!("{}: {}", self.value_name(o, v), self.value_help(o, v, true)?))));
        if !self.is_for_all(&o.games) {
            let games: Vec<String> = o.games.iter().filter(|g| self.world.offers(tag(**g))).map(|g| self.t(&format!("game-{}", tag(*g)))).collect();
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
            OptKind::Choice(_) if o.key == LOOKS => {
                let all = looks(o, game);
                let name = |v: i32| if v == 0 { self.on_trial(&self.value_name(o, v)) } else { self.value_name(o, v) };
                Value::Choice { at: all.iter().position(|v| *v == value).unwrap_or(0), names: all.into_iter().map(|v| name(v).into()).collect() }
            }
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
            shut: if self.is_shut(o, 0) { looks(o, game).iter().position(|v| *v == 0).map_or(0, |n| 1 << n) } else { 0 },
            mute: is_volume(o).then(|| (self.id(&format!("mute:{}", o.key)), self.t(if value > 0 { "sound-off" } else { "sound-on" }).into())),
            fine: f32::from(u8::from(is_volume(o))),
            mark: (is_trial(o) || is_waiting(o)).then(|| (Sign::Trial, self.t("experimental").into())),
            ..Entry::new(self.id(&format!("opt:{}", o.key)), &self.option_name(o), &self.option_help(o, value), control)
        }
    }

    /// The game's own look for the match ([`LOOKS`]) is still being tried out: it is there for whoever wants to see such
    /// things, and for whoever has it already.
    fn is_shut(&self, o: &Opt, value: i32) -> bool {
        o.key == LOOKS && value == 0 && !self.experiments() && self.option_value(o) != 0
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
            What::Choose(n) if o.key == LOOKS && !matches!(o.kind, OptKind::Switch) => *looks(o, game).get(*n)?,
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
                WIDELANDS => self.widelands_changed(),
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

    /// Off, or as loud as it was.
    fn turn_sound(&mut self, ui: &mut Ui, key: &str) {
        let Some(now) = self.world.options.iter().find(|o| o.key == key).map(|o| self.option_value(o)) else { return };
        if now > 0 {
            self.at.options.loud.insert(key.into(), now);
        }
        let to = if now > 0 { 0 } else { self.at.options.loud.get(key).copied().unwrap_or(LOUD) };
        self.set_option(ui, key, to);
    }

    /// Somebody did something to the line of this option.
    pub(crate) fn turn_option(&mut self, ui: &mut Ui, key: &str, what: &What) {
        let value = self.world.options.iter().find(|o| o.key == key).and_then(|o| self.new_value(o, what));
        if let Some(v) = value {
            if self.world.options.iter().any(|o| o.key == key && self.is_shut(o, v)) {
                return self.ask_experiments(ui, Id::NONE, Some((LOOKS, 0)));
            }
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
    pub(super) fn only_game(&self) -> &'static str {
        self.world.over.or(self.world.alone()).map_or("", tag)
    }

    /// The game for which this option is to be seen: that one, or the one of the open group. Empty: any,
    /// also where it makes no difference.
    fn game_for(&self, o: &Opt) -> &'static str {
        let open = || self.open_place();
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

    /// Of all games that are offered: then it is not worth a word.
    fn is_for_all(&self, games: &[GameId]) -> bool {
        games.is_empty() || self.tags().all(|t| games.iter().any(|g| tag(*g) == t))
    }

    /// The group in which this option has its place; `None`: only the search finds it. What all games have stands in the
    /// menu of one game with that game, if its group names it.
    fn home_of(&self, o: &Opt) -> Option<&OptTab> {
        let (mine, games): (Vec<&OptTab>, Vec<&OptTab>) = self.option_tabs().into_iter().partition(|g| MINE.contains(&&*g.name));
        let order = if self.only_game().is_empty() { [mine, games] } else { [games, mine] };
        let fits = |g: &&OptTab| MINE.contains(&&*g.name) || o.games.is_empty() || o.games.iter().any(|t| tag(*t) == g.name);
        order.into_iter().flatten().find(|g| fits(g) && self.names_it(g, &o.key))
    }

    /// Whether it stands in this group. (That of several games stands with each of them.)
    fn holds(&self, g: &OptTab, o: &Opt) -> bool {
        let about = |g: &OptTab| MINE.contains(&&*g.name);
        self.names_it(g, &o.key) && self.home_of(o).is_some_and(|home| home.name == g.name || !about(home) && !about(g))
    }

    /// Agreed for a match: it is chosen on its page.
    fn is_agreed(&self, o: &Opt) -> bool {
        o.rule || AGREED.contains(&&*o.key)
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
            MATCH => false,
            STEERING => !w.controls.is_empty() || w.options.iter().any(|o| self.names_it(g, &o.key)),
            name if MINE.contains(&name) => w.options.iter().any(|o| self.names_it(g, &o.key)),
            game if only.is_empty() => w.installed(game) && w.offers(game) && w.options.iter().any(|o| self.names_it(g, &o.key)),
            game => game == only,
        };
        w.groups.iter().filter(here).collect()
    }

    /// The places at the left, by their names, each with what it is called and what stands over it.
    fn option_places(&self) -> Vec<(String, String, Option<String>)> {
        let mut all = Vec::new();
        if !self.ways_out().is_empty() {
            all.push((NOW.to_string(), self.t("options-tab-now"), None));
        }
        let only = self.only_game();
        let mut said: Option<bool> = None;
        for g in self.option_tabs() {
            let mine = MINE.contains(&&*g.name);
            let head = (said != Some(mine)).then(|| match (mine, only) {
                (true, _) => self.t("options-mine"),
                (false, "") => self.t("options-tab-look"),
                (false, game) => self.t(&format!("game-{game}")),
            });
            said = Some(mine);
            all.push((g.name.clone(), self.group_name(g), head));
        }
        all
    }

    /// The name of the place that is open.
    fn open_place(&self) -> String {
        let all = self.option_places();
        all.iter().find(|p| p.0 == self.at.options.group).or(all.first()).map_or(String::new(), |p| p.0.clone())
    }

    /// Opens the options at the group of this game.
    pub(crate) fn open_options_of(&mut self, ui: &mut Ui, game: &str) {
        self.at.options = Options { group: game.into(), ..Options::default() };
        self.open(ui, "options");
    }

    /// Whoever comes back does not begin with what was looked for.
    pub(crate) fn left_options(&mut self) {
        let Options { group, loud, .. } = std::mem::take(&mut self.at.options);
        self.at.options = Options { group, loud, ..Options::default() };
    }

    /// What a group is called: that of the one game all of this is about is what it looks like.
    fn group_name(&self, g: &OptTab) -> String {
        let one = !MINE.contains(&&*g.name) && !self.only_game().is_empty();
        self.t(&if one { "options-tab-look".into() } else { format!("options-tab-{}", g.name) })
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
        let text = |end: &str| self.theirs(&format!("opt-{}{end}", shared(name)));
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
    /// looks are. Settlers IV has none for all games, and both of its own are there for everybody.
    fn menu_ways(&self, o: &Opt) -> Vec<String> {
        if self.is_page_of_four() {
            return vec![self.t("preset-recommended"), self.on_trial(&self.t("original"))];
        }
        let old = self.switched("experimental") == Some(true) || !self.at.options.text.is_empty() || self.menu_way(o) == 2;
        let named = |m: &&str| {
            let name = self.t(&format!("{m}-short"));
            if *m == OLD_MENU { self.on_trial(&name) } else { name }
        };
        MANNERS.iter().rev().filter(|m| old || **m != OLD_MENU).map(named).collect()
    }

    /// The menus the games had are experimental in Wusel, and say so.
    fn on_trial(&self, name: &str) -> String {
        format!("{name} ({})", self.t("experimental"))
    }

    fn menu_way(&self, o: &Opt) -> usize {
        if self.is_page_of_four() {
            return usize::from(!self.is_drawn());
        }
        match (self.option_value(o), self.switched("menus_drawn")) {
            (0, Some(false)) => 2,
            (0, _) => 1,
            _ => 0,
        }
    }

    /// The looks besides the usual one are for whoever looks for them: in a search, or while one of them is worn.
    fn shows_looks(&self, value: i32) -> bool {
        !self.at.options.text.is_empty() || value != wusel_options::OUR_MENU
    }

    /// Its lines: whose it is, and for ours what it looks like.
    fn menu_lines(&self, o: &Opt) -> Vec<Entry> {
        let (value, at) = (self.option_value(o), self.menu_way(o));
        let names: Vec<Rc<str>> = self.menu_ways(o).iter().map(|n| n.as_str().into()).collect();
        let old = names.len() - 1;
        let shut = if self.is_old_menu(old) && at != old && !self.experiments() { 1 << old } else { 0 };
        let what = if names.len() == 2 { Value::Few { names, at } } else { Value::Choice { names, at } };
        let whose = Entry { value: what, shut, ..self.option_entry(o, value) };
        let looks: Vec<Rc<str>> = if let OptKind::Choice(all) = &o.kind { all.iter().skip(1).map(|c| self.text(&c.text).into()).collect() } else { Vec::new() };
        let look = (value > 0 && !self.is_page_of_four() && looks.len() > 1 && self.shows_looks(value)).then(|| {
            let what = Value::Choice { names: looks, at: value as usize - 1 };
            Entry { off: whose.off, ..Entry::new(self.id("menu-look"), &self.t("options-look"), &self.t("options-look-help"), what) }
        });
        std::iter::once(whose).chain(look).collect()
    }

    /// All that can be chosen in a line.
    fn names_in(&self, e: &Entry) -> Vec<String> {
        if let Value::Choice { names, .. } | Value::Few { names, .. } = &e.value { names.iter().map(|n| n.to_string()).collect() } else { Vec::new() }
    }

    /// The menu that the game had.
    fn is_old_menu(&self, way: usize) -> bool {
        way == if self.is_page_of_four() { 1 } else { 2 }
    }

    fn choose_menu(&mut self, ui: &mut Ui, way: usize) {
        let Some(o) = self.world.options.iter().find(|o| o.key == "menu") else { return };
        if o.off.is_some() || way == self.menu_way(o) {
            return;
        }
        if self.is_old_menu(way) && !self.experiments() {
            return self.ask_experiments(ui, Id::NONE, Some((MENU, way)));
        }
        // (what somebody has chosen for the other games stays as it is)
        let four = self.is_page_of_four();
        if four || way > 0 {
            let value = i32::from(way == usize::from(!four));
            // (it is not among the others while the menu is ours)
            match self.world.options.iter().any(|o| o.key == "menus_drawn") {
                true => self.set_option(ui, "menus_drawn", value),
                false => self.out(Out::Set { key: "menus_drawn".into(), value }),
            }
        }
        if four {
            return;
        }
        self.set_option(ui, "menu", if way == 0 { wusel_options::OUR_MENU } else { 0 });
    }

    /// The lines of an option in a list.
    fn lines_of(&self, o: &Opt) -> Vec<Entry> {
        if self.is_menu(o) {
            self.menu_lines(o)
        } else if self.is_graphics(o) && !self.is_elsewhere(o) {
            vec![self.graphics_entry(o)]
        } else {
            vec![self.line_of(o)]
        }
    }

    /// What is chosen in the line of another option.
    fn is_elsewhere(&self, o: &Opt) -> bool {
        // (and the first one has a button of its own on the page)
        ["experimental", "menus_drawn"].contains(&&*o.key) || self.is_graphics(o) && self.graphics_option().is_some_and(|x| x.key != o.key)
    }

    /// The line of an option, as it is now.
    fn line_of(&self, o: &Opt) -> Entry {
        self.option_entry(o, self.option_value(o))
    }

    /// Where an option has its place, and how far down that is among what was found or changed.
    fn place_of(&self, o: &Opt) -> (usize, String) {
        if self.is_agreed(o) {
            return (usize::MAX, self.t("options-place-match"));
        }
        if let Some(g) = self.home_of(o) {
            let n = self.option_tabs().iter().position(|x| x.name == g.name).unwrap_or(0);
            return (n, self.group_name(g));
        }
        let more = self.t("options-place-more");
        // (over a match those of other games are found, too)
        let games = if self.world.alone().is_some() || self.is_for_all(&o.games) { String::new() } else { self.badges_of(&o.games) };
        (usize::MAX - 1, if games.is_empty() { more } else { format!("{more} ({games})") })
    }

    /// The category of an option.
    pub(super) fn category_of(&self, o: &Opt) -> (usize, String) {
        let n = wusel_options::CATEGORIES.iter().position(|c| c.key() == o.category);
        (n.unwrap_or(usize::MAX), self.theirs(&o.category))
    }

    /// No options that a preset has a value for, but the search finds them.
    pub(super) fn where_it_lives(&self) -> Vec<Entry> {
        let install = || Entry::new(self.id("install"), &self.t("install"), &self.t("setup-install-desc"), Value::Press(self.t("install-do").into()));
        self.world.keeping.can_install.then(install).into_iter().collect()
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

    /// Everything a search finds, whatever is open: each with its place, and set right there. What is called like the words
    /// comes first.
    fn found_options(&self) -> Vec<Entry> {
        let text = &self.at.options.text;
        let hit = |x: &&Opt| {
            // the words people look for it with, where its name has none of them
            let words = self.maybe(&format!("{}-words", key(x))).unwrap_or_default();
            let lines = if self.is_menu(x) || self.is_graphics(x) && !self.is_elsewhere(x) { self.lines_of(x) } else { Vec::new() };
            let own = lines.iter().flat_map(|e| self.names_in(e).into_iter().chain([e.name.to_string()])).collect::<Vec<_>>().join(" ");
            Menu::fits(text, &[&self.option_name(x), &self.theirs(&format!("{}-desc", key(x))), &words, &own, &self.theirs(&x.category)])
        };
        // (over a match also those of other games: their place says so)
        let only = self.world.alone().map_or("", tag);
        // (the button for what is experimental is on this page)
        let all = self.world.options.iter().filter(|x| self.fits_game(x, only) && x.key != "experimental").filter(hit);
        let (elsewhere, mut hits): (Vec<&Opt>, Vec<&Opt>) = all.partition(|o| self.is_elsewhere(o));
        for o in elsewhere {
            let line = if self.is_graphics(o) { self.graphics_option() } else { self.world.options.iter().find(|o| self.is_menu(o)) };
            hits.extend(line.filter(|x| !hits.iter().any(|h| h.key == x.key)));
        }
        let mut all: Vec<(bool, usize, Entry)> = Vec::new();
        // (also by what is chosen: "Landscape: like the map")
        let chosen = |e: &Entry| match &e.value {
            Value::Choice { names, at } | Value::Few { names, at } => names.get(*at).map(|n| n.to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        let named = |e: &Entry| !Menu::fits(text, &[&e.name, &chosen(e)]);
        for o in hits {
            let (n, _) = self.place_of(o);
            all.extend(self.found_lines(o).into_iter().map(|e| (named(&e), n, e)));
        }
        let more = self.t("options-place-more");
        let mut at = |n: usize, place: &str, some: Vec<Entry>| {
            let fits = some.into_iter().filter(|e| Menu::fits(text, &[&e.name, &e.help]));
            all.extend(fits.map(|e| (named(&e), n, Entry { place: place.into(), ..e })));
        };
        at(0, &self.t(&format!("options-tab-{STEERING}")), if self.world.controls.is_empty() { Vec::new() } else { vec![self.keys_entry()] });
        at(0, &self.t("game-s4"), self.starts_entry().into_iter().collect());
        let numbers = self.world.numbers.iter().filter(|n| self.option_tabs().iter().any(|g| g.name == n.tag));
        let numbers = numbers.map(|n| self.opener(&format!("values:{}", n.tag), &format!("{} ({})", self.t("numbers"), badge(&n.tag)), &self.t("numbers-help")));
        let rest = self.strict_entries().into_iter().chain(self.places_entry()).chain(self.where_it_lives()).chain(self.first_day_entry()).chain(numbers).collect();
        at(usize::MAX - 1, &more, rest);
        all.sort_by_key(|e| (e.0, e.1));
        let mut out: Vec<Entry> = all.into_iter().map(|e| Entry { sought: text.trim().into(), ..e.2 }).collect();
        if !out.is_empty() {
            let count = Entry { leads: true, ..self.head("count", &self.tw("options-hits", &[("n", &out.len().to_string())])) };
            out.insert(0, count);
        }
        out
    }

    /// The lines of an option that was found.
    fn found_lines(&self, o: &Opt) -> Vec<Entry> {
        let place: Rc<str> = self.place_of(o).1.into();
        let press = |name: &str, says: String| Entry { place: place.clone(), ..Entry::new(self.id(&format!("{name}:{}", o.key)), &self.option_name(o), &self.option_help(o, self.option_value(o)), Value::Press(says.into())) };
        if self.left_out(o) {
            // (nothing is missing without a word: one press, and it can be set)
            let is_so = Some((Sign::Trial, "".into()));
            return vec![Entry { mark: is_so, place: self.t("tries-word").into(), ..press("try", self.t("tries-choose")) }];
        }
        if self.is_agreed(o) {
            return vec![match self.world.over {
                // (it is agreed, and stays as it is)
                Some(_) => Entry { off: true, ..press("opt", self.value_name(o, self.option_value(o))) },
                None => press("at-match", self.t("options-at-match")),
            }];
        }
        // (what no page shows is simply on in Modern)
        let always = o.kind == OptKind::Switch && self.home_of(o).is_none() && o.presets.is_some_and(|p| p[0] == 0 && p[2] != 0);
        let says = if always { self.t("options-always") } else { String::new() };
        self.lines_of(o).into_iter().map(|e| Entry { place: place.clone(), note: if e.note.is_empty() { says.as_str().into() } else { e.note.clone() }, ..e }).collect()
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
        let of_this = |tag: &str| if self.only_game().is_empty() { self.world.offers(tag) } else { tag == self.only_game() };
        self.world.numbers.iter().filter(|n| of_this(&n.tag)).filter_map(|n| Some((n.tag.as_str(), own_changes(p.numbers.get(&n.tag)?)))).filter(|n| n.1 > 0).collect()
    }

    /// The options of a page about one thing.
    fn topic_options(&self, name: &str) -> Vec<&Opt> {
        let Some((_, keys)) = self.world.topics.iter().find(|t| t.0 == name) else { return Vec::new() };
        let of = keys.iter().filter_map(|k| self.world.options.iter().find(|o| o.key == *k));
        of.filter(|o| self.is_of_use(o) && !self.left_out(o) && !is_quiet(o)).collect()
    }

    fn keys_entry(&self) -> Entry {
        self.opener("controls", &self.t("controls"), &self.t("controls-help"))
    }

    /// What stands in a place, under its headings.
    fn place_entries(&self, name: &str) -> Vec<Entry> {
        if name == NOW {
            return self.ways_out();
        }
        let Some(g) = self.world.groups.iter().find(|g| g.name == name) else { return Vec::new() };
        let mut all = Vec::new();
        let wheel = matches!(self.only_game(), "" | "s4");
        let here = |o: &&Opt| (wheel || o.key != WHEEL) && self.is_of_use(o) && !self.left_out(o) && !is_quiet(o) && self.holds(g, o);
        for (part, keys) in &g.first {
            let mut of = Vec::new();
            for key in keys {
                let (mut options, several) = self.behind(key);
                options.retain(here);
                if several {
                    of.extend(self.together_entry(key, &options));
                } else if let Some(o) = options.first() {
                    of.extend(self.lines_of(o));
                }
            }
            if !part.is_empty() && !of.is_empty() {
                all.push(self.head(part, &self.t(&format!("options-{part}"))));
            }
            all.append(&mut of);
        }
        match name {
            GENERAL => {
                all.extend(self.news_entry().into_iter().chain(self.kept_reports()));
                let told = &self.at.options.told_changes;
                if let Some(p) = self.world.presets.get(self.world.preset).filter(|_| told.get() || self.preset_changes()) {
                    told.set(true);
                    let n = self.not_usual(p).len() + self.count_numbers(p).iter().map(|n| n.1).sum::<usize>();
                    all.push(self.opener("changes", &format!("{}: {n}", self.t("options-changed")), &self.t("options-changed-help")));
                }
            }
            STEERING if !self.world.controls.is_empty() => all.insert(0, self.keys_entry()),
            "s4" => all.extend(self.starts_entry()),
            _ => {}
        }
        all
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
        let (places, open) = (self.option_places(), self.open_place());
        let (finding, changed) = (self.finding(), self.at.options.changed);
        let (entries, none) = match () {
            _ if finding => (self.found_options(), NO_HITS),
            _ if changed => (self.changed_options(), ("options-unchanged", "options-unchanged-text")),
            _ => (self.tried_last(self.place_entries(&open), "tries-band"), NO_HITS),
        };
        let game = self.world.over.map_or(String::new(), |g| self.t(&format!("game-{}", tag(g))));
        let p = self.with_tries(self.options_page("options", "options", entries, none).note(&game));
        // (one more while somebody types or looks at what is changed, so that it says what the list is)
        let mut names: Vec<String> = places.iter().map(|p| p.1.clone()).collect();
        let at = if finding || changed { names.len() } else { places.iter().position(|p| p.0 == open).unwrap_or(0) };
        if finding || changed {
            names.push(self.t(if finding { "options-found" } else { "options-changed" }));
        }
        let heads = places.iter().enumerate().filter_map(|(n, p)| Some((n, p.2.as_deref()?.into()))).collect();
        let p = p.with("tabs", Body::Pick(Pick { tabs: true, heads, ..self.pick("category", "options-category", names, at) })).opening("category");
        let mut more: Vec<Item> = self.to_help().into_iter().chain([self.small("sources", "sources", None)]).collect();
        let rest = self.options_rest();
        if self.is_drawn() && self.has_profile() {
            more.push(self.small("profile", "profile-and-friends", None));
            more.extend((!rest.is_empty()).then(|| self.small("behind:options-rest", "presets-other", None)));
        } else {
            more.extend(rest);
        }
        p.with("more", self.small_items("options-more", more))
    }

    /// What is seldom needed beside the settings.
    fn options_rest(&self) -> Vec<Item> {
        let presets = (!self.world.presets.is_empty()).then(|| self.small("presets", "presets", None));
        presets.into_iter().chain(self.to_minds()).collect()
    }

    pub(crate) fn options_rest_sheet(&self) -> Option<Page> {
        let rest = self.options_rest();
        let first = rest.first()?.id;
        Some(Page::new("behind", "behind", &self.t("options")).with("act", self.small_items("options-rest", rest)).first(first))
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
            let whose = |o: &Opt| if one || self.is_for_all(&o.games) { (0, String::new()) } else { (1, Menu::badges(&o.games.iter().copied().filter(|g| self.world.offers(tag(*g))).collect::<Vec<_>>())) };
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
                if let Some(group) = self.option_places().into_iter().nth(*n).map(|p| p.0) {
                    let loud = std::mem::take(&mut self.at.options.loud);
                    self.at.options = Options { group, loud, ..Options::default() };
                }
            }
            (What::Press, "category") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Switch(on), "strict") => self.be_strict(*on),
            (What::Switch(on), "strict-campaigns") => self.choose_campaign_preset(if *on { wusel_options::VANILLA } else { self.usual_for_campaigns() }),
            // (the line can be set at once, and what was looked for is still there)
            (What::Press, _) if name.starts_with("try:") => self.set_option(ui, "experimental", 1),
            (What::Press, _) if name.starts_with("at-match:") => self.open(ui, if self.world.setup.is_some() { "free" } else { "maps" }),
            (What::Press, "changes") => (self.at.options.changed, self.at.options.text) = (true, String::new()),
            (What::Press, _) if name.starts_with("values:") => self.show_numbers_of(ui, &name[7..]),
            (w, _) if name.starts_with("all:") => self.turn_together(ui, &name[4..], w),
            (What::Press, _) if name.starts_with("topic:") => self.open_topic(ui, &name[6..]),
            (What::Text(t), "search") => self.at.options.text = t.clone(),
            (What::Press, "install") => self.out(Out::Install),
            (What::Press, "places") => self.open(ui, "places"),
            (What::Press, "report") => self.out(Out::AskReport),
            (What::Press, "report-waiting") => self.over(ui, None, Place::Center, Over::ReportWaiting),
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
                // (two games it needs have to be bought)
                if name == "opt:view_3d" && matches!(&*id, "s2-10th" | "s4") { self.sell_solid(ui, &id) } else { self.show_source(ui, &id) }
            }
            (What::Press, _) if name.starts_with("give-up:") => {
                if let Ok(player) = name["give-up:".len()..].parse() {
                    self.ask_give_up(ui, player);
                }
            }
            (What::Choose(n), "opt:menu") if self.world.options.iter().any(|o| self.is_menu(o)) => self.choose_menu(ui, *n),
            (What::Choose(n), super::graphics::LINE) => self.choose_graphics(ui, *n),
            (What::Press, _) if name.starts_with("mute:") => self.turn_sound(ui, &name[5..]),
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
        // (each game has a group of its own)
        let offered = |c: &&Control| c.group.strip_prefix("keys-").is_none_or(|t| self.world.offers(t));
        for c in self.world.controls.iter().filter(offered) {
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
            // (our own menus choose both from a list: the group, and beside it for what)
            let drawn = self.is_drawn();
            p = p.with(if drawn { "group" } else { "tabs" }, Body::Pick(Pick { tabs: !drawn, ..self.pick("group", "", names, at) })).opening("group");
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

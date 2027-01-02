// SPDX-License-Identifier: GPL-3.0-or-later

//! Thousands of presets: what is known about each, which of them are shown and in what order, the few
//! that arrows go through, and the page that chooses one.

use super::List;
use crate::{
    menu::{Menu, Over},
    out::Out,
    words::plain,
    world::*,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    rc::Rc,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use wusel_catalog::fold;
use wusel_input::action::Action;
use wusel_options::{BUILTIN, VANILLA, VANILLA_PLUS, balances::{self, Balance, Family}, former, in_order, originals, short_list, working};
use wusel_ui::{
    node::{Id, Sign},
    page::*,
    ui::{Event, Place, Ui, What},
};

/// What the pages say about a preset, kept with it until it changes: nobody wants to wait while they
/// type into the search. (A world is made by a thread of its own.)
#[derive(Default)]
pub struct Kept(RefCell<Option<Arc<Facts>>>);

impl Clone for Kept {
    /// (whoever makes a copy is about to change it)
    fn clone(&self) -> Kept {
        Kept::default()
    }
}

impl PartialEq for Kept {
    fn eq(&self, _: &Kept) -> bool {
        true
    }
}

impl std::fmt::Debug for Kept {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("…")
    }
}

impl Kept {
    pub(crate) fn forget(&self) {
        self.0.take();
    }
}

pub(crate) struct Facts {
    /// For which language: [`Menu::said`].
    said: u32,
    /// Its place among the others.
    key: String,
    name: Arc<str>,
    /// What it is: "Original with 12 changes, 3 numbers of III".
    line: Arc<str>,
    /// Name, author and groups, without accents.
    who: String,
    /// The names of what it changes.
    what: String,
    /// One bit for each of `TAGS`, for changes that are about some games only.
    games: u8,
}

/// The same for all presets of a language.
#[derive(Default)]
pub(crate) struct Known {
    said: u32,
    /// Of every option by its key: its name without accents, and its games.
    options: HashMap<String, (String, u8)>,
    lines: HashMap<String, Arc<str>>,
}

/// The built-in preset that is exactly the original. A switch among the options stands for it
/// (`Menu::be_strict`): in lists it is only where it counts or has a star, and one step further.
pub(crate) fn is_strict(p: &Preset) -> bool {
    p.built_in && p.id == BUILTIN[VANILLA]
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Which {
    #[default]
    All,
    BuiltIn,
    Starred,
    Used,
    Own,
    Received,
    /// Every version of the balances that others made, and the original.
    Versions,
    Deleted,
}

impl Which {
    const ALL: [Which; 8] = [Which::All, Which::BuiltIn, Which::Starred, Which::Used, Which::Own, Which::Received, Which::Versions, Which::Deleted];

    /// The one with this number.
    pub(crate) fn of(n: usize) -> Which {
        Which::ALL.get(n).copied().unwrap_or_default()
    }

    fn key(self) -> &'static str {
        match self {
            Which::All => "presets-all",
            Which::BuiltIn => "presets-built-in",
            Which::Starred => "presets-starred",
            Which::Used => "presets-used",
            Which::Own => "presets-own",
            Which::Received => "presets-received",
            Which::Versions => "presets-versions",
            Which::Deleted => "presets-deleted",
        }
    }

    fn has(self, p: &Preset) -> bool {
        match self {
            Which::Deleted => true,
            Which::All => !p.stays || p.mark.star,
            Which::BuiltIn => p.built_in && !p.stays,
            Which::Versions => p.stays || is_strict(p),
            Which::Starred => p.mark.star,
            Which::Used => p.mark.used > 0,
            Which::Own => !p.built_in && !p.mark.received,
            Which::Received => !p.built_in && p.mark.received,
        }
    }
}

/// Which presets a list shows.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub which: Which,
    /// Only those in this group of the player's; empty: all.
    pub group: String,
    /// 0: by name, 1: used last, 2: the newest.
    pub order: usize,
    /// 1 to 3: only those made from this built-in one.
    pub base: usize,
    /// Only those that change something in this game; empty: all.
    pub game: String,
}

#[derive(Default)]
pub struct Chooser {
    pub list: List,
    pub shown: Shown,
    /// Not to use it: the page `presets` compares another one with it.
    pub compares: bool,
    /// Only those at hand, and a way to all of them.
    pub few: bool,
    /// Only for the rules of the match that is being arranged.
    pub rules: bool,
}

fn games_of(tags: impl Iterator<Item = &'static str>) -> u8 {
    tags.filter_map(|t| super::TAGS.iter().position(|x| *x == t)).fold(0, |all, n| all | 1 << n)
}

/// Seconds since 1970.
pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

impl Menu {
    // ---- one preset ----

    /// What people call it.
    pub(crate) fn preset_name(&self, p: &Preset) -> String {
        match working(&p.id).or_else(|| former(&p.id)) {
            _ if p.built_in => self.built_in_name(&p.id),
            Some(built_in) => self.tw("preset-own", &[("name", &self.built_in_name(built_in))]),
            None => self.own_name(&p.name),
        }
    }

    /// The same where there are only a few to choose from: what somebody changed is theirs, whatever it
    /// was made from (its line says that).
    pub(crate) fn short_name(&self, p: &Preset) -> String {
        if working(&p.id).is_some() { self.t("preset-mine") } else { self.preset_name(p) }
    }

    /// What somebody calls their own. The one of the first start has its name in the language of that
    /// day: everybody reads it in theirs.
    pub(super) fn own_name(&self, name: &str) -> String {
        originals(name).map_or_else(|| name.into(), |rest| self.t("manner-old") + rest)
    }

    pub(crate) fn built_in_name(&self, id: &str) -> String {
        match balances::of(id) {
            Some((b, stays)) => self.balance_name(b, stays),
            None => self.t(&format!("preset-{id}")),
        }
    }

    /// "Wusel (Preseason) 4.0.6". `dated`: and from when it is, because there may be two with this name.
    pub(crate) fn balance_name(&self, b: &Balance, dated: bool) -> String {
        let name = self.t(&format!("preset-{}", b.family.tag()));
        let words = if b.version.is_empty() { name } else { format!("{name} {}", b.version) };
        let since = || self.preset_at(&b.id()).map_or(&b.date, |n| &self.world.presets[n].since);
        if dated { format!("{words}, {}", since()) } else { words }
    }

    /// What a preset is made from: a balance that others made, or one of the three.
    pub(crate) fn base_name(&self, p: &Preset) -> String {
        match balances::chosen(&p.numbers) {
            Some(b) => self.balance_name(b, false),
            None => self.t(&format!("preset-{}", BUILTIN[p.base.min(2)])),
        }
    }

    /// A few words about a built-in one.
    pub(super) fn short_text(&self, p: &Preset) -> String {
        match balances::of(&p.id) {
            Some((_, true)) => self.t("preset-stays"),
            _ => self.t(&format!("preset-{}-short", p.id)),
        }
    }

    /// One line about it.
    pub(crate) fn preset_text(&self, p: &Preset) -> String {
        self.facts(p).line.to_string()
    }

    fn facts(&self, p: &Preset) -> Arc<Facts> {
        if let Some(f) = p.facts.0.borrow().as_ref().filter(|f| f.said == self.said) {
            return f.clone();
        }
        let mut known = self.shelf.borrow_mut();
        let there = self.world.options.iter().filter(|o| o.presets.is_some());
        if known.said != self.said || known.options.len() != there.clone().count() {
            let games = |o: &Opt| if o.games.len() == super::TAGS.len() { 0 } else { games_of(o.games.iter().map(|g| tag(*g))) };
            let options = there.map(|o| (o.key.clone(), (fold(&self.option_name(o)), games(o)))).collect();
            *known = Known { said: self.said, options, lines: HashMap::new() };
        }
        let (mut what, mut options, mut games) = (String::new(), 0, 0);
        for (name, of) in p.values.keys().filter_map(|k| known.options.get(k)) {
            what.push_str(name);
            what.push('\n');
            options += 1;
            games |= of;
        }
        games |= games_of(super::TAGS.into_iter().filter(|t| p.numbers.contains_key(*t)));
        let line = if let (true, Some((b, stays))) = (p.built_in, balances::of(&p.id)) {
            let what = self.t(&format!("preset-{}-desc", b.family.tag()));
            let since = self.tw("preset-since", &[("date", &p.since)]);
            [what, since].into_iter().chain(stays.then(|| self.t("preset-stays"))).collect::<Vec<_>>().join(" ").into()
        } else if p.built_in {
            self.t(&format!("preset-{}-desc", p.id)).into()
        } else {
            let numbers = p.numbers.iter().map(|(game, c)| (game.as_str(), balances::own_changes(c)));
            let numbers: Vec<(&str, usize)> = numbers.filter(|n| n.1 > 0 && self.world.offers(n.0)).collect();
            let key = format!("{} {} {options} {numbers:?}", p.base, balances::chosen(&p.numbers).map_or(0, |b| b.number));
            known.lines.entry(key).or_insert_with(|| self.preset_line(self.base_name(p), options, &numbers).into()).clone()
        };
        let by = if p.author.is_empty() { String::new() } else { self.tw("preset-by", &[("name", &p.author)]) };
        let name = self.preset_name(p);
        let mut who = fold(&name);
        let mine = working(&p.id).map(|_| self.t("preset-mine"));
        for more in std::iter::once(&p.author).chain(&p.mark.groups).chain(&mine).filter(|t| !t.is_empty()) {
            who.push('\n');
            who.push_str(&fold(more));
        }
        // (the name that these balances had before: whoever looks for it finds them)
        if balances::of(&p.id).is_some_and(|(b, _)| b.family != Family::Community) {
            who.push_str("\nubo");
        }
        // (and the one that Original had)
        if working(&p.id).unwrap_or(&p.id) == BUILTIN[VANILLA_PLUS] {
            who.push('\n');
            who.push_str(&fold(&self.t("preset-vanilla-plus-before")));
        }
        let line = if by.is_empty() { line } else { Menu::line(&[&line, &by]).into() };
        let f = Arc::new(Facts { said: self.said, key: in_order(&fold(&name)), name: name.into(), line, who, what, games });
        p.facts.0.replace(Some(f.clone()));
        f
    }

    fn preset_line(&self, base: String, options: usize, numbers: &[(&str, usize)]) -> String {
        if options == 0 && numbers.is_empty() {
            return self.tw("preset-like", &[("base", &base)]);
        }
        let first = if options == 0 { base } else { self.tw("preset-changes", &[("base", &base), ("n", &options.to_string())]) };
        let numbers = numbers.iter().map(|(game, n)| {
            let name = if super::TAGS.contains(game) { badge(game) } else { game };
            self.tw("preset-numbers", &[("n", &n.to_string()), ("game", name)])
        });
        std::iter::once(first).chain(numbers).collect::<Vec<_>>().join(", ")
    }

    // ---- which ones ----

    /// For everything, or for the match that is arranged on the page where presets are chosen now.
    fn counts(&self, p: &Preset) -> bool {
        let rules = self.at.preset.rules && self.page() == "preset";
        self.world.presets.get(self.world.preset).is_some_and(|x| x.id == p.id) || rules && self.rules_in_use() == p.id
    }

    /// Those that `shown` and the words of a search leave.
    pub(crate) fn shelf(&self, shown: &Shown, text: &str) -> Vec<(&Preset, Arc<Facts>)> {
        let find = fold(text);
        let words: Vec<&str> = find.split_whitespace().collect();
        let game = super::TAGS.iter().position(|t| *t == shown.game).map(|n| 1u8 << n);
        let from = if shown.which == Which::Deleted { &self.world.deleted } else { &self.world.presets };
        let mut all: Vec<(&Preset, Arc<Facts>)> = from
            .iter()
            // (a search goes through all of them)
            .filter(|p| !words.is_empty() || !matches!(shown.which, Which::All | Which::BuiltIn) || !is_strict(p) || p.mark.star || self.counts(p))
            .filter(|p| (shown.which.has(p) || shown.which == Which::All && !words.is_empty()) && (shown.group.is_empty() || p.mark.groups.contains(&shown.group)))
            .filter(|p| shown.base == 0 || p.base + 1 == shown.base)
            .map(|p| (p, self.facts(p)))
            .filter(|(_, f)| game.is_none_or(|g| f.games & g != 0) && words.iter().all(|w| f.who.contains(w) || f.what.contains(w)))
            .collect();
        let newest = |time: fn(&Mark) -> u64, all: &mut Vec<(&Preset, Arc<Facts>)>| {
            all.sort_by(|a, b| time(&b.0.mark).cmp(&time(&a.0.mark)).then_with(|| a.1.key.cmp(&b.1.key)));
        };
        match shown.order {
            // (they are in the order they were deleted in)
            _ if shown.which == Which::Deleted => {}
            1 => newest(|m| m.used, &mut all),
            2 => newest(|m| m.added, &mut all),
            // the three first, in their order
            _ => all.sort_by(|a, b| b.0.built_in.cmp(&a.0.built_in).then_with(|| if a.0.built_in { a.0.base.cmp(&b.0.base) } else { a.1.key.cmp(&b.1.key) })),
        }
        all
    }

    /// Something that explains why a search found this one, unless its name does.
    fn why_found(&self, p: &Preset, f: &Facts, words: &[&str]) -> Option<String> {
        let word = words.iter().find(|w| !f.who.contains(**w))?;
        let changed = self.world.options.iter().filter(|o| p.values.contains_key(&o.key));
        let o = changed.into_iter().find(|o| fold(&self.option_name(o)).contains(word))?;
        Some(format!("{}: {}", self.option_name_in(o, &o.games), self.value_name(o, p.value(o))))
    }

    /// The rows of a list. `picked`: those with these ids have a sign instead of the one in use.
    pub(crate) fn preset_items(&self, name: &'static str, l: &List, shown: &Shown, picked: Option<&std::collections::BTreeSet<String>>) -> Items {
        let find = fold(&l.text);
        let words: Vec<&str> = find.split_whitespace().collect();
        let of_rules = name == "preset-choice" && self.at.preset.rules;
        let used = if of_rules { self.rules_in_use() } else { self.world.presets.get(self.world.preset).map_or(String::new(), |p| p.id.clone()) };
        let mut items = self.kept(name, l, || {
            let all = self.shelf(shown, &l.text).into_iter().filter(|(p, _)| picked.is_none() || !p.built_in);
            let row = |(p, f): (&Preset, Arc<Facts>)| {
                let used = p.id == used && shown.which != Which::Deleted;
                let sign = match picked {
                    Some(ids) => ids.contains(&p.id).then_some(Sign::Check),
                    None if used => Some(Sign::Check),
                    None => p.mark.star.then_some(Sign::Star),
                };
                let in_use = if used { self.t("preset-in-use") } else { String::new() };
                let why = self.why_found(p, &f, &words).unwrap_or_default();
                // (a line has no room for all there is to say about them)
                let short = p.built_in.then(|| self.short_text(p));
                let line = short.as_deref().unwrap_or(&f.line);
                let note: Rc<str> = if in_use.is_empty() && why.is_empty() { line.into() } else { Menu::line(&[&in_use, &why, line]).into() };
                Item { sign, note, name: Rc::from(&*f.name), pic: self.preset_picture(p), ..Item::new(self.id(&format!("preset:{}", p.id)), "") }
            };
            all.map(row).collect()
        });
        // letters to jump to
        items.sorted = shown.order == 0 && !matches!(shown.which, Which::Used | Which::Deleted);
        items
    }

    /// The groups there is something in, and which one is shown.
    pub(crate) fn preset_tabs(&self, shown: &Shown, deleted: bool) -> (Pick, Vec<Which>) {
        let there = |w: &Which| match w {
            Which::All => true,
            Which::Deleted => deleted && !self.world.deleted.is_empty(),
            w => *w == shown.which || self.world.presets.iter().any(|p| w.has(p)),
        };
        let all: Vec<Which> = Which::ALL.into_iter().filter(there).collect();
        let at = all.iter().position(|w| *w == shown.which).unwrap_or(0);
        (Pick { tabs: true, ..self.pick("which", "", all.iter().map(|w| self.t(w.key())).collect(), at) }, all)
    }

    // ---- groups of the player's ----

    pub(crate) fn preset_groups(&self) -> Vec<String> {
        let all = self.world.presets.iter().flat_map(|p| &p.mark.groups);
        let sorted: BTreeMap<String, &String> = all.map(|g| (fold(g) + g, g)).collect();
        sorted.into_values().cloned().collect()
    }

    /// The line that leaves only one of them. Its name opens a list: there may be many.
    pub(crate) fn group_filter(&self, shown: &Shown) -> Option<Entry> {
        let groups = self.preset_groups();
        if groups.is_empty() {
            return None;
        }
        let at = groups.iter().position(|g| *g == shown.group).map_or(0, |n| n + 1);
        let names = std::iter::once(self.t("presets-any-group").into()).chain(groups.iter().map(|g| g.as_str().into())).collect();
        let entry = Entry::new(self.id("filter:group"), &self.t("presets-group"), "", Value::Choice { names, at });
        Some(Entry { changed: at > 0, ..entry })
    }

    pub(crate) fn group_at(&self, n: usize) -> String {
        n.checked_sub(1).and_then(|n| self.preset_groups().get(n).cloned()).unwrap_or_default()
    }

    // ---- the few that arrows go through ----

    /// Numbers of presets: Original, Wusel, the balances that are played, those with a star, and one of the player's own, which is
    /// the one that counts or the one that did last. Vanilla is there while it counts. All others are one
    /// step further, on the page that chooses one.
    pub(crate) fn presets_at_hand(&self) -> Vec<usize> {
        let (all, now) = (&self.world.presets, self.world.preset);
        let marks: Vec<(&str, bool, &Mark)> = all.iter().map(|p| (p.name.as_str(), p.built_in && !p.stays, &p.mark)).collect();
        let mut few = short_list(&marks, now);
        let own = few.iter().copied().filter(|n| !all[*n].built_in && !all[*n].mark.star);
        let own = own.max_by_key(|n| (*n == now, all[*n].mark.used));
        let first = |p: &Preset| p.built_in && !p.stays && !is_strict(p);
        few.retain(|n| *n == now || Some(*n) == own || all[*n].mark.star || first(&all[*n]));
        few
    }

    /// Arrows through a few, and all of them behind the name.
    pub(crate) fn preset_pick(&self) -> Pick {
        let few = self.presets_at_hand();
        let names = few.iter().map(|n| self.short_name(&self.world.presets[*n])).collect();
        let at = few.iter().position(|n| *n == self.world.preset).unwrap_or(0);
        let pick = self.pick("preset", "preset-word", names, at);
        match (&self.world.preset_fixed, self.world.presets.get(self.world.preset)) {
            (Some(why), _) => Pick { help: why.as_str().into(), names: vec![pick.names[pick.at].clone()], at: 0, ..pick },
            (_, Some(p)) => Pick { help: self.preset_text(p).into(), ..pick },
            _ => pick,
        }
    }

    /// That control on a page, if there is anything to choose.
    pub(crate) fn with_preset(&self, p: Page) -> Page {
        if self.world.presets.is_empty() {
            return p;
        }
        let p = p.with("preset", Body::Pick(self.preset_pick()));
        if self.world.preset_fixed.is_none() { p.opening("preset") } else { p }
    }

    /// Somebody pressed one of its arrows.
    pub(crate) fn step_preset(&mut self, n: usize) {
        if let Some(n) = self.presets_at_hand().get(n) {
            self.use_preset(*n);
        }
    }

    /// Choose one of all.
    pub(crate) fn choose_preset(&mut self, ui: &mut Ui, compares: bool) {
        if self.world.preset_fixed.is_some() && !compares {
            return;
        }
        let c = &mut self.at.preset;
        let chosen = self.world.presets.get(self.world.preset).map_or(String::new(), |p| format!("preset:{}", p.id));
        (c.compares, c.few, c.rules, c.list) = (compares, !compares, false, List { chosen, ..List::default() });
        self.open(ui, "preset");
    }

    // ---- the page that chooses one ----

    pub(crate) fn preset_page(&self) -> Page {
        let c = &self.at.preset;
        if c.few {
            return if c.rules { self.rules_page(&c.list) } else { self.few_presets(&c.list) };
        }
        let items = self.preset_items("preset-choice", &c.list, &c.shown, None);
        let title = match () {
            _ if c.rules => "rules-word",
            _ if c.compares => "preset-compare",
            _ => "preset-choose",
        };
        let mut p = Page::new("preset", "preset", &self.t(title));
        let seen = self.seen_row(&items, &c.list).and_then(|n| Some((self.preset_named(&n)?, n)));
        match seen {
            Some((x, name)) => {
                let first = items.chosen.map_or(Id::NONE, |n| items.items[n].id);
                let story = self.story_of_rules(&name).filter(|_| c.rules);
                p = p.with("list", Body::Items(items)).with("story", story.unwrap_or_else(|| self.preset_story(x, None))).first(first);
            }
            None => p = p.with("story", self.empty("no-hits", "no-hits-text")).first("search"),
        }
        let (tabs, all) = self.preset_tabs(&c.shown, false);
        if all.len() > 1 {
            p = p.with("tabs", Body::Pick(tabs));
        }
        p = p.with("search", self.search("search", &c.list.text, "search"));
        if let Some(group) = self.group_filter(&c.shown) {
            p = p.with("filter", Body::Options(vec![group].into())).opening("filter:group");
        }
        if !c.compares {
            p = p.with("more", self.small_items("preset-more", vec![self.small("balance", "balance", None), self.small("presets", "presets-manage", None), self.small("paste", "preset-paste", None)]));
        }
        p.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    /// What most people choose from. All others are behind one button.
    fn few_presets(&self, l: &List) -> Page {
        let items = self.kept("preset-few", l, || {
            let row = |n: usize| {
                let p = &self.world.presets[n];
                let used = n == self.world.preset;
                let sign = if used { Some(Sign::Check) } else { p.mark.star.then_some(Sign::Star) };
                let line = if p.built_in { self.short_text(p) } else { self.preset_text(p) };
                let in_use = if used { self.t("preset-in-use") } else { String::new() };
                let note = Menu::line(&[&in_use, &line]);
                Item { sign, note: note.into(), ..Item::new(self.id(&format!("preset:{}", p.id)), &self.short_name(p)) }
            };
            self.presets_at_hand().into_iter().map(row).collect()
        });
        let first = items.chosen.map_or(Id::NONE, |n| items.items[n].id);
        let seen = self.seen_row(&items, l).and_then(|n| self.preset_named(&n));
        let mut p = Page::new("preset", "preset", &self.t("preset-choose")).with("list", Body::Items(items)).first(first);
        if let Some(x) = seen {
            p = p.with("story", Body::Story { title: self.short_name(x).into(), text: self.preset_differences(x, None).into(), pic: None });
        }
        p.with("more", self.small_items("preset-more", vec![self.small("all-presets", "presets-every", None)]))
            .with("help", Body::Explain(2))
            .hint(Action::Confirm, &self.t("hint-choose"))
    }

    pub(crate) fn preset_story(&self, p: &Preset, with: Option<&Preset>) -> Body {
        Body::Story { title: self.preset_name(p).into(), text: self.preset_differences(p, with).into(), pic: self.preset_picture(p) }
    }

    pub(crate) fn on_preset(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Text(t), "search") => self.at.preset.list.text = t.clone(),
            (What::Choose(n), "which") => {
                let (_, all) = self.preset_tabs(&self.at.preset.shown, false);
                self.at.preset.shown.which = all.get(*n).copied().unwrap_or_default();
            }
            (What::Choose(n), "filter:group") => self.at.preset.shown.group = self.group_at(*n),
            (What::Press, "filter:group") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Press, "paste") => self.out(Out::Paste),
            (What::Press, "balance") => self.open_balance(ui),
            (What::Press, "all-presets") => {
                self.at.preset.few = false;
                self.refresh(ui);
                // on the one that counts, as when a page opens (not on the button that is here now)
                let items = self.preset_items("preset-choice", &self.at.preset.list, &self.at.preset.shown, None);
                if let Some(n) = items.chosen {
                    ui.focus(e.seat, "preset-choice", n);
                    ui.focus(e.seat, items.items[n].id, 0);
                }
            }
            (What::Press, _) if self.at.preset.rules && self.on_rules(name) => self.back(ui),
            (What::Press, _) if name.starts_with("preset:") => {
                let Some(n) = self.preset_at(&name[7..]) else { return };
                if self.at.preset.compares {
                    self.at.presets.compare = self.world.presets[n].id.clone();
                } else {
                    self.use_preset(n);
                }
                self.back(ui);
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Bold where it is not as in the other one.
    pub(crate) fn difference(name: &str, there: &str, here: &str) -> String {
        format!("{}: {} → *{}*", plain(name), plain(there), plain(here))
    }
}

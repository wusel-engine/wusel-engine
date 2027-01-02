// SPDX-License-Identifier: GPL-3.0-or-later

//! Random maps. The generator describes its settings ([`Dial`]); this page
//! only shows them: first the few that the page of Settlers IV has, too, all
//! others behind "more".

use crate::{
    memory::{BEGINNING, SEED},
    menu::{Menu, Over, Question, Then},
    out::Out,
    words::plain,
    world::*,
};
use std::collections::{BTreeMap, BTreeSet};
use wusel_input::action::Action;
use wusel_match::GameId;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

#[derive(Default)]
pub struct Workshop {
    /// 0: the basics; from 1 on the groups of all other settings.
    pub group: usize,
    pub recipe: Recipe,
    /// Settings that "surprise me" leaves alone although it usually does not,
    /// or the other way round.
    pub locks: BTreeSet<String>,
    pub seen: super::seen::Seen<Recipe>,
    /// The sheet with the locks is asked for.
    pub locking: bool,
    /// Opened from the editor.
    pub for_editor: bool,
}

/// The settings of the page "symmetry": how parts of the land repeat, and how often all of it is
/// there.
const SYMMETRY: [&str; 4] = ["symmetry", "tiles_across", "tiles_down", "tiles_mirrored"];

/// What the page begins with, in this order (`symmetry`: the line that opens its page, `seed`: the
/// name of the map). A game need not have all of them.
const BASICS: [&str; 8] = ["size", "world_size", "water", "symmetry", "richness", "seed", "players", "teams"];

fn is_basic(d: &Dial) -> bool {
    BASICS.contains(&&*d.id) || SYMMETRY.contains(&&*d.id)
}

const SYLLABLES: [&str; 24] = [
    "al", "bo", "dan", "el", "fi", "gor", "hu", "il", "ka", "lo", "mir", "na", "ol", "pe", "ru", "sel", "ta", "ul", "ven", "wu", "yr",
    "zo", "tha", "bri",
];

impl Menu {
    /// Easier to read out than a number.
    pub(crate) fn new_seed(&mut self) -> String {
        let mut n = self.chance();
        let mut out = String::new();
        for _ in 0..4 {
            out.push_str(SYLLABLES[(n % 24) as usize]);
            n /= 24;
        }
        format!("{out}{}", n % 100)
    }

    /// The groups of the settings that do not stand among the basics.
    fn groups(&self) -> Vec<&str> {
        let mut all: Vec<&str> = Vec::new();
        for d in self.world.generator.dials.iter().filter(|d| !is_basic(d)) {
            if !all.contains(&d.group.as_str()) {
                all.push(&d.group);
            }
        }
        all
    }

    /// Games there are random maps for.
    pub(crate) fn games_with_maps(&self) -> Vec<GameId> {
        self.own_first(self.world.generator.games.iter().copied())
    }

    /// Whoever asked for a random map of a game gets the settings for that game.
    pub(crate) fn generator_for(&mut self, game: GameId) {
        let r = self.at.generator.recipe.clone();
        if r.game != game && self.games_with_maps().contains(&game) {
            self.at.generator.group = 0;
            self.out(Out::OtherGame(r, game));
        }
    }

    pub(crate) fn set_dial(&mut self, id: &str, to: Setting) {
        if self.dial(id).is_some() {
            self.change_recipe(|r| _ = r.values.insert(id.into(), to));
        }
    }

    pub(crate) fn setting(&self, d: &Dial) -> Setting {
        self.at.generator.recipe.values.get(&d.id).cloned().unwrap_or_else(|| d.usual.clone())
    }

    /// First visit: as last time with a new seed, or the usual values.
    pub(crate) fn start_generator(&mut self) {
        let games = &self.world.generator.games;
        let Some(game) = self.own_first(games.iter().copied()).first().or(games.first()).copied() else { return };
        if self.at.generator.recipe.seed.is_empty() {
            let games = self.games_with_maps();
            // (the values that everybody found here once are nobody's choice)
            let memory = &self.world.memory.random;
            let former = |r: &Recipe| memory.beginning < BEGINNING && self.world.generator.former.contains(&r.values);
            let last = memory.recipe.clone().filter(|r| games.contains(&r.game) && !former(r));
            let pinned = |r: &Recipe| self.at.generator.locks.contains(SEED) && !r.seed.is_empty();
            self.at.generator.recipe = match last {
                Some(r) if pinned(&r) => r,
                // (what a new generator can do better is for new maps)
                Some(r) => Recipe { seed: self.new_seed(), version: 0, ..r },
                None => Recipe { game, seed: self.new_seed(), values: self.usual_values(), ..Recipe::default() },
            };
            self.generate();
        } else if self.at.keyed.shown {
            self.generate();
        }
    }

    fn usual_values(&self) -> BTreeMap<String, Setting> {
        self.world.generator.dials.iter().map(|d| (d.id.clone(), d.usual.clone())).collect()
    }

    fn is_kept(&self, d: &Dial) -> bool {
        d.kept != self.at.generator.locks.contains(&d.id)
    }

    pub(crate) fn generate(&mut self) {
        let r = self.at.generator.recipe.clone();
        self.at.keyed.shown = false;
        self.out(Out::Generate(r));
    }

    fn change_recipe(&mut self, f: impl FnOnce(&mut Recipe)) {
        let mut r = self.at.generator.recipe.clone();
        f(&mut r);
        self.recipe(r);
    }

    /// What shows another random map, and the one before it again.
    pub(crate) fn other_maps(&self, before: bool) -> [Item; 2] {
        let next = self.small("reseed", "reseed", Some(Sign::Dice));
        let former = self.small_if(before, "undo", "map-before", Some(Sign::Left));
        [Item { key: Some(Action::NextMap), ..next }, Item { key: Some(Action::PreviousMap), ..former }]
    }

    /// Another recipe, chosen by the client. It is asked for a picture of it.
    pub fn recipe(&mut self, r: Recipe) {
        let g = &mut self.at.generator;
        if g.recipe != r {
            g.seen.leave(std::mem::replace(&mut g.recipe, r));
            self.generate();
        }
    }

    fn is_changed(&self, d: &Dial) -> bool {
        self.setting(d) != d.usual
    }

    pub(crate) fn dial_entry(&self, d: &Dial) -> Entry {
        let now = self.setting(d);
        let value = match (&d.kind, &now) {
            (DialKind::Switch, s) => Value::Switch(*s == Setting::On(true)),
            (DialKind::Choice(all), s) => {
                let at = all.iter().position(|c| matches!(s, Setting::Name(n) if *n == c.id)).unwrap_or(0);
                Value::Choice { names: all.iter().map(|c| self.text(&c.text).into()).collect(), at }
            }
            (DialKind::Amount { from, to, step, unit }, s) => {
                let v = if let Setting::Number(n) = s { *n } else { *from };
                Value::Slider { v: v as f32, from: *from as f32, to: *to as f32, step: *step as f32, unit: unit.as_str().into() }
            }
        };
        Entry { changed: now != d.usual, ..Entry::new(self.id(&format!("dial:{}", d.id)), &self.text(&d.name), &self.text(&d.help), value) }
    }

    /// The same beside "surprise me": whether that leaves it alone.
    fn marked_entry(&self, d: &Dial) -> Entry {
        let e = self.dial_entry(d);
        if self.is_kept(d) { Entry { name: self.tw("dial-kept", &[("name", &e.name)]).into(), ..e } } else { e }
    }

    /// The few settings that everybody has in mind.
    fn basics(&self) -> Vec<Entry> {
        let g = &self.at.generator;
        let mut out = Vec::new();
        for id in BASICS {
            match id {
                "symmetry" if SYMMETRY.iter().any(|id| self.dial(id).is_some()) => out.push(self.symmetry_line()),
                "seed" => {
                    let seed = Value::Text { text: g.recipe.seed.as_str().into(), hint: self.t("seed-hint").into(), most: 24 };
                    out.push(Entry::new(self.id("seed"), &self.t("seed"), &self.t("seed-help"), seed));
                }
                _ => out.extend(self.dial(id).map(|d| self.dial_entry(d))),
            }
        }
        // (no marks at so few: they need the room)
        out.iter_mut().for_each(|e| e.changed = false);
        // (its maps are made anew from their key every time: nothing to work on in the editor)
        if !g.for_editor {
            out.extend(self.key_line(g.recipe.game));
        }
        out
    }

    /// Which of the ready recipes it is, or that it is none.
    fn template(&self) -> Option<Entry> {
        let w = &self.world.generator;
        let same = |v: &BTreeMap<String, Setting>| w.dials.iter().all(|d| self.setting(d) == *v.get(&d.id).unwrap_or(&d.usual));
        let at = w.presets.iter().position(|(_, v)| same(v));
        let mut names: Vec<_> = w.presets.iter().map(|(n, _)| self.text(&n.text).into()).collect();
        if names.is_empty() {
            return None;
        }
        if at.is_none() {
            names.push(self.t("own-settings").into());
        }
        let at = at.unwrap_or(names.len() - 1);
        Some(Entry::new(self.id("recipe"), &self.t("template"), &self.t("template-help"), Value::Choice { names, at }))
    }

    pub(crate) fn dial(&self, id: &str) -> Option<&Dial> {
        self.world.generator.dials.iter().find(|d| d.id == id)
    }

    fn times(&self, id: &str) -> i32 {
        self.dial(id).map_or(1, |d| if let Setting::Number(n) = self.setting(d) { n } else { 1 })
    }

    /// `Half a turn · 2 × 2`
    fn symmetry_line(&self) -> Entry {
        let mut now: Vec<String> = Vec::new();
        if let Some(d) = self.dial("symmetry")
            && let (DialKind::Choice(all), Setting::Name(n)) = (&d.kind, self.setting(d))
        {
            now.extend(all.iter().find(|c| c.id == n).map(|c| self.text(&c.text)));
        }
        let (across, down) = (self.times("tiles_across"), self.times("tiles_down"));
        if across * down > 1 || now.is_empty() {
            now.push(format!("{across} × {down}"));
        }
        let changed = SYMMETRY.iter().filter_map(|id| self.dial(id)).any(|d| self.is_changed(d));
        let line = Entry::new(self.id("symmetry"), &self.t("symmetry"), &self.t("symmetry-help"), Value::Press(now.join(" · ").into()));
        Entry { changed, ..line }
    }

    /// All kinds with a small picture of each, how often the land is repeated, and what comes out.
    pub(crate) fn symmetry(&self) -> Page {
        let (g, w) = (&self.at.generator, &self.world.generator);
        let mut p = Page::new("symmetry", "symmetry", &self.t("symmetry"));
        if let Some(d) = self.dial("symmetry")
            && let DialKind::Choice(all) = &d.kind
        {
            let now = self.setting(d);
            let item = |c: &Named| {
                // (what chance decides has no picture)
                let known = c.id != "auto";
                let pic = known.then(|| self.pic(Picture::Symmetry(tag(g.recipe.game).into(), c.id.clone()))).flatten();
                let i = Item::new(self.id(&format!("kind:{}", c.id)), &self.text(&c.text));
                Item { pic, sign: (!known).then_some(Sign::Dice), first: now == Setting::Name(c.id.clone()), ..i }
            };
            let list: Vec<Item> = all.iter().map(item).collect();
            let chosen = list.iter().position(|i| i.first);
            p = p.with("main", Body::Items(Items { chosen, ..Items::new("symmetries", list) }));
        }
        let mut lines = Vec::new();
        for d in SYMMETRY[1..].iter().filter_map(|id| self.dial(id)) {
            // (short words, and no marks: the picture needs the room)
            let key = match &*d.id {
                "tiles_across" => "repeat-across",
                "tiles_down" => "repeat-down",
                _ => "repeat-mirrored",
            };
            let mut e = Entry { name: self.t(key).into(), changed: false, ..self.dial_entry(d) };
            if let (DialKind::Amount { to, .. }, Setting::Number(now)) = (&d.kind, self.setting(d)) {
                // a little beyond what is chosen: the list grows with it
                let names = (1..=(now + 4).max(8).min(*to)).map(|n| n.to_string().into()).collect();
                e.value = Value::Choice { names, at: now.max(1) as usize - 1 };
            }
            lines.push(e);
        }
        let place = if p.parts.is_empty() { "main" } else { "rules" };
        p = p.with(place, Body::Options(lines.into()));
        let pic = (w.picture > 0).then(|| self.pic(Picture::Generated(w.picture))).flatten();
        let (across, down) = (self.times("tiles_across"), self.times("tiles_down"));
        let mut facts: Vec<String> = self.state(&w.state, "generating").into_iter().collect();
        facts.extend(w.facts.iter().map(|(a, b)| format!("{a}: {b}")).chain(w.notes.iter().cloned()));
        let story = Body::Story { title: format!("{across} × {down}").into(), text: plain(&facts.join("\n")).into(), pic };
        p = p.with("story", story);
        p.with("act", Body::Items(Items::new("symmetry-act", vec![self.main("done", "starts-done", Some(Sign::Check))]))).with("help", Body::Explain(2))
    }

    pub(crate) fn on_symmetry(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name.split_once(':')) {
            (What::Press, None) if name == "done" => self.back(ui),
            (What::Press, Some(("kind", id))) => {
                let id = id.to_string();
                self.change_recipe(|r| _ = r.values.insert("symmetry".into(), Setting::Name(id)));
            }
            (What::Choose(n), Some(("dial", id))) => {
                let (id, n) = (id.to_string(), *n as i32 + 1);
                self.change_recipe(|r| _ = r.values.insert(id, Setting::Number(n)));
            }
            _ => self.on_generator(ui, e, name),
        }
    }

    pub(crate) fn generator(&self) -> Page {
        let (g, w) = (&self.at.generator, &self.world.generator);
        let mut p = Page::new("generator", "generator", &self.t("generator")).code(self.id("seed"));
        if w.dials.is_empty() {
            return p.with("story", self.empty("generator-none", "generator-none-text"));
        }
        if self.is_page_of_four() && !g.for_editor {
            return self.our_random_of_four();
        }
        // (it is one of the tabs of the maps, or of those of the editor: never both)
        let ours = self.is_ours();
        let of_maps = if ours { !g.for_editor } else { self.comes_from("generator", "maps") };
        if of_maps
            && let Some(tabs) = self.map_folders(true)
        {
            p = p.with("folders", tabs);
        }
        let groups = self.groups();
        let at = g.group.min(groups.len());
        let basic = at == 0;
        if !groups.is_empty() {
            let mut names = vec![self.t("generator-basics")];
            // (their names come when somebody wants more than the basics)
            match basic && !ours {
                true => names.push(self.t("generator-more")),
                false => names.extend(groups.iter().map(|k| self.theirs(k))),
            }
            let groups = self.pick("group", "", names, at);
            // (ours has tabs for the pages only)
            p = if ours { p.with("kind", Body::Pick(groups)) } else { p.with("tabs", Body::Pick(Pick { tabs: true, ..groups })) };
        }
        // (behind "more" the map needs the room)
        let games = self.games_with_maps();
        if basic && games.len() > 1 {
            let at = games.iter().position(|x| *x == g.recipe.game).unwrap_or(0);
            let names = games.iter().map(|x| badge(tag(*x)).to_string()).collect();
            p = p.with("game", Body::Pick(Pick { tabs: true, ..self.pick("game", "", names, at) }));
        }
        let entries: Vec<Entry> = match basic {
            true => self.basics(),
            false => {
                let dials = w.dials.iter().filter(|d| !is_basic(d) && d.group == groups[at - 1]);
                self.template().filter(|_| at == 1).into_iter().chain(dials.map(|d| self.marked_entry(d))).collect()
            }
        };
        p = p.with("main", Body::Options(entries.into()));
        let mut lines = Vec::new();
        if let Some(s) = self.state(&w.state, "generating") {
            lines.push(s);
        }
        if g.recipe.sketch.is_some() && basic {
            lines.push(self.t("has-sketch"));
        }
        lines.extend(w.facts.iter().filter(|_| basic).map(|(a, b)| format!("{a}: {b}")));
        if let Some(f) = w.fairness {
            lines.push(self.tw("fairness", &[("part", &f.to_string())]));
        }
        let hidden = w.dials.iter().filter(|d| basic && !is_basic(d) && self.is_changed(d)).count();
        if hidden > 0 {
            lines.push(self.tw("generator-changed", &[("n", &hidden.to_string())]));
        }
        lines.extend(w.notes.iter().cloned());
        let pic = (w.picture > 0).then(|| self.pic(Picture::Generated(w.picture))).flatten();
        p = p.with("story", Body::Story { title: g.recipe.seed.as_str().into(), text: plain(&lines.join("\n")).into(), pic });
        let take = match (g.for_editor, ours) {
            (true, true) => "create",
            (true, false) => "generator-edit",
            (false, true) => "maps-take",
            (false, false) => "generator-take",
        };
        let mut act = vec![self.main("take", take, Some(Sign::Check))];
        act.extend(self.other_maps(!g.seen.is_first()));
        if !basic {
            act.insert(1, self.small("surprise", "surprise", Some(Sign::Dice)));
        }
        if g.recipe.sketch.is_some() {
            act.push(self.small("no-sketch", "no-sketch", Some(Sign::Rubber)));
        }
        p = p.with("act", Body::Items(Items::new("generator-act", act)));
        let lock = |id: &str, name: &str, on: bool| Entry::new(self.id(&format!("lock:{id}")), name, &self.t("lock-help"), Value::Switch(on));
        let seed = lock(SEED, &self.t("seed"), g.locks.contains(SEED));
        let locks = std::iter::once(seed).chain(w.dials.iter().map(|d| lock(&d.id, &self.text(&d.name), self.is_kept(d))));
        if g.locking {
            p = p.with("locks", Body::Options(locks.collect::<Vec<_>>().into()));
        }
        let mut more = Vec::new();
        if basic {
            // (a text is pasted on the page of templates: there is no room for both here)
            more.push(self.small("plans", "plans", Some(Sign::Star)));
            more.push(Item { help: self.t("copy-text-help").into(), ..self.small("copy", "key-copy", None) });
        } else {
            more.push(self.small("sketch", if g.recipe.sketch.is_some() { "sketch-more" } else { "sketch" }, Some(Sign::Brush)));
            more.push(self.small("locks", "locks", Some(Sign::Lock)));
        }
        more.push(self.small("reset", "reset", None));
        p.with("more", self.small_items("generator-more", more)).with("help", Body::Explain(2)).first("take")
    }

    pub(crate) fn on_generator(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        if self.is_page_of_four() && !self.at.generator.for_editor && self.on_our_random_of_four(ui, e, name) {
            return;
        }
        let of = |prefix: &str| name.strip_prefix(prefix).map(String::from);
        match (&e.what, name) {
            (What::Choose(n), "group") => self.at.generator.group = *n,
            (What::Choose(n), "recipe") => {
                if let Some((_, v)) = self.world.generator.presets.get(*n).cloned() {
                    let mut values = self.usual_values();
                    values.extend(v);
                    self.change_recipe(|r| (r.values, r.version) = (values, 0));
                }
            }
            (What::Choose(n), "folders") => self.take_folder(ui, *n, true),
            (What::Choose(n), "game") => {
                if let Some(game) = self.games_with_maps().get(*n).copied() {
                    self.generator_for(game);
                }
            }
            (What::Text(t), "seed") => {
                let t = t.trim().to_string();
                self.change_recipe(|r| r.seed = t);
            }
            (What::Press, "take") => {
                let r = self.at.generator.recipe.clone();
                self.world.memory.random.last = Some(r.clone());
                if self.at.generator.for_editor {
                    return self.out(Out::EditGenerated(r));
                }
                self.take_generated(r);
                self.open(ui, "free");
            }
            (What::Press, "surprise") => {
                let mut kept: BTreeSet<String> = self.world.generator.dials.iter().filter(|d| self.is_kept(d)).map(|d| d.id.clone()).collect();
                kept.extend(self.at.generator.locks.get(SEED).cloned());
                self.out(Out::Surprise(self.at.generator.recipe.clone(), kept));
            }
            (What::Press, "reseed") => {
                let now = self.at.generator.recipe.clone();
                let such = |r: &Recipe| Recipe { seed: now.seed.clone(), version: now.version, ..r.clone() } == now;
                if let Some(r) = self.at.generator.seen.on(&now, such) {
                    self.at.generator.recipe = r;
                    return self.generate();
                }
                let seed = self.new_seed();
                self.change_recipe(|r| (r.seed, r.version) = (seed, 0));
            }
            (What::Press, "plans") => self.show_plans(ui, true),
            (What::Press, "map-key") => {
                self.key_for(self.at.generator.recipe.game);
                self.follow(ui, e, name);
            }
            (What::Press, "symmetry") => _ = self.follow(ui, e, name),
            (What::Press, "locks") => {
                self.at.generator.locking = true;
                self.over(ui, None, Place::Center, Over::Behind("locks".into()));
            }
            (What::Press, "sketch") => {
                let r = self.at.generator.recipe.clone();
                self.out(Out::Sketch(r));
            }
            (What::Press, "no-sketch") => self.change_recipe(|r| r.sketch = None),
            (What::Press, "undo") => {
                let g = &mut self.at.generator;
                if let Some(r) = g.seen.back(g.recipe.clone()) {
                    g.recipe = r;
                    self.generate();
                }
            }
            (What::Press, "reset") => {
                let values = self.usual_values();
                self.change_recipe(|r| (r.values, r.version) = (values, 0));
            }
            (What::Press, "copy") => {
                let r = self.at.generator.recipe.clone();
                self.out(Out::CopyRecipe(r.clone()));
                self.is_copied(ui, super::key::Clip::Recipe(Some(Box::new(r))));
            }
            (What::Switch(on), _) if name.starts_with("lock:") => self.keep_dial(&name[5..], *on),
            // "details" on a setting: keep it
            (What::More, _) if name.starts_with("dial:") && self.at.generator.group > 0 => {
                let on = self.world.generator.dials.iter().find(|d| d.id == name[5..]).is_some_and(|d| !self.is_kept(d));
                self.keep_dial(&name[5..], on);
            }
            (w, _) => {
                let Some(id) = of("dial:") else { return };
                let Some(d) = self.world.generator.dials.iter().find(|d| d.id == id) else { return };
                let value = match (&d.kind, w) {
                    (DialKind::Switch, What::Switch(on)) => Setting::On(*on),
                    (DialKind::Choice(all), What::Choose(n)) => match all.get(*n) {
                        Some(c) => Setting::Name(c.id.clone()),
                        None => return,
                    },
                    (DialKind::Amount { from, to, .. }, What::Slide(v)) => Setting::Number((v.round() as i32).clamp(*from, *to)),
                    _ => return,
                };
                self.change_recipe(|r| _ = r.values.insert(id, value));
            }
        }
    }

    fn keep_dial(&mut self, id: &str, on: bool) {
        let d = self.world.generator.dials.iter().find(|d| d.id == id);
        let Some(usual) = d.map(|d| d.kept).or((id == SEED).then_some(false)) else { return };
        let l = &mut self.at.generator.locks;
        if on != usual { _ = l.insert(id.into()) } else { _ = l.remove(id) }
    }

    /// What was in a pasted text (`Out::ReadRecipe`): shown before it is taken.
    /// `notes`: what this version changed or does not know, a line for each.
    pub fn recipe_read(&mut self, ui: &mut Ui, read: Result<(Recipe, Vec<String>), String>) {
        let (r, notes) = match read {
            Ok(r) => r,
            Err(why) => return self.error(ui, &why),
        };
        let mut lines = vec![self.t(&format!("game-{}", tag(r.game))), self.tw("paste-seed", &[("seed", &r.seed)])];
        lines.extend(notes);
        let q = Question { text: lines.join("\n"), ..self.question("paste-map", "", &["cancel", "paste-take"]) };
        if self.page() != "generator" && !self.is_random_editor() {
            self.open(ui, "generator");
        }
        self.over(ui, None, Place::Center, Over::Ask(q, Then::TakeRecipe(r)));
    }
}

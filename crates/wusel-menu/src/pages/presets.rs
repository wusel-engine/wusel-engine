// SPDX-License-Identifier: GPL-3.0-or-later

//! Presets: a set of options and numbers with a name, to keep, to put in order and to share as a
//! text. There may be thousands: `shelf` knows which are shown.

use super::{
    List,
    shelf::{Shown, Which, now},
};
use crate::{
    menu::{Menu, Over, Question, Then},
    out::Out,
    shared::{self, Read},
    words::plain,
    world::*,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    hash::{Hash, Hasher},
};
use wusel_input::action::Action;
use wusel_options::{BUILTIN, balances, clean_group, clean_name, former, working, working_id};
use wusel_stats::Changes;
use wusel_ui::{
    node::{Sign, id},
    page::*,
    ui::{Event, Place, Ui, What},
};

/// Characters of a name.
const NAME: usize = 32;
/// Lines of a story: nobody reads more.
const LINES: usize = 150;

#[derive(Default)]
pub struct Shelf {
    pub list: List,
    pub shown: Shown,
    /// Several are chosen at once: these.
    pub many: Option<BTreeSet<String>>,
    /// The story says what is different from this one; empty: from what it was made from.
    pub compare: String,
    undo: Undo,
    /// Who changes the built-in preset with this name was told where that is kept.
    told: BTreeSet<String>,
}

/// What was deleted last.
#[derive(Clone, Default)]
struct Undo {
    ids: Vec<String>,
    /// It counted.
    used: Option<String>,
}

/// The first few of many.
pub(super) fn few(names: &[String]) -> String {
    first_of(names, 8, ", ")
}

pub(super) fn first_of(names: &[String], most: usize, between: &str) -> String {
    let more = names.len().saturating_sub(most);
    let mut all = names.iter().take(most).cloned().collect::<Vec<_>>().join(between);
    if more > 0 {
        all.push_str(&format!(" … (+{more})"));
    }
    all
}

/// Two with the same print are the same game and the same screen, whatever they are called and made from.
fn print(p: &Preset, options: &[Opt]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    p.unknown.iter().for_each(|(key, v)| (key, v.to_string()).hash(&mut h));
    p.numbers.iter().filter(|(_, c)| !c.0.is_empty()).for_each(|(game, c)| (game, &c.0).hash(&mut h));
    options.iter().filter(|o| o.presets.is_some()).for_each(|o| p.value(o).hash(&mut h));
    h.finish()
}

impl Menu {
    // ---- changing them ----

    pub(crate) fn preset_at(&self, id: &str) -> Option<usize> {
        self.world.presets.iter().position(|p| p.id == id)
    }

    /// The preset of a row, `preset:<id>`.
    pub(crate) fn preset_named(&self, name: &str) -> Option<&Preset> {
        let id = name.strip_prefix("preset:")?;
        self.world.presets.iter().chain(&self.world.deleted).find(|p| p.id == id)
    }

    pub(crate) fn use_preset(&mut self, n: usize) {
        if self.switch_preset(n) {
            self.settings_moved(true);
        }
    }

    /// The same without a word to a match that has rules of its own.
    fn switch_preset(&mut self, n: usize) -> bool {
        if self.world.preset_fixed.is_some() || n >= self.world.presets.len() {
            return false;
        }
        self.world.preset = n;
        self.world.presets[n].mark.used = now();
        self.out(Out::UsePreset(self.world.presets[n].id.clone()));
        self.keep_marks();
        true
    }

    /// What people did with their presets has changed.
    pub(super) fn keep_marks(&mut self) {
        let marks = self.world.presets.iter().filter(|p| p.mark != Mark::default()).map(|p| (p.id.clone(), p.mark.clone())).collect();
        // (only the newest counts, wherever the last one stands)
        self.out.retain(|o| !matches!(o, Out::KeepMarks(_)));
        self.out(Out::KeepMarks(marks));
    }

    /// Names that are there, to find one that is not.
    fn names_taken(&self) -> HashSet<String> {
        self.world.presets.iter().map(|p| self.preset_name(p)).collect()
    }

    pub(crate) fn free_name_of(&self, name: &str, taken: &HashSet<String>) -> String {
        let name = clean_name(name);
        let name = if name.is_empty() { self.t("preset-unnamed") } else { name };
        if !taken.contains(&name) {
            return name;
        }
        let numbered = |n: usize| {
            let end = format!(" {n}");
            format!("{}{end}", name.chars().take(NAME - end.len()).collect::<String>().trim_end())
        };
        (2..).map(numbered).find(|x| !taken.contains(x)).unwrap_or(name)
    }

    /// A name nobody has yet.
    fn free_name(&self, name: &str) -> String {
        self.free_name_of(name, &self.names_taken())
    }

    fn free_id(&mut self) -> String {
        self.new_id(|n| format!("own-{n:08x}"))
    }

    fn new_id(&mut self, of: impl Fn(u32) -> String) -> String {
        loop {
            let id = of(self.chance() as u32);
            if !self.world.presets.iter().chain(&self.world.deleted).any(|p| p.id == id) {
                return id;
            }
        }
    }

    /// Its number.
    pub(crate) fn copy_preset(&mut self, n: usize, name: &str) -> usize {
        let old = self.world.presets[n].clone();
        let mark = Mark { added: now(), groups: old.mark.groups.clone(), ..Mark::default() };
        let p = Preset { id: self.free_id(), name: self.free_name(name), built_in: false, mark, ..old };
        self.world.presets.push(p);
        self.world.presets.len() - 1
    }

    /// The preset to change: a built-in one becomes a copy that belongs to the player. There is one
    /// such copy of each, used again and again, until somebody gives it a name.
    pub(crate) fn own_preset(&mut self, ui: &mut Ui) -> Option<usize> {
        if self.world.preset_fixed.is_some() {
            return None;
        }
        let now = self.world.presets.get(self.world.preset)?;
        if !now.built_in {
            return Some(self.world.preset);
        }
        let (built_in, base, unknown) = (now.id.clone(), now.base, now.unknown.clone());
        let (values, numbers) = (now.values.clone(), now.numbers.clone());
        let id = working_id(&built_in);
        if let Some(old) = self.preset_at(&id) {
            // what was changed before can be brought back
            let changed = !self.is_unchanged(&self.world.presets[old]);
            self.remove_presets(&[id.clone()], changed);
        }
        let name = self.tw("preset-own", &[("name", &self.built_in_name(&built_in))]);
        let mark = Mark { added: super::shelf::now(), ..Mark::default() };
        self.world.presets.push(Preset { id, name, base, values, numbers, unknown, mark, ..Preset::default() });
        let n = self.world.presets.len() - 1;
        // nobody can use what is not saved yet
        self.save_preset(n);
        self.switch_preset(n);
        self.settings_moved(false);
        // (once is enough; the answers of the first page are no changes anybody thinks of keeping)
        if !self.world.first && self.at.presets.told.insert(built_in) {
            ui.notify(&self.tw("preset-now-own", &[("name", &self.t("preset-mine"))]), 4.0);
        }
        Some(n)
    }

    /// What counts now is a changed version of a built-in preset, without a name of its own.
    pub(crate) fn changes_built_in(&self) -> bool {
        self.world.preset_fixed.is_none() && self.world.presets.get(self.world.preset).is_some_and(|p| working(&p.id).is_some())
    }

    /// It goes, and the built-in one counts again. What was changed can be brought back.
    pub(crate) fn reset_to_built_in(&mut self, ui: &mut Ui) {
        let Some(p) = self.world.presets.get(self.world.preset).filter(|_| self.changes_built_in()) else { return };
        let id = p.id.clone();
        let gone = self.remove_presets(&[id], true);
        self.at.presets.undo = Undo { used: gone.first().cloned(), ids: gone };
        if let Some(p) = self.world.presets.get(self.world.preset) {
            ui.notify(&self.tw("preset-was-reset", &[("name", &self.preset_name(p))]), 4.0);
        }
    }

    /// A changed version of a built-in preset in which nothing is changed.
    fn is_unchanged(&self, p: &Preset) -> bool {
        // (the built-in one, too, may mean something that is not on this machine)
        let odd = |p: &Preset| -> Vec<_> {
            let some = p.unknown.iter().filter(|(_, v)| v.as_object().is_none_or(|all| !all.is_empty()));
            some.map(|(key, v)| (key.clone(), v.clone())).collect()
        };
        let same = |q: &Preset| p.values == q.values && p.numbers == q.numbers && (odd(p).is_empty() || odd(p) == odd(q));
        let of = working(&p.id).and_then(|id| self.preset_at(id)).map(|n| &self.world.presets[n]);
        of.map_or_else(|| same(&Preset::default()), same)
    }

    /// Everything in it is as in the built-in one again: nobody needs another preset for that.
    pub(crate) fn tidy_preset(&mut self) {
        if self.changes_built_in() && self.is_unchanged(&self.world.presets[self.world.preset]) {
            let id = self.world.presets[self.world.preset].id.clone();
            self.remove_presets(&[id], false);
        }
    }

    pub(crate) fn save_preset(&mut self, n: usize) {
        self.world.presets[n].facts.forget();
        let p = Box::new(self.world.presets[n].clone());
        // of the same preset only the newest counts, in the place of the older one: somebody may use it by
        // then (but not before an older one with this id is taken away)
        let of_it = |o: &&mut Out| match o {
            Out::SavePreset(q) => q.id == p.id,
            Out::DeletePreset { id, .. } => *id == p.id,
            _ => false,
        };
        match self.out.iter_mut().rev().find(of_it) {
            Some(Out::SavePreset(old)) => *old = p,
            _ => self.out(Out::SavePreset(p)),
        }
        self.settings_moved(false);
    }

    /// Whatever people want to keep gets a place of its own: the next change of a built-in preset
    /// would take that of what they changed. Its number.
    fn settle(&mut self, n: usize, name: &str) -> usize {
        let old = self.world.presets[n].id.clone();
        if working(&old).is_none() {
            return n;
        }
        let (id, name) = (self.free_id(), self.free_name(name));
        (self.world.presets[n].id, self.world.presets[n].name) = (id.clone(), name);
        self.save_preset(n);
        if n == self.world.preset {
            self.out(Out::UsePreset(id.clone()));
        }
        self.at.free.rules.renamed(&old, &id);
        self.out(Out::DeletePreset { id: old.clone(), kept: None });
        self.keep_marks();
        let l = &mut self.at.presets;
        if l.list.chosen == format!("preset:{old}") {
            l.list.chosen = format!("preset:{id}");
        }
        if let Some(many) = &mut l.many
            && many.remove(&old)
        {
            many.insert(id);
        }
        n
    }

    pub(crate) fn rename_preset(&mut self, id: &str, name: &str) {
        let Some(n) = self.preset_at(id).filter(|n| !self.world.presets[*n].built_in) else { return };
        let name = clean_name(name);
        if working(id).is_some() {
            self.settle(n, &name);
        } else if !name.is_empty() && self.world.presets[n].name != name {
            self.world.presets[n].name = self.free_name(&name);
            self.save_preset(n);
        }
    }

    /// Out of the list, but not out of the world. `keep`: it can be brought back.
    fn remove_presets(&mut self, ids: &[String], keep: bool) -> Vec<String> {
        let from = |p: &Preset| working(&p.id).unwrap_or(BUILTIN[p.base.min(2)]).to_string();
        let used = self.world.presets.get(self.world.preset).map(|p| (p.id.clone(), from(p)));
        let ids: HashSet<&String> = ids.iter().collect();
        let all = std::mem::take(&mut self.world.presets);
        let (gone, stay): (Vec<Preset>, Vec<Preset>) = all.into_iter().partition(|p| !p.built_in && ids.contains(&p.id));
        self.world.presets = stay;
        let mut kept = Vec::new();
        for mut p in gone {
            let id = p.id.clone();
            // (another one gets its id, and may be deleted as well)
            if working(&id).is_some() {
                p.name = self.preset_name(&p);
                p.id = self.new_id(|n| format!("{id}-{n:08x}"));
            }
            // what is not written yet is not worth writing now, except for coming back
            self.out(Out::DeletePreset { id, kept: keep.then(|| p.id.clone()) });
            kept.push(p.id.clone());
            if keep {
                p.facts.forget();
                self.world.deleted.insert(0, p);
            }
        }
        self.world.preset = used.as_ref().and_then(|(id, _)| self.preset_at(id)).unwrap_or(usize::MAX);
        if let Some((_, base)) = used.filter(|_| self.world.preset == usize::MAX) {
            // what it was made from
            self.world.preset = 0;
            self.switch_preset(self.preset_at(&base).unwrap_or(0));
        }
        self.settings_moved(false);
        self.keep_marks();
        kept
    }

    /// Without a question: it can be undone.
    pub(crate) fn delete_presets(&mut self, ui: &mut Ui, ids: &[String]) {
        let names: Vec<String> = ids.iter().filter_map(|id| self.preset_at(id)).filter(|n| !self.world.presets[*n].built_in).map(|n| self.preset_name(&self.world.presets[n])).collect();
        let used = self.world.presets.get(self.world.preset).map(|p| p.id.clone()).filter(|id| ids.contains(id));
        let gone = self.remove_presets(ids, true);
        if gone.is_empty() {
            return;
        }
        let used = used.and_then(|id| if gone.contains(&id) { Some(id) } else { (gone.len() == 1).then(|| gone[0].clone()) });
        self.at.presets.undo = Undo { ids: gone, used };
        self.at.presets.many = None;
        let text = match &names[..] {
            [name] => self.tw("preset-gone", &[("name", name)]),
            _ => self.tw("presets-gone", &[("n", &names.len().to_string())]),
        };
        ui.notify(&text, 5.0);
    }

    fn restore_presets(&mut self, ui: &mut Ui, undo: Undo) {
        let ids: HashSet<&String> = undo.ids.iter().collect();
        let (back, stay): (Vec<Preset>, Vec<Preset>) = std::mem::take(&mut self.world.deleted).into_iter().partition(|p| ids.contains(&p.id));
        self.world.deleted = stay;
        let (mut first, mut used) = (None, None);
        for mut p in back {
            let old = p.id.clone();
            // a changed version of a built-in one is that again: there is only one of each
            if let Some(base) = former(&old) {
                p.id = working_id(base);
                p.facts.forget();
                self.remove_presets(&[p.id.clone()], true);
            }
            if undo.used.as_ref() == Some(&old) {
                used = Some(p.id.clone());
            }
            first = Some(p.id.clone());
            self.out(Out::RestorePreset { id: old, new: p.id.clone() });
            self.world.presets.push(p);
        }
        let Some(first) = first else { return };
        self.keep_marks();
        if let Some(n) = used.and_then(|id| self.preset_at(&id)) {
            self.use_preset(n);
        }
        self.show_presets(ui, &first);
    }

    /// The page begins with the one in use, unless somebody looked at another one before.
    pub(crate) fn first_preset(&mut self) {
        if self.preset_named(&self.at.presets.list.chosen).is_none()
            && let Some(p) = self.world.presets.get(self.world.preset)
        {
            self.at.presets.list.chosen = format!("preset:{}", p.id);
        }
    }

    /// The page with this one chosen, whatever was searched for before.
    pub(crate) fn show_presets(&mut self, ui: &mut Ui, id: &str) {
        let l = &mut self.at.presets;
        let seen = l.shown.which != Which::Deleted && self.world.presets.iter().any(|p| p.id == id) && l.list.text.is_empty();
        if !seen || self.world.presets.iter().any(|p| p.id == id && !p.mark.groups.contains(&l.shown.group)) {
            (l.shown, l.list.text) = (Shown { order: l.shown.order, ..Shown::default() }, String::new());
        }
        l.list.chosen = format!("preset:{id}");
        l.list.seen.clear();
        if self.page() != "presets" {
            self.open(ui, "presets");
        }
    }

    // ---- stars and groups ----

    pub(crate) fn star(&mut self, ids: &[String], on: bool) {
        for id in ids {
            let Some(mut n) = self.preset_at(id) else { continue };
            if on {
                n = self.settle(n, &self.preset_name(&self.world.presets[n]));
            }
            self.world.presets[n].mark.star = on;
        }
        self.keep_marks();
    }

    /// Into a group, or out of it if all of them are there.
    fn group_presets(&mut self, ids: &[String], group: &str) {
        let group = clean_group(group);
        if group.is_empty() {
            return;
        }
        let out = Self::all_in(&self.own_of(ids), &group);
        for id in ids {
            let Some(mut n) = self.preset_at(id).filter(|n| !self.world.presets[*n].built_in) else { continue };
            if !out {
                n = self.settle(n, &self.preset_name(&self.world.presets[n]));
            }
            let p = &mut self.world.presets[n];
            if out { p.mark.part(&group) } else { p.mark.join(&group) }
            p.facts.forget();
        }
        self.keep_marks();
    }

    /// Those of the player's own.
    fn own_of(&self, ids: &[String]) -> Vec<&Preset> {
        let ids: HashSet<&String> = ids.iter().collect();
        self.world.presets.iter().filter(|p| !p.built_in && ids.contains(&p.id)).collect()
    }

    fn all_in(those: &[&Preset], group: &String) -> bool {
        !those.is_empty() && those.iter().all(|p| p.mark.groups.contains(group))
    }

    /// `new` empty: there is no such group any more, its presets stay.
    fn rename_group(&mut self, old: &str, new: &str) {
        let new = clean_group(new);
        for p in self.world.presets.iter_mut().filter(|p| p.mark.groups.iter().any(|g| g == old)) {
            p.mark.part(old);
            p.mark.join(&new);
            p.facts.forget();
        }
        self.at.presets.shown.group = new;
        self.keep_marks();
    }

    /// The groups to choose from, for what is chosen, and a new one.
    pub(crate) fn group_items(&self) -> Items {
        let ids = self.concerned();
        let those = self.own_of(&ids);
        let of = |(n, g): (usize, &String)| {
            let sign = Self::all_in(&those, g).then_some(Sign::Check);
            Item { sign, rank: Rank::Small, ..Item::new(self.id(&format!("choice:{n}")), g) }
        };
        let groups = self.preset_groups();
        let mut items: Vec<Item> = groups.iter().enumerate().map(of).collect();
        let new = Item { sign: Some(Sign::Plus), rank: Rank::Small, ..Item::new(self.id(&format!("choice:{}", groups.len())), &self.t("presets-new-group")) };
        items.push(new);
        Items::new("choice", items)
    }

    pub(crate) fn group_chosen(&mut self, ui: &mut Ui, n: usize) {
        let ids = self.concerned();
        match self.preset_groups().get(n) {
            Some(g) => self.group_presets(&ids, &g.clone()),
            None => self.ask_group(ui, "presets-new-group", String::new()),
        }
    }

    fn ask_group(&mut self, ui: &mut Ui, title: &str, now: String) {
        let input = Some((now.clone(), self.t("presets-group-name"), NAME));
        let q = Question { input, ..self.question(title, "", &["cancel", "ok"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Group(now)));
    }

    /// `old`: the group that gets this name; empty: a new one, for what is chosen.
    pub(crate) fn group_named(&mut self, old: &str, name: &str) {
        if old.is_empty() { self.group_presets(&self.concerned(), name) } else { self.rename_group(old, name) }
    }

    // ---- as text ----

    pub(crate) fn take_presets(&mut self, ui: &mut Ui, all: Vec<Preset>, group: &str) {
        let mut taken = self.names_taken();
        let mut first = None;
        for mut p in all {
            (p.id, p.name, p.built_in) = (self.free_id(), self.free_name_of(&p.name, &taken), false);
            taken.insert(p.name.clone());
            p.mark = Mark { received: true, added: now(), ..Mark::default() };
            p.mark.join(group);
            first.get_or_insert(p.id.clone());
            self.world.presets.push(p);
            self.save_preset(self.world.presets.len() - 1);
        }
        self.keep_marks();
        if let Some(id) = first {
            self.show_presets(ui, &id);
            if !group.is_empty() {
                self.at.presets.shown.group = clean_group(group);
            }
        }
    }

    /// The text of the clipboard, or of whatever somebody opened.
    pub fn pasted(&mut self, ui: &mut Ui, text: &str) {
        use wusel_share::{Error, Kind};
        let found = shared::presets(text, &self.world.options, &self.world.numbers);
        if !found.presets.is_empty() {
            return self.pasted_presets(ui, found);
        }
        let key = match wusel_share::find(text) {
            Ok(s) if s.kind == Kind::Map => return self.out(Out::ReadRecipe(s.data)),
            Ok(s) if s.kind == Kind::Ai => return self.out(Out::ReadMind(s.data)),
            Ok(s) if s.kind == Kind::Match => return self.pasted_plan(ui, &s.data),
            Ok(_) | Err(Error::Damaged) => "paste-damaged",
            Err(Error::None) if self.pasted_key(ui, text) => return,
            Err(Error::None) => "paste-none",
            Err(Error::Cut) => "paste-cut",
            Err(Error::Newer) => "paste-newer",
        };
        let text = self.t(key);
        self.error(ui, &text);
    }

    fn pasted_presets(&mut self, ui: &mut Ui, found: shared::Found) {
        let several = found.presets.len() > 1;
        let (mut new, mut known): (Vec<Read>, Vec<&Preset>) = (Vec::new(), Vec::new());
        // nobody needs the same thing twice (but what was only changed for now may be gone tomorrow)
        let mut there: HashMap<u64, Option<&Preset>> = HashMap::new();
        for p in self.world.presets.iter().filter(|p| working(&p.id).is_none()) {
            there.entry(print(p, &self.world.options)).or_insert(Some(p));
        }
        for r in found.presets {
            match there.insert(print(&r.preset, &self.world.options), None) {
                Some(Some(p)) => known.push(p),
                Some(None) => {}
                None => new.push(r),
            }
        }
        let named: Vec<String> = known.iter().map(|p| self.preset_name(p)).collect();
        let same_as = known.first().map(|p| p.id.clone());
        let mut lines = Vec::new();
        let title = match &new[..] {
            [] => {
                let text = if several { self.t("paste-all-here") } else { self.tw("paste-here", &[("name", &named[0])]) };
                let q = Question { text, ..self.question("paste-here-title", "", &["close", "paste-show"]) };
                return self.over(ui, None, Place::Center, Over::Ask(q, Then::ShowPreset(same_as.unwrap_or_default())));
            }
            [r] if !several => {
                lines.push(self.tw("paste-from", &[("version", &r.engine)]));
                lines.push(self.preset_text(&r.preset));
                if !r.preset.description.is_empty() {
                    lines.push(r.preset.description.clone());
                }
                if r.preset.name.is_empty() { self.t("preset-unnamed") } else { r.preset.name.clone() }
            }
            all => {
                let names: Vec<String> = all.iter().map(|r| if r.preset.name.is_empty() { self.t("preset-unnamed") } else { r.preset.name.clone() }).collect();
                lines.push(few(&names));
                let count = self.tw("paste-several", &[("n", &all.len().to_string())]);
                if found.group.is_empty() { count } else { format!("{}: {count}", found.group) }
            }
        };
        if !named.is_empty() {
            lines.push(self.tw("paste-some-here", &[("names", &few(&named))]));
        }
        let words = |of: fn(&Read) -> &Vec<String>| {
            let all: BTreeSet<&String> = new.iter().flat_map(of).collect();
            all.into_iter().cloned().collect::<Vec<_>>()
        };
        for (key, names) in [("paste-unknown", words(|r| &r.unknown)), ("paste-limited", words(|r| &r.limited))] {
            if !names.is_empty() {
                lines.push(self.tw(key, &[("names", &few(&names))]));
            }
        }
        if found.bad > 0 {
            lines.push(self.tw("paste-bad", &[("n", &found.bad.to_string())]));
        }
        let q = Question { title, text: lines.join("\n"), ..self.question("", "", &["cancel", "paste-take"]) };
        let all = new.into_iter().map(|r| r.preset).collect();
        let group = if several { found.group } else { String::new() };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::TakePresets(all, group)));
    }

    /// The text of these; `None`: there is none of them.
    fn text_of(&self, ids: &[String], group: &str) -> Option<String> {
        let named = |p: &Preset| Preset { name: self.preset_name(p), ..p.clone() };
        let all: Vec<Preset> = ids.iter().filter_map(|id| self.preset_at(id)).map(|n| named(&self.world.presets[n])).collect();
        match &all[..] {
            [] => None,
            [p] if group.is_empty() => Some(shared::code(p, &self.world.options, &self.world.version)),
            all => Some(shared::collection(all.iter(), group, &self.world.options, &self.world.version)),
        }
    }

    pub(super) fn share_presets(&mut self, ui: &mut Ui, ids: &[String], group: &str, as_file: bool) {
        let Some(text) = self.text_of(ids, group) else { return };
        if as_file {
            let name = if group.is_empty() { self.t("presets") } else { group.to_string() };
            self.out(Out::SaveText { name, text });
        } else {
            self.copy(ui, text);
        }
    }

    // ---- what is different ----

    /// What somebody's own preset was made from: one of the three, with the balance it has.
    pub(crate) fn root_of(p: &Preset) -> Preset {
        let numbers = balances::chosen(&p.numbers).and_then(|b| balances::preset(&b.id())).map(|b| b.all_numbers().clone());
        Preset { base: p.base, numbers: numbers.unwrap_or_default(), ..Preset::default() }
    }

    /// In words, line by line. `with`: from this one instead of what it was made from.
    pub(crate) fn preset_differences(&self, p: &Preset, with: Option<&Preset>) -> String {
        let base = if p.built_in { Preset { base: p.base, ..Preset::default() } } else { Self::root_of(p) };
        let other = with.unwrap_or(&base);
        let mut lines = Vec::new();
        for o in self.world.options.iter().filter(|o| o.presets.is_some()) {
            let (here, there) = (p.value(o), other.value(o));
            if here != there {
                lines.push(Menu::difference(&self.option_name(o), &self.value_name(o, there), &self.value_name(o, here)));
            }
        }
        let none = Changes(BTreeMap::new());
        let games: BTreeSet<&String> = p.numbers.keys().chain(other.numbers.keys()).collect();
        for game in games {
            let of = |p: &Preset| p.numbers.get(game).cloned().unwrap_or_else(|| none.clone());
            let numbers = self.number_differences(game, &of(p), &of(other), LINES.saturating_sub(lines.len()));
            if !numbers.is_empty() {
                let name = self.known(&format!("game-{game}"), &[]).unwrap_or_else(|| game.clone());
                lines.push(format!("\n{}", plain(&name)));
                lines.extend(numbers);
            }
        }
        if lines.len() > LINES {
            let more = lines.len() - LINES;
            lines.truncate(LINES);
            lines.push(format!("… (+{more})"));
        }
        let mut head = vec![match with {
            Some(q) => self.tw("preset-compared", &[("name", &self.preset_name(q))]),
            None => self.preset_text(p),
        }];
        if with.is_none() {
            if !p.description.is_empty() {
                head.push(p.description.clone());
            }
            if !p.mark.groups.is_empty() {
                head.push(format!("{}: {}", self.t("presets-group"), p.mark.groups.join(", ")));
            }
        } else if lines.is_empty() {
            head.push(self.t("preset-no-difference"));
        }
        let head = plain(&head.join("\n"));
        if lines.is_empty() { head } else { format!("{head}\n\n{}", lines.join("\n").trim_start()) }
    }

    // ---- the page ----

    /// What the buttons are about: all that are marked, or the one that is chosen.
    fn concerned(&self) -> Vec<String> {
        if let Some(many) = &self.at.presets.many {
            return many.iter().cloned().collect();
        }
        let items = self.shelf_items();
        self.chosen_row(&items, &self.at.presets.list).and_then(|n| Some(n.strip_prefix("preset:")?.to_string())).into_iter().collect()
    }

    fn shelf_items(&self) -> Items {
        let l = &self.at.presets;
        self.preset_items("preset-list", &l.list, &l.shown, l.many.as_ref())
    }

    /// Those that are shown and belong to the player.
    fn shown_ids(&self) -> Vec<String> {
        let l = &self.at.presets;
        self.shelf(&l.shown, &l.list.text).into_iter().filter(|(p, _)| !p.built_in).map(|(p, _)| p.id.clone()).collect()
    }

    fn preset_filters(&self) -> Vec<Entry> {
        let s = &self.at.presets.shown;
        let names = |keys: &[&str]| keys.iter().map(|k| self.t(k).into()).collect::<Vec<_>>();
        let line = |id: &str, key: &str, names, at: usize| Entry { changed: at > 0, ..Entry::new(self.id(id), &self.t(key), "", Value::Choice { names, at }) };
        let mut all = Vec::from_iter(self.group_filter(s));
        if s.which != Which::Deleted {
            all.push(Entry { changed: false, ..line("filter:order", "presets-order", names(&["presets-by-name", "presets-by-use", "presets-by-age"]), s.order) });
        }
        all.push(line("filter:base", "presets-base", names(&["presets-any-base", "preset-vanilla", "preset-vanilla-plus", "preset-recommended"]), s.base));
        let (_, tags) = self.preset_games();
        let games = tags.iter().map(|t| if t.is_empty() { self.t("presets-any-game") } else { badge(t).into() }.into()).collect();
        all.push(line("filter:game", "presets-game", games, tags.iter().position(|t| *t == s.game).unwrap_or(0)));
        all
    }

    /// What of these is not as usual; empty: nothing.
    fn filtered(&self) -> String {
        let chosen = |e: Entry| if let Value::Choice { names, at } = e.value { names.get(at).filter(|_| at > 0).map(|n| n.to_string()) } else { None };
        let all: Vec<String> = self.preset_filters().into_iter().filter_map(chosen).collect();
        match all.join(" · ") {
            long if long.chars().count() > NAME => format!("{} (+{})", all[0], all.len() - 1),
            line => line,
        }
    }

    /// Order, filters and groups lie over the page: the list needs all the room there is.
    pub(crate) fn filter_sheet(&self) -> Page {
        let filters = self.preset_filters();
        let first = filters.first().map_or(id(""), |e| e.id);
        let mut more = Vec::new();
        if !self.filtered().is_empty() {
            more.push(self.small("unfilter", "presets-no-filters", None));
        }
        if !self.at.presets.shown.group.is_empty() {
            more.push(self.small("group-share", "presets-share-group", None));
            if self.world.can.folders {
                more.push(self.small("group-file", "presets-file-group", None));
            }
            more.push(self.small("group-rename", "presets-rename-group", None));
            more.push(self.small("group-end", "presets-end-group", None));
        }
        let page = Page::new("behind", "behind", &self.t("presets-filters")).with("filter", Body::Options(filters.into()));
        let page = if more.is_empty() { page } else { page.with("more", self.small_items("preset-filters", more)) };
        page.opening("filter:group").first(first)
    }

    fn preset_games(&self) -> (Pick, Vec<&'static str>) {
        self.game_tabs(&self.at.presets.shown.game, |t| self.world.installed(t))
    }

    fn preset_actions(&self, p: &Preset) -> Vec<Item> {
        if self.at.presets.shown.which == Which::Deleted {
            return vec![Item { note: self.preset_name(p).into(), ..self.main("restore", "preset-restore", Some(Sign::Check)) }];
        }
        let mut go = Item { note: self.preset_name(p).into(), ..self.main("use", "preset-use", Some(Sign::Check)) };
        if let Some(why) = &self.world.preset_fixed {
            (go.locked, go.help) = (true, why.as_str().into());
        } else if self.world.presets.get(self.world.preset).is_some_and(|x| x.id == p.id) {
            (go.locked, go.help) = (true, self.t("preset-in-use").into());
        }
        let star = if p.mark.star { "preset-unstar" } else { "preset-star" };
        vec![go, self.small("star", star, Some(Sign::Star)), self.small("share", "preset-share", None), self.small("other", "presets-other", None)]
    }

    /// What else can be done, in a list of its own: a page with all these buttons has no room for
    /// anything else.
    pub(crate) fn other_items(&self) -> Items {
        let own = self.concerned().first().and_then(|id| self.preset_at(id)).is_some_and(|n| !self.world.presets[n].built_in);
        let make = |(n, (_, text, sign)): (usize, &(&str, &'static str, Option<Sign>))| {
            Item { id: self.id(&format!("choice:{n}")), ..self.small("other", text, *sign) }
        };
        Items::new("choice", self.other_acts(own).iter().enumerate().map(make).collect())
    }

    /// Id, text and sign of each.
    fn other_acts(&self, own: bool) -> Vec<(&'static str, &'static str, Option<Sign>)> {
        let mut all = Vec::new();
        if self.at.presets.many.is_some() {
            all.extend([("star", "presets-star-all", Some(Sign::Star)), ("group", "presets-group", None), ("share", "preset-share", None)]);
            if self.world.can.folders {
                all.push(("share-file", "presets-file", None));
            }
            return all;
        }
        all.push(("copy", "preset-copy", Some(Sign::Plus)));
        if own {
            all.extend([("rename", "rename", None), ("group", "presets-group", None)]);
        }
        all.push(("compare", "preset-compare", None));
        if own {
            all.push(("delete", "delete", Some(Sign::Cross)));
        }
        if self.world.presets.iter().any(|p| !p.built_in) {
            all.push(("several", "presets-several", None));
        }
        if self.world.preset_fixed.is_none() {
            all.push(("balance", "balance", None));
        }
        all
    }

    /// As if there had been a button for it on the page.
    pub(crate) fn other_chosen(&mut self, ui: &mut Ui, seat: usize, n: usize) {
        let own = self.concerned().first().and_then(|id| self.preset_at(id)).is_some_and(|n| !self.world.presets[n].built_in);
        if let Some((what, ..)) = self.other_acts(own).get(n).copied() {
            let e = Event { seat, page: id("presets"), id: id("other"), index: 0, what: What::Press };
            self.on_presets(ui, &e, what);
        }
    }

    fn many_actions(&self, many: &BTreeSet<String>) -> Vec<Item> {
        let all = if self.shown_ids().iter().all(|id| many.contains(id)) { "presets-none" } else { "presets-mark-all" };
        let mut act = vec![
            self.main("done", "presets-done", Some(Sign::Check)),
            self.small("all", all, None),
            self.small("delete", "delete", Some(Sign::Cross)),
            self.small("other", "presets-other", None),
        ];
        if many.is_empty() {
            act.iter_mut().skip(2).for_each(|i| (i.locked, i.help) = (true, self.t("presets-mark-some").into()));
        }
        act
    }

    pub(crate) fn presets(&self) -> Page {
        let l = &self.at.presets;
        let items = self.shelf_items();
        let mut page = Page::new("presets", "presets", &self.t("presets"));
        let note = match (&l.many, &self.world.preset_fixed) {
            (Some(many), _) => self.tw("presets-marked", &[("n", &many.len().to_string())]),
            (None, Some(why)) => why.clone(),
            // (and which ones, if not all)
            (None, None) => Menu::line(&[&self.tw("presets-count", &[("n", &items.items.len().to_string())]), &self.filtered()]),
        };
        page = page.note(&note);
        let seen = self.seen_row(&items, &l.list).and_then(|n| self.preset_named(&n));
        let chosen = self.chosen_row(&items, &l.list).and_then(|n| self.preset_named(&n));
        match seen {
            Some(p) => {
                let with = self.preset_at(&l.compare).map(|n| &self.world.presets[n]).filter(|q| q.id != p.id);
                let first = items.chosen.map(|n| items.items[n].id).unwrap_or_default();
                page = page.with("list", Body::Items(items)).with("story", self.preset_story(p, with)).first(first);
            }
            None => page = page.with("story", self.empty("no-hits", "no-hits-text")).first("search"),
        }
        match (&l.many, chosen) {
            (Some(many), _) => page = page.with("act", Body::Items(Items::new("preset-act", self.many_actions(many)))),
            (None, Some(p)) => page = page.with("act", Body::Items(Items::new("preset-act", self.preset_actions(p)))),
            _ => {}
        }
        let (tabs, all) = self.preset_tabs(&l.shown, l.many.is_none());
        if all.len() > 1 {
            page = page.with("tabs", Body::Pick(tabs));
        }
        page = page.with("search", self.search("search", &l.list.text, "search"));
        let mut more = Vec::new();
        if !l.undo.ids.is_empty() {
            let n = l.undo.ids.len().to_string();
            more.push(Item { name: self.tw("presets-undo", &[("n", &n)]).into(), ..self.small("undo", "presets-undo", None) });
        }
        if !l.compare.is_empty() {
            more.push(self.small("compare-end", "preset-compare-end", None));
        }
        let sign = if self.filtered().is_empty() { Sign::Gear } else { Sign::Check };
        more.push(self.small("filters", "presets-filter", Some(sign)));
        if l.many.is_none() {
            more.push(self.small("paste", "preset-paste", None));
        }
        page = page.with("more", self.small_items("preset-more", more));
        page.with("help", Body::Explain(2)).hint(Action::Confirm, &self.t("hint-choose")).hint(Action::Search, &self.t("search"))
    }

    pub(crate) fn on_presets(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Text(t), "search") => return self.at.presets.list.text = t.clone(),
            (What::Choose(n), "which") => {
                let (_, all) = self.preset_tabs(&self.at.presets.shown, self.at.presets.many.is_none());
                return self.at.presets.shown.which = all.get(*n).copied().unwrap_or_default();
            }
            (What::Choose(n), "filter:order") => return self.at.presets.shown.order = *n,
            (What::Choose(n), "filter:base") => return self.at.presets.shown.base = *n,
            (What::Choose(n), "filter:game") => {
                let (_, tags) = self.preset_games();
                return self.at.presets.shown.game = tags.get(*n).copied().unwrap_or("").into();
            }
            (What::Choose(n), "filter:group") => return self.at.presets.shown.group = self.group_at(*n),
            (What::Press, "filter:group") => return self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Press, _) => {}
            _ => return,
        }
        let group = self.at.presets.shown.group.clone();
        match name {
            "paste" => return self.out(Out::Paste),
            "balance" => return self.open_balance(ui),
            "undo" => {
                let undo = std::mem::take(&mut self.at.presets.undo);
                return self.restore_presets(ui, undo);
            }
            "compare-end" => return self.at.presets.compare.clear(),
            "filters" => return self.over(ui, None, Place::At(e.id), Over::Behind(name.into())),
            "unfilter" => return self.at.presets.shown = Shown { which: self.at.presets.shown.which, ..Shown::default() },
            "other" => return self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("preset-other".into(), e.seat)),
            "several" => return self.at.presets.many = Some(BTreeSet::new()),
            "group-share" | "group-file" => {
                let ids: Vec<String> = self.world.presets.iter().filter(|p| p.mark.groups.contains(&group)).map(|p| p.id.clone()).collect();
                return self.share_presets(ui, &ids, &group, name == "group-file");
            }
            "group-rename" => return self.ask_group(ui, "presets-rename-group", group),
            "group-end" => return self.rename_group(&group, ""),
            _ => {}
        }
        if self.at.presets.many.is_some() {
            return self.on_many(ui, e, name);
        }
        let items = self.shelf_items();
        let mut what = name;
        if name.starts_with("preset:") {
            if !self.choose_row("presets", &items, name) {
                return;
            }
            what = "use";
        }
        let Some(p) = self.chosen_row(&items, &self.at.presets.list).and_then(|n| self.preset_named(&n)).cloned() else { return };
        if self.at.presets.shown.which == Which::Deleted {
            if what == "restore" {
                self.restore_presets(ui, Undo { ids: vec![p.id], used: None });
            }
            return;
        }
        let Some(n) = self.preset_at(&p.id) else { return };
        match what {
            "use" => self.use_preset(n),
            "star" => self.star(&[p.id], !p.mark.star),
            "copy" => {
                let name = self.preset_name(&p);
                let new = self.copy_preset(n, &name);
                self.save_preset(new);
                self.keep_marks();
                let (id, name) = (self.world.presets[new].id.clone(), self.world.presets[new].name.clone());
                self.show_presets(ui, &id);
                self.rename(ui, "preset", &id, &name);
            }
            "rename" => self.rename(ui, "preset", &p.id, &self.preset_name(&p)),
            "group" => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("preset-group".into(), e.seat)),
            "share" => self.share_presets(ui, &[p.id], "", false),
            "compare" => self.choose_preset(ui, true),
            "delete" => self.delete_presets(ui, &[p.id]),
            _ => {}
        }
    }

    /// Several at once.
    fn on_many(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let shown = self.shown_ids();
        let Some(many) = &mut self.at.presets.many else { return };
        if let Some(id) = name.strip_prefix("preset:") {
            if !many.remove(id) {
                many.insert(id.into());
            }
            self.at.presets.list.chosen = name.into();
            return;
        }
        let ids: Vec<String> = many.iter().cloned().collect();
        match name {
            "done" => self.at.presets.many = None,
            "all" => *many = if shown.iter().all(|id| many.contains(id)) { BTreeSet::new() } else { shown.into_iter().chain(ids).collect() },
            _ if ids.is_empty() => {}
            "star" => {
                let on = ids.iter().filter_map(|id| self.preset_at(id)).any(|n| !self.world.presets[n].mark.star);
                self.star(&ids, on);
            }
            "group" => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose("preset-group".into(), e.seat)),
            "share" | "share-file" => self.share_presets(ui, &ids, "", name == "share-file"),
            "delete" => self.delete_presets(ui, &ids),
            _ => {}
        }
    }
}

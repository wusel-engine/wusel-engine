// SPDX-License-Identifier: GPL-3.0-or-later

//! A balance of one's own, step by step: what it is made from and what it is called, what is to be
//! different, a look at all of it, and what to do with it then. It is a preset like all others, and
//! the one in use while somebody makes it: they can stop at any step and go on another day.

use super::numbers::{PARTS, Shown, kind, part_of};
use crate::{
    menu::{Menu, Over, Question, Then},
    world::*,
};
use wusel_options::{BUILTIN, clean_name, preset::clean_description, working};
use wusel_stats::{Stat, Subject, Unit};
use wusel_ui::{
    draw::Pic,
    node::Sign,
    page::*,
    ui::{Event, Place, Ui, What},
};

/// The steps, each with the text `balance-…` and an explanation.
const STEPS: [&str; 4] = ["start", "change", "check", "use"];
/// Letters of the line about it.
const ABOUT: usize = 160;

#[derive(Default)]
pub struct Guide {
    step: usize,
    /// Somebody wants a new one, although one of their own is in use.
    fresh: bool,
    /// What the new one is going to be: the number in [`Menu::bases`], its name, a line about it, who
    /// makes it (`None`: whoever sits here), and its picture. As long as it is not made nothing has
    /// changed for anybody.
    base: usize,
    name: String,
    about: String,
    author: Option<String>,
    picture: String,
    /// The game whose numbers are shown; empty: the first.
    game: String,
}

/// A thing of a game as people see it, and how a preset names it: `s4:unit:SETTLER_…`.
struct Face {
    id: String,
    name: String,
    pic: Picture,
}

impl Menu {
    /// The preset that is being made, if there is one already.
    fn made(&self) -> Option<&Preset> {
        self.world.presets.get(self.world.preset).filter(|p| !p.built_in && !self.at.balance.fresh)
    }

    /// Go on with it, or begin.
    pub(crate) fn open_balance(&mut self, ui: &mut Ui) {
        if self.world.preset_fixed.is_some() {
            return;
        }
        self.at.balance = Guide::default();
        // (what has no name yet gets one first)
        self.at.balance.step = usize::from(self.made().is_some_and(|p| working(&p.id).is_none()));
        self.open(ui, "balance");
    }

    /// What one can be made from: what we recommend first, then the original, then all others.
    fn bases(&self) -> Vec<usize> {
        let rank = |p: &Preset| match BUILTIN.iter().position(|b| p.built_in && *b == p.id) {
            Some(2) => 0,
            Some(n) => n + 1,
            None => 3,
        };
        let mut all: Vec<usize> = (0..self.world.presets.len()).collect();
        all.sort_by_key(|n| rank(&self.world.presets[*n]));
        all
    }

    /// One thing of every part of every game: nobody wants to look through hundreds.
    fn faces(&self) -> Vec<Face> {
        let mut all: Vec<Face> = Vec::new();
        for n in &self.world.numbers {
            for (_, s) in faces_of(n) {
                let id = format!("{}:{}:{}", n.tag, kind(s.subject), s.of);
                if all.iter().all(|f| f.id != id) {
                    let name = format!("{} ({})", self.subject_name(n, s), badge(&n.tag));
                    all.push(Face { id, name, pic: Picture::Subject(n.tag.clone(), None, s.subject, s.of.clone()) });
                }
            }
        }
        all
    }

    /// The picture a preset has in the lists.
    pub(crate) fn preset_picture(&self, p: &Preset) -> Option<Pic> {
        self.pic(picture_of(p.unknown.get(PICTURE)?.as_str()?)?)
    }

    fn balance_game(&self) -> Option<&Numbers> {
        let all = &self.world.numbers;
        all.iter().find(|n| n.tag == self.at.balance.game).or(all.first())
    }

    /// How many numbers of a part are not as in the original.
    fn changed_in(&self, n: &Numbers, part: &str) -> usize {
        let Some(c) = self.made().and_then(|p| p.numbers.get(&n.tag)) else { return 0 };
        let of = |full: &String| {
            let name = full.split_once('/').map_or(full.as_str(), |f| f.1);
            n.stats.iter().find(|s| s.name == name || s.old.contains(&name)).is_some_and(|s| s.unit != Unit::Balance && part_of(s) == part)
        };
        c.0.keys().filter(|k| of(k)).count()
    }

    pub(crate) fn balance(&self) -> Page {
        let g = &self.at.balance;
        let step = g.step.min(STEPS.len() - 1);
        let steps = STEPS.iter().enumerate().map(|(n, s)| format!("{}. {}", n + 1, self.t(&format!("balance-{s}")))).collect();
        let mut p = Page::new("balance", "balance", &self.t("balance"));
        if let Some(made) = self.made() {
            p = p.note(&self.preset_name(made));
        }
        p = p.with("tabs", Body::Pick(Pick { tabs: true, ..self.pick("balance:step", "", steps, step) }));
        let says = |text: String| Body::Story { title: self.t(&format!("balance-{}", STEPS[step])).into(), text: text.into(), pic: None };
        let mut act = Vec::new();
        match step {
            0 => {
                p = p.with("main", Body::Options(self.balance_lines().into())).opening("balance:base").opening("balance:picture").first("balance:name");
                act.push(self.main("balance:next", if self.made().is_some() { "balance-go-on" } else { "balance-make" }, Some(Sign::Check)));
                if self.made().is_some() {
                    act.push(self.small("balance:new", "balance-new", Some(Sign::Plus)));
                }
            }
            1 => {
                p = p.with("list", Body::Items(self.balance_parts())).with("story", says(self.t("balance-change-text")));
                if self.world.numbers.len() > 1 {
                    let names = self.world.numbers.iter().map(|n| self.t(&format!("game-{}", n.tag)).into()).collect();
                    let at = self.balance_game().and_then(|g| self.world.numbers.iter().position(|n| n.tag == g.tag)).unwrap_or(0);
                    let game = Entry::new(self.id("balance:game"), &self.t("options-game"), "", Value::Choice { names, at });
                    p = p.with("filter", Body::Options(vec![game].into())).opening("balance:game");
                }
                act.push(self.main("balance:next", "balance-go-on", Some(Sign::Check)));
            }
            2 => {
                let made = self.made();
                let text = made.map_or_else(|| self.t("balance-nothing"), |p| self.preset_differences(p, None));
                p = p.with("story", says(text));
                act.push(self.main("balance:next", "balance-go-on", Some(Sign::Check)));
            }
            _ => {
                p = p.with("story", says(self.t("balance-use-text")));
                act.push(self.main("balance:play", "balance-play", Some(Sign::Check)));
                act.push(self.small("balance:share", "preset-share", None));
                if self.world.can.folders {
                    act.push(self.small("balance:file", "presets-file", None));
                }
                act.push(self.small("presets", "presets-manage", None));
            }
        }
        p = p.with("act", Body::Items(Items::new("balance-act", act)));
        p.with("help", Body::Explain(2)).hint(wusel_input::action::Action::Confirm, &self.t("hint-choose"))
    }

    /// Who makes the new one: the first of the people here, until somebody says otherwise.
    fn maker(&self) -> String {
        let here = || self.world.people.first().map_or(String::new(), |p| clean_name(&p.name));
        self.at.balance.author.clone().unwrap_or_else(here)
    }

    /// Its name, a line about it and who made it, then what it is made from and its picture.
    fn balance_lines(&self) -> Vec<Entry> {
        let g = &self.at.balance;
        let made = self.made();
        let base = match made {
            // (what it was made from is over)
            Some(p) => Entry { off: true, ..self.balance_line("base", Value::Press(self.t(&format!("preset-{}", BUILTIN[p.base.min(2)])).into())) },
            None => {
                let names = self.bases().into_iter().map(|n| self.preset_name(&self.world.presets[n]).into()).collect();
                self.balance_line("base", Value::Choice { names, at: g.base })
            }
        };
        let (name, about, author, picture) = match made {
            Some(p) => (self.preset_name(p), p.description.clone(), p.author.clone(), p.unknown.get(PICTURE).and_then(|v| v.as_str()).unwrap_or_default().to_string()),
            None => (if g.name.is_empty() { self.t("balance-name-usual") } else { g.name.clone() }, g.about.clone(), self.maker(), g.picture.clone()),
        };
        let about = if about.is_empty() { self.t("balance-about-none") } else { about.lines().next().unwrap_or_default().to_string() };
        let author = if author.is_empty() { self.t("balance-author-none") } else { author };
        let faces = self.faces();
        let at = faces.iter().position(|f| f.id == picture).map_or(0, |n| n + 1);
        let names = std::iter::once(self.t("balance-picture-none")).chain(faces.into_iter().map(|f| f.name)).map(Into::into).collect();
        let typed = |what: &str, text: String| self.balance_line(what, Value::Press(text.into()));
        vec![typed("name", name), typed("about", about), typed("author", author), base, self.balance_line("picture", Value::Choice { names, at })]
    }

    fn balance_line(&self, what: &str, value: Value) -> Entry {
        Entry::new(self.id(&format!("balance:{what}")), &self.t(&format!("balance-{what}")), &self.t(&format!("balance-{what}-help")), value)
    }

    /// What can be different: groups of numbers, all of them, and the options.
    fn balance_parts(&self) -> Items {
        let mut all = Vec::new();
        if let Some(n) = self.balance_game() {
            let part = |(part, s): (&str, &Stat)| {
                let changed = self.changed_in(n, part);
                Item {
                    note: if changed == 0 { self.t(&format!("balance-of-{part}")) } else { self.tw("changed-count", &[("n", &changed.to_string())]) }.into(),
                    sign: (changed > 0).then_some(Sign::Star),
                    pic: self.pic(Picture::Subject(n.tag.clone(), None, s.subject, s.of.clone())),
                    ..Item::new(self.id(&format!("part:{part}")), &self.t(&format!("numbers-part-{part}")))
                }
            };
            all.extend(faces_of(n).into_iter().map(part));
            all.push(Item { note: self.t("numbers-help").into(), ..Item::new(self.id("part:all"), &self.t("numbers")) });
        }
        let options = self.made().map_or(0, |p| p.values.len());
        all.push(Item {
            note: if options == 0 { self.t("balance-of-options") } else { self.tw("changed-count", &[("n", &options.to_string())]) }.into(),
            sign: (options > 0).then_some(Sign::Star),
            ..Item::new(self.id("part:options"), &self.t("options"))
        });
        Items::new("balance-parts", all)
    }

    /// The pictures behind the names of the list `balance:picture`.
    pub(crate) fn face_pictures(&self) -> Vec<Option<Pic>> {
        std::iter::once(None).chain(self.faces().into_iter().map(|f| self.pic(f.pic))).collect()
    }

    /// Now it is there, and in use.
    fn make_balance(&mut self) {
        if self.made().is_some() {
            return;
        }
        let author = self.maker();
        let g = std::mem::take(&mut self.at.balance);
        let Some(base) = self.bases().get(g.base).copied() else { return };
        let name = if g.name.is_empty() { self.t("balance-name-usual") } else { g.name };
        let n = self.copy_preset(base, &name);
        let p = &mut self.world.presets[n];
        (p.description, p.author) = (g.about, author);
        set_picture(p, &g.picture);
        self.save_preset(n);
        self.keep_marks();
        self.use_preset(n);
        self.at.balance = Guide { step: g.step, game: g.game, ..Guide::default() };
    }

    /// Something about the one that is made, or is going to be.
    fn set_balance(&mut self, change: impl FnOnce(&mut Preset)) {
        let n = self.world.preset;
        if self.made().is_some() {
            change(&mut self.world.presets[n]);
            self.save_preset(n);
        }
    }

    fn ask_balance(&mut self, ui: &mut Ui, what: &'static str) {
        let made = self.made();
        let (now, most) = match what {
            "name" => (made.map_or_else(|| self.at.balance.name.clone(), |p| self.preset_name(p)), 32),
            "author" => (made.map_or_else(|| self.maker(), |p| p.author.clone()), 32),
            _ => (made.map_or_else(|| self.at.balance.about.clone(), |p| p.description.clone()), ABOUT),
        };
        let input = Some((now, self.t(&format!("balance-{what}")), most));
        let q = Question { input, ..self.question(&format!("balance-{what}"), "", &["cancel", "ok"]) };
        self.over(ui, None, Place::Center, Over::Ask(q, Then::Balance(what)));
    }

    /// What was typed.
    pub(crate) fn balance_told(&mut self, what: &str, typed: &str) {
        let made = self.made().map(|p| p.id.clone());
        match (what, made) {
            ("name", Some(id)) => self.rename_preset(&id, typed),
            ("name", None) => self.at.balance.name = clean_name(typed),
            ("author", Some(_)) => {
                let who = clean_name(typed);
                self.set_balance(|p| p.author = who);
            }
            ("author", None) => self.at.balance.author = Some(clean_name(typed)),
            (_, Some(_)) => {
                let text = clean_description(typed);
                self.set_balance(|p| p.description = text);
            }
            (_, None) => self.at.balance.about = clean_description(typed),
        }
    }

    pub(crate) fn on_balance(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        match (&e.what, name) {
            (What::Choose(n), "balance:step") => self.balance_step(*n),
            (What::Press, "balance:next") => self.balance_step(self.at.balance.step + 1),
            (What::Choose(n), "balance:base") => self.at.balance.base = *n,
            (What::Choose(n), "balance:picture") => {
                let id = n.checked_sub(1).and_then(|n| self.faces().into_iter().nth(n)).map_or(String::new(), |f| f.id);
                if self.made().is_some() { self.set_balance(|p| set_picture(p, &id)) } else { self.at.balance.picture = id }
            }
            (What::Choose(n), "balance:game") => self.at.balance.game = self.world.numbers.get(*n).map_or(String::new(), |n| n.tag.clone()),
            (What::Press, "balance:base" | "balance:picture" | "balance:game") => self.over(ui, Some(e.seat), Place::At(e.id), Over::Choose(name.into(), e.seat)),
            (What::Press, "balance:name") => self.ask_balance(ui, "name"),
            (What::Press, "balance:about") => self.ask_balance(ui, "about"),
            (What::Press, "balance:author") => self.ask_balance(ui, "author"),
            (What::Press, "balance:new") => self.at.balance = Guide { fresh: true, game: self.at.balance.game.clone(), ..Guide::default() },
            (What::Press, "balance:play") => self.open(ui, "free"),
            (What::Press, "balance:share" | "balance:file") => {
                if let Some(id) = self.made().map(|p| p.id.clone()) {
                    self.share_presets(ui, &[id], "", name == "balance:file");
                }
            }
            (What::Press, "part:options") => self.open_from_here(ui, "options"),
            (What::Press, _) if name.starts_with("part:") => {
                let game = self.balance_game().map(|n| n.tag.clone()).unwrap_or_default();
                let show = PARTS.iter().position(|p| *p == &name[5..]).map_or(0, |p| p + 2);
                self.at.numbers = Shown { list: super::List { game, ..super::List::default() }, show, ..Shown::default() };
                self.open_from_here(ui, "numbers");
            }
            _ => _ = self.follow(ui, e, name),
        }
    }

    /// Behind the first step it has to be there.
    fn balance_step(&mut self, step: usize) {
        self.at.balance.step = step.min(STEPS.len() - 1);
        if self.at.balance.step > 0 {
            self.make_balance();
        }
    }
}

/// What stands for each part of a game's numbers: something else for each, so that nobody takes one
/// for the other.
fn faces_of(n: &Numbers) -> Vec<(&'static str, &Stat)> {
    let mut all: Vec<(&'static str, &Stat)> = Vec::new();
    for part in PARTS {
        // (a house says more about costs than a soldier, and soldiers more about fights)
        let best = if part == "soldiers" { Subject::Unit } else { Subject::Building };
        let of_it: Vec<&Stat> = n.stats.iter().filter(|s| s.subject != Subject::General && part_of(s) == part).collect();
        let new = |s: &&&Stat| all.iter().all(|a| a.1.of != s.of);
        let s = of_it.iter().filter(new).find(|s| s.subject == best).or_else(|| of_it.iter().find(new)).or(of_it.first()).copied();
        all.extend(s.map(|s| (part, s)));
    }
    all
}

/// What a preset's file and text call its picture. Older versions keep it with what they do not know.
const PICTURE: &str = "picture";

fn set_picture(p: &mut Preset, id: &str) {
    if id.is_empty() {
        p.unknown.remove(PICTURE);
    } else {
        p.unknown.insert(PICTURE.into(), id.into());
    }
}

fn picture_of(id: &str) -> Option<Picture> {
    let (tag, rest) = id.split_once(':')?;
    let (what, of) = rest.split_once(':')?;
    let all = [Subject::Building, Subject::Unit, Subject::Good, Subject::Spell];
    let subject = all.into_iter().find(|s| kind(*s) == what)?;
    (super::TAGS.contains(&tag) && !of.is_empty()).then(|| Picture::Subject(tag.into(), None, subject, of.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_of_other_people() {
        assert_eq!(picture_of("s4:building:BUILDING_CASTLE"), Some(Picture::Subject("s4".into(), None, Subject::Building, "BUILDING_CASTLE".into())));
        for odd in ["", "s4", "s4:building", "s4:building:", "s9:building:X", "s4:general:X", "../x:unit:y"] {
            assert_eq!(picture_of(odd), None, "{odd}");
        }
    }
}

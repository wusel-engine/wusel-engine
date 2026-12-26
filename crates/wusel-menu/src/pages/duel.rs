// SPDX-License-Identifier: GPL-3.0-or-later

//! Who wins? Two armies are put together, fight as often as somebody wants, and the page says how
//! often each of them was left. The fights themselves: `wusel_match::duel`.

use crate::{menu::Menu, out::Out, words::plain, world::*};
use std::collections::BTreeMap;
use wusel_match::{
    GameId,
    duel::{self, Army, Place, Soldier},
    setup::{DARK_TRIBE, Tribe},
};
use wusel_stats::Subject;
use wusel_ui::{
    node::Sign,
    page::*,
    ui::{Event, Ui, What},
};

const RUNS: [u32; 4] = [10, 50, 200, 1000];
/// Percent.
const STRENGTH: (f32, f32) = (30.0, 150.0);

/// One of the two armies.
#[derive(Clone)]
struct Side {
    /// `None`: nobody has chosen one yet.
    tribe: Option<Tribe>,
    men: BTreeMap<u16, u16>,
    strength: u16,
}

pub struct Armies {
    sides: [Side; 2],
    /// Which of them is shown.
    shown: usize,
    place: Place,
    /// Number in [`RUNS`].
    runs: usize,
}

impl Default for Armies {
    fn default() -> Armies {
        let side = Side { tribe: None, men: BTreeMap::new(), strength: 100 };
        Armies { sides: [side.clone(), side], shown: 0, place: Place::Between, runs: 1 }
    }
}

impl Menu {
    /// Everybody who can have an army, or who can stand against this tribe.
    fn duel_tribes(&self, against: Option<Tribe>) -> Vec<Tribe> {
        let own = |game: GameId| game.tribes().iter().map(move |&number| Tribe { game, number });
        let dark = |game: GameId| (game == GameId::S4).then_some(DARK_TRIBE);
        let all = self.world.have().into_iter().flat_map(|game| own(game).chain(dark(game)));
        all.filter(|t| against.is_none_or(|a| duel::can_meet(a, *t))).collect()
    }

    /// Both have a tribe and somebody to fight, as long as nobody has chosen.
    pub(crate) fn first_armies(&mut self) {
        let here = self.duel_tribes(None);
        // (the Dark Tribe has no trained soldiers, and is for whoever wants it)
        let all: Vec<_> = here.iter().copied().filter(|t| *t != DARK_TRIBE).collect();
        let last = all.iter().find(|t| tribe_tag(**t) == self.world.last_tribe).or(all.last()).copied();
        for (n, side) in self.at.duel.sides.iter_mut().enumerate() {
            if side.tribe.is_some_and(|t| here.contains(&t)) {
                continue;
            }
            side.tribe = last.map(|t| {
                // (somebody else of the same game, if there is anybody)
                let own: Vec<_> = all.iter().filter(|o| o.game == t.game).collect();
                let at = own.iter().position(|o| **o == t).unwrap_or(0);
                *own[(at + n) % own.len()]
            });
            side.men = side.tribe.and_then(|t| Some((duel::soldiers(t).get(2)?.kind, 10))).into_iter().collect();
        }
        self.ask_soldiers();
    }

    /// The names of the soldiers come with the houses of their tribe.
    fn ask_soldiers(&mut self) {
        for tribe in self.at.duel.sides.iter().filter_map(|s| s.tribe).collect::<Vec<_>>() {
            if self.world.chains.known.iter().all(|k| k.tribe != tribe) {
                self.out(Out::Economy(tribe));
            }
        }
    }

    fn soldier_name(&self, tribe: Tribe, all: &[Soldier], s: &Soldier) -> String {
        if tribe.game == GameId::Wl {
            return self.t(&format!("duel-trained-{}", s.level));
        }
        let name = |s: &Soldier| {
            let key = wusel_catalog::numbers::key_of(Subject::Unit, &s.word);
            let known = self.world.chains.known.iter().find(|k| k.tribe == tribe);
            known.and_then(|k| k.names.get(&key)).cloned()
        };
        let Some(own) = name(s) else {
            let readable = s.word.trim_start_matches("SETTLER_").trim_end_matches(|c: char| c.is_ascii_digit() || c == '_').replace('_', " ").to_lowercase();
            return if s.level == 0 { readable } else { self.tw("duel-level", &[("name", &readable), ("n", &s.level.to_string())]) };
        };
        // (in some games all levels are called the same)
        let alone = all.iter().all(|o| o.kind == s.kind || name(o).as_ref() != Some(&own));
        if alone || s.level == 0 { own } else { self.tw("duel-level", &[("name", &own), ("n", &s.level.to_string())]) }
    }

    fn army_name(&self, n: usize) -> String {
        let name = self.at.duel.sides[n].tribe.map_or_else(String::new, |t| self.tribe_name(t));
        format!("{} · {name}", n + 1)
    }

    /// `10 × swordsman, level 3 · 5 × bowman, level 1`
    fn army_line(&self, n: usize) -> String {
        let side = &self.at.duel.sides[n];
        let Some(tribe) = side.tribe else { return String::new() };
        let all = duel::soldiers(tribe);
        let some = all.iter().filter_map(|s| Some((s, side.men.get(&s.kind).filter(|n| **n > 0)?)));
        some.map(|(s, n)| format!("{n} × {}", self.soldier_name(tribe, &all, s))).collect::<Vec<_>>().join(" · ")
    }

    pub(crate) fn duel(&self) -> Page {
        let mut p = Page::new("duel", "duel", &self.t("duel"));
        let d = &self.at.duel;
        let shown = &d.sides[d.shown];
        let (Some(tribe), Some(other)) = (shown.tribe, d.sides[1 - d.shown].tribe) else {
            return p.with("story", self.empty("chains-none", "files-missing"));
        };
        let tabs = Pick { tabs: true, ..self.pick("army", "", (0..2).map(|n| self.army_name(n)).collect(), d.shown) };
        p = p.with("tabs", Body::Pick(tabs));

        let entry = |name: &str, key: &str, value: Value| Entry::new(self.id(name), &self.t(key), &self.t(&format!("{key}-help")), value);
        let tribes = self.duel_tribes(None);
        let names = tribes.iter().map(|t| format!("{} {}", badge(tag(t.game)), self.tribe_name(*t)).into()).collect();
        let mut main = vec![entry("army-tribe", "duel-tribe", Value::Choice { names, at: tribes.iter().position(|t| *t == tribe).unwrap_or(0) })];
        let all = duel::soldiers(tribe);
        for s in &all {
            let v = shown.men.get(&s.kind).copied().unwrap_or(0).into();
            let value = Value::Slider { v, from: 0.0, to: 100.0, step: 1.0, unit: "×".into() };
            main.push(Entry::new(self.id(&format!("men:{}", s.kind)), &self.soldier_name(tribe, &all, s), &self.t("duel-men-help"), value));
        }
        if duel::has_strength(tribe.game) {
            let value = Value::Slider { v: shown.strength.into(), from: STRENGTH.0, to: STRENGTH.1, step: 5.0, unit: "%".into() };
            main.push(entry("strength", "duel-strength", value));
        }
        p = p.with("main", Body::Options(main.into()));

        let mut rules = Vec::new();
        if duel::has_strength(tribe.game) || duel::has_strength(other.game) {
            let home = |n: usize| self.tw("duel-home", &[("name", &self.army_name(n))]).into();
            let at = match d.place {
                Place::Between => 0,
                Place::Home(n) => n + 1,
            };
            rules.push(entry("where", "duel-where", Value::Choice { names: vec![self.t("duel-between").into(), home(0), home(1)], at }));
        }
        let names = RUNS.iter().map(|n| n.to_string().into()).collect();
        rules.push(entry("runs", "duel-runs", Value::Choice { names, at: d.runs }));
        p = p.with("rules", Body::Options(rules.into()));

        let running = self.world.duel.as_ref().is_some_and(|r| !r.over);
        let act = match running {
            true => self.main("stop", "duel-stop", Some(Sign::Cross)),
            false => self.main("fight", "duel-fight", Some(Sign::Flag)),
        };
        let more = vec![self.small("same", "duel-same", None), self.small("nobody", "duel-nobody", Some(Sign::Cross))];
        let (title, text) = self.duel_story(tribe.game);
        p.with("story", Body::Story { title: title.into(), text: plain(&text).into(), pic: None })
            .with("act", Body::Items(Items::new("duel-act", vec![act])))
            .with("more", self.small_items("duel-more", more))
            .with("help", Body::Explain(2))
            .first("fight")
    }

    /// What is written about the armies and how it ended.
    fn duel_story(&self, game: GameId) -> (String, String) {
        let armies = (0..2).map(|n| format!("{}: {}", self.army_name(n), self.army_line(n))).collect::<Vec<_>>().join("\n");
        let about = self.t(if matches!(game, GameId::S3 | GameId::S4) { "duel-about" } else { "duel-pairs" });
        let Some(r) = &self.world.duel else { return (self.t("duel"), format!("{armies}\n\n{about}")) };
        if let Some(e) = &r.tally.error {
            return (self.t("duel"), format!("{e}\n\n{armies}"));
        }
        let t = &r.tally;
        let [first, second, nobody] = t.percent();
        let title = if t.runs == 0 { self.t("duel-begins") } else { format!("{first} % : {second} %") };
        let mut text = Vec::new();
        for (n, percent) in [first, second].into_iter().enumerate() {
            let mut line = self.tw("duel-wins", &[("name", &self.army_name(n)), ("percent", &percent.to_string())]);
            if let Some(left) = t.usually_left(n) {
                line = format!("{line} {}", self.tw("duel-left", &[("n", &left.to_string())]));
            }
            text.push(line);
        }
        if nobody > 0 {
            text.push(self.tw("duel-none", &[("percent", &nobody.to_string())]));
        }
        if t.seconds > 0 {
            let time = t.seconds / u64::from(t.runs.max(1));
            text.push(self.tw("duel-time", &[("time", &format!("{}:{:02}", time / 60, time % 60))]));
        }
        text.push(self.tw("duel-of", &[("n", &t.runs.to_string()), ("all", &r.all.to_string())]));
        (title, format!("{}\n\n{armies}\n\n{about}", text.join("\n")))
    }

    pub(crate) fn on_duel(&mut self, ui: &mut Ui, e: &Event, name: &str) {
        let shown = self.at.duel.shown;
        // (what was found out was about other armies)
        let mut other = true;
        match (&e.what, name) {
            (What::Choose(n), "army") => (self.at.duel.shown, other) = ((*n).min(1), false),
            (What::Choose(n), "army-tribe") => {
                let Some(tribe) = self.duel_tribes(None).get(*n).copied() else { return };
                self.give_army(shown, tribe);
                let against = self.at.duel.sides[1 - shown].tribe;
                if !against.is_some_and(|a| duel::can_meet(a, tribe)) {
                    self.give_army(1 - shown, tribe);
                }
                self.ask_soldiers();
            }
            (What::Slide(v), "strength") => self.at.duel.sides[shown].strength = v.round() as u16,
            (What::Slide(v), _) if name.starts_with("men:") => {
                let Ok(kind) = name[4..].parse() else { return };
                self.at.duel.sides[shown].men.insert(kind, v.round() as u16);
            }
            (What::Choose(n), "where") => self.at.duel.place = if *n == 0 { Place::Between } else { Place::Home((*n - 1).min(1)) },
            (What::Choose(n), "runs") => self.at.duel.runs = (*n).min(RUNS.len() - 1),
            (What::Press, "same") => self.at.duel.sides[1 - shown] = self.at.duel.sides[shown].clone(),
            (What::Press, "nobody") => self.at.duel.sides[shown].men.clear(),
            (What::Press, "stop") => {
                other = false;
                self.out(Out::EndDuel);
            }
            (What::Press, "fight") => {
                other = false;
                let army = |s: &Side| {
                    let men = s.men.iter().map(|(kind, n)| (*kind, *n)).filter(|m| m.1 > 0).collect();
                    Some(Army { tribe: s.tribe?, men, strength: s.strength })
                };
                let [Some(a), Some(b)] = self.at.duel.sides.each_ref().map(army) else { return };
                if a.men.is_empty() || b.men.is_empty() {
                    return ui.notify(&self.t("duel-empty"), 4.0);
                }
                self.out(Out::Duel { armies: Box::new([a, b]), place: self.at.duel.place, runs: RUNS[self.at.duel.runs] });
            }
            _ => {
                self.follow(ui, e, name);
                return;
            }
        }
        if other && self.world.duel.take().is_some() {
            self.out(Out::EndDuel);
        }
    }

    /// Another tribe for an army: as many people of the same kinds, as far as it has them.
    fn give_army(&mut self, n: usize, tribe: Tribe) {
        let side = &mut self.at.duel.sides[n];
        let before = side.tribe.map(duel::soldiers).unwrap_or_default();
        let new = duel::soldiers(tribe);
        let same = |(i, s): (usize, &Soldier)| Some((new.get(i)?.kind, side.men.get(&s.kind).copied().filter(|n| *n > 0)?));
        let men = before.iter().enumerate().filter_map(same).collect();
        (side.tribe, side.men) = (Some(tribe), men);
    }
}
